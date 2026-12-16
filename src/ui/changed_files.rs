//! Under a finished reply that changed files: a card, as Claude Code ends a
//! turn, "Edited 9 files", then a row per file (its icon, its name, the
//! folder when two names match, and its +/−), five at first, then "Show all
//! 9" with the whole change's size. A row opens the file's change in the
//! side panel, as a diff to read whole.

use gpui::{div, prelude::*, AnyElement, SharedString};

use super::message::ItemContext;
use crate::state::{Block, DiffKind, ToolKind, ToolStatus};
use crate::theme::Theme;

/// Rows shown before "Show all".
const FIRST: usize = 5;

/// A file the reply changed.
#[derive(Debug, PartialEq)]
pub struct Changed {
    pub path: String,
    pub adds: usize,
    pub dels: usize,
    /// Its first edit, by block.
    pub block: usize,
    /// A document a command made (a script writing the deck): no diff to
    /// count, so the row names its kind and opens the document.
    pub made: Option<crate::state::FileRef>,
}

impl Changed {
    fn name(&self) -> &str {
        self.path.rsplit(['/', '\\']).next().unwrap_or(&self.path)
    }

    /// The folder it sits in, by name ("installer" for installer/README.md).
    fn folder(&self) -> Option<&str> {
        let mut parts = self.path.rsplit(['/', '\\']);
        parts.next();
        parts.next().filter(|p| !p.is_empty())
    }
}

/// A path's file name: `src/ui/app.rs` is `app.rs`. The timeline names a
/// file this way and shows the whole path on hover.
pub fn file_name(path: &str) -> &str {
    path.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .filter(|n| !n.is_empty())
        .unwrap_or(path)
}

/// A file's change as a unified diff, the text the side panel opens to
/// read it whole: a `---`/`+++` head naming the file, then each edit's
/// lines with their mark (`+`, `-` or a space), the edits parted by `@@`.
pub fn unified_diff(path: &str, edits: &[&[crate::state::DiffLine]]) -> String {
    let mut out = format!("--- a/{path}\n+++ b/{path}\n");
    for (n, lines) in edits.iter().enumerate() {
        if n > 0 {
            out.push_str("@@\n");
        }
        for l in lines.iter() {
            let mark = match l.kind {
                DiffKind::Add => '+',
                DiffKind::Del => '-',
                DiffKind::Same => ' ',
            };
            out.push(mark);
            out.push_str(l.text.trim_end_matches(['\r', '\n']));
            out.push('\n');
        }
    }
    out
}

/// Each file the reply edited or wrote, in the order it first changed.
pub fn changed(blocks: &[Block]) -> Vec<Changed> {
    let mut out: Vec<Changed> = vec![];
    for (b, block) in blocks.iter().enumerate() {
        let Block::Tool(c) = block else { continue };
        if !matches!(c.kind, ToolKind::Edit | ToolKind::Write) || c.status != ToolStatus::Done {
            continue;
        }
        let adds = c.diff.iter().filter(|l| l.kind == DiffKind::Add).count();
        let dels = c.diff.iter().filter(|l| l.kind == DiffKind::Del).count();
        match out.iter_mut().find(|f| f.path == c.target.as_ref()) {
            Some(f) => {
                f.adds += adds;
                f.dels += dels;
            }
            None => out.push(Changed {
                path: c.target.to_string(),
                adds,
                dels,
                block: b,
                made: None,
            }),
        }
    }
    // The documents the reply shows that no Write or Edit made: a command
    // wrote them, and they are what the turn changed as much as its scripts.
    for (b, block) in blocks.iter().enumerate() {
        let Block::File(f) = block else { continue };
        let path = f.path.as_ref().map_or(f.name.to_string(), |p| p.to_string());
        let same = |o: &Changed| {
            let (a, b) = (o.path.replace('\\', "/"), path.replace('\\', "/"));
            a == b || a.ends_with(&format!("/{b}")) || b.ends_with(&format!("/{a}"))
        };
        if !out.iter().any(same) {
            out.push(Changed { path, adds: 0, dels: 0, block: b, made: Some(f.clone()) });
        }
    }
    out.sort_by_key(|f| f.block);
    out
}

fn counts(adds: usize, dels: usize, t: &Theme) -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .gap(t.space.xs)
        .font_family(t.font_mono.clone())
        .font_features(Theme::tabular_nums())
        .text_size(t.text.caption)
        // A side with nothing to count is left out ("+61", not "+61 −0").
        .when(adds > 0 || dels == 0, |d| {
            d.child(div().text_color(t.extra.success).child(format!("+{adds}")))
        })
        .when(dels > 0, |d| d.child(div().text_color(t.extra.danger).child(format!("−{dels}"))))
}

/// A changed file's icon: its own full-colour one, as the reply's file
/// chips and the side panel's header show it.
pub fn badge(path: &str, name: &str, t: &Theme) -> AnyElement {
    gpui::img(super::file_icon::asset(name, false, path))
        .flex_none()
        .size(t.size.icon)
        .into_any_element()
}

/// The card for a reply's `files`; `open` shows every row.
pub fn render(files: &[Changed], open: bool, cx: &ItemContext, t: &Theme) -> AnyElement {
    let (chat, msg) = (cx.chat, cx.index);
    let hover = t.colors.hover;
    let n = files.len();
    let shown = if open { n } else { n.min(FIRST) };
    let header = if n == 1 {
        "1 file changed".to_string()
    } else {
        format!("{n} files changed")
    };
    let rows = files[..shown].iter().enumerate().map(|(i, f)| {
        let name = f.name();
        let (st, path) = (cx.state.clone(), f.path.clone());
        div()
            .id(SharedString::from(format!("edited-{chat}-{msg}-{i}")))
            .map(|d| super::button::reachable(d, t))
            .flex()
            .items_center()
            .gap(t.space.sm)
            .min_h(t.size.hit_sm + gpui::px(2.))
            .px(t.space.md)
            .cursor_pointer()
            .map(crate::ui::button::press)
            .hover(move |d| d.bg(hover))
            .text_size(t.text.body_sm)
            .child(badge(&f.path, name, t))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(t.space.sm)
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(
                        div()
                            .flex_none()
                            .text_color(t.colors.text)
                            .child(name.to_string()),
                    )
                    // Its folder, quiet beside it.
                    .when_some(f.folder(), |d, dir| {
                        d.child(
                            div()
                                .min_w_0()
                                .text_ellipsis()
                                .text_size(t.text.caption)
                                .text_color(t.colors.text_subtle)
                                .child(dir.to_string()),
                        )
                    }),
            )
            .map(|d| match &f.made {
                // A document: its kind where a code file has its +/−.
                Some(file) => {
                    let file = file.clone();
                    d.child(
                        div()
                            .flex_none()
                            .text_size(t.text.caption)
                            .text_color(t.colors.text_muted)
                            .child(file.label()),
                    )
                    .on_click(move |_, _, cx| st.update(cx, |s, cx| s.open_doc(file.clone(), cx)))
                }
                None => d.child(counts(f.adds, f.dels, t)).on_click(move |_, _, cx| {
                    st.update(cx, |s, cx| s.open_change(chat, msg, &path, None, cx))
                }),
            })
    });
    let (adds, dels) = files
        .iter()
        .fold((0, 0), |(a, d), f| (a + f.adds, d + f.dels));
    let st = cx.state.clone();
    div()
        .w_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .bg(t.colors.surface)
        .border_1()
        .border_color(t.colors.border)
        .rounded(t.radius.card)
        .shadow(vec![t.top_light()])
        // What the turn did, and the whole change's size (Signal).
        .child(
            div()
                .flex()
                .items_center()
                .gap(t.space.sm)
                .px(t.space.md)
                .py(t.space.sm + gpui::px(2.))
                .border_b_1()
                .border_color(t.colors.border)
                .text_size(t.text.body_sm)
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(t.colors.text_strong)
                .child(div().flex_1().min_w_0().child(header))
                .child(counts(adds, dels, t)),
        )
        // Show all / Show less: the list eases to its new height.
        .child(super::motion::grow(
            &format!("edited-rows-{chat}-{msg}"),
            open as u64,
            div().flex().flex_col().py(t.space.xs).children(rows).into_any_element(),
            t,
        ))
        .when(n > FIRST, |d| {
            d.child(
                div()
                    .id(SharedString::from(format!("edited-all-{chat}-{msg}")))
                    .map(|d| super::button::reachable(d, t))
                    .flex()
                    .items_center()
                    .px(t.space.md)
                    .py(t.space.sm + gpui::px(2.))
                    .border_t_1()
                    .border_color(t.colors.border)
                    .cursor_pointer()
                    .map(crate::ui::button::press)
                    .hover(move |d| d.bg(hover))
                    .text_size(t.text.body_sm)
                    .text_color(t.colors.text)
                    .child(div().flex_1().min_w_0().child(if open {
                        "Show less".to_string()
                    } else {
                        format!("Show all {n}")
                    }))
                    .child(counts(adds, dels, t))
                    .on_click(move |_, _, cx| {
                        st.update(cx, |s, cx| s.toggle_edited(chat, msg, cx))
                    }),
            )
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{DiffLine, Review, ToolCall};

    fn edit(path: &str, adds: usize, dels: usize, status: ToolStatus) -> Block {
        let mut diff = vec![];
        diff.extend((0..adds).map(|_| DiffLine {
            kind: DiffKind::Add,
            text: "a".into(),
        }));
        diff.extend((0..dels).map(|_| DiffLine {
            kind: DiffKind::Del,
            text: "d".into(),
        }));
        Block::Tool(ToolCall {
            took: None,
            kind: ToolKind::Edit,
            target: path.to_string().into(),
            note: None,
            status,
            output: "".into(),
            diff,
            open: false,
            full: false,
            review: Review::Open,
            images: vec![],
        })
    }

    #[test]
    fn a_file_counts_once_with_all_its_edits() {
        let blocks = vec![
            edit("src/a.rs", 2, 1, ToolStatus::Done),
            edit("README.md", 1, 0, ToolStatus::Done),
            edit("src/a.rs", 3, 0, ToolStatus::Done),
            edit("src/b.rs", 9, 9, ToolStatus::Failed),
        ];
        let c = changed(&blocks);
        assert_eq!(c.len(), 2);
        assert_eq!(
            (c[0].path.as_str(), c[0].adds, c[0].dels, c[0].block),
            ("src/a.rs", 5, 1, 0)
        );
        assert_eq!((c[1].path.as_str(), c[1].block), ("README.md", 1));
    }

    #[test]
    fn documents_a_command_made_count_as_changed() {
        let doc = |path: &str| {
            Block::File(crate::state::FileRef {
                name: path.rsplit('/').next().unwrap().to_string().into(),
                path: Some(path.to_string().into()),
                content: "".into(),
                bytes: None,
            })
        };
        let blocks = vec![
            edit("/p/build_deck.py", 400, 0, ToolStatus::Done),
            doc("/p/deck.pptx"),
            edit("/p/notes.md", 3, 0, ToolStatus::Done),
            // A card for a file a Write made is that file's row already.
            doc("/p/notes.md"),
        ];
        let c = changed(&blocks);
        let names: Vec<_> = c.iter().map(|f| (f.name(), f.made.is_some())).collect();
        assert_eq!(names, [("build_deck.py", false), ("deck.pptx", true), ("notes.md", false)]);
    }

    #[test]
    fn the_folder_is_the_parent() {
        let f = |p: &str| Changed {
            path: p.into(),
            adds: 0,
            dels: 0,
            block: 0,
            made: None,
        };
        assert_eq!(f("installer/README.md").folder(), Some("installer"));
        assert_eq!(f("README.md").folder(), None);
        assert_eq!(f("a/b/c.rs").name(), "c.rs");
    }

    #[test]
    fn a_step_names_its_file_and_its_change_reads_as_a_diff() {
        assert_eq!(file_name("src/ui/app.rs"), "app.rs");
        assert_eq!(file_name("C:\\work\\notes.md"), "notes.md");
        assert_eq!(file_name("README.md"), "README.md");
        assert_eq!(file_name("docs/"), "docs");
        let lines = vec![
            crate::state::DiffLine { kind: DiffKind::Same, text: "fn a() {".into() },
            crate::state::DiffLine { kind: DiffKind::Del, text: "    old();".into() },
            crate::state::DiffLine { kind: DiffKind::Add, text: "    new();\n".into() },
        ];
        assert_eq!(
            unified_diff("src/a.rs", &[&lines]),
            "--- a/src/a.rs\n+++ b/src/a.rs\n fn a() {\n-    old();\n+    new();\n"
        );
        // Two edits of one file read as two parts of one change.
        let two = unified_diff("src/a.rs", &[&lines[1..2], &lines[2..]]);
        assert_eq!(two, "--- a/src/a.rs\n+++ b/src/a.rs\n-    old();\n@@\n+    new();\n");
    }
}
