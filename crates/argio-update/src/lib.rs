//! Canal estável do ArgIO. Não recebe documentos, caminhos de projetos nem dados do editor.

mod channel;
mod install;
mod service;

pub use install::VerifiedPackage;
pub use service::{UpdateState, Updater, Wake};

use UpdateError::{Incompatible, Invalid};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Falhas seguras para apresentar na interface, sem URLs nem caminhos locais.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum UpdateError {
    /// Faltam as âncoras de confiança da compilação.
    #[error("channel not configured")]
    Unconfigured,
    /// Sem conexão ou tempo esgotado.
    #[error("offline")]
    Offline,
    /// O servidor não entregou todos os bytes.
    #[error("transfer interrupted")]
    Transfer,
    /// Recusa de assinatura, validade, versão ou integridade.
    #[error("untrusted update")]
    Invalid,
    /// Não há pacote compatível.
    #[error("incompatible package")]
    Incompatible,
    /// Não foi possível gravar o estado ou preparar os arquivos.
    #[error("storage unavailable")]
    Storage,
    /// A pessoa cancelou.
    #[error("cancelled")]
    Cancelled,
    /// Falha ao entregar o pacote ao sistema.
    #[error("installer unavailable")]
    Installer,
}

impl From<std::io::Error> for UpdateError {
    fn from(_: std::io::Error) -> Self {
        Self::Storage
    }
}

type Result<T> = std::result::Result<T, UpdateError>;

/// Formato da instalação. O mesmo executável Linux entra em três formatos.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum InstalledPackage {
    /// Debian.
    Deb,
    /// Fedora.
    Rpm,
    /// Linux portátil.
    AppImage,
    /// Windows Installer.
    Msi,
    /// Windows portátil.
    Zip,
    /// macOS.
    Dmg,
    /// Desenvolvimento ou origem desconhecida. Só consulta.
    Unknown,
}

impl InstalledPackage {
    /// Identifica o pacote pelo executável real e pelo registro local do sistema.
    pub fn current() -> Self {
        let Ok(exe) = std::env::current_exe() else {
            return Self::Unknown;
        };
        #[cfg(target_os = "linux")]
        {
            if let Some(dir) = std::env::var_os("APPDIR")
                && Path::new(&dir).join("usr/bin/argio-desktop") == exe
                && std::env::var_os("APPIMAGE").is_some()
            {
                return Self::AppImage;
            }
            if exe != Path::new("/usr/bin/argio-desktop") {
                return Self::Unknown;
            }
            if fs::read_to_string("/var/lib/dpkg/info/argio.list")
                .is_ok_and(|list| list.lines().any(|line| Path::new(line) == exe))
            {
                return Self::Deb;
            }
            if std::process::Command::new("/usr/bin/rpm")
                .args(["-qf", "--qf", "%{NAME}"])
                .arg(exe)
                .output()
                .is_ok_and(|out| out.status.success() && out.stdout == b"argio")
            {
                return Self::Rpm;
            }
            Self::Unknown
        }
        #[cfg(not(target_os = "linux"))]
        {
            let marker = exe
                .parent()
                .and_then(|folder| fs::read_to_string(folder.join("argio.package")).ok());
            match (std::env::consts::OS, marker.as_deref().map(str::trim)) {
                ("windows", Some("msi")) => Self::Msi,
                ("windows", Some("zip")) => Self::Zip,
                ("macos", Some("dmg")) => Self::Dmg,
                _ => Self::Unknown,
            }
        }
    }

    /// Nome da extensão usada na distribuição.
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Deb => "deb",
            Self::Rpm => "rpm",
            Self::AppImage => "AppImage",
            Self::Msi => "msi",
            Self::Zip => "zip",
            Self::Dmg => "dmg",
            Self::Unknown => "",
        }
    }

    const fn system(self) -> &'static str {
        match self {
            Self::Deb | Self::Rpm | Self::AppImage => "linux",
            Self::Msi | Self::Zip => "windows",
            Self::Dmg => "macos",
            Self::Unknown => "",
        }
    }
}

/// Alvo `stable.json`, autenticado pelo TUF.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema: u32,
    version: Version,
    notes: BTreeMap<String, String>,
    sums_sha256: String,
    packages: Vec<Package>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Package {
    os: String,
    arch: String,
    format: InstalledPackage,
    minimum: Version,
    name: String,
    size: u64,
    sha256: String,
}

/// Versão autenticada e compatível. Não autoriza a execução do pacote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateOffer {
    version: Version,
    notes: BTreeMap<String, String>,
    package: Package,
    sums_sha256: String,
}

impl UpdateOffer {
    /// Versão estável.
    pub fn version(&self) -> &Version {
        &self.version
    }
    /// Tamanho exato em bytes.
    pub fn size(&self) -> u64 {
        self.package.size
    }
    /// Notas em texto simples no idioma da janela.
    pub fn notes(&self, language: &str) -> &str {
        self.notes.get(language).or_else(|| self.notes.get("en")).map_or("", String::as_str)
    }
}

fn digest(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn hash_valid(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn filename_valid(s: &str) -> bool {
    (1..=160).contains(&s.len())
        && !s.starts_with('.')
        && !s.contains("..")
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

const MAX_MANIFEST: usize = 128 * 1024;

impl Manifest {
    fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_MANIFEST {
            return Err(Invalid);
        }
        let m: Self = serde_json::from_slice(bytes).map_err(|_| Invalid)?;
        if m.schema != 1
            || !m.version.pre.is_empty()
            || !m.version.build.is_empty()
            || !hash_valid(&m.sums_sha256)
            || m.packages.is_empty()
            || m.packages.len() > 32
            || ["pt-BR", "es", "en"].iter().any(|key| {
                m.notes.get(*key).is_none_or(|s| {
                    s.trim().is_empty()
                        || s.len() > 8192
                        || s.chars().any(|c| c.is_control() && c != '\n')
                })
            })
        {
            return Err(Invalid);
        }
        for (i, p) in m.packages.iter().enumerate() {
            if p.format == InstalledPackage::Unknown
                || p.os != p.format.system()
                || !matches!(p.arch.as_str(), "x86_64" | "aarch64" | "universal")
                || p.arch == "universal" && p.os != "macos"
                || !p.minimum.pre.is_empty()
                || !p.minimum.build.is_empty()
                || !(1..=2_147_483_648).contains(&p.size)
                || !hash_valid(&p.sha256)
                || !filename_valid(&p.name)
                || !p.name.starts_with(&format!("argio-{}-", m.version))
                || !p.name.ends_with(&format!(".{}", p.format.extension()))
                || m.packages[..i]
                    .iter()
                    .any(|q| q.name == p.name || q.arch == p.arch && q.format == p.format)
            {
                return Err(Invalid);
            }
        }
        Ok(m)
    }

    fn select(
        self,
        installed: &Version,
        previous: Option<&Version>,
        format: InstalledPackage,
        os: &str,
        arch: &str,
        system: &Version,
    ) -> Result<Option<UpdateOffer>> {
        if self.version < *installed || previous.is_some_and(|v| self.version < *v) {
            return Err(Invalid);
        }
        if self.version == *installed {
            return Ok(None);
        }
        let package = self
            .packages
            .into_iter()
            .filter(|p| {
                p.os == os
                    && p.minimum <= *system
                    && (p.arch == arch
                        || p.arch == "universal" && matches!(arch, "aarch64" | "x86_64"))
                    && (format == InstalledPackage::Unknown || p.format == format)
            })
            .min_by_key(|p| p.arch != arch)
            .ok_or(Incompatible)?;
        Ok(Some(UpdateOffer {
            version: self.version,
            notes: self.notes,
            package,
            sums_sha256: self.sums_sha256,
        }))
    }
}

/// Diz se o catálogo pode suceder o publicado: versão maior, ou os mesmos bytes.
///
/// O cliente guarda o hash do catálogo aceito e recusa outro para a mesma versão.
pub fn validate_successor(previous: &[u8], next: &[u8]) -> bool {
    match (Manifest::parse(previous), Manifest::parse(next)) {
        (Ok(old), Ok(new)) => new.version > old.version || previous == next,
        _ => false,
    }
}

/// Confere o contrato do alvo antes da publicação. A autenticidade é conferida à parte.
pub fn validate_manifest(bytes: &[u8]) -> bool {
    Manifest::parse(bytes).is_ok()
}

fn atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let folder = path.parent().ok_or(UpdateError::Storage)?;
    fs::create_dir_all(folder)?;
    let mut tmp = tempfile::NamedTempFile::new_in(folder)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|_| UpdateError::Storage)?;
    #[cfg(unix)]
    fs::File::open(folder)?.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests;

/// Confere a aprovação offline e os pacotes finais antes de assinar o catálogo TUF.
///
/// # Errors
/// Recusa qualquer divergência entre catálogo, assinatura, lista e arquivos.
pub fn verify_delivery(bytes: &[u8], folder: &Path, key: &str) -> Result<()> {
    let manifest = Manifest::parse(bytes)?;
    let sums = fs::read(folder.join("SHA256SUMS"))?;
    let signature = fs::read(folder.join("SHA256SUMS.minisig"))?;
    for package in manifest.packages {
        let path = folder.join(&package.name);
        let offer = UpdateOffer {
            version: manifest.version.clone(),
            notes: BTreeMap::new(),
            package,
            sums_sha256: manifest.sums_sha256.clone(),
        };
        channel::approve(key, &offer, &sums, &signature)?;
        install::recheck(&path, &offer)?;
    }
    Ok(())
}

#[cfg(test)]
mod successor_tests {
    use super::validate_successor;

    #[test]
    fn successor_should_raise_the_version_or_repeat_the_bytes() {
        let published = include_str!("../../../fuzz/seeds/update.json");
        let notes = published.replace("\"New\"", "\"Other\"");
        let newer = published.replace("1.0.0", "1.0.1");
        let older = published.replace("1.0.0", "0.9.0");
        assert!(notes != published && newer != published && older != published);
        let accepts = |next: &str| validate_successor(published.as_bytes(), next.as_bytes());
        assert!(accepts(published) && accepts(&newer));
        assert!(!accepts(&notes) && !accepts(&older));
    }
}
