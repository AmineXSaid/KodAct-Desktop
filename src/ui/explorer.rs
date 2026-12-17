//! The side panel's Files tab, as VS Code's Explorer draws it: sections
//! with a folding header in small capitals, then a tree of 22-pixel rows,
//! each a chevron for a folder, its VS Code icon and its whole name, set in
//! from its folder by one step and a faint guide line per level.
//!
//! - **In this chat**: what KodAct made or changed in this chat (the
//!   documents it showed and the project files it edited or wrote), in the
//!   folders their paths name (every folder open until you fold it).
//! - **The project**: the project's own tree (git's view of it, folders
//!   first), each folder shut until you open it.
//!
//! A row opens its file in this panel: a document, picture, Markdown or
//! code file as it reads; anything else in its app. Folding is kept in
//! `AppState::ui_toggles`, so it outlives the panel closing.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use gpui::{div, prelude::*, px, AnyElement, Entity, FontWeight, SharedString};

use super::icon;
use crate::state::{AppState, FileRef};
use crate::theme::Theme;
use crate::ui::scroll_cue::{Cue as _, Ground};

/// A row's height, as VS Code's.
const ROW_H: f32 = 22.;
/// Each level's step in.
const STEP: f32 = 8.;
/// The chevron's column.
const CHEVRON_W: f32 = 16.;

/// What a row opens.
#[derive(Clone)]
enum Target {
    Chat(FileRef),
    Project(String),
}

/// One row of a section's tree.
struct Row {
    key: String,
    name: String,
    depth: usize,
    /// A folder, and whether it shows what it holds.
    folder: Option<bool>,
    target: Option<Target>,
    selected: bool,
}

/// The toggle keys: a chat folder folded, a project folder opened, a
/// section folded.
fn chat_folded(path: &str) -> String {
    format!("explorer:chat-folded:{path}")
}
fn project_open(path: &str) -> String {
    format!("explorer:project-open:{path}")
}
fn section_folded(name: &str) -> String {
    format!("explorer:section-folded:{name}")
}

/// A file under "In this chat": a document KodAct showed, or a project
/// file it edited or wrote (by its path in the project), opened from disk.
#[derive(Clone)]
enum Leaf {
    Made(FileRef),
    Edited(String),
}

impl Leaf {
    fn name(&self) -> String {
        match self {
            Leaf::Made(f) => f.name.to_string(),
            Leaf::Edited(p) => p.rsplit('/').next().unwrap_or(p).to_string(),
        }
    }
}

/// The chat's files as a tree by their paths (a file with no folder sits
/// at the top). Folders first, then by name, as VS Code sorts. `edited`
/// are the project files the chat changed, by their paths in the project;
/// one that is also a document it showed is listed once.
fn chat_rows(
    files: &[FileRef],
    edited: &[String],
    open: Option<&FileRef>,
    open_rel: Option<&str>,
    toggles: &HashSet<String>,
) -> Vec<Row> {
    // Folder path -> (sub-folders, files).
    let mut dirs: BTreeMap<String, (Vec<String>, Vec<Leaf>)> = BTreeMap::new();
    dirs.entry(String::new()).or_default();
    let made_paths: Vec<String> = files
        .iter()
        .filter_map(|f| f.path.as_deref().map(|p| p.replace('\\', "/")))
        .collect();
    let leaves = files
        .iter()
        .map(|f| {
            let path = f.path.as_deref().map(|p| p.replace('\\', "/")).unwrap_or_default();
            (path, Leaf::Made(f.clone()))
        })
        .chain(
            edited
                .iter()
                .filter(|p| !made_paths.iter().any(|m| m == *p || m.ends_with(&format!("/{p}"))))
                .map(|p| (p.clone(), Leaf::Edited(p.clone()))),
        );
    for (path, leaf) in leaves {
        // The folders the path names, under the project (an absolute path
        // keeps only its last folder).
        let parent = path
            .rsplit_once('/')
            .map(|(d, _)| d.to_string())
            .unwrap_or_default();
        let parent = if parent.starts_with('/') || parent.contains(':') {
            parent.rsplit('/').next().unwrap_or("").to_string()
        } else {
            parent
        };
        let parent = parent.trim_start_matches("./").to_string();
        // Each folder on the way, linked to its own parent.
        let mut at = String::new();
        for part in parent.split('/').filter(|p| !p.is_empty()) {
            let next = if at.is_empty() {
                part.to_string()
            } else {
                format!("{at}/{part}")
            };
            let entry = dirs.entry(at.clone()).or_default();
            if !entry.0.contains(&next) {
                entry.0.push(next.clone());
            }
            dirs.entry(next.clone()).or_default();
            at = next;
        }
        dirs.entry(at).or_default().1.push(leaf);
    }
    let mut out = vec![];
    fn walk(
        dir: &str,
        depth: usize,
        dirs: &BTreeMap<String, (Vec<String>, Vec<Leaf>)>,
        open: (Option<&FileRef>, Option<&str>),
        toggles: &HashSet<String>,
        out: &mut Vec<Row>,
    ) {
        let Some((subs, files)) = dirs.get(dir) else {
            return;
        };
        let mut subs = subs.clone();
        subs.sort_by_key(|s| s.to_lowercase());
        for s in subs {
            let shown = !toggles.contains(&chat_folded(&s));
            out.push(Row {
                key: format!("c/{s}"),
                name: s.rsplit('/').next().unwrap_or(&s).to_string(),
                depth,
                folder: Some(shown),
                target: None,
                selected: false,
            });
            if shown {
                walk(&s, depth + 1, dirs, open, toggles, out);
            }
        }
        let mut files = files.clone();
        files.sort_by_key(|f| f.name().to_lowercase());
        for f in files {
            let name = f.name();
            let (selected, target) = match f {
                Leaf::Made(f) => (
                    open.0.is_some_and(|o| crate::doc_versions::same_file(o, &f)),
                    Target::Chat(f),
                ),
                Leaf::Edited(p) => (open.1 == Some(p.as_str()), Target::Project(p)),
            };
            out.push(Row {
                key: format!("c/{dir}/{name}"),
                name,
                depth,
                folder: None,
                target: Some(target),
                selected,
            });
        }
    }
    walk("", 0, &dirs, (open, open_rel), toggles, &mut out);
    out
}

/// A path as the project's index writes it: under the project folder, with
/// forward slashes; None for a file outside the project.
pub fn in_project(path: &str, project_dir: &std::path::Path) -> Option<String> {
    let p = std::path::Path::new(path);
    let rel = if p.is_absolute() { p.strip_prefix(project_dir).ok()? } else { p };
    let rel = rel.to_string_lossy().replace('\\', "/");
    let rel = rel.trim_start_matches("./").to_string();
    (!rel.is_empty() && !rel.starts_with("../")).then_some(rel)
}

/// The project's tree: its folders shut until opened.
fn project_rows(
    index: &[String],
    open: Option<&FileRef>,
    toggles: &HashSet<String>,
    project_dir: &std::path::Path,
) -> Vec<Row> {
    let tree = super::files_pane::Tree::new(index);
    let expanded: HashSet<String> = toggles
        .iter()
        .filter_map(|k| k.strip_prefix("explorer:project-open:").map(str::to_string))
        .collect();
    let open_rel = open.and_then(|o| o.path.as_deref()).map(|p| {
        let p = std::path::Path::new(p);
        p.strip_prefix(project_dir)
            .unwrap_or(p)
            .to_string_lossy()
            .replace('\\', "/")
    });
    tree.rows(&expanded, "")
        .into_iter()
        .map(|r| Row {
            key: format!("p/{}", r.path),
            selected: !r.dir && open_rel.as_deref() == Some(r.path.as_str()),
            target: (!r.dir).then(|| Target::Project(r.path.clone())),
            folder: r.dir.then_some(r.open),
            name: r.name,
            depth: r.depth,
        })
        .collect()
}

/// What the Files tab needs.
pub struct View<'a> {
    pub files: Vec<FileRef>,
    /// The project files the chat edited or wrote, by their paths in the
    /// project, newest change last.
    pub edited: Vec<String>,
    pub open: Option<&'a FileRef>,
    pub toggles: &'a HashSet<String>,
    /// The project's index (None while it is read), its name and folder.
    pub index: Option<Arc<Vec<String>>>,
    pub project: String,
    pub project_dir: &'a std::path::Path,
    /// The right-click menu: its row and where.
    pub menu: Option<&'a (crate::state::ExplorerItem, gpui::Point<gpui::Pixels>)>,
}

pub fn render(v: View, state: Entity<AppState>, t: &Theme) -> AnyElement {
    let chat_shut = v.toggles.contains(&section_folded("chat"));
    let open_rel = v
        .open
        .and_then(|o| o.path.as_deref())
        .and_then(|p| in_project(p, v.project_dir));
    let chat = chat_rows(&v.files, &v.edited, v.open, open_rel.as_deref(), v.toggles);
    let chat_count = chat.iter().filter(|r| r.folder.is_none()).count();
    let project_shut = v.toggles.contains(&section_folded("project"));
    let project_empty = v.index.as_ref().is_some_and(|i| i.is_empty());
    // Nothing in the chat and nothing in its folder: only the tab's picture
    // and a line, no empty sections.
    if chat_count == 0 && project_empty {
        return super::art::empty_state(
            t,
            super::art::Art::Files,
            "No files yet",
            "Files KodAct writes or changes in this chat show here, in their folders, with the rest of the project.",
            None,
        )
        .into_any_element();
    }
    let mut col = div()
        .id("explorer")
        .size_full()
        .flex()
        .flex_col()
        .pt(t.space.xs)
        .pb(t.space.xxl);

    // Each section shows once it holds a file: the chat's once KodAct
    // writes or changes one, the project's once its folder has one.
    if chat_count > 0 {
        col = col.child(section(
            "chat",
            ("icons/message-square.svg", "In this chat"),
            Some(chat_count),
            chat_shut,
            true,
            &state,
            t,
        ));
        if !chat_shut {
            // The chat's files rise in as KodAct writes them.
            for (i, r) in chat.into_iter().enumerate() {
                let id = SharedString::from(format!("explorer-in-{}", r.key));
                col = col.child(super::motion::row_in_full(row(r, &state, t), id, i.min(8), t));
            }
        }
    }
    if !project_empty {
        col = col.child(section(
            "project",
            ("icons/folder.svg", &v.project),
            None,
            project_shut,
            false,
            &state,
            t,
        ));
        // The project's tree folds open and shut under its header; a folder's
        // rows rise in as it opens.
        col = col.children(super::motion::fold("explorer-project", !project_shut, t, || {
            let body = match &v.index {
                Some(index) if !index.is_empty() => div()
                    .flex()
                    .flex_col()
                    .children(project_rows(index, v.open, v.toggles, v.project_dir).into_iter().map(|r| {
                        let id = SharedString::from(format!("explorer-tree-in-{}", r.key));
                        super::motion::row_in_full(row(r, &state, t), id, 0, t)
                    }))
                    .into_any_element(),
                _ => quiet("Reading the project…", t),
            };
            Some(body)
        }));
    }
    // A closed menu plays its way out instead of vanishing.
    let menu = super::motion::linger("explorer-menu", v.menu.cloned(), t.size.menu_out_ms)
        .map(|((item, at), leaving)| context_menu(&item, at, leaving, &state, t));
    div()
        .size_full()
        .child(col.cued(Ground::flat(t.extra.panel), t))
        .children(menu)
        .into_any_element()
}

/// The right-click menu: Open, Download, Attach to chat; the paths; the
/// folder it is in. A folder offers its paths and its place.
fn context_menu(
    item: &crate::state::ExplorerItem,
    at: gpui::Point<gpui::Pixels>,
    leaving: bool,
    state: &Entity<AppState>,
    t: &Theme,
) -> AnyElement {
    use crate::state::{ExplorerAction as A, ExplorerItem};
    let folder = matches!(item, ExplorerItem::Project { dir: true, .. });
    let reveal = if cfg!(windows) {
        "Reveal in File Explorer"
    } else if cfg!(target_os = "macos") {
        "Reveal in Finder"
    } else {
        "Open containing folder"
    };
    let mut groups: Vec<Vec<(A, &'static str, &'static str, &'static str)>> = vec![];
    if !folder {
        groups.push(vec![
            (A::Open, "icons/eye.svg", "Open", "Enter"),
            (A::Download, "icons/download.svg", "Download", ""),
            (A::Attach, "icons/paperclip.svg", "Attach to chat", ""),
        ]);
    }
    groups.push(vec![
        (A::CopyPath, "icons/copy.svg", "Copy path", ""),
        (A::CopyRelative, "icons/copy.svg", "Copy relative path", ""),
    ]);
    groups.push(vec![(A::Reveal, "icons/folder-open.svg", reveal, "")]);
    let mut menu = div()
        .id("explorer-menu")
        .w(px(232.))
        .flex()
        .flex_col()
        .p(t.space.xs)
        .bg(t.colors.surface)
        .border_1()
        .border_color(t.colors.border)
        .rounded(t.radius.card)
        .shadow(t.elevation_popover())
        // Leaving, it lets clicks through to what is under it.
        .when(!leaving, |m| m.occlude());
    for (g, group) in groups.into_iter().enumerate() {
        if g > 0 {
            menu = menu.child(div().h(px(1.)).my(t.space.xs).bg(t.colors.border));
        }
        for (act, path, label, keys) in group {
            let st = state.clone();
            menu = menu.child(
                div()
                    .id(SharedString::from(format!("explorer-act-{label}")))
                    .map(|d| super::button::reachable(d, t))
                    .h(t.size.menu_row)
                    .px(t.space.sm)
                    .flex()
                    .items_center()
                    .gap(t.space.sm)
                    .rounded(t.radius.small)
                    .cursor_pointer()
                    .text_size(t.text.body_sm)
                    .text_color(t.colors.text)
                    .hover(|s| s.bg(t.colors.hover))
                    .child(icon(path, t.size.icon_sm, t.colors.text_muted))
                    .child(div().flex_1().child(label))
                    .child(
                        div()
                            .text_size(t.text.caption)
                            .text_color(t.colors.text_subtle)
                            .child(keys),
                    )
                    .on_click(move |_, _, cx| st.update(cx, |s, cx| s.explorer_action(act, cx))),
            );
        }
    }
    let st = state.clone();
    let menu = menu.when(!leaving, |m| {
        m.on_mouse_down_out(move |_, _, cx| st.update(cx, |s, cx| s.close_explorer_menu(cx)))
    });
    gpui::deferred(
        gpui::anchored()
            .position(at)
            .snap_to_window_with_margin(px(8.))
            .child(super::motion::unfold(
                menu,
                "explorer-menu",
                false,
                leaving,
                t,
            )),
    )
    .with_priority(4)
    .into_any_element()
}

/// A section's header, as the Session tab draws its sections: a chevron,
/// a quiet icon and the name in sentence case, muted while folded, and the
/// count at the end. A hairline divides it from the section above.
fn section(
    id: &'static str,
    (glyph, name): (&'static str, &str),
    count: Option<usize>,
    shut: bool,
    first: bool,
    state: &Entity<AppState>,
    t: &Theme,
) -> AnyElement {
    let st = state.clone();
    let strong = t.colors.text_strong;
    div()
        .id(SharedString::from(format!("explorer-section-{id}")))
        .flex_none()
        .mx(t.space.md)
        .when(!first, |d| d.mt(t.space.xs).border_t_1().border_color(t.colors.border))
        .h(t.size.card_head)
        .flex()
        .items_center()
        .gap(t.space.sm)
        .cursor_pointer()
        .text_size(t.text.body_sm)
        .font_weight(FontWeight::MEDIUM)
        .text_color(if shut { t.colors.text_muted } else { strong })
        .hover(move |d| d.text_color(strong))
        .child(super::button::disclosure(
            &format!("explorer-section-{id}"),
            !shut,
            t.size.chevron,
            t.colors.text_subtle,
            t,
        ))
        .child(icon(glyph, t.size.icon_sm, t.colors.text_subtle))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(name.to_string()),
        )
        .children(count.filter(|n| *n > 0).map(|n| {
            div()
                .flex_none()
                .font_weight(FontWeight::NORMAL)
                .font_family(t.font_mono.clone())
                .text_size(t.text.caption)
                .text_color(t.colors.text_subtle)
                .child(n.to_string())
        }))
        .on_click(move |_, _, cx| st.update(cx, |s, cx| s.toggle_ui(section_folded(id), None, cx)))
        .into_any_element()
}

fn quiet(text: &'static str, t: &Theme) -> AnyElement {
    div()
        .px(t.space.md)
        .py(px(4.))
        .text_size(t.text.caption)
        .text_color(t.colors.text_muted)
        .child(text)
        .into_any_element()
}

/// One row: the guides of its levels, a chevron for a folder, its icon and
/// its name.
fn row(r: Row, state: &Entity<AppState>, t: &Theme) -> AnyElement {
    let st = state.clone();
    let (folder, target, key) = (r.folder, r.target.clone(), r.key.clone());
    let path = key[2..].to_string();
    let chat = key.starts_with("c/");
    let glyph = super::file_icon::asset(&r.name, folder.is_some(), &path);
    let glyph = match folder {
        // An open folder shows its open icon, as VS Code's.
        Some(true) => super::file_icon::open_folder(glyph),
        _ => glyph,
    };
    let guides = (0..r.depth).map(|_| {
        div()
            .flex_none()
            .w(px(STEP))
            .h_full()
            .border_l_1()
            .border_color(t.colors.border)
    });
    let line = div()
        .id(SharedString::from(format!("explorer-{key}")))
        .flex_none()
        .h(px(ROW_H))
        .pl(px(8.))
        .pr(t.space.sm)
        .flex()
        .items_center()
        .cursor_pointer()
        .text_size(t.text.body_sm)
        .text_color(t.colors.text)
        .children(guides)
        .child(
            div()
                .flex_none()
                .w(px(CHEVRON_W))
                .flex()
                .justify_center()
                .children(folder.map(|shown| {
                    super::button::disclosure(
                        &format!("explorer-{key}"),
                        shown,
                        t.size.chevron,
                        t.colors.text_muted,
                        t,
                    )
                })),
        )
        .child(gpui::img(glyph).flex_none().size(px(16.)).mr(px(6.)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(r.name),
        )
        .on_mouse_down(gpui::MouseButton::Right, {
            let st = state.clone();
            let item = match (&target, chat) {
                (Some(Target::Chat(f)), _) => Some(crate::state::ExplorerItem::Chat(f.clone())),
                (Some(Target::Project(rel)), _) => Some(crate::state::ExplorerItem::Project {
                    rel: rel.clone(),
                    dir: false,
                }),
                (None, false) => Some(crate::state::ExplorerItem::Project {
                    rel: path.clone(),
                    dir: true,
                }),
                (None, true) => None,
            };
            move |ev, _, cx| {
                cx.stop_propagation();
                if let Some(item) = item.clone() {
                    st.update(cx, |s, cx| s.open_explorer_menu(item, ev.position, cx));
                }
            }
        })
        .on_click(move |_, _, cx| {
            st.update(cx, |s, cx| match (&folder, &target) {
                (Some(_), _) if chat => s.toggle_ui(chat_folded(&path), None, cx),
                (Some(_), _) => s.toggle_ui(project_open(&path), None, cx),
                (None, Some(Target::Chat(f))) => s.open_doc(f.clone(), cx),
                (None, Some(Target::Project(rel))) => s.open_project_file(rel.clone(), cx),
                _ => {}
            })
        });
    if r.selected {
        crate::theme::selected(t, line).into_any_element()
    } else {
        line.hover(|s| s.bg(t.colors.hover)).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(name: &str, path: Option<&str>) -> FileRef {
        FileRef {
            name: name.into(),
            path: path.map(Into::into),
            content: "".into(),
            bytes: None,
        }
    }

    #[test]
    fn chat_files_sit_in_their_folders_folders_first() {
        let files = vec![
            f("plan.md", Some("docs/plan.md")),
            f("a.rs", Some("src/ui/a.rs")),
            f("notes.md", None),
        ];
        let rows = chat_rows(&files, &[], None, None, &HashSet::new());
        let shown: Vec<(usize, &str, bool)> = rows
            .iter()
            .map(|r| (r.depth, r.name.as_str(), r.folder.is_some()))
            .collect();
        assert_eq!(
            shown,
            vec![
                (0, "docs", true),
                (1, "plan.md", false),
                (0, "src", true),
                (1, "ui", true),
                (2, "a.rs", false),
                (0, "notes.md", false),
            ]
        );
    }

    #[test]
    fn a_folded_chat_folder_hides_what_it_holds() {
        let files = vec![f("plan.md", Some("docs/plan.md"))];
        let mut toggles = HashSet::new();
        toggles.insert(chat_folded("docs"));
        let rows = chat_rows(&files, &[], None, None, &toggles);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].folder, Some(false));
    }

    #[test]
    fn files_the_chat_edited_join_its_documents_once() {
        let files = vec![f("plan.md", Some("docs/plan.md"))];
        let edited = vec!["src/ui/a.rs".to_string(), "docs/plan.md".to_string()];
        let rows = chat_rows(&files, &edited, None, Some("src/ui/a.rs"), &HashSet::new());
        let shown: Vec<(&str, bool)> = rows.iter().map(|r| (r.name.as_str(), r.selected)).collect();
        assert_eq!(
            shown,
            vec![("docs", false), ("plan.md", false), ("src", false), ("ui", false), ("a.rs", true)]
        );
        assert!(matches!(rows[4].target, Some(Target::Project(ref p)) if p == "src/ui/a.rs"));
    }

    #[test]
    fn a_path_outside_the_project_is_not_in_it() {
        let dir = std::path::Path::new("/home/dev/app");
        assert_eq!(in_project("/home/dev/app/src/a.rs", dir).as_deref(), Some("src/a.rs"));
        assert_eq!(in_project("src/a.rs", dir).as_deref(), Some("src/a.rs"));
        assert_eq!(in_project("/tmp/x.rs", dir), None);
    }
}
