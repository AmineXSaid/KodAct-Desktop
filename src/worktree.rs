//! A chat's own git worktree: a checkout of the project on a branch of its
//! own, so two chats in one repository never edit the same files.
//!
//! - Made on the chat's first message, when the composer's Worktree toggle is
//!   on: `git worktree add -b kodact/<slug> <dir> <base>`.
//! - Local worktrees live in KodAct's local data folder (on Windows
//!   `%LOCALAPPDATA%\KodAct\worktrees`, never the roaming profile); a remote
//!   project's under `~/.kodact/worktrees` on that machine.
//! - Removing one never deletes its branch: the work stays in the repository.
//!
//! The chat keeps the folder for good once KodAct CLI has written its
//! conversation there (it files conversations by the folder they ran in).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::remote::{self, Remote};

/// Prefix of every branch KodAct makes.
pub const BRANCH_PREFIX: &str = "kodact/";
/// A slug's longest, before its tag.
const SLUG_MAX: usize = 32;
const REMOTE_TIMEOUT: Duration = Duration::from_secs(60);

/// A chat's worktree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Worktree {
    /// Its branch, `kodact/<slug>-<tag>`.
    pub branch: String,
    /// The folder: a local path, or a remote project path
    /// (`Remote::to_path`, `ssh://host/~/.kodact/worktrees/…`).
    pub path: PathBuf,
    /// The branch it started from.
    pub base: String,
}

impl Worktree {
    /// Where it is on a remote, when it is on one.
    pub fn remote(&self) -> Option<Remote> {
        Remote::parse(&self.path)
    }

    /// The branch without KodAct's prefix, for tight places.
    pub fn short_branch(&self) -> &str {
        self.branch.strip_prefix(BRANCH_PREFIX).unwrap_or(&self.branch)
    }
}

/// Where the repository is: this computer, or a folder on a target.
#[derive(Clone, Debug)]
pub enum Place {
    Local(PathBuf),
    Remote(Remote, remote::Extra),
}

/// What a worktree holds that removing it would lose or leave.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pending {
    /// Files changed and not committed.
    pub dirty: usize,
    /// Commits on its branch that its base doesn't have.
    pub ahead: usize,
    /// Commits origin doesn't have yet; None when the branch was never pushed.
    pub unpushed: Option<usize>,
}

impl Pending {
    /// The Worktree card's line: "3 files changed · 2 commits ahead of main".
    pub fn summary(&self, base: &str) -> String {
        let plural = |n: usize| if n == 1 { "" } else { "s" };
        let mut parts = vec![];
        if self.dirty > 0 {
            parts.push(format!("{} file{} not committed", self.dirty, plural(self.dirty)));
        }
        if self.ahead > 0 {
            parts.push(format!("{} commit{} ahead of {base}", self.ahead, plural(self.ahead)));
        }
        match self.unpushed {
            Some(n) if n > 0 => parts.push(format!("{n} not pushed")),
            Some(_) if self.ahead > 0 => parts.push("pushed".into()),
            _ => {}
        }
        if parts.is_empty() {
            format!("Up to date with {base}")
        } else {
            parts.join(" · ")
        }
    }
}

/// How a pull request was opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrOpened {
    /// `gh` made it: its address.
    Made(String),
    /// No `gh` (or it failed): GitHub's page to make one, to open in the browser.
    Compare(String),
}

/// A few words as a branch-safe slug: lowercase ASCII words joined by `-`.
pub fn slug(words: &str) -> String {
    let mut out = String::new();
    for word in words
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        let word = word.to_ascii_lowercase();
        let extra = usize::from(!out.is_empty()) + word.len();
        if out.len() + extra > SLUG_MAX {
            if out.is_empty() {
                out.push_str(&word[..SLUG_MAX]);
            }
            break;
        }
        if !out.is_empty() {
            out.push('-');
        }
        out.push_str(&word);
    }
    if out.is_empty() {
        "chat".into()
    } else {
        out
    }
}

/// A short tag from `seed` (a session id), so two chats named alike differ.
fn tag(seed: &str, bump: u32) -> String {
    format!("{:04x}", (fnv(&format!("{seed}:{bump}")) & 0xffff) as u16)
}

/// The branch for a new chat: `kodact/<slug>-<tag>`, never one in `taken`.
pub fn branch_for(words: &str, seed: &str, taken: &[String]) -> String {
    let base = slug(words);
    (0..)
        .map(|bump| format!("{BRANCH_PREFIX}{base}-{}", tag(seed, bump)))
        .find(|b| !taken.iter().any(|t| t == b))
        .expect("an unbounded range ends in a free name")
}

/// FNV-1a, 64 bits: stable across builds (unlike `DefaultHasher`).
fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// A repository's own folder under the worktrees root: its name, and a hash
/// of where it is, so two repositories with one name stay apart.
pub fn repo_folder(name: &str, location: &str) -> String {
    format!("{}-{:08x}", slug(name), fnv(location) as u32)
}

/// The folder a branch's worktree goes in, under `repo` (`repo_folder`).
fn leaf(branch: &str) -> String {
    branch
        .strip_prefix(BRANCH_PREFIX)
        .unwrap_or(branch)
        .replace('/', "-")
}

/// Where local worktrees live.
pub fn local_root() -> PathBuf {
    if let Some(d) = std::env::var_os("KODACT_WORKTREES") {
        return PathBuf::from(d);
    }
    #[cfg(windows)]
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local).join("KodAct").join("worktrees");
    }
    crate::profile::dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("worktrees")
}

/// The folder for `branch` of the local repository at `project`.
pub fn local_dir(root: &Path, project: &Path, branch: &str) -> PathBuf {
    let name = project
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "project".into());
    root.join(repo_folder(&name, &project.to_string_lossy()))
        .join(leaf(branch))
}

/// The folder for `branch` of a remote repository, on that machine.
pub fn remote_dir(project: &Remote, branch: &str) -> Remote {
    Remote {
        target: project.target.clone(),
        path: format!(
            "~/.kodact/worktrees/{}/{}",
            repo_folder(&project.name(), &project.to_path().to_string_lossy()),
            leaf(branch)
        ),
    }
}

/// How many entries `git status --porcelain` lists.
pub fn count_dirty(porcelain: &str) -> usize {
    porcelain.lines().filter(|l| !l.trim().is_empty()).count()
}

/// Shell: `x PATH` prints PATH with a leading `~` as the remote home
/// (the folders here are given as `~/…`, which no shell expands in quotes).
const EXPAND_HOME: &str =
    "x() { case $1 in \"~\"|\"~/\"*) printf '%s' \"$HOME${1#\\~}\";; *) printf '%s' \"$1\";; esac; }; ";

/// Shell: `git -C $1 $2…` on a remote, each `~` path expanded.
fn git_script() -> String {
    format!(
        "{EXPAND_HOME}d=$(x \"$1\"); shift; \
         for a do shift; set -- \"$@\" \"$(x \"$a\")\"; done; exec git -C \"$d\" \"$@\""
    )
}

/// Shell: make the folder `$1` (and those above it) on a remote.
fn mkdir_script() -> String {
    format!("{EXPAND_HOME}mkdir -p \"$(x \"$1\")\"")
}

/// Run git in the repository (`-C dir` on a remote) and return its output.
fn git(place: &Place, dir: &str, args: &[&str]) -> Result<String, String> {
    match place {
        Place::Local(_) => {
            let mut all = vec!["-c", "core.longpaths=true"];
            all.extend_from_slice(args);
            crate::git_status::run("git", Path::new(dir), &all)
        }
        Place::Remote(r, extra) => {
            let script = git_script();
            let mut all = vec![dir.to_string()];
            all.extend(args.iter().map(|a| a.to_string()));
            remote::run(&r.target, &script, &all, b"", REMOTE_TIMEOUT, extra)
                .map(|o| String::from_utf8_lossy(&o).into_owned())
                .map_err(|e| e.to_string())
        }
    }
}

impl Place {
    /// The repository's folder, as git is given it.
    fn repo(&self) -> String {
        match self {
            Place::Local(p) => p.to_string_lossy().into_owned(),
            Place::Remote(r, _) => r.path.clone(),
        }
    }

    /// A worktree's folder, as git is given it.
    fn dir_of(&self, wt: &Worktree) -> String {
        match (self, wt.remote()) {
            (Place::Remote(..), Some(r)) => r.path,
            _ => wt.path.to_string_lossy().into_owned(),
        }
    }
}

/// The repository's current branch (`HEAD`), or None when it is not a
/// repository with a commit yet.
pub fn head_branch(place: &Place) -> Option<String> {
    let out = git(place, &place.repo(), &["rev-parse", "--abbrev-ref", "HEAD"]).ok()?;
    let b = out.trim();
    (!b.is_empty()).then(|| b.to_string())
}

/// The branches the repository has, so a new one is never taken.
fn branches(place: &Place) -> Vec<String> {
    git(place, &place.repo(), &["branch", "--format=%(refname:short)"])
        .map(|o| o.lines().map(|l| l.trim().to_string()).collect())
        .unwrap_or_default()
}

/// Make a worktree for a new chat: a branch named from `words` off the
/// current branch, in its own folder. Blocking: call off the UI thread.
pub fn create(place: &Place, words: &str, seed: &str) -> Result<Worktree, String> {
    let base = head_branch(place).ok_or_else(|| {
        "This folder isn't a git repository with a commit yet, so it can't have worktrees."
            .to_string()
    })?;
    let branch = branch_for(words, seed, &branches(place));
    let (path, dir) = match place {
        Place::Local(project) => {
            let dir = local_dir(&local_root(), project, &branch);
            if let Some(parent) = dir.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("Couldn't make {}: {e}", parent.display()))?;
            }
            (dir.clone(), dir.to_string_lossy().into_owned())
        }
        Place::Remote(project, _) => {
            let r = remote_dir(project, &branch);
            // git makes the last folder; the ones above it must exist.
            let parent = r.path.rsplit_once('/').map_or("~", |(p, _)| p).to_string();
            if let Place::Remote(_, extra) = place {
                let script = mkdir_script();
                remote::run(&r.target, &script, &[parent], b"", REMOTE_TIMEOUT, extra)
                    .map_err(|e| e.to_string())?;
            }
            (r.to_path(), r.path.clone())
        }
    };
    git(
        place,
        &place.repo(),
        &["worktree", "add", "-b", &branch, &dir, &base],
    )?;
    Ok(Worktree { branch, path, base })
}

/// What removing `wt` would leave behind: uncommitted files, commits the
/// base lacks. Blocking.
pub fn pending(place: &Place, wt: &Worktree) -> Result<Pending, String> {
    let dir = place.dir_of(wt);
    let dirty = count_dirty(&git(place, &dir, &["status", "--porcelain"])?);
    let range = format!("{}..{}", wt.base, wt.branch);
    let ahead = git(place, &dir, &["rev-list", "--count", &range])
        .ok()
        .and_then(|o| o.trim().parse().ok())
        .unwrap_or(0);
    // Never pushed: no origin branch to count against.
    let upstream = format!("origin/{}..{}", wt.branch, wt.branch);
    let unpushed = git(place, &dir, &["rev-list", "--count", &upstream])
        .ok()
        .and_then(|o| o.trim().parse().ok());
    Ok(Pending { dirty, ahead, unpushed })
}

/// Commit everything the worktree changed with `message`; returns the new
/// commit's short id. Blocking.
pub fn commit(place: &Place, wt: &Worktree, message: &str) -> Result<String, String> {
    let message = message.trim();
    if message.is_empty() {
        return Err("Write a commit message first.".into());
    }
    let dir = place.dir_of(wt);
    if count_dirty(&git(place, &dir, &["status", "--porcelain"])?) == 0 {
        return Err("There is nothing to commit: every change is already committed.".into());
    }
    git(place, &dir, &["add", "-A"])?;
    git(place, &dir, &["commit", "-q", "-m", message])?;
    git(place, &dir, &["rev-parse", "--short", "HEAD"]).map(|o| o.trim().to_string())
}

/// Push the worktree's branch to origin, tracking it. Blocking.
pub fn push(place: &Place, wt: &Worktree) -> Result<(), String> {
    git(place, &place.dir_of(wt), &["push", "-q", "-u", "origin", &wt.branch]).map(|_| ())
}

/// `gh`'s arguments to open a pull request from the worktree's branch.
pub fn pr_args(wt: &Worktree) -> Vec<String> {
    ["pr", "create", "--head", &wt.branch, "--base", &wt.base, "--fill"]
        .iter()
        .map(|a| a.to_string())
        .collect()
}

/// GitHub's page to open a pull request from `branch` into `base`, for a
/// repository whose origin is `origin` (None when it isn't on GitHub).
pub fn compare_url(origin: &str, base: &str, branch: &str) -> Option<String> {
    let (owner, name) = crate::git_status::github_repo(origin.trim())?;
    Some(format!(
        "https://github.com/{owner}/{name}/compare/{}...{}?expand=1",
        crate::git_status::url_encode_component(base),
        crate::git_status::url_encode_component(branch)
    ))
}

/// Open a pull request from the worktree's branch: with `gh` here when it
/// is installed and signed in, else GitHub's page to make one. Push first.
/// Blocking.
pub fn open_pr(place: &Place, wt: &Worktree) -> Result<PrOpened, String> {
    let dir = place.dir_of(wt);
    if let Place::Local(_) = place {
        let args = pr_args(wt);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        if let Ok(out) = crate::git_status::run("gh", Path::new(&dir), &args) {
            if let Some(url) = out.lines().rev().find(|l| l.starts_with("http")) {
                return Ok(PrOpened::Made(url.trim().to_string()));
            }
        }
    }
    let origin = git(place, &dir, &["remote", "get-url", "origin"])
        .map_err(|_| "The repository has no origin to open a pull request on.".to_string())?;
    compare_url(&origin, &wt.base, &wt.branch)
        .map(PrOpened::Compare)
        .ok_or_else(|| "Its origin isn't on GitHub: open the pull request on your forge.".into())
}

/// Merge the worktree's branch into its base, in the project's own
/// checkout, with a merge commit. Refused unless that checkout is on the
/// base and clean, and the worktree has committed everything. On a
/// conflict the merge is taken back and nothing changes. Blocking.
pub fn merge_back(place: &Place, wt: &Worktree) -> Result<(), String> {
    let repo = place.repo();
    let on = head_branch(place).unwrap_or_default();
    if on != wt.base {
        return Err(format!(
            "The project's checkout is on {on}, not {}. Switch it to {} first.",
            wt.base, wt.base
        ));
    }
    if count_dirty(&git(place, &repo, &["status", "--porcelain", "--untracked-files=no"])?) > 0 {
        return Err(format!(
            "The project's checkout of {} has changes not committed. Commit or stash them first.",
            wt.base
        ));
    }
    let pending = pending(place, wt)?;
    if pending.dirty > 0 {
        return Err("The chat has changes not committed yet. Commit them first.".into());
    }
    if pending.ahead == 0 {
        return Err(format!("Nothing to merge: {} has every commit of {}.", wt.base, wt.branch));
    }
    let message = format!("Merge {} into {}", wt.branch, wt.base);
    if let Err(e) = git(place, &repo, &["merge", "--no-ff", "-q", "-m", &message, &wt.branch]) {
        let _ = git(place, &repo, &["merge", "--abort"]);
        let first = e.lines().find(|l| l.contains("CONFLICT")).unwrap_or(e.trim());
        return Err(format!(
            "{} conflicts with {}, so nothing was merged. {first}",
            wt.branch, wt.base
        ));
    }
    Ok(())
}

/// The worktree's folder is still there.
pub fn exists(place: &Place, wt: &Worktree) -> bool {
    match place {
        Place::Local(_) => wt.path.is_dir(),
        Place::Remote(..) => git(place, &place.dir_of(wt), &["rev-parse", "--git-dir"]).is_ok(),
    }
}

/// Take the worktree's folder away; its branch stays. `force` also drops
/// uncommitted changes. Blocking.
pub fn remove(place: &Place, wt: &Worktree, force: bool) -> Result<(), String> {
    let dir = place.dir_of(wt);
    let mut args = vec!["worktree", "remove"];
    if force {
        args.push("--force");
    }
    args.push(&dir);
    let result = git(place, &place.repo(), &args).map(|_| ());
    let _ = git(place, &place.repo(), &["worktree", "prune"]);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_are_short_lowercase_words() {
        assert_eq!(slug("Fix the login bug!"), "fix-the-login-bug");
        assert_eq!(slug("  Ünïcode — only  "), "n-code-only");
        assert_eq!(slug("???"), "chat");
        assert!(slug(&"word ".repeat(40)).len() <= SLUG_MAX);
        assert_eq!(slug(&"x".repeat(80)).len(), SLUG_MAX);
    }

    #[test]
    fn branch_names_avoid_taken_ones() {
        let a = branch_for("Add tests", "s1", &[]);
        assert!(a.starts_with("kodact/add-tests-"), "{a}");
        let b = branch_for("Add tests", "s1", &[a.clone()]);
        assert_ne!(a, b);
        // The same seed gives the same name (stable across builds).
        assert_eq!(a, branch_for("Add tests", "s1", &[]));
    }

    #[test]
    fn local_folders_keep_same_named_repos_apart() {
        let root = Path::new("/w");
        let a = local_dir(root, Path::new("/a/app"), "kodact/x-1234");
        let b = local_dir(root, Path::new("/b/app"), "kodact/x-1234");
        assert_ne!(a, b);
        assert!(a.ends_with("x-1234"));
        assert!(a.parent().unwrap().file_name().unwrap().to_string_lossy().starts_with("app-"));
    }

    #[test]
    fn remote_folders_sit_in_the_remote_home() {
        let p = Remote::parse(Path::new("ssh://box/~/src/app")).unwrap();
        let r = remote_dir(&p, "kodact/y-00ff");
        assert!(r.path.starts_with("~/.kodact/worktrees/app-"), "{}", r.path);
        assert!(r.path.ends_with("/y-00ff"));
        assert_eq!(Remote::parse(&r.to_path()), Some(r));
    }

    #[test]
    fn counts_changed_files() {
        assert_eq!(count_dirty(" M a\n?? b\n"), 2);
        assert_eq!(count_dirty(""), 0);
    }

    #[test]
    fn the_card_says_what_the_worktree_holds() {
        let p = |dirty, ahead, unpushed| Pending { dirty, ahead, unpushed };
        assert_eq!(p(0, 0, None).summary("main"), "Up to date with main");
        assert_eq!(p(3, 0, None).summary("main"), "3 files not committed");
        assert_eq!(p(0, 2, None).summary("main"), "2 commits ahead of main");
        assert_eq!(p(1, 1, Some(1)).summary("dev"), "1 file not committed · 1 commit ahead of dev · 1 not pushed");
        assert_eq!(p(0, 2, Some(0)).summary("main"), "2 commits ahead of main · pushed");
    }

    #[test]
    fn a_pull_request_opens_from_the_branch_into_its_base() {
        let wt = Worktree { branch: "kodact/fix-1".into(), path: "/w".into(), base: "main".into() };
        assert_eq!(
            pr_args(&wt),
            ["pr", "create", "--head", "kodact/fix-1", "--base", "main", "--fill"]
        );
        assert_eq!(
            compare_url("git@github.com:me/app.git\n", "main", "kodact/fix-1").as_deref(),
            Some("https://github.com/me/app/compare/main...kodact%2Ffix-1?expand=1")
        );
        assert_eq!(compare_url("https://gitlab.com/me/app", "main", "x"), None);
    }

    #[test]
    fn worktrees_round_trip_through_serde() {
        let w = Worktree {
            branch: "kodact/a-0001".into(),
            path: "/w/a".into(),
            base: "main".into(),
        };
        let back: Worktree = serde_json::from_str(&serde_json::to_string(&w).unwrap()).unwrap();
        assert_eq!(back, w);
        assert_eq!(w.short_branch(), "a-0001");
        assert!(w.remote().is_none());
    }

    /// The remote scripts, run by a local `sh` with its own home: `~` paths
    /// land in the home, never in the repository.
    #[cfg(unix)]
    #[test]
    fn remote_scripts_expand_the_home() {
        let home = std::env::temp_dir().join(format!("kodact-wt-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(home.join("repo")).unwrap();
        let sh = |script: &str, args: &[&str]| {
            std::process::Command::new("sh")
                .arg("-c")
                .arg(script)
                .arg("sh")
                .args(args)
                .env("HOME", &home)
                .output()
                .unwrap()
        };
        let git = git_script();
        if !sh(&git, &["~/repo", "init", "-q", "-b", "main"]).status.success() {
            eprintln!("git isn't installed: skipped");
            return;
        }
        let out = sh(
            &git,
            &["~/repo", "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "one"],
        );
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        assert!(sh(&mkdir_script(), &["~/.kodact/worktrees/repo-1"]).status.success());
        let out = sh(
            &git,
            &["~/repo", "worktree", "add", "-b", "kodact/x-1", "~/.kodact/worktrees/repo-1/x-1", "main"],
        );
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        assert!(home.join(".kodact/worktrees/repo-1/x-1/.git").exists());
        assert!(!home.join("repo/~").exists());
        let _ = std::fs::remove_dir_all(&home);
    }

    /// One worktree root for every test here: they run at once, and the
    /// variable is the whole process's. Each project gets its own folder in it.
    fn shared_root() -> PathBuf {
        std::env::temp_dir().join(format!("kodact-wt-root-{}", std::process::id()))
    }

    /// A real repository: make a worktree, see what it holds, remove it.
    #[test]
    fn makes_and_removes_a_real_worktree() {
        let tmp = std::env::temp_dir().join(format!("kodact-wt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let repo = tmp.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        let sh = |args: &[&str]| crate::git_status::run("git", &repo, args);
        if sh(&["init", "-q", "-b", "main"]).is_err() {
            eprintln!("git isn't installed: skipped");
            return;
        }
        std::fs::write(repo.join("a.txt"), "one\n").unwrap();
        sh(&["add", "."]).unwrap();
        sh(&["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "one"]).unwrap();

        std::env::set_var("KODACT_WORKTREES", shared_root());
        let place = Place::Local(repo.clone());
        let wt = create(&place, "Edit a", "seed").unwrap();
        assert_eq!(wt.base, "main");
        assert!(wt.path.join("a.txt").is_file());
        assert!(exists(&place, &wt));
        assert_eq!(pending(&place, &wt).unwrap(), Pending::default());

        std::fs::write(wt.path.join("a.txt"), "two\n").unwrap();
        assert_eq!(pending(&place, &wt).unwrap().dirty, 1);
        // The project's own checkout is untouched.
        assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "one\n");
        // Dirty: a plain remove refuses, a forced one goes.
        assert!(remove(&place, &wt, false).is_err());
        remove(&place, &wt, true).unwrap();
        assert!(!wt.path.exists());
        // The branch stays.
        assert!(branches(&place).contains(&wt.branch));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// A real repository: commit in a worktree, then merge it back, and the
    /// refusals that keep the project's checkout safe.
    #[test]
    fn commits_and_merges_a_worktree_back() {
        let tmp = std::env::temp_dir().join(format!("kodact-wt-merge-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let repo = tmp.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        let sh = |dir: &Path, args: &[&str]| crate::git_status::run("git", dir, args);
        if sh(&repo, &["init", "-q", "-b", "main"]).is_err() {
            eprintln!("git isn't installed: skipped");
            return;
        }
        sh(&repo, &["config", "user.name", "t"]).unwrap();
        sh(&repo, &["config", "user.email", "t@t"]).unwrap();
        std::fs::write(repo.join("a.txt"), "one\n").unwrap();
        sh(&repo, &["add", "."]).unwrap();
        sh(&repo, &["commit", "-qm", "one"]).unwrap();

        std::env::set_var("KODACT_WORKTREES", shared_root());
        let place = Place::Local(repo.clone());
        let wt = create(&place, "Merge me", "seed-merge").unwrap();
        // Nothing changed yet: nothing to commit, nothing to merge.
        assert!(commit(&place, &wt, "Empty").is_err());
        assert!(merge_back(&place, &wt).unwrap_err().contains("Nothing to merge"));

        std::fs::write(wt.path.join("b.txt"), "new\n").unwrap();
        assert!(merge_back(&place, &wt).unwrap_err().contains("Commit them first"));
        assert!(commit(&place, &wt, "  ").is_err());
        let id = commit(&place, &wt, "Add b").unwrap();
        assert!(!id.is_empty());
        let p = pending(&place, &wt).unwrap();
        assert_eq!((p.dirty, p.ahead, p.unpushed), (0, 1, None));

        // The project's checkout must be clean and on the base.
        std::fs::write(repo.join("a.txt"), "edited\n").unwrap();
        assert!(merge_back(&place, &wt).unwrap_err().contains("not committed"));
        sh(&repo, &["checkout", "-q", "--", "a.txt"]).unwrap();
        sh(&repo, &["checkout", "-q", "-b", "other"]).unwrap();
        assert!(merge_back(&place, &wt).unwrap_err().contains("Switch it to main"));
        sh(&repo, &["checkout", "-q", "main"]).unwrap();

        merge_back(&place, &wt).unwrap();
        assert_eq!(std::fs::read_to_string(repo.join("b.txt")).unwrap(), "new\n");
        // A merge commit: two parents.
        let parents = sh(&repo, &["rev-list", "--parents", "-n", "1", "HEAD"]).unwrap();
        assert_eq!(parents.split_whitespace().count(), 3);
        assert_eq!(pending(&place, &wt).unwrap().ahead, 0);

        // A conflict is taken back: main stays as it was.
        std::fs::write(wt.path.join("a.txt"), "from the chat\n").unwrap();
        commit(&place, &wt, "Chat edits a").unwrap();
        std::fs::write(repo.join("a.txt"), "from main\n").unwrap();
        sh(&repo, &["commit", "-qam", "Main edits a"]).unwrap();
        let before = sh(&repo, &["rev-parse", "HEAD"]).unwrap();
        assert!(merge_back(&place, &wt).unwrap_err().contains("conflicts"));
        assert_eq!(sh(&repo, &["rev-parse", "HEAD"]).unwrap(), before);
        assert_eq!(std::fs::read_to_string(repo.join("a.txt")).unwrap(), "from main\n");
        assert_eq!(count_dirty(&sh(&repo, &["status", "--porcelain"]).unwrap()), 0);

        remove(&place, &wt, true).unwrap();
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
