//! Everything the app ships inside its binary: the icons (Lucide, ISC
//! licence, `assets/icons/LICENSE`, plus `tool`, `server-2`, `chat`, `bubble-text` and the `project-folder` set from Tabler, MIT,
//! `assets/icons/LICENSE-tabler`), the animated icons (useAnimations,
//! MIT, `assets/anim/LICENSE`), the file icons (Material Icon Theme, MIT,
//! `assets/file-icons/LICENSE`). No font: Anthropic Sans is read from disk
//! (`fonts.rs`).

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        const ICONS: &[(&str, &[u8])] = &[
            $((concat!("icons/", $name, ".svg"), include_bytes!(concat!("../assets/icons/", $name, ".svg"))),)*
        ];
    };
}

icons!(
    "table",
    "inbox",
    "bold",
    "italic",
    "link",
    "message-square-plus",
    "list",
    "list-ordered",
    "heading-1",
    "heading-2",
    "heading-3",
    "pilcrow",
    "square-code",
    "trash-2",
    "zoom-in",
    "zoom-out",
    "scan",
    "scissors",
    "mouse-pointer-2",
    "undo-2",
    "redo-2",
    "type",
    "frame",
    "sticky-note",
    "pen-tool",
    "pencil-ruler",
    "square-kanban",
    "folder-git-2",
    "square-minus",
    "arrow-up-down",
    "boxes",
    "notebook-pen",
    "gauge",
    "context-ring",
    "shield-check",
    "lightbulb",
    "paw-print",
    "circle-user",
    "folder-plus",
    "circle",
    "arrow-up-right",
    "archive",
    "git-pull-request",
    "circle-dot",
    "file-down",
    "unplug",
    "eraser",
    "clipboard-paste",
    "laptop",
    "key-round",
    "arrow-left",
    "panel-right",
    "arrow-right",
    "arrow-up",
    "at-sign",
    "check",
    "chevron-down",
    "chevron-left",
    "chevron-right",
    "chevrons-up-down",
    "reply",
    "chevron-up",
    "circle-check",
    "circle-pause",
    "target",
    "code-xml",
    "graduation-cap",
    "route",
    "zap",
    "scroll-text",
    "circle-slash",
    "circle-x",
    "clock",
    "copy",
    "download",
    "ellipsis",
    "external-link",
    "eye",
    "file-pen",
    "file-text",
    // Attachment chips and the @ list: a file's kind (any file attaches).
    "file",
    "folder",
    "list-tree",
    "file-code",
    "file-plus",
    "file-json",
    "file-cog",
    "file-lock",
    "file-terminal",
    "file-image",
    "file-type",
    "presentation",
    "file-spreadsheet",
    "file-archive",
    "network",
    "database",
    "folder-open",
    "git-branch",
    "git-commit-horizontal",
    "git-merge",
    "globe",
    "hand",
    "image",
    "info",
    "keyboard",
    "list-todo",
    "loader-circle",
    "map",
    "tool",
    "bubble-text",
    "server-2",
    "chat",
    "project-folder",
    "project-folder-open",
    "project-folder-fill",
    "project-folder-open-fill",
    "maximize-2",
    "minimize-2",
    "model",
    "message-square",
    "minus",
    "moon",
    "panel-left",
    "paperclip",
    "pencil",
    "pin",
    "plus",
    "refresh-cw",
    "rotate-ccw",
    "search",
    "settings",
    "layout-grid",
    "sliders-horizontal",
    "split",
    "square",
    "square-check",
    "sun",
    "terminal",
    "trash",
    "triangle-alert",
    "circle-alert",
    "x",
    // Reply actions, starters, jump to latest, the chat menu (P1).
    "arrow-down",
    "book-open",
    "bug",
    "copy-plus",
    "flask-conical",
    "history",
    "play",
    "thumbs-down",
    "thumbs-up",
    "square-slash",
    "webhook",
    "plug",
    "layers",
    "box",
    "puzzle",
    "server",
    "rows-3",
    "circle-dashed",
    "stethoscope",
    // The command palette's scope tabs and the share row.
    "hash",
    "text-quote",
    "share-2",
    // The title bar: share the chat, and its ⋮ menu.
    "share",
    // The title bar's minimize / maximize / restore / close (gpui-kit-assets, Apache-2.0).
    "window-close",
    "window-maximize",
    "window-minimize",
    "window-restore",
);

/// KodAct's 3D pictures, rendered ahead of time (`ui/art.rs`).
const ART: &[(&str, &[u8])] = &[
    ("images/art/docs-dark.png", include_bytes!("../assets/images/art/docs-dark.png")),
    ("images/art/docs-light.png", include_bytes!("../assets/images/art/docs-light.png")),
    ("images/art/projects-dark.png", include_bytes!("../assets/images/art/projects-dark.png")),
    ("images/art/projects-light.png", include_bytes!("../assets/images/art/projects-light.png")),
    ("images/art/design-dark.png", include_bytes!("../assets/images/art/design-dark.png")),
    ("images/art/design-light.png", include_bytes!("../assets/images/art/design-light.png")),
    ("images/art/plan-dark.png", include_bytes!("../assets/images/art/plan-dark.png")),
    ("images/art/plan-light.png", include_bytes!("../assets/images/art/plan-light.png")),
    ("images/art/agents-dark.png", include_bytes!("../assets/images/art/agents-dark.png")),
    ("images/art/agents-light.png", include_bytes!("../assets/images/art/agents-light.png")),
    ("images/art/files-dark.png", include_bytes!("../assets/images/art/files-dark.png")),
    ("images/art/files-light.png", include_bytes!("../assets/images/art/files-light.png")),
    ("images/art/browser-dark.png", include_bytes!("../assets/images/art/browser-dark.png")),
    ("images/art/browser-light.png", include_bytes!("../assets/images/art/browser-light.png")),
    ("images/art/sphere-dark.png", include_bytes!("../assets/images/art/sphere-dark.png")),
    ("images/art/sphere-light.png", include_bytes!("../assets/images/art/sphere-light.png")),
];

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        // GPUI's SVG renderer loads these two paths into the font list
        // diagrams draw text with: Inter, and JetBrains Mono for code.
        if path == "fonts/ibm-plex-sans/IBMPlexSans-Regular.ttf" {
            return Ok(Some(Cow::Owned(crate::fonts::text_regular())));
        }
        if path == "fonts/lilex/Lilex-Regular.ttf" {
            return Ok(Some(Cow::Owned(crate::fonts::mono_regular())));
        }
        if path.starts_with("kodact/") {
            // The mark's strokes, drawn from its geometry (`ui/kodact_mark.rs`).
            return Ok(crate::ui::kodact_mark::stroke_svg(path).map(Cow::Owned));
        }
        if path.starts_with("avatars/") {
            // Sized to the pixels they're drawn at (`avatars.rs`).
            return Ok(crate::avatars::load(path).map(Cow::Owned));
        }
        if path.starts_with("images/") {
            // KodAct's 3D pictures (`ui/art.rs`).
            return Ok(ART.iter().find(|(p, _)| *p == path).map(|(_, bytes)| Cow::Borrowed(*bytes)));
        }
        if path.starts_with("file-icons/") {
            // The @ list's full-colour file icons (`ui/file_icon.rs`).
            return Ok(crate::ui::file_icon_map::SVGS
                .iter()
                .chain(crate::ui::file_icon_open::OPEN_SVGS.iter())
                .find(|(p, _)| *p == path)
                .map(|(_, bytes)| Cow::Borrowed(*bytes)));
        }
        Ok(ICONS
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(ICONS
            .iter()
            .filter(|(p, _)| p.starts_with(path))
            .map(|(p, _)| SharedString::from(*p))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    /// Every `icons/<name>.svg` the source draws is bundled (an unbundled
    /// icon renders blank), and every bundled icon is drawn or reserved.
    #[test]
    fn every_icon_drawn_is_bundled_and_every_bundled_icon_is_drawn() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut source = String::new();
        let mut stack = vec![root];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let p = entry.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|e| e == "rs") && !p.ends_with("assets.rs") {
                    source.push_str(&std::fs::read_to_string(&p).unwrap());
                }
            }
        }
        let bundled: Vec<&str> = super::ICONS.iter().map(|(p, _)| *p).collect();
        for used in source
            .split("\"icons/")
            .skip(1)
            .filter_map(|r| r.split('"').next())
        {
            assert!(
                bundled.contains(&format!("icons/{used}").as_str()),
                "icons/{used} is drawn but not bundled in assets.rs"
            );
        }
        let reserved: Vec<String> = crate::stubs::RESERVED_ICONS
            .iter()
            .map(|(n, _, _)| format!("icons/{n}.svg"))
            .collect();
        for b in &bundled {
            // The title bar's window buttons are drawn by gpui-component, by name.
            let by_component = b.starts_with("icons/window-");
            assert!(
                by_component
                    || source.contains(&format!("\"{b}\""))
                    || reserved.iter().any(|r| r == b),
                "{b} is bundled but nothing draws it"
            );
        }
    }
}

/// The animated icons (useAnimations, MIT, `assets/anim/LICENSE`): Lottie
/// files the player in `ui/lottie.rs` plays, by name.
pub const ANIMS: &[(&str, &[u8])] = &[
    ("arrow-down", include_bytes!("../assets/anim/arrow-down.json")),
    ("bell-ring", include_bytes!("../assets/anim/bell-ring.json")),
    ("check", include_bytes!("../assets/anim/check.json")),
    ("copy", include_bytes!("../assets/anim/copy.json")),
    ("edit", include_bytes!("../assets/anim/edit.json")),
    ("file", include_bytes!("../assets/anim/file.json")),
    ("folder", include_bytes!("../assets/anim/folder.json")),
    ("globe", include_bytes!("../assets/anim/globe.json")),
    ("inbox", include_bytes!("../assets/anim/inbox.json")),
    ("layers", include_bytes!("../assets/anim/layers.json")),
    ("list", include_bytes!("../assets/anim/list.json")),
    ("maximize", include_bytes!("../assets/anim/maximize.json")),
    ("moon", include_bytes!("../assets/anim/moon.json")),
    ("plus-to-x", include_bytes!("../assets/anim/plus-to-x.json")),
    ("pull-request", include_bytes!("../assets/anim/pull-request.json")),
    ("refresh", include_bytes!("../assets/anim/refresh.json")),
    ("retry", include_bytes!("../assets/anim/retry.json")),
    ("settings", include_bytes!("../assets/anim/settings.json")),
    ("share", include_bytes!("../assets/anim/share.json")),
    ("shield", include_bytes!("../assets/anim/shield.json")),
    ("sidebar", include_bytes!("../assets/anim/sidebar.json")),
    ("sun", include_bytes!("../assets/anim/sun.json")),
    ("tag", include_bytes!("../assets/anim/tag.json")),
    ("terminal", include_bytes!("../assets/anim/terminal.json")),
    ("trash", include_bytes!("../assets/anim/trash.json")),
];
