//! The goal check: when a turn ends with a `/goal` set, a card in the
//! transcript reads the turn against it. "Checked against your goal" and
//! "2 of 3 met", then a 30px row per criterion: its mark (met, being
//! checked, not yet), the criterion, and on the right its evidence in the
//! data face ("7.9 ms · bench", "+121 −13", "CI run 4812" in heat while
//! it is checked). Each met criterion's check comes in 90ms after the one
//! above (280ms, out).
//!
//! KodAct CLI reports one verdict for a goal today, not its criteria: then
//! the card has one row, the goal itself, with the last check's words as
//! its evidence. Nothing is invented.

use std::time::Duration;

use gpui::{div, prelude::*, px, AnimationExt as _, AnyElement, FontWeight, SharedString};

use super::icon;
use crate::state::{CritState, Criterion, Goal, GoalStatus};
use crate::theme::Theme;

/// The rows the card shows: the goal's criteria, else the goal itself as
/// one row, its state from the goal's.
pub fn rows(goal: &Goal) -> Vec<Criterion> {
    if !goal.criteria.is_empty() {
        return goal.criteria.clone();
    }
    vec![Criterion {
        text: goal.condition.clone(),
        state: match goal.status {
            GoalStatus::Achieved => CritState::Met,
            GoalStatus::Working => CritState::Checking,
            _ => CritState::NotYet,
        },
        evidence: goal.reason.clone(),
    }]
}

/// The card for `goal`; `key` names its animations (the turn it ends).
pub fn render(goal: &Goal, key: &str, t: &Theme) -> AnyElement {
    let rows = rows(goal);
    let met = rows.iter().filter(|c| c.state == CritState::Met).count();
    let draw = super::motion::played(t.size.panel_in_ms);
    let fresh = super::motion::first_seen(&format!("goal-check-{key}"), draw + 90 * rows.len() as u64)
        .filter(|_| !super::motion::reduced_motion());
    let mut list = div().flex().flex_col();
    let mut nth_met = 0u64;
    for (i, c) in rows.iter().enumerate() {
        let mark: AnyElement = match c.state {
            CritState::Met => {
                let check = icon("icons/check.svg", t.size.icon_sm, t.colors.text_muted);
                let delay = 90 * nth_met;
                nth_met += 1;
                match fresh {
                    Some(at) => {
                        let total = delay + draw;
                        let gone = (at.elapsed().as_millis() as u64).min(total);
                        let (start, total_f, delay_f) =
                            (gone as f32 / total as f32, total as f32, delay as f32);
                        check
                            .with_animation(
                                SharedString::from(format!("goal-check-{key}-{i}")),
                                gpui::Animation::new(Duration::from_millis((total - gone).max(1))),
                                move |s, k| {
                                    let ms = (start + (1. - start) * k) * total_f;
                                    let e = super::motion::ease_out((ms - delay_f) / draw as f32);
                                    s.opacity(e)
                                },
                            )
                            .into_any_element()
                    }
                    None => check.into_any_element(),
                }
            }
            CritState::Checking => super::activity::heat(
                t,
                f32::from(t.size.icon_sm),
                SharedString::from(format!("goal-now-{key}-{i}")),
            ),
            CritState::NotYet => div()
                .size(px(12.))
                .m(px(1.))
                .rounded_full()
                .border_1()
                .border_color(t.colors.text_subtle)
                .into_any_element(),
        };
        list = list.child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .min_h(t.size.row)
                .child(div().w(t.size.icon_sm).flex_none().flex().justify_center().child(mark))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(t.size.text_ui_plus)
                        .text_color(t.colors.text_strong)
                        .child(c.text.clone()),
                )
                .children(c.evidence.clone().map(|e| {
                    div()
                        .flex_none()
                        .max_w(px(260.))
                        .truncate()
                        .font_family(t.font_mono.clone())
                        .text_size(t.size.text_meta)
                        .text_color(if c.state == CritState::Checking {
                            t.heat()
                        } else {
                            t.colors.text_subtle
                        })
                        .child(e)
                })),
        );
    }
    div()
        .rounded(t.radius.card)
        .bg(t.colors.surface)
        .border_1()
        .border_color(t.colors.border)
        .shadow(vec![t.top_light()])
        .px(t.space.lg)
        .pt(t.space.xs)
        .pb(t.space.sm)
        .child(
            div()
                .flex()
                .items_center()
                .h(px(34.))
                .text_size(t.text.caption)
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.colors.text_muted)
                .child("Checked against your goal")
                .child(div().flex_1())
                .child(
                    div()
                        .font_family(t.font_mono.clone())
                        .font_weight(FontWeight::NORMAL)
                        .text_size(t.size.text_tiny)
                        .text_color(t.colors.text_subtle)
                        .child(format!("{met} of {} met", rows.len())),
                ),
        )
        .child(list)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::rows;
    use crate::state::{CritState, Goal, GoalStatus};

    fn goal(status: GoalStatus) -> Goal {
        Goal {
            condition: "CI is green".into(),
            status,
            reason: Some("Not met yet: CI is red.".into()),
            checks: 1,
            criteria: vec![],
        }
    }

    #[test]
    fn a_goal_without_criteria_is_one_honest_row() {
        let r = rows(&goal(GoalStatus::Working));
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].text, "CI is green");
        assert_eq!(r[0].state, CritState::Checking);
        assert_eq!(r[0].evidence.as_deref(), Some("Not met yet: CI is red."));
        assert_eq!(rows(&goal(GoalStatus::Achieved))[0].state, CritState::Met);
    }
}
