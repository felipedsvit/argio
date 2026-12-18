//! Canal efêmero. As chaves são geradas em memória e não chegam ao CI como segredos.
use super::*;
use crate::channel::{Channel, Job, approve};
use aws_lc_rs::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::thread;

const NAME: &str = "argio-1.0.0-x86_64.AppImage";
const PACKAGE: &[u8] = b"pacote de teste";
const EXPIRES: &str = "2099-01-01T00:00:00Z";

fn manifest() -> Value {
    json!({"schema":1,"version":"1.0.0","notes":{"pt-BR":"Novo","es":"Nuevo","en":"New"},
        "sums_sha256":digest(&sums()),"packages":[{"format":"appimage","arch":"x86_64",
        "minimum":"1.0.0","os":"linux","size":PACKAGE.len(),"sha256":digest(PACKAGE),"name":NAME}]})
}

fn sums() -> Vec<u8> {
    format!("{}  {NAME}\n", digest(PACKAGE)).into_bytes()
}

fn select(m: Value, previous: Option<&Version>) -> Result<Option<UpdateOffer>> {
    Manifest::parse(m.to_string().as_bytes())?.select(
        &Version::new(0, 1, 0),
        previous,
        InstalledPackage::AppImage,
        "linux",
        "x86_64",
        &Version::new(6, 0, 0),
    )
}

#[test]
fn ca_44_only_a_compatible_newer_stable_build_should_be_offered() {
    let v = manifest();
    assert_eq!(select(v.clone(), None).unwrap().unwrap().notes("pt-BR"), "Novo");
    assert_eq!(select(v.clone(), Some(&Version::new(2, 0, 0))), Err(Invalid));
    let mut m = v.clone();
    m["version"] = json!("1.0.0-beta.1");
    assert_eq!(select(m, None), Err(Invalid));
    for (field, value, error) in [
        ("arch", "aarch64", Incompatible),
        ("minimum", "7.0.0", Incompatible),
        ("format", "deb", Invalid),
        ("name", "../../tmp/x", Invalid),
        ("sha256", "", Invalid),
    ] {
        let mut m = v.clone();
        m["packages"][0][field] = json!(value);
        assert_eq!(select(m, None), Err(error));
    }
    let installed = Version::new(1, 0, 0);
    assert_eq!(
        Manifest::parse(v.to_string().as_bytes()).unwrap().select(
            &installed,
            None,
            InstalledPackage::AppImage,
            "linux",
            "x86_64",
            &installed
        ),
        Ok(None)
    );
    assert_eq!(
        Manifest::parse(v.to_string().as_bytes()).unwrap().select(
            &Version::new(2, 0, 0),
            None,
            InstalledPackage::AppImage,
            "linux",
            "x86_64",
            &installed
        ),
        Err(Invalid)
    );
}

fn signer() -> minisign::KeyPair {
    minisign::KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519).unwrap()
}

fn sign(k: &minisign::KeyPair, data: &[u8], version: &str) -> Vec<u8> {
    minisign::sign(Some(&k.pk), &k.sk, data, Some(version), None).unwrap().to_string().into_bytes()
}

#[test]
fn ca_45_require_signed_comment_exact_filename_and_digest() {
    let pair = signer();
    let key = pair.pk.to_base64();
    let mut offer = select(manifest(), None).unwrap().unwrap();
    let good = sign(&pair, &sums(), "argio 1.0.0");
    assert_eq!(approve(&key, &offer, &sums(), &good), Ok(()));
    assert_eq!(approve(&signer().pk.to_base64(), &offer, &sums(), &good), Err(Invalid));
    assert_eq!(approve(&key, &offer, &sums(), b""), Err(Invalid));
    assert_eq!(approve(&key, &offer, &sums(), &sign(&pair, &sums(), "argio 0.1.0")), Err(Invalid));
    for bad in [
        sums().repeat(2),
        format!("{}  other.zip\n", digest(PACKAGE)).into_bytes(),
        format!("{}  {NAME}\n", digest(b"alterado")).into_bytes(),
    ] {
        offer.sums_sha256 = digest(&bad);
        assert_eq!(approve(&key, &offer, &bad, &sign(&pair, &bad, "argio 1.0.0")), Err(Invalid));
    }
}

struct Key(Ed25519KeyPair);

impl Key {
    fn new() -> Self {
        Self(Ed25519KeyPair::generate().unwrap())
    }
    fn public(&self) -> Value {
        json!({"keytype":"ed25519","scheme":"ed25519","keyval":{"public":hex(self.0.public_key().as_ref())}})
    }
    fn id(&self) -> String {
        digest(self.public().to_string().as_bytes())
    }
    fn envelope(&self, signed: Value, other: Option<&Self>) -> Vec<u8> {
        let signatures: Vec<_> = std::iter::once(self)
            .chain(other)
            .map(|key| {
                let sig = key.0.sign(signed.to_string().as_bytes());
                json!({"keyid":key.id(),"sig":hex(sig.as_ref())})
            })
            .collect();
        json!({"signed":signed,"signatures":signatures}).to_string().into_bytes()
    }
    fn root(&self, version: u64, old: Option<&Self>) -> Vec<u8> {
        let role = json!({"keyids":[self.id()],"threshold":1});
        self.envelope(
            json!({"_type":"root","spec_version":"1.0.0","version":version,"expires":EXPIRES,
            "consistent_snapshot":false,"keys":{(self.id()):self.public()},
            "roles":{"root":role,"snapshot":role,"targets":role,"timestamp":role}}),
            old,
        )
    }
}

fn description(data: &[u8]) -> Value {
    json!({"length":data.len(),"hashes":{"sha256":digest(data)}})
}

fn repository(key: &Key, expires: &str, version: u64) -> BTreeMap<String, Vec<u8>> {
    let m = manifest().to_string().into_bytes();
    let targets = key.envelope(
        json!({"_type":"targets","version":version,"spec_version":"1.0.0",
        "expires":EXPIRES,"targets":{"stable.json":description(&m)}}),
        None,
    );
    let meta = |data: &[u8]| {
        let mut d = description(data);
        d["version"] = json!(version);
        d
    };
    let snapshot = key.envelope(
        json!({"_type":"snapshot","version":version,"spec_version":"1.0.0",
        "expires":EXPIRES,"meta":{"targets.json":meta(&targets)}}),
        None,
    );
    let timestamp = key.envelope(
        json!({"_type":"timestamp","version":version,"spec_version":"1.0.0",
        "expires":expires,"meta":{"snapshot.json":meta(&snapshot)}}),
        None,
    );
    BTreeMap::from([
        ("/metadata/targets.json".into(), targets),
        ("/metadata/snapshot.json".into(), snapshot),
        ("/metadata/timestamp.json".into(), timestamp),
        ("/targets/stable.json".into(), m),
    ])
}

struct Server {
    files: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    url: String,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Server {
    fn new(files: BTreeMap<String, Vec<u8>>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let files = Arc::new(Mutex::new(files));
        let stop = Arc::new(AtomicBool::new(false));
        let (end, assets) = (stop.clone(), files.clone());
        let worker = thread::spawn(move || {
            for connection in listener.incoming() {
                if end.load(Ordering::Acquire) {
                    break;
                }
                let mut connection = connection.unwrap();
                let mut line = String::new();
                let mut request = BufReader::new(&connection);
                request.read_line(&mut line).unwrap();
                let Some(path) = line.split_whitespace().nth(1) else {
                    continue;
                };
                let mut header = String::new();
                while request.read_line(&mut header).unwrap() > 0 && header != "\r\n" {
                    header.clear();
                }
                let files = assets.lock().unwrap();
                let (status, bytes) =
                    files.get(path).map_or(("404 Not Found", &[][..]), |d| ("200 OK", &d[..]));
                let _ = write!(
                    connection,
                    "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                    if path.ends_with(NAME) { PACKAGE.len() } else { bytes.len() }
                );
                let _ = connection.write_all(bytes);
            }
        });
        Self { files, url, stop, worker: Some(worker) }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        drop(TcpStream::connect(self.url.trim_start_matches("http://").trim_end_matches('/')));
        if let Some(worker) = self.worker.take() {
            drop(worker.join());
        }
    }
}

#[test]
fn ca_49_rotations_require_old_and_new_signatures_and_fresh_metadata() {
    let old = Key::new();
    let new = Key::new();
    let root = String::from_utf8(old.root(1, None)).unwrap();
    let server = Server::new(repository(&new, EXPIRES, 2));
    let channel = Channel { root: &root, key: "", base: &server.url, releases: &server.url };
    let temp = tempfile::tempdir().unwrap();
    let job = Job {
        directory: temp.path(),
        format: InstalledPackage::Unknown,
        installed: &Version::new(0, 1, 0),
        cancel: &AtomicBool::new(false),
        progress: &|_| {},
    };
    let rotation = "/metadata/2.root.json".to_owned();
    server.files.lock().unwrap().insert(rotation.clone(), new.root(2, None));
    assert_eq!(channel.run(&job, None).unwrap_err(), Invalid);
    server.files.lock().unwrap().insert(rotation.clone(), new.root(2, Some(&old)));
    let result = channel.run(&job, None);
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        assert!(matches!(result, Ok(UpdateState::Available(_))), "{result:?}");
    } else {
        assert_eq!(result.unwrap_err(), Incompatible);
    }
    server.files.lock().unwrap().extend(repository(&new, "2001-01-01T00:00:00Z", 3));
    assert_eq!(channel.run(&job, None).unwrap_err(), Invalid);
    *server.files.lock().unwrap() = repository(&old, EXPIRES, 4);
    assert_eq!(channel.run(&job, None).unwrap_err(), Invalid);
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn ca_46_verified_download_rejects_tampering_and_interruption() {
    let key = Key::new();
    let root = String::from_utf8(key.root(1, None)).unwrap();
    let pair = signer();
    let temp = tempfile::tempdir().unwrap();
    let server = Server::new(repository(&key, EXPIRES, 1));
    let channel = Channel {
        root: &root,
        key: &pair.pk.to_base64(),
        base: &server.url,
        releases: &server.url,
    };
    let cancel = AtomicBool::new(false);
    let job = Job {
        directory: temp.path(),
        format: InstalledPackage::AppImage,
        installed: &Version::new(0, 1, 0),
        cancel: &cancel,
        progress: &|_| {},
    };
    let UpdateState::Available(offer) = channel.run(&job, None).unwrap() else {
        panic!("sem oferta")
    };
    {
        let mut files = server.files.lock().unwrap();
        files.insert("/v1.0.0/SHA256SUMS".into(), sums());
        files.insert("/v1.0.0/SHA256SUMS.minisig".into(), sign(&pair, &sums(), "argio 1.0.0"));
    }
    let path = format!("/v1.0.0/{NAME}");
    let fetch = || channel.run(&job, Some(*offer.clone()));
    assert_eq!(fetch().unwrap_err(), UpdateError::Transfer);
    for (bytes, error) in
        [(vec![0; PACKAGE.len()], Invalid), (PACKAGE[..5].to_vec(), UpdateError::Transfer)]
    {
        server.files.lock().unwrap().insert(path.clone(), bytes);
        assert_eq!(fetch().unwrap_err(), error);
        assert!(temp.path().read_dir().unwrap().all(|e| !e.unwrap().path().is_dir()));
    }
    server.files.lock().unwrap().insert(path, PACKAGE.to_vec());
    let UpdateState::Ready(ready) = fetch().unwrap() else { panic!("sem pacote") };
    assert_eq!(ready.offer(), offer.as_ref());
    drop(ready);
    assert!(temp.path().read_dir().unwrap().all(|e| !e.unwrap().path().is_dir()));
    cancel.store(true, Ordering::Release);
    assert_eq!(fetch().unwrap_err(), UpdateError::Cancelled);
}

#[cfg(target_os = "linux")]
#[test]
/// A abertura no sistema de destino é verificada na entrega.
fn ca_48_portable_upgrade_preserves_the_previous_image_and_projects() {
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path();
    let old = folder.join("ArgIO.AppImage");
    let project = folder.join("selo.aio");
    let original = include_bytes!("../../../docs/exemplos/selo.aio");
    fs::write(&old, b"old").unwrap();
    fs::write(&project, original).unwrap();
    let (_, original_file) = argio_app::files::open(&project).unwrap();
    let input = folder.join("download");
    fs::write(&input, PACKAGE).unwrap();
    let offer = select(manifest(), None).unwrap().unwrap();
    install::stage_image(&input, folder, &offer).unwrap();
    assert_eq!(fs::read(folder.join(NAME)).unwrap(), PACKAGE);
    assert!(install::stage_image(&input, folder, &offer).is_err());
    assert_eq!(fs::read(old).unwrap(), b"old");
    let (_, reopened_file) = argio_app::files::open(&project).unwrap();
    assert_eq!(reopened_file, original_file);
    assert_eq!(fs::read(project).unwrap(), original);
}

#[cfg(target_os = "linux")]
#[test]
fn ca_48_manual_copy_is_verified_and_never_overwrites_a_file() {
    use std::os::unix::fs::PermissionsExt;

    let download = tempfile::tempdir().unwrap();
    let source = download.path().join(NAME);
    fs::write(&source, PACKAGE).unwrap();
    let offer = select(manifest(), None).unwrap().unwrap();
    let package = VerifiedPackage::prepare(download, offer, jiff::Timestamp::MAX).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let destination = folder.path().join(NAME);
    fs::write(&destination, b"existing").unwrap();
    assert_eq!(package.save_copy(&destination), Err(UpdateError::Storage));
    assert_eq!(fs::read(&destination).unwrap(), b"existing");

    let saved = folder.path().join("new.AppImage");
    package.save_copy(&saved).unwrap();
    assert_eq!(fs::read(&saved).unwrap(), PACKAGE);
    assert_eq!(fs::metadata(&saved).unwrap().permissions().mode() & 0o777, 0o700);

    fs::write(source, b"alterado").unwrap();
    let rejected = folder.path().join("rejected.AppImage");
    assert_eq!(package.save_copy(&rejected), Err(Invalid));
    assert!(!rejected.exists());
}

#[test]
fn ca_42_unreachable_channel_should_not_report_current() {
    // O socket fechado recusa a conexão sem depender da rede pública.
    let address = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let url = format!("http://{address}/");
    let root = String::from_utf8(Key::new().root(1, None)).unwrap();
    let channel = Channel { root: &root, key: "", base: &url, releases: &url };
    let temp = tempfile::tempdir().unwrap();
    let job = Job {
        directory: temp.path(),
        format: InstalledPackage::Unknown,
        installed: &Version::new(0, 1, 0),
        cancel: &AtomicBool::new(false),
        progress: &|_| {},
    };
    assert_eq!(channel.run(&job, None).unwrap_err(), UpdateError::Offline);
    assert!(!temp.path().join("trusted.json").exists());
}

#[test]
fn ca_46_storage_failure_should_preserve_the_old_data() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("blocked");
    fs::write(&file, b"project").unwrap();
    assert_eq!(atomic(&file.join("agenda.json"), b"{}"), Err(UpdateError::Storage));
    assert_eq!(fs::read(file).unwrap(), b"project");
}
