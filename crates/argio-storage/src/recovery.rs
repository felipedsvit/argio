//! Cópias de recuperação, para o trabalho que ainda não foi salvo.
//!
//! Cada sessão mantém na pasta de recuperação uma cópia `<id>.aio-recovery` e uma trava
//! `<id>.lock`. O sistema solta a trava quando o processo termina, mesmo à força. Uma cópia cuja
//! trava pode ser obtida foi abandonada.

use crate::atomic_write::replace;
use crate::disk::Disk;
use crate::fingerprint::Fingerprint;
use crate::format::{self, MAX_BYTES, ReadError, WriteError};
use argio_domain::Document;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const COPY: &str = "aio-recovery";
const LOCK: &str = "lock";
const CURRENT: u64 = 1;

/// Espaço para os dados que acompanham o documento.
const ENVELOPE_BYTES: usize = 64 * 1024;

/// Maior caminho de origem guardado. No pior caso, cada byte ocupa seis em JSON, e o resultado
/// ainda cabe em [`ENVELOPE_BYTES`].
const MAX_PATH_BYTES: usize = 8 * 1024;

/// Identificador de uma sessão de edição: de 1 a 64 letras ASCII, dígitos ou hifens.
///
/// Quem cria a sessão deve gerar um valor que nunca se repita.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SessionId(String);

/// O texto não serve como [`SessionId`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a session id has 1 to 64 ASCII letters, digits or hyphens")]
pub struct SessionIdError;

impl SessionId {
    /// O identificador como texto.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn file(&self, folder: &Path, extension: &str) -> PathBuf {
        folder.join(format!("{self}.{extension}"))
    }
}

impl TryFrom<&str> for SessionId {
    type Error = SessionIdError;

    fn try_from(text: &str) -> Result<Self, SessionIdError> {
        let allowed = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
        if (1..=64).contains(&text.len()) && text.bytes().all(allowed) {
            Ok(Self(text.to_owned()))
        } else {
            Err(SessionIdError)
        }
    }
}

impl fmt::Display for SessionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Arquivo travado até o valor ser descartado ou o processo terminar.
#[derive(Debug)]
struct Lock(File);

impl Lock {
    fn acquire(file: File) -> io::Result<Self> {
        file.try_lock()?;
        Ok(Self(file))
    }
}

impl Drop for Lock {
    /// Fechar o arquivo não basta: em Unix, um processo filho em criação herda a trava por
    /// instantes e a manteria.
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// O arquivo de projeto em que uma sessão trabalhava.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    /// Onde o projeto foi aberto ou salvo.
    pub path: PathBuf,
    /// O conteúdo que o aplicativo leu ou gravou por último.
    pub fingerprint: Fingerprint,
}

/// Falha ao gravar ou ler uma cópia de recuperação.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum RecoveryError {
    /// A cópia não pôde ser lida ou gravada.
    #[error("could not access the recovery copy")]
    Io(#[from] io::Error),
    /// O documento não pôde ser convertido.
    #[error(transparent)]
    Encode(#[from] WriteError),
    /// A cópia passa do tamanho permitido.
    #[error("recovery copy has more than the allowed size")]
    TooLarge,
    /// A cópia não segue o formato de recuperação.
    #[error("malformed recovery copy")]
    Malformed(#[source] serde_json::Error),
    /// O arquivo não é a cópia desta sessão.
    #[error("not a recovery copy of this session")]
    NotACopy,
    /// A cópia foi gravada por uma versão mais nova do aplicativo.
    #[error("recovery version {0} is newer than this application")]
    FutureVersion(u64),
    /// O projeto dentro da cópia foi recusado.
    #[error(transparent)]
    Content(#[from] ReadError),
}

/// Lido antes do restante, para que uma versão futura não pareça uma cópia corrompida.
#[derive(Deserialize)]
struct Header {
    format: String,
    version: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope<'a> {
    format: String,
    version: u64,
    session: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    origin: Option<OriginDto>,
    /// Segundos desde 1970, em UTC.
    saved_at: u64,
    #[serde(borrow)]
    document: &'a RawValue,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OriginDto {
    path: String,
    sha256: Fingerprint,
}

/// A sessão de edição em andamento, dona de uma cópia de recuperação.
///
/// Descartar o valor sem chamar [`finish`](Self::finish) mantém a cópia, que passa a ser oferecida
/// por [`abandoned`].
#[derive(Debug)]
#[must_use]
pub struct RecoverySession {
    folder: PathBuf,
    id: SessionId,
    lock: Lock,
}

impl RecoverySession {
    /// Reserva o identificador na pasta de recuperação, que é criada se não existir.
    ///
    /// # Errors
    ///
    /// Falha com [`io::ErrorKind::AlreadyExists`] se o identificador já tiver sido usado. Também
    /// falha se a pasta não aceitar arquivos ou travas.
    pub fn start(folder: &Path, id: SessionId) -> io::Result<Self> {
        fs::create_dir_all(folder)?;
        let path = id.file(folder, LOCK);
        let file = OpenOptions::new().write(true).create_new(true).open(&path)?;
        match Lock::acquire(file) {
            Ok(lock) => Ok(Self { folder: folder.to_owned(), id, lock }),
            Err(error) => {
                let _ = fs::remove_file(&path);
                Err(error)
            }
        }
    }

    /// Substitui a cópia desta sessão, com gravação atômica.
    ///
    /// A origem é omitida se o caminho não for texto Unicode ou passar de 8 KiB. O documento
    /// recuperado é então tratado como nunca salvo.
    ///
    /// # Errors
    ///
    /// Em caso de falha, a cópia anterior continua válida. Também é falha o sistema não confirmar
    /// a gravação no dispositivo.
    pub fn save<D: Disk>(
        &self,
        disk: &D,
        document: &Document,
        origin: Option<&Origin>,
        now: SystemTime,
    ) -> Result<(), RecoveryError> {
        let document = format::write(document)?;
        let envelope = Envelope {
            format: COPY.to_owned(),
            version: CURRENT,
            session: self.id.to_string(),
            origin: origin.and_then(|origin| {
                let path = origin.path.to_str().filter(|path| path.len() <= MAX_PATH_BYTES)?;
                Some(OriginDto { path: path.to_owned(), sha256: origin.fingerprint })
            }),
            saved_at: now.duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs()),
            document: serde_json::from_slice(&document).map_err(WriteError::from)?,
        };
        let bytes = serde_json::to_vec(&envelope).map_err(WriteError::from)?;
        match replace(disk, &self.id.file(&self.folder, COPY), &bytes)? {
            Some(unconfirmed) => Err(unconfirmed.into()),
            None => Ok(()),
        }
    }

    /// Apaga a cópia, depois que o projeto foi salvo. A sessão continua.
    ///
    /// # Errors
    ///
    /// Falha se a cópia existir e não puder ser apagada.
    pub fn clear(&self) -> io::Result<()> {
        remove_if_present(&self.id.file(&self.folder, COPY))
    }

    /// Encerra a sessão e apaga a cópia. Chamar depois de salvar ou de o usuário descartar as
    /// alterações.
    ///
    /// # Errors
    ///
    /// Falha se a cópia ou a trava não puder ser apagada.
    pub fn finish(self) -> io::Result<()> {
        remove_pair(&self.folder, &self.id, self.lock)
    }
}

/// Conteúdo de uma cópia de recuperação.
#[derive(Debug)]
pub struct RecoveredCopy {
    /// O projeto, que ainda precisa passar pelo catálogo.
    pub document: Document,
    /// O arquivo em que a sessão trabalhava, se já tivesse sido salvo.
    pub origin: Option<Origin>,
    /// Quando a cópia foi gravada.
    pub saved_at: SystemTime,
}

/// Cópia de uma sessão que terminou sem [`RecoverySession::finish`].
///
/// Enquanto o valor existir, nenhuma outra janela oferece a mesma cópia. Descartá-lo mantém a
/// cópia para a próxima vez.
#[derive(Debug)]
#[must_use]
pub struct Abandoned {
    folder: PathBuf,
    id: SessionId,
    lock: Lock,
    content: Result<RecoveredCopy, RecoveryError>,
}

impl Abandoned {
    /// A sessão que gravou a cópia.
    #[must_use]
    pub fn id(&self) -> &SessionId {
        &self.id
    }

    /// O conteúdo, ou o motivo pelo qual a cópia não pode ser usada.
    ///
    /// # Errors
    ///
    /// [`RecoveryError`] não impede as outras cópias de serem recuperadas.
    pub fn content(&self) -> Result<&RecoveredCopy, &RecoveryError> {
        self.content.as_ref()
    }

    /// Apaga a cópia. Depois de uma recuperação, chamar somente quando a nova sessão já tiver
    /// gravado a própria cópia ou salvado o projeto.
    ///
    /// # Errors
    ///
    /// Falha se a cópia ou a trava não puder ser apagada.
    pub fn discard(self) -> io::Result<()> {
        remove_pair(&self.folder, &self.id, self.lock)
    }
}

/// Procura cópias de sessões encerradas, em ordem de identificador.
///
/// Cópias de janelas abertas e arquivos que não pertencem ao ArgIO são ignorados. Uma cópia
/// inválida entra na lista com o motivo em [`Abandoned::content`].
///
/// # Errors
///
/// Falha se a pasta existir e não puder ser listada.
pub fn abandoned<D: Disk>(disk: &D, folder: &Path) -> io::Result<Vec<Abandoned>> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut ids = Vec::new();
    for entry in entries {
        let name = entry?.file_name();
        let id = name.to_str().and_then(|name| name.strip_suffix(COPY)?.strip_suffix('.'));
        ids.extend(id.and_then(|id| SessionId::try_from(id).ok()));
    }
    ids.sort_unstable();
    Ok(ids.into_iter().filter_map(|id| take_over(disk, folder, id)).collect())
}

/// Obtém a trava de uma sessão encerrada e lê a cópia. `None` se ela tiver dono ou já não existir.
fn take_over<D: Disk>(disk: &D, folder: &Path, id: SessionId) -> Option<Abandoned> {
    let path = id.file(folder, LOCK);
    let file = OpenOptions::new().write(true).create(true).truncate(false).open(&path).ok()?;
    let lock = Lock::acquire(file).ok()?;
    let content = read(disk, folder, &id);
    // Outra janela pode ter descartado a cópia entre a listagem e a obtenção da trava.
    if let Err(RecoveryError::Io(error)) = &content
        && error.kind() == io::ErrorKind::NotFound
    {
        drop(lock);
        let _ = fs::remove_file(&path);
        return None;
    }
    Some(Abandoned { folder: folder.to_owned(), id, lock, content })
}

fn read<D: Disk>(disk: &D, folder: &Path, id: &SessionId) -> Result<RecoveredCopy, RecoveryError> {
    const LIMIT: usize = MAX_BYTES + ENVELOPE_BYTES;
    let bytes = disk.read(&id.file(folder, COPY), LIMIT + 1)?;
    if bytes.len() > LIMIT {
        return Err(RecoveryError::TooLarge);
    }
    let header: Header = serde_json::from_slice(&bytes).map_err(RecoveryError::Malformed)?;
    if header.format != COPY || header.version == 0 {
        return Err(RecoveryError::NotACopy);
    }
    if header.version > CURRENT {
        return Err(RecoveryError::FutureVersion(header.version));
    }
    let envelope: Envelope<'_> =
        serde_json::from_slice(&bytes).map_err(RecoveryError::Malformed)?;
    if envelope.session != id.as_str() {
        return Err(RecoveryError::NotACopy);
    }
    Ok(RecoveredCopy {
        document: format::read(envelope.document.get().as_bytes())?,
        origin: envelope
            .origin
            .map(|origin| Origin { path: origin.path.into(), fingerprint: origin.sha256 }),
        saved_at: UNIX_EPOCH
            .checked_add(Duration::from_secs(envelope.saved_at))
            .unwrap_or(UNIX_EPOCH),
    })
}

/// Apaga primeiro a cópia: uma trava sem cópia é inofensiva, e o contrário seria oferecido.
fn remove_pair(folder: &Path, id: &SessionId, lock: Lock) -> io::Result<()> {
    remove_if_present(&id.file(folder, COPY))?;
    drop(lock);
    remove_if_present(&id.file(folder, LOCK))
}

fn remove_if_present(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}
