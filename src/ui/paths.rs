//! Paths as the views show them: short enough to fit, keeping the end that
//! names the place (the project, the file), the whole path a click away.

use std::path::{Path, PathBuf, MAIN_SEPARATOR};

/// A path cut to its last `keep` parts, the rest as "…/": the folders that
/// place a file, or the end of a deep project folder. Either separator is
/// read; the result uses `/`, as the card and panel show paths.
pub fn tail(path: &str, keep: usize) -> String {
    let parts: Vec<&str> = path.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
    if parts.len() <= keep.max(1) {
        return path.to_string();
    }
    format!("…/{}", parts[parts.len() - keep.max(1)..].join("/"))
}

/// A folder under your home as `~/…`; any other path as it is.
pub fn home_short(path: &Path) -> String {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    under_home(path, home.map(PathBuf::from).as_deref())
}

fn under_home(path: &Path, home: Option<&Path>) -> String {
    match home {
        Some(h) if path.starts_with(h) && path != h => {
            let rest = path.strip_prefix(h).unwrap_or(path);
            format!("~{MAIN_SEPARATOR}{}", rest.display())
        }
        _ => path.display().to_string(),
    }
}

/// A project folder as one line: from the home, then its last three parts
/// ("~/src/kodact", "…/work/clients/acme-api").
pub fn folder_line(path: &Path) -> String {
    let short = home_short(path);
    if short.starts_with('~') && short.matches(['/', '\\']).count() <= 3 {
        return short;
    }
    tail(&short, 3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_keeps_its_last_parts() {
        assert_eq!(tail("/tmp/x/proj/docs/diagrams/a.html", 3), "…/docs/diagrams/a.html");
        assert_eq!(tail("src/main.rs", 3), "src/main.rs");
        assert_eq!(tail(r"C:\Users\me\proj\src\ui\a.rs", 3), "…/src/ui/a.rs");
        assert_eq!(tail("~/.kodact/worktrees/acme-1f2e/fix-login-9a0b", 2), "…/acme-1f2e/fix-login-9a0b");
        assert_eq!(tail("/a/b", 0), "…/b");
    }

    #[test]
    fn a_folder_under_home_reads_from_the_tilde() {
        let home = Path::new("/home/me");
        let sep = MAIN_SEPARATOR;
        assert_eq!(under_home(&home.join("src").join("kodact"), Some(home)), format!("~{sep}src{sep}kodact"));
        assert_eq!(under_home(home, Some(home)), "/home/me");
        assert_eq!(under_home(Path::new("/opt/elsewhere"), Some(home)), "/opt/elsewhere");
        assert_eq!(under_home(Path::new("/opt/elsewhere"), None), "/opt/elsewhere");
    }

    #[test]
    fn a_deep_folder_keeps_its_end() {
        assert_eq!(folder_line(Path::new("/srv/work/clients/acme/api")), "…/clients/acme/api");
        assert_eq!(folder_line(Path::new("/srv")), "/srv");
    }
}
