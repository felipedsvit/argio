//! A conferência de uma entrega, com as instruções que a acompanham (ADR-012).

#![cfg(target_os = "linux")]
#![expect(clippy::unwrap_used, reason = "funções auxiliares de teste ficam fora de `#[test]`")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, id};

const PACKAGE: &str = "argio-0.2.0-amd64.deb";

/// Uma pasta só deste teste, apagada no fim com a chave descartável que está nela.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("entrega-{}", id()));
        fs::create_dir(&folder).unwrap();
        Self(folder)
    }

    /// Uma entrega assinada, como fica para quem só baixou um dos dois pacotes dela.
    fn delivery(&self, name: &str, version: &str) -> PathBuf {
        let folder = self.0.join(name);
        fs::create_dir(&folder).unwrap();
        let package = format!("argio-{version}-amd64.deb");
        fs::write(folder.join(package), format!("conteúdo da versão {version}")).unwrap();
        let other = folder.join(format!("argio-{version}-x86_64.rpm"));
        fs::write(&other, "outro pacote").unwrap();
        self.run(&folder, "sha256sum -- * > SHA256SUMS");
        fs::remove_file(other).unwrap();
        let sign = format!("minisign -S -s ../chave.key -m SHA256SUMS -t 'argio {version}'");
        self.run(&folder, &sign);
        folder
    }

    fn run(&self, folder: &Path, command: &str) {
        let output = Command::new("sh").args(["-c", command]).current_dir(folder).output().unwrap();
        assert!(output.status.success(), "{command}: {output:?}. O `minisign` está instalado?");
    }

    /// O que as instruções de Linux dizem da pasta, para quem quer a versão 0.2.0.
    fn accepts(&self, folder: &Path) -> bool {
        let guide = include_str!("../../../packaging/CONFERIR.md");
        let (_, linux) = guide.split_once("## Linux\n\n```sh\n").unwrap();
        let (block, _) = linux.split_once("```").unwrap();
        let public = fs::read_to_string(self.0.join("chave.pub")).unwrap();
        let block = block
            .replace(concat!("versao=", env!("CARGO_PKG_VERSION")), "versao=0.2.0")
            .replace("cole aqui a chave pública", public.lines().nth(1).unwrap());
        let output = Command::new("sh").args(["-c", &block]).current_dir(folder).output().unwrap();
        output.status.success()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Faltam as instruções de Windows e macOS, que precisam ser seguidas em cada sistema.
#[test]
fn ca_29_only_the_approved_delivery_should_be_accepted() {
    let folder = Folder::new();
    folder.run(&folder.0, "minisign -G -W -p chave.pub -s chave.key");
    let good = folder.delivery("boa", "0.2.0");
    assert!(folder.accepts(&good));

    let changed = folder.delivery("pacote-alterado", "0.2.0");
    fs::write(changed.join(PACKAGE), "outro conteúdo").unwrap();
    assert!(!folder.accepts(&changed));

    // A lista acompanha o pacote trocado, mas a assinatura é da anterior.
    let list = folder.delivery("lista-alterada", "0.2.0");
    fs::write(list.join(PACKAGE), "outro conteúdo").unwrap();
    folder.run(&list, "sha256sum -- *.deb > SHA256SUMS");
    assert!(!folder.accepts(&list));

    // Um pacote antigo, com a lista e a assinatura legítimas dele, apresentado como novo.
    let old = folder.delivery("antiga", "0.1.0");
    assert!(!folder.accepts(&old));
    fs::rename(old.join("argio-0.1.0-amd64.deb"), old.join(PACKAGE)).unwrap();
    assert!(!folder.accepts(&old));
    // O mesmo pacote, agora no meio da entrega nova.
    let mixed = folder.delivery("misturada", "0.2.0");
    fs::copy(old.join(PACKAGE), mixed.join(PACKAGE)).unwrap();
    assert!(!folder.accepts(&mixed));

    let unsigned = folder.delivery("sem-assinatura", "0.2.0");
    fs::remove_file(unsigned.join("SHA256SUMS.minisig")).unwrap();
    assert!(!folder.accepts(&unsigned));

    // Nenhum pacote para conferir também não é aprovação.
    let empty = folder.delivery("sem-pacote", "0.2.0");
    fs::remove_file(empty.join(PACKAGE)).unwrap();
    assert!(!folder.accepts(&empty));
    assert!(folder.accepts(&good), "a recusa vem da alteração, e não da conferência");
}
