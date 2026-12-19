//! The side panel's Files tab, as VS Code's Explorer draws it: a filter and
//! two tree actions (fold every folder, read the files again) on top, then
//! sections with a folding header, then a tree of `tree_row`-tall rows, each
//! a chevron for a folder, its VS Code icon and its whole name, set in from
//! its folder by one step and a faint guide line per level. It is the one
//! file tree: the project's tree is built once per index and kept.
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

use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use gpui::component::input::{Input, InputEvent, InputState};
use gpui::{
    div, prelude::*, px, AnyElement, App, Context, Entity, FocusHandle, FontWeight, Render,
    SharedString, Subscription, Window,
};

use super::icon;
use crate::state::{AppState, FileRef};
use crate::theme::{ActiveTheme, Theme};
use crate::ui::scroll_cue::{Cue as _, Ground};

/// The most rows a filtered project tree lists; the rest are a narrower
/// filter away.
const MAX_ROWS: usize = 400;
/// Each level's step in.
const STEP: f32 = 8.;
/// The chevron's column.
const CHEVRON_W: f32 = 16.;

/// A row of the project's tree.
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

/// The Files tab: the filter it types into, and the project's tree, built
/// once per index (by the index's address) rather than on every frame.
pub struct ExplorerView {
    state: Entity<AppState>,
    filter: Entity<InputState>,
    tree: Option<(usize, Rc<Tree>)>,
    /// Each row's focus, by its key, for the keyboard; and the row the
    /// keyboard last stood on (Tab lands there).
    focuses: HashMap<String, FocusHandle>,
    selected_key: Option<String>,
    _subs: Vec<Subscription>,
}

impl ExplorerView {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx).placeholder("Filter files"));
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
            focuses: HashMap::new(),
            selected_key: None,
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

impl Render for ExplorerView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let query = self.filter.read(cx).value().to_string();
        let index = self.state.read(cx).project_file_index();
        let tree = index.as_ref().map(|i| self.tree(i));
        let s = self.state.read(cx);
        let messages = s.chat().map_or(&[][..], |c| c.messages.as_slice());
        let files = super::workbench::files(messages);
        let edited = super::workbench::edited(messages, &s.project_dir);
        let project = s
            .project_dir
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Project".into());
        let menu = s
            .explorer_menu
            .as_ref()
            .map(|(item, at)| (item.clone(), *at, s.explorer_has_disk(item)));
        let (open, toggles, project_dir) =
            (s.doc.clone(), s.ui_toggles.clone(), s.project_dir.clone());
        let fold_files = files.clone();
        // With nothing in the chat and nothing in the folder, the tab is its
        // picture and a line: no filter over an empty list.
        let nothing = files.is_empty()
            && edited.is_empty()
            && index.as_ref().is_some_and(|i| i.is_empty());
        let view = cx.entity();
        let selected_key = self.selected_key.clone();
        let body = render(
            View {
                files,
                edited,
                open: open.as_ref(),
                toggles: &toggles,
                index,
                tree,
                query: &query,
                project,
                project_dir: &project_dir,
                menu,
            },
            self.state.clone(),
            &t,
            &mut Keys {
                view,
                focuses: &mut self.focuses,
                selected_key,
                cx,
            },
        );
        if nothing {
            return body;
        }
        let (folder_st, refresher) = (self.state.clone(), self.state.clone());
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
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(toolbar)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }
}

/// Fold every folder: the chat's folders shut, the project's closed.
fn fold_all_folders(files: &[FileRef], toggles: &mut HashSet<String>) {
    toggles.retain(|k| !k.starts_with("explorer:project-open:"));
    for f in files {
        let path = f.path.as_deref().map(|p| p.replace('\\', "/")).unwrap_or_default();
        let parent = chat_parent(&path);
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

/// The folders a chat file's path names, under the project (an absolute
/// path keeps only its last folder).
fn chat_parent(path: &str) -> String {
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
    query: &str,
) -> Vec<Row> {
    let q = query.trim().to_lowercase();
    let filtering = !q.is_empty();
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
        // Filtering, only the files whose name or path holds the words.
        if filtering && !path.to_lowercase().contains(&q) && !leaf.name().to_lowercase().contains(&q) {
            continue;
        }
        let parent = chat_parent(&path);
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
        filtering: bool,
        out: &mut Vec<Row>,
    ) {
        let Some((subs, files)) = dirs.get(dir) else {
            return;
        };
        let mut subs = subs.clone();
        subs.sort_by_key(|s| s.to_lowercase());
        for s in subs {
            // A filter shows every folder that holds a match, open.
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
    walk("", 0, &dirs, (open, open_rel), toggles, filtering, &mut out);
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


/// How the keyboard moves through the tree: up and down a row, home and
/// end, right opens a folder (or steps into it), left shuts it (or steps
/// to its parent), Enter and Space act as a click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TreeNav {
    None,
    Focus(usize),
    Toggle(usize),
    Activate(usize),
}

/// One step from row `at`; each row is (a folder: open or shut, its parent).
fn tree_nav_step(nodes: &[(Option<bool>, Option<usize>)], at: usize, key: &str) -> TreeNav {
    let Some(&(expanded, parent)) = nodes.get(at) else {
        return TreeNav::None;
    };
    match key {
        "down" if at + 1 < nodes.len() => TreeNav::Focus(at + 1),
        "up" if at > 0 => TreeNav::Focus(at - 1),
        "home" if !nodes.is_empty() => TreeNav::Focus(0),
        "end" if !nodes.is_empty() => TreeNav::Focus(nodes.len() - 1),
        "right" => match expanded {
            Some(false) => TreeNav::Toggle(at),
            Some(true) if nodes.get(at + 1).is_some_and(|n| n.1 == Some(at)) => {
                TreeNav::Focus(at + 1)
            }
            _ => TreeNav::None,
        },
        "left" => match expanded {
            Some(true) => TreeNav::Toggle(at),
            _ => parent.map_or(TreeNav::None, TreeNav::Focus),
        },
        "enter" | "space" => TreeNav::Activate(at),
        _ => TreeNav::None,
    }
}

/// What a row does from the keyboard: its key, its focus, the toggle it
/// flips (a folder or a section) or the file it opens.
#[derive(Clone)]
struct NavAction {
    key: String,
    focus: FocusHandle,
    toggle: Option<String>,
    target: Option<Target>,
}

/// One row's place in the keyboard's tree.
#[derive(Clone)]
struct TreeNavContext {
    index: usize,
    steps: Arc<Vec<(Option<bool>, Option<usize>)>>,
    actions: Arc<Vec<NavAction>>,
    view: Entity<ExplorerView>,
    /// The one row Tab lands on (the rest are reached with the arrows).
    roving: bool,
}

/// What the tree needs to make its rows reachable by keyboard.
struct Keys<'a> {
    view: Entity<ExplorerView>,
    focuses: &'a mut HashMap<String, FocusHandle>,
    selected_key: Option<String>,
    cx: &'a mut App,
}

impl Keys<'_> {
    fn focus(&mut self, key: &str) -> FocusHandle {
        let cx = &mut *self.cx;
        self.focuses
            .entry(key.to_string())
            .or_insert_with(|| cx.focus_handle())
            .clone()
    }
}

fn activate_nav(act: &NavAction, state: &Entity<AppState>, view: &Entity<ExplorerView>, cx: &mut App) {
    if let Some(toggle) = &act.toggle {
        state.update(cx, |s, cx| s.toggle_ui(toggle.clone(), None, cx));
    } else if let Some(target) = &act.target {
        state.update(cx, |s, cx| match target {
            Target::Chat(f) => s.open_doc(f.clone(), cx),
            Target::Project(rel) => s.open_project_file(rel.clone(), cx),
        });
    }
    let key = act.key.clone();
    view.update(cx, |this, _| this.selected_key = Some(key));
}

/// A row or a section header as a tree item: named for a screen reader,
/// on the roving Tab stop, and moved through with the arrow keys.
fn wire_tree_item(
    d: gpui::Stateful<gpui::Div>,
    aria: SharedString,
    nav: TreeNavContext,
    state: &Entity<AppState>,
    t: &Theme,
) -> gpui::Stateful<gpui::Div> {
    let st = state.clone();
    let TreeNavContext {
        index: at,
        steps,
        actions,
        view,
        roving,
    } = nav;
    // Only the roving row is on the Tab order; the arrows reach the rest.
    let focus = actions[at].focus.clone().tab_stop(roving);
    super::button::reachable(d.track_focus(&focus), t)
        .tab_stop(roving)
        .role(gpui::accesskit::Role::TreeItem)
        .aria_label(aria)
        .on_key_down(move |ev, window, cx| match tree_nav_step(&steps, at, ev.keystroke.key.as_str()) {
            TreeNav::Focus(next) => {
                window.focus(&actions[next].focus, cx);
                let next_key = actions[next].key.clone();
                view.update(cx, |this, cx| {
                    this.selected_key = Some(next_key);
                    cx.notify();
                });
                cx.stop_propagation();
            }
            TreeNav::Toggle(cur) => {
                if let Some(toggle) = &actions[cur].toggle {
                    st.update(cx, |s, cx| s.toggle_ui(toggle.clone(), None, cx));
                    let cur_key = actions[cur].key.clone();
                    view.update(cx, |this, _| this.selected_key = Some(cur_key));
                    cx.stop_propagation();
                }
            }
            TreeNav::Activate(cur) => {
                activate_nav(&actions[cur], &st, &view, cx);
                cx.stop_propagation();
            }
            TreeNav::None => {}
        })
}

/// The keyboard's tree, in the order the rows show: each section's header,
/// then its rows. Returns each row's place, by its key.
fn tree_nav(
    sections: &[(&str, bool, &[Row])],
    keys: &mut Keys,
) -> HashMap<String, TreeNavContext> {
    let mut steps: Vec<(Option<bool>, Option<usize>)> = vec![];
    let mut actions: Vec<NavAction> = vec![];
    let mut depths: Vec<Option<usize>> = vec![];
    let mut open_key: Option<String> = None;
    for (name, shut, rows) in sections {
        let sec = steps.len();
        let sec_key = format!("sec:{name}");
        steps.push((Some(!shut), None));
        depths.push(None);
        actions.push(NavAction {
            focus: keys.focus(&sec_key),
            key: sec_key,
            toggle: Some(section_folded(name)),
            target: None,
        });
        if *shut {
            continue;
        }
        for r in rows.iter() {
            let idx = steps.len();
            let parent = if r.depth == 0 {
                Some(sec)
            } else {
                (sec + 1..idx)
                    .rev()
                    .find(|&p| depths[p] == Some(r.depth - 1))
                    .or(Some(sec))
            };
            if r.selected && open_key.is_none() {
                open_key = Some(r.key.clone());
            }
            let path = &r.key[2..];
            let toggle = r.folder.map(|_| {
                if r.key.starts_with("c/") {
                    chat_folded(path)
                } else {
                    project_open(path)
                }
            });
            steps.push((r.folder, parent));
            depths.push(Some(r.depth));
            actions.push(NavAction {
                key: r.key.clone(),
                focus: keys.focus(&r.key),
                toggle,
                target: r.target.clone(),
            });
        }
    }
    let alive: HashSet<String> = actions.iter().map(|a| a.key.clone()).collect();
    keys.focuses.retain(|k, _| alive.contains(k));
    let roving = keys
        .selected_key
        .clone()
        .filter(|k| alive.contains(k))
        .or(open_key)
        .or_else(|| actions.first().map(|a| a.key.clone()));
    let (steps, actions) = (Arc::new(steps), Arc::new(actions));
    actions
        .iter()
        .enumerate()
        .map(|(index, a)| {
            (
                a.key.clone(),
                TreeNavContext {
                    index,
                    steps: steps.clone(),
                    actions: actions.clone(),
                    view: keys.view.clone(),
                    roving: roving.as_deref() == Some(a.key.as_str()),
                },
            )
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
    /// The project's index (None while it is read), its tree, its name and
    /// folder.
    pub index: Option<Arc<Vec<String>>>,
    pub tree: Option<Rc<Tree>>,
    pub project: String,
    pub project_dir: &'a std::path::Path,
    /// What the filter holds: only the files whose path holds it show.
    pub query: &'a str,
    /// The right-click menu: its row, where, and whether the row is on disk
    /// (a file only in the chat has no folder to reveal).
    pub menu: Option<(crate::state::ExplorerItem, gpui::Point<gpui::Pixels>, bool)>,
}

fn render(v: View, state: Entity<AppState>, t: &Theme, keys: &mut Keys) -> AnyElement {
    let filtering = !v.query.trim().is_empty();
    // A filter looks through every section, folded or not.
    let chat_shut = !filtering && v.toggles.contains(&section_folded("chat"));
    let open_rel = v
        .open
        .and_then(|o| o.path.as_deref())
        .and_then(|p| in_project(p, v.project_dir));
    let chat = chat_rows(&v.files, &v.edited, v.open, open_rel.as_deref(), v.toggles, v.query);
    let chat_count = chat.iter().filter(|r| r.folder.is_none()).count();
    let project_shut = !filtering && v.toggles.contains(&section_folded("project"));
    let project_empty = v.index.as_ref().is_some_and(|i| i.is_empty());
    // Nothing in the chat and nothing in its folder: only the tab's picture
    // and a line, no empty sections.
    if chat_count == 0 && project_empty && !filtering {
        return super::art::empty_state(
            t,
            super::art::Art::Files,
            "No files yet",
            "Files KodAct writes or changes in this chat show here, in their folders, with the rest of the project.",
            None,
        )
        .into_any_element();
    }
    // The project's rows, while its section is open.
    let project = v
        .tree
        .as_ref()
        .filter(|_| !project_empty && !project_shut)
        .map(|tree| project_rows(tree, v.open, v.toggles, v.project_dir, v.query));
    let mut sections: Vec<(&str, bool, &[Row])> = vec![];
    if chat_count > 0 {
        sections.push(("chat", chat_shut, &chat));
    }
    if !project_empty {
        sections.push(("project", project_shut, project.as_deref().unwrap_or(&[])));
    }
    let mut navs = tree_nav(&sections, keys);
    let mut col = div()
        .id("explorer")
        .role(gpui::accesskit::Role::Tree)
        .aria_label("Files")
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
            navs.remove("sec:chat"),
            &state,
            t,
        ));
        if !chat_shut {
            // The chat's files rise in as KodAct writes them.
            for (i, r) in chat.into_iter().enumerate() {
                let id = SharedString::from(format!("explorer-in-{}", r.key));
                let nav = navs.remove(&r.key);
                col = col.child(super::motion::row_in_full(row(r, nav, &state, t), id, i.min(8), t));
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
            navs.remove("sec:project"),
            &state,
            t,
        ));
        // The project's tree folds open and shut under its header; a folder's
        // rows rise in as it opens.
        col = col.children(super::motion::fold("explorer-project", !project_shut, t, || {
            let body = match project {
                Some(rows) if rows.is_empty() && filtering => quiet("No files match.", t),
                Some(rows) => div()
                    .flex()
                    .flex_col()
                    .children(rows.into_iter().map(|r| {
                        let id = SharedString::from(format!("explorer-tree-in-{}", r.key));
                        let nav = navs.remove(&r.key);
                        super::motion::row_in_full(row(r, nav, &state, t), id, 0, t)
                    }))
                    .into_any_element(),
                None => quiet("Reading the project…", t),
            };
            Some(body)
        }));
    }
    // A closed menu plays its way out instead of vanishing.
    let menu = super::motion::linger("explorer-menu", v.menu, t.size.menu_out_ms)
        .map(|((item, at, disk), leaving)| context_menu(&item, at, disk, leaving, &state, t));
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
    disk: bool,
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
    // Only a file on disk has a folder to show.
    if disk {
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
        // Leaving, it lets clicks through to what is under it.
        .when(!leaving, |m| m.occlude());
    for (g, group) in groups.into_iter().enumerate() {
        if g > 0 {
            menu = menu.child(div().h(px(1.)).my(t.space.xs).bg(t.colors.border));
        }
        for (act, path, label, keys) in group {
            let (st, st_key) = (state.clone(), state.clone());
            menu = menu.child(
                div()
                    .id(SharedString::from(format!("explorer-act-{label}")))
                    .map(|d| super::button::reachable(d, t))
                    .role(gpui::accesskit::Role::MenuItem)
                    .aria_label(label)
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
                    .on_click(move |_, _, cx| st.update(cx, |s, cx| s.explorer_action(act, cx)))
                    .on_key_down(move |ev, _, cx| {
                        if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                            cx.stop_propagation();
                            st_key.update(cx, |s, cx| s.explorer_action(act, cx));
                        }
                    }),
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
    nav: Option<TreeNavContext>,
    state: &Entity<AppState>,
    t: &Theme,
) -> AnyElement {
    let st = state.clone();
    let strong = t.colors.text_strong;
    let aria = SharedString::from(format!(
        "{name} section, {}",
        if shut { "collapsed" } else { "expanded" }
    ));
    let el = div()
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
        .on_click(move |_, _, cx| st.update(cx, |s, cx| s.toggle_ui(section_folded(id), None, cx)));
    match nav {
        Some(nav) => wire_tree_item(el, aria, nav, state, t).into_any_element(),
        None => el.into_any_element(),
    }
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
fn row(r: Row, nav: Option<TreeNavContext>, state: &Entity<AppState>, t: &Theme) -> AnyElement {
    let st = state.clone();
    let aria = SharedString::from(match r.folder {
        Some(true) => format!("{}, folder, open", r.name),
        Some(false) => format!("{}, folder, shut", r.name),
        None => r.name.clone(),
    });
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
    let line = match nav {
        Some(nav) => wire_tree_item(line, aria, nav, state, t),
        None => line,
    };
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
    fn a_filter_keeps_only_matching_chat_files_with_their_folders_open() {
        let files = vec![
            f("plan.md", Some("docs/plan.md")),
            f("a.rs", Some("src/ui/a.rs")),
        ];
        let folded: HashSet<String> = [chat_folded("src"), chat_folded("src/ui")].into();
        let rows = chat_rows(&files, &[], None, None, &folded, "A.RS");
        let shown: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(shown, ["src", "ui", "a.rs"]);
    }

    #[test]
    fn arrows_walk_the_tree_and_open_and_shut_folders() {
        // section, folder (open), its file, a shut folder
        let nodes = [(Some(true), None), (Some(true), Some(0)), (None, Some(1)), (Some(false), Some(0))];
        assert_eq!(tree_nav_step(&nodes, 0, "down"), TreeNav::Focus(1));
        assert_eq!(tree_nav_step(&nodes, 1, "right"), TreeNav::Focus(2));
        assert_eq!(tree_nav_step(&nodes, 2, "left"), TreeNav::Focus(1));
        assert_eq!(tree_nav_step(&nodes, 1, "left"), TreeNav::Toggle(1));
        assert_eq!(tree_nav_step(&nodes, 3, "right"), TreeNav::Toggle(3));
        assert_eq!(tree_nav_step(&nodes, 3, "down"), TreeNav::None);
        assert_eq!(tree_nav_step(&nodes, 2, "home"), TreeNav::Focus(0));
        assert_eq!(tree_nav_step(&nodes, 0, "end"), TreeNav::Focus(3));
        assert_eq!(tree_nav_step(&nodes, 2, "enter"), TreeNav::Activate(2));
    }

    #[test]
    fn fold_all_shuts_chat_folders_and_closes_project_folders() {
        let files = vec![f("a.rs", Some("src/ui/a.rs"))];
        let mut toggles: HashSet<String> = [project_open("src"), "other".to_string()].into();
        fold_all_folders(&files, &mut toggles);
        assert!(!toggles.contains(&project_open("src")));
        assert!(toggles.contains(&chat_folded("src")) && toggles.contains(&chat_folded("src/ui")));
        assert!(toggles.contains("other"));
    }

    #[test]
    fn chat_files_sit_in_their_folders_folders_first() {
        let files = vec![
            f("plan.md", Some("docs/plan.md")),
            f("a.rs", Some("src/ui/a.rs")),
            f("notes.md", None),
        ];
        let rows = chat_rows(&files, &[], None, None, &HashSet::new(), "");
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
        let rows = chat_rows(&files, &[], None, None, &toggles, "");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].folder, Some(false));
    }

    #[test]
    fn files_the_chat_edited_join_its_documents_once() {
        let files = vec![f("plan.md", Some("docs/plan.md"))];
        let edited = vec!["src/ui/a.rs".to_string(), "docs/plan.md".to_string()];
        let rows = chat_rows(&files, &edited, None, Some("src/ui/a.rs"), &HashSet::new(), "");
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
