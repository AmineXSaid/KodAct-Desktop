//! The chat's `/goal`, above the box while it lasts: one slim row with what
//! KodAct works toward and where it stands (working, waiting for you,
//! paused, achieved, can't be met). The last check's words are its tooltip.
//! KodAct CLI checks the goal after each turn and starts another until it
//! holds; this strip is how you follow that loop.

use gpui::{div, prelude::*, px, AnyElement, Entity, FontWeight};

use super::button::Button;
use crate::state::{AppState, Goal, GoalStatus};
use crate::theme::{self, Theme};

pub fn render(
    t: &Theme,
    state: &Entity<AppState>,
    goal: &Goal,
    busy: bool,
    // A permission or question waits on you.
    waiting: bool,
) -> AnyElement {
    let (label, bg, fg) = match goal.status {
        GoalStatus::Working => ("Working", t.colors.primary_tint, t.colors.primary),
        GoalStatus::Paused => ("Paused", t.extra.warning_tint, t.extra.warning),
        GoalStatus::Achieved => ("Achieved", t.extra.success_tint, t.extra.success),
        GoalStatus::Failed => ("Can't be met", t.extra.danger_tint, t.extra.danger),
        GoalStatus::Cleared => return div().into_any_element(),
    };
    let live = matches!(goal.status, GoalStatus::Working | GoalStatus::Paused);
    // While a reply runs, Stop is the box's; at rest a goal can be cleared,
    // and one that is over only leaves the strip.
    let action = (!(live && busy)).then(|| {
        let state = state.clone();
        let button = if live {
            Button::ghost("goal-clear", "Clear")
        } else {
            Button::icon("goal-clear", "icons/x.svg", "Dismiss")
        };
        button
            .compact()
            .on_click(move |_, _, app| state.update(app, |s, cx| s.clear_goal(cx)))
    });
    let check = goal.reason.clone().map(|r| {
        let lead = if goal.status == GoalStatus::Paused { "" } else { "Last check: " };
        gpui::SharedString::from(format!("{lead}{r}"))
    });
    // A tab on the box's top edge (Signal): a step in from its sides, open
    // at its foot, so the goal reads as part of what you write.
    div()
        .id("goal-bar")
        .flex()
        .items_center()
        .gap(t.space.md)
        .h(px(34.))
        .w_full()
        .px(t.space.md)
        .bg(t.extra.composer_bg)
        .shadow(vec![t.top_light()])
        .border_1()
        .border_b_0()
        .border_color(t.extra.composer_edge)
        .rounded_t(t.size.composer_radius)
        .text_size(t.text.body_sm)
        .text_color(t.colors.text_muted)
        .when_some(check, |d, tip| {
            d.tooltip(move |w, cx| gpui::component::tooltip::Tooltip::new(tip.clone()).build(w, cx))
        })
        .child(
            div()
                .flex_none()
                .font_family(t.font_mono.clone())
                .text_size(t.text.caption)
                .text_color(t.colors.text_subtle)
                .child("/goal"),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.colors.text_strong)
                .child(goal.condition.clone()),
        )
        // Where it stands. With criteria: a 10×4 bar each (met in ink, being
        // checked in heat with its glow, not yet a hairline) and "2 of 3
        // met · CI run 4812". Without: in words while the chat works (no
        // mark: "working" shows on the working line and the sidebar), else
        // the state's pill.
        .child(if !goal.criteria.is_empty() {
            let (met, all) = goal.met();
            let now = goal
                .criteria
                .iter()
                .find(|c| c.state == crate::state::CritState::Checking)
                .and_then(|c| c.evidence.clone());
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(t.space.sm)
                .text_size(t.text.caption)
                .text_color(t.colors.text_muted)
                .child(div().flex().items_center().gap(px(3.)).children(goal.criteria.iter().map(|c| {
                    let bar = div().w(px(10.)).h(px(4.)).rounded(px(2.));
                    match c.state {
                        crate::state::CritState::Met => bar.bg(t.colors.text_muted),
                        crate::state::CritState::Checking => {
                            bar.bg(t.heat()).shadow(vec![t.ember_glow(6., 0., 1.)])
                        }
                        crate::state::CritState::NotYet => bar.bg(t.extra.border_strong),
                    }
                })))
                .child(match now {
                    Some(n) => format!("{met} of {all} met · {n}"),
                    None => format!("{met} of {all} met"),
                })
                .into_any_element()
        } else if goal.status == GoalStatus::Working && busy {
            let words = if waiting {
                "Waiting for you".to_string()
            } else if goal.checks > 0 {
                format!("{label} · check {}", goal.checks)
            } else {
                label.to_string()
            };
            div()
                .flex_none()
                .text_size(t.text.caption)
                .text_color(t.colors.text_muted)
                .child(words)
                .into_any_element()
        } else {
            theme::pill(t, bg, fg, label).flex_none().into_any_element()
        })
        .children(action)
        .into_any_element()
}
