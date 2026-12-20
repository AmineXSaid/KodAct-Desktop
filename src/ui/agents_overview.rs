//! The Agents tab's overview: how the chat's sub-agents are doing, at a
//! glance. A status card says how many finished and how long it has taken,
//! with a bar of one segment per agent in its status colour and, inside it,
//! whatever waits on you (Allow once / Deny). Under it, one row per agent:
//! its mark, task and time, then a small clock of its steps (a tick each) and
//! what it is doing, or what came of it. Clicking a row opens that agent's
//! own page (`agents_view.rs`). Last, the latest words the agents said.
//!
//! Colour means status and nothing else: blue working, plum waiting on you,
//! green done, red failed, amber quiet too long; stopped is ink.

use std::time::{Duration, Instant};

use gpui::{div, prelude::*, px, AnyElement, Entity, FontWeight, Hsla, SharedString};

use super::icon;
use crate::state::{AgentAsk, AgentRun, AppState, ToolStatus, Verdict};
use crate::theme::Theme;
use crate::ui::scroll_cue::{Cue as _, Ground};

/// Where an agent stands, as the overview groups and colours it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Working,
    /// Still running, but nothing heard for two minutes.
    Quiet,
    Waiting,
    Done,
    Failed,
    Stopped,
}

impl Phase {
    pub fn of(run: &AgentRun, now: Instant) -> Phase {
        match super::agent_roster::status(run) {
            ToolStatus::Running if run.waiting => Phase::Waiting,
            ToolStatus::Running if super::agent_roster::is_stalled(run, now) => Phase::Quiet,
            ToolStatus::Running => Phase::Working,
            ToolStatus::Done => Phase::Done,
            ToolStatus::Failed => Phase::Failed,
            ToolStatus::Declined | ToolStatus::Interrupted => Phase::Stopped,
        }
    }

    /// The order the bar and the counts go in: what is live first.
    fn rank(self) -> u8 {
        match self {
            Phase::Working => 0,
            Phase::Quiet => 1,
            Phase::Waiting => 2,
            Phase::Done => 3,
            Phase::Failed => 4,
            Phase::Stopped => 5,
        }
    }

    pub fn color(self, t: &Theme) -> Hsla {
        match self {
            Phase::Working => t.extra.working,
            Phase::Quiet => t.extra.warning,
            Phase::Waiting => t.extra.waits,
            Phase::Done => t.extra.success,
            Phase::Failed => t.extra.danger,
            Phase::Stopped => t.colors.text_subtle,
        }
    }

    /// The count's word: "2 working", "1 needs you".
    fn word(self) -> &'static str {
        match self {
            Phase::Working => "working",
            Phase::Quiet => "quiet",
            Phase::Waiting => "needs you",
            Phase::Done => "done",
            Phase::Failed => "failed",
            Phase::Stopped => "stopped",
        }
    }
}

/// The card's headline: "2 of 4 finished", "All 4 finished", "4 working".
pub fn headline(runs: &[AgentRun]) -> String {
    let n = runs.len();
    let ended = runs.iter().filter(|r| r.ended.is_some()).count();
    match (ended, n) {
        (_, 1) if ended == 1 => "Finished".into(),
        (_, 1) => "1 agent working".into(),
        (0, n) => format!("{n} agents working"),
        (e, n) if e == n => format!("All {n} finished"),
        (e, n) => format!("{e} of {n} finished"),
    }
}

/// The phases in the bar's order, one per agent.
pub fn bar_order(runs: &[AgentRun], now: Instant) -> Vec<Phase> {
    let mut v: Vec<Phase> = runs.iter().map(|r| Phase::of(r, now)).collect();
    v.sort_by_key(|p| p.rank());
    v
}

/// How long ago, for a freshness note: "now", "8s ago", "2m 05s ago".
pub fn ago(d: Duration) -> String {
    if d.as_secs() < 2 {
        "just now".into()
    } else {
        format!("{} ago", super::agents_view::elapsed(d))
    }
}

/// What a row's second line says about the agent, after its clock.
pub fn row_line(run: &AgentRun, phase: Phase, now: Instant) -> String {
    match phase {
        Phase::Working => match run.steps.last() {
            None => "Starting".into(),
            Some(s) => {
                let doing = s.label();
                format!("Step {} · {}", run.steps.len(), one_line(&doing))
            }
        },
        Phase::Quiet => super::agent_roster::stalled_line(run, now),
        Phase::Waiting => super::agent_roster::WAITING_LINE.into(),
        Phase::Done => match run.steps.len() {
            0 => "Answered".into(),
            1 => "Answered in 1 step".into(),
            n => format!("Answered in {n} steps"),
        },
        Phase::Failed => super::agent_roster::failure_note(run).unwrap_or_else(|| "Failed".into()),
        Phase::Stopped => "Stopped".into(),
    }
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub struct View<'a> {
    pub runs: &'a [AgentRun],
    /// The chat these agents work for (its permission cards are answered here).
    pub chat: Option<usize>,
    /// The questions agents wait on, by agent id.
    pub asks: &'a [(String, AgentAsk)],
}

pub fn render(v: View, state: Entity<AppState>, t: &Theme) -> AnyElement {
    let now = Instant::now();
    let runs = v.runs;
    let first = runs.iter().map(|r| r.started).min().unwrap_or(now);
    let live = runs.iter().any(|r| r.ended.is_none());
    let last = if live {
        now
    } else {
        runs.iter().filter_map(|r| r.ended).max().unwrap_or(now)
    };
    let span = last.saturating_duration_since(first).max(Duration::from_secs(1));
    let stoppable = runs.iter().filter(|r| r.ended.is_none() && !r.stopping).count();

    let body = div()
        .flex()
        .flex_col()
        .pb(t.space.xxl)
        .child(status_card(&v, first, last, now, &state, t))
        .child(
            div()
                .flex()
                .items_center()
                .h(px(36.))
                .mt(t.space.xs)
                .pl(t.space.lg + px(2.))
                .pr(t.space.sm)
                .child(
                    div()
                        .flex_1()
                        .text_size(t.text.caption)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.colors.text_muted)
                        .child("Agents"),
                )
                .when(stoppable > 0, |d| {
                    let st = state.clone();
                    d.child(
                        super::button::Button::ghost(
                            "agents-overview-stop-all",
                            if stoppable > 1 { "Stop all" } else { "Stop" },
                        )
                        .compact()
                        .with_icon("icons/square.svg")
                        .describe(format!(
                            "Stop every running agent; KodAct carries on with what they found ({})",
                            super::shortcuts::keys("secondary-shift-x").join("+")
                        ))
                        .tooltip(true)
                        .on_click(move |_, _, cx| st.update(cx, |s, cx| s.stop_agents(cx))),
                    )
                }),
        )
        .children(runs.iter().enumerate().map(|(i, run)| {
            super::motion::row_in_full(
                agent_row(run, i, first, span, now, &state, t),
                SharedString::from(format!("agents-overview-row-in-{i}")),
                i.min(8),
                t,
            )
        }))
        .children(latest_words(runs, now, t));

    div()
        .flex_1()
        .size_full()
        .min_h_0()
        .flex()
        .flex_col()
        .bg(t.extra.panel)
        .child(
            div()
                .id("agents-overview-scroll")
                .flex_1()
                .min_h_0()
                .child(body)
                .cued(Ground::flat(t.extra.panel), t),
        )
        .into_any_element()
}

/// The card on top: the headline and the time, the bar, the counts, and
/// what waits on you.
fn status_card(
    v: &View,
    first: Instant,
    last: Instant,
    now: Instant,
    state: &Entity<AppState>,
    t: &Theme,
) -> AnyElement {
    let runs = v.runs;
    let order = bar_order(runs, now);
    let mut counts: Vec<(Phase, usize)> = Vec::new();
    for p in &order {
        match counts.last_mut() {
            Some((q, n)) if q == p => *n += 1,
            _ => counts.push((*p, 1)),
        }
    }
    let waiting: Vec<(&AgentRun, &AgentAsk)> = runs
        .iter()
        .filter(|r| r.waiting && r.ended.is_none())
        .filter_map(|r| v.asks.iter().find(|(id, _)| *id == r.id).map(|(_, a)| (r, a)))
        .collect();
    let more = waiting.len().saturating_sub(2);
    div()
        .mx(t.space.md)
        .mt(t.space.md)
        .p(t.space.md + px(2.))
        .rounded(t.radius.card)
        .bg(t.colors.surface)
        .border_1()
        .border_color(t.colors.border)
        .flex()
        .flex_col()
        .gap(t.space.snug)
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(t.space.sm)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(t.text.body + px(1.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.colors.text_strong)
                        .child(headline(runs)),
                )
                .child(
                    div()
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_muted)
                        .child(super::agents_view::elapsed(last.saturating_duration_since(first))),
                ),
        )
        // One segment per agent, in its colour: the run's shape in one look.
        .child(
            div()
                .flex()
                .gap(px(3.))
                .children(order.iter().map(|p| {
                    div().flex_1().h(px(6.)).rounded(px(3.)).bg(p.color(t))
                })),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap_x(t.space.md + px(2.))
                .gap_y(t.space.xs)
                .children(counts.iter().map(|(p, n)| {
                    div()
                        .flex()
                        .items_center()
                        .gap(t.space.tight)
                        .text_size(t.text.caption)
                        .child(div().size(px(7.)).rounded(px(4.)).bg(p.color(t)))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.colors.text)
                                .child(n.to_string()),
                        )
                        .child(div().text_color(t.colors.text_muted).child(p.word()))
                })),
        )
        .children(
            waiting
                .iter()
                .take(2)
                .map(|(run, ask)| needs_you(run, ask, v.chat, false, state, t)),
        )
        .when(more > 0, |d| {
            d.child(
                div()
                    .text_size(t.text.caption)
                    .text_color(t.extra.waits)
                    .child(format!("{more} more wait on you: open them below")),
            )
        })
        .into_any_element()
}

/// One agent's question, answered right here (on the overview, with a way
/// to open the agent; on its own page, without).
pub fn needs_you(
    run: &AgentRun,
    ask: &AgentAsk,
    chat: Option<usize>,
    on_page: bool,
    state: &Entity<AppState>,
    t: &Theme,
) -> AnyElement {
    let answer = |verdict: Verdict| {
        let st = state.clone();
        let (msg, block) = (ask.msg, ask.block);
        move |_: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut gpui::App| {
            if let Some(chat) = chat {
                st.update(cx, |s, cx| s.answer(chat, msg, block, verdict, cx));
            }
        }
    };
    let opener = state.clone();
    let open_id = run.id.clone();
    let since = Instant::now().saturating_duration_since(run.heard);
    div()
        .mt(t.space.xs)
        .px(t.space.md)
        .py(t.space.snug)
        .rounded(t.radius.card)
        .bg(t.extra.waits_tint)
        .border_1()
        .border_color(t.extra.waits.opacity(0.35))
        .flex()
        .flex_col()
        .gap(t.space.sm)
        .child(
            div()
                .flex()
                .items_center()
                .gap(t.space.sm)
                .text_size(t.text.caption)
                .child(icon("icons/hand.svg", t.size.icon_sm, t.extra.waits))
                .child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.extra.waits)
                        .child("Needs you"),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_color(t.colors.text)
                        .child(format!("{} {}", run.task, ask.wants)),
                ),
        )
        .when_some(ask.code.clone(), |d, code| {
            d.child(
                div()
                    .ml(t.size.icon_sm + t.space.sm)
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_family(t.font_mono.clone())
                    .text_size(t.text.caption)
                    .text_color(t.colors.text)
                    .child(code),
            )
        })
        .child(
            div()
                .ml(t.size.icon_sm + t.space.sm)
                .flex()
                .items_center()
                .gap(t.space.tight)
                .child(
                    super::button::Button::accent(
                        SharedString::from(format!("agent-allow-{}", run.id)),
                        "Allow once",
                    )
                    .compact()
                    .on_click(answer(Verdict::Allowed)),
                )
                .child(
                    super::button::Button::secondary(
                        SharedString::from(format!("agent-deny-{}", run.id)),
                        "Deny",
                    )
                    .compact()
                    .on_click(answer(Verdict::Denied)),
                )
                .child(div().flex_1())
                .when(!on_page, |d| {
                    d.child(
                        super::button::Button::ghost(
                            SharedString::from(format!("agent-ask-open-{}", run.id)),
                            format!("Open · {}", super::agents_view::elapsed(since)),
                        )
                        .compact()
                        .describe(format!("Open {}", run.task))
                        .on_click(move |_, _, cx| {
                            opener.update(cx, |s, cx| s.select_agent(&open_id, cx))
                        }),
                    )
                })
                .when(on_page, |d| {
                    d.child(
                        div()
                            .text_size(t.text.caption)
                            .text_color(t.colors.text_subtle)
                            .child(format!("waiting {}", super::agents_view::elapsed(since))),
                    )
                }),
        )
        .into_any_element()
}

/// An agent's row: what it is, how long, and its clock and line.
fn agent_row(
    run: &AgentRun,
    i: usize,
    first: Instant,
    span: Duration,
    now: Instant,
    state: &Entity<AppState>,
    t: &Theme,
) -> AnyElement {
    let phase = Phase::of(run, now);
    let took = run.ended.unwrap_or(now).saturating_duration_since(run.started);
    let line = row_line(run, phase, now);
    let line_color = match phase {
        Phase::Stopped => t.colors.text_muted,
        p => p.color(t),
    };
    // Freshness: when it last did anything, so slow reads as slow.
    let fresh = matches!(phase, Phase::Working)
        .then(|| ago(now.saturating_duration_since(run.heard)));
    let st = state.clone();
    let id = run.id.clone();
    let hover = t.colors.hover;
    super::button::reachable(
        div().id(SharedString::from(format!("agents-overview-row-{i}"))),
        t,
    )
    .role(gpui::accesskit::Role::Button)
    .aria_label(SharedString::from(format!("{}, {}. Open its page", run.task, line)))
    .mx(t.space.sm)
    .px(t.space.snug)
    .py(t.space.sm)
    .rounded(t.radius.button)
    .cursor_pointer()
    .hover(move |s| s.bg(hover))
    .flex()
    .flex_col()
    .gap(t.space.tight)
    .on_click(move |_, _, cx| st.update(cx, |s, cx| s.select_agent(&id, cx)))
    .child(
        div()
            .flex()
            .items_center()
            .gap(t.space.snug)
            .child(mark(run, phase, t))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(t.text.body_sm)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.colors.text_strong)
                    .child(run.task.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_muted)
                    .child(super::agents_view::elapsed(took)),
            )
            .child(icon("icons/chevron-right.svg", t.size.icon_xs, t.colors.text_subtle)),
    )
    .child(
        div()
            .flex()
            .items_center()
            .gap(t.space.md)
            .pl(t.size.icon_sm + t.space.snug)
            .child(clock(run, phase, first, span, now, px(96.), t))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(t.space.tight)
                    .text_size(t.text.caption)
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(line_color)
                            .child(line),
                    )
                    .when_some(fresh, |d, f| {
                        d.child(
                            div()
                                .flex_none()
                                .text_color(t.colors.text_subtle)
                                .child(format!("· {f}")),
                        )
                    }),
            ),
    )
    .into_any_element()
}

/// An agent's mark in its phase: the working gyro, the hand, a tick, a dot.
fn mark(run: &AgentRun, phase: Phase, t: &Theme) -> AnyElement {
    let size = t.size.icon_sm;
    match phase {
        Phase::Working => super::activity::heat(
            t,
            f32::from(size),
            SharedString::from(format!("agents-overview-heat-{}", run.id)),
        ),
        Phase::Quiet => icon("icons/clock.svg", size, t.extra.warning).into_any_element(),
        Phase::Waiting => icon("icons/hand.svg", size, t.extra.waits).into_any_element(),
        Phase::Done => icon("icons/check.svg", size, t.extra.success).into_any_element(),
        Phase::Failed => div()
            .size(size)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .child(div().size(px(7.)).rounded(px(4.)).bg(t.extra.danger))
            .into_any_element(),
        Phase::Stopped => icon("icons/square.svg", size, t.colors.text_subtle).into_any_element(),
    }
}

/// A small clock of one agent's run on the chat's shared span: its time as
/// a line, a tick per step, a dot where it is now (or ended), in its colour.
pub fn clock(
    run: &AgentRun,
    phase: Phase,
    first: Instant,
    span: Duration,
    now: Instant,
    width: gpui::Pixels,
    t: &Theme,
) -> AnyElement {
    let w = f32::from(width);
    let x = |at: Instant| {
        let f = at.saturating_duration_since(first).as_secs_f32() / span.as_secs_f32();
        (f.clamp(0., 1.) * w).round()
    };
    let start = x(run.started);
    let end = x(run.ended.unwrap_or(now));
    let h = 12.;
    let mid = h / 2.;
    div()
        .relative()
        .flex_none()
        .w(width)
        .h(px(h))
        .child(
            div()
                .absolute()
                .left_0()
                .top(px(mid))
                .w(width)
                .h(px(1.))
                .bg(t.colors.border),
        )
        .child(
            div()
                .absolute()
                .left(px(start))
                .top(px(mid - 1.))
                .w(px((end - start).max(2.)))
                .h(px(2.))
                .rounded(px(1.))
                .bg(t.colors.text_subtle.opacity(0.45)),
        )
        .children(run.steps.iter().map(|s| {
            div()
                .absolute()
                .left(px((x(s.started) - 1.).max(0.)))
                .top(px(mid - 4.))
                .w(px(2.))
                .h(px(8.))
                .rounded(px(1.))
                .bg(t.colors.text_muted)
        }))
        .child(
            div()
                .absolute()
                .left(px((end - 3.).clamp(0., w - 6.)))
                .top(px(mid - 3.))
                .size(px(6.))
                .rounded(px(3.))
                .bg(phase.color(t)),
        )
        .into_any_element()
}

/// The latest words the agents said, newest first: what they are finding,
/// without opening each one.
fn latest_words(runs: &[AgentRun], now: Instant, t: &Theme) -> Option<AnyElement> {
    let mut said: Vec<&AgentRun> = runs.iter().filter(|r| !r.said.trim().is_empty()).collect();
    if said.is_empty() {
        return None;
    }
    said.sort_by_key(|r| std::cmp::Reverse(r.heard));
    Some(
        div()
            .mt(t.space.md)
            .mx(t.space.lg)
            .pt(t.space.md)
            .border_t_1()
            .border_color(t.colors.border)
            .flex()
            .flex_col()
            .gap(t.space.md)
            .child(
                div()
                    .text_size(t.text.caption)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.colors.text_muted)
                    .child("Latest words"),
            )
            .children(said.into_iter().take(3).map(|r| {
                let phase = Phase::of(r, now);
                let when = if r.ended.is_some() {
                    "its answer".to_string()
                } else {
                    ago(now.saturating_duration_since(r.heard))
                };
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(t.space.sm)
                            .text_size(t.text.caption)
                            .child(div().size(px(6.)).rounded(px(3.)).bg(phase.color(t)))
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(t.colors.text)
                                    .child(r.task.clone()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_color(t.colors.text_subtle)
                                    .child(format!("· {when}")),
                            ),
                    )
                    .child(
                        div()
                            .pl(px(14.))
                            .line_clamp(2)
                            .text_size(t.text.body_sm)
                            .text_color(t.colors.text_body)
                            .child(one_line(&r.said.replace('`', ""))),
                    )
            }))
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(id: &str, ended: bool, failed: bool, waiting: bool) -> AgentRun {
        let now = Instant::now();
        AgentRun {
            id: id.into(),
            kind: "general-purpose".into(),
            task: format!("Task {id}"),
            prompt: String::new(),
            started: now,
            ended: ended.then_some(now),
            heard: now,
            failed,
            steps: vec![],
            entries: vec![],
            said: String::new(),
            stopping: false,
            stopped: false,
            waiting,
        }
    }

    #[test]
    fn headline_counts_what_finished() {
        let runs = vec![run("a", true, false, false), run("b", false, false, false)];
        assert_eq!(headline(&runs), "1 of 2 finished");
        let all = vec![run("a", true, false, false), run("b", true, true, false)];
        assert_eq!(headline(&all), "All 2 finished");
        let none = vec![run("a", false, false, false), run("b", false, false, true)];
        assert_eq!(headline(&none), "2 agents working");
        assert_eq!(headline(&[run("a", false, false, false)]), "1 agent working");
    }

    #[test]
    fn bar_puts_live_work_first() {
        let now = Instant::now();
        let runs = vec![
            run("done", true, false, false),
            run("fail", true, true, false),
            run("wait", false, false, true),
            run("work", false, false, false),
        ];
        assert_eq!(
            bar_order(&runs, now),
            vec![Phase::Working, Phase::Waiting, Phase::Done, Phase::Failed]
        );
    }

    #[test]
    fn a_waiting_agent_is_never_quiet() {
        let mut r = run("w", false, false, true);
        r.heard = Instant::now() - Duration::from_secs(600);
        assert_eq!(Phase::of(&r, Instant::now()), Phase::Waiting);
        r.waiting = false;
        assert_eq!(Phase::of(&r, Instant::now()), Phase::Quiet);
    }

    #[test]
    fn rows_say_what_came_of_it() {
        let now = Instant::now();
        let r = run("d", true, false, false);
        assert_eq!(row_line(&r, Phase::Done, now), "Answered");
        let w = run("w", false, false, false);
        assert_eq!(row_line(&w, Phase::Working, now), "Starting");
    }
}
