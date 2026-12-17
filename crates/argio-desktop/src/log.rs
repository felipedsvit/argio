//! Registro local (ADR-011): versão, códigos de problema, duração das operações e pânicos.
//!
//! Só entram números e textos fixos do programa. Nada do projeto, nem o caminho dele, pode chegar
//! aqui, porque a pessoa pode enviar o arquivo a outra.

use argio_app::files::append_log;
use argio_tools::Code;
use std::io::{self, Write};
use std::panic;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::Duration;
use tracing::Subscriber;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::filter::Targets;
use tracing_subscriber::layer::{Layer, SubscriberExt};
use tracing_subscriber::{fmt, registry};

enum Message {
    Line(Vec<u8>),
    /// Responder quando tudo o que veio antes estiver gravado.
    Reached(Sender<()>),
}

/// O registro, gravado em outra thread: um disco lento não pode congelar a janela.
#[derive(Clone)]
pub struct Log(Sender<Message>);

impl Log {
    /// Nenhuma falha de gravação chega a quem registra: o aplicativo continua sem o registro.
    pub fn new(folder: PathBuf) -> Self {
        let (sender, messages) = channel();
        let write = move || {
            for message in messages {
                match message {
                    Message::Line(line) => drop(append_log(&folder, &line)),
                    Message::Reached(sender) => drop(sender.send(())),
                }
            }
        };
        drop(thread::Builder::new().spawn(write));
        Self(sender)
    }

    /// O que recebe os eventos. Os de outras bibliotecas ficam de fora, porque podem ter caminhos.
    pub fn subscriber(&self) -> impl Subscriber + Send + Sync + use<> {
        let log = self.clone();
        let lines = fmt::layer().with_ansi(false).with_writer(move || log.clone());
        registry().with(lines.with_filter(Targets::new().with_target("argio", LevelFilter::INFO)))
    }

    /// Espera a gravação do que já foi registrado, mas não para sempre.
    pub fn flush(&self) {
        let (sender, reached) = channel();
        drop(self.0.send(Message::Reached(sender)));
        let _ = reached.recv_timeout(Duration::from_secs(1));
    }

    /// Registra também os pânicos, sem a mensagem deles, que pode citar o projeto.
    pub fn watch_panics(&self) {
        let (log, before) = (self.clone(), panic::take_hook());
        panic::set_hook(Box::new(move |panic| {
            let place = panic.location();
            let file = place.and_then(|place| Path::new(place.file()).file_name()?.to_str());
            tracing::error!(panic = file, line = place.map(|place| place.line()));
            log.flush();
            before(panic);
        }));
    }
}

impl Write for Log {
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        drop(self.0.send(Message::Line(line.to_vec())));
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Registra um problema mostrado à pessoa.
pub fn problem(code: Code) {
    tracing::warn!(code = code.as_str());
}
