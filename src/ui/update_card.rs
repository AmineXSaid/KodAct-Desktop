//! The update card: a small card in the bottom-right corner, above the
//! status bar, for the three moments of an update (`update.rs`):
//!
//! - ready: the new version and what changed, Restart now (the one filled
//!   button) or Later; it also installs when you quit, and says so;
//! - updated: the first launch on the new version says so, once;
//! - failed: the setup couldn't install; you're still on this version, and
//!   it tries again later.
//!
//! The workspace stacks it with the crash card (`crash_card.rs`) in that
//! corner. It never takes focus or covers the chat's middle: it rises once, and
//! Later (or ×) puts it away. A ready update stays one click away in the
//! status bar, which brings the card back.

use gpui::{div, prelude::*, px, AnyElement, App, Entity, FontWeight, Hsla, SharedString};

use super::button::Button;
use super::icon;
use crate::state::AppState;
use crate::theme::Theme;
use crate::update::{News, Status};

/// What the card says this frame.
#[derive(Clone)]
enum Says {
    Ready { version: String, notes: String, working: usize },
    Updated { version: String, notes: String },
    Failed(String),
}

fn says(s: &AppState) -> Option<Says> {
    match &s.update_news {
        Some(News::Updated { version, notes }) => {
            return Some(Says::Updated { version: version.clone(), notes: notes.clone() })
        }
        Some(News::Failed(why)) => return Some(Says::Failed(why.clone())),
        None => {}
    }
    match &s.update {
        Status::Ready { release, .. } if s.update_card => Some(Says::Ready {
            version: release.version.clone(),
            notes: release.notes.trim().to_string(),
            working: s.working_chats(),
        }),
        _ => None,
    }
}

pub fn render(t: &Theme, state: &Entity<AppState>, cx: &App) -> Option<AnyElement> {
    // Put away, it drops and fades instead of vanishing.
    let (says, leaving) =
        super::motion::linger("update-card", says(state.read(cx)), t.size.window_out_ms)?;
    let (path, tint, wash) = match &says {
        Says::Ready { .. } => ("icons/refresh-cw.svg", t.colors.primary, t.colors.primary_tint),
        Says::Updated { .. } => ("icons/check.svg", t.extra.success, t.extra.success_tint),
        Says::Failed(_) => ("icons/triangle-alert.svg", t.extra.warning, t.extra.warning_tint),
    };
    let title: SharedString = match &says {
        Says::Ready { version, .. } => format!("KodAct {version} is ready").into(),
        Says::Updated { version, .. } => format!("Updated to KodAct {version}").into(),
        Says::Failed(_) => "The update didn't install".into(),
    };
    let key = match &says {
        Says::Ready { version, .. } => format!("ready-{version}"),
        Says::Updated { version, .. } => format!("updated-{version}"),
        Says::Failed(_) => "failed".into(),
    };

    // Put away: Later for a ready one (it stays in the status bar), Got it
    // or Dismiss for news, which is said once.
    let close = {
        let st = state.clone();
        move |_: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut App| {
            st.update(cx, |s, cx| {
                if s.update_news.take().is_none() {
                    s.update_card = false;
                }
                cx.notify();
            })
        }
    };

    let notes = match &says {
        Says::Ready { notes, .. } | Says::Updated { notes, .. } if !notes.is_empty() => {
            Some(notes.clone())
        }
        _ => None,
    };
    let body: Option<String> = match &says {
        Says::Ready { notes, .. } if notes.is_empty() => {
            Some("Downloaded and checked. Restart to finish.".into())
        }
        Says::Failed(why) => Some(format!(
            "{}. KodAct will try again later.",
            capital(why.trim_end_matches('.'))
        )),
        _ => None,
    };

    let actions = match &says {
        Says::Ready { working, .. } => {
            let working = *working;
            div()
                .flex()
                .flex_col()
                .gap(t.space.sm)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(t.space.sm)
                        .child(
                            Button::primary("update-restart", "Restart now")
                                .on_click(|_, window, cx| {
                                    window.dispatch_action(Box::new(super::RestartToUpdate), cx)
                                }),
                        )
                        .child(Button::ghost("update-later", "Later").on_click(close.clone())),
                )
                .child(
                    div()
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_subtle)
                        .child(if working > 0 {
                            format!(
                                "{working} {} finished: restarting stops {}. Or quit when you're done; it installs then.",
                                if working == 1 { "chat hasn't" } else { "chats haven't" },
                                if working == 1 { "its reply" } else { "their replies" },
                            )
                        } else {
                            "Or keep working: it installs when you quit KodAct.".into()
                        }),
                )
                .into_any_element()
        }
        Says::Updated { .. } => div()
            .flex()
            .child(Button::secondary("update-got-it", "Got it").on_click(close.clone()))
            .into_any_element(),
        Says::Failed(_) => div()
            .flex()
            .items_center()
            .gap(t.space.sm)
            .child(
                Button::secondary("update-retry", "Try again").on_click({
                    let st = state.clone();
                    move |_, _, cx| {
                        st.update(cx, |s, cx| {
                            s.update_news = None;
                            s.check_for_update(true, cx);
                        })
                    }
                }),
            )
            .child(Button::ghost("update-dismiss", "Dismiss").on_click(close.clone()))
            .into_any_element(),
    };

    let card = super::super::theme::popover(t)
        .id(SharedString::from(format!("update-card-{key}")))
        .when(!leaving, |c| c.occlude())
        .w(px(360.))
        .p(t.space.lg)
        .flex()
        .flex_col()
        .gap(t.space.md)
        // Head: the mark of what happened, the title, and ×.
        .child(
            div()
                .flex()
                .items_start()
                .gap(t.space.md)
                .child(mark(path, tint, wash, t))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(t.text.body)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.colors.text_strong)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(t.text.caption)
                                .text_color(t.colors.text_muted)
                                .child(match &says {
                                    Says::Ready { .. } => format!(
                                        "You have {}. Downloaded and checked.",
                                        crate::update::CURRENT
                                    ),
                                    Says::Updated { .. } => "Your chats are as you left them.".into(),
                                    Says::Failed(_) => format!(
                                        "You're still on KodAct {}.",
                                        crate::update::CURRENT
                                    ),
                                }),
                        ),
                )
                .child(
                    Button::icon("update-close", "icons/x.svg", "Close")
                        .compact()
                        .on_click(close.clone()),
                ),
        )
        .child(
            // Under the title, not the mark: one column to read down.
            div()
                .pl(t.size.control + t.space.md)
                .flex()
                .flex_col()
                .gap(t.space.md)
        // What changed, as the release says it.
        .children(notes.map(|n| {
            div()
                .flex()
                .flex_col()
                .gap(t.space.xs)
                .pl(t.space.md)
                .border_l_2()
                .border_color(t.colors.border)
                .child(
                    div()
                        .text_size(t.text.caption)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.colors.text_muted)
                        .child("What's new"),
                )
                .child(
                    div()
                        .text_size(t.text.body_sm)
                        .line_height(gpui::relative(1.5))
                        .text_color(t.colors.text)
                        .child(n),
                )
        }))
        .children(body.map(|b| {
            div()
                .text_size(t.text.body_sm)
                .line_height(gpui::relative(1.5))
                .text_color(t.colors.text)
                .child(b)
        }))
        .child(actions),
        );

    Some(super::motion::notice(card, &format!("update-card-in-{key}"), leaving, t))
}

/// The card's mark: its glyph on a wash of its colour, a control's corners.
pub(super) fn mark(path: &'static str, tint: Hsla, wash: Hsla, t: &Theme) -> impl IntoElement {
    div()
        .flex_none()
        .size(t.size.control)
        .rounded(t.radius.button)
        .bg(wash)
        .flex()
        .items_center()
        .justify_center()
        .child(icon(path, t.size.icon, tint))
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}
