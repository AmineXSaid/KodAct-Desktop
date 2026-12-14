//! The side panel's Files tab, as VS Code's Explorer draws it: a filter bar and
//! tree actions on top, then collapsible sections with a chevron, quiet icon,
//! and sentence-case title, followed by `t.size.tree_row`-tall rows with guide
//! lines, file icons, context menu, and memoized project tree building.
//!
//! - **In this chat**: what KodAct wrote in this chat, in the folders its
//!   paths name (every folder open until you fold it).
//! - **The project**: the project's own tree (git's view of it, folders
//!   first), each folder shut until you open it.
//!
//! A row opens its file in this panel (or its system app when binary/external).
//! Folding is kept in `AppState::ui_toggles`, so it outlives the panel closing.

use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use gpui::component::input::{Input, InputEvent, InputState};
use gpui::{
    div, prelude::*, px, AnyElement, Context, Entity, FontWeight, IntoElement, Render,
    SharedString, Subscription, Window,
};

use super::icon;
use crate::state::{AppState, FileRef};
use crate::theme::{ActiveTheme, Theme};

/// Each level's step in.
const STEP: f32 = 8.;
/// The chevron's column.
const CHEVRON_W: f32 = 16.;
/// The most rows a filtered project tree lists; the rest are a narrower filter away.
const MAX_ROWS: usize = 400;

/// A row of the memoized project tree.
#[derive(Debug, PartialEq)]
pub struct TreeRow {
    /// Project-relative, `/`-separated, no trailing `/`.
    pub path: String,
    pub name: String,
    pub depth: usize,
    pub dir: bool,
    /// A folder showing what's in it.
    pub open: bool,
}

/// What each folder holds, folders first, then by name. The root is "".
pub struct Tree {
    children: BTreeMap<String, Vec<(String, bool)>>,
}

impl Tree {
    /// From the index's entries: files, and folders ending in `/`.
    pub fn new(index: &[String]) -> Tree {
        let mut children: BTreeMap<String, Vec<(String, bool)>> = BTreeMap::new();
        let mut seen = HashSet::new();
        for entry in index {
            let dir = entry.ends_with('/');
            let path = entry.trim_end_matches('/');
            if path.is_empty() || !seen.insert(path.to_string()) {
                continue;
            }
            let (parent, name) = path.rsplit_once('/').unwrap_or(("", path));
            children
                .entry(parent.to_string())
                .or_default()
                .push((name.to_string(), dir));
        }
        for list in children.values_mut() {
            list.sort_by(|a, b| {
                b.1.cmp(&a.1)
                    .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
            });
        }
        Tree { children }
    }

    /// The rows to show: the open folders' contents; with a `query`, the
    /// paths that contain it and every folder above them, open.
    pub fn rows(&self, expanded: &HashSet<String>, query: &str) -> Vec<TreeRow> {
        let query = query.trim().to_lowercase();
        let keep: Option<HashSet<String>> = (!query.is_empty()).then(|| {
            let mut keep = HashSet::new();
            for (parent, list) in &self.children {
                for (name, _) in list {
                    let path = join(parent, name);
                    if path.to_lowercase().contains(&query) {
                        let mut at = path.as_str();
                        keep.insert(path.clone());
                        while let Some((up, _)) = at.rsplit_once('/') {
                            keep.insert(up.to_string());
                            at = up;
                        }
                    }
                }
            }
            keep
        });
        let mut out = vec![];
        self.walk("", 0, expanded, keep.as_ref(), &mut out);
        out
    }

    fn walk(
        &self,
        parent: &str,
        depth: usize,
        expanded: &HashSet<String>,
        keep: Option<&HashSet<String>>,
        out: &mut Vec<TreeRow>,
    ) {
        let Some(list) = self.children.get(parent) else {
            return;
        };
        for (name, dir) in list {
            if out.len() >= MAX_ROWS {
                return;
            }
            let path = join(parent, name);
            if keep.is_some_and(|k| !k.contains(&path)) {
                continue;
            }
            let open = *dir && (keep.is_some() || expanded.contains(&path));
            out.push(TreeRow {
                path: path.clone(),
                name: name.clone(),
                depth,
                dir: *dir,
                open,
            });
            if open {
                self.walk(&path, depth + 1, expanded, keep, out);
            }
        }
    }
}

fn join(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}/{name}")
    }
}

/// Stateful wrapper for the side panel's Files tab, caching `Tree` per index allocation
/// and driving the file filter bar.
pub struct ExplorerView {
    state: Entity<AppState>,
    filter: Entity<InputState>,
    /// The tree, and the index it was built from (by address).
    tree: Option<(usize, Rc<Tree>)>,
    _subs: Vec<Subscription>,
}

impl ExplorerView {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Filter files…"));
        let subs = vec![
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.subscribe_in(&filter, window, |_, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        Self {
            state,
            filter,
            tree: None,
            _subs: subs,
        }
    }

    /// The tree for the project's index, built once per index.
    fn tree(&mut self, index: &Arc<Vec<String>>) -> Rc<Tree> {
        let key = Arc::as_ptr(index) as usize;
        match &self.tree {
            Some((k, t)) if *k == key => t.clone(),
            _ => {
                let t = Rc::new(Tree::new(index));
                self.tree = Some((key, t.clone()));
                t
            }
        }
    }
}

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

fn chat_parent(f: &FileRef) -> String {
    let path = f
        .path
        .as_deref()
        .map(|p| p.replace('\\', "/"))
        .unwrap_or_default();
    let parent = path
        .rsplit_once('/')
        .map(|(d, _)| d.to_string())
        .unwrap_or_default();
    let parent = if parent.starts_with('/') || parent.contains(':') {
        parent.rsplit('/').next().unwrap_or("").to_string()
    } else {
        parent
    };
    parent.trim_start_matches("./").to_string()
}

fn fold_all_folders(files: &[FileRef], toggles: &mut HashSet<String>) {
    toggles.retain(|k| !k.starts_with("explorer:project-open:"));
    for f in files {
        let parent = chat_parent(f);
        let mut at = String::new();
        for part in parent.split('/').filter(|p| !p.is_empty()) {
            let next = if at.is_empty() {
                part.to_string()
            } else {
                format!("{at}/{part}")
            };
            toggles.insert(chat_folded(&next));
            at = next;
        }
    }
}

/// The chat's files as a tree by their paths (a file with no folder sits
/// at the top). Folders first, then by name, as VS Code sorts.
fn chat_rows(
    files: &[FileRef],
    open: Option<&FileRef>,
    toggles: &HashSet<String>,
    query: &str,
) -> Vec<Row> {
    let q = query.trim().to_lowercase();
    let filtering = !q.is_empty();
    // Folder path -> (sub-folders, files).
    let mut dirs: BTreeMap<String, (Vec<String>, Vec<FileRef>)> = BTreeMap::new();
    dirs.entry(String::new()).or_default();
    for f in files {
        if filtering {
            let matches_name = f.name.to_lowercase().contains(&q);
            let matches_path = f
                .path
                .as_deref()
                .is_some_and(|p| p.to_lowercase().contains(&q));
            if !matches_name && !matches_path {
                continue;
            }
        }
        let parent = chat_parent(f);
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
        dirs.entry(at).or_default().1.push(f.clone());
    }
    let mut out = vec![];
    fn walk(
        dir: &str,
        depth: usize,
        dirs: &BTreeMap<String, (Vec<String>, Vec<FileRef>)>,
        open: Option<&FileRef>,
        toggles: &HashSet<String>,
        filtering: bool,
        out: &mut Vec<Row>,
    ) {
        let Some((subs, files)) = dirs.get(dir) else {
            return;
        };
        let mut subs = subs.clone();
        subs.sort_by_key(|s| s.to_lowercase());
        for s in subs {
            let shown = filtering || !toggles.contains(&chat_folded(&s));
            out.push(Row {
                key: format!("c/{s}"),
                name: s.rsplit('/').next().unwrap_or(&s).to_string(),
                depth,
                folder: Some(shown),
                target: None,
                selected: false,
            });
            if shown {
                walk(&s, depth + 1, dirs, open, toggles, filtering, out);
            }
        }
        let mut files = files.clone();
        files.sort_by_key(|f| f.name.to_lowercase());
        for f in files {
            let selected = open.is_some_and(|o| crate::doc_versions::same_file(o, &f));
            out.push(Row {
                key: format!("c/{}/{}", dir, f.name),
                name: f.name.to_string(),
                depth,
                folder: None,
                target: Some(Target::Chat(f)),
                selected,
            });
        }
    }
    walk("", 0, &dirs, open, toggles, filtering, &mut out);
    out
}

/// The project's tree: its folders shut until opened.
fn project_rows(
    tree: &Tree,
    open: Option<&FileRef>,
    toggles: &HashSet<String>,
    project_dir: &std::path::Path,
    query: &str,
) -> Vec<Row> {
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
    tree.rows(&expanded, query)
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

impl Render for ExplorerView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let query = self.filter.read(cx).value().to_string();
        let filtering = !query.trim().is_empty();
        let index = self.state.read(cx).project_file_index();
        let cached_tree = index.as_ref().map(|idx| self.tree(idx));
        let (chat_files, open_doc, toggles, project_name, project_dir, menu) = {
            let s = self.state.read(cx);
            let files = s
                .chat()
                .map_or_else(Vec::new, |c| super::workbench::files(&c.messages));
            let open_doc = s.doc.clone();
            let toggles = s.ui_toggles.clone();
            let project_name = s
                .project_dir
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "Project".into());
            let project_dir = s.project_dir.clone();
            let menu = s
                .explorer_menu
                .as_ref()
                .map(|(item, at)| (item.clone(), *at, s.explorer_has_disk(item)));
            (files, open_doc, toggles, project_name, project_dir, menu)
        };

        let chat_shut = !filtering && toggles.contains(&section_folded("chat"));
        let project_shut = !filtering && toggles.contains(&section_folded("project"));
        let chat_list = chat_rows(&chat_files, open_doc.as_ref(), &toggles, &query);
        let project_list = cached_tree
            .as_ref()
            .map(|tree| project_rows(tree, open_doc.as_ref(), &toggles, &project_dir, &query));

        let fold_files = chat_files.clone();
        let folder_st = self.state.clone();
        let refresher = self.state.clone();
        let toolbar = div()
            .flex_none()
            .h(t.size.panel_toolbar)
            .px(t.space.sm)
            .border_b_1()
            .border_color(t.colors.border)
            .flex()
            .items_center()
            .gap(t.space.xs)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(t.size.control)
                    .flex()
                    .items_center()
                    .gap(t.space.xs)
                    .px(t.space.sm)
                    .rounded(t.radius.button)
                    .bg(t.extra.inset)
                    .child(icon("icons/search.svg", t.size.icon_sm, t.colors.text_subtle))
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&self.filter)
                                .appearance(false)
                                .cleanable(true)
                                .text_size(t.text.body_sm),
                        ),
                    ),
            )
            .child(
                super::button::Button::icon(
                    "explorer-fold-all",
                    "icons/list-tree.svg",
                    "Fold every folder",
                )
                .compact()
                .on_click(move |_, _, cx| {
                    folder_st.update(cx, |s, cx| {
                        fold_all_folders(&fold_files, &mut s.ui_toggles);
                        cx.notify();
                    });
                }),
            )
            .child(
                super::button::Button::icon(
                    "explorer-refresh",
                    "icons/refresh-cw.svg",
                    "Read the files again",
                )
                .compact()
                .on_click(move |_, _, cx| refresher.update(cx, |s, cx| s.refresh_files(cx))),
            );

        let mut col = div()
            .id("explorer")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .pt(t.space.xs)
            .pb(t.space.xxl);

        col = col.child(section(
            "chat",
            ("icons/message-square.svg", "In this chat"),
            Some(chat_files.len()),
            chat_shut,
            true,
            &self.state,
            &t,
        ));
        if !chat_shut {
            if chat_files.is_empty() {
                col = col.child(quiet(
                    "Files KodAct writes in this chat show here, in their folders.",
                    &t,
                ));
            } else if chat_list.is_empty() && filtering {
                col = col.child(quiet("No chat file matches.", &t));
            }
            for (i, r) in chat_list.into_iter().enumerate() {
                let id = SharedString::from(format!("explorer-in-{}", r.key));
                col = col.child(super::motion::row_in_full(
                    row(r, &self.state, &t),
                    id,
                    i.min(8),
                    &t,
                ));
            }
        }
        col = col.child(section(
            "project",
            ("icons/folder.svg", &project_name),
            None,
            project_shut,
            false,
            &self.state,
            &t,
        ));
        if !project_shut {
            match project_list {
                None => col = col.child(quiet("Reading the project…", &t)),
                Some(list) if list.is_empty() => {
                    col = col.child(quiet(
                        if filtering {
                            "No file matches."
                        } else {
                            "This folder is empty."
                        },
                        &t,
                    ));
                }
                Some(list) => {
                    for r in list {
                        col = col.child(row(r, &self.state, &t));
                    }
                }
            }
        }

        let menu = menu.map(|(item, at, has_disk)| {
            context_menu(&item, at, has_disk, &self.state, &t)
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(toolbar)
            .child(div().flex_1().min_h_0().flex().flex_col().child(col))
            .children(menu)
    }
}

/// The right-click menu: Open, Download, Attach to chat; the paths; the
/// folder it is in (when on this computer).
fn context_menu(
    item: &crate::state::ExplorerItem,
    at: gpui::Point<gpui::Pixels>,
    has_disk: bool,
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
    if has_disk {
        groups.push(vec![(A::Reveal, "icons/folder-open.svg", reveal, "")]);
    }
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
        .occlude();
    for (g, group) in groups.into_iter().enumerate() {
        if g > 0 {
            menu = menu.child(div().h(px(1.)).my(t.space.xs).bg(t.colors.border));
        }
        for (act, path, label, keys) in group {
            let st = state.clone();
            menu = menu.child(
                div()
                    .id(SharedString::from(format!("explorer-act-{label}")))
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
    let menu =
        menu.on_mouse_down_out(move |_, _, cx| st.update(cx, |s, cx| s.close_explorer_menu(cx)));
    gpui::deferred(
        gpui::anchored()
            .position(at)
            .snap_to_window_with_margin(px(8.))
            .child(super::motion::unfold(
                menu,
                "explorer-menu",
                false,
                false,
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
        .when(!first, |d| {
            d.mt(t.space.xs).border_t_1().border_color(t.colors.border)
        })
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
            !shut,
            t.size.chevron,
            t.colors.text_subtle,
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
        .h(t.size.tree_row)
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
                    super::button::disclosure(shown, t.size.chevron, t.colors.text_muted)
                })),
        )
        .child(gpui::img(glyph).flex_none().size(t.size.icon).mr(px(6.)))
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

    fn index() -> Vec<String> {
        [
            "README.md",
            "src/",
            "Cargo.toml",
            "src/main.rs",
            "src/ui/",
            "src/ui/explorer.rs",
            ".claude/",
            ".claude/rules/",
            ".claude/rules/ui.md",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect()
    }

    fn names(rows: &[TreeRow]) -> Vec<String> {
        rows.iter()
            .map(|r| format!("{}{}", "  ".repeat(r.depth), r.name))
            .collect()
    }

    #[test]
    fn folders_come_first_and_stay_shut_until_opened() {
        let tree = Tree::new(&index());
        let rows = tree.rows(&HashSet::new(), "");
        assert_eq!(names(&rows), [".claude", "src", "Cargo.toml", "README.md"]);
        let open: HashSet<String> = ["src".to_string()].into();
        assert_eq!(
            names(&tree.rows(&open, "")),
            [
                ".claude",
                "src",
                "  ui",
                "  main.rs",
                "Cargo.toml",
                "README.md"
            ]
        );
    }

    #[test]
    fn a_filter_keeps_matches_and_the_folders_above_them_open() {
        let tree = Tree::new(&index());
        let rows = tree.rows(&HashSet::new(), "EXPLORER");
        assert_eq!(names(&rows), ["src", "  ui", "    explorer.rs"]);
        assert!(rows[0].open && rows[1].open);
        assert!(tree.rows(&HashSet::new(), "nothing-like-it").is_empty());
    }

    #[test]
    fn chat_files_sit_in_their_folders_folders_first() {
        let files = vec![
            f("plan.md", Some("docs/plan.md")),
            f("a.rs", Some("src/ui/a.rs")),
            f("notes.md", None),
        ];
        let rows = chat_rows(&files, None, &HashSet::new(), "");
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
        let rows = chat_rows(&files, None, &toggles, "");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].folder, Some(false));
        // Filtering reveals matching files even when their folder is folded.
        let filtered = chat_rows(&files, None, &toggles, "plan");
        assert_eq!(filtered.len(), 2);
        assert_eq!(filtered[0].folder, Some(true));
    }
}
