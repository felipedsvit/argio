use super::address::Address;
use super::{Call, Hello, PROTOCOL, Reply, read_line, write_line};
use crate::assistant::value;
use crate::{Code, Problem, Request, Scope};
use argio_app::Notify;
use interprocess::local_socket::prelude::*;
use serde_json::Value;
use std::io::{self, BufReader};
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

/// Quanto um pedido espera pela permissão da pessoa. O assistente pode desistir de uma chamada
/// demorada, então é melhor responder que a decisão ainda não veio.
const PERMISSION: Duration = Duration::from_millis(if cfg!(test) { 1_000 } else { 30_000 });

/// Quanto um pedido espera para a janela começar a atendê-lo.
const ATTENTION: Duration = Duration::from_millis(if cfg!(test) { 1_000 } else { 10_000 });

/// Maior nome de assistente mostrado.
const MAX_NAME: usize = 40;

/// Quem está conectado à janela.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Visitor {
    /// Muda a cada conexão.
    pub number: u64,
    /// Como ele se apresentou. Qualquer programa pode usar qualquer nome.
    pub name: String,
    /// Se pediu para também gravar o arquivo.
    pub write: bool,
    /// Se a pessoa permitiu.
    pub allowed: bool,
}

struct Seat {
    visitor: Visitor,
    /// Pedido que a janela ainda não viu.
    request: Option<Request>,
    answer: Option<Result<Value, Problem>>,
}

struct State {
    accepting: bool,
    seat: Option<Seat>,
    last: u64,
}

impl State {
    fn seat(&mut self, number: u64) -> Option<&mut Seat> {
        self.seat.as_mut().filter(|seat| seat.visitor.number == number)
    }
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    notify: Notify,
}

/// O lado da janela. Aceita um assistente por vez, e nada acontece sem a permissão da pessoa.
///
/// Nenhuma função espera pelo assistente.
pub struct Host {
    address: Address,
    shared: Arc<Shared>,
}

impl Host {
    /// Passa a esperar por assistentes. `notify` é chamada em outra thread quando algo muda.
    ///
    /// # Errors
    ///
    /// Falha ao criar a pasta, que é só do usuário, ou o endereço.
    pub fn start(folder: &Path, notify: Notify) -> io::Result<Self> {
        let address = Address::new(folder)?;
        address.remove_abandoned()?;
        let listener = address.listen()?;
        address.announce()?;
        let state = Mutex::new(State { accepting: true, seat: None, last: 0 });
        let shared = Arc::new(Shared { state, changed: Condvar::new(), notify });
        let welcome = Arc::clone(&shared);
        thread::Builder::new().name("assistentes".to_owned()).spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else {
                    // Sem recursos no momento. Insistir sem pausa ocuparia o processador.
                    thread::sleep(Duration::from_millis(100));
                    continue;
                };
                let shared = Arc::clone(&welcome);
                let conversation = move || {
                    // O outro programa pode sumir a qualquer momento, e não há a quem avisar.
                    drop(converse(stream, &shared));
                };
                drop(thread::Builder::new().name("assistente".to_owned()).spawn(conversation));
            }
        })?;
        Ok(Self { address, shared })
    }

    /// Faz desta a janela que um novo assistente encontra. Chamar quando ela recebe o foco.
    pub fn announce(&self) {
        let address = self.address.clone();
        // O disco não pode segurar a janela. Se falhar, vale a janela anterior.
        drop(thread::Builder::new().spawn(move || drop(address.announce())));
    }

    /// Quem está conectado.
    #[must_use]
    pub fn visitor(&self) -> Option<Visitor> {
        self.shared.lock().seat.as_ref().map(|seat| seat.visitor.clone())
    }

    /// Se novos assistentes podem pedir permissão.
    #[must_use]
    pub fn is_accepting(&self) -> bool {
        self.shared.lock().accepting
    }

    /// Passa a aceitar pedidos de permissão ou desconecta quem estiver e recusa os próximos.
    pub fn set_accepting(&self, accepting: bool) {
        let mut state = self.shared.lock();
        state.accepting = accepting;
        if !accepting {
            state.seat = None;
        }
        self.shared.changed.notify_all();
    }

    /// Permite que o visitante trabalhe. Não tem efeito se ele já saiu.
    pub fn allow(&self, number: u64) {
        if let Some(seat) = self.shared.lock().seat(number) {
            seat.visitor.allowed = true;
        }
        self.shared.changed.notify_all();
    }

    /// O próximo pedido e o número de quem o fez. Cada um precisa de uma
    /// [resposta](Self::answer).
    #[must_use]
    pub fn next(&self) -> Option<(u64, Request)> {
        let mut state = self.shared.lock();
        let seat = state.seat.as_mut()?;
        let request = seat.request.take()?;
        self.shared.changed.notify_all();
        Some((seat.visitor.number, request))
    }

    /// Responde a um pedido. Não tem efeito se o visitante já saiu.
    pub fn answer(&self, number: u64, result: Result<Value, Problem>) {
        if let Some(seat) = self.shared.lock().seat(number) {
            seat.answer = Some(result);
        }
        self.shared.changed.notify_all();
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.set_accepting(false);
        self.address.remove();
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Espera enquanto a condição valer para o visitante, que pode sair no meio.
    fn wait<'a>(
        &'a self,
        state: MutexGuard<'a, State>,
        limit: Duration,
        condition: impl Fn(&Seat) -> bool,
        number: u64,
    ) -> MutexGuard<'a, State> {
        let waiting = |state: &mut State| state.seat(number).is_some_and(|seat| condition(seat));
        let result = self.changed.wait_timeout_while(state, limit, waiting);
        result.unwrap_or_else(PoisonError::into_inner).0
    }

    fn admit(&self, hello: Hello) -> Result<(u64, Scope), Problem> {
        if hello.protocol != PROTOCOL {
            return Err(incompatible());
        }
        let mut state = self.lock();
        if !state.accepting {
            return Err(Problem::new(
                Code::NotAccepting,
                "the person refused or disconnected the assistant; only they can allow it again, \
                 in the Assistant menu of the ArgIO window",
            ));
        }
        if state.seat.is_some() {
            return Err(Problem::new(
                Code::AnotherAssistant,
                "another assistant is already connected to the ArgIO window",
            ));
        }
        state.last += 1;
        let number = state.last;
        let visitor =
            Visitor { number, name: shown(&hello.name), write: hello.write, allowed: false };
        state.seat = Some(Seat { visitor, request: None, answer: None });
        drop(state);
        (self.notify)();
        Ok((number, Scope::Window { write: hello.write }))
    }

    /// Leva um pedido à janela e espera a resposta.
    fn ask(&self, number: u64, request: Request) -> Result<Value, Problem> {
        let mut state = self.lock();
        state = self.wait(state, PERMISSION, |seat| !seat.visitor.allowed, number);
        let seat = state.seat(number).ok_or_else(disconnected)?;
        if !seat.visitor.allowed {
            return Err(Problem::new(
                Code::WaitingForPermission,
                "the person has not answered yet; ask them to allow you in the ArgIO window and \
                 try again",
            ));
        }
        seat.request = Some(request);
        drop(state);
        (self.notify)();
        state = self.wait(self.lock(), ATTENTION, |seat| seat.request.is_some(), number);
        let seat = state.seat(number).ok_or_else(disconnected)?;
        // O pedido é retirado para que não seja atendido depois de o assistente desistir dele.
        if seat.request.take().is_some() {
            return Err(Problem::new(
                Code::WindowNotResponding,
                "the ArgIO window did not answer; nothing was done",
            ));
        }
        state = self.wait(state, Duration::MAX, |seat| seat.answer.is_none(), number);
        let answer = state.seat(number).and_then(|seat| seat.answer.take());
        answer.unwrap_or_else(|| Err(disconnected()))
    }

    fn is_here(&self, number: u64) -> bool {
        self.lock().seat(number).is_some()
    }
}

/// Libera o lugar do visitante ao fim da conversa.
struct Leave<'a> {
    shared: &'a Shared,
    number: u64,
}

impl Drop for Leave<'_> {
    fn drop(&mut self) {
        let mut state = self.shared.lock();
        if state.seat(self.number).is_some() {
            state.seat = None;
        }
        drop(state);
        (self.shared.notify)();
    }
}

fn converse(stream: LocalSocketStream, shared: &Shared) -> io::Result<()> {
    let mut stream = BufReader::new(stream);
    let Some(hello) = read_line(&mut stream)? else { return Ok(()) };
    let hello = serde_json::from_slice(&hello).map_err(|_| incompatible());
    let admitted = hello.and_then(|hello| shared.admit(hello));
    let _leave = admitted.as_ref().ok().map(|(number, _)| Leave { shared, number: *number });
    while let Some(line) = read_line(&mut stream)? {
        let result = admitted.clone().and_then(|(number, scope)| {
            let call: Call = serde_json::from_slice(&line).map_err(|_| incompatible())?;
            shared.ask(number, Request::parse(scope, &call.tool, call.arguments)?)
        });
        let stays = admitted.as_ref().is_ok_and(|(number, _)| shared.is_here(*number));
        let reply = match result {
            Ok(result) => Reply::Result(result),
            Err(problem) => {
                let problem = value(&problem).unwrap_or_default();
                if stays { Reply::Error(problem) } else { Reply::Closed(problem) }
            }
        };
        write_line(stream.get_mut(), &reply)?;
        if !stays {
            break;
        }
    }
    Ok(())
}

/// O nome vem de outro programa e aparece ao lado do botão que dá a permissão. Caracteres que mudam
/// a ordem ou a aparência do texto ficam de fora.
fn shown(name: &str) -> String {
    let plain = |c: &char| c.is_alphanumeric() || *c == ' ' || c.is_ascii_punctuation();
    let name: String = name.chars().filter(plain).take(MAX_NAME).collect();
    let name = name.trim();
    if name.is_empty() { "?" } else { name }.to_owned()
}

fn disconnected() -> Problem {
    Problem::new(Code::Disconnected, "the person disconnected the assistant from the ArgIO window")
}

fn incompatible() -> Problem {
    Problem::new(
        Code::IncompatibleWindow,
        "the ArgIO window and the argio command are of different versions; update both",
    )
}
