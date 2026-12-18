//! O servidor indica bytes. Os endereços, as chaves e o instalador vêm da compilação.
use crate::UpdateError::{Cancelled, Invalid, Offline, Transfer, Unconfigured};
use crate::{
    InstalledPackage, MAX_MANIFEST, Manifest, Result, UpdateError, UpdateOffer, VerifiedPackage,
    atomic, digest, filename_valid, hash_valid, install,
};
use futures::stream;
use minisign_verify::{PublicKey, Signature};
use reqwest::{Client, Response, StatusCode};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;
use tough::{
    IntoVec, RepositoryLoader, TargetName, Transport, TransportError, TransportErrorKind,
    TransportStream,
};
use url::Url;

/// Um canal alternativo para homologação exige uma compilação separada.
pub(crate) struct Channel<'a> {
    pub root: &'a str,
    pub key: &'a str,
    pub base: &'a str,
    pub releases: &'a str,
}

impl Channel<'static> {
    pub fn compiled() -> Option<Self> {
        Some(Self {
            root: option_env!("ARGIO_TUF_ROOT")?,
            key: option_env!("ARGIO_MINISIGN_PUBLIC")?,
            base: option_env!("ARGIO_TUF_BASE").unwrap_or(
                "https://raw.githubusercontent.com/felipedsvit/argio-releases/main/stable/",
            ),
            releases: option_env!("ARGIO_RELEASE_BASE")
                .unwrap_or("https://github.com/felipedsvit/argio-releases/releases/download/"),
        })
    }
}

#[derive(Clone, Debug)]
struct Network {
    client: Client,
    failure: Arc<Mutex<Option<UpdateError>>>,
}

fn network_error(error: reqwest::Error) -> UpdateError {
    if error.is_timeout() || error.is_connect() { Offline } else { Transfer }
}

async fn small(mut response: Response, limit: usize) -> Result<Vec<u8>> {
    let mut bytes = vec![];
    while let Some(chunk) = response.chunk().await.map_err(network_error)? {
        if chunk.len() > limit - bytes.len() {
            return Err(Invalid);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

impl Network {
    fn new() -> Result<Self> {
        let client = Client::builder()
            .https_only(!cfg!(test))
            .connect_timeout(Duration::from_secs(8))
            .read_timeout(Duration::from_secs(20))
            .timeout(Duration::from_secs(600))
            .build()
            .map_err(|_| Unconfigured)?;
        Ok(Self { client, failure: Arc::default() })
    }

    fn failure(&self) -> UpdateError {
        self.failure.lock().ok().and_then(|e| *e).unwrap_or(Invalid)
    }

    async fn asset(&self, base: &Url, name: &str) -> Result<Response> {
        let response = self
            .client
            .get(base.join(name).map_err(|_| Invalid)?)
            .send()
            .await
            .map_err(network_error)?;
        if response.status() != StatusCode::OK {
            return Err(Transfer);
        }
        Ok(response)
    }
}

#[async_trait::async_trait]
impl Transport for Network {
    async fn fetch(&self, url: Url) -> std::result::Result<TransportStream, TransportError> {
        // Só a ausência da próxima raiz é normal. O tough também encerra a busca
        // por raiz em erros de rede, por isso guardamos essas falhas separadamente.
        let error = |e| {
            if let Ok(mut failed) = self.failure.lock() {
                *failed = Some(e);
            }
            TransportError::new(TransportErrorKind::Other, url.as_str())
        };
        let response =
            self.client.get(url.clone()).send().await.map_err(|e| error(network_error(e)))?;
        if response.status() == StatusCode::NOT_FOUND && url.path().ends_with(".root.json") {
            return Err(TransportError::new(TransportErrorKind::FileNotFound, url.as_str()));
        }
        if response.status() != StatusCode::OK {
            return Err(error(Transfer));
        }
        let bytes = small(response, 1024 * 1024).await.map_err(error)?;
        Ok(Box::pin(stream::iter([Ok(tough::Bytes::from(bytes))])))
    }
}

/// A assinatura tem de aprovar exatamente esta versão e uma única entrada para este arquivo.
pub(crate) fn approve(key: &str, offer: &UpdateOffer, sums: &[u8], signature: &[u8]) -> Result<()> {
    if digest(sums) != offer.sums_sha256 {
        return Err(Invalid);
    }
    let public = PublicKey::from_base64(key).map_err(|_| Invalid)?;
    let signature = Signature::decode(std::str::from_utf8(signature).map_err(|_| Invalid)?)
        .map_err(|_| Invalid)?;
    public.verify(sums, &signature, false).map_err(|_| Invalid)?;
    if signature.trusted_comment() != format!("argio {}", offer.version) {
        return Err(Invalid);
    }
    let mut names = std::collections::BTreeSet::new();
    for line in std::str::from_utf8(sums).map_err(|_| Invalid)?.lines() {
        let (hash, name) =
            line.split_once("  ").or_else(|| line.split_once(" *")).ok_or(Invalid)?;
        if !hash_valid(hash)
            || !filename_valid(name)
            || !names.insert(name)
            || name == offer.package.name && hash != offer.package.sha256
        {
            return Err(Invalid);
        }
    }
    if !names.contains(offer.package.name.as_str()) {
        return Err(Invalid);
    }
    Ok(())
}

#[derive(Deserialize, Serialize)]
struct Trusted {
    root: u64,
    timestamp: u64,
    snapshot: u64,
    targets: u64,
    version: Version,
    manifest: String,
}

pub(crate) struct Job<'a> {
    pub directory: &'a Path,
    pub format: InstalledPackage,
    pub installed: &'a Version,
    pub cancel: &'a AtomicBool,
    pub progress: &'a dyn Fn(u64),
}

impl Job<'_> {
    pub fn active(&self) -> Result<()> {
        if self.cancel.load(Ordering::Acquire) { Err(Cancelled) } else { Ok(()) }
    }
}

impl Channel<'_> {
    async fn check(
        &self,
        net: &Network,
        job: &Job<'_>,
    ) -> Result<(Option<UpdateOffer>, jiff::Timestamp)> {
        let base = Url::parse(self.base).map_err(|_| Unconfigured)?;
        let metadata = base.join("metadata/").map_err(|_| Unconfigured)?;
        let targets = base.join("targets/").map_err(|_| Unconfigured)?;
        let path = job.directory.join("trusted.json");
        let previous: Option<Trusted> = match fs::read(&path) {
            Ok(bytes) => Some(serde_json::from_slice(&bytes).map_err(|_| Invalid)?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.into()),
        };
        // Sempre provar a cadeia a partir da raiz embutida. A raiz gravada pelo
        // cliente nunca se torna uma âncora por ter sido encontrada no disco.
        let repo = RepositoryLoader::new(&self.root, metadata, targets)
            .transport(net.clone())
            .datastore(job.directory)
            .limits(tough::Limits { max_root_updates: 64, ..Default::default() })
            .load()
            .await
            .map_err(|_| net.failure())?;
        if let Some(error) = *net.failure.lock().map_err(|_| Invalid)? {
            return Err(error);
        }
        job.active()?;
        let root = repo.root().signed.version.get();
        let name = TargetName::new("stable.json").map_err(|_| Invalid)?;
        let target = repo.targets().signed.targets.get(&name).ok_or(Invalid)?;
        if target.length > MAX_MANIFEST as u64 {
            return Err(Invalid);
        }
        let bytes = repo
            .read_target(&name)
            .await
            .map_err(|_| net.failure())?
            .ok_or(Invalid)?
            .into_vec()
            .await
            .map_err(|_| Invalid)?;
        if bytes.len() as u64 != target.length {
            return Err(Invalid);
        }
        let manifest = Manifest::parse(&bytes)?;
        let trusted = Trusted {
            root,
            timestamp: repo.timestamp().signed.version.get(),
            snapshot: repo.snapshot().signed.version.get(),
            targets: repo.targets().signed.version.get(),
            version: manifest.version.clone(),
            manifest: digest(&bytes),
        };
        if previous.as_ref().is_some_and(|p| {
            root < p.root
                || trusted.version < p.version
                || trusted.targets < p.targets
                || root == p.root
                    && (trusted.timestamp < p.timestamp || trusted.snapshot < p.snapshot)
                || p.version == trusted.version && p.manifest != trusted.manifest
        }) {
            return Err(Invalid);
        }
        let offer = manifest.select(
            job.installed,
            previous.as_ref().map(|p| &p.version),
            job.format,
            std::env::consts::OS,
            std::env::consts::ARCH,
            &install::os_version()?,
        );
        let expires = [
            repo.root().signed.expires,
            repo.targets().signed.expires,
            repo.snapshot().signed.expires,
            repo.timestamp().signed.expires,
        ]
        .into_iter()
        .min()
        .ok_or(Invalid)?;
        job.active()?;
        atomic(&path, &serde_json::to_vec(&trusted).map_err(|_| Invalid)?)?;
        // Mesmo sem pacote para este sistema a rotação de raiz precisa persistir.
        Ok((offer?, expires))
    }

    async fn download(
        &self,
        net: &Network,
        job: &Job<'_>,
        offer: UpdateOffer,
        expires: jiff::Timestamp,
    ) -> Result<VerifiedPackage> {
        if job.format != offer.package.format || !install::enabled(job.format) {
            return Err(Unconfigured);
        }
        let base = Url::parse(self.releases)
            .map_err(|_| Unconfigured)?
            .join(&format!("v{}/", offer.version))
            .map_err(|_| Invalid)?;
        let sums = small(net.asset(&base, "SHA256SUMS").await?, 128 * 1024).await?;
        let signature = small(net.asset(&base, "SHA256SUMS.minisig").await?, 8192).await?;
        approve(self.key, &offer, &sums, &signature)?;
        job.active()?;
        let mut response = net.asset(&base, &offer.package.name).await?;
        if response.content_length().is_some_and(|n| n != offer.size()) {
            return Err(Invalid);
        }
        let mut builder = tempfile::Builder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            builder.permissions(fs::Permissions::from_mode(0o700));
        }
        let folder = builder.prefix("argio-").tempdir_in(job.directory)?;
        let path = folder.path().join(&offer.package.name);
        let mut file = File::create_new(&path)?;
        let mut hash = Sha256::new();
        let mut total = 0;
        while let Some(chunk) = response.chunk().await.map_err(network_error)? {
            job.active()?;
            total += chunk.len() as u64;
            if total > offer.size() {
                return Err(Invalid);
            }
            file.write_all(&chunk)?;
            hash.update(&chunk);
            (job.progress)(total);
        }
        if total != offer.size() {
            return Err(Transfer);
        }
        if crate::hex(&hash.finalize()) != offer.package.sha256 {
            return Err(Invalid);
        }
        file.sync_all()?;
        drop(file);
        job.active()?;
        VerifiedPackage::prepare(folder, offer, expires)
    }

    pub fn run(&self, job: &Job<'_>, expected: Option<UpdateOffer>) -> Result<super::UpdateState> {
        use super::UpdateState;
        fs::create_dir_all(job.directory)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(job.directory.join("update.lock"))?;
        lock.try_lock().map_err(|_| UpdateError::Storage)?;
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
        runtime.block_on(async {
            let net = Network::new()?;
            let future = async {
                let (offer, expires) =
                    tokio::time::timeout(Duration::from_secs(60), self.check(&net, job))
                        .await
                        .map_err(|_| Offline)??;
                if let Some(expected) = expected {
                    if offer.as_ref() != Some(&expected) {
                        return Err(Invalid);
                    }
                    let ready = Box::new(self.download(&net, job, expected, expires).await?);
                    return Ok(if ready.needs_manual_installation() {
                        UpdateState::manual(ready)
                    } else {
                        UpdateState::Ready(ready)
                    });
                }
                Ok(offer.map_or(UpdateState::Current, |o| UpdateState::Available(Box::new(o))))
            };
            let cancelled = async {
                while job.active().is_ok() {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            };
            futures::pin_mut!(future, cancelled);
            match futures::future::select(future, cancelled).await {
                futures::future::Either::Left((result, _)) => result,
                futures::future::Either::Right(_) => Err(Cancelled),
            }
        })
    }
}
