//! Prepara uma árvore de publicação local. Não cria tags nem publica arquivos.
use aws_lc_rs::rand::SystemRandom;
use clap::{Parser, Subcommand};
use jiff::Timestamp;
use std::fs;
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};
use tough::editor::{
    RepositoryEditor,
    signed::{PathExists, SignedRole},
};
use tough::key_source::{KeySource, LocalKeySource};
use tough::schema::{KeyHolder, Root, Signed, Timestamp as Stamp};
use tough::{IntoVec, TargetName};

#[derive(Parser)]
struct Arguments {
    /// Raiz pública obtida por canal independente.
    #[arg(long)]
    root: PathBuf,
    /// Pasta de preparação local do canal.
    #[arg(long)]
    output: PathBuf,
    /// Chave exclusiva para o timestamp.
    #[arg(long)]
    timestamp_key: Option<PathBuf>,
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Confere e assina uma nova entrega.
    Release {
        /// Pasta de arquivos finais com SHA256SUMS e assinatura.
        #[arg(long)]
        assets: PathBuf,
        /// Catálogo com versão, notas e compatibilidade dos pacotes.
        #[arg(long)]
        catalog: PathBuf,
        /// Chave pública Minisign em base64.
        #[arg(long)]
        public_key: String,
        #[arg(long)]
        targets_key: PathBuf,
        #[arg(long)]
        snapshot_key: PathBuf,
        /// Maior que as versões de todos os metadados já publicados (exceto root).
        #[arg(long)]
        serial: NonZeroU64,
    },
    /// Renova só o timestamp da publicação anterior.
    Renew,
    /// Confere a árvore publicada e alerta sobre metadados perto do vencimento.
    Status,
}

fn source(path: PathBuf) -> Box<dyn KeySource> {
    Box::new(LocalKeySource { path })
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(run(Arguments::parse()))
}

async fn run(args: Arguments) -> Result<()> {
    let now = Timestamp::now();
    let root_bytes = fs::read(&args.root)?;
    if matches!(args.action, Action::Status) {
        return status(&args.output, &root_bytes, now).await;
    }
    let timestamp_key = args.timestamp_key.ok_or("signing requires --timestamp-key")?;
    let week = Timestamp::from_second(now.as_second() + 7 * 86400)?;
    let quarter = Timestamp::from_second(now.as_second() + 90 * 86400)?;
    let root: Signed<Root> = serde_json::from_slice(&root_bytes)?;
    root.signed.verify_role(&root)?;
    if root.signed.expires <= week {
        return Err("renew root first".into());
    }
    let metadata = args.output.join("metadata");
    let timestamp = metadata.join("timestamp.json");
    let previous = || -> Result<Signed<Stamp>> {
        let stamp = serde_json::from_slice(&fs::read(&timestamp)?)?;
        root.signed.verify_role(&stamp)?;
        Ok(stamp)
    };
    match args.action {
        Action::Release { assets, catalog, public_key, targets_key, snapshot_key, serial } => {
            if timestamp.try_exists()? && previous()?.signed.version >= serial {
                return Err("serial must increase".into());
            }
            let bytes = fs::read(catalog)?;
            argio_update::verify_delivery(&bytes, &assets, &public_key)?;
            if timestamp.try_exists()?
                && !argio_update::validate_successor(
                    &published(&args.output, &root_bytes).await?,
                    &bytes,
                )
            {
                return Err("catalog must raise the version or repeat the published bytes".into());
            }
            let temp = tempfile::tempdir()?;
            let stable = temp.path().join("stable.json");
            fs::write(&stable, bytes)?;
            let mut editor = RepositoryEditor::new(&args.root).await?;
            editor
                .add_target_path(&stable)
                .await?
                .targets_version(serial)?
                .targets_expires(quarter)?
                .snapshot_version(serial)
                .snapshot_expires(quarter)
                .timestamp_version(serial)
                .timestamp_expires(week);
            let repo = editor
                .sign(&[source(targets_key), source(snapshot_key), source(timestamp_key)])
                .await?;
            let targets = args.output.join("targets");
            fs::create_dir_all(&targets)?;
            repo.copy_target(&stable, &targets, PathExists::Replace, None).await?;
            repo.write(metadata).await?;
        }
        Action::Renew => {
            let mut stamp = previous()?.signed;
            let info = stamp.meta.get("snapshot.json").ok_or("missing snapshot")?;
            let name = if root.signed.consistent_snapshot {
                format!("{}.snapshot.json", info.version)
            } else {
                "snapshot.json".into()
            };
            let snapshot: Signed<tough::schema::Snapshot> =
                serde_json::from_slice(&fs::read(metadata.join(name))?)?;
            root.signed.verify_role(&snapshot)?;
            if snapshot.signed.version != info.version || snapshot.signed.expires <= week {
                return Err("refresh snapshot and targets offline first".into());
            }
            stamp.expires = week;
            stamp.version = stamp.version.checked_add(1).ok_or("version overflow")?;
            let signed = SignedRole::new(
                stamp,
                &KeyHolder::Root(root.signed),
                &[source(timestamp_key)],
                &SystemRandom::new(),
            )
            .await?;
            let temp = tempfile::tempdir_in(&metadata)?;
            signed.write(temp.path(), false).await?;
            fs::rename(temp.path().join("timestamp.json"), timestamp)?;
        }
        Action::Status => {}
    }
    Ok(())
}

/// Catálogo da árvore anterior, com as assinaturas conferidas. O prazo vencido não impede a
/// próxima entrega, que substitui os metadados.
async fn published(output: &Path, root: &[u8]) -> Result<Vec<u8>> {
    let output = output.canonicalize()?;
    let url = |directory| {
        url::Url::from_directory_path(output.join(directory)).map_err(|()| "invalid channel path")
    };
    let repo = tough::RepositoryLoader::new(&root, url("metadata")?, url("targets")?)
        .expiration_enforcement(tough::ExpirationEnforcement::Unsafe)
        .load()
        .await?;
    let name = TargetName::new("stable.json")?;
    Ok(repo.read_target(&name).await?.ok_or("missing catalog")?.into_vec().await?)
}

async fn status(output: &Path, root: &[u8], now: Timestamp) -> Result<()> {
    let output = output.canonicalize()?;
    let url = |directory| {
        url::Url::from_directory_path(output.join(directory)).map_err(|()| "invalid channel path")
    };
    let repo =
        tough::RepositoryLoader::new(&root, url("metadata")?, url("targets")?).load().await?;
    let name = TargetName::new("stable.json")?;
    let target = repo.targets().signed.targets.get(&name).ok_or("missing catalog")?;
    if target.length > 128 * 1024 {
        return Err("catalog exceeds its size limit".into());
    }
    let catalog = repo.read_target(&name).await?.ok_or("missing catalog")?.into_vec().await?;
    if catalog.len() as u64 != target.length || !argio_update::validate_manifest(&catalog) {
        return Err("invalid catalog".into());
    }
    let expires_soon = [
        ("timestamp", repo.timestamp().signed.expires, 3),
        ("snapshot", repo.snapshot().signed.expires, 14),
        ("targets", repo.targets().signed.expires, 14),
        ("root", repo.root().signed.expires, 14),
    ];
    let mut warning = false;
    for (role, expiry, days) in expires_soon {
        println!("{role} {expiry}");
        if expiry.as_second().saturating_sub(now.as_second()) < days * 86_400 {
            eprintln!("{role} expires in less than {days} days");
            warning = true;
        }
    }
    if warning { Err("channel metadata needs renewal".into()) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
    use serde_json::json;
    use sha2::{Digest, Sha256};

    fn sha(bytes: &[u8]) -> String {
        Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn release_and_renew_with_disposable_keys() {
        let temp = tempfile::tempdir().unwrap();
        let folder = temp.path();
        let mut keys = serde_json::Map::new();
        let mut roles = serde_json::Map::new();
        let mut root_key = None;
        let mut id = String::new();
        for role in ["root", "targets", "snapshot", "timestamp"] {
            let bytes = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).unwrap();
            let key = Ed25519KeyPair::from_pkcs8(bytes.as_ref()).unwrap();
            let public: String =
                key.public_key().as_ref().iter().map(|b| format!("{b:02x}")).collect();
            let key_data =
                json!({"keytype":"ed25519","scheme":"ed25519","keyval":{"public":public}});
            let keyid = sha(key_data.to_string().as_bytes());
            keys.insert(keyid.clone(), key_data);
            roles.insert(role.to_owned(), json!({"keyids":[keyid],"threshold":1}));
            if role == "root" {
                root_key = Some(key);
                id = keyid;
            } else {
                fs::write(folder.join(role), bytes.as_ref()).unwrap();
            }
        }
        let signed = json!({"_type":"root","version":1,"spec_version":"1.0.0","expires":"2099-01-01T00:00:00Z",
            "consistent_snapshot":true,"keys":keys,"roles":roles});
        let sig: String = root_key
            .unwrap()
            .sign(signed.to_string().as_bytes())
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let root = json!({"signed":signed,"signatures":[{"keyid":id,"sig":sig}]});
        fs::write(folder.join("root.json"), root.to_string()).unwrap();
        let catalog = include_bytes!("../../../fuzz/seeds/update.json");
        fs::write(folder.join("catalog"), catalog).unwrap();
        let name = "argio-1.0.0-x86_64.AppImage";
        let data = b"pacote de teste";
        fs::write(folder.join(name), data).unwrap();
        let sums = format!("{}  {name}\n", sha(data));
        let pair = minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519)
            .unwrap();
        let approval =
            minisign::sign(Some(&pair.pk), &pair.sk, sums.as_bytes(), Some("argio 1.0.0"), None)
                .unwrap();
        fs::write(folder.join("SHA256SUMS"), sums).unwrap();
        fs::write(folder.join("SHA256SUMS.minisig"), approval.to_string()).unwrap();
        let output = folder.join("stable");
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let execute = |action| {
            runtime.block_on(run(Arguments {
                root: folder.join("root.json"),
                output: output.clone(),
                timestamp_key: Some(folder.join("timestamp")),
                action,
            }))
        };
        execute(Action::Release {
            assets: folder.to_owned(),
            catalog: folder.join("catalog"),
            public_key: pair.pk.to_base64(),
            targets_key: folder.join("targets"),
            snapshot_key: folder.join("snapshot"),
            serial: NonZeroU64::MIN,
        })
        .unwrap();
        execute(Action::Renew).unwrap();
        execute(Action::Status).unwrap();
        let soon = Timestamp::from_second(Timestamp::now().as_second() + 5 * 86_400).unwrap();
        assert!(runtime.block_on(status(&output, root.to_string().as_bytes(), soon)).is_err());
        let meta = url::Url::from_directory_path(output.join("metadata")).unwrap();
        let targets = url::Url::from_directory_path(output.join("targets")).unwrap();
        let repo = runtime
            .block_on(tough::RepositoryLoader::new(&root.to_string(), meta, targets).load())
            .unwrap();
        assert_eq!(repo.timestamp().signed.version.get(), 2);
        assert_eq!(repo.snapshot().signed.version.get(), 1);
        let name = tough::TargetName::new("stable.json").unwrap();
        let bytes = runtime.block_on(async {
            repo.read_target(&name).await.unwrap().unwrap().into_vec().await.unwrap()
        });
        assert_eq!(bytes, catalog);
        let release = |path: &str, serial| {
            execute(Action::Release {
                assets: folder.to_owned(),
                catalog: folder.join(path),
                public_key: pair.pk.to_base64(),
                targets_key: folder.join("targets"),
                snapshot_key: folder.join("snapshot"),
                serial: NonZeroU64::new(serial).unwrap(),
            })
        };
        let mut other: serde_json::Value = serde_json::from_slice(catalog).unwrap();
        other["notes"]["en"] = json!("Other notes");
        fs::write(folder.join("changed"), other.to_string()).unwrap();
        let refused = release("changed", 3).unwrap_err().to_string();
        assert!(refused.contains("raise the version"), "{refused}");
        release("catalog", 3).unwrap();
    }
}
