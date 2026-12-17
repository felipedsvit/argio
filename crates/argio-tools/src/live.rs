//! Um assistente no projeto aberto na janela (ADR-015).
//!
//! A janela é o [`Host`], e o processo do servidor MCP, o [`Guest`]. Eles conversam por um socket
//! ou pipe local que só o mesmo usuário alcança. Nenhuma porta de rede é aberta.
//!
//! Cada mensagem é um JSON em uma linha. O visitante se apresenta uma vez e depois envia um pedido
//! por vez, sempre com uma resposta. Enquanto espera, pode desistir dele.

mod address;
mod guest;
mod host;
#[cfg(test)]
mod tests;

pub use guest::{GiveUp, Guest};
pub use host::{Host, Visitor};

use argio_app::files;
use interprocess::local_socket::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{self, BufRead, Read, Write};
use std::path::PathBuf;
use std::sync::Arc;

/// Versão da conversa. Muda quando uma janela e um `argio` de versões diferentes não se entendem.
const PROTOCOL: u32 = 2;

/// Maior mensagem aceita. Um projeto no limite do formato cabe com folga.
const MAX_BYTES: u64 = 64 * 1024 * 1024;

/// Onde a janela e o `argio` se encontram. `None` se o sistema não informar a pasta do usuário.
#[must_use]
pub fn meeting_place() -> Option<PathBuf> {
    files::data_folder().map(|folder| folder.join("assistente"))
}

#[derive(Serialize, Deserialize)]
struct Hello {
    protocol: u32,
    name: String,
    write: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Message {
    Call(Call),
    /// Desiste do pedido com este número, se a janela ainda não começou a atendê-lo.
    Cancel(u64),
}

#[derive(Serialize, Deserialize)]
struct Call {
    /// Muda a cada pedido da mesma conexão.
    number: u64,
    tool: String,
    arguments: Value,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Reply {
    Result(Value),
    Error(Value),
    /// Uma recusa, depois da qual a conexão termina.
    Closed(Value),
}

/// Uma ponta da conversa. Uma thread pode escrever enquanto outra espera a leitura. A conexão só
/// termina quando a última cópia é descartada.
#[derive(Clone)]
struct Socket(Arc<LocalSocketStream>);

impl Socket {
    fn new(stream: LocalSocketStream) -> Self {
        Self(Arc::new(stream))
    }
}

impl Read for Socket {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        (&*self.0).read(buffer)
    }
}

impl Write for Socket {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        (&*self.0).write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        (&*self.0).flush()
    }
}

fn write_line(output: &mut impl Write, message: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(message)?;
    line.push(b'\n');
    output.write_all(&line)
}

/// A próxima mensagem, ou `None` se o outro lado fechou a conexão entre duas delas.
fn read_line(input: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let mut line = Vec::new();
    input.take(MAX_BYTES).read_until(b'\n', &mut line)?;
    match line.pop() {
        Some(b'\n') => Ok(Some(line)),
        Some(_) => Err(io::ErrorKind::InvalidData.into()),
        None => Ok(None),
    }
}
