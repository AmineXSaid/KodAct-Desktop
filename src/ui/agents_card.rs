//! Agents working side by side, as one calm card in the reply: a quiet
//! stack of marks (one per agent), "4 agents" with how they stand ("2
//! running · 1 done · 1 failed"), the time so far, and under it a thin bar
//! with one segment per agent. Folded by default, even while they run: the
//! card's last line says what is happening now, or what went wrong. It opens
//! to each agent's own row (`agent_row`), which opens it in the Agents panel.

use std::ops::Range;
use std::time::{Duration, Instant};

use gpui::{
    div, prelude::*, px, Animation, AnimationExt, AnyElement, FontWeight, Hsla, SharedString,
};

use super::agent_row::State;
use super::message::ItemContext;
use crate::state::{Block, ToolCall};
use crate::theme::Theme;

/// Marks shown in the stack before the rest fold into "+n".
const STACK_MAX: usize = 5;

/// One agent of the card: its call's block, its state and its run.
struct Agent<'a> {
    b: usize,
    state: State,
    run: Option<&'a crate::state::AgentRun>,
    call: &'a ToolCall,
}

/// The colour that stands for a state: garnet while it works, plum while it
/// waits on you, red once it failed, quiet greys otherwise.
fn tone(state: State, t: &Theme) -> Hsla {
    match state {
        State::Running => t.extra.accent,
        State::Waiting => t.extra.waits,
        State::Failed => t.extra.danger,
        State::Done => t.colors.text_muted,
        State::Stalled | State::Stopped | State::Interrupted => t.colors.text_subtle,
    }
}

/// An agent's mark: a small ring holding a dot in its state's colour. One
/// at work breathes, slowly.
pub fn ring(color: Hsla, breathes: bool, key: &str, t: &Theme) -> AnyElement {
    let dot = div().size(px(6.)).rounded(px(3.)).bg(color);
    let dot: AnyElement = if breathes && !super::motion::reduced_motion() {
        dot.with_animation(
            gpui::ElementId::Name(format!("{key}-breath").into()),
            Animation::new(Duration::from_millis(1600)).repeat(),
            |d, p| {
                let e = 0.5 - 0.5 * (p * std::f32::consts::TAU).cos();
                d.opacity(0.45 + 0.55 * e)
            },
        )
        .into_any_element()
    } else {
        dot.into_any_element()
    };
    div()
        .size(px(18.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(9.))
        .bg(t.extra.inset)
        .border_1()
        .border_color(t.colors.border)
        .child(dot)
        .into_any_element()
}

/// "2 running · 1 done · 1 failed", in the order you'd care about.
pub fn tally(states: &[State]) -> String {
    let n = |s: &[State]| states.iter().filter(|x| s.contains(x)).count();
    let parts = [
        (n(&[State::Waiting]), "waiting on you"),
        (n(&[State::Running]), "running"),
        (n(&[State::Stalled]), "quiet"),
        (n(&[State::Done]), "done"),
        (n(&[State::Failed]), "failed"),
        (n(&[State::Stopped, State::Interrupted]), "stopped"),
    ];
    let shown: Vec<String> = parts
        .iter()
        .filter(|(c, _)| *c > 0)
        .map(|(c, w)| format!("{c} {w}"))
        .collect();
    if shown.len() == 1 && n(&[State::Done]) == states.len() {
        return "All done".into();
    }
    shown.join(" · ")
}

/// The one line a folded card ends on: the newest step of an agent at work,
/// else what went wrong, else the first agent's answer.
fn now_line(agents: &[Agent]) -> Option<(String, Option<String>)> {
    let at_work = agents
        .iter()
        .filter(|a| matches!(a.state, State::Running))
        .filter_map(|a| {
            let r = a.run?;
            let step = r.steps.last()?;
            Some((r.heard, r.task.clone(), step.label()))
        })
        .max_by_key(|(heard, ..)| *heard);
    if let Some((_, task, step)) = at_work {
        return Some((step, Some(task)));
    }
    agents
        .iter()
        .find(|a| matches!(a.state, State::Failed | State::Interrupted))
        .and_then(|a| {
            let note = a
                .run
                .and_then(super::agent_roster::failure_note)
                .or_else(|| {
                    super::message::failure_line(a.call)
                        .and_then(|l| super::agent_roster::calm_note(&l))
                })?;
            Some((note, a.run.map(|r| r.task.clone())))
        })
}

pub fn render(
    blocks: &[Block],
    run: Range<usize>,
    open: bool,
    cx: &ItemContext,
    t: &Theme,
) -> AnyElement {
    let now = Instant::now();
    let agents: Vec<Agent> = run
        .clone()
        .filter_map(|b| match &blocks[b] {
            Block::Tool(c) if crate::state::is_agent_tool(&c.target) => {
                let r = super::agent_row::run_of(c, b, blocks, cx);
                Some(Agent {
                    b,
                    state: super::agent_row::state(c, r, now),
                    run: r,
                    call: c,
                })
            }
            _ => None,
        })
        .collect();
    let states: Vec<State> = agents.iter().map(|a| a.state).collect();
    let working = states
        .iter()
        .any(|s| matches!(s, State::Running | State::Waiting | State::Stalled));
    let waits = states.contains(&State::Waiting);
    let (chat, msg, start) = (cx.chat, cx.index, run.start);
    let key = format!("agents-card-{chat}-{msg}-{start}");

    // How long the agents have taken together: first start to last end.
    let began = agents.iter().filter_map(|a| a.run.map(|r| r.started)).min();
    let ended = if working {
        Some(now)
    } else {
        agents
            .iter()
            .filter_map(|a| a.run.and_then(|r| r.ended))
            .max()
    };
    let took = began
        .zip(ended)
        .map(|(b, e)| super::chat_view::elapsed(e.saturating_duration_since(b).as_secs()));

    // The stack: a small ring per agent, each holding its state's dot; the
    // ones at work breathe.
    let shown = agents.len().min(STACK_MAX);
    let stack = div()
        .flex_none()
        .min_w(px(18. + 13. * shown.saturating_sub(1) as f32))
        .flex()
        .items_center()
        .children(agents.iter().take(STACK_MAX).enumerate().map(|(k, a)| {
            div().flex_none().when(k > 0, |d| d.ml(px(-5.))).child(ring(
                tone(a.state, t),
                a.state == State::Running,
                &format!("{key}-dot-{}", a.b),
                t,
            ))
        }))
        .when(agents.len() > STACK_MAX, |d| {
            d.child(
                div()
                    .ml(px(4.))
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_subtle)
                    .font_features(Theme::tabular_nums())
                    .child(format!("+{}", agents.len() - STACK_MAX)),
            )
        });

    let n = agents.len();
    let title = if n == 1 {
        "1 agent".to_string()
    } else {
        format!("{n} agents")
    };
    let chevron =
        super::button::animated_disclosure(&format!("{key}-chev"), open, t.colors.text_subtle, t);
    let head = div()
        .w_full()
        .min_w_0()
        .flex()
        .items_center()
        .gap(t.space.sm + px(2.))
        .child(stack)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_baseline()
                .gap(t.space.sm)
                .child(
                    div()
                        .flex_none()
                        .text_size(t.text.body_sm)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.colors.text_strong)
                        .child(title.clone()),
                )
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(t.text.caption)
                        .font_features(Theme::tabular_nums())
                        .text_color(if waits {
                            t.extra.waits
                        } else {
                            t.colors.text_subtle
                        })
                        .child(tally(&states)),
                ),
        )
        .children(took.map(|el| {
            div()
                .flex_none()
                .font_family(t.font_mono.clone())
                .font_features(Theme::tabular_nums())
                .text_size(t.size.text_meta)
                .text_color(t.colors.text_subtle)
                .child(el)
        }))
        .child(
            div()
                .w(t.size.chevron)
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(chevron),
        );

    // One segment per agent, in its state's colour, as thin as a hairline.
    let bar = div()
        .w_full()
        .flex()
        .gap(px(3.))
        .children(agents.iter().map(|a| {
            let c = tone(a.state, t);
            let seg = div().flex_1().h(px(2.)).rounded(px(1.)).bg(match a.state {
                State::Done => t.colors.text_subtle.opacity(0.55),
                State::Failed => c.opacity(0.6),
                State::Stopped | State::Interrupted | State::Stalled => t.extra.border_strong,
                _ => c,
            });
            if a.state == State::Running && !super::motion::reduced_motion() {
                seg.with_animation(
                    gpui::ElementId::Name(format!("{key}-seg-{}", a.b).into()),
                    Animation::new(Duration::from_millis(1600)).repeat(),
                    |d, p| {
                        let e = 0.5 - 0.5 * (p * std::f32::consts::TAU).cos();
                        d.opacity(0.5 + 0.5 * e)
                    },
                )
                .into_any_element()
            } else {
                seg.into_any_element()
            }
        }));

    // Folded, the card ends on what is happening now.
    let line = (!open)
        .then(|| now_line(&agents))
        .flatten()
        .map(|(what, who)| {
            div()
                .w_full()
                .min_w_0()
                .flex()
                .items_center()
                .gap(t.space.xs + px(2.))
                .text_size(t.text.caption)
                .children(who.map(|w| {
                    div()
                        .flex_none()
                        .max_w(px(220.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_color(t.colors.text_muted)
                        .child(w)
                }))
                .child(
                    div()
                        .flex_none()
                        .text_color(t.colors.text_subtle)
                        .child("·"),
                )
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_color(t.colors.text_subtle)
                        .child(what),
                )
        });

    let state = cx.state.clone();
    let summary = div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(t.space.sm)
        .px(t.space.md)
        .pt(t.space.sm + px(2.))
        .pb(t.space.sm + px(2.))
        .child(head)
        .child(bar)
        .children(line);
    let header = super::button::KeyRow::new(
        SharedString::from(key.clone()),
        SharedString::from(format!(
            "{title}, {}, {}",
            tally(&states),
            if open { "expanded" } else { "collapsed" }
        )),
        div()
            .w_full()
            .rounded(t.radius.card)
            .hover(|s| s.bg(t.colors.hover.opacity(0.5)))
            .child(summary),
    )
    .radius(t.radius.card)
    .w_full()
    .expanded(open)
    .on_activate(move |_, app| {
        state.update(app, |s, cx| s.toggle_group(chat, msg, start, cx));
    });

    // Open: each agent's own row, under a hairline.
    let body = open.then(|| {
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(2.))
            .p(t.space.xs)
            .border_t_1()
            .border_color(t.colors.border)
            .children(agents.iter().enumerate().map(|(k, a)| {
                let row = super::agent_row::render(a.call, a.b, blocks, cx, t);
                super::work_group::wrap_row_appear(&format!("{key}-row-{}", a.b), k, row, t)
            }))
    });

    div()
        .id(SharedString::from(format!("{key}-box")))
        .w_full()
        .my(t.space.xs)
        .flex()
        .flex_col()
        .rounded(t.radius.card)
        .bg(t.colors.surface)
        .border_1()
        .border_color(t.colors.border)
        .overflow_hidden()
        .child(header)
        .children(body)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tally_says_how_the_agents_stand() {
        use State::*;
        assert_eq!(
            tally(&[Running, Running, Done, Failed]),
            "2 running · 1 done · 1 failed"
        );
        assert_eq!(tally(&[Done, Done, Done]), "All done");
        assert_eq!(tally(&[Waiting, Running]), "1 waiting on you · 1 running");
        assert_eq!(tally(&[Stopped, Interrupted, Done]), "1 done · 2 stopped");
    }
}
