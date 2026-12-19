//! A sub-agent in the transcript, as one row: its status mark, its full
//! title (never cut: it wraps when the chat is narrow), its kind as a chip and "Inspect ›" on
//! the right; under it how it went ("Failed · 1 step · 10s",
//! `agent_roster::status_line`), and for a failed, stopped or stalled agent
//! what went wrong as one quiet line (`agent_roster::failure_note`), with
//! no tinted ground: the whole text is in the Agents panel. Pressing it (or
//! Enter / Space) opens that agent in the Agents panel.

use gpui::{div, prelude::*, px, relative, AnyElement, FontWeight, SharedString};

use super::icon;
use super::message::ItemContext;
use crate::state::{Block, ToolCall, ToolStatus};
use crate::theme::Theme;

/// The row: status mark,
/// task title, optional kind badge, single concise status/step readout, optional
/// inline Stop button, and Inspect action. Failures & warnings render a compact
/// error strip directly below so failures are never hidden.
/// The narrowest the title gets before the row's other parts wrap below it.
const TITLE_MIN: f32 = 140.;

/// The panel's run for the agent call at `b`: the reply's nth agent call is
/// the chat's nth run, or failing that the run with the call's task.
pub fn run_of<'a>(
    call: &ToolCall,
    b: usize,
    blocks: &[Block],
    cx: &'a ItemContext,
) -> Option<&'a crate::state::AgentRun> {
    let nth = cx.agent_offset
        + blocks[..b]
            .iter()
            .filter(|blk| matches!(blk, Block::Tool(tc) if crate::state::is_agent_tool(&tc.target)))
            .count();
    let task = call.note.as_deref().unwrap_or("Sub-agent task");
    cx.agents
        .get(nth)
        .or_else(|| cx.agents.iter().find(|r| r.task == task))
}

/// Where an agent stands, as its card and row show it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Waiting,
    Running,
    Stalled,
    Done,
    Failed,
    Stopped,
    Interrupted,
}

/// Where the agent call `call` (with its run, if known) stands now.
pub fn state(
    call: &ToolCall,
    run: Option<&crate::state::AgentRun>,
    now: std::time::Instant,
) -> State {
    let running = run.is_some_and(|r| r.ended.is_none()) || call.status == ToolStatus::Running;
    let stopped = run.is_some_and(|r| r.stopped)
        || call.status == ToolStatus::Declined
        || call.output.starts_with(crate::state::AGENT_STOPPED);
    if stopped {
        State::Stopped
    } else if call.status == ToolStatus::Interrupted {
        State::Interrupted
    } else if run.is_some_and(|r| r.failed) || call.status == ToolStatus::Failed {
        State::Failed
    } else if running && run.is_some_and(|r| r.waiting) {
        State::Waiting
    } else if running
        && call.status == ToolStatus::Running
        && run.is_some_and(|r| super::agent_roster::is_stalled(r, now))
    {
        State::Stalled
    } else if running {
        State::Running
    } else {
        State::Done
    }
}

pub fn render(
    call: &ToolCall,
    b: usize,
    blocks: &[Block],
    cx: &ItemContext,
    t: &Theme,
) -> AnyElement {
    let fallback_task = call.note.clone().unwrap_or_else(|| "Sub-agent task".into());
    let run = run_of(call, b, blocks, cx);

    let key = format!("{}-{}-{b}", cx.chat, cx.index);
    let title: String = run
        .map(|r| r.task.clone())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback_task.to_string());
    let kind = run.map(|r| r.kind.clone()).filter(|s| !s.is_empty());

    let running = run.is_some_and(|r| r.ended.is_none()) || call.status == ToolStatus::Running;
    let stopping = run.is_some_and(|r| r.stopping);
    let stopped = run.is_some_and(|r| r.stopped)
        || call.status == ToolStatus::Declined
        || call.output.starts_with(crate::state::AGENT_STOPPED);
    let interrupted = !stopped && call.status == ToolStatus::Interrupted;
    let failed =
        !stopped && !interrupted && (run.is_some_and(|r| r.failed) || call.status == ToolStatus::Failed);
    let inspected = run.is_some_and(|r| cx.inspected_agent.as_deref() == Some(r.id.as_str()));

    let now = std::time::Instant::now();
    let stalled = run.is_some_and(|r| {
        call.status == ToolStatus::Running && super::agent_roster::is_stalled(r, now)
    });
    let elapsed_str = run.map(|r| {
        let secs = r
            .ended
            .unwrap_or(now)
            .saturating_duration_since(r.started)
            .as_secs();
        super::chat_view::elapsed(secs)
    });
    let took = run.map(|r| r.ended.unwrap_or(now).saturating_duration_since(r.started));
    let step_count = run.map_or(0, |r| r.steps.len());
    let live_step = if running && !stopping && !stalled {
        run.and_then(|r| r.steps.last().map(|s| s.label()))
    } else {
        None
    };

    // Quiet marks for an agent gone quiet or cut short: the time it has
    // waited says the rest, without an alarm colour.
    let mark: AnyElement = if stalled {
        icon("icons/clock.svg", t.size.icon_sm, t.colors.text_subtle).into_any_element()
    } else if running {
        super::agents_card::ring(
            if run.is_some_and(|r| r.waiting) {
                t.extra.waits
            } else {
                t.extra.accent
            },
            !run.is_some_and(|r| r.waiting),
            &format!("agent-turn-{key}"),
            t,
        )
    } else if stopped {
        icon("icons/square.svg", t.size.icon_sm, t.colors.text_subtle).into_any_element()
    } else if interrupted {
        icon(
            "icons/circle-pause.svg",
            t.size.icon_sm,
            t.colors.text_subtle,
        )
        .into_any_element()
    } else if failed {
        super::agents_card::ring(t.extra.danger, false, &format!("agent-turn-{key}"), t)
    } else {
        icon("icons/check.svg", t.size.icon_sm, t.colors.text_muted).into_any_element()
    };

    let waits_on_you = running && run.is_some_and(|r| r.waiting);
    let status_summary = if waits_on_you {
        super::agent_roster::WAITING_LINE.to_string()
    } else if stalled {
        run.map_or_else(String::new, |r| super::agent_roster::stalled_line(r, now))
    } else if stopped || interrupted || failed {
        // As the Agents panel words it (`agent_roster`): "Failed · 1 step ·
        // 10s", just "Failed" with no steps.
        let st = if stopped {
            ToolStatus::Declined
        } else if interrupted {
            ToolStatus::Interrupted
        } else {
            ToolStatus::Failed
        };
        super::agent_roster::status_line(st, step_count, took)
    } else if running {
        let verb = if stopping { "Stopping" } else { "Running" };
        match (live_step.as_deref(), elapsed_str) {
            (Some(st), Some(el)) => format!("{st} · {el}"),
            (Some(st), None) => st.to_string(),
            (None, Some(el)) => format!("{verb} · {el}"),
            (None, None) => verb.to_string(),
        }
    } else {
        match (step_count, elapsed_str) {
            (0, Some(el)) => format!("Done · {el}"),
            (0, None) => "Done".to_string(),
            (n, Some(el)) => format!("{n} step{} · {el}", if n == 1 { "" } else { "s" }),
            (n, None) => format!("{n} step{}", if n == 1 { "" } else { "s" }),
        }
    };

    // Never hide a sub-agent failure or warning behind collapse.
    let problem_note: Option<String> = if failed || interrupted || stalled {
        let from_step = run.and_then(super::agent_roster::failure_note);
        from_step.or_else(|| {
            super::message::failure_line(call).and_then(|l| super::agent_roster::calm_note(&l))
        })
    } else {
        None
    };

    let hover_bg = t.colors.hover;
    let opener = cx.state.clone();
    let (chat, msg) = (cx.chat, cx.index);
    let stop_id = run.map(|r| r.id.clone());
    let stopper = cx.state.clone();
    let stopper_key = cx.state.clone();

    let row_inner = div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(2.))
        .px(t.space.sm)
        .py(t.space.xs + px(2.))
        // Rows hold, so a card's corners: a pill's would eat the text.
        .rounded(t.radius.card)
        .when(inspected, |d| d.bg(t.colors.hover))
        .hover(move |s| s.bg(hover_bg))
        .child(
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(t.space.xs + px(2.))
                .min_h(t.size.quiet_line)
                .child(super::lead(mark, t))
                // The whole title, always: it wraps when the chat is narrow
                // rather than being cut. It keeps room for a few words: in
                // a narrow chat the kind, Stop and Inspect move to the next
                // line instead of squeezing it to a letter a line.
                .child(
                    div()
                        .flex_1()
                        .min_w(px(TITLE_MIN))
                        .text_size(t.text.body_sm)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.colors.text_strong)
                        .child(title.clone()),
                )
                .when_some(kind, |d, k| {
                    d.child(
                        div()
                            .flex_none()
                            .text_size(t.text.caption)
                            .text_color(t.colors.text_subtle)
                            .child(k),
                    )
                })
                .when_some(
                    stop_id.filter(|_| running && !stopping),
                    |d, id| {
                        let btn_hover = t.colors.hover;
                        let id_key = id.clone();
                        d.child(
                            div()
                                .id(SharedString::from(format!("agent-row-stop-{key}")))
                                .role(gpui::accesskit::Role::Button)
                                .aria_label(SharedString::from(format!("Stop agent {title}")))
                                .tab_index(0)
                                .flex_none()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .px(t.space.xs + px(2.))
                                .h(px(20.))
                                .rounded(t.radius.compact)
                                .text_size(t.text.caption)
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.colors.text_subtle)
                                .cursor_pointer()
                                .map(crate::ui::button::press)
                                .hover(move |s| s.bg(btn_hover))
                                .child(icon(
                                    "icons/square.svg",
                                    t.size.icon_xs,
                                    t.colors.text_subtle,
                                ))
                                .child("Stop")
                                .on_click(move |_, _, app| {
                                    app.stop_propagation();
                                    stopper.update(app, |s, cx| s.stop_agent(&id, cx));
                                })
                                .on_key_down(move |ev, _, app| {
                                    if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                                        app.stop_propagation();
                                        stopper_key.update(app, |s, cx| s.stop_agent(&id_key, cx));
                                    }
                                }),
                        )
                    },
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .text_size(t.text.caption)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if inspected {
                            t.colors.text_strong
                        } else {
                            t.colors.text_subtle
                        })
                        .child(if inspected { "Inspecting" } else { "Inspect" })
                        .child(icon(
                            "icons/chevron-right.svg",
                            t.size.icon_xs,
                            if inspected {
                                t.colors.text_strong
                            } else {
                                t.colors.text_subtle
                            },
                        )),
                ),
        )
        // Under the title, aligned with it: how it went, then what went wrong.
        .child(
            div()
                .pl(t.size.icon_xs + t.space.xs + px(2.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(t.text.caption)
                .text_color(if waits_on_you {
                    t.extra.waits
                } else if running && !stalled {
                    t.colors.text_muted
                } else {
                    t.colors.text_subtle
                })
                .child(status_summary.clone()),
        )
        .when_some(problem_note, |d, note| {
            d.child(
                // One plain line; the whole of it is in the Agents panel.
                div()
                    .pl(t.size.icon_xs + t.space.xs + px(2.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(t.text.caption)
                    .line_height(relative(1.4))
                    .text_color(t.colors.text_subtle)
                    .child(note),
            )
        });

    super::button::KeyRow::new(
        SharedString::from(format!("tool-{key}")),
        SharedString::from(format!(
            "Agent: {title}, {status_summary}. Press to inspect in Agents panel"
        )),
        row_inner,
    )
    // The focus ring follows the row's own 4px corners.
    .radius(t.radius.card)
    .w_full()
    .on_activate(move |_, app| {
        opener.update(app, |s, cx| s.open_agent_for_block(chat, msg, b, cx));
    })
    .into_any_element()
}
