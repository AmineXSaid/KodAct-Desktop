//! Keeping KodAct up to date, with no server of its own: each release on
//! GitHub carries the setup and `latest.json` (what the newest version is and
//! where its setup is), with `latest.json.sig`, an Ed25519 signature made by
//! the release key, which never leaves the publisher's computer
//! (`installer/release.rs`). KodAct reads `latest.json` now and then, trusts
//! it only when the signature matches the public key built in
//! (`assets/update_key.hex`), downloads the setup it names, checks its
//! SHA-256, and on Restart hands over to it (`KodAct-Setup.exe --update`),
//! which waits for KodAct to close, installs over it keeping your choices,
//! and opens it again.
//!
//! A build without a key (`assets/update_key.hex` empty) never checks.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

/// Where releases live. Moving them (to a releases-only repository) is this
/// line; `KODACT_UPDATE_URL` points elsewhere for a test.
const RELEASES: &str = "https://github.com/AmineXSaid/KodAct-Desktop/releases/latest/download";

/// This build's version.
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// The release key's public half, as 64 hex digits; empty: updates off.
const PUBLIC_KEY: &str = include_str!("../assets/update_key.hex");

/// The largest setup KodAct will download (LibreOffice makes it big).
const MOST_BYTES: u64 = 1 << 30;

/// What `latest.json` says.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Release {
    /// "0.2.0".
    pub version: String,
    /// A line or two on what changed, shown beside Restart.
    #[serde(default)]
    pub notes: String,
    /// The setup's address.
    pub url: String,
    /// Its SHA-256, in hex.
    pub sha256: String,
    /// Its size in bytes.
    pub size: u64,
}

/// Where an update stands, as Settings and the status bar show it.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Status {
    /// Nothing known yet, or this build has no key.
    #[default]
    Idle,
    Checking,
    /// The newest release is this one.
    UpToDate,
    /// Downloading the setup for this version.
    Downloading(String),
    /// Downloaded and checked: Restart installs it, and so does quitting.
    Ready { release: Release, setup: PathBuf },
    /// Handed to the setup; KodAct is closing.
    Applying,
    /// What went wrong, in words.
    Failed(String),
}

/// Whether this build can update itself: it has a key, and it runs on
/// Windows, where the setup is (other builds aren't distributed), or a test
/// points `KODACT_UPDATE_URL` at its own releases.
pub fn enabled() -> bool {
    (cfg!(windows) || std::env::var_os("KODACT_UPDATE_URL").is_some()) && key().is_some()
}

fn key() -> Option<Vec<u8>> {
    from_hex(PUBLIC_KEY.trim()).filter(|k| k.len() == 32)
}

/// "0.10.2" as numbers, so 0.10 is newer than 0.9; a suffix ("-beta") is
/// ignored. None when it isn't a version.
fn parse(v: &str) -> Option<Vec<u64>> {
    let core = v.trim().trim_start_matches('v').split(['-', '+']).next()?;
    core.split('.').map(|p| p.parse().ok()).collect()
}

/// Whether `latest` is newer than `current`.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse(latest), parse(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

fn from_hex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}

#[cfg(test)]
fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `latest.json`, when its signature is the release key's. Anything else is
/// refused: a release no one signed is never installed.
pub fn verify(json: &[u8], sig_hex: &str, public_key: &[u8]) -> Result<Release, String> {
    let sig = from_hex(sig_hex.trim()).ok_or("the release's signature isn't hex")?;
    ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, public_key)
        .verify(json, &sig)
        .map_err(|_| "the release isn't signed by KodAct's key".to_string())?;
    serde_json::from_slice(json).map_err(|e| format!("latest.json doesn't read: {e}"))
}

fn base() -> String {
    std::env::var("KODACT_UPDATE_URL").unwrap_or_else(|_| RELEASES.into())
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30))
        .redirects(5)
        .build()
}

fn get(agent: &ureq::Agent, url: &str, most: u64) -> Result<Vec<u8>, String> {
    let r = agent.get(url).call().map_err(|e| match e {
        ureq::Error::Status(404, _) => "no release published yet".to_string(),
        e => format!("couldn't reach the releases ({e})"),
    })?;
    let mut out = vec![];
    r.into_reader()
        .take(most + 1)
        .read_to_end(&mut out)
        .map_err(|e| format!("the download broke off ({e})"))?;
    if out.len() as u64 > most {
        return Err("the release is larger than it should be".into());
    }
    Ok(out)
}

/// The newest release, when it is newer than this build. Blocking: run it on
/// the background executor.
pub fn check() -> Result<Option<Release>, String> {
    let key = key().ok_or("this build has no update key")?;
    let agent = agent();
    let json = get(&agent, &format!("{}/latest.json", base()), 64 * 1024)?;
    let sig = get(&agent, &format!("{}/latest.json.sig", base()), 1024)?;
    let sig = String::from_utf8(sig).map_err(|_| "the release's signature isn't text")?;
    let release = verify(&json, &sig, &key)?;
    Ok(is_newer(&release.version, CURRENT).then_some(release))
}

/// Download the release's setup into `dir`, streamed to disk while it is
/// hashed, and keep it only when its size and SHA-256 are what the signed
/// `latest.json` says. `progress` hears the bytes so far. Blocking.
pub fn download(release: &Release, dir: &Path, progress: impl Fn(u64)) -> Result<PathBuf, String> {
    use std::io::Write;
    if release.size > MOST_BYTES {
        return Err("the release is larger than it should be".into());
    }
    let want = from_hex(release.sha256.trim()).ok_or("the release's checksum isn't hex")?;
    let r = agent()
        .get(&release.url)
        .call()
        .map_err(|e| format!("couldn't download the update ({e})"))?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let name = format!("KodAct-Setup-{}.exe", release.version.replace(['/', '\\', '.'], "_"));
    let path = dir.join(name);
    let part = path.with_extension("part");
    let mut out = std::fs::File::create(&part).map_err(|e| format!("couldn't save the update ({e})"))?;
    let mut hash = ring::digest::Context::new(&ring::digest::SHA256);
    let mut reader = r.into_reader().take(release.size + 1);
    let (mut buf, mut done) = (vec![0u8; 64 * 1024], 0u64);
    let result = loop {
        match reader.read(&mut buf) {
            Ok(0) => break Ok(()),
            Ok(n) => {
                done += n as u64;
                if done > release.size {
                    break Err("the download is larger than the release says".to_string());
                }
                hash.update(&buf[..n]);
                if let Err(e) = out.write_all(&buf[..n]) {
                    break Err(format!("couldn't save the update ({e})"));
                }
                progress(done);
            }
            Err(e) => break Err(format!("the download broke off ({e})")),
        }
    };
    drop(out);
    let checked = result.and_then(|()| {
        if done != release.size {
            Err("the download is incomplete".to_string())
        } else if hash.finish().as_ref() != want.as_slice() {
            Err("the download doesn't match the release's checksum".to_string())
        } else {
            Ok(())
        }
    });
    match checked {
        Ok(()) => {
            std::fs::rename(&part, &path).map_err(|e| format!("couldn't save the update ({e})"))?;
            // Runnable where that is a bit of its own (a test's stand-in setup).
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755));
            }
            Ok(path)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            Err(e)
        }
    }
}

/// Hand over to the setup: it waits for this process to end, installs over
/// the folder KodAct runs from, and opens it again when `reopen` (Restart),
/// or leaves it closed (installing as you quit). The caller then quits.
pub fn apply(setup: &Path, reopen: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe.parent().ok_or("KodAct's folder is unknown")?;
    let mut c = std::process::Command::new(setup);
    c.args(["--update", "--dir"])
        .arg(dir)
        .args(["--wait", &std::process::id().to_string()]);
    if !reopen {
        c.arg("--no-launch");
    }
    c.spawn().map(drop).map_err(|e| format!("couldn't start the update ({e})"))
}

/// An update handed to the setup, remembered across the restart (in the
/// window settings), so the next launch can say how it went.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, Deserialize)]
pub struct Pending {
    pub version: String,
    pub notes: String,
}

/// What the first launch after an update says, once.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// It worked: this is the new version, and what changed.
    Updated { version: String, notes: String },
    /// It didn't: why, from the setup's log. This version is still here.
    Failed(String),
}

/// Where the setup leaves what went wrong.
pub fn failure_log() -> PathBuf {
    std::env::temp_dir().join("KodAct-update.log")
}

/// How the update handed over last time went: running the version it was
/// for means it worked; otherwise the setup's log says why (or nothing
/// does: it never ran, say so plainly).
pub fn news(pending: &Pending, running: &str, log: Option<String>) -> News {
    if !is_newer(&pending.version, running) {
        return News::Updated {
            version: running.to_string(),
            notes: pending.notes.clone(),
        };
    }
    let why = log
        .as_deref()
        .and_then(|l| l.lines().find(|l| !l.trim().is_empty()))
        .map(|l| l.split_once("failed: ").map_or(l, |(_, why)| why).trim().to_string())
        .unwrap_or_else(|| "the setup didn't finish".into());
    // The setup's words are for someone installing by hand; say what
    // happened instead.
    let why = if why.starts_with("KodAct is open") {
        "KodAct or one of its chats was still running when the setup went to replace it".into()
    } else {
        why
    };
    News::Failed(why)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    fn pair() -> Ed25519KeyPair {
        let rng = ring::rand::SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
        Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap()
    }

    const JSON: &str = r#"{"version":"0.2.0","notes":"Faster.","url":"https://x/KodAct-Setup-0.2.0.exe","sha256":"00","size":3}"#;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("v1.0.0", "0.9.0"));
        assert!(is_newer("0.2.0", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0-beta", "0.1.0"));
        assert!(!is_newer("nonsense", "0.1.0"));
    }

    #[test]
    fn only_a_release_signed_by_the_key_is_trusted() {
        let k = pair();
        let public = k.public_key().as_ref().to_vec();
        let sig = to_hex(k.sign(JSON.as_bytes()).as_ref());
        let r = verify(JSON.as_bytes(), &sig, &public).unwrap();
        assert_eq!((r.version.as_str(), r.size), ("0.2.0", 3));
        // One byte changed, another key, or no signature: refused.
        let tampered = JSON.replace("0.2.0\",\"notes", "9.9.9\",\"notes");
        assert!(verify(tampered.as_bytes(), &sig, &public).is_err());
        let other = pair();
        assert!(verify(JSON.as_bytes(), &sig, other.public_key().as_ref()).is_err());
        assert!(verify(JSON.as_bytes(), "", &public).is_err());
    }

    #[test]
    fn the_launch_after_an_update_says_how_it_went() {
        let p = Pending { version: "0.2.0".into(), notes: "Faster.".into() };
        assert_eq!(
            news(&p, "0.2.0", None),
            News::Updated { version: "0.2.0".into(), notes: "Faster.".into() }
        );
        let log = "Updating KodAct (waited for process Some(7)) failed: KodAct is open.\n";
        assert_eq!(
            news(&p, "0.1.0", Some(log.into())),
            News::Failed(
                "KodAct or one of its chats was still running when the setup went to replace it".into()
            )
        );
        let log = "Updating KodAct (waited for process None) failed: Disk full\n";
        assert_eq!(news(&p, "0.1.0", Some(log.into())), News::Failed("Disk full".into()));
        assert_eq!(
            news(&p, "0.1.0", None),
            News::Failed("the setup didn't finish".into())
        );
    }

    #[test]
    fn hex_round_trips() {
        assert_eq!(from_hex(&to_hex(&[0, 15, 255])), Some(vec![0, 15, 255]));
        assert_eq!(from_hex("abc"), None);
        assert_eq!(from_hex("zz"), None);
    }

    /// A one-shot HTTP server on localhost that answers with `body`.
    fn serve(body: Vec<u8>) -> String {
        use std::io::{BufRead, BufReader, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let mut r = BufReader::new(c.try_clone().unwrap());
            let mut line = String::new();
            while r.read_line(&mut line).unwrap() > 2 {
                line.clear();
            }
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = c.write_all(head.as_bytes());
            let _ = c.write_all(&body);
        });
        format!("http://{addr}/KodAct-Setup.exe")
    }

    fn release_for(body: &[u8], url: String) -> Release {
        Release {
            version: "0.2.0".into(),
            notes: String::new(),
            url,
            sha256: to_hex(ring::digest::digest(&ring::digest::SHA256, body).as_ref()),
            size: body.len() as u64,
        }
    }

    #[test]
    fn a_download_is_kept_only_when_it_matches_the_release() {
        let dir = std::env::temp_dir().join(format!("kodact-update-test-{}", std::process::id()));
        let body = b"MZ a setup".to_vec();
        // The right bytes: kept, with progress heard.
        let heard = std::cell::Cell::new(0);
        let r = release_for(&body, serve(body.clone()));
        let path = download(&r, &dir, |n| heard.set(n)).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), body);
        assert_eq!(heard.get(), body.len() as u64);
        // Other bytes of the same length: refused, nothing left behind.
        let mut r = release_for(&body, serve(b"MZ a virus".to_vec()));
        r.version = "0.3.0".into();
        assert!(download(&r, &dir, |_| ()).unwrap_err().contains("checksum"));
        // Fewer bytes than the release says: refused.
        let mut r = release_for(&body, serve(b"MZ".to_vec()));
        r.version = "0.4.0".into();
        assert!(download(&r, &dir, |_| ()).unwrap_err().contains("incomplete"));
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left.len(), 1, "{left:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The built-in key is empty or a whole Ed25519 public key: a half-pasted
    /// key would turn updates off without a word.
    #[test]
    fn the_built_in_key_is_whole_or_absent() {
        let k = PUBLIC_KEY.trim();
        assert!(k.is_empty() || key().is_some(), "assets/update_key.hex: {k:?}");
    }
}
