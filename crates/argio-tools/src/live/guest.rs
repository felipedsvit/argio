use super::address::Address;
use super::{Call, Hello, Message, PROTOCOL, Reply, Socket, read_line, write_line};
use crate::assistant::value;
use crate::{Code, Problem, Scope, Tool, tools};
use serde_json::Value;
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// O lado do assistente: leva os pedidos dele à última janela usada.
///
/// A conexão é feita no primeiro pedido, para que a janela só peça a permissão quando houver o que
/// fazer.
pub struct Guest {
    folder: PathBuf,
    write: bool,
    connection: Option<Connection>,
}

struct Connection {
    stream: BufReader<Socket>,
    calls: u64,
}

/// Desiste de um pedido, de outra thread. Serve para um só.
///
/// Se a janela já começou a atendê-lo, o pedido vai até o fim.
#[derive(Clone, Default)]
pub struct GiveUp(Arc<Mutex<Giving>>);

#[derive(Default)]
struct Giving {
    given_up: bool,
    /// A conexão e o número do pedido em andamento.
    call: Option<(Socket, u64)>,
}

impl GiveUp {
    /// Desiste. Um pedido que ainda não começou não começa mais.
    pub fn now(&self) {
        let mut giving = lock(&self.0);
        giving.given_up = true;
        if let Some((mut socket, number)) = giving.call.take() {
            // Se a janela já fechou, não há do que desistir.
            drop(write_line(&mut socket, &Message::Cancel(number)));
        }
    }

    /// Se já houve desistência.
    #[must_use]
    pub fn is_given_up(&self) -> bool {
        lock(&self.0).given_up
    }
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Guest {
    /// `folder` é a pasta em que a janela anuncia o endereço.
    #[must_use]
    pub fn new(folder: &Path, write: bool) -> Self {
        Self { folder: folder.to_owned(), write, connection: None }
    }

    /// As ferramentas oferecidas.
    #[must_use]
    pub fn tools(&self) -> Vec<Tool> {
        tools(Scope::Window { write: self.write })
    }

    /// Atende uma chamada. Espera a pessoa permitir e a janela responder.
    ///
    /// `assistant` é o nome mostrado à pessoa. `give_up` permite retirar o pedido enquanto a janela
    /// não começar a atendê-lo.
    ///
    /// # Errors
    ///
    /// O problema, em JSON, com o mesmo formato de [`Problem`]. Pode vir da janela.
    pub fn call(
        &mut self,
        assistant: &str,
        tool: &str,
        arguments: Value,
        give_up: &GiveUp,
    ) -> Result<Value, Value> {
        let mut connection = match self.connection.take() {
            Some(connection) => connection,
            None => self.connect(assistant).map_err(|error| {
                let message = "no ArgIO window was found; ask the person to open ArgIO";
                let problem = Problem::new(Code::WindowNotOpen, message);
                written(&problem.detail(error.kind().to_string()))
            })?,
        };
        connection.calls += 1;
        let call = Call { number: connection.calls, tool: tool.to_owned(), arguments };
        let reply = connection.exchange(call, give_up).map_err(|_| {
            written(&Problem::new(
                Code::ConnectionLost,
                "the ArgIO window closed before answering; describe the drawing again before \
                 going on, because the request may have been carried out",
            ))
        })?;
        if !matches!(reply, Reply::Closed(_)) {
            self.connection = Some(connection);
        }
        match reply {
            Reply::Result(result) => Ok(result),
            Reply::Error(problem) | Reply::Closed(problem) => Err(problem),
        }
    }

    fn connect(&self, assistant: &str) -> io::Result<Connection> {
        let mut stream = Socket::new(Address::current(&self.folder)?.connect()?);
        let hello = Hello { protocol: PROTOCOL, name: assistant.to_owned(), write: self.write };
        write_line(&mut stream, &hello)?;
        Ok(Connection { stream: BufReader::new(stream), calls: 0 })
    }
}

impl Connection {
    fn exchange(&mut self, call: Call, give_up: &GiveUp) -> io::Result<Reply> {
        let number = call.number;
        {
            // Quem desistir a partir daqui espera o pedido ser enviado, para que o aviso venha depois.
            let mut giving = lock(&give_up.0);
            let socket = self.stream.get_mut();
            write_line(socket, &Message::Call(call))?;
            if giving.given_up {
                write_line(socket, &Message::Cancel(number))?;
            }
            giving.call = Some((socket.clone(), number));
        }
        let line = read_line(&mut self.stream);
        lock(&give_up.0).call = None;
        Ok(serde_json::from_slice(&line?.ok_or(io::ErrorKind::UnexpectedEof)?)?)
    }
}

fn written(problem: &Problem) -> Value {
    value(problem).unwrap_or_default()
}
