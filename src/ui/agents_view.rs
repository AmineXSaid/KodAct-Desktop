//! The side panel's Agents tab. It opens on the overview of every agent
//! (`agents_overview.rs`); clicking one opens its own page, drawn here: the
//! way back to All agents, which agent of how many (`<` `>` and the jumper
//! step between them), its state as a pill in its colour, a clock of its
//! steps, what it was asked, its answer or latest words, and an interleaved
//! chronological stream of prose and expandable tool steps. Full View
//! expands it across the session column.

use std::time::{Duration, Instant};

use gpui::{
    div, prelude::*, px, relative, AnyElement, Entity,
    FontWeight, SharedString, };

use super::icon;
use super::markdown::{self, CopyContext, Look};
use crate::state::{AgentEntry, AgentRun, AgentStep, AppState, ToolStatus};
use crate::theme::Theme;
use crate::ui::scroll_cue::{Cue as _, Ground};

/// "8s", "1m 04s", "1h 02m".
pub fn elapsed(d: Duration) -> String {
    let s = d.as_secs();
    if s < 60 {
        format!("{s}s")
    } else if s < 3600 {
        format!("{}m {:02}s", s / 60, s % 60)
    } else {
        format!("{}h {:02}m", s / 3600, (s % 3600) / 60)
    }
}

fn status_of(run: &AgentRun) -> ToolStatus {
    super::agent_roster::status(run)
}

/// The quiet Stop button used in the header and footer: the panel's one
/// ghost button, with the stop square.
fn stop_button(
    id: impl Into<gpui::ElementId>,
    label: &'static str,
) -> super::button::Button {
    super::button::Button::ghost(id, label)
        .compact()
        .with_icon("icons/square.svg")
}

/// An agent's status as an icon (the strip, the jumper, the footer).
pub fn status_icon(status: ToolStatus, t: &Theme, size: gpui::Pixels, key: String) -> AnyElement {
    run_status_icon(status, t, size, key)
}

fn run_status_icon(status: ToolStatus, t: &Theme, size: gpui::Pixels, key: String) -> AnyElement {
    match status {
        ToolStatus::Running => super::activity::heat(t, f32::from(size), key),
        ToolStatus::Failed => div()
            .size(size)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .child(div().size(px(6.)).rounded(px(3.)).bg(t.extra.danger))
            .into_any_element(),
        ToolStatus::Declined => {
            icon("icons/square.svg", size, t.colors.text_subtle).into_any_element()
        }
        ToolStatus::Interrupted => {
            icon("icons/circle-pause.svg", size, t.colors.text_subtle).into_any_element()
        }
        ToolStatus::Done => {
            icon("icons/check.svg", size, t.colors.text_muted).into_any_element()
        }
    }
}

pub struct View<'a> {
    pub runs: &'a [AgentRun],
    pub selected: Option<&'a str>,
    pub full: bool,
    pub copied: Option<SharedString>,
    pub scale: f32,
    /// One agent's own page shows, not the overview of all of them.
    pub page: bool,
    /// The chat the agents work for, and the questions they wait on.
    pub chat: Option<usize>,
    pub asks: &'a [(String, crate::state::AgentAsk)],
    /// The page's clock spans the panel's width less its margins.
    pub clock_width: gpui::Pixels,
    /// The jumper row to focus next (`AppState::agent_jumper_focus`).
    pub jumper_focus: &'a std::cell::Cell<Option<usize>>,
}

/// Group consecutive `AgentEntry::Step` indices of the same `ToolKind` when `>= 2`
/// are `Done` (and collapsed), leaving `Running`, `Failed`, `Interrupted`,
/// `Declined`, or individually opened steps standalone.
#[derive(Clone, Debug, PartialEq)]
enum InspectorItem {
    Text {
        entry_ix: usize,
    },
    TextBatch {
        entry_indices: Vec<usize>,
    },
    Step {
        step_idx: usize,
    },
    StepGroup {
        kind: crate::state::ToolKind,
        step_indices: Vec<usize>,
    },
}

fn build_inspector_items(run: &AgentRun, has_final_answer: bool) -> Vec<InspectorItem> {
    use crate::state::ToolKind;

    let is_groupable_step = |step_idx: usize| -> Option<ToolKind> {
        let s = run.steps.get(step_idx)?;
        if s.status == ToolStatus::Done && !s.open {
            Some(s.kind)
        } else {
            None
        }
    };

    let has_warning_text = |txt: &str| {
        let lower = txt.to_ascii_lowercase();
        lower.contains("error:") || lower.contains("failed") || lower.contains("warning:")
    };

    if run.entries.is_empty() {
        let mut out = Vec::new();
        let mut i = 0;
        while i < run.steps.len() {
            let Some(kind) = is_groupable_step(i) else {
                out.push(InspectorItem::Step { step_idx: i });
                i += 1;
                continue;
            };
            let mut end = i + 1;
            while end < run.steps.len() && is_groupable_step(end) == Some(kind) {
                end += 1;
            }
            if end - i >= 2 {
                out.push(InspectorItem::StepGroup {
                    kind,
                    step_indices: (i..end).collect(),
                });
            } else {
                out.push(InspectorItem::Step { step_idx: i });
            }
            i = end;
        }
        return out;
    }

    let total = run.entries.len();
    let mut out = Vec::new();
    let mut i = 0;
    while i < total {
        match &run.entries[i] {
            AgentEntry::Step(step_idx) => {
                let Some(kind) = is_groupable_step(*step_idx) else {
                    out.push(InspectorItem::Step {
                        step_idx: *step_idx,
                    });
                    i += 1;
                    continue;
                };
                let mut end = i + 1;
                while end < total {
                    if let AgentEntry::Step(next_step) = &run.entries[end] {
                        if is_groupable_step(*next_step) == Some(kind) {
                            end += 1;
                            continue;
                        }
                    }
                    break;
                }
                if end - i >= 2 {
                    let step_indices = run.entries[i..end]
                        .iter()
                        .filter_map(|e| match e {
                            AgentEntry::Step(si) => Some(*si),
                            AgentEntry::Text(_) => None,
                        })
                        .collect();
                    out.push(InspectorItem::StepGroup { kind, step_indices });
                } else {
                    out.push(InspectorItem::Step {
                        step_idx: *step_idx,
                    });
                }
                i = end;
            }
            AgentEntry::Text(txt) => {
                let is_last_entry = i + 1 == total;
                // Keep live tail text (before any final answer) or warnings expanded;
                // collapse earlier intermediate prose notes so the user doesn't scroll past noise.
                let keep_visible = has_warning_text(txt) || (is_last_entry && !has_final_answer);
                if keep_visible {
                    out.push(InspectorItem::Text { entry_ix: i });
                    i += 1;
                } else {
                    let mut batch = vec![i];
                    let mut end = i + 1;
                    while end < total {
                        if let AgentEntry::Text(next_txt) = &run.entries[end] {
                            let next_is_last = end + 1 == total;
                            if !has_warning_text(next_txt) && !(next_is_last && !has_final_answer) {
                                batch.push(end);
                                end += 1;
                                continue;
                            }
                        }
                        break;
                    }
                    out.push(InspectorItem::TextBatch {
                        entry_indices: batch,
                    });
                    i = end;
                }
            }
        }
    }
    out
}

fn kind_group_label(kind: crate::state::ToolKind, n: usize) -> String {
    use crate::state::ToolKind;
    match kind {
        ToolKind::Read => format!("Read {n} files"),
        ToolKind::Edit => format!("Edited {n} files"),
        ToolKind::Write => format!("Wrote {n} files"),
        ToolKind::Bash => format!("Ran {n} commands"),
        ToolKind::Search => format!("Searched {n} times"),
        ToolKind::Web => format!("Fetched {n} pages"),
        ToolKind::WebSearch => format!("Searched web {n} times"),
        ToolKind::Other => format!("Used {n} tools"),
    }
}

pub fn render(
    v: View,
    state: Entity<AppState>,
    open: &std::collections::HashSet<String>,
    ui_toggles: &std::collections::HashSet<String>,
    t: &Theme,
) -> AnyElement {
    let now = Instant::now();
    if v.runs.is_empty() {
        return super::art::empty_state(
            t,
            super::art::Art::Agents,
            "No agents yet",
            "Ask KodAct to split the work across sub-agents (\"use sub-agents to review each module\"). Each agent shows here as it works: what it was asked, every step it takes, and what it found.",
            None,
        )
        .into_any_element();
    }
    // The overview of every agent, until you open one.
    if !v.page {
        return super::agents_overview::render(
            super::agents_overview::View {
                runs: v.runs,
                chat: v.chat,
                asks: v.asks,
            },
            state,
            t,
        );
    }

    let active_idx = super::agent_roster::current(v.runs, v.selected);
    let run = &v.runs[active_idx];
    let status = status_of(run);
    let running = v.runs.iter().filter(|r| r.ended.is_none()).count();
    let stoppable = v
        .runs
        .iter()
        .filter(|r| r.ended.is_none() && !r.stopping)
        .count();
    let stalled = super::agent_roster::is_stalled(run, now);
    let took = run
        .ended
        .unwrap_or(now)
        .saturating_duration_since(run.started);

    // ---- 1. The way back, and which agent of how many ----
    let jumper_open = ui_toggles.contains(super::AGENT_JUMPER);
    let compact_split = !v.full && v.runs.len() > 1;
    let jumper = (v.runs.len() > 1).then(|| {
        div()
            .relative()
            .flex_none()
            .child(super::agent_jumper::button(active_idx, v.runs, jumper_open, &state, t))
            .children(
                super::motion::linger(
                    "agent-jumper",
                    jumper_open.then_some(()),
                    t.size.menu_out_ms,
                )
                .map(|((), leaving)| {
                    super::agent_jumper::popover(
                        v.runs,
                        active_idx,
                        ui_toggles,
                        compact_split,
                        if leaving { None } else { v.jumper_focus.take() },
                        leaving,
                        &state,
                        t,
                    )
                }),
            )
    });
    let step_button = |id: &'static str, path: &'static str, describe: &'static str, delta: isize| {
        let st = state.clone();
        super::button::Button::icon(id, path, describe)
            .compact()
            .on_click(move |_, _, cx| st.update(cx, |s, cx| s.cycle_agent(delta, cx)))
    };
    let back = state.clone();
    let cycler = state.clone();
    let switcher = div()
        .on_key_down(move |ev, _, cx| {
            let delta = match ev.keystroke.key.as_str() {
                "left" => -1,
                "right" => 1,
                _ => return,
            };
            cx.stop_propagation();
            cycler.update(cx, |s, cx| s.cycle_agent(delta, cx));
        })
        .flex_none()
        .h(px(40.))
        .pl(t.space.sm)
        .pr(t.space.sm)
        .border_b_1()
        .border_color(t.colors.border)
        .bg(t.extra.panel)
        .flex()
        .items_center()
        .gap(t.space.xs)
        .child(
            super::button::Button::ghost("agents-back", "All agents")
                .compact()
                .with_icon("icons/chevron-left.svg")
                .describe("Back to the overview of every agent")
                .on_click(move |_, _, cx| back.update(cx, |s, cx| s.show_agents_overview(cx))),
        )
        .child(div().flex_1())
        .children(jumper)
        .when(v.runs.len() > 1, |d| {
            d.child(step_button("agents-prev", "icons/chevron-left.svg", "Previous agent (←)", -1))
                .child(step_button("agents-next", "icons/chevron-right.svg", "Next agent (→)", 1))
        });

    // ---- 2. Focused Agent Header + At-a-Glance Summary Strip ----
    let stopper = state.clone();
    let stop_id = run.id.clone();
    let status_text = if run.waiting && run.ended.is_none() {
        super::agent_roster::WAITING_LINE.to_string()
    } else if stalled {
        format!(
            "No word from it for {}",
            elapsed(now.duration_since(run.heard))
        )
    } else {
        match status {
            ToolStatus::Running if run.stopping => "Stopping…".to_string(),
            ToolStatus::Running => format!("Running · {}", elapsed(took)),
            ToolStatus::Failed => format!("Failed · {}", elapsed(took)),
            ToolStatus::Declined => format!("Stopped · {}", elapsed(took)),
            ToolStatus::Interrupted => format!("Interrupted · {}", elapsed(took)),
            ToolStatus::Done => format!("Done in {}", elapsed(took)),
        }
    };
    let waits_on_you = run.waiting && run.ended.is_none();
    let status_color = if waits_on_you {
        t.extra.waits
    } else if stalled {
        t.colors.text_muted
    } else {
        match status {
            // Work going on is blue, as everywhere work runs.
            ToolStatus::Running => t.extra.working,
            ToolStatus::Failed => t.extra.danger,
            ToolStatus::Interrupted => t.colors.text_muted,
            ToolStatus::Declined => t.colors.text_subtle,
            ToolStatus::Done => t.extra.success,
        }
    };
    let working_now = status == ToolStatus::Running && !stalled && !waits_on_you && !run.stopping;

    let done_count = run
        .steps
        .iter()
        .filter(|s| s.status == ToolStatus::Done)
        .count();
    let fail_count = run
        .steps
        .iter()
        .filter(|s| matches!(s.status, ToolStatus::Failed | ToolStatus::Interrupted))
        .count();

    let mut touched_files: Vec<(String, String)> = Vec::new();
    for s in &run.steps {
        if matches!(
            s.kind,
            crate::state::ToolKind::Read | crate::state::ToolKind::Edit | crate::state::ToolKind::Write
        ) && !s.what.trim().is_empty()
            && !touched_files.iter().any(|(label, _)| label == &s.what)
        {
            let target = if s.detail.trim().is_empty() {
                s.what.clone()
            } else {
                s.detail.clone()
            };
            touched_files.push((s.what.clone(), target));
        }
    }

    let header_block = div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .flex()
                .items_start()
                .justify_between()
                .gap(t.space.md)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(t.text.subheading)
                        .line_height(relative(1.3))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.colors.text_strong)
                        .child(run.task.clone()),
                )
                .when(status == ToolStatus::Running && !run.stopping, |d| {
                    d.child(
                        stop_button("agent-head-stop", "Stop").on_click(move |_, _, cx| {
                            stopper.update(cx, |s, cx| s.stop_agent(&stop_id, cx));
                        }),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(t.space.sm)
                .text_size(t.text.caption)
                .text_color(t.colors.text_muted)
                // Its state as a pill in its colour, as the overview shows it.
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(t.space.xs)
                        .h(px(20.))
                        .px(t.space.sm)
                        .rounded(t.radius.pill)
                        .bg(status_color.opacity(0.13))
                        .when(working_now, |d| {
                            d.child(super::activity::heat(
                                t,
                                f32::from(t.size.icon_xs),
                                SharedString::from(format!("agent-head-heat-{}", run.id)),
                            ))
                        })
                        .when(waits_on_you, |d| {
                            d.child(icon("icons/hand.svg", t.size.icon_xs, status_color))
                        })
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(status_color)
                                .child(status_text),
                        ),
                )
                // The kind only when it says something: most are general-purpose.
                .when(!matches!(run.kind.as_str(), "" | "general-purpose" | "agent"), |d| {
                    d.child("·").child(run.kind.clone())
                })
                .when(!run.steps.is_empty(), |d| {
                    d.child("·").child(super::agent_roster::step_summary(
                        done_count,
                        fail_count,
                        run.steps.len(),
                    ))
                })
                .when(working_now, |d| {
                    d.child("·").child(format!(
                        "last step {}",
                        super::agents_overview::ago(now.saturating_duration_since(run.heard))
                    ))
                })
                .when(fail_count > 0, |d| {
                    d.child(
                        div()
                            .px(t.space.xs + px(2.))
                            .py(px(1.))
                            .rounded(t.radius.small)
                            .bg(t.extra.danger_tint)
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.extra.danger)
                            .child(format!("{fail_count} failed")),
                    )
                }),
        )
        // Its run as a clock: a tick per step, a dot where it is now.
        .when(!run.steps.is_empty(), |d| {
            let phase = super::agents_overview::Phase::of(run, now);
            d.child(
                div()
                    .pt(t.space.xs)
                    .child(super::agents_overview::clock(
                        run,
                        phase,
                        run.started,
                        took.max(std::time::Duration::from_secs(1)),
                        now,
                        v.clock_width,
                        t,
                    )),
            )
        })
        .when(!touched_files.is_empty(), |d| {
            let extra = touched_files.len().saturating_sub(3);
            let hover_bg = t.colors.hover;
            d.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(4.))
                    .children(touched_files.iter().take(3).enumerate().map(|(i, (label, target))| {
                        let st = state.clone();
                        let target = target.clone();
                        let tip = SharedString::from(format!("{target} · open file"));
                        let aria = SharedString::from(format!("Open {target}"));
                        super::button::reachable(
                            div().id(SharedString::from(format!("agent-touched-{}-{i}", run.id))),
                            t,
                        )
                        .role(gpui::accesskit::Role::Button)
                        .aria_label(aria)
                        .px(t.space.xs)
                            .py(px(1.))
                            .rounded(t.radius.small)
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover_bg))
                            .font_family(t.font_mono.clone())
                            .text_size(t.text.caption)
                            .text_color(t.colors.text_muted)
                            .tooltip(move |w, cx| {
                                gpui::component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
                            })
                            .child(label.clone())
                            .on_click(move |_, _, cx| {
                                st.update(cx, |s, cx| s.open_named_file(&target, cx))
                            })
                    }))
                    .when(extra > 0, |d| {
                        d.child(
                            div()
                                .text_size(t.text.caption)
                                .text_color(t.colors.text_subtle)
                                .child(format!("+{extra} more")),
                        )
                    }),
            )
        });

    // ---- 3. Answer First: Final Response (Prominent above Steps when Ready) ----
    let last_text_in_entries = run.entries.iter().rev().find_map(|e| match e {
        AgentEntry::Text(txt) => Some(txt.trim()),
        AgentEntry::Step(_) => None,
    });
    let norm = |s: &str| {
        s.replace('`', "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let said_trimmed = run.said.trim();
    let has_final_answer = !said_trimmed.is_empty();
    let final_matches_last_entry =
        has_final_answer && last_text_in_entries.map(norm) == Some(norm(said_trimmed));

    // A section under a hairline, as the Session tab's are; a failure too,
    // with its red mark and one plain line.
    let failed = status == ToolStatus::Failed;
    let fail_line = failed
        .then(|| super::agent_roster::failure_note(run))
        .flatten()
        // Only worth a fold when the error says more than its one line.
        .filter(|line| line.as_str() != run.said.trim());
    let fail_key = format!("agent-fail-full-{}", run.id);
    let fail_open = ui_toggles.contains(&fail_key);
    let fail_state = state.clone();
    let final_answer = has_final_answer.then(|| {
        div()
            .border_t_1()
            .border_color(t.colors.border)
            .pt(t.space.md)
            .flex()
            .flex_col()
            .gap(t.space.xs + px(2.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(t.space.xs)
                    .child(icon(
                        if status == ToolStatus::Failed {
                            "icons/triangle-alert.svg"
                        } else {
                            "icons/message-square.svg"
                        },
                        t.size.icon_xs,
                        if failed {
                            t.extra.danger
                        } else {
                            t.colors.text_subtle
                        },
                    ))
                    .child(
                        div()
                            .text_size(t.text.body_sm)
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.colors.text_strong)
                            .child(if status == ToolStatus::Running {
                                "Latest update"
                            } else if status == ToolStatus::Failed {
                                "Failure summary"
                            } else {
                                "Final response"
                            }),
                    ),
            )
            // A failure says what went wrong in one plain line; the whole
            // error waits behind "Show full error".
            .when_some(fail_line.clone(), |d, line| {
                d.child(
                    div()
                        .text_size(t.text.body_sm)
                        .text_color(t.colors.text)
                        .child(line),
                )
                .child(
                    div().flex().child(
                        super::button::Button::ghost(
                            SharedString::from(format!("agent-fail-full-{}", run.id)),
                            if fail_open {
                                "Hide full error"
                            } else {
                                "Show full error"
                            },
                        )
                        .compact()
                        .with_icon(if fail_open {
                            "icons/chevron-down.svg"
                        } else {
                            "icons/chevron-right.svg"
                        })
                        .on_click(move |_, _, cx| {
                            fail_state.update(cx, |s, cx| s.toggle_ui(fail_key.clone(), None, cx));
                        }),
                    ),
                )
            })
            .when(fail_line.is_none() || fail_open, |d| {
                d.child(
                    div()
                        .when(fail_line.is_some(), |d| {
                            d.p(t.space.sm)
                                .rounded(t.radius.compact)
                                .bg(t.extra.inset)
                                .text_color(t.colors.text_muted)
                        })
                        .child(markdown::render_as(
                            &run.said,
                            t,
                            &CopyContext {
                                state: state.clone(),
                                key: format!("agent-{}-final", run.id),
                                copied: v.copied.clone(),
                                scale: v.scale,
                                sources: Default::default(),
                                zooms: Default::default(),
                                streaming: false,
                            },
                            Look::Chat,
                        )),
                )
            })
    });

    // ---- 4. Collapsible "Message from parent agent" Card ----
    // What it was asked shows open: the page is where you read it. Folding
    // it shut is remembered by agent.
    let prompt_open = !open.contains(&run.id);
    let prompt_toggle = state.clone();
    let prompt_id = run.id.clone();
    let prompt_hover = t.colors.hover;
    let prompt_card = (!run.prompt.trim().is_empty()).then(|| {
        let header = super::button::KeyRow::new(
            SharedString::from(format!("agent-prompt-{}", run.id)),
            SharedString::from(format!(
                "What it was asked, {}",
                if prompt_open { "expanded" } else { "collapsed" }
            )),
            div()
                .flex()
                .items_center()
                .gap(t.space.sm)
                .h(t.size.card_head)
                .rounded(t.radius.compact)
                .hover(move |s| s.bg(prompt_hover))
                .child(icon(
                    "icons/message-square.svg",
                    t.size.icon_xs,
                    t.colors.text_subtle,
                ))
                .child(
                    div()
                        .flex_none()
                        .text_size(t.text.body_sm)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if prompt_open {
                            t.colors.text_strong
                        } else {
                            t.colors.text_muted
                        })
                        .child("Asked"),
                )
                .when(!prompt_open, |d| {
                    d.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(t.text.caption)
                            .text_color(t.colors.text_muted)
                            .child(one_line(&run.prompt)),
                    )
                })
                .when(prompt_open, |d| d.child(div().flex_1()))
                .child(super::button::disclosure(
                    &format!("agent-prompt-{}", run.id),
                    prompt_open,
                    t.size.icon_xs,
                    t.colors.text_subtle,
                    t,
                )),
        )
        .w_full()
        .expanded(prompt_open)
        .on_activate(move |_, cx| {
            prompt_toggle.update(cx, |s, cx| s.toggle_agent(&prompt_id, cx));
        });

        div()
            .border_t_1()
            .border_color(t.colors.border)
            .child(header)
            .children(super::motion::fold(
                &format!("agent-prompt-fold-{}", run.id),
                prompt_open,
                t,
                || {
                    Some(
                        div()
                            .pb(t.space.sm)
                            .text_size(t.text.body_sm)
                            .line_height(relative(1.5))
                            .text_color(t.colors.text)
                            .child(run.prompt.trim().to_string())
                            .into_any_element(),
                    )
                },
            ))
    });

    // ---- 5. Grouped Activity Stream (Every Failure Always Exposed) ----
    let items = build_inspector_items(run, has_final_answer);
    let mut stream_items: Vec<AnyElement> = vec![];
    for item in items {
        match item {
            InspectorItem::Text { entry_ix } => {
                // Avoid duplicating the Final Response block shown above.
                if final_matches_last_entry && entry_ix + 1 == run.entries.len() {
                    continue;
                }
                if let AgentEntry::Text(text) = &run.entries[entry_ix] {
                    let is_last = entry_ix + 1 == run.entries.len();
                    stream_items.push(
                        div()
                            .px(px(2.))
                            .child(markdown::render_revealing(
                                text,
                                t,
                                &CopyContext {
                                    state: state.clone(),
                                    key: format!("agent-{}-txt-{entry_ix}", run.id),
                                    copied: v.copied.clone(),
                                    scale: v.scale,
                                    sources: Default::default(),
                                    zooms: Default::default(),
                                    streaming: status == ToolStatus::Running && is_last,
                                },
                                Look::Aside,
                            ))
                            .into_any_element(),
                    );
                }
            }
            InspectorItem::TextBatch { entry_indices } => {
                // Filter out an entry that duplicates final_answer.
                let filtered: Vec<usize> = entry_indices
                    .into_iter()
                    .filter(|&ei| !(final_matches_last_entry && ei + 1 == run.entries.len()))
                    .collect();
                if filtered.is_empty() {
                    continue;
                }
                let first_ei = filtered[0];
                let note_key = format!("agent-notes-{}-{first_ei}", run.id);
                let notes_open = ui_toggles.contains(&note_key);
                let notes_hover = t.colors.hover;
                let note_state = state.clone();
                let note_toggle_key = note_key.clone();
                let count = filtered.len();
                let label = format!(
                    "Intermediate reasoning ({count} note{})",
                    if count == 1 { "" } else { "s" }
                );
                let note_header = super::button::KeyRow::new(
                    SharedString::from(format!("agent-notes-btn-{}-{first_ei}", run.id)),
                    SharedString::from(format!(
                        "{label}, {}",
                        if notes_open { "expanded" } else { "collapsed" }
                    )),
                    div()
                        .flex()
                        .items_center()
                        .gap(t.space.sm)
                        .min_h(px(28.))
                        .px(t.space.sm)
                        .hover(move |s| s.bg(notes_hover))
                        .child(super::button::disclosure(&note_key, notes_open, t.size.chevron, t.colors.text_subtle, t))
                        .child(icon("icons/bubble-text.svg", t.size.icon_xs, t.colors.text_subtle))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(t.text.caption)
                                .text_color(t.colors.text_muted)
                                .child(label),
                        ),
                )
                .w_full()
                .expanded(notes_open)
                .on_activate(move |_, cx| {
                    note_state.update(cx, |s, cx| s.toggle_ui(note_toggle_key.clone(), None, cx));
                });

                stream_items.push(
                    div()
                        .child(note_header)
                        .children(super::motion::fold(&format!("{note_key}-fold"), notes_open, t, || {
                            Some(
                                div()
                                    .ml(t.space.md)
                                    .border_l_1()
                                    .border_color(t.colors.border)
                                    .pl(t.space.sm + px(2.))
                                    .py(t.space.xs)
                                    .flex()
                                    .flex_col()
                                    .gap(t.space.xs)
                                    .children(filtered.iter().filter_map(|&ei| {
                                        let AgentEntry::Text(text) = &run.entries[ei] else {
                                            return None;
                                        };
                                        Some(markdown::render_as(
                                            text,
                                            t,
                                            &CopyContext {
                                                state: state.clone(),
                                                key: format!("agent-{}-note-{ei}", run.id),
                                                copied: v.copied.clone(),
                                                scale: v.scale,
                                                sources: Default::default(),
                                                zooms: Default::default(),
                                                streaming: false,
                                            },
                                            Look::Aside,
                                        ))
                                    }))
                                    .into_any_element(),
                            )
                        }))
                        .into_any_element(),
                );
            }
            InspectorItem::Step { step_idx } => {
                if let Some(step) = run.steps.get(step_idx) {
                    stream_items.push(render_step(
                        run,
                        step_idx,
                        step,
                        ui_toggles,
                        state.clone(),
                        t,
                    ));
                }
            }
            InspectorItem::StepGroup { kind, step_indices } => {
                let first_si = step_indices[0];
                let grp_key = format!("agent-grp-{}-{first_si}", run.id);
                let grp_open = ui_toggles.contains(&grp_key);
                let count = step_indices.len();
                let label = kind_group_label(kind, count);
                let total_secs: u64 = step_indices
                    .iter()
                    .filter_map(|&si| {
                        let s = run.steps.get(si)?;
                        Some(s.ended?.saturating_duration_since(s.started).as_secs())
                    })
                    .sum();
                let grp_hover = t.colors.hover;
                let grp_state = state.clone();
                let grp_toggle = grp_key.clone();
                let grp_header = super::button::KeyRow::new(
                    SharedString::from(format!("agent-grp-btn-{}-{first_si}", run.id)),
                    SharedString::from(format!(
                        "{label}, {}",
                        if grp_open { "expanded" } else { "collapsed" }
                    )),
                    div()
                        .flex()
                        .items_center()
                        .gap(t.space.sm)
                        .min_h(px(30.))
                        .px(t.space.sm)
                        .py(px(4.))
                        .hover(move |s| s.bg(grp_hover))
                        .child(super::button::disclosure(&grp_key, grp_open, t.size.chevron, t.colors.text_subtle, t))
                        .child(icon(kind.icon(), t.size.icon_xs, t.colors.text_muted))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(t.text.body_sm)
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.colors.text)
                                .child(label),
                        )
                        .when(total_secs >= 1, |d| {
                            d.child(
                                div()
                                    .flex_none()
                                    .font_features(crate::theme::Theme::tabular_nums())
                                    .text_size(t.text.caption)
                                    .text_color(t.colors.text_subtle)
                                    .child(elapsed(Duration::from_secs(total_secs))),
                            )
                        }),
                )
                .w_full()
                .expanded(grp_open)
                .on_activate(move |_, cx| {
                    grp_state.update(cx, |s, cx| s.toggle_ui(grp_toggle.clone(), None, cx));
                });

                stream_items.push(
                    div()
                        .child(grp_header)
                        .children(super::motion::fold(&format!("{grp_key}-fold"), grp_open, t, || {
                            Some(
                                div()
                                    .ml(t.space.md)
                                    .border_l_1()
                                    .border_color(t.colors.border)
                                    .pl(t.space.sm)
                                    .py(t.space.xs)
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.))
                                    .children(step_indices.iter().filter_map(|&si| {
                                        let step = run.steps.get(si)?;
                                        Some(render_step(
                                            run,
                                            si,
                                            step,
                                            ui_toggles,
                                            state.clone(),
                                            t,
                                        ))
                                    }))
                                    .into_any_element(),
                            )
                        }))
                        .into_any_element(),
                );
            }
        }
    }
    if stream_items.is_empty() && status == ToolStatus::Running {
        stream_items.push(
            div()
                .px(px(2.))
                .py(t.space.xs)
                .text_size(t.text.body_sm)
                .text_color(t.colors.text_muted)
                .child("Starting sub-agent…")
                .into_any_element(),
        );
    }

    let activity_label = if !run.steps.is_empty() {
        Some(format!(
            "Activity ({} step{})",
            run.steps.len(),
            if run.steps.len() == 1 { "" } else { "s" }
        ))
    } else {
        None
    };

    let body_content = div()
        .w_full()
        .when(v.full, |d| d.max_w(t.size.column).mx_auto())
        .flex()
        .flex_col()
        .gap(t.space.sm + px(2.))
        .px(t.space.lg)
        .pt(t.space.md + px(2.))
        .pb(t.space.xxl)
        .child(header_block)
        // What it waits on you for, answered here as on the overview.
        .children(
            v.asks
                .iter()
                .find(|(id, _)| *id == run.id)
                .filter(|_| waits_on_you)
                .map(|(_, ask)| {
                    super::agents_overview::needs_you(run, ask, v.chat, true, &state, t)
                }),
        )
        // Answer first: show Final response / Failure summary prominently before scrolling through steps.
        .children(final_answer)
        .children(prompt_card)
        .when_some(activity_label, |d, title| {
            d.child(
                div()
                    .flex()
                    .items_center()
                    .gap(t.space.tight)
                    .h(t.size.card_head)
                    .border_t_1()
                    .border_color(t.colors.border)
                    .child(icon("icons/list.svg", t.size.icon_xs, t.colors.text_subtle))
                    .child(
                        div()
                            .text_size(t.text.body_sm)
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.colors.text_strong)
                            .child(title),
                    ),
            )
        })
        .when(!stream_items.is_empty(), |d| {
            let id = run.id.clone();
            d.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .children(stream_items.into_iter().enumerate().map(|(i, item)| {
                        // Each row rises in as it arrives; a late row waits
                        // no longer than the first few.
                        super::motion::row_in_full(
                            item,
                            SharedString::from(format!("agent-{id}-row-in-{i}")),
                            rise_index(i),
                            t,
                        )
                    })),
            )
        });

    // ---- 5. Bottom Grounded Footer Bar ----
    let has_copyable = !run.said.trim().is_empty()
        || run.steps.iter().any(|s| !s.output.trim().is_empty());
    let copy_key = format!("agent-{}", run.id);
    let did_copy = v.copied.as_deref() == Some(copy_key.as_str());
    let copier = state.clone();
    let copy_id = run.id.clone();
    let stop_all_state = state;

    // The footer says only what the row above can't: how many still run.
    // The open agent's own state and time are in its header, so they aren't
    // repeated here, and with nothing to say or do the footer stays away.
    let footer_summary =
        (running > 0 && v.runs.len() > 1).then(|| super::agent_roster::Counts::of(v.runs).running_line());
    let stop_all = stoppable > 1 || (stoppable == 1 && status != ToolStatus::Running);
    let footer = (footer_summary.is_some() || has_copyable || stop_all).then(|| {
        div()
            .flex_none()
            .h(px(42.))
            .px(t.space.md)
            .border_t_1()
            .border_color(t.colors.border)
            .bg(t.extra.panel)
            .flex()
            .items_center()
            .gap(t.space.sm)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_muted)
                    .children(footer_summary),
            )
            .when(has_copyable, |d| {
                d.child(
                    super::button::Button::ghost(
                        SharedString::from(format!("agent-copy-{}", run.id)),
                        if did_copy { "Copied" } else { "Copy output" },
                    )
                    .compact()
                    .with_icon(if did_copy { "icons/check.svg" } else { "icons/copy.svg" })
                    .on_click(move |_, _, cx| {
                        copier.update(cx, |s, cx| s.copy_agent_output(&copy_id, cx));
                    }),
                )
            })
            .when(stop_all, |d| {
                let label = if stoppable > 1 { "Stop all" } else { "Stop running" };
                d.child(
                    stop_button("agent-footer-stop-all", label)
                        .describe(format!(
                            "Stop every running agent; KodAct carries on with what they found ({})",
                            super::shortcuts::keys("secondary-shift-x").join("+")
                        ))
                        .tooltip(true)
                        .on_click(move |_, _, cx| {
                            stop_all_state.update(cx, |s, cx| s.stop_agents(cx));
                        }),
                )
            })
    });

    div()
        .flex_1()
        .size_full()
        .min_h_0()
        .flex()
        .flex_col()
        .bg(t.extra.panel)
        .child(switcher)
        .child(
            div()
                .id("agents-feed-scroll")
                .flex_1()
                .min_h_0()
                .child(body_content)
                .cued(Ground::flat(t.extra.panel), t),
        )
        .children(footer)
        .into_any_element()
}

fn render_step(
    run: &AgentRun,
    step_idx: usize,
    step: &AgentStep,
    ui_toggles: &std::collections::HashSet<String>,
    state: Entity<AppState>,
    t: &Theme,
) -> AnyElement {
    use crate::state::ToolKind;

    let running = step.status == ToolStatus::Running;
    let failed = step.status == ToolStatus::Failed;
    let interrupted = step.status == ToolStatus::Interrupted;
    let is_problem = failed || interrupted;
    let has_detail = !step.detail.trim().is_empty() || !step.output.trim().is_empty();
    let fold_key = format!("agent-step-fold-{}-{step_idx}", run.id);
    let shown_open = has_detail
        && if is_problem {
            // Folded like any step: its one line says it failed, and the
            // whole error opens on a click.
            ui_toggles.contains(&fold_key)
        } else {
            step.open
        };
    let step_hover = t.colors.hover;
    let agent_id = run.id.clone();

    // A problem keeps its frame so it cannot be missed; a running step
    // shows its heat mark, and the rest sit unframed.
    let border_color = if is_problem {
        t.colors.border
    } else {
        gpui::transparent_black()
    };

    let left_icon = if running {
        super::activity::heat(
            t,
            f32::from(t.size.icon_sm),
            format!("agent-{}-step-spin-{step_idx}", run.id),
        )
    } else if failed {
        icon(step.kind.icon(), t.size.icon_sm, t.extra.danger).into_any_element()
    } else if interrupted {
        icon(
            "icons/circle-pause.svg",
            t.size.icon_sm,
            t.colors.text_subtle,
        )
        .into_any_element()
    } else {
        icon(step.kind.icon(), t.size.icon_sm, t.colors.text_muted).into_any_element()
    };

    let dur = step
        .ended
        .map(|e| e.saturating_duration_since(step.started))
        .filter(|d| d.as_secs() >= 1)
        .map(elapsed);

    let out_trimmed = step.output.trim();
    let out_lines = if out_trimmed.is_empty() {
        0
    } else {
        out_trimmed.lines().count()
    };
    let status_note = if failed {
        Some("failed".to_string())
    } else if interrupted {
        Some("stopped".to_string())
    } else if step.status == ToolStatus::Done && out_lines > 0 {
        Some(format!(
            "{out_lines} line{}",
            if out_lines == 1 { "" } else { "s" }
        ))
    } else {
        None
    };

    let mono_what = !step.described
        && matches!(
            step.kind,
            ToolKind::Read | ToolKind::Edit | ToolKind::Write | ToolKind::Search | ToolKind::Bash
        );
    let label_color = if running {
        t.colors.text_strong
    } else {
        t.colors.text
    };

    let title_row = if step.described {
        div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(t.text.body_sm)
            .font_weight(if running || is_problem {
                FontWeight::MEDIUM
            } else {
                FontWeight::NORMAL
            })
            .text_color(label_color)
            .child(step.what.clone())
    } else {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_baseline()
            .gap(t.space.xs + px(1.))
            .overflow_hidden()
            .child(
                div()
                    .flex_none()
                    .text_size(t.text.body_sm)
                    .font_weight(if running || is_problem {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if is_problem {
                        label_color
                    } else {
                        t.colors.text_muted
                    })
                    .child(step.kind.verb(step.status)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .when(mono_what, |d| d.font_family(t.font_mono.clone()))
                    .text_size(if mono_what {
                        t.text.caption + px(0.5)
                    } else {
                        t.text.body_sm
                    })
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(label_color)
                    .child(step.what.clone()),
            )
    };

    let header_inner = div()
        .flex()
        .items_center()
        .gap(t.space.sm)
        .min_h(px(30.))
        .px(t.space.sm)
        .py(px(4.))
        .when(has_detail, |d| d.hover(move |s| s.bg(step_hover)))
        .when(has_detail, |d| {
            d.child(super::button::disclosure(
                &format!("agent-{}-step-{step_idx}", run.id),
                shown_open,
                t.size.chevron,
                t.colors.text_subtle,
                t,
            ))
        })
        .child(left_icon)
        .child(title_row)
        .when_some(status_note.clone(), |d, note| {
            d.child(
                div()
                    .flex_none()
                    .text_size(t.text.caption)
                    .font_weight(if is_problem {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if failed {
                        t.extra.danger
                    } else {
                        t.colors.text_subtle
                    })
                    .child(note),
            )
        })
        .when_some(dur.clone(), |d, dt| {
            d.child(
                div()
                    .flex_none()
                    .font_features(crate::theme::Theme::tabular_nums())
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_subtle)
                    .child(dt),
            )
        });

    let aria = format!(
        "{}{}{}",
        step.label(),
        status_note
            .as_deref()
            .map(|n| format!(", {n}"))
            .unwrap_or_default(),
        if !has_detail {
            ""
        } else if shown_open {
            ", expanded"
        } else {
            ", collapsed"
        }
    );
    let mut header = super::button::KeyRow::new(
        SharedString::from(format!("agent-{}-step-{step_idx}", run.id)),
        aria,
        header_inner,
    )
    .w_full();
    if has_detail {
        let step_state = state.clone();
        let fold_toggle = fold_key.clone();
        header = header.expanded(shown_open).on_activate(move |_, cx| {
            step_state.update(cx, |s, cx| {
                if is_problem {
                    s.toggle_ui(fold_toggle.clone(), None, cx);
                } else {
                    s.toggle_agent_step(&agent_id, step_idx, cx);
                }
            });
        });
    }

    const AGENT_FOLD_LINES: usize = 10;
    let detail_block = super::motion::fold(&format!("{fold_key}-body"), shown_open && has_detail, t, || {
        Some({
        let has_det = !step.detail.trim().is_empty();
        let has_out = !step.output.trim().is_empty();
        let det_key = format!("agent-step-det-{}-{step_idx}", run.id);
        let det_expanded = ui_toggles.contains(&det_key);
        let det_trunc = super::truncate_lines(&step.detail, AGENT_FOLD_LINES);
        let shown_det = if det_trunc.truncated && !det_expanded {
            det_trunc.shown.to_string()
        } else {
            step.detail.trim().to_string()
        };

        let out_key = format!("agent-step-out-{}-{step_idx}", run.id);
        let out_expanded = ui_toggles.contains(&out_key);
        let out_trunc = super::truncate_lines(&step.output, AGENT_FOLD_LINES);
        let shown_out = if out_trunc.truncated && !out_expanded {
            out_trunc.shown.to_string()
        } else {
            step.output.trim().to_string()
        };

        div()
            .border_t_1()
            .border_color(t.colors.border)
            .bg(t.extra.inset)
            .flex()
            .flex_col()
            .when(has_det, |d| {
                let st_det = state.clone();
                let det_lbl = if det_trunc.hidden_lines > 0 {
                    format!("Show {} more lines", det_trunc.hidden_lines)
                } else {
                    "Show full command".to_string()
                };
                d.child(
                    div()
                        .px(t.space.sm + px(2.))
                        .py(t.space.xs + px(2.))
                        .font_family(t.font_mono.clone())
                        .text_size(t.text.caption)
                        .line_height(relative(1.45))
                        .text_color(t.colors.text_muted)
                        .child(shown_det),
                )
                .when(det_trunc.truncated, |d| {
                    d.child(super::message::show_more_toggle(
                        format!("agent-step-det-btn-{}-{step_idx}", run.id),
                        det_key,
                        det_lbl,
                        None,
                        det_expanded,
                        st_det,
                        t,
                    ))
                })
            })
            .when(has_out, |d| {
                let st_out = state.clone();
                let out_lbl = if out_trunc.hidden_lines > 0 {
                    format!("Show {} more lines", out_trunc.hidden_lines)
                } else {
                    "Show full output".to_string()
                };
                d.child(
                    div()
                        .when(has_det, |d| d.border_t_1().border_color(t.colors.border))
                        .px(t.space.sm + px(2.))
                        .py(t.space.sm)
                        .font_family(t.font_mono.clone())
                        .text_size(t.text.caption)
                        .line_height(relative(1.5))
                        .text_color(t.colors.text)
                        .child(shown_out),
                )
                .when(out_trunc.truncated, |d| {
                    d.child(super::message::show_more_toggle(
                        format!("agent-step-out-btn-{}-{step_idx}", run.id),
                        out_key,
                        out_lbl,
                        None,
                        out_expanded,
                        st_out,
                        t,
                    ))
                })
            })
        .into_any_element()
        })
    });

    div()
        .rounded(t.radius.card)
        .border_1()
        .border_color(border_color)
        .overflow_hidden()
        .child(header)
        .children(detail_block)
        .into_any_element()
}

/// How far into the stagger an Agents row rises: the first rows one after
/// another as the tab opens, a row that arrives later no slower than the
/// eighth.
fn rise_index(i: usize) -> usize {
    i.min(8)
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::ToolKind;

    #[test]
    fn a_late_agent_row_rises_no_slower_than_the_eighth() {
        assert_eq!(rise_index(0), 0);
        assert_eq!(rise_index(5), 5);
        assert_eq!(rise_index(40), 8);
    }

    fn mk_step(id: &str, kind: ToolKind, what: &str, status: ToolStatus) -> AgentStep {
        AgentStep {
            id: id.to_string(),
            kind,
            what: what.to_string(),
            described: false,
            detail: String::new(),
            output: String::new(),
            started: Instant::now(),
            ended: (status != ToolStatus::Running).then(Instant::now),
            status,
            open: false,
        }
    }

    fn mk_run(steps: Vec<AgentStep>, entries: Vec<AgentEntry>) -> AgentRun {
        AgentRun {
            id: "a1".to_string(),
            task: "Inspect repo".to_string(),
            kind: "Explore".to_string(),
            prompt: String::new(),
            steps,
            entries,
            said: "All good.".to_string(),
            started: Instant::now(),
            heard: Instant::now(),
            ended: Some(Instant::now()),
            failed: false,
            stopping: false,
            stopped: false,
            waiting: false,
        }
    }

    #[test]
    fn times_read_short() {
        assert_eq!(elapsed(Duration::from_secs(8)), "8s");
        assert_eq!(elapsed(Duration::from_secs(64)), "1m 04s");
        assert_eq!(elapsed(Duration::from_secs(3720)), "1h 02m");
    }

    #[test]
    fn groups_consecutive_done_steps_and_preserves_failures() {
        let steps = vec![
            mk_step("1", ToolKind::Read, "a.rs", ToolStatus::Done),
            mk_step("2", ToolKind::Read, "b.rs", ToolStatus::Done),
            mk_step("3", ToolKind::Read, "c.rs", ToolStatus::Done),
            mk_step("4", ToolKind::Bash, "cargo test", ToolStatus::Failed),
            mk_step("5", ToolKind::Read, "d.rs", ToolStatus::Done),
        ];
        let entries = vec![
            AgentEntry::Text("Checking files".into()),
            AgentEntry::Text("More checks".into()),
            AgentEntry::Step(0),
            AgentEntry::Step(1),
            AgentEntry::Step(2),
            AgentEntry::Step(3),
            AgentEntry::Step(4),
        ];
        let run = mk_run(steps, entries);
        let items = build_inspector_items(&run, true);
        assert_eq!(
            items,
            vec![
                InspectorItem::TextBatch {
                    entry_indices: vec![0, 1]
                },
                InspectorItem::StepGroup {
                    kind: ToolKind::Read,
                    step_indices: vec![0, 1, 2],
                },
                InspectorItem::Step { step_idx: 3 },
                InspectorItem::Step { step_idx: 4 },
            ]
        );
    }

    #[test]
    fn exposes_warning_notes_outside_collapsed_batches() {
        let steps = vec![mk_step("1", ToolKind::Read, "a.rs", ToolStatus::Done)];
        let entries = vec![
            AgentEntry::Text("Reading configs".into()),
            AgentEntry::Text("Error: missing token".into()),
            AgentEntry::Step(0),
        ];
        let run = mk_run(steps, entries);
        let items = build_inspector_items(&run, true);
        assert_eq!(
            items,
            vec![
                InspectorItem::TextBatch {
                    entry_indices: vec![0]
                },
                InspectorItem::Text { entry_ix: 1 },
                InspectorItem::Step { step_idx: 0 },
            ]
        );
    }

    #[test]
    fn filters_ten_or_more_agents_by_status() {
        let mut runs = Vec::new();
        for i in 0..10 {
            let mut r = mk_run(vec![], vec![]);
            r.id = format!("a{i}");
            r.task = format!("Agent {i}");
            if i < 3 {
                r.ended = None;
            } else if i == 7 || i == 9 {
                r.failed = true;
            }
            runs.push(r);
        }
        // The jumper's filter, kept in the panel's toggles, picks the list.
        use super::super::agent_jumper::filter;
        use super::super::agent_roster::listed;
        let mut toggles = std::collections::HashSet::new();
        assert_eq!(listed(&runs, filter(&toggles)).len(), 10);

        toggles.insert("agent-filter:running".into());
        assert_eq!(listed(&runs, filter(&toggles)), vec![0, 1, 2]);

        toggles.remove("agent-filter:running");
        toggles.insert("agent-filter:failed".into());
        assert_eq!(listed(&runs, filter(&toggles)), vec![7, 9]);
    }
}
