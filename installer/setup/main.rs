//! KodAct's setup: one dark window that installs the desktop app, KodAct CLI and what they work
//! with, for the person alone (no administrator rights), and later removes them
//! (`Uninstall.exe --uninstall`, the same program without its payload).
//!
//!   KodAct-Setup.exe                 the window
//!   KodAct-Setup.exe /S              installs everything, silently
//!   KodAct-Setup.exe --update --dir <folder> [--wait <pid>] [--no-launch]
//!                                    KodAct updating itself (`src/update.rs`): waits for it to
//!                                    close, installs over <folder> keeping your choices, opens it
//!                                    (not with --no-launch: you quit, and it installed meanwhile)
//!   Uninstall.exe --uninstall [/S]   removes KodAct
//!
//! Off Windows, or run without a payload, it is a preview: the screens with an install played
//! back (`KODACT_SETUP_SCREEN=welcome|working|done|failed|uninstall` holds one, for screenshots).

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod payload;
mod system;
mod ui;
mod work;

use std::path::PathBuf;

/// What the setup was asked to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Mode {
    Install,
    Uninstall {
        dir: PathBuf,
    },
    /// No payload: screens only, an install played back.
    Preview,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let has = |a: &str| args.iter().skip(1).any(|x| x.eq_ignore_ascii_case(a));
    let silent = has("/S") || has("--silent");
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let exe = payload::own_exe().unwrap_or_default();

    let mode = if has("--uninstall") {
        let dir = value("--dir")
            .map(PathBuf::from)
            .or_else(|| exe.parent().map(PathBuf::from))
            .unwrap_or_default();
        // The uninstaller can't delete itself while it runs: it carries on from a copy in the
        // temp folder, which removes itself when it ends.
        if cfg!(windows) && value("--dir").is_none() {
            let copy =
                std::env::temp_dir().join(format!("KodAct-Uninstall-{}.exe", std::process::id()));
            if std::fs::copy(&exe, &copy).is_ok() {
                let mut c = std::process::Command::new(&copy);
                c.args(["--uninstall", "--dir", &dir.display().to_string()]);
                if silent {
                    c.arg("/S");
                }
                if c.spawn().is_ok() {
                    return;
                }
            }
        }
        Mode::Uninstall { dir }
    } else if payload::locate(&exe).is_some() {
        Mode::Install
    } else {
        Mode::Preview
    };

    if has("--update") && mode == Mode::Install {
        let Some(dir) = value("--dir").map(PathBuf::from) else {
            eprintln!("--update needs --dir");
            std::process::exit(2);
        };
        let pid = value("--wait").and_then(|p| p.parse().ok());
        std::process::exit(run_update(&exe, &dir, pid, !has("--no-launch")));
    }
    if silent {
        std::process::exit(run_silent(&mode, &exe));
    }
    ui::run(mode, exe);
}

/// `--update`: no window. Waits (a minute at most) for KodAct and its chats to let go of
/// their files, installs over `dir` with the choices made the first time (what is there
/// stays; nothing new is added: no PATH entry, shortcut or pin you turned down), then opens
/// KodAct again (unless `reopen` is off: you quit), whether it worked or not. What went wrong is left in
/// `%TEMP%\KodAct-update.log`.
fn run_update(exe: &std::path::Path, dir: &std::path::Path, pid: Option<u32>, reopen: bool) -> i32 {
    let started = std::time::Instant::now();
    while work::busy(dir) && started.elapsed() < std::time::Duration::from_secs(60) {
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    let has_office = payload::Payload::open(exe)
        .is_ok_and(|p| p.manifest.sizes.contains_key("libreoffice"));
    let c = work::Choices {
        dir: dir.to_path_buf(),
        libreoffice: has_office && dir.join("libreoffice").exists(),
        path: false,
        nudges: false,
        desktop: false,
        taskbar: false,
    };
    let failed = std::cell::RefCell::new(None);
    work::install(exe, &c, |r| {
        if let work::Report::Failed(e) = r {
            *failed.borrow_mut() = Some(e);
        }
    });
    let failed = failed.into_inner();
    if let Some(e) = &failed {
        let _ = std::fs::write(
            std::env::temp_dir().join("KodAct-update.log"),
            format!("Updating KodAct (waited for process {pid:?}) failed: {e}\n"),
        );
    }
    if reopen {
        system::launch(dir);
    }
    i32::from(failed.is_some())
}

/// `/S`: every option on, no window; 0 when it worked, 2 when KodAct is open (winget
/// reads that as "close it first"), 1 for any other failure.
fn run_silent(mode: &Mode, exe: &std::path::Path) -> i32 {
    // 1: it failed; 2: KodAct is open (winget says "close it first").
    let failed = std::cell::Cell::new(0);
    let report = |r: work::Report| {
        if let work::Report::Failed(e) = r {
            eprintln!("{e}");
            failed.set(if e == work::RUNNING { 2 } else { 1 });
        }
    };
    match mode {
        Mode::Install => {
            let has_office = payload::Payload::open(exe)
                .is_ok_and(|p| p.manifest.sizes.contains_key("libreoffice"));
            let c = work::Choices {
                dir: work::default_dir(),
                libreoffice: has_office,
                path: true,
                nudges: true,
                desktop: true,
                taskbar: true,
            };
            work::install(exe, &c, report);
        }
        Mode::Uninstall { dir } => {
            work::uninstall(dir, report);
            system::delete_after_exit(exe);
        }
        Mode::Preview => {
            eprintln!("This setup carries nothing to install.");
            return 1;
        }
    }
    failed.get()
}
