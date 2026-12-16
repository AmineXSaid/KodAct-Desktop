//! Finding the other CLIs and checking their versions. KodAct CLI keeps its
//! own check (`engine.rs`); OpenCode and OMP are found on PATH, in their
//! usual install folders, or where `KODACT_OPENCODE_CLI` / `KODACT_OMP_CLI`
//! point, and run with `--version`.
//!
//! The floors are the versions Orca verified ACP on: OpenCode 1.18.31 on the
//! 1.x line and 2.0.14 on 2.x, OMP 17.0.5.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::AgentKind;

pub type Version = (u64, u64, u64);

/// Where a CLI stands on this computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Found and new enough.
    Ready,
    /// Found, but older than the floor.
    TooOld,
    /// Found, but its version couldn't be read.
    Unknown,
    /// Not found.
    Missing,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub kind: AgentKind,
    pub path: Option<PathBuf>,
    pub version: Option<Version>,
    pub state: State,
}

impl Found {
    /// The executable to start, or why it can't be.
    pub fn ready(&self) -> Result<PathBuf, String> {
        let name = self.kind.label();
        match (&self.state, &self.path) {
            (State::Ready | State::Unknown, Some(p)) => Ok(p.clone()),
            (State::TooOld, _) => Err(format!(
                "{name} {} is too old for KodAct: it needs {} or newer. Update it, then start the chat again.",
                self.version.map(show).unwrap_or_default(),
                floor_text(self.kind)
            )),
            _ => Err(format!(
                "{name} wasn't found. Install it, or set {} to its path, then start the chat again.",
                env_override(self.kind).unwrap_or("its path")
            )),
        }
    }

    /// One line for Settings.
    pub fn summary(&self) -> String {
        match self.state {
            State::Ready => format!("Version {}", self.version.map(show).unwrap_or_default()),
            State::TooOld => format!(
                "Version {} is too old: needs {}",
                self.version.map(show).unwrap_or_default(),
                floor_text(self.kind)
            ),
            State::Unknown => "Found, but its version couldn't be read".into(),
            State::Missing => "Not found".into(),
        }
    }
}

pub fn show(v: Version) -> String {
    format!("{}.{}.{}", v.0, v.1, v.2)
}

fn floor_text(kind: AgentKind) -> &'static str {
    match kind {
        AgentKind::Opencode => "1.18.31 (or 2.0.14 on 2.x)",
        AgentKind::Omp => "17.0.5",
        AgentKind::Kodact => "",
    }
}

/// The first `x.y.z` (or `x.y`) in what `--version` printed, `v` prefix
/// and all.
pub fn parse_version(text: &str) -> Option<Version> {
    for word in
        text.split(|c: char| c.is_whitespace() || c == '/' || c == '@' || c == '(' || c == ')')
    {
        let w = word.trim_start_matches(['v', 'V']);
        let core = w.split(['-', '+']).next().unwrap_or("");
        let parts: Vec<&str> = core.split('.').collect();
        if parts.len() < 2 || parts.len() > 4 {
            continue;
        }
        let nums: Option<Vec<u64>> = parts.iter().take(3).map(|p| p.parse().ok()).collect();
        if let Some(n) = nums {
            return Some((n[0], n[1], n.get(2).copied().unwrap_or(0)));
        }
    }
    None
}

/// Whether `v` is new enough for ACP in KodAct.
pub fn meets_floor(kind: AgentKind, v: Version) -> bool {
    match kind {
        AgentKind::Opencode => match v.0 {
            0 => false,
            1 => v >= (1, 18, 31),
            2 => v >= (2, 0, 14),
            _ => true,
        },
        AgentKind::Omp => v >= (17, 0, 5),
        AgentKind::Kodact => true,
    }
}

fn env_override(kind: AgentKind) -> Option<&'static str> {
    match kind {
        AgentKind::Opencode => Some("KODACT_OPENCODE_CLI"),
        AgentKind::Omp => Some("KODACT_OMP_CLI"),
        AgentKind::Kodact => None,
    }
}

fn exe_name(kind: AgentKind) -> &'static str {
    match kind {
        AgentKind::Opencode => "opencode",
        AgentKind::Omp => "omp",
        AgentKind::Kodact => "kodact",
    }
}

/// Folders the installers put these CLIs in, which a GUI app's PATH may
/// lack (a shell profile adds them only to terminals).
fn usual_dirs(kind: AgentKind) -> Vec<PathBuf> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);
    let mut dirs = vec![];
    if let Some(h) = &home {
        if kind == AgentKind::Opencode {
            dirs.push(h.join(".opencode").join("bin"));
        }
        if kind == AgentKind::Omp {
            dirs.push(h.join(".omp").join("bin"));
        }
        dirs.push(h.join(".bun").join("bin"));
        dirs.push(h.join(".local").join("bin"));
        dirs.push(h.join(".npm-global").join("bin"));
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        dirs.push(PathBuf::from(appdata).join("npm"));
    }
    if cfg!(unix) {
        dirs.push(PathBuf::from("/usr/local/bin"));
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
    }
    dirs
}

/// The names to look for in a folder: on Windows with its executable
/// extensions (an npm install is a `.cmd`).
fn candidates(dir: &Path, name: &str) -> Vec<PathBuf> {
    if cfg!(windows) {
        let exts = std::env::var("PATHEXT").unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".into());
        exts.split(';')
            .filter(|e| !e.is_empty())
            .map(|e| dir.join(format!("{name}{}", e.to_ascii_lowercase())))
            .collect()
    } else {
        vec![dir.join(name)]
    }
}

/// Where the CLI is, if anywhere.
pub fn find(kind: AgentKind) -> Option<PathBuf> {
    // KodAct CLI ships beside the app (or KODACT_CLI names it).
    if kind == AgentKind::Kodact {
        return crate::backend::find_cli();
    }
    if let Some(var) = env_override(kind) {
        if let Some(p) = std::env::var_os(var)
            .map(PathBuf::from)
            .filter(|p| p.is_file())
        {
            return Some(p);
        }
    }
    let name = exe_name(kind);
    let path_dirs: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    path_dirs
        .into_iter()
        .chain(usual_dirs(kind))
        .flat_map(|d| candidates(&d, name))
        .find(|p| p.is_file())
}

/// What `path --version` says, waited for at most 10 seconds.
fn run_version(path: &Path) -> Option<String> {
    let mut cmd = std::process::Command::new(path);
    cmd.arg("--version")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if started.elapsed() < Duration::from_secs(10) => {
                std::thread::sleep(Duration::from_millis(30))
            }
            _ => {
                let _ = child.kill();
                return None;
            }
        }
    }
    let out = child.wait_with_output().ok()?;
    Some(format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    ))
}

fn check(kind: AgentKind) -> Found {
    let Some(path) = find(kind) else {
        return Found {
            kind,
            path: None,
            version: None,
            state: State::Missing,
        };
    };
    let version = run_version(&path).and_then(|t| parse_version(&t));
    let state = match version {
        Some(v) if meets_floor(kind, v) => State::Ready,
        Some(_) => State::TooOld,
        None => State::Unknown,
    };
    Found {
        kind,
        path: Some(path),
        version,
        state,
    }
}

static CACHE: Mutex<Vec<(AgentKind, Instant, Found)>> = Mutex::new(Vec::new());

/// The CLI's state, looked up again at most once a minute (or now, when
/// `fresh`), since starting a chat asks too.
pub fn detect(kind: AgentKind, fresh: bool) -> Found {
    if !fresh {
        let cache = CACHE.lock().unwrap();
        if let Some((_, at, f)) = cache.iter().find(|(k, _, _)| *k == kind) {
            if at.elapsed() < Duration::from_secs(60) {
                return f.clone();
            }
        }
    }
    let f = check(kind);
    let mut cache = CACHE.lock().unwrap();
    cache.retain(|(k, _, _)| *k != kind);
    cache.push((kind, Instant::now(), f.clone()));
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_read_from_odd_output() {
        assert_eq!(parse_version("1.18.31"), Some((1, 18, 31)));
        assert_eq!(parse_version("opencode v2.0.14\n"), Some((2, 0, 14)));
        assert_eq!(
            parse_version("omp/17.0.5 linux-x64 node-v22.1.0"),
            Some((17, 0, 5))
        );
        assert_eq!(
            parse_version("@oh-my-pi/cli@17.1.0-beta.2"),
            Some((17, 1, 0))
        );
        assert_eq!(parse_version("version 3.4"), Some((3, 4, 0)));
        assert_eq!(parse_version("no version here"), None);
        assert_eq!(parse_version(""), None);
    }

    #[test]
    fn floors_follow_each_line() {
        assert!(!meets_floor(AgentKind::Opencode, (1, 18, 30)));
        assert!(meets_floor(AgentKind::Opencode, (1, 18, 31)));
        assert!(meets_floor(AgentKind::Opencode, (1, 20, 0)));
        assert!(!meets_floor(AgentKind::Opencode, (2, 0, 13)));
        assert!(meets_floor(AgentKind::Opencode, (2, 0, 14)));
        assert!(meets_floor(AgentKind::Opencode, (3, 0, 0)));
        assert!(!meets_floor(AgentKind::Opencode, (0, 9, 0)));
        assert!(!meets_floor(AgentKind::Omp, (17, 0, 4)));
        assert!(meets_floor(AgentKind::Omp, (17, 0, 5)));
        assert!(meets_floor(AgentKind::Omp, (18, 0, 0)));
    }

    #[test]
    fn a_missing_or_old_cli_says_what_to_do() {
        let missing = Found {
            kind: AgentKind::Omp,
            path: None,
            version: None,
            state: State::Missing,
        };
        assert!(missing.ready().unwrap_err().contains("KODACT_OMP_CLI"));
        let old = Found {
            kind: AgentKind::Opencode,
            path: Some("/x/opencode".into()),
            version: Some((1, 2, 0)),
            state: State::TooOld,
        };
        assert!(old.ready().unwrap_err().contains("1.2.0"));
        assert_eq!(
            old.summary(),
            "Version 1.2.0 is too old: needs 1.18.31 (or 2.0.14 on 2.x)"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_cli_is_found_through_its_override_and_its_version_read() {
        let dir = std::env::temp_dir().join(format!("kodact-detect-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("omp");
        std::fs::write(&exe, "#!/bin/sh\necho 'omp 17.2.0'\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(
            run_version(&exe).and_then(|t| parse_version(&t)),
            Some((17, 2, 0))
        );
        let _ = std::fs::remove_file(&exe);
        let _ = std::fs::remove_dir(&dir);
    }
}
