//! New versions from floppabeats.pages.dev, only after a yes to "Allow automatic updates?", else only by hand.
//! It is the only request this program ever makes. version.json: {"version", "date", "notes", "windows": {"file", "sha256"}, "linux": {...}}

use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const BASE: &str = "https://floppabeats.pages.dev";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, serde::Deserialize)]
pub struct Info { pub version: String, #[serde(default)] pub notes: String, windows: Option<File>, linux: Option<File> }
#[derive(Clone, Debug, serde::Deserialize)]
struct File { file: String, sha256: String }
pub enum News { New(Info), /** in place, counts from the next start */ Placed(String), Newest, Failed(String) }

pub fn data_dir() -> PathBuf {
    let base = if cfg!(windows) { std::env::var_os("LOCALAPPDATA").map(PathBuf::from) } else { std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share"))) };
    base.unwrap_or_else(std::env::temp_dir).join("FloppaBeats")
}
/// None: not answered yet, then nothing is looked for
pub fn allowed() -> Option<bool> { match std::fs::read_to_string(data_dir().join("updates.txt")).ok()?.trim() { "yes" => Some(true), "no" => Some(false), _ => None } }
pub fn allow(yes: bool) { let _ = std::fs::create_dir_all(data_dir()); let _ = std::fs::write(data_dir().join("updates.txt"), if yes { "yes" } else { "no" }); }

/// Where this program is, looked up once: after an update the running one has another name
fn exe() -> Option<PathBuf> {
    static EXE: OnceLock<Option<PathBuf>> = OnceLock::new();
    EXE.get_or_init(|| std::env::current_exe().ok().map(|e| e.canonicalize().unwrap_or(e))).clone()
}
/// Can this program replace itself? Not when the system's packages take care of it, and not a test build.
pub fn own() -> Option<PathBuf> { let e = exe()?; (!cfg!(debug_assertions) && !cfg!(test) && !e.starts_with("/usr") && !e.starts_with("/opt")).then_some(e) }
fn parts(v: &str) -> Vec<u64> { v.split('.').map(|p| p.parse().unwrap_or(0)).collect() }

fn get(url: &str, most: u64) -> Result<Vec<u8>, String> {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::Rustls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    let a: ureq::Agent = ureq::Agent::config_builder().tls_config(tls).https_only(true).user_agent(concat!("FloppaBeats/", env!("CARGO_PKG_VERSION"))).timeout_connect(Some(std::time::Duration::from_secs(15))).build().into();
    let mut r = a.get(url).call().map_err(|e| format!("No connection: {e}"))?;
    let mut b = vec![];
    r.body_mut().as_reader().take(most).read_to_end(&mut b).map_err(|e| format!("The download stopped: {e}"))?;
    Ok(b)
}

/// Is there a new version? By hand it only says so; by itself it also puts it in place.
pub fn look(by_hand: bool, tell: impl Fn(News) + Send + 'static) {
    std::thread::spawn(move || {
        let Some(exe) = own() else { if by_hand { tell(News::Failed("This copy is updated by your system".into())) } return };
        let _ = std::fs::remove_file(exe.with_extension("old"));
        let new = get(&format!("{BASE}/version.json"), 1 << 16).and_then(|b| serde_json::from_slice::<Info>(&b).map_err(|e| e.to_string()));
        match new {
            Ok(i) if parts(&i.version) > parts(VERSION) => tell(if by_hand || put_in(&i).is_err() { News::New(i) } else { News::Placed(i.version) }),
            Ok(_) if by_hand => tell(News::Newest),
            Err(e) if by_hand => tell(News::Failed(e)),
            _ => {}
        }
    });
}
pub fn install(i: Info, tell: impl Fn(News) + Send + 'static) { std::thread::spawn(move || tell(match put_in(&i) { Ok(()) => News::Placed(i.version), Err(e) => News::Failed(e) })); }

/// Downloads, checks and puts it in place of this program, which goes on running
fn put_in(i: &Info) -> Result<(), String> {
    let exe = own().ok_or("This copy is updated by your system")?;
    let f = if cfg!(windows) { &i.windows } else { &i.linux }.as_ref().ok_or("No file for this system")?;
    if f.file.contains(['/', '\\']) { return Err("The update information looks wrong".into()) }
    let b = get(&format!("{BASE}/{}", f.file), 200 << 20)?;
    if !sum(&b).eq_ignore_ascii_case(&f.sha256) { return Err("The download is damaged. Nothing was changed, please try again".into()) }
    place(&exe, &b).map_err(|e| format!("The new version could not be put in place: {e}"))
}
fn sum(b: &[u8]) -> String { Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect() }
fn place(exe: &Path, b: &[u8]) -> std::io::Result<()> {
    let (new, old) = (exe.with_extension("new"), exe.with_extension("old"));
    std::fs::write(&new, b)?;
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755))? }
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old)?;
    std::fs::rename(&new, exe).inspect_err(|_| { let _ = std::fs::rename(&old, exe); })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn versions_and_sums() {
        assert!(parts("0.10.0") > parts("0.9.9") && parts("1.0") > parts("0.99.1"));
        assert_eq!(sum(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
    #[test]
    fn the_new_one_takes_the_place() {
        let d = std::env::temp_dir().join(format!("beats-place-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let e = d.join("App.exe");
        std::fs::write(&e, "one").unwrap();
        place(&e, b"two").unwrap();
        assert_eq!((std::fs::read(&e).unwrap(), std::fs::read(d.join("App.old")).unwrap()), (b"two".to_vec(), b"one".to_vec()));
        std::fs::remove_dir_all(d).unwrap();
    }
}
