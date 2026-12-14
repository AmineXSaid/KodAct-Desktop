//! The file view's text editor: a Markdown, text, code or HTML file opened
//! as an editor (the kit's `EditorState`: line numbers, highlighting by the
//! file's language, soft wrap for prose). Typing marks the file Edited
//! (`AppState::doc_edit`); Save (Ctrl+S) writes it to its project path and
//! records a new version in the chat, Discard puts the file back as it was.
//!
//! Code selected in it can be put to the chat (`code_pick.rs`): a bar by the
//! selection and the right-click menu offer Attach as context and Add comment.

use std::rc::Rc;

use gpui::component::input::{
    Copy, Cut, Editor, EditorState, InputEvent, Paste, Redo, SelectAll, TextareaState, Undo,
};
use gpui::{
    div, prelude::*, px, Context, Entity, IntoElement, MouseButton, Pixels, Point, Render,
    SharedString, Subscription, Window,
};

use super::code_pick::{self, Act, Pick};

use crate::state::AppState;
use crate::theme::ActiveTheme;

/// The largest file the editor opens; bigger ones stay read-only source.
pub const MAX_BYTES: usize = 512 * 1024;

pub struct TextEditor {
    state: Entity<AppState>,
    editor: Option<Entity<EditorState>>,
    /// The file and version in the editor (`doc_version_key`), its text as
    /// saved, and whether the editor holds changes to it.
    key: Option<SharedString>,
    original: SharedString,
    dirty: bool,
    _subs: Vec<Subscription>,
    sub: Option<Subscription>,
    /// The editor, watched so the selection bar follows the selection.
    watch: Option<Subscription>,
    /// A button is held in the editor: a selection still being dragged
    /// shows no bar until it is let go.
    dragging: bool,
    /// The right-click menu, where it opened, and its exit.
    menu_at: Option<Point<Pixels>>,
    menu_presence: super::motion::Presence<Point<Pixels>>,
    /// The comment being written on picked lines, and where its box sits.
    comment: Option<(Pick, Point<Pixels>)>,
    field: Option<Entity<TextareaState>>,
    field_sub: Option<Subscription>,
}

/// Whether the file view edits this file as text: a text file that is not a
/// picture, an Office file or a PDF, and not too large.
pub fn editable(file: &crate::state::FileRef) -> bool {
    file.bytes.is_none() && file.content.len() <= MAX_BYTES
}

/// "12 lines · 80 words", for the footer.
pub fn counts(text: &str) -> String {
    let lines = if text.is_empty() {
        0
    } else {
        text.lines().count().max(1)
    };
    let words = text.split_whitespace().count();
    let (l, w) = (
        if lines == 1 { "line" } else { "lines" },
        if words == 1 { "word" } else { "words" },
    );
    format!("{lines} {l} · {words} {w}")
}

/// The languages the editor itself colours (gpui-component's tree-sitter
/// grammars). A file in another language the highlighter knows (PowerShell,
/// a batch file, a Dockerfile…) is shown coloured, read-only, instead of as
/// grey text in the editor ([`colours_elsewhere`]).
const EDITOR_LANGUAGES: &[&str] = &[
    "rust", "python", "javascript", "typescript", "go", "c", "cpp", "java", "html", "css", "json",
    "yaml", "toml", "bash", "markdown", "ruby", "sql", "kotlin", "csharp", "scala", "swift", "zig",
    "lua", "php", "elixir", "graphql", "proto", "make", "cmake", "diff", "svelte", "astro",
];

/// The editor would show this file uncoloured, but the highlighter colours it.
pub fn colours_elsewhere(name: &str) -> bool {
    let lang = language_of(name);
    !EDITOR_LANGUAGES.contains(&lang.as_str())
        && crate::highlight::knows(super::source_view::lang_for(name))
}

/// The editor's name for a file's language: `rs` is `rust`.
pub fn language_of(name: &str) -> String {
    let lang = super::source_view::lang_for(name);
    match lang.to_ascii_lowercase().as_str() {
        "rs" => "rust",
        "py" => "python",
        "js" | "mjs" | "cjs" | "jsx" => "javascript",
        "ts" | "tsx" => "typescript",
        "yml" => "yaml",
        "sh" | "bash" | "zsh" => "bash",
        "md" => "markdown",
        "htm" => "html",
        "rb" => "ruby",
        "kt" => "kotlin",
        "cs" => "csharp",
        "cc" | "cpp" | "cxx" | "hpp" => "cpp",
        other => return other.to_string(),
    }
    .to_string()
}

impl TextEditor {
    pub fn new(state: Entity<AppState>, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        let subs = vec![cx.observe(&state, |_, _, cx| cx.notify())];
        Self {
            state,
            editor: None,
            key: None,
            original: SharedString::default(),
            dirty: false,
            _subs: subs,
            sub: None,
            watch: None,
            dragging: false,
            menu_at: None,
            menu_presence: Default::default(),
            comment: None,
            field: None,
            field_sub: None,
        }
    }

    /// A new editor for `file`.
    fn open(&mut self, file: &crate::state::FileRef, window: &mut Window, cx: &mut Context<Self>) {
        // Prose wraps; a text laid out in columns (a report's aligned
        // table) keeps its lines whole, or its columns break apart.
        let wrap = (super::source_view::wraps(super::source_view::lang_for(&file.name))
            && !super::source_view::laid_out(&file.content))
            || file.is_markdown();
        let lang = language_of(&file.name);
        let content = file.content.clone();
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(!wrap)
                .soft_wrap(wrap)
                .language(lang)
                .default_value(content)
        });
        let id = crate::doc_versions::file_id(file);
        self.sub = Some(
            cx.subscribe(&editor, move |this, editor, ev: &InputEvent, cx| {
                if let InputEvent::Change = ev {
                    let text = editor.read(cx).value();
                    this.dirty = text != this.original;
                    let (id, text, dirty) = (id.clone(), text, this.dirty);
                    this.state
                        .update(cx, |s, cx| s.set_doc_edit(dirty.then_some((id, text)), cx));
                }
            }),
        );
        self.watch = Some(cx.observe(&editor, |_, _, cx| cx.notify()));
        self.original = file.content.clone();
        self.key = Some(crate::state::doc_version_key(file));
        self.dirty = false;
        self.editor = Some(editor);
        // Another file: what was picked in the last one goes.
        self.menu_at = None;
        self.comment = None;
    }

    /// The lines selected in the editor, with the file's name for the chat.
    fn pick(&self, cx: &Context<Self>) -> Option<Pick> {
        let editor = self.editor.as_ref()?.read(cx);
        let range = editor.selected_range();
        if range.is_empty() {
            return None;
        }
        let text = editor.value();
        let lines = code_pick::line_span(&text, range.clone())?;
        let picked = text.get(range.start.min(range.end)..range.start.max(range.end))?;
        if picked.trim().is_empty() {
            return None;
        }
        let s = self.state.read(cx);
        let file = s.doc.as_ref()?;
        let name = file.path.clone().unwrap_or_else(|| file.name.clone());
        Some(Pick {
            file: name.to_string(),
            lines,
            text: picked.to_string(),
        })
    }

    /// Where the bar and the comment box sit: under the selection's end,
    /// in the window. None while it is scrolled out of view.
    fn under_selection(&self, cx: &Context<Self>) -> Option<Point<Pixels>> {
        let editor = self.editor.as_ref()?.read(cx);
        let range = editor.selected_range();
        let end = range.start.max(range.end);
        let b = editor.range_to_bounds(&(end..end))?;
        Some(Point::new(b.origin.x, b.bottom() + px(4.)))
    }

    /// Drop the selection to a caret at its end, so the bar goes once its
    /// lines have been put to the chat.
    fn collapse(&self, cx: &mut Context<Self>) {
        if let Some(editor) = &self.editor {
            editor.update(cx, |e, cx| {
                let r = e.selected_range();
                let end = r.start.max(r.end);
                e.set_selected_range(end..end, cx);
            });
        }
    }

    /// A choice from the selection bar or the right-click menu.
    fn act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        self.menu_at = None;
        let Some(editor) = self.editor.clone() else {
            return;
        };
        match act {
            Act::Attach => {
                let Some(p) = self.pick(cx) else { return };
                self.state
                    .update(cx, |s, cx| s.attach_code(p.file, p.lines, p.text, cx));
                self.collapse(cx);
            }
            Act::Comment => {
                let Some(p) = self.pick(cx) else { return };
                let at = self
                    .under_selection(cx)
                    .unwrap_or_else(|| window.mouse_position());
                let field = self.comment_field(window, cx);
                field.update(cx, |f, cx| {
                    f.set_value("", window, cx);
                    f.focus(window, cx);
                });
                self.comment = Some((p, at));
            }
            Act::Cut | Act::Copy | Act::Paste | Act::SelectAll => {
                // The menu is not inside the editor: it takes the keys back first.
                editor.update(cx, |e, cx| e.focus(window, cx));
                match act {
                    Act::Cut => window.dispatch_action(Box::new(Cut), cx),
                    Act::Copy => window.dispatch_action(Box::new(Copy), cx),
                    Act::Paste => window.dispatch_action(Box::new(Paste), cx),
                    _ => window.dispatch_action(Box::new(SelectAll), cx),
                }
            }
        }
        cx.notify();
    }

    /// The comment box's field, made once; Ctrl/⌘ Enter saves.
    fn comment_field(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TextareaState> {
        if let Some(f) = &self.field {
            return f.clone();
        }
        let field = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 6)
                .placeholder("What should change here?")
        });
        self.field_sub =
            Some(
                cx.subscribe_in(&field, window, |this, _, ev: &InputEvent, window, cx| {
                    if let InputEvent::PressEnter {
                        secondary: true, ..
                    } = ev
                    {
                        this.save_comment(window, cx);
                    }
                }),
            );
        self.field = Some(field.clone());
        field
    }

    fn save_comment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((pick, _)) = self.comment.clone() else {
            return;
        };
        let body = self
            .field
            .as_ref()
            .map(|f| f.read(cx).value().to_string())
            .unwrap_or_default();
        if body.trim().is_empty() {
            return;
        }
        self.state.update(cx, |s, cx| {
            s.add_code_comment(pick.file, pick.lines, pick.text, body, cx)
        });
        self.close_comment(window, cx);
        self.collapse(cx);
    }

    fn close_comment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.comment = None;
        if let Some(editor) = &self.editor {
            editor.update(cx, |e, cx| e.focus(window, cx));
        }
        cx.notify();
    }

    /// Undo or redo in the editor (the buttons are not inside it, so it is
    /// focused first).
    pub fn step(&self, undo: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &self.editor else { return };
        editor.update(cx, |e, cx| e.focus(window, cx));
        if undo {
            window.dispatch_action(Box::new(Undo), cx);
        } else {
            window.dispatch_action(Box::new(Redo), cx);
        }
    }
}

impl Render for TextEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let (file, edit) = {
            let s = self.state.read(cx);
            (s.doc.clone(), s.doc_edit.clone())
        };
        let Some(file) = file.filter(editable) else {
            return div().into_any_element();
        };
        let key = crate::state::doc_version_key(&file);
        if self.key.as_ref() != Some(&key) {
            // Our own save keeps the editor (and its caret) as it is.
            let same = self
                .editor
                .as_ref()
                .is_some_and(|e| e.read(cx).value() == file.content)
                && self.key.is_some();
            if same {
                self.original = file.content.clone();
                self.key = Some(key);
                self.dirty = false;
            } else {
                self.open(&file, window, cx);
            }
        }
        // Discard: the state dropped the edit, so the text goes back.
        if self.dirty && edit.is_none() {
            if let Some(editor) = &self.editor {
                let original = self.original.clone();
                editor.update(cx, |e, cx| e.set_value(original, window, cx));
            }
            self.dirty = false;
        }
        let Some(editor) = self.editor.clone() else {
            return div().into_any_element();
        };
        let me = cx.entity().downgrade();
        let on: code_pick::OnAct = {
            let me = me.clone();
            Rc::new(move |act, window, cx| {
                me.update(cx, |this, cx| this.act(act, window, cx)).ok();
            })
        };
        // The bar shows by a finished selection while the editor has the
        // keys and nothing else is open over it.
        let focused = gpui::Focusable::focus_handle(editor.read(cx), cx).is_focused(window);
        let picked = self.pick(cx).is_some();
        let bar = (focused
            && picked
            && !self.dragging
            && self.menu_at.is_none()
            && self.comment.is_none())
        .then(|| self.under_selection(cx))
        .flatten()
        .map(|at| code_pick::bar(at, on.clone(), &t));
        let out = t.size.menu_out_ms;
        let menu = self
            .menu_presence
            .frame(self.menu_at, out, window)
            .map(|(at, leaving)| {
                let me = me.clone();
                code_pick::menu(
                    at,
                    picked,
                    leaving,
                    on.clone(),
                    Rc::new(move |_, cx| {
                        me.update(cx, |this, cx| {
                            this.menu_at = None;
                            cx.notify();
                        })
                        .ok();
                    }),
                    window,
                    &t,
                )
            });
        let comment = match (&self.comment, &self.field) {
            (Some((pick, at)), Some(field)) => {
                let (save, cancel) = (me.clone(), me.clone());
                Some(code_pick::comment_box(
                    *at,
                    pick,
                    field,
                    Rc::new(move |window, cx| {
                        save.update(cx, |this, cx| this.save_comment(window, cx))
                            .ok();
                    }),
                    Rc::new(move |window, cx| {
                        cancel
                            .update(cx, |this, cx| this.close_comment(window, cx))
                            .ok();
                    }),
                    &t,
                ))
            }
            _ => None,
        };
        div()
            .size_full()
            // A press in the editor: a left one starts a selection (the bar
            // waits for it to be let go), a right one opens the menu in
            // place of the editor's own.
            .capture_any_mouse_down(cx.listener(|this, ev: &gpui::MouseDownEvent, window, cx| {
                match ev.button {
                    MouseButton::Left => {
                        this.dragging = true;
                        this.menu_at = None;
                    }
                    MouseButton::Right => {
                        cx.stop_propagation();
                        if let Some(editor) = &this.editor {
                            editor.update(cx, |e, cx| e.focus(window, cx));
                        }
                        this.menu_at = Some(ev.position);
                    }
                    _ => return,
                }
                cx.notify();
            }))
            .capture_any_mouse_up(cx.listener(|this, _: &gpui::MouseUpEvent, _, cx| {
                if this.dragging {
                    this.dragging = false;
                    cx.notify();
                }
            }))
            // Let go outside the editor: the next move over it says so.
            .on_mouse_move(cx.listener(|this, ev: &gpui::MouseMoveEvent, _, cx| {
                if this.dragging && ev.pressed_button.is_none() {
                    this.dragging = false;
                    cx.notify();
                }
            }))
            .on_key_down(cx.listener(|this, ev: &gpui::KeyDownEvent, _, cx| {
                if this.menu_at.is_some() && ev.keystroke.key == "escape" {
                    cx.stop_propagation();
                    this.menu_at = None;
                    cx.notify();
                }
            }))
            .child(
                Editor::new(&editor)
                    .appearance(false)
                    .font_family(t.font_mono.clone())
                    .text_size(t.text.body_sm)
                    .size_full(),
            )
            .children(bar)
            .children(menu)
            .children(comment)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_footer_counts_lines_and_words() {
        assert_eq!(counts(""), "0 lines · 0 words");
        assert_eq!(counts("one"), "1 line · 1 word");
        assert_eq!(counts("a b\nc d e\n"), "2 lines · 5 words");
    }

    #[test]
    fn powershell_reads_coloured_instead_of_grey() {
        assert!(colours_elsewhere("render.ps1"));
        assert!(colours_elsewhere("Build.PSM1"));
        assert!(!colours_elsewhere("main.rs"), "the editor colours Rust itself");
        assert!(!colours_elsewhere("notes.txt"), "plain text has nothing to colour");
    }

    #[test]
    fn languages_are_named_as_the_editor_knows_them() {
        assert_eq!(language_of("main.rs"), "rust");
        assert_eq!(language_of("a.py"), "python");
        assert_eq!(language_of("plan.md"), "markdown");
        assert_eq!(language_of("flow.HTML"), "html");
        assert_eq!(language_of("x.json"), "json");
    }

    #[test]
    fn only_text_files_under_the_limit_are_edited() {
        let f = |bytes: bool, n: usize| crate::state::FileRef {
            name: "a.md".into(),
            path: None,
            content: "x".repeat(n).into(),
            bytes: bytes.then(|| std::sync::Arc::from(vec![0u8])),
        };
        assert!(editable(&f(false, 10)));
        assert!(!editable(&f(true, 10)));
        assert!(!editable(&f(false, MAX_BYTES + 1)));
    }
}
