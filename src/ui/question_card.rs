//! A question KodAct asks you (AskUserQuestion), in the chat: while it
//! waits, one line where it was asked ("Asked you about Fonts ↓"), as the
//! composer opens on it (`ask_panel.rs`); once answered, one quiet row:
//! what you chose.

use gpui::{div, prelude::*, px, AnyElement};

use super::icon;
use super::message::ItemContext;
use crate::state::{Decider, PermInfo, Verdict};
use crate::theme::Theme;

/// What a model marks its suggested option with.
const RECOMMENDED: &str = "(Recommended)";

/// The card at block `b`: waiting on you, or answered.
pub fn render(
    verdict: Verdict,
    info: &PermInfo,
    b: usize,
    cx: &ItemContext,
    t: &Theme,
) -> AnyElement {
    if verdict == Verdict::Pending {
        pending(info, b, cx, t)
    } else {
        answered(verdict, info, cx, t)
    }
}

/// An option's label without its "(Recommended)" mark, and whether it had one.
pub(super) fn recommended(label: &str) -> (&str, bool) {
    match label.trim_end().strip_suffix(RECOMMENDED) {
        Some(rest) => (rest.trim_end(), true),
        None => (label, false),
    }
}

fn pending(info: &PermInfo, _b: usize, _cx: &ItemContext, t: &Theme) -> AnyElement {
    // Answered in the composer (`ask_panel.rs`): here, one line where it was
    // asked, pointing down at it.
    let qs = &info.questions;
    let what = match qs.as_slice() {
        [q] if !q.header.is_empty() => format!("Asked you about {}", q.header),
        [_] => "Asked you a question".to_string(),
        many => format!("Asked you {} questions", many.len()),
    };
    div()
        .flex()
        .items_center()
        .gap(t.space.sm)
        .min_h(t.size.quiet_line)
        .text_size(t.text.body_sm)
        .text_color(t.extra.accent)
        // The hand, as on a call that waits on you, in the lead gutter.
        .child(super::lead_icon("icons/hand.svg", t.extra.accent, t))
        .child(what)
        .child(icon("icons/arrow-down.svg", t.size.icon_xs, t.extra.accent))
        .into_any_element()
}

/// The answered card, as quiet as a run of calls: a muted line saying so,
/// then each question and your answer under a rule.
fn answered(verdict: Verdict, info: &PermInfo, cx: &ItemContext, t: &Theme) -> AnyElement {
    let n = info.questions.len();
    let noun = if n == 1 { "question" } else { "questions" };
    let skipped = verdict == Verdict::Denied;
    let head = match (&info.by, skipped) {
        (Decider::Stopped, _) => "Not answered: the reply was stopped".to_string(),
        (_, true) => format!("Skipped {n} {noun}"),
        (_, false) => format!("Answered {n} {noun}"),
    };
    let mut meta = vec![];
    if let Some((label, _)) = &cx.place {
        meta.push(format!("on {label}"));
    }
    meta.extend(info.at.map(super::versions::ago));
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_center()
                .gap(t.space.xs + px(2.))
                .min_h(t.size.quiet_line)
                .text_size(t.text.body_sm)
                .text_color(t.colors.text_muted)
                .child(
                    super::lead_icon(
                        if skipped { "icons/minus.svg" } else { "icons/check.svg" },
                        t.colors.text_subtle,
                        t,
                    )
                    .mr(px(2.)),
                )
                .child(head)
                .when(!meta.is_empty(), |d| {
                    d.child(
                        div()
                            .text_color(t.colors.text_subtle)
                            .child(format!("· {}", meta.join(" · "))),
                    )
                }),
        )
        .when(!skipped, |d| {
            d.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .mt(px(2.))
                    .ml(t.size.icon / 2. - px(1.))
                    .pl(t.space.md)
                    .border_l_2()
                    .border_color(t.colors.border)
                    .children(info.questions.iter().map(|q| {
                        let asked = if q.header.is_empty() {
                            q.text.clone()
                        } else {
                            q.header.clone()
                        };
                        let said = q
                            .answer()
                            .map(|a| recommended(&a).0.to_string())
                            .unwrap_or_default();
                        div()
                            .flex()
                            .items_start()
                            .gap(t.space.sm)
                            .min_w_0()
                            .text_size(t.text.body_sm)
                            .child(
                                div()
                                    .flex_none()
                                    .text_color(t.colors.text_muted)
                                    .child(asked),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_color(t.colors.text_subtle)
                                    .child("→"),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_color(t.colors.text)
                                    .child(said),
                            )
                    })),
            )
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::recommended;

    #[test]
    fn the_recommended_mark_becomes_a_pill() {
        assert_eq!(recommended("Tauri v2 (Recommended)"), ("Tauri v2", true));
        assert_eq!(recommended("Leptos"), ("Leptos", false));
    }
}
