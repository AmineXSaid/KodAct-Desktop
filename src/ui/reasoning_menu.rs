//! How much the model thinks before it answers, as a section of the
//! composer's setup menu (`setup_chip.rs`). It says what asking the model found
//! (`reasoning_detect`): the levels it takes, that it always reasons at one
//! level, or that it doesn't reason. Auto and each level it takes are one
//! row of choices; "Check again" asks the model once more.

use gpui::{div, prelude::*, px, App, Entity, SharedString};

use crate::endpoints::Effort;
use crate::reasoning_detect::Reasoning;
use crate::state::AppState;
use crate::theme::Theme;

/// The level as the setup chip says it, or None before the model's
/// reasoning is known.
pub fn chip_label(s: &AppState) -> Option<SharedString> {
    Some(label(s)).filter(|l| l.as_ref() != UNKNOWN)
}

/// What the chip says now.
fn label(s: &AppState) -> SharedString {
    let Some(p) = s.active_profile() else {
        return UNKNOWN.into();
    };
    if s.reasoning_checking.contains(&p.name) {
        return "Checking…".into();
    }
    match &p.capabilities.reasoning {
        None => UNKNOWN.into(),
        Some(Reasoning::None) => "No reasoning".into(),
        Some(Reasoning::Fixed) => "Always on".into(),
        Some(Reasoning::Levels(levels)) => match s.effort.filter(|e| levels.contains(e)) {
            Some(e) => e.label().into(),
            None => "Auto".into(),
        },
    }
}

/// The placeholder the chip shows before it knows the model's reasoning.
const UNKNOWN: &str = "Reasoning";

fn note(e: Effort) -> &'static str {
    match e {
        Effort::Low => "Quick answers, little thinking",
        Effort::Medium => "A balance of speed and depth",
        Effort::High => "Thinks it through",
        Effort::Xhigh => "Long thinking for hard problems",
        Effort::Max => "As much thinking as it takes",
    }
}

/// The thinking budgets offered: the model's default, none, then a few
/// sizes (tokens).
pub const BUDGETS: [(Option<u32>, &str); 5] = [
    (None, "Auto"),
    (Some(0), "Off"),
    (Some(4_000), "4K"),
    (Some(16_000), "16K"),
    (Some(32_000), "32K"),
];

/// How long the model may think before it answers: KodAct CLI's
/// `set_max_thinking_tokens`, for every chat from its next request.
pub(super) fn thinking(t: &Theme, state: &Entity<AppState>, s: &AppState) -> gpui::AnyElement {
    let mut seg = super::button::Segmented::new("session-thinking", "Thinking budget");
    for (tokens, label) in BUDGETS {
        let st = state.clone();
        seg = seg.option(label, s.thinking_budget == tokens, move |_, _, cx| {
            st.update(cx, |s, cx| s.set_thinking_budget(tokens, cx))
        });
    }
    div()
        .flex()
        .flex_col()
        .gap(t.space.sm)
        .child(div().flex().child(seg))
        .child(
            div()
                .text_size(t.text.caption)
                .text_color(t.colors.text_muted)
                .child(match s.thinking_budget {
                    None => "The model thinks as long as it usually does.".to_string(),
                    Some(0) => "The model answers without thinking first.".to_string(),
                    Some(n) => format!(
                        "The model thinks for at most {} tokens a reply.",
                        n / 1000 * 1000
                    ),
                }),
        )
        .into_any_element()
}

/// Reasoning as a section of the composer's setup menu (`setup_chip`): a
/// "Reasoning · model" header with "Check again", what asking the model
/// found, and the levels it takes as one row of choices (Auto first).
pub fn section(t: &Theme, state: &Entity<AppState>, cx: &App) -> gpui::Div {
    let s = state.read(cx);
    let profile = s.active_profile();
    let model: SharedString = profile
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "No model".into())
        .into();
    let checking = profile.is_some_and(|p| s.reasoning_checking.contains(&p.name));
    let found = profile.and_then(|p| p.capabilities.reasoning.clone());
    let levels = found.as_ref().map(Reasoning::levels).unwrap_or_default();
    let current = s.effort.filter(|e| levels.contains(e));
    let has_levels = !levels.is_empty();
    // Said in words only when there is no choice to make.
    let summary: Option<SharedString> = if checking {
        Some("Asking the model: a few short requests…".into())
    } else if levels.is_empty() {
        Some(match &found {
            Some(r) => r.summary().into(),
            None => "Not checked yet.".into(),
        })
    } else {
        None
    };

    let hover = t.colors.hover;
    let choice = |id: SharedString, name: &'static str, tip: &'static str, picked: bool| {
        div()
            .id(id)
            .map(|d| super::button::reachable(d, t))
            .role(gpui::accesskit::Role::RadioButton)
            .aria_label(SharedString::from(name))
            .aria_selected(picked)
            .flex_1()
            .min_w_0()
            .h(t.size.hit_sm)
            .flex()
            .items_center()
            .justify_center()
            .rounded(t.radius.button)
            .text_size(t.text.caption)
            .whitespace_nowrap()
            .cursor_pointer()
            .text_color(if picked { t.colors.text_strong } else { t.colors.text_muted })
            .map(|d| if picked { crate::theme::selected(t, d) } else { d.hover(move |st| st.bg(hover)) })
            .child(name)
            .tooltip(move |window, cx| gpui::component::tooltip::Tooltip::new(tip).build(window, cx))
    };
    let mut levels_row = div().mx(px(8.)).p(px(2.)).flex().gap(px(2.)).rounded(t.radius.control).bg(t.colors.hover);
    if !levels.is_empty() {
        let st = state.clone();
        levels_row = levels_row.child(
            choice("reasoning-auto".into(), "Auto", "The model decides", current.is_none())
                .on_click(move |_, _, cx| st.update(cx, |s, cx| s.set_effort(None, cx))),
        );
        for e in levels {
            let st = state.clone();
            levels_row = levels_row.child(
                choice(SharedString::from(format!("reasoning-{}", e.cli_name())), e.label(), note(e), current == Some(e))
                    .on_click(move |_, _, cx| st.update(cx, |s, cx| s.set_effort(Some(e), cx))),
            );
        }
    }

    let st = state.clone();
    let check_again = super::button::Button::icon("reasoning-refresh", "icons/refresh-cw.svg", "Ask the model again which levels it takes")
        .compact()
        .disabled(checking)
        .on_click(move |_, _, cx| st.update(cx, |s, cx| s.detect_reasoning(cx)));

    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .pl(px(12.))
                .pr(px(6.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_subtle)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(SharedString::from(format!("Reasoning · {model}"))),
                )
                .child(check_again),
        )
        .children(summary.map(|words| {
            div().px(px(12.)).text_size(t.text.caption).text_color(t.colors.text).child(words)
        }))
        .when(has_levels, |d| d.child(levels_row))
        // How long it may think, whatever the level: the budget.
        .child(
            div()
                .px(px(12.))
                .pt(px(4.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(div().text_size(t.text.caption).text_color(t.colors.text_subtle).child("Thinking budget"))
                .child(thinking(t, state, s)),
        )
}
