//! The commit sheet: what a worktree chat's changes are committed with.
//! The message is drafted from the chat (its title, the files it changed)
//! and edited here; Ctrl Enter commits, Esc or a click outside cancels.

use gpui::component::input::{InputEvent, Textarea, TextareaState};
use gpui::{
    div, prelude::*, px, Context, Entity, IntoElement, KeyDownEvent, Render, Subscription, Window,
};

use crate::state::AppState;
use crate::theme::{self, ActiveTheme};

pub struct CommitSheet {
    state: Entity<AppState>,
    field: Entity<TextareaState>,
    /// The chat whose sheet shows: a new one starts from its draft.
    shown: Option<usize>,
    /// Kept while it sinks away after an answer.
    presence: super::motion::Presence<usize>,
    _subs: Vec<Subscription>,
}

impl CommitSheet {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| TextareaState::new(window, cx).auto_grow(4, 12));
        let subs = vec![
            cx.observe_in(&state, window, |this, state, window, cx| {
                let sheet = state.read(cx).commit_sheet.clone();
                let chat = sheet.as_ref().map(|(c, _)| *c);
                if chat != this.shown {
                    this.shown = chat;
                    if let Some((_, draft)) = sheet {
                        this.field.update(cx, |f, cx| {
                            f.set_value(draft, window, cx);
                            f.focus(window, cx);
                        });
                    }
                }
                cx.notify();
            }),
            cx.subscribe_in(&field, window, |this, _, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { secondary: true, .. } = ev {
                    this.answer(true, window, cx);
                }
            }),
        ];
        Self {
            state,
            field,
            shown: None,
            presence: Default::default(),
            _subs: subs,
        }
    }

    fn answer(&mut self, commit: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chat) = self.state.read(cx).commit_sheet.as_ref().map(|(c, _)| *c) else {
            return;
        };
        let message = self.field.read(cx).value().to_string();
        if commit && message.trim().is_empty() {
            return;
        }
        self.state.update(cx, |s, cx| {
            if commit {
                s.commit_worktree(chat, message, cx);
            } else {
                s.commit_sheet = None;
                cx.notify();
            }
        });
        window.dispatch_action(Box::new(super::FocusComposer), cx);
    }
}

impl Render for CommitSheet {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let s = self.state.read(cx);
        let now = s.commit_sheet.as_ref().map(|(c, _)| *c);
        let Some((chat, leaving)) = self.presence.frame(now, t.size.window_out_ms, window) else {
            return div().into_any_element();
        };
        let wt = s.chat_worktree(chat).cloned();
        let files = s.wt_status.get(&chat).map_or(0, |p| p.dirty);
        let branch = wt.as_ref().map(|w| w.branch.clone()).unwrap_or_default();
        let empty = self.field.read(cx).value().trim().is_empty();
        let card = super::panel_chrome::window(
            &t,
            theme::fit_window(
                theme::popover(&t).id("commit-sheet"),
                window,
                &t,
                t.size.viewport_margin,
                None,
            )
            .relative()
            .occlude()
            .w(px(480.))
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation()),
            "commit-sheet",
            "Commit this chat's changes",
            Some("icons/git-commit-horizontal.svg"),
            cx.listener(|this, _, window, cx| this.answer(false, window, cx)),
            div()
                .flex()
                .flex_col()
                .gap(t.space.md)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(t.space.xs)
                        .min_w_0()
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_muted)
                        .child(format!(
                            "{files} file{} on",
                            if files == 1 { "" } else { "s" }
                        ))
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .font_family(t.font_mono.clone())
                                .text_color(t.colors.text)
                                .child(branch),
                        ),
                )
                .child(
                    div()
                        .rounded(t.radius.field)
                        .border_1()
                        .border_color(t.colors.border)
                        .bg(t.colors.canvas)
                        .px(t.space.sm)
                        .py(t.space.xs)
                        .font_family(t.font_mono.clone())
                        .text_size(t.text.body_sm)
                        .child(Textarea::new(&self.field).appearance(false)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(t.space.xs)
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_muted)
                        .child("Drafted from the chat. The first line is the subject.")
                        .child(div().flex_1())
                        .child(super::kbd(&t, "Ctrl Enter"))
                        .child("to commit"),
                ),
            vec![
                super::button::Button::ghost("commit-cancel", "Cancel")
                    .on_click(cx.listener(|this, _, window, cx| this.answer(false, window, cx)))
                    .into_any_element(),
                super::button::Button::primary("commit-ok", "Commit")
                    .with_icon("icons/git-commit-horizontal.svg")
                    .disabled(empty)
                    .on_click(cx.listener(|this, _, window, cx| this.answer(true, window, cx)))
                    .into_any_element(),
            ],
        );
        super::motion::backdrop(
            div()
                .id("commit-scrim")
                .key_context("CommitSheet")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(t.extra.scrim)
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.answer(false, window, cx)),
                )
                .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                    match ev.keystroke.key.as_str() {
                        "escape" => this.answer(false, window, cx),
                        // Before the field, which would add a line first.
                        "enter" if ev.keystroke.modifiers.secondary() => {
                            this.answer(true, window, cx)
                        }
                        _ => return,
                    }
                    cx.stop_propagation();
                }))
                .child(super::motion::alert(
                    card,
                    "commit-sheet",
                    t.colors.primary,
                    leaving,
                    &t,
                )),
            "commit-sheet",
            t.extra.scrim,
            leaving,
            &t,
        )
    }
}
