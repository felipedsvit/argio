//! Agenda por usuário e comunicação com a janela.
use super::channel::{Channel, Job};
use super::{InstalledPackage, Result, UpdateError, UpdateOffer, VerifiedPackage, atomic, install};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc,
};
use std::time::Duration;

const HOUR: i64 = 3600;
const WEEK: i64 = 7 * 24 * HOUR;

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Schedule {
    weekly: bool,
    last: Option<i64>,
    due: i64,
    failures: u8,
}

impl Schedule {
    fn wait(&self, now: i64) -> Option<Duration> {
        self.weekly.then(|| Duration::from_secs(self.due.saturating_sub(now).max(0) as u64))
    }

    fn finish(&mut self, now: i64, result: Result<()>) {
        let delay = match result {
            Ok(()) => {
                self.last = Some(now);
                self.failures = 0;
                WEEK
            }
            Err(UpdateError::Offline | UpdateError::Transfer) => {
                self.failures = self.failures.saturating_add(1);
                match self.failures {
                    1 => HOUR,
                    2 => 6 * HOUR,
                    _ => 24 * HOUR,
                }
            }
            Err(
                UpdateError::Cancelled
                | UpdateError::Invalid
                | UpdateError::Incompatible
                | UpdateError::Storage
                | UpdateError::Unconfigured
                | UpdateError::Installer,
            ) => WEEK,
        };
        self.due = now.saturating_add(delay);
    }
}

/// Estado visível na janela.
#[derive(Debug)]
pub enum UpdateState {
    /// Ainda não há resultado nesta sessão.
    Idle,
    /// Consulta em andamento.
    Checking,
    /// Não há versão posterior.
    Current,
    /// Oferta autenticada, ainda sem download.
    Available(Box<UpdateOffer>),
    /// Download em andamento, com tamanho conhecido.
    Downloading(u64),
    /// Arquivo verificado aguardando confirmação.
    Ready(Box<VerifiedPackage>),
    /// Entregando ao instalador nativo.
    Installing,
    /// O sistema não recebeu o pacote. A pessoa pode salvar uma cópia para instalar.
    Manual {
        /// Pacote disponível para exportação.
        package: Box<VerifiedPackage>,
        /// Resultado da última tentativa de salvar.
        saved: Option<Result<PathBuf>>,
    },
    /// Copiando o pacote verificado para o destino escolhido.
    SavingPackage,
    /// O sistema recebeu o arquivo.
    HandedOff,
    /// Consulta, download ou instalação recusada.
    Failed(UpdateError),
}

impl UpdateState {
    pub(crate) fn manual(package: Box<VerifiedPackage>) -> Self {
        Self::Manual { package, saved: None }
    }
}

enum Message {
    Finished(Result<UpdateState>),
    Stored(bool),
}

/// Um único trabalho de rede por janela. Nenhum trabalho ocupa a fila de gravação dos projetos.
pub struct Updater {
    format: InstalledPackage,
    folder: Option<PathBuf>,
    schedule: Schedule,
    state: UpdateState,
    sender: mpsc::Sender<Message>,
    receiver: mpsc::Receiver<Message>,
    cancel: Arc<AtomicBool>,
    progress: Arc<AtomicU64>,
    writing: bool,
    changed: bool,
    storage_failed: bool,
    background: bool,
}

/// Avisa que há algo para a janela ler.
pub type Wake = Arc<dyn Fn() + Send + Sync>;

impl Updater {
    /// Lê somente o estado local. Mesmo em caso de falha a janela pode iniciar.
    pub fn new(folder: Option<PathBuf>) -> Self {
        let folder = folder.map(|p| {
            let folder = p.join("atualizacoes");
            match option_env!("ARGIO_TUF_BASE") {
                Some(base) => folder.join(super::digest(base.as_bytes())),
                None => folder,
            }
        });
        let schedule = folder
            .as_ref()
            .and_then(|p| {
                let path = p.join("agenda.json");
                if path.metadata().ok()?.len() > 4096 {
                    return None;
                }
                serde_json::from_slice(&std::fs::read(path).ok()?).ok()
            })
            .unwrap_or_default();
        let (sender, receiver) = mpsc::channel();
        Self {
            format: InstalledPackage::current(),
            folder,
            schedule,
            state: UpdateState::Idle,
            sender,
            receiver,
            cancel: Arc::default(),
            progress: Arc::default(),
            writing: false,
            changed: false,
            storage_failed: false,
            background: false,
        }
    }

    /// Formato detectado.
    pub fn format(&self) -> InstalledPackage {
        self.format
    }
    /// Estado da operação.
    pub fn state(&self) -> &UpdateState {
        &self.state
    }
    /// A compilação contém as chaves públicas do canal?
    pub fn configured(&self) -> bool {
        Channel::compiled().is_some() && self.folder.is_some()
    }
    /// Já há suporte liberado para este formato?
    pub fn can_install(&self) -> bool {
        self.configured() && install::enabled(self.format)
    }
    /// Consentimento para a consulta periódica.
    pub fn weekly(&self) -> bool {
        self.schedule.weekly
    }
    /// Último sucesso, em UTC.
    pub fn last(&self) -> Option<String> {
        let stamp = jiff::Timestamp::from_second(self.schedule.last?).ok()?;
        Some(stamp.strftime("%Y-%m-%d %H:%M UTC").to_string())
    }
    /// Bytes recebidos.
    pub fn progress(&self) -> u64 {
        self.progress.load(Ordering::Relaxed)
    }
    /// Uma falha de persistência não deve desaparecer ao concluir a consulta.
    pub fn storage_failed(&self) -> bool {
        self.storage_failed
    }
    /// Há uma gravação de preferência a aguardar antes de sair.
    pub fn saving(&self) -> bool {
        self.writing || self.changed || matches!(self.state, UpdateState::SavingPackage)
    }

    /// Ativa ou desativa a consulta semanal.
    pub fn set_weekly(&mut self, weekly: bool, wake: Wake) {
        self.schedule.weekly = weekly;
        if !weekly && self.background {
            self.cancel();
        }
        self.persist(wake);
    }

    fn persist(&mut self, wake: Wake) {
        self.changed = self.writing;
        if self.writing {
            return;
        }
        let Some(folder) = &self.folder else {
            self.storage_failed = true;
            return;
        };
        let path = folder.join("agenda.json");
        let sender = self.sender.clone();
        let bytes = serde_json::to_vec(&self.schedule);
        self.writing = std::thread::Builder::new()
            .spawn(move || {
                let ok = bytes.is_ok_and(|bytes| atomic(&path, &bytes).is_ok());
                drop(sender.send(Message::Stored(ok)));
                wake();
            })
            .is_ok();
        self.storage_failed = !self.writing;
    }

    /// Solicita a consulta mesmo antes do prazo. Reutiliza a que estiver em curso.
    pub fn check(&mut self, wake: Wake) {
        self.background = false;
        if matches!(
            self.state,
            UpdateState::Idle
                | UpdateState::Current
                | UpdateState::Available(_)
                | UpdateState::Failed(_)
        ) {
            self.start(None, wake);
        }
    }

    /// Baixa somente a oferta que a pessoa viu.
    pub fn download(&mut self, wake: Wake) {
        if let UpdateState::Available(offer) = &self.state
            && self.can_install()
        {
            self.background = false;
            self.start(Some(*offer.clone()), wake);
        }
    }

    fn start(&mut self, expected: Option<UpdateOffer>, wake: Wake) {
        let Some(channel) = Channel::compiled() else {
            self.state = UpdateState::Failed(UpdateError::Unconfigured);
            return;
        };
        let Some(folder) = self.folder.clone() else {
            self.state = UpdateState::Failed(UpdateError::Storage);
            return;
        };
        self.cancel = Arc::default();
        self.progress = Arc::default();
        let (cancel, progress) = (self.cancel.clone(), self.progress.clone());
        let format = self.format;
        self.state =
            expected.as_ref().map_or(UpdateState::Checking, |o| UpdateState::Downloading(o.size()));
        self.work(wake.clone(), move || {
            let installed = semver::Version::parse(env!("CARGO_PKG_VERSION"))
                .map_err(|_| UpdateError::Unconfigured)?;
            let job = Job {
                directory: &folder.join("stable"),
                format,
                installed: &installed,
                cancel: &cancel,
                progress: &|n| {
                    let before = progress.swap(n, Ordering::Relaxed);
                    if before / 65536 != n / 65536 {
                        wake();
                    }
                },
            };
            channel.run(&job, expected)
        });
    }

    fn work(&mut self, wake: Wake, run: impl FnOnce() -> Result<UpdateState> + Send + 'static) {
        let sender = self.sender.clone();
        let worker = std::thread::Builder::new().spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
                .unwrap_or(Err(UpdateError::Invalid));
            drop(sender.send(Message::Finished(result)));
            wake();
        });
        if worker.is_err() {
            self.schedule.finish(jiff::Timestamp::now().as_second(), Err(UpdateError::Storage));
            self.state = UpdateState::Failed(UpdateError::Storage);
        }
    }

    /// Somente após confirmação e resolução das alterações pendentes.
    pub fn install(&mut self, wake: Wake) {
        if matches!(self.state, UpdateState::Ready(_))
            && let UpdateState::Ready(package) =
                std::mem::replace(&mut self.state, UpdateState::Installing)
        {
            self.work(wake, move || {
                Ok(package
                    .install()?
                    .map_or(UpdateState::HandedOff, |p| UpdateState::manual(Box::new(p))))
            });
        }
    }

    /// Salva uma cópia do pacote para instalação manual no destino escolhido.
    pub fn save_package(&mut self, path: PathBuf, wake: Wake) {
        if matches!(self.state, UpdateState::Manual { .. })
            && let UpdateState::Manual { package, .. } =
                std::mem::replace(&mut self.state, UpdateState::SavingPackage)
        {
            self.work(wake, move || {
                let saved = package.save_copy(&path).map(|()| path);
                Ok(UpdateState::Manual { package, saved: Some(saved) })
            });
        }
    }

    /// Cancela o trabalho ou descarta o arquivo privado.
    pub fn cancel(&mut self) {
        if matches!(self.state, UpdateState::Ready(_) | UpdateState::Manual { .. }) {
            self.state = UpdateState::Failed(UpdateError::Cancelled);
        } else if matches!(self.state, UpdateState::Checking | UpdateState::Downloading(_)) {
            self.cancel.store(true, Ordering::Release);
        }
    }

    /// A confirmação foi fechada sem resposta: descarta o pacote, como Cancelar.
    pub fn dismiss(&mut self) {
        if matches!(self.state, UpdateState::Ready(_)) {
            self.cancel();
        }
    }

    /// Põe um pacote de mentira à espera da confirmação, para os testes da janela.
    #[cfg(feature = "test-support")]
    pub fn pretend_ready(&mut self) {
        if let Ok(package) = crate::install::VerifiedPackage::pretend() {
            self.state = UpdateState::Ready(Box::new(package));
        }
    }

    /// Processa as respostas e devolve o tempo até a próxima consulta.
    pub fn advance(&mut self, wake: Wake, closing: bool) -> Option<Duration> {
        let now = jiff::Timestamp::now().as_second();
        while let Ok(message) = self.receiver.try_recv() {
            match message {
                Message::Stored(ok) => {
                    self.storage_failed = !ok;
                    self.writing = false;
                    if self.changed {
                        self.persist(wake.clone());
                    }
                }
                Message::Finished(result) => {
                    let result = if self.cancel.load(Ordering::Acquire) {
                        Err(UpdateError::Cancelled)
                    } else {
                        result
                    };
                    if matches!(self.state, UpdateState::Checking) {
                        self.schedule.finish(now, result.as_ref().map(|_| ()).map_err(|e| *e));
                        self.persist(wake.clone());
                    }
                    self.background = false;
                    self.state = result.unwrap_or_else(UpdateState::Failed);
                }
            }
        }
        if closing
            || !self.configured()
            || !matches!(
                self.state,
                UpdateState::Idle
                    | UpdateState::Current
                    | UpdateState::Available(_)
                    | UpdateState::Failed(_)
            )
        {
            return None;
        }
        let wait = self.schedule.wait(now)?;
        if wait.is_zero() {
            self.background = true;
            self.start(None, wake);
            return Some(Duration::from_secs(60));
        }
        // Recalcular o prazo após suspensão ou mudança do relógio.
        Some(wait.min(Duration::from_secs(300)))
    }
}

impl Drop for Updater {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ca_43_weekly_and_manual_checks_should_follow_the_clock() {
        let mut updater = Updater::new(None);
        assert_eq!(updater.schedule.wait(0), None);
        updater.set_weekly(true, Arc::new(|| {}));
        assert_eq!(updater.schedule.wait(0), Some(Duration::ZERO));
        updater.set_weekly(false, Arc::new(|| {}));
        updater.schedule.finish(100, Ok(()));
        assert_eq!(updater.schedule.wait(101), None);
        updater.set_weekly(true, Arc::new(|| {}));
        assert_eq!(updater.schedule.wait(100 + WEEK - 1), Some(Duration::from_secs(1)));
        let bytes = serde_json::to_vec(&updater.schedule).unwrap();
        let mut s: Schedule = serde_json::from_slice(&bytes).unwrap();
        let mut now = WEEK + 200;
        assert_eq!(s.wait(now), Some(Duration::ZERO));
        for hours in [1, 6, 24, 24] {
            s.finish(now, Err(UpdateError::Offline));
            assert_eq!(s.last, Some(100));
            assert_eq!(s.due, now + hours * HOUR);
            now = s.due;
        }
        s.finish(now, Ok(()));
        assert_eq!(s.due, now + WEEK);
        assert_eq!(s.failures, 0);
    }
}
