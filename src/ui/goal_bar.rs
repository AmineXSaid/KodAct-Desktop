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
        .mx(t.space.md)
        .px(t.space.md)
        .bg(t.colors.surface)
        .shadow(vec![t.top_light()])
        .border_1()
        .border_b_0()
        .border_color(t.colors.border)
        .rounded_t(t.radius.card)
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
        // Working, while the chat works: the strike mark and the words, as
        // every live thing; waiting on you, the accent's dot; otherwise the
        // state's pill.
        .child(if goal.status == GoalStatus::Working && busy {
            let words = if waiting {
                "Waiting for you".to_string()
            } else if goal.checks > 0 {
                format!("{label} · check {}", goal.checks)
            } else {
                label.to_string()
            };
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(t.space.xs + px(2.))
                .text_size(t.text.caption)
                .text_color(if waiting { t.extra.accent } else { t.colors.text_muted })
                .child(if waiting {
                    div()
                        .size(px(7.))
                        .rounded_full()
                        .bg(t.extra.accent)
                        .into_any_element()
                } else {
                    super::activity::heat(t, f32::from(t.size.icon_xs), "goal-heat")
                })
                .child(words)
                .into_any_element()
        } else {
            theme::pill(t, bg, fg, label).flex_none().into_any_element()
        })
        .children(action)
        .into_any_element()
}
