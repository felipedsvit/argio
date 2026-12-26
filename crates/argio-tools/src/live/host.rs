use super::address::Address;
use super::{Call, Hello, Message, PROTOCOL, Reply, Socket, read_line, write_line};
use crate::assistant::value;
use crate::{Code, Problem, Request, Scope};
use argio_app::Notify;
use interprocess::local_socket::prelude::*;
use serde_json::Value;
use std::io::{self, BufReader};
use std::path::Path;
use std::sync::mpsc::{SyncSender, sync_channel};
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
    /// O último pedido de que ele desistiu.
    cancelled: Option<u64>,
}

struct State {
    accepting: bool,
    /// A janela fechou. Em Windows o pipe ainda atende depois disso.
    closed: bool,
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
        let state = Mutex::new(State { accepting: true, closed: false, seat: None, last: 0 });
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
        self.shared.lock().closed = true;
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
        if state.closed {
            let message = "no ArgIO window was found; ask the person to open ArgIO";
            return Err(Problem::new(Code::WindowNotOpen, message));
        }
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
        state.seat = Some(Seat { visitor, request: None, answer: None, cancelled: None });
        drop(state);
        (self.notify)();
        Ok((number, Scope::Window { write: hello.write }))
    }

    /// Leva um pedido à janela e espera a resposta. `call` é o número dele na conversa.
    fn ask(&self, number: u64, call: u64, request: Request) -> Result<Value, Problem> {
        let given_up = |seat: &Seat| seat.cancelled == Some(call);
        let mut state = self.lock();
        let undecided = |seat: &Seat| !seat.visitor.allowed && !given_up(seat);
        state = self.wait(state, PERMISSION, undecided, number);
        let seat = state.seat(number).ok_or_else(disconnected)?;
        if given_up(seat) {
            return Err(not_attended());
        }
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
        let unseen = |seat: &Seat| seat.request.is_some() && !given_up(seat);
        state = self.wait(self.lock(), ATTENTION, unseen, number);
        let seat = state.seat(number).ok_or_else(disconnected)?;
        // O pedido é retirado para que não seja atendido depois de o assistente desistir dele.
        if seat.request.take().is_some() {
            return Err(not_attended());
        }
        state = self.wait(state, Duration::MAX, |seat| seat.answer.is_none(), number);
        let answer = state.seat(number).and_then(|seat| seat.answer.take());
        answer.unwrap_or_else(|| Err(disconnected()))
    }

    fn is_here(&self, number: u64) -> bool {
        self.lock().seat(number).is_some()
    }

    fn cancel(&self, number: u64, call: u64) {
        if let Some(seat) = self.lock().seat(number) {
            seat.cancelled = Some(call);
        }
        self.changed.notify_all();
    }

    /// Libera o lugar do visitante. O pedido que ele deixou sai junto.
    fn leave(&self, number: u64) {
        let mut state = self.lock();
        let here = state.seat(number).is_some();
        if here {
            state.seat = None;
        }
        drop(state);
        self.changed.notify_all();
        if here {
            (self.notify)();
        }
    }
}

fn converse(stream: LocalSocketStream, shared: &Arc<Shared>) -> io::Result<()> {
    let mut stream = BufReader::new(Socket::new(stream));
    let Some(hello) = read_line(&mut stream)? else { return Ok(()) };
    let hello = serde_json::from_slice(&hello).map_err(|_| incompatible());
    let (number, scope) = match hello.and_then(|hello| shared.admit(hello)) {
        Ok(admitted) => admitted,
        Err(problem) => {
            // A recusa é a resposta ao primeiro pedido.
            if read_line(&mut stream)?.is_some() {
                write_line(stream.get_mut(), &Reply::Closed(value(&problem).unwrap_or_default()))?;
            }
            return Ok(());
        }
    };
    let result = attend(stream, shared, number, scope);
    shared.leave(number);
    result
}

/// Responde aos pedidos, um por vez. Outra thread continua lendo, para que uma desistência ou a saída
/// do assistente sejam percebidas enquanto um pedido espera.
fn attend(
    stream: BufReader<Socket>,
    shared: &Arc<Shared>,
    number: u64,
    scope: Scope,
) -> io::Result<()> {
    let mut output = stream.get_ref().clone();
    let (sender, calls) = sync_channel(1);
    let listener = Arc::clone(shared);
    thread::Builder::new().name("assistente-leitura".to_owned()).spawn(move || {
        // O outro programa pode sumir a qualquer momento, e não há a quem avisar.
        drop(listen(stream, &listener, number, &sender));
        listener.leave(number);
    })?;
    for call in calls {
        let result = call.and_then(|call: Call| {
            shared.ask(number, call.number, Request::parse(scope, &call.tool, call.arguments)?)
        });
        let stays = shared.is_here(number);
        let reply = match result {
            Ok(result) => Reply::Result(result),
            Err(problem) => {
                let problem = value(&problem).unwrap_or_default();
                if stays { Reply::Error(problem) } else { Reply::Closed(problem) }
            }
        };
        write_line(&mut output, &reply)?;
        if !stays {
            break;
        }
    }
    Ok(())
}

fn listen(
    mut input: BufReader<Socket>,
    shared: &Shared,
    number: u64,
    calls: &SyncSender<Result<Call, Problem>>,
) -> io::Result<()> {
    while let Some(line) = read_line(&mut input)? {
        let call = match serde_json::from_slice(&line) {
            Ok(Message::Cancel(call)) => {
                shared.cancel(number, call);
                continue;
            }
            Ok(Message::Call(call)) => Ok(call),
            Err(_) => Err(incompatible()),
        };
        // Sem destinatário, a conversa terminou.
        if calls.send(call).is_err() {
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

/// O pedido foi retirado antes de a janela começar a atendê-lo.
fn not_attended() -> Problem {
    Problem::new(Code::WindowNotResponding, "the ArgIO window did not answer; nothing was done")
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
