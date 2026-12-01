//! Which faces KodAct draws with, as the Signal mock sets them: Inter for
//! every word, JetBrains Mono for code, paths, counts and keys.
//!
//! Both are bundled (`assets/fonts`, SIL Open Font License 1.1, their
//! licences beside them), so the app and the mock set the same glyphs on
//! every computer. Fonts in the `fonts` folder beside the app or in
//! KodAct's own folder are loaded too.

use std::path::{Path, PathBuf};

use gpui::App;

/// Every word: the interface, replies, headings.
pub const TEXT: &str = "Inter";
/// The greeting and headings: Inter too.
pub const DISPLAY: &str = "Inter";
/// Code, paths, commands, counts, times and key caps.
pub const MONO: &str = "JetBrains Mono";

/// The bundled faces: Inter 400/500/600/700, JetBrains Mono 400/500/600.
const BUNDLED: [&[u8]; 7] = [
    include_bytes!("../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../assets/fonts/Inter-Medium.ttf"),
    include_bytes!("../assets/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../assets/fonts/Inter-Bold.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-Medium.ttf"),
    include_bytes!("../assets/fonts/JetBrainsMono-SemiBold.ttf"),
];

/// A user font file larger than this is skipped, and at most this many are read.
const MAX_FILE: u64 = 16 * 1024 * 1024;
const MAX_FILES: usize = 64;

/// KodAct's own fonts folder: `fonts` beside its settings.
pub fn user_dir() -> Option<PathBuf> {
    crate::profile::dir().map(|d| d.join("fonts"))
}

/// The .ttf / .otf files in `dir`, in name order, within the limits.
pub fn read_dir_fonts(dir: &Path) -> Vec<Vec<u8>> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|x| x.to_str())
                .is_some_and(|x| x.eq_ignore_ascii_case("ttf") || x.eq_ignore_ascii_case("otf"))
        })
        .filter(|p| {
            p.metadata()
                .is_ok_and(|m| m.is_file() && m.len() <= MAX_FILE)
        })
        .collect();
    paths.sort();
    paths
        .into_iter()
        .take(MAX_FILES)
        .filter_map(|p| std::fs::read(p).ok())
        .collect()
}

/// The `fonts` folder beside the app's executable.
pub fn app_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()?
        .parent()
        .map(|d| d.join("fonts"))
}

/// Where more fonts are read from, in order: beside the app (the
/// installer's copy), KodAct's own folder, and in a development build the
/// checkout's `installer/private-fonts`.
pub fn dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = [app_dir(), user_dir()].into_iter().flatten().collect();
    if cfg!(debug_assertions) {
        dirs.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("installer/private-fonts"));
    }
    dirs
}

/// At start, before the theme: the bundled faces, then the fonts folders.
pub fn choose(cx: &App) {
    let bundled = BUNDLED.iter().map(|b| std::borrow::Cow::Borrowed(*b)).collect();
    if let Err(e) = cx.text_system().add_fonts(bundled) {
        eprintln!("could not load the bundled fonts: {e}");
    }
    for dir in dirs() {
        let files = read_dir_fonts(&dir);
        if !files.is_empty() {
            if let Err(e) = cx
                .text_system()
                .add_fonts(files.into_iter().map(Into::into).collect())
            {
                eprintln!("could not load the fonts in {}: {e}", dir.display());
            }
        }
    }
}

/// Inter Regular, for the diagram renderer, which reads its faces as bytes
/// (`assets.rs`).
pub fn text_regular() -> Vec<u8> {
    BUNDLED[0].to_vec()
}

/// JetBrains Mono Regular, the diagram renderer's mono face.
pub fn mono_regular() -> Vec<u8> {
    BUNDLED[4].to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mocks_faces_are_bundled_with_their_licences() {
        assert_eq!((TEXT, MONO), ("Inter", "JetBrains Mono"));
        for b in BUNDLED {
            // A TrueType file: its version tag, then tables.
            assert_eq!(&b[..4], &[0, 1, 0, 0]);
        }
        let dir = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fonts"));
        assert!(dir.join("Inter-OFL.txt").exists() && dir.join("JetBrainsMono-OFL.txt").exists());
    }

    #[test]
    fn reads_only_font_files() {
        let dir = std::env::temp_dir().join(format!("forge-fonts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.ttf"), b"x").unwrap();
        std::fs::write(dir.join("b.OTF"), b"y").unwrap();
        std::fs::write(dir.join("c.woff2"), b"z").unwrap();
        std::fs::write(dir.join("notes.txt"), b"n").unwrap();
        assert_eq!(read_dir_fonts(&dir), vec![b"x".to_vec(), b"y".to_vec()]);
        assert!(read_dir_fonts(&dir.join("missing")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
