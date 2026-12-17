//! Um assistente no projeto aberto na janela (ADR-015).
//!
//! A janela é o [`Host`], e o processo do servidor MCP, o [`Guest`]. Eles conversam por um socket
//! ou pipe local que só o mesmo usuário alcança. Nenhuma porta de rede é aberta.
//!
//! Cada mensagem é um JSON em uma linha. O visitante se apresenta uma vez e depois envia um pedido
//! por vez, sempre com uma resposta.

mod address;
mod guest;
mod host;
#[cfg(test)]
mod tests;

pub use guest::Guest;
pub use host::{Host, Visitor};

use argio_app::files;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{self, BufRead, Read, Write};
use std::path::PathBuf;

/// Versão da conversa. Muda quando uma janela e um `argio` de versões diferentes não se entendem.
const PROTOCOL: u32 = 1;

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
struct Call {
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
