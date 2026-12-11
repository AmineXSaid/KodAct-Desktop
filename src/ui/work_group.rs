//! A run of tool calls as one line, as Claude Desktop shows its work: the
//! calls in a row (and the thinking between them) fold into a summary,
//! "Edited 6 files, ran 2 commands", with the change's size and any
//! failures; while it runs, the step in progress. It opens to the steps, a
//! quiet line each, and each step opens to its change or output. Text KodAct
//! writes to you ends a run, and anything waiting on you stands alone.

use std::ops::Range;

use gpui::{div, prelude::*, px, relative, AnyElement, SharedString};

use super::icon;
use super::message::{self, ItemContext};
use crate::state::{Block, DiffKind, ToolCall, ToolKind, ToolStatus};
use crate::theme::Theme;

/// How many calls a run needs to fold into one line.
const MIN_CALLS: usize = 2;

/// What block `b` is to a run.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    /// A step of the run: a call, or finished thinking.
    Step,
    /// Shown elsewhere, or not at all: a call's allowed answer (shown under
    /// it), a call whose denial or question card stands for it.
    Hidden,
    /// Ends the run: text, a card, anything waiting on you.
    Breaks,
}

fn part(blocks: &[Block], b: usize, streaming: bool) -> Part {
    match &blocks[b] {
        // The task list's card stands on its own; the reply's later lists
        // only update it, so they don't break a run either.
        Block::Tool(t) if super::todo_card::is_todo(t) => {
            if super::todo_card::slot(blocks, b).is_some() {
                Part::Breaks
            } else {
                Part::Hidden
            }
        }
        Block::Tool(_) if message::awaits_you(blocks, b) => Part::Breaks,
        Block::Tool(_) if message::denied_call(blocks, b) || message::asked_call(blocks, b) => {
            Part::Hidden
        }
        Block::Tool(_) => Part::Step,
        // The thought still being written stays in view.
        Block::Thinking { .. } if streaming && b + 1 == blocks.len() => Part::Breaks,
        Block::Thinking { .. } => Part::Step,
        Block::Permission { .. } if message::folded_answer(blocks, b) => Part::Hidden,
        _ => Part::Breaks,
    }
}

/// The runs of a reply that fold into one line: each the longest stretch of
/// steps with at least `MIN_CALLS` calls. `streaming`: the last block is
/// still being written.
pub fn runs(blocks: &[Block], streaming: bool) -> Vec<Range<usize>> {
    let mut out = vec![];
    let mut b = 0;
    while b < blocks.len() {
        if part(blocks, b, streaming) != Part::Step {
            b += 1;
            continue;
        }
        let start = b;
        while b < blocks.len() && part(blocks, b, streaming) != Part::Breaks {
            b += 1;
        }
        // Trailing hidden blocks belong to whatever comes next.
        let mut end = b;
        while end > start && part(blocks, end - 1, streaming) == Part::Hidden {
            end -= 1;
        }
        let calls = (start..end)
            .filter(|&i| {
                matches!(blocks[i], Block::Tool(_)) && part(blocks, i, streaming) == Part::Step
            })
            .count();
        if calls >= MIN_CALLS {
            out.push(start..end);
        }
        b = b.max(end).max(start + 1);
    }
    out
}

/// The calls a run shows, with their block index.
fn calls<'a>(
    blocks: &'a [Block],
    run: &Range<usize>,
    streaming: bool,
) -> Vec<(usize, &'a ToolCall)> {
    run.clone()
        .filter(|&i| part(blocks, i, streaming) == Part::Step)
        .filter_map(|i| match &blocks[i] {
            Block::Tool(c) => Some((i, c)),
            _ => None,
        })
        .collect()
}

/// What a run at work is doing, in a few words: "Editing, testing".
fn live_words(calls: &[&ToolCall]) -> Option<String> {
    let mut parts: Vec<&str> = vec![];
    for c in calls {
        let word = match c.kind {
            ToolKind::Edit | ToolKind::Write => "editing",
            ToolKind::Bash if c.target.contains("test") => "testing",
            ToolKind::Bash => "running",
            ToolKind::Read => "reading",
            ToolKind::Search => "searching",
            ToolKind::Web | ToolKind::WebSearch => "browsing",
            ToolKind::Other => continue,
        };
        if !parts.contains(&word) {
            parts.push(word);
        }
    }
    let text = parts.join(", ");
    let mut chars = text.chars();
    let first = chars.next()?;
    Some(first.to_uppercase().collect::<String>() + chars.as_str())
}

/// The run in words: "Edited 6 files, read 3 files, ran 2 commands". Files
/// count once however often they were touched; what failed or was skipped
/// counts apart.
pub fn summary(calls: &[&ToolCall]) -> String {
    use std::collections::HashSet;
    let ok: Vec<&&ToolCall> = calls
        .iter()
        .filter(|c| {
            !matches!(
                c.status,
                ToolStatus::Failed | ToolStatus::Declined | ToolStatus::Interrupted
            )
        })
        .collect();
    let files = |kinds: &[ToolKind]| {
        ok.iter()
            .filter(|c| kinds.contains(&c.kind))
            .map(|c| c.target.as_ref())
            .collect::<HashSet<_>>()
            .len()
    };
    let count = |kinds: &[ToolKind]| ok.iter().filter(|c| kinds.contains(&c.kind)).count();
    let plural = |n: usize, one: &str, many: &str| {
        if n == 1 {
            one.to_string()
        } else {
            format!("{n} {many}")
        }
    };
    let mut parts = vec![];
    let edited = files(&[ToolKind::Edit, ToolKind::Write]);
    if edited > 0 {
        parts.push(format!("edited {}", plural(edited, "a file", "files")));
    }
    // Pictures looked at (a rendered slide, a screenshot) are said as such,
    // not as files read.
    let read = ok
        .iter()
        .filter(|c| c.kind == ToolKind::Read && c.images.is_empty())
        .map(|c| c.target.as_ref())
        .collect::<HashSet<_>>()
        .len();
    if read > 0 {
        parts.push(format!("read {}", plural(read, "a file", "files")));
    }
    let looked: usize = ok
        .iter()
        .filter(|c| c.kind == ToolKind::Read && !c.images.is_empty())
        .map(|c| c.images.len())
        .sum();
    if looked > 0 {
        parts.push(format!(
            "looked at {}",
            plural(looked, "an image", "images")
        ));
    }
    // A search is a command too: "ran 2 commands" counts both.
    let ran = count(&[ToolKind::Bash, ToolKind::Search]);
    if ran > 0 {
        parts.push(format!("ran {}", plural(ran, "a command", "commands")));
    }
    let web = count(&[ToolKind::Web, ToolKind::WebSearch]);
    if web > 0 {
        parts.push(match web {
            1 => "used the web once".to_string(),
            n => format!("used the web {n} times"),
        });
    }
    // Sub-agents are named as agents, not as "a tool", and every agent
    // counts (as the Agents panel counts them); its failures are added
    // apart, beside the line.
    let agents = calls
        .iter()
        .filter(|c| crate::state::is_agent_tool(&c.target))
        .count();
    if agents > 0 {
        parts.push(plural(agents, "an agent", "agents"));
    }
    let ok_agents = ok
        .iter()
        .filter(|c| crate::state::is_agent_tool(&c.target))
        .count();
    let other = count(&[ToolKind::Other]) - ok_agents;
    if other > 0 {
        parts.push(format!("used {}", plural(other, "a tool", "tools")));
    }
    if parts.is_empty() {
        parts.push(format!("tried {}", plural(calls.len(), "a step", "steps")));
    }
    let text = parts.join(", ");
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => text,
    }
}

/// A call as the live line says it: "Editing src/store.rs", or a command's
/// description.
fn step_label(c: &ToolCall) -> String {
    if crate::state::is_agent_tool(&c.target) {
        return format!("Agent: {}", c.note.as_deref().unwrap_or("a sub-task"));
    }
    match (&c.note, c.kind) {
        (Some(n), ToolKind::Bash) => n.to_string(),
        _ => format!("{} {}", c.kind.verb(c.status), c.shown_target()),
    }
}

/// Category used for grouping consecutive `Done` steps inside an expanded `work_group`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SubKind {
    Read,
    /// Pictures looked at: a rendered slide, a screenshot, a contact sheet.
    Look,
    Edit,
    Write,
    Bash,
    Search,
    Web,
    WebSearch,
    Agent,
    Other,
}

impl SubKind {
    fn of(c: &ToolCall) -> Self {
        if crate::state::is_agent_tool(&c.target) {
            return SubKind::Agent;
        }
        match c.kind {
            ToolKind::Read if !c.images.is_empty() => SubKind::Look,
            ToolKind::Read => SubKind::Read,
            ToolKind::Edit => SubKind::Edit,
            ToolKind::Write => SubKind::Write,
            ToolKind::Bash => SubKind::Bash,
            ToolKind::Search => SubKind::Search,
            ToolKind::Web => SubKind::Web,
            ToolKind::WebSearch => SubKind::WebSearch,
            ToolKind::Other => SubKind::Other,
        }
    }

    fn icon(self) -> &'static str {
        match self {
            SubKind::Agent => "icons/boxes.svg",
            SubKind::Read => ToolKind::Read.icon(),
            SubKind::Look => "icons/image.svg",
            SubKind::Edit => ToolKind::Edit.icon(),
            SubKind::Write => ToolKind::Write.icon(),
            SubKind::Bash => ToolKind::Bash.icon(),
            SubKind::Search => ToolKind::Search.icon(),
            SubKind::Web => ToolKind::Web.icon(),
            SubKind::WebSearch => ToolKind::WebSearch.icon(),
            SubKind::Other => ToolKind::Other.icon(),
        }
    }

    fn label(self, count: usize) -> String {
        match self {
            SubKind::Read => format!("Read {count} files"),
            SubKind::Look => format!("Looked at {count} images"),
            SubKind::Edit => format!("Edited {count} files"),
            SubKind::Write => format!("Wrote {count} files"),
            SubKind::Bash => format!("Ran {count} commands"),
            SubKind::Search => format!("Searched {count} times"),
            SubKind::Web => format!("Fetched {count} pages"),
            SubKind::WebSearch => format!("Searched web {count} times"),
            SubKind::Agent => format!("Ran {count} agents"),
            SubKind::Other => format!("Used {count} tools"),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum GroupedStep {
    Single(usize),
    Group { kind: SubKind, indices: Vec<usize> },
}

/// Group consecutive `>= 2` completed (`Done`) calls of the same `SubKind` into
/// one row with a count; active, failed, stopped, or individually opened items
/// always remain standalone.
fn group_steps(blocks: &[Block], shown: &[usize]) -> Vec<GroupedStep> {
    let eligible_kind = |i: usize| -> Option<SubKind> {
        let Block::Tool(c) = &blocks[i] else {
            return None;
        };
        if c.status != ToolStatus::Done || message::answer_for(blocks, i).is_some() || c.open {
            return None;
        }
        // Pictures fold with pictures (a deck's slides looked at one by one
        // were a wall of full-size images); a call returning one beside
        // other output stays on its own.
        let kind = SubKind::of(c);
        if !c.images.is_empty() && kind != SubKind::Look {
            return None;
        }
        Some(kind)
    };

    let mut out = Vec::new();
    let mut idx = 0;
    while idx < shown.len() {
        let block_i = shown[idx];
        let Some(kind) = eligible_kind(block_i) else {
            out.push(GroupedStep::Single(block_i));
            idx += 1;
            continue;
        };
        let mut end = idx + 1;
        while end < shown.len() && eligible_kind(shown[end]) == Some(kind) {
            end += 1;
        }
        if end - idx >= 2 {
            out.push(GroupedStep::Group {
                kind,
                indices: shown[idx..end].to_vec(),
            });
        } else {
            out.push(GroupedStep::Single(block_i));
        }
        idx = end;
    }
    out
}

/// How many of the first steps fold into one "N steps done" line while a
/// later step is at work: the finished steps before it (and the thinking
/// between them), two or more. A failure, a stop or a question waiting on
/// you ends the stretch, so it stays in view; 0 when nothing folds.
fn done_before_work(blocks: &[Block], shown: &[usize]) -> usize {
    let finished = |i: usize| match &blocks[i] {
        Block::Tool(c) => c.status == ToolStatus::Done && !c.open,
        Block::Thinking { .. } => true,
        _ => false,
    };
    let n = shown.iter().take_while(|&&i| finished(i)).count();
    let at_work = shown[n..].iter().any(|&i| {
        matches!(&blocks[i], Block::Tool(c) if c.status == ToolStatus::Running)
    });
    let tools = shown[..n]
        .iter()
        .filter(|&&i| matches!(blocks[i], Block::Tool(_)))
        .count();
    if at_work && tools >= 2 {
        n
    } else {
        0
    }
}

/// "1 step done", "4 steps done": the finished tool calls among `steps`.
fn steps_done_label(blocks: &[Block], steps: &[usize]) -> String {
    let n = steps
        .iter()
        .filter(|&&i| matches!(blocks[i], Block::Tool(_)))
        .count();
    if n == 1 {
        "1 step done".to_string()
    } else {
        format!("{n} steps done")
    }
}

/// Concise unique paths touched (preferring edited/written files, then read),
/// returned as up to 2 short labels + optional `+N` count.
fn touched_paths(calls: &[&ToolCall]) -> Option<String> {
    use std::collections::HashSet;
    let mut seen = HashSet::new();
    let mut paths: Vec<String> = Vec::new();
    // File names alone, as each step names its file.
    let short_name = |p: &str| super::changed_files::file_name(p).to_string();
    for &kind_pass in &[true, false] {
        for c in calls {
            let is_edit = matches!(c.kind, ToolKind::Edit | ToolKind::Write);
            let is_read = c.kind == ToolKind::Read;
            if (kind_pass && !is_edit) || (!kind_pass && !is_read) {
                continue;
            }
            if c.status == ToolStatus::Failed {
                continue;
            }
            let name = short_name(c.target.as_ref());
            if seen.insert(name.clone()) {
                paths.push(name);
            }
        }
    }
    if paths.is_empty() {
        return None;
    }
    if paths.len() <= 2 {
        Some(paths.join(", "))
    } else {
        Some(format!("{}, {} +{}", paths[0], paths[1], paths.len() - 2))
    }
}

fn render_step_row(blocks: &[Block], i: usize, cx: &ItemContext, t: &Theme) -> Option<AnyElement> {
    match &blocks[i] {
        Block::Tool(c) => {
            let is_agent = crate::state::is_agent_tool(&c.target);
            let answer = message::answer_for(blocks, i);
            let step = message::flash(
                div()
                    .flex()
                    .flex_col()
                    .child(message::tool_header(c, i, blocks, cx, t))
                    .when(!is_agent, |d| d.children(message::tool_body(c, i, blocks, cx, t)))
                    .children(answer.map(|p| message::approval_line(&blocks[p], cx, t))),
                i,
                cx,
                t,
            );
            Some(message::mark(step, i, cx))
        }
        Block::Thinking { .. } => Some(message::block(blocks, i, cx, t)),
        _ => None,
    }
}

/// The run at `run` as one line that opens to its steps; failures and active
/// problems stay visibly exposed even while collapsed.
/// A running sub-agent that has gone quiet (`agent_roster::is_stalled`):
/// like a failure, its row stays in view while the group is collapsed.
fn stalled_agent(c: &ToolCall, runs: &[crate::state::AgentRun]) -> bool {
    let now = std::time::Instant::now();
    c.status == ToolStatus::Running
        && crate::state::is_agent_tool(&c.target)
        && c.note.as_deref().is_some_and(|task| {
            runs.iter()
                .any(|r| r.task == task && super::agent_roster::is_stalled(r, now))
        })
}

/// A step cut short: interrupted, or a sub-agent you stopped.
fn cut_short(c: &ToolCall) -> bool {
    c.status == ToolStatus::Interrupted
        || (c.status == ToolStatus::Declined && crate::state::is_agent_tool(&c.target))
}

pub fn render(blocks: &[Block], run: Range<usize>, cx: &ItemContext, t: &Theme) -> AnyElement {
    let streaming = cx.busy && cx.last;
    let calls = calls(blocks, &run, streaming);
    let all: Vec<&ToolCall> = calls.iter().map(|(_, c)| *c).collect();
    // Collapsed by default unless Detailed mode is active (or toggled open).
    // The newest run of a reply at work stays open while it works (and while
    // only a card waiting on you follows it); a click folds it.
    let newest = streaming
        && blocks[run.end..].iter().all(|b| {
            matches!(b, Block::Permission { .. })
                || matches!(b, Block::Tool(c) if c.status == ToolStatus::Running)
        });
    let toggled = cx.open_groups.contains(&run.start);
    let open = if newest { !toggled } else { cx.detailed != toggled };
    let failed = calls
        .iter()
        .filter(|(i, c)| c.status == ToolStatus::Failed && !message::recovered(blocks, *i))
        .count();
    // Cut short: an interrupted step, or a sub-agent you stopped (as the
    // Agents panel counts it, `agent_roster::Counts::of_calls`).
    let stopped = all.iter().filter(|c| cut_short(c)).count();
    let (adds, dels) = all
        .iter()
        .filter(|c| c.status != ToolStatus::Failed)
        .flat_map(|c| c.diff.iter())
        .fold((0, 0), |(a, d), l| match l.kind {
            DiffKind::Add => (a + 1, d),
            DiffKind::Del => (a, d + 1),
            DiffKind::Same => (a, d),
        });
    // Still growing: the reply runs and nothing has come after it yet.
    let live = streaming && run.end == blocks.len();
    let running = all.iter().rev().find(|c| c.status == ToolStatus::Running);
    let words = summary(&all);
    let (state, chat, msg, start) = (cx.state.clone(), cx.chat, cx.index, run.start);
    let strong = t.colors.text;
    let live_step = running.filter(|_| live);
    let agents_running = all
        .iter()
        .filter(|c| c.status == ToolStatus::Running && crate::state::is_agent_tool(&c.target))
        .count();
    let touched = (!open && live_step.is_none()).then(|| touched_paths(&all)).flatten();
    // Closed, the run's pictures sit under its line, lined up with its
    // words (the chevron's width stands in for it).
    let pictures = (!open)
        .then(|| {
            message::step_pictures(
                run.clone()
                    .filter_map(|i| match &blocks[i] {
                        Block::Tool(c) => Some(c.images.iter()),
                        _ => None,
                    })
                    .flatten(),
                t.size.icon_sm,
                t.space.xs + px(2.),
                &format!("wg-{chat}-{msg}-{start}"),
                cx,
                t,
            )
        })
        .flatten();

    // A run of sub-agents is counted as the Agents panel counts them
    // (`agent_roster`): "3 agents working", then "Ran 10 agents" with its
    // failures beside it, every agent included.
    let roster = super::agent_roster::Counts::of_calls(&all);
    let only_agents = roster.total > 0 && roster.total == all.len();
    let header_title = match live_step {
        Some(c) if crate::state::is_agent_tool(&c.target) && agents_running > 0 => {
            super::agent_roster::Counts { running: agents_running, ..roster }.run_line()
        }
        // A live run names its kinds of work ("Editing, testing"); the step
        // itself is on the rail, and the working line says what runs now.
        Some(c) => live_words(&all).unwrap_or_else(|| step_label(c)),
        None if only_agents => roster.run_line(),
        // The newest run at work says what it is doing, not what it did.
        None if newest => live_words(&all).unwrap_or_else(|| words.clone()),
        None => words.clone(),
    };
    // The chevron leads, and turns a quarter when the group opens (200ms,
    // out). No status mark: "working" shows on the working line and the
    // sidebar row only (SPEC §1); a failure or a stop has its count chip.
    use gpui::AnimationExt as _;
    let chevron: AnyElement = {
        let key = format!("wg-chev-{chat}-{msg}-{start}");
        let to = if open { 0.25 } else { 0. };
        let base = icon("icons/chevron-right.svg", t.size.icon_sm, t.colors.text_subtle);
        match super::motion::changed_at(&key, open as u64, t.motion_ms) {
            Some(_) if !super::motion::reduced_motion() => {
                let from = 0.25 - to;
                base.with_animation(
                    SharedString::from(format!("{key}-{open}")),
                    gpui::Animation::new(std::time::Duration::from_millis(super::motion::played(
                        t.motion_ms,
                    )))
                    .with_easing(gpui::ease_out_quint()),
                    move |s, k| {
                        s.with_transformation(gpui::Transformation::rotate(gpui::percentage(
                            from + (to - from) * k,
                        )))
                    },
                )
                .into_any_element()
            }
            _ => base
                .with_transformation(gpui::Transformation::rotate(gpui::percentage(to)))
                .into_any_element(),
        }
    };
    // Its size on the right in the data face: the change it made, else how
    // long it took.
    let took: u64 = all.iter().filter_map(|c| c.took).map(|d| d.as_secs()).sum();

    let header_inner = div()
        .flex()
        .items_center()
        .gap(t.space.xs + px(2.))
        .min_h(t.size.quiet_line)
        .text_size(t.text.body_sm)
        .text_color(t.colors.text_muted)
        .hover(move |s| s.text_color(strong))
        .child(chevron)
        .child(
            // The summary keeps its words; the paths after it give way first
            // ("Looked at 4 images, ran a com…" lost them to the paths).
            div()
                .flex_shrink_0()
                .max_w(relative(0.7))
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(t.colors.text)
                .child(header_title.clone()),
        )
        .when_some(touched, |d, paths| {
            d.child(
                div()
                    .min_w_0()
                    .max_w(px(240.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_family(t.font_mono.clone())
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_subtle)
                    .child(format!("· {paths}")),
            )
        })
        // What it came to sits on the row's right edge, as on each step.
        .child(div().flex_1())
        .when(failed > 0, |d| {
            d.child(
                div()
                    .flex_none()
                    .px(px(6.))
                    .py(px(1.))
                    .rounded(t.radius.small)
                    .bg(t.extra.danger_tint)
                    .text_size(t.text.caption)
                    .text_color(t.extra.danger)
                    .child(format!("{failed} failed")),
            )
        })
        .when(stopped > 0, |d| {
            d.child(
                div()
                    .flex_none()
                    .px(px(6.))
                    .py(px(1.))
                    .rounded(t.radius.small)
                    .bg(t.extra.warning_tint)
                    .text_size(t.text.caption)
                    .text_color(t.extra.warning)
                    .child(format!("{stopped} stopped")),
            )
        })
        .when(adds + dels > 0, |d| d.child(message::diff_counts(adds, dels, t)))
        .when(adds + dels == 0 && took > 0 && !live, |d| {
            d.child(
                div()
                    .flex_none()
                    .font_family(t.font_mono.clone())
                    .text_size(t.size.text_meta)
                    .text_color(t.colors.text_subtle)
                    .child(super::chat_view::elapsed(took)),
            )
        });

    let header_inner = div()
        .flex()
        .flex_col()
        .min_w_0()
        // Its inset holds both lines, so the pictures line up with the words.
        .px(px(2.))
        .child(header_inner)
        .children(pictures);
    let header = super::button::KeyRow::new(
        SharedString::from(format!("work-{chat}-{msg}-{start}")),
        SharedString::from(format!(
            "{header_title}{}{}, {}",
            if failed > 0 {
                format!(", {failed} failed")
            } else {
                String::new()
            },
            if stopped > 0 {
                format!(", {stopped} stopped")
            } else {
                String::new()
            },
            if open { "expanded" } else { "collapsed" }
        )),
        header_inner,
    )
    .w_full()
    .expanded(open)
    .on_activate(move |_, app| {
        state.update(app, |s, cx| s.toggle_group(chat, msg, start, cx));
    });

    let shown: Vec<usize> = run
        .clone()
        .filter(|&i| part(blocks, i, streaming) == Part::Step)
        .collect();

    // Surface only unrecovered failures or active stalls while collapsed;
    // recovered exploratory probes stay quietly inside the group.
    let problem_rows: Vec<AnyElement> = if !open {
        shown
            .iter()
            .copied()
            .filter(|&i| {
                matches!(
                    &blocks[i],
                    Block::Tool(c) if (c.status == ToolStatus::Failed && !message::recovered(blocks, i))
                        || cut_short(c)
                        || stalled_agent(c, &cx.agents)
                )
            })
            .filter_map(|i| render_step_row(blocks, i, cx, t))
            .collect()
    } else {
        vec![]
    };
    let exposed_problems = (!problem_rows.is_empty()).then(|| {
        div()
            .flex()
            .flex_col()
            .gap(t.space.xs)
            .mt(t.space.xs)
            .children(problem_rows)
    });

    // While a step works, the finished ones before it fold to one line,
    // "4 steps done", that opens to them; the step at work stays open.
    let folded = if open { done_before_work(blocks, &shown) } else { 0 };
    let fold_key = format!("done-fold-{chat}-{msg}-{start}");
    let fold_open = cx.ui_toggles.contains(&fold_key);
    let done_row = (folded > 0).then(|| {
        let label = steps_done_label(blocks, &shown[..folded]);
        let st = cx.state.clone();
        let key = fold_key.clone();
        let hover = t.colors.text;
        super::button::KeyRow::new(
            SharedString::from(format!("done-fold-btn-{chat}-{msg}-{start}")),
            SharedString::from(label.clone()),
            div()
                .flex()
                .items_center()
                .gap(t.space.xs + px(2.))
                .min_h(t.size.quiet_line)
                .px(px(2.))
                .text_size(t.text.body_sm)
                .text_color(t.colors.text_muted)
                .hover(move |s| s.text_color(hover))
                .child(super::lead_icon("icons/check.svg", t.colors.text_subtle, t))
                .child(div().font_weight(gpui::FontWeight::MEDIUM).child(label))
                .child(div().flex_1())
                .child(icon(
                    if fold_open {
                        "icons/chevron-down.svg"
                    } else {
                        "icons/chevron-right.svg"
                    },
                    t.size.icon_sm,
                    t.colors.text_subtle,
                )),
        )
        .w_full()
        .expanded(fold_open)
        .on_activate(move |_, app| {
            st.update(app, |s, cx| s.toggle_ui(key.clone(), Some(chat), cx));
        })
        .into_any_element()
    });
    let shown_now: Vec<usize> = if folded > 0 && !fold_open {
        shown[folded..].to_vec()
    } else {
        shown.clone()
    };
    let grouped = group_steps(blocks, &shown_now);
    // Each step's node, and when it landed while it cools: a step is noted
    // under its own key, so one that lands and joins a run of done steps
    // ("Read 4 files") still cools on that row.
    let node_of = |i: usize| match &blocks[i] {
        Block::Tool(c) if c.status == ToolStatus::Running && message::awaits_you(blocks, i) => {
            super::heat_rail::Node::Waiting
        }
        Block::Tool(c) => super::heat_rail::Node::of(c.status),
        _ => super::heat_rail::Node::Done,
    };
    let landed_of = |i: usize| super::heat_rail::landed(&format!("{chat}-{msg}-{i}"), node_of(i), t);
    let mut step_rows: Vec<(super::heat_rail::Node, usize, Option<std::time::Instant>, AnyElement)> =
        Vec::new();
    if let Some(row) = done_row {
        let landed = shown[..folded].iter().filter_map(|&i| landed_of(i)).max();
        step_rows.push((super::heat_rail::Node::Done, shown[0], landed, row));
    }
    for entry in grouped {
        match entry {
            GroupedStep::Single(i) => {
                // Noted before the row draws, so its label cools from the
                // first frame too.
                let landed = landed_of(i);
                if let Some(el) = render_step_row(blocks, i, cx, t) {
                    step_rows.push((node_of(i), i, landed, el));
                }
            }
            GroupedStep::Group { kind, indices } => {
                let first_i = indices[0];
                let count = indices.len();
                let sub_key = format!("subgrp-{chat}-{msg}-{start}-{first_i}");
                let sub_open = cx.ui_toggles.contains(&sub_key);
                let pictures: Vec<&crate::state::ToolImage> = indices
                    .iter()
                    .filter_map(|&i| match &blocks[i] {
                        Block::Tool(c) => Some(c.images.iter()),
                        _ => None,
                    })
                    .flatten()
                    .collect();
                let label = kind.label(if kind == SubKind::Look {
                    pictures.len().max(count)
                } else {
                    count
                });
                let total_lines: usize = indices
                    .iter()
                    .filter_map(|&i| match &blocks[i] {
                        Block::Tool(c) if !c.output.trim().is_empty() => {
                            Some(c.output.trim_end().lines().count())
                        }
                        _ => None,
                    })
                    .sum();
                let (adds, dels) = indices
                    .iter()
                    .filter_map(|&i| match &blocks[i] {
                        Block::Tool(c) => Some(c.diff.iter()),
                        _ => None,
                    })
                    .flatten()
                    .fold((0, 0), |(a, d), l| match l.kind {
                        DiffKind::Add => (a + 1, d),
                        DiffKind::Del => (a, d + 1),
                        DiffKind::Same => (a, d),
                    });

                let st_sub = cx.state.clone();
                let sub_toggle = sub_key.clone();
                let sub_hover = t.colors.text;
                let group_header = super::button::KeyRow::new(
                    SharedString::from(format!("subgrp-btn-{chat}-{msg}-{start}-{first_i}")),
                    SharedString::from(format!(
                        "{label}, {}",
                        if sub_open { "expanded" } else { "collapsed" }
                    )),
                    div().flex().flex_col().min_w_0().px(px(2.)).child(
                    div()
                        .flex()
                        .items_center()
                        .gap(t.space.xs + px(2.))
                        .min_h(t.size.quiet_line)
                        .text_size(t.text.body_sm)
                        .text_color(t.colors.text_muted)
                        .hover(move |s| s.text_color(sub_hover))
                        .child(super::lead_icon(kind.icon(), t.colors.text_subtle, t))
                        .child(
                            div()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(t.colors.text)
                                .child(label),
                        )
                        .child(div().flex_1())
                        .when(
                            total_lines > 0 && adds + dels == 0 && kind != SubKind::Look,
                            |d| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .text_size(t.text.caption)
                                        .text_color(t.colors.text_subtle)
                                        .child(format!("· {total_lines} lines")),
                                )
                            },
                        )
                        .when(adds + dels > 0, |d| d.child(message::diff_counts(adds, dels, t)))
                        .child(icon(
                            if sub_open {
                                "icons/chevron-down.svg"
                            } else {
                                "icons/chevron-right.svg"
                            },
                            t.size.icon_sm,
                            t.colors.text_subtle,
                        )),
                    )
                    // Closed, its pictures sit under the line, under its words.
                    .children(
                        (!sub_open)
                            .then(|| {
                                message::step_pictures(
                                    pictures.iter().copied(),
                                    t.size.icon,
                                    t.space.xs + px(2.),
                                    &sub_key,
                                    cx,
                                    t,
                                )
                            })
                            .flatten(),
                    ),
                )
                .w_full()
                .expanded(sub_open)
                .on_activate(move |_, app| {
                    st_sub.update(app, |s, cx| s.toggle_ui(sub_toggle.clone(), Some(chat), cx));
                });

                let el = div()
                    .flex()
                    .flex_col()
                    .child(group_header)
                    .when(sub_open, |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_col()
                                .pl(t.space.md)
                                .mt(px(2.))
                                .border_l_1()
                                .border_color(t.colors.border)
                                .children(indices.iter().filter_map(|&i| render_step_row(blocks, i, cx, t))),
                        )
                    })
                    .into_any_element();
                let landed = indices.iter().filter_map(|&i| landed_of(i)).max();
                step_rows.push((super::heat_rail::Node::Done, first_i, landed, el));
            }
        }
    }
    let count = step_rows.len();
    let steps = open.then(|| {
        div()
            .flex()
            .flex_col()
            // Steps hang on the bare rail: no box round them.
            .mt(t.space.xs)
            .relative()
            .children({
                // The group's glow: live while it runs, then cooling off the
                // line once it ends (`landed` remembers it was live).
                let node = if live {
                    super::heat_rail::Node::Working
                } else {
                    super::heat_rail::Node::Done
                };
                let ending = super::heat_rail::landed(&format!("group-{chat}-{msg}-{start}"), node, t);
                (live || ending.is_some())
                    .then(|| {
                        super::heat_rail::live_line(
                            t.space.sm,
                            ending,
                            SharedString::from(format!("rail-line-{chat}-{msg}")),
                            t,
                        )
                    })
                    .flatten()
            })
            .children(step_rows.into_iter().enumerate().map(|(n, (node, i, landed, row))| {
                div()
                    .flex()
                    .pl(t.space.sm)
                    .child(super::heat_rail::gutter(
                        node,
                        n == 0,
                        n + 1 == count,
                        live,
                        landed,
                        &format!("{chat}-{msg}-{i}"),
                        t,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .pl(t.space.sm)
                            .pr(t.space.md)
                            .py(px(3.))
                            // The step at work stands out on a soft fill.
                            .when(node == super::heat_rail::Node::Working && live, |d| {
                                d.rounded(t.radius.compact).bg(t.colors.hover)
                            })
                            .child(row),
                    )
            }))
    });

    div()
        .flex()
        .flex_col()
        .child(header)
        .children(exposed_problems)
        .children(steps)
        .into_any_element()
}

/// The run holding block `b`, if one folds it.
pub fn run_of(blocks: &[Block], b: usize, streaming: bool) -> Option<Range<usize>> {
    runs(blocks, streaming).into_iter().find(|r| r.contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{DiffLine, PermInfo, Review, Verdict};

    fn call(kind: ToolKind, target: &str, status: ToolStatus) -> ToolCall {
        ToolCall {
            took: None,
            kind,
            target: target.into(),
            note: None,
            status,
            output: "".into(),
            diff: vec![],
            open: false,
            full: false,
            review: Review::Open,
            images: vec![],
        }
    }

    fn tool(kind: ToolKind, target: &str) -> Block {
        Block::Tool(call(kind, target, ToolStatus::Done))
    }

    fn think() -> Block {
        Block::Thinking {
            text: "hm".into(),
            open: false,
        }
    }

    fn looked_at(name: &str) -> Block {
        let mut c = call(ToolKind::Read, name, ToolStatus::Done);
        c.images = vec![crate::state::ToolImage {
            name: name.into(),
            path: Some(name.into()),
            image: std::sync::Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, vec![])),
        }];
        Block::Tool(c)
    }

    #[test]
    fn slides_looked_at_one_by_one_fold_into_one_row() {
        // A deck checked slide by slide was a wall of full-size pictures.
        let blocks = vec![
            tool(ToolKind::Bash, "python render.py"),
            looked_at("preview/slide-1.png"),
            looked_at("preview/slide-2.png"),
            looked_at("preview/slide-3.png"),
            tool(ToolKind::Read, "notes.md"),
        ];
        let shown: Vec<usize> = (0..blocks.len()).collect();
        let grouped = group_steps(&blocks, &shown);
        assert_eq!(
            grouped,
            vec![
                GroupedStep::Single(0),
                GroupedStep::Group {
                    kind: SubKind::Look,
                    indices: vec![1, 2, 3]
                },
                GroupedStep::Single(4),
            ]
        );
        assert_eq!(SubKind::Look.label(3), "Looked at 3 images");
        let calls: Vec<&ToolCall> = blocks
            .iter()
            .filter_map(|b| match b {
                Block::Tool(c) => Some(c),
                _ => None,
            })
            .collect();
        assert_eq!(
            summary(&calls),
            "Read a file, looked at 3 images, ran a command"
        );
    }

    #[test]
    fn a_stopped_agent_is_cut_short_as_the_panel_counts_it() {
        let task = |st: ToolStatus| {
            let mut c = crate::backend::tool_call(
                "Task",
                &serde_json::json!({"description": "Audit", "subagent_type": "Explore"}),
            );
            c.status = st;
            c
        };
        // A sub-agent you stopped is shown (and counted) as stopped.
        assert!(cut_short(&task(ToolStatus::Declined)));
        assert!(cut_short(&task(ToolStatus::Interrupted)));
        assert!(!cut_short(&task(ToolStatus::Done)));
        // A declined permission on an ordinary tool is not a stop.
        let mut read = crate::backend::tool_call("Read", &serde_json::json!({"file_path": "a"}));
        read.status = ToolStatus::Declined;
        assert!(!cut_short(&read));
        // The transcript's count and the panel's agree.
        let calls = [task(ToolStatus::Declined), task(ToolStatus::Done), task(ToolStatus::Failed)];
        let refs: Vec<&ToolCall> = calls.iter().collect();
        let roster = super::super::agent_roster::Counts::of_calls(&refs);
        assert_eq!(roster.stopped, refs.iter().filter(|c| cut_short(c)).count());
    }

    #[test]
    fn the_task_list_is_never_a_tool_row() {
        use serde_json::json;
        let call = |name: &str, input: serde_json::Value| {
            Block::Tool(crate::backend::tool_call(name, &input))
        };
        let todo = |status: &str| {
            call(
                "TodoWrite",
                json!({"todos": [{"content": "Build it", "status": status}]}),
            )
        };
        let blocks = vec![
            call("Read", json!({"file_path": "a.rs"})),
            call("Read", json!({"file_path": "b.rs"})),
            todo("in_progress"),
            call("Read", json!({"file_path": "c.rs"})),
            todo("completed"),
            call("Read", json!({"file_path": "d.rs"})),
        ];
        // No list is ever a step a run folds or counts as a tool.
        for b in [2, 4] {
            assert_ne!(part(&blocks, b, false), Part::Step, "block {b}");
        }
        // The first holds the card and stands on its own; the later one only
        // updates it, so it neither shows nor splits the run around it.
        assert_eq!(part(&blocks, 2, false), Part::Breaks);
        assert_eq!(part(&blocks, 4, false), Part::Hidden);
        let runs = runs(&blocks, false);
        assert!(runs.iter().all(|r| !r.contains(&2)), "{runs:?}");
        for r in &runs {
            assert!(calls(&blocks, r, false)
                .iter()
                .all(|(_, c)| !super::super::todo_card::is_todo(c)));
        }
    }

    #[test]
    fn calls_in_a_row_fold_and_text_ends_a_run() {
        let blocks = vec![
            Block::Text("Looking.".into()),
            tool(ToolKind::Read, "a.rs"),
            think(),
            tool(ToolKind::Edit, "a.rs"),
            tool(ToolKind::Edit, "b.rs"),
            Block::Text("Now the tests.".into()),
            tool(ToolKind::Bash, "cargo test"),
            Block::Text("Done.".into()),
        ];
        // The lone command stays a row of its own.
        assert_eq!(runs(&blocks, false), vec![1..5]);
    }

    #[test]
    fn a_question_waiting_on_you_stands_alone() {
        let mut running = call(ToolKind::Edit, "c.rs", ToolStatus::Running);
        running.diff = vec![DiffLine {
            kind: DiffKind::Add,
            text: "x".into(),
        }];
        let blocks = vec![
            tool(ToolKind::Read, "a.rs"),
            tool(ToolKind::Read, "b.rs"),
            Block::Tool(running),
            Block::Permission {
                title: "Allow KodAct to edit c.rs?".into(),
                detail: "".into(),
                verdict: Verdict::Pending,
                info: PermInfo {
                    row: Some(2),
                    ..Default::default()
                },
            },
        ];
        assert_eq!(runs(&blocks, true), vec![0..2]);
    }

    #[test]
    fn the_thought_being_written_stays_in_view() {
        let blocks = vec![
            tool(ToolKind::Read, "a.rs"),
            tool(ToolKind::Read, "b.rs"),
            think(),
        ];
        assert_eq!(runs(&blocks, true), vec![0..2]);
        assert_eq!(runs(&blocks, false), vec![0..3]);
    }

    #[test]
    fn the_summary_counts_files_once_and_failures_apart() {
        let calls = [
            call(ToolKind::Write, "Cargo.toml", ToolStatus::Failed),
            call(ToolKind::Read, "Cargo.toml", ToolStatus::Done),
            call(ToolKind::Edit, "Cargo.toml", ToolStatus::Done),
            call(ToolKind::Edit, "src/lib.rs", ToolStatus::Done),
            call(ToolKind::Edit, "src/lib.rs", ToolStatus::Done),
            call(ToolKind::Bash, "cargo build", ToolStatus::Done),
            call(ToolKind::Bash, "cargo test", ToolStatus::Done),
            call(ToolKind::Search, "fn main", ToolStatus::Done),
        ];
        let refs: Vec<&ToolCall> = calls.iter().collect();
        assert_eq!(
            summary(&refs),
            "Edited 2 files, read a file, ran 3 commands"
        );
        let failed = [
            call(ToolKind::Write, "a", ToolStatus::Failed),
            call(ToolKind::Write, "b", ToolStatus::Failed),
        ];
        let refs: Vec<&ToolCall> = failed.iter().collect();
        assert_eq!(summary(&refs), "Tried 2 steps");
    }

    #[test]
    fn groups_consecutive_done_steps_and_keeps_failures_or_agents_distinct() {
        let mut agent1 = call(ToolKind::Other, "Task", ToolStatus::Done);
        agent1.note = Some("Explore repo".into());
        let mut agent2 = call(ToolKind::Other, "Agent", ToolStatus::Done);
        agent2.note = Some("Audit CSS".into());
        let blocks = vec![
            tool(ToolKind::Read, "src/a.rs"),
            tool(ToolKind::Read, "src/b.rs"),
            tool(ToolKind::Read, "src/c.rs"),
            Block::Tool(call(ToolKind::Bash, "cargo test", ToolStatus::Failed)),
            Block::Tool(agent1),
            Block::Tool(agent2),
            tool(ToolKind::Other, "lint"),
        ];
        // Sub-agents fold into the run alongside reads and failing commands.
        assert_eq!(runs(&blocks, false), vec![0..7]);
        let shown: Vec<usize> = (0..blocks.len()).collect();
        assert_eq!(
            group_steps(&blocks, &shown),
            vec![
                GroupedStep::Group {
                    kind: SubKind::Read,
                    indices: vec![0, 1, 2],
                },
                GroupedStep::Single(3),
                GroupedStep::Group {
                    kind: SubKind::Agent,
                    indices: vec![4, 5],
                },
                GroupedStep::Single(6),
            ]
        );
    }

    #[test]
    fn touched_paths_prefers_edits_then_reads_with_overflow_count() {
        let calls = [
            call(ToolKind::Read, "/repo/src/one.rs", ToolStatus::Done),
            call(ToolKind::Edit, "/repo/src/two.rs", ToolStatus::Done),
            call(ToolKind::Write, "/repo/src/three.rs", ToolStatus::Done),
            call(ToolKind::Read, "/repo/src/four.rs", ToolStatus::Done),
        ];
        let refs: Vec<&ToolCall> = calls.iter().collect();
        assert_eq!(
            touched_paths(&refs).as_deref(),
            Some("two.rs, three.rs +2")
        );
    }

    #[test]
    fn finished_steps_fold_while_a_later_step_works() {
        let running = |k, p| Block::Tool(call(k, p, ToolStatus::Running));
        let blocks = vec![
            tool(ToolKind::Read, "src/a.rs"),
            think(),
            tool(ToolKind::Search, "fn main"),
            tool(ToolKind::Edit, "src/a.rs"),
            running(ToolKind::Bash, "cargo test"),
        ];
        let shown: Vec<usize> = (0..blocks.len()).collect();
        // Three calls and the thought between them fold; the command at work stays.
        assert_eq!(done_before_work(&blocks, &shown), 4);
        assert_eq!(steps_done_label(&blocks, &shown[..4]), "3 steps done");

        // Nothing at work: the group's own line already sums it up.
        assert_eq!(done_before_work(&blocks[..4], &shown[..4]), 0);
        // One finished step isn't worth a fold.
        let one = vec![tool(ToolKind::Read, "a"), running(ToolKind::Bash, "ls")];
        assert_eq!(done_before_work(&one, &[0, 1]), 0);
        // A failure ends the stretch, so it stays in view.
        let failed = vec![
            tool(ToolKind::Read, "a"),
            Block::Tool(call(ToolKind::Bash, "make", ToolStatus::Failed)),
            tool(ToolKind::Read, "b"),
            running(ToolKind::Bash, "ls"),
        ];
        assert_eq!(done_before_work(&failed, &[0, 1, 2, 3]), 0);
        assert_eq!(steps_done_label(&blocks, &[0]), "1 step done");
    }

    #[test]
    fn a_group_names_files_without_their_folders() {
        let a = call(ToolKind::Edit, "/home/me/app/src/main.rs", ToolStatus::Done);
        let b = call(ToolKind::Read, "C:\\app\\README.md", ToolStatus::Done);
        assert_eq!(touched_paths(&[&a, &b]).as_deref(), Some("main.rs, README.md"));
    }
}
