use super::address::Address;
use super::{Call, Hello, PROTOCOL, Reply, read_line, write_line};
use crate::assistant::value;
use crate::{Code, Problem, Scope, Tool, tools};
use interprocess::local_socket::prelude::*;
use serde_json::Value;
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};

/// O lado do assistente: leva os pedidos dele à última janela usada.
///
/// A conexão é feita no primeiro pedido, para que a janela só peça a permissão quando houver o que
/// fazer.
pub struct Guest {
    folder: PathBuf,
    write: bool,
    stream: Option<BufReader<LocalSocketStream>>,
}

impl Guest {
    /// `folder` é a pasta em que a janela anuncia o endereço.
    #[must_use]
    pub fn new(folder: &Path, write: bool) -> Self {
        Self { folder: folder.to_owned(), write, stream: None }
    }

    /// As ferramentas oferecidas.
    #[must_use]
    pub fn tools(&self) -> Vec<Tool> {
        tools(Scope::Window { write: self.write })
    }

    /// Atende uma chamada. Espera a pessoa permitir e a janela responder.
    ///
    /// `assistant` é o nome mostrado à pessoa.
    ///
    /// # Errors
    ///
    /// O problema, em JSON, com o mesmo formato de [`Problem`]. Pode vir da janela.
    pub fn call(&mut self, assistant: &str, tool: &str, arguments: Value) -> Result<Value, Value> {
        let mut stream = match self.stream.take() {
            Some(stream) => stream,
            None => self.connect(assistant).map_err(|error| {
                let message = "no ArgIO window was found; ask the person to open ArgIO";
                let problem = Problem::new(Code::WindowNotOpen, message);
                written(&problem.detail(error.kind().to_string()))
            })?,
        };
        let call = Call { tool: tool.to_owned(), arguments };
        let reply = exchange(&mut stream, &call).map_err(|_| {
            written(&Problem::new(
                Code::ConnectionLost,
                "the ArgIO window closed before answering; describe the drawing again before \
                 going on, because the request may have been carried out",
            ))
        })?;
        if !matches!(reply, Reply::Closed(_)) {
            self.stream = Some(stream);
        }
        match reply {
            Reply::Result(result) => Ok(result),
            Reply::Error(problem) | Reply::Closed(problem) => Err(problem),
        }
    }

    fn connect(&self, assistant: &str) -> io::Result<BufReader<LocalSocketStream>> {
        let mut stream = Address::current(&self.folder)?.connect()?;
        let hello = Hello { protocol: PROTOCOL, name: assistant.to_owned(), write: self.write };
        write_line(&mut stream, &hello)?;
        Ok(BufReader::new(stream))
    }
}

fn exchange(stream: &mut BufReader<LocalSocketStream>, call: &Call) -> io::Result<Reply> {
    write_line(stream.get_mut(), call)?;
    let line = read_line(stream)?.ok_or(io::ErrorKind::UnexpectedEof)?;
    Ok(serde_json::from_slice(&line)?)
}

fn written(problem: &Problem) -> Value {
    value(problem).unwrap_or_default()
}
