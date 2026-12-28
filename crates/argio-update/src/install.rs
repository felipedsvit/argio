//! O ArgIO não substitui o executável em uso nem se eleva.
use super::{InstalledPackage, Result, UpdateError, UpdateOffer};
use UpdateError::{Incompatible, Installer, Invalid};
use semver::Version;
use sha2::{Digest, Sha256};
#[cfg(any(target_os = "linux", windows, test))]
use std::fs;
use std::fs::File;
use std::io;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

pub(crate) fn enabled(format: InstalledPackage) -> bool {
    format != InstalledPackage::Unknown
        && (cfg!(test)
            || option_env!("ARGIO_INSTALL_FORMATS")
                .is_some_and(|s| s.split(',').any(|f| f == format.extension())))
        && (cfg!(target_os = "linux")
            || option_env!("ARGIO_PUBLISHER").is_some_and(|s| !s.is_empty()))
}

pub(crate) fn os_version() -> Result<Version> {
    #[cfg(target_os = "linux")]
    let value = fs::read_to_string("/proc/sys/kernel/osrelease")?;
    #[cfg(target_os = "macos")]
    let value =
        String::from_utf8(Command::new("/usr/bin/sw_vers").arg("-productVersion").output()?.stdout)
            .map_err(|_| Incompatible)?;
    #[cfg(windows)]
    let value = String::from_utf8(
        powershell()?.arg("[Environment]::OSVersion.Version.ToString()").output()?.stdout,
    )
    .map_err(|_| Incompatible)?;
    let mut parts = value.trim().split(['.', '-']);
    let major = parts.next().and_then(|s| s.parse().ok()).ok_or(Incompatible)?;
    let minor = parts.next().and_then(|s| s.parse().ok()).ok_or(Incompatible)?;
    let patch = parts.next().and_then(|s| s.parse().ok()).unwrap_or_default();
    Ok(Version::new(major, minor, patch))
}

/// Prova de que o pacote passou pelas conferências. O diretório privado é
/// removido quando a oferta é descartada ou a preparação falha.
#[derive(Debug)]
pub struct VerifiedPackage {
    folder: TempDir,
    offer: UpdateOffer,
    expires: jiff::Timestamp,
}

impl VerifiedPackage {
    /// O que a pessoa vai confirmar.
    pub fn offer(&self) -> &UpdateOffer {
        &self.offer
    }

    /// Nome sugerido para salvar uma cópia verificada.
    pub fn filename(&self) -> &str {
        &self.offer.package.name
    }

    pub(crate) fn prepare(
        folder: TempDir,
        offer: UpdateOffer,
        expires: jiff::Timestamp,
    ) -> Result<Self> {
        if expires <= jiff::Timestamp::now() {
            return Err(Invalid);
        }
        if !enabled(offer.package.format) || offer.package.format.system() != std::env::consts::OS {
            return Err(Incompatible);
        }
        #[cfg(not(target_os = "linux"))]
        native_check(&folder.path().join(&offer.package.name), offer.package.format)?;
        Ok(Self { folder, offer, expires })
    }

    /// Pacote sem arquivo, que só serve para mostrar a confirmação.
    #[cfg(feature = "test-support")]
    pub(crate) fn pretend() -> Result<Self> {
        let package = crate::Package {
            os: std::env::consts::OS.into(),
            arch: std::env::consts::ARCH.into(),
            format: InstalledPackage::AppImage,
            minimum: semver::Version::new(1, 0, 0),
            name: "argio-9.9.9-x86_64.AppImage".into(),
            size: 1,
            sha256: String::new(),
        };
        let offer = UpdateOffer {
            version: semver::Version::new(9, 9, 9),
            notes: Default::default(),
            package,
            sums_sha256: String::new(),
        };
        Ok(Self { folder: TempDir::new()?, offer, expires: jiff::Timestamp::MAX })
    }

    pub(crate) fn needs_manual_installation(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            match self.offer.package.format {
                InstalledPackage::Deb => !package_handler("application/vnd.debian.binary-package"),
                InstalledPackage::Rpm => !package_handler("application/x-rpm"),
                InstalledPackage::AppImage
                | InstalledPackage::Msi
                | InstalledPackage::Zip
                | InstalledPackage::Dmg
                | InstalledPackage::Unknown => false,
            }
        }
        #[cfg(not(target_os = "linux"))]
        false
    }

    pub(crate) fn save_copy(&self, destination: &Path) -> Result<()> {
        let path = self.verified_path()?;
        let folder = destination.parent().ok_or(UpdateError::Storage)?;
        let mut copy = tempfile::NamedTempFile::new_in(folder)?;
        io::copy(&mut File::open(path)?, &mut copy)?;
        recheck(copy.path(), &self.offer)?;
        #[cfg(target_os = "linux")]
        if self.offer.package.format == InstalledPackage::AppImage {
            use std::os::unix::fs::PermissionsExt;
            copy.as_file().set_permissions(fs::Permissions::from_mode(0o700))?;
        }
        copy.as_file().sync_all()?;
        copy.persist_noclobber(destination).map_err(|_| UpdateError::Storage)?;
        Ok(())
    }

    fn verified_path(&self) -> Result<std::path::PathBuf> {
        if self.expires <= jiff::Timestamp::now() {
            return Err(Invalid);
        }
        let path = self.folder.path().join(self.filename());
        recheck(&path, &self.offer)?;
        Ok(path)
    }

    /// Devolve o pacote quando o sistema não o recebe, para permitir salvá-lo manualmente.
    pub(crate) fn install(self) -> Result<Option<Self>> {
        let format = self.offer.package.format;
        if format != InstalledPackage::current() {
            return Err(Invalid);
        }
        let path = self.verified_path()?;
        if self.needs_manual_installation() {
            return Ok(Some(self));
        }
        #[cfg(target_os = "macos")]
        native_check(&path, format)?;
        match format {
            #[cfg(target_os = "linux")]
            InstalledPackage::AppImage => {
                let current = std::env::var_os("APPIMAGE")
                    .map(std::path::PathBuf::from)
                    .filter(|p| p.is_absolute() && p.is_file())
                    .ok_or(Installer)?;
                let folder = current.parent().ok_or(Installer)?;
                let target = folder.join(&self.offer.package.name);
                if target.try_exists()? {
                    recheck(&target, &self.offer)?;
                } else {
                    stage_image(&path, folder, &self.offer)?;
                }
                return if launch(Command::new("/usr/bin/xdg-open").arg(folder)).is_ok() {
                    Ok(None)
                } else {
                    Ok(Some(self))
                };
            }
            #[cfg(target_os = "linux")]
            InstalledPackage::Deb | InstalledPackage::Rpm => {
                if launch(Command::new("/usr/bin/xdg-open").arg(&path)).is_err() {
                    return Ok(Some(self));
                }
            }
            #[cfg(windows)]
            InstalledPackage::Msi => {
                authenticode(&path)?;
                launch(Command::new(system()?.join("msiexec.exe")).arg("/i").arg(&path))?;
            }
            #[cfg(windows)]
            InstalledPackage::Zip => {
                let extracted = extract(&path, authenticode)?;
                launch(Command::new(system()?.join("../explorer.exe")).arg(extracted.path()))?;
                let _ = extracted.keep();
                return Ok(None);
            }
            #[cfg(target_os = "macos")]
            InstalledPackage::Dmg => {
                launch(Command::new("/usr/bin/open").arg(&path))?;
            }
            #[cfg(not(target_os = "linux"))]
            InstalledPackage::AppImage | InstalledPackage::Deb | InstalledPackage::Rpm => {
                return Err(Incompatible);
            }
            #[cfg(not(windows))]
            InstalledPackage::Msi | InstalledPackage::Zip => return Err(Incompatible),
            #[cfg(not(target_os = "macos"))]
            InstalledPackage::Dmg => return Err(Incompatible),
            InstalledPackage::Unknown => return Err(Incompatible),
        }
        // O instalador ainda precisa do arquivo depois que o ArgIO sair.
        let _ = self.folder.keep();
        Ok(None)
    }
}

/// A associação pode apontar para um arquivador. Só entregar a um gerenciador de pacotes.
#[cfg(target_os = "linux")]
fn package_handler(mime: &str) -> bool {
    let Ok(result) = Command::new("/usr/bin/xdg-mime").args(["query", "default", mime]).output()
    else {
        return false;
    };
    let Ok(name) = std::str::from_utf8(&result.stdout) else { return false };
    let name = name.trim();
    if !result.status.success()
        || !name.ends_with(".desktop")
        || Path::new(name).file_name().is_none_or(|file| file != name)
    {
        return false;
    }
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::home_dir().map(|p| p.join(".local/share")));
    let data_dirs = std::env::var_os("XDG_DATA_DIRS")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    data_home
        .into_iter()
        .chain(std::env::split_paths(&data_dirs))
        .filter(|dir| dir.is_absolute())
        .find_map(|dir| fs::read_to_string(dir.join("applications").join(name)).ok())
        .is_some_and(|entry| is_package_manager(&entry))
}

#[cfg(target_os = "linux")]
fn is_package_manager(entry: &str) -> bool {
    entry
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != "[Desktop Entry]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.strip_prefix("Categories="))
        .flat_map(|categories| categories.split(';'))
        .any(|category| category == "PackageManager")
}

fn launch(command: &mut Command) -> Result<()> {
    #[cfg(windows)]
    {
        command.spawn().map_err(|_| Installer)?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        if command.status().is_ok_and(|s| s.success()) { Ok(()) } else { Err(Installer) }
    }
}

pub(crate) fn recheck(path: &Path, offer: &UpdateOffer) -> Result<()> {
    if !path.symlink_metadata()?.is_file() {
        return Err(Invalid);
    }
    let mut file = File::open(path)?;
    let mut hash = Sha256::new();
    use io::Read;
    if file.metadata()?.len() != offer.size() {
        return Err(Invalid);
    }
    let mut buffer = [0; 32768];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    if crate::hex(&hash.finalize()) != offer.package.sha256 {
        return Err(Invalid);
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub(crate) fn stage_image(path: &Path, folder: &Path, offer: &UpdateOffer) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut tmp = tempfile::NamedTempFile::new_in(folder)?;
    io::copy(&mut File::open(path)?, &mut tmp)?;
    tmp.as_file().sync_all()?;
    recheck(tmp.path(), offer)?;
    tmp.as_file().set_permissions(fs::Permissions::from_mode(0o700))?;
    tmp.persist_noclobber(folder.join(&offer.package.name)).map_err(|_| Installer)?;
    Ok(())
}

#[cfg(windows)]
fn system() -> Result<std::path::PathBuf> {
    std::env::var_os("SystemRoot")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("System32"))
        .ok_or(Installer)
}

#[cfg(windows)]
fn powershell() -> Result<Command> {
    let mut command = Command::new(system()?.join("WindowsPowerShell/v1.0/powershell.exe"));
    command.args(["-NoProfile", "-NonInteractive", "-Command"]);
    Ok(command)
}

#[cfg(windows)]
fn authenticode(path: &Path) -> Result<()> {
    let publisher = option_env!("ARGIO_PUBLISHER").ok_or(Invalid)?;
    let result = powershell()?
        .env("ARGIO_ASSET", path)
        .env("ARGIO_PIN", publisher)
        .arg(
            r#"
        $ErrorActionPreference = 'Stop'
        $s = Get-AuthenticodeSignature -LiteralPath $env:ARGIO_ASSET
        if ($s.Status -ne 'Valid' -or $s.SignatureType -ne 'Authenticode') { exit 1 }
        $hash = [Security.Cryptography.SHA256]::Create().ComputeHash($s.SignerCertificate.RawData)
        if ([BitConverter]::ToString($hash).Replace('-','') -ne $env:ARGIO_PIN) { exit 1 }
    "#,
        )
        .status()?;
    if result.success() { Ok(()) } else { Err(Invalid) }
}

/// O ZIP portátil é plano. Recusar links, nomes especiais, entradas duplicadas e expansão excessiva.
#[cfg(any(windows, test))]
fn extract(path: &Path, verify: impl Fn(&Path) -> Result<()>) -> Result<TempDir> {
    use std::io::Read;
    const FILES: [&str; 5] = [
        "argio.exe",
        "argio-desktop.exe",
        "argio.package",
        "AVISOS.md",
        "LICENCAS-DE-TERCEIROS.txt",
    ];
    let mut zip = zip::ZipArchive::new(File::open(path)?).map_err(|_| Invalid)?;
    if zip.len() != FILES.len() {
        return Err(Invalid);
    }
    zip.validate_header_consistency().map_err(|_| Invalid)?;
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    let folder = builder
        .prefix("ArgIO-")
        .tempdir_in(path.parent().and_then(Path::parent).ok_or(Installer)?)?;
    let mut remaining = 512 * 1024 * 1024_u64;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|_| Invalid)?;
        let name = entry.name().map_err(|_| Invalid)?.into_owned();
        if !entry.is_file()
            || entry.is_symlink()
            || entry.size() > remaining
            || !FILES.contains(&name.as_str())
        {
            return Err(Invalid);
        }
        let mut out = File::create_new(folder.path().join(&name))?;
        let size = entry.size();
        if io::copy(&mut (&mut entry).take(size + 1), &mut out)? != size {
            return Err(Invalid);
        }
        remaining -= size;
    }
    for exe in ["argio.exe", "argio-desktop.exe"] {
        verify(&folder.path().join(exe))?;
    }
    if fs::read_to_string(folder.path().join("argio.package"))?.trim() != "zip" {
        return Err(Invalid);
    }
    Ok(folder)
}

#[cfg(windows)]
fn native_check(path: &Path, format: InstalledPackage) -> Result<()> {
    if format == InstalledPackage::Zip {
        drop(extract(path, authenticode)?);
        Ok(())
    } else {
        authenticode(path)
    }
}

#[cfg(target_os = "macos")]
fn native_check(path: &Path, _: InstalledPackage) -> Result<()> {
    let team = option_env!("ARGIO_PUBLISHER").ok_or(Invalid)?;
    if team.len() != 10 || !team.bytes().all(|c| c.is_ascii_alphanumeric()) {
        return Err(Invalid);
    }
    let mount = tempfile::tempdir()?;
    let assess = |command: &mut Command| -> Result<()> {
        let output = command.output()?;
        if output.status.success()
            && String::from_utf8_lossy(&output.stderr).contains("source=Notarized Developer ID")
        {
            Ok(())
        } else {
            Err(Invalid)
        }
    };
    assess(
        Command::new("/usr/sbin/spctl")
            .args(["--assess", "-vv", "--type", "open", "--context", "context:primary-signature"])
            .arg(path),
    )?;
    let hdi = "/usr/bin/hdiutil";
    launch(
        Command::new(hdi)
            .args(["attach", "-readonly", "-nobrowse", "-noautoopen", "-mountpoint"])
            .arg(mount.path())
            .arg(path),
    )?;
    let app = mount.path().join("ArgIO.app");
    let result = (|| {
        if !app.symlink_metadata()?.is_dir() {
            return Err(Invalid);
        }
        let requirement =
            format!("anchor apple generic and certificate leaf[subject.OU] = \"{team}\"");
        launch(
            Command::new("/usr/bin/codesign")
                .args(["--verify", "--strict", "--deep", "-R"])
                .arg(requirement)
                .arg(&app),
        )
        .map_err(|_| Invalid)?;
        assess(
            Command::new("/usr/sbin/spctl")
                .args(["--assess", "-vv", "--type", "execute"])
                .arg(&app),
        )
    })();
    launch(Command::new(hdi).arg("detach").arg(mount.path()))?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, io::Write};

    #[cfg(target_os = "linux")]
    #[test]
    fn ca_48_only_package_managers_receive_installers() {
        assert!(is_package_manager(
            "[Desktop Entry]\nName=Software\nCategories=System;PackageManager;\n"
        ));
        assert!(!is_package_manager(
            "[Desktop Entry]\nName=Archive\nCategories=Utility;Archiving;\n"
        ));
        assert!(!is_package_manager(
            "[Desktop Entry]\nName=Archive\n[Desktop Action Explore]\nCategories=PackageManager;\n"
        ));
    }

    #[test]
    fn ca_48_zip_checks_both_executables_and_refuses_unexpected_entries() {
        let parent = tempfile::tempdir().unwrap();
        let download = tempfile::tempdir_in(parent.path()).unwrap();
        let path = download.path().join("argio.zip");
        let write_zip = |extra| {
            let mut writer = zip::ZipWriter::new(File::create(&path).unwrap());
            for name in ["argio.exe", "argio-desktop.exe", "argio.package", "AVISOS.md", extra] {
                writer.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
                writer.write_all(b"zip\n").unwrap();
            }
            writer.finish().unwrap();
        };
        write_zip("LICENCAS-DE-TERCEIROS.txt");
        let verified = RefCell::new(Vec::new());
        let installed = extract(&path, |exe| {
            verified.borrow_mut().push(exe.file_name().unwrap().to_owned());
            Ok(())
        })
        .unwrap();
        assert_eq!(verified.into_inner(), ["argio.exe", "argio-desktop.exe"]);
        assert!(installed.path().join("AVISOS.md").is_file());
        assert_eq!(extract(&path, |_| Err(Invalid)).unwrap_err(), Invalid);
        drop(installed);
        write_zip("../outside.txt");
        assert_eq!(extract(&path, |_| panic!("unexpected verification")).unwrap_err(), Invalid);
        assert!(!parent.path().join("outside.txt").exists());
        assert_eq!(parent.path().read_dir().unwrap().count(), 1);
    }
}
