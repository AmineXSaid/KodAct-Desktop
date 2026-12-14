//! Saving a file KodAct made into your Downloads folder, the way a browser
//! does: under its own name, or "name (1).md" when that is taken. Never
//! overwrites, and never writes outside the folder.

use std::io::Write as _;
use std::path::{Path, PathBuf};

/// Your Downloads folder: where the system says it is, as a browser asks.
/// On Windows it may have been moved (another drive, OneDrive), so
/// `%USERPROFILE%\\Downloads` can be a folder Explorer doesn't show as
/// Downloads; on Linux its name follows the language (`~/Téléchargements`).
pub fn dir() -> Option<PathBuf> {
    system_dir().or_else(|| crate::rules::home_dir().map(|h| h.join("Downloads")))
}

/// The Downloads folder Windows' shell knows (FOLDERID_Downloads).
#[cfg(windows)]
fn system_dir() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt as _;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath};
    let mut raw: windows_sys::core::PWSTR = std::ptr::null_mut();
    // SAFETY: the shell writes a NUL-terminated wide string it allocated,
    // read here up to its NUL and then freed with CoTaskMemFree, as the API
    // requires (also on failure, when it may still have set the pointer).
    unsafe {
        let ok = SHGetKnownFolderPath(&FOLDERID_Downloads, 0, std::ptr::null_mut(), &mut raw) == 0;
        let path = (ok && !raw.is_null()).then(|| {
            let len = (0..).take_while(|&i| *raw.add(i) != 0).count();
            PathBuf::from(std::ffi::OsString::from_wide(std::slice::from_raw_parts(raw, len)))
        });
        CoTaskMemFree(raw as *const _);
        path.filter(|p| p.is_absolute())
    }
}

/// The Downloads folder the desktop names in `user-dirs.dirs`
/// (`XDG_DOWNLOAD_DIR="$HOME/Téléchargements"`).
#[cfg(all(unix, not(target_os = "macos")))]
fn system_dir() -> Option<PathBuf> {
    let home = crate::rules::home_dir()?;
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".config"));
    let text = std::fs::read_to_string(config.join("user-dirs.dirs")).ok()?;
    xdg_download(&text, &home)
}

#[cfg(target_os = "macos")]
fn system_dir() -> Option<PathBuf> {
    None
}

/// `XDG_DOWNLOAD_DIR` from a `user-dirs.dirs` file, `$HOME` filled in. A
/// value of `$HOME/` alone means the desktop has no Downloads folder.
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
fn xdg_download(text: &str, home: &Path) -> Option<PathBuf> {
    let value = text.lines().find_map(|l| {
        let l = l.trim();
        l.strip_prefix("XDG_DOWNLOAD_DIR=")
    })?;
    let value = value.trim().trim_matches('"');
    let path = match value.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(value),
    };
    (path.is_absolute() && path != home).then_some(path)
}

/// A bare file name: no folders, no `..`, nothing Windows refuses.
pub fn clean_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_matches('.').to_string();
    if cleaned.is_empty() {
        "document.md".into()
    } else {
        cleaned
    }
}

/// The first free path for `name` in `dir`: `name`, else `name (1)`…
pub fn free_path(dir: &Path, name: &str) -> PathBuf {
    let name = clean_name(name);
    let free = candidates(&name).map(|n| dir.join(n)).find(|p| !p.exists());
    free.unwrap_or_else(|| dir.join(&name))
}

/// The names to try, in order: `plan.md`, `plan (1).md`, `plan (2).md`…
fn candidates(name: &str) -> impl Iterator<Item = String> + '_ {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
        _ => (name, String::new()),
    };
    std::iter::once(name.to_string()).chain((1..1000).map(move |n| format!("{stem} ({n}){ext}")))
}

/// Writes `bytes` into `dir` under `name`, or the first free variant of it.
/// Returns where it went. Blocking: call it off the UI thread.
pub fn save(dir: &Path, name: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let name = clean_name(name);
    for candidate in candidates(&name) {
        let path = dir.join(&candidate);
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut f) => {
                f.write_all(bytes)?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other("every name for this file is taken"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_stay_inside_the_folder() {
        assert_eq!(clean_name("plan.md"), "plan.md");
        assert_eq!(clean_name("../../etc/passwd"), "passwd");
        assert_eq!(clean_name(r"C:\Users\x\plan.md"), "plan.md");
        assert_eq!(clean_name("a:b?.md"), "a_b_.md");
        assert_eq!(clean_name(".."), "document.md");
        assert_eq!(clean_name(""), "document.md");
    }

    #[test]
    fn the_desktop_names_its_downloads_folder() {
        let home = Path::new("/home/amine");
        let dirs = "# written by xdg-user-dirs-update\nXDG_DESKTOP_DIR=\"$HOME/Bureau\"\nXDG_DOWNLOAD_DIR=\"$HOME/Téléchargements\"\n";
        assert_eq!(xdg_download(dirs, home), Some(home.join("Téléchargements")));
        assert_eq!(xdg_download("XDG_DOWNLOAD_DIR=\"/data/dl\"", home), Some(PathBuf::from("/data/dl")));
        // `$HOME/` alone: no Downloads folder; nothing named: the default.
        assert_eq!(xdg_download("XDG_DOWNLOAD_DIR=\"$HOME/\"", home), None);
        assert_eq!(xdg_download("XDG_DESKTOP_DIR=\"$HOME/Desktop\"", home), None);
    }

    #[test]
    fn never_overwrites() {
        let dir = std::env::temp_dir().join(format!("forge-dl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let a = save(&dir, "plan.md", b"one").unwrap();
        let b = save(&dir, "plan.md", b"two").unwrap();
        let c = save(&dir, "README", b"three").unwrap();
        let d = save(&dir, "README", b"four").unwrap();
        assert_eq!(a.file_name().unwrap(), "plan.md");
        assert_eq!(b.file_name().unwrap(), "plan (1).md");
        assert_eq!(d.file_name().unwrap(), "README (1)");
        assert_eq!(std::fs::read(&a).unwrap(), b"one");
        assert_eq!(std::fs::read(&b).unwrap(), b"two");
        assert_eq!(std::fs::read(&c).unwrap(), b"three");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
