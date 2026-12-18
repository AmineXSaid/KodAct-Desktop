//! The Report a problem window: what happened, in the person's words, and
//! exactly what goes with it (KodAct's version, the system, and the last
//! crash if they keep it), shown before anything leaves. Open on GitHub
//! fills in a new issue in their browser, where they read it and submit it;
//! Copy report puts the same text on the clipboard. KodAct sends nothing
//! itself (`report.rs`).

use gpui::component::input::{InputEvent, Textarea, TextareaState};
use gpui::{
    div, prelude::*, px, ClipboardItem, Context, Entity, FocusHandle, FontWeight, IntoElement,
    KeyDownEvent, Render, Subscription, Window,
};

use super::button::{Button, Switch};
use crate::state::AppState;
use crate::theme::{self, ActiveTheme};
use crate::ui::scroll_cue::{Cue as _, Ground};

pub struct ReportWindow {
    state: Entity<AppState>,
    focus: FocusHandle,
    field: Entity<TextareaState>,
    /// The last crash goes with the report; on unless they turn it off.
    with_crash: bool,
    shown: bool,
    presence: super::motion::Presence<()>,
    _subs: Vec<Subscription>,
}

impl ReportWindow {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 8)
                .placeholder("What you were doing, what you expected, and what KodAct did instead.")
        });
        // The box keeps Enter for new lines; Ctrl Enter opens the issue.
        let enter = cx.subscribe_in(&field, window, |this: &mut Self, _, ev: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { secondary: true, .. } = ev {
                this.open_on_github(window, cx);
            }
        });
        let subs = vec![enter, cx.observe_in(&state, window, |this: &mut Self, state, window, cx| {
            let open = state.read(cx).report_open;
            if open && !this.shown {
                // A fresh report each time it opens, the words first.
                this.with_crash = true;
                this.field.update(cx, |f, cx| {
                    f.set_value("", window, cx);
                    f.focus(window, cx);
                });
            }
            this.shown = open;
            cx.notify();
        })];
        Self {
            state,
            focus: cx.focus_handle(),
            field,
            with_crash: true,
            shown: false,
            presence: Default::default(),
            _subs: subs,
        }
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |s, cx| {
            s.report_open = false;
            cx.notify();
        });
        window.dispatch_action(Box::new(super::FocusComposer), cx);
    }

    /// What they wrote, and the crash if it goes.
    fn parts(&self, cx: &Context<Self>) -> (String, Option<crate::report::Crash>) {
        let what = self.field.read(cx).value().to_string();
        let crash = self
            .with_crash
            .then(|| self.state.read(cx).last_crash.clone())
            .flatten();
        (what, crash)
    }

    fn open_on_github(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (what, crash) = self.parts(cx);
        let url = crate::report::issue_url(&what, &crate::report::system_info(), crash.as_ref());
        // Anything the address had to cut is on the clipboard in full.
        cx.write_to_clipboard(ClipboardItem::new_string(crate::report::body(
            &what,
            &crate::report::system_info(),
            crash.as_ref(),
        )));
        cx.open_url(&url);
        self.close(window, cx);
        self.state.update(cx, |s, cx| {
            s.show_toast(
                "The issue is open in your browser: read it there and submit it",
                cx,
            )
        });
    }

    fn copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (what, crash) = self.parts(cx);
        let text = format!(
            "{}\n\n{}",
            crate::report::title(&what),
            crate::report::body(&what, &crate::report::system_info(), crash.as_ref())
        );
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.close(window, cx);
        self.state
            .update(cx, |s, cx| s.show_toast("Report copied", cx));
    }
}

impl Render for ReportWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let open = self.state.read(cx).report_open;
        let Some(((), leaving)) = self.presence.frame(
            open.then_some(()),
            t.size.window_out_ms,
            window,
        ) else {
            return div().into_any_element();
        };
        let crash = self.state.read(cx).last_crash.clone();
        let sent_crash = crash.as_ref().filter(|_| self.with_crash);

        // What goes with their words, as it will read in the issue.
        let mut sent = div()
            .id("report-sent")
            .flex()
            .flex_col()
            .max_h(px(160.))
            .rounded(t.radius.button)
            .bg(t.extra.inset)
            .px(t.space.md)
            .py(t.space.sm)
            .font_family(t.font_mono.clone())
            .text_size(t.text.caption)
            .text_color(t.colors.text)
            .child(crate::report::system_info());
        if let Some(c) = sent_crash {
            sent = sent.child(div().mt(t.space.sm).text_color(t.colors.text_muted).child(
                c.text.clone(),
            ));
        }

        let label = |text: &'static str| {
            div()
                .text_size(t.text.caption)
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.colors.text_muted)
                .child(text)
        };

        let body = div()
            .flex()
            .flex_col()
            .gap(t.space.md)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(t.space.xs)
                    .child(label("What happened?"))
                    .child(
                        div()
                            .rounded(t.radius.field)
                            .bg(t.colors.surface)
                            .border_1()
                            .border_color(t.extra.border_strong)
                            .p(t.space.sm)
                            .text_size(t.text.body_sm)
                            .child(Textarea::new(&self.field).appearance(false)),
                    ),
            )
            .children(crash.as_ref().map(|c| {
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(t.space.md)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(t.text.body_sm)
                                    .text_color(t.colors.text)
                                    .child("Include the last crash"),
                            )
                            .child(
                                div()
                                    .text_size(t.text.caption)
                                    .text_color(t.colors.text_muted)
                                    .child(format!("KodAct closed unexpectedly on {}", c.when())),
                            ),
                    )
                    .child(
                        Switch::new("report-with-crash", self.with_crash, "Include the last crash")
                            .on_toggle({
                                let me = cx.entity().downgrade();
                                move |on, _, cx| {
                                    let _ = me.update(cx, |this, cx| {
                                        this.with_crash = on;
                                        cx.notify();
                                    });
                                }
                            }),
                    )
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(t.space.xs)
                    .child(label("Sent with your words"))
                    .child(sent.cued(Ground { color: t.extra.inset, radius: t.radius.button, border: px(0.) }, &t)),
            )
            .child(
                div()
                    .text_size(t.text.caption)
                    .line_height(gpui::relative(1.45))
                    .text_color(t.colors.text_muted)
                    .child(if sent_crash.is_some() {
                        "KodAct sends nothing itself. Open on GitHub fills in a new issue in your browser; you read it and submit it there. Your home folder shows as ~."
                    } else {
                        "KodAct sends nothing itself. Open on GitHub fills in a new issue in your browser; you read it and submit it there."
                    }),
            );

        super::motion::backdrop(
            div()
                .id("report-scrim")
                .track_focus(&self.focus)
                .key_context("Report")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(t.extra.scrim)
                .on_action(cx.listener(|this, _: &super::StopReply, window, cx| {
                    this.close(window, cx);
                    cx.stop_propagation();
                }))
                .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                    let k = &ev.keystroke;
                    match k.key.as_str() {
                        "escape" => this.close(window, cx),
                        // Enter is a new line in the box; Ctrl Enter opens it.
                        "enter" if k.modifiers.secondary() => this.open_on_github(window, cx),
                        _ => return,
                    }
                    cx.stop_propagation();
                }))
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.close(window, cx)),
                )
                .child(super::motion::alert(
                    super::panel_chrome::window(
                        &t,
                        theme::popover(&t)
                            .id("report")
                            .relative()
                            .occlude()
                            .w(px(500.))
                            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation()
                            }),
                        "report",
                        "Report a problem",
                        Some("icons/bug.svg"),
                        cx.listener(|this, _, window, cx| this.close(window, cx)),
                        body,
                        vec![
                            Button::ghost("report-cancel", "Cancel")
                                .on_click(cx.listener(|this, _, window, cx| this.close(window, cx)))
                                .into_any_element(),
                            Button::secondary("report-copy", "Copy report")
                                .with_icon("icons/copy.svg")
                                .on_click(cx.listener(|this, _, window, cx| this.copy(window, cx)))
                                .into_any_element(),
                            Button::primary("report-open", "Open on GitHub")
                                .with_icon("icons/external-link.svg")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_on_github(window, cx)
                                }))
                                .into_any_element(),
                        ],
                    ),
                    "report",
                    t.colors.primary,
                    leaving,
                    &t,
                )),
            "report",
            t.extra.scrim,
            leaving,
            &t,
        )
    }
}
