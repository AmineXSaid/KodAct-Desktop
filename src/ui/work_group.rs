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

/// The output size beside a folded group of tool calls: "· 1 line", "· 3 lines".
fn lines_label(n: usize) -> String {
    format!("· {n} line{}", if n == 1 { "" } else { "s" })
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

/// Animated 80ms hover wash (white at 3.5% in dark mode) for step activity rows.
pub(super) fn hover_bg_fill(key: &str, base: gpui::Div, t: &Theme) -> AnyElement {
    use gpui::AnimationExt as _;
    let rounded = base.rounded(t.radius.button);
    let fill = t.colors.hover;
    let (hovered, anim) = super::step_state::hover_state(key, t.motion.step_hover_ms);
    match anim {
        Some((target, at)) => {
            let ms = super::motion::fade_only_ms(t.motion.step_hover_ms, t.motion.reduced_fade_ms).max(1);
            let gone = at.elapsed().as_millis() as u64;
            let start = (gone as f32 / ms as f32).clamp(0., 1.);
            let left = ms.saturating_sub(gone).max(1);
            rounded
                .with_animation(
                    SharedString::from(format!("{key}-hv-{target}")),
                    gpui::Animation::new(std::time::Duration::from_millis(left)),
                    move |d, k| {
                        let u = start + (1. - start) * k;
                        let p = if target { u } else { 1. - u };
                        d.bg(fill.opacity(fill.a * p))
                    },
                )
                .into_any_element()
        }
        None => {
            if hovered {
                rounded.bg(fill).into_any_element()
            } else {
                rounded.into_any_element()
            }
        }
    }
}

/// Animated 80ms right-side meta color transition from muted (`#a1a1a1`) to main (`#f5f5f5`) with tabular numerals.
pub(super) fn hover_meta(key: &str, base: gpui::Div, t: &Theme) -> AnyElement {
    use gpui::AnimationExt as _;
    let muted = t.colors.text_muted;
    let main = t.colors.text;
    let styled = base.font_features(Theme::tabular_nums());
    let (hovered, anim) = super::step_state::hover_state(key, t.motion.step_hover_ms);
    match anim {
        Some((target, at)) => {
            let ms = super::motion::fade_only_ms(t.motion.step_hover_ms, t.motion.reduced_fade_ms).max(1);
            let gone = at.elapsed().as_millis() as u64;
            let start = (gone as f32 / ms as f32).clamp(0., 1.);
            let left = ms.saturating_sub(gone).max(1);
            styled
                .with_animation(
                    SharedString::from(format!("{key}-hm-{target}")),
                    gpui::Animation::new(std::time::Duration::from_millis(left)),
                    move |d, k| {
                        let u = start + (1. - start) * k;
                        let p = if target { u } else { 1. - u };
                        d.text_color(super::activity::blend(muted, main, p))
                    },
                )
                .into_any_element()
        }
        None => styled
            .text_color(if hovered { main } else { muted })
            .into_any_element(),
    }
}

pub fn wrap_row_appear(row_key: &str, index: usize, row: AnyElement, t: &Theme) -> AnyElement {
    use gpui::AnimationExt as _;
    let delay = super::step_state::stagger_delay_ms(
        index,
        t.motion.step_row_stagger_ms,
        t.motion.step_row_stagger_cap,
    );
    let reduced = super::motion::reduced_motion();
    // A step springs into place: a short rise, a hair past, and back.
    let base_dur = if reduced {
        t.motion.reduced_fade_ms
    } else {
        t.motion.pop_ms
    };
    let effective_delay = if reduced { 0 } else { delay };
    let Some(at) = super::step_state::row_appear_at(row_key, effective_delay, base_dur) else {
        return row;
    };
    let gone = at.elapsed().as_millis() as u64;
    if reduced {
        let dur = super::motion::played(t.motion.reduced_fade_ms).max(1);
        let start = (gone as f32 / dur as f32).clamp(0., 1.);
        let left = dur.saturating_sub(gone).max(1);
        return div()
            .with_animation(
                SharedString::from(format!("{row_key}-in-r")),
                gpui::Animation::new(std::time::Duration::from_millis(left)),
                move |d, k| d.opacity(start + (1. - start) * k),
            )
            .child(row)
            .into_any_element();
    }
    let total = super::motion::played(effective_delay.saturating_add(base_dur)).max(1);
    let dur_f = super::motion::played(base_dur).max(1) as f32;
    let dly_f = super::motion::played(effective_delay) as f32;
    let left = total.saturating_sub(gone).max(1);
    let gone_f = gone as f32;
    let left_f = left as f32;
    let slide_px = t.motion.pop_rise_px;
    div()
        .relative()
        .with_animation(
            SharedString::from(format!("{row_key}-in")),
            gpui::Animation::new(std::time::Duration::from_millis(left)),
            move |d, k| {
                let now_ms = gone_f + k * left_f;
                let u = ((now_ms - dly_f) / dur_f).clamp(0., 1.);
                let e = crate::theme::easing::spring(u);
                d.opacity(e.min(1.)).top(px(slide_px * (1. - e)))
            },
        )
        .child(row)
        .into_any_element()
}

pub fn render(blocks: &[Block], run: Range<usize>, cx: &ItemContext, t: &Theme) -> AnyElement {
    let streaming = cx.busy && cx.last;
    let calls = calls(blocks, &run, streaming);
    let all: Vec<&ToolCall> = calls.iter().map(|(_, c)| *c).collect();
    // Agents side by side get their own card, folded until you open it,
    // even while they work (`agents_card`).
    let agents = super::agent_roster::Counts::of_calls(&all).total;
    if agents > 0 && agents == all.len() {
        let open = cx.detailed != cx.open_groups.contains(&run.start);
        return super::agents_card::render(blocks, run, open, cx, t);
    }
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
    let live = streaming && run.end == blocks.len();
    let running = all.iter().rev().find(|c| c.status == ToolStatus::Running);
    let words = summary(&all);
    let (state, chat, msg, start) = (cx.state.clone(), cx.chat, cx.index, run.start);
    let live_step = running.filter(|_| live);
    let agents_running = all
        .iter()
        .filter(|c| c.status == ToolStatus::Running && crate::state::is_agent_tool(&c.target))
        .count();
    let touched = (!open && live_step.is_none()).then(|| touched_paths(&all)).flatten();
    let pictures = (!open)
        .then(|| {
            message::step_pictures(
                run.clone()
                    .filter_map(|i| match &blocks[i] {
                        Block::Tool(c) => Some(c.images.iter()),
                        _ => None,
                    })
                    .flatten(),
                &format!("wg-{chat}-{msg}-{start}"),
                cx,
                t,
            )
        })
        .flatten();

    let roster = super::agent_roster::Counts::of_calls(&all);
    let only_agents = roster.total > 0 && roster.total == all.len();
    let header_title = match live_step {
        Some(c) if crate::state::is_agent_tool(&c.target) && agents_running > 0 => {
            super::agent_roster::Counts { running: agents_running, ..roster }.run_line()
        }
        Some(c) => live_words(&all).unwrap_or_else(|| step_label(c)),
        None if only_agents => roster.run_line(),
        None if newest => live_words(&all).unwrap_or_else(|| words.clone()),
        None => words.clone(),
    };
    let chev_key = format!("wg-chev-{chat}-{msg}-{start}");
    let chevron = super::button::animated_disclosure(&chev_key, open, t.colors.text_muted, t);
    let took: u64 = all.iter().filter_map(|c| c.took).map(|d| d.as_secs()).sum();
    let wg_hover_key = format!("wg-hdr-{chat}-{msg}-{start}");

    let header_row = div()
        .flex()
        .items_center()
        .gap(t.space.xs + px(2.))
        .min_h(t.size.quiet_line)
        .px(t.space.xs)
        .text_size(t.text.body_sm)
        .text_color(t.colors.text_muted)
        .child(
            div()
                .w(t.size.chevron)
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(chevron),
        )
        .child(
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
                    .font_features(Theme::tabular_nums())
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
                    .font_features(Theme::tabular_nums())
                    .child(format!("{stopped} stopped")),
            )
        })
        .when(adds + dels > 0, |d| d.child(message::diff_counts(adds, dels, t)))
        .when(adds + dels == 0 && took > 0 && !live, |d| {
            d.child(hover_meta(
                &wg_hover_key,
                div()
                    .flex_none()
                    .font_family(t.font_mono.clone())
                    .text_size(t.size.text_meta)
                    .child(super::chat_view::elapsed(took)),
                t,
            ))
        });

    let header_inner = div()
        .flex()
        .items_center()
        .min_w_0()
        .child(div().flex_1().min_w_0().child(hover_bg_fill(&wg_hover_key, header_row, t)))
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
    .on_hover({
        let k = wg_hover_key.clone();
        move |h, window, _| {
            if super::step_state::set_hovered(&k, h) {
                window.refresh();
            }
        }
    })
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
            .pl(t.size.step_indent)
            .gap(t.space.xs)
            .mt(t.space.xs)
            .children(problem_rows)
    });

    let folded = if open { done_before_work(blocks, &shown) } else { 0 };
    let fold_key = format!("done-fold-{chat}-{msg}-{start}");
    let fold_open = cx.ui_toggles.contains(&fold_key);
    let done_row = (folded > 0).then(|| {
        let label = steps_done_label(blocks, &shown[..folded]);
        let st = cx.state.clone();
        let key = fold_key.clone();
        let fold_hover_key = format!("done-fold-hv-{chat}-{msg}-{start}");
        let inner_row = div()
            .flex()
            .items_center()
            .gap(t.space.xs + px(2.))
            .min_h(t.size.quiet_line)
            .px(t.space.xs)
            .text_size(t.text.body_sm)
            .text_color(t.colors.text_muted)
            .child(
                div()
                    .w(t.size.chevron)
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(super::button::animated_disclosure(&fold_key, fold_open, t.colors.text_muted, t)),
            )
            .child(
                div()
                    .size(t.size.step_icon)
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon("icons/layers.svg", t.size.step_icon, t.colors.text_muted)),
            )
            .child(div().font_weight(gpui::FontWeight::MEDIUM).text_color(t.colors.text).child(label.clone()))
            .child(div().flex_1());
        super::button::KeyRow::new(
            SharedString::from(format!("done-fold-btn-{chat}-{msg}-{start}")),
            SharedString::from(label),
            hover_bg_fill(&fold_hover_key, inner_row, t),
        )
        .w_full()
        .expanded(fold_open)
        .on_hover({
            let k = fold_hover_key.clone();
            move |h, window, _| {
                if super::step_state::set_hovered(&k, h) {
                    window.refresh();
                }
            }
        })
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
    let mut step_rows: Vec<(usize, AnyElement)> = Vec::new();
    if let Some(row) = done_row {
        step_rows.push((shown[0], row));
    }
    for entry in grouped {
        match entry {
            GroupedStep::Single(i) => {
                if let Some(el) = render_step_row(blocks, i, cx, t) {
                    step_rows.push((i, el));
                }
            }
            GroupedStep::Group { kind, indices } => {
                let first_i = indices[0];
                let count = indices.len();
                let sub_key = format!("subgrp-{chat}-{msg}-{start}-{first_i}");
                let sub_hover_key = format!("subgrp-hv-{chat}-{msg}-{start}-{first_i}");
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
                let sub_row = div()
                    .flex()
                    .items_center()
                    .gap(t.space.xs + px(2.))
                    .min_h(t.size.quiet_line)
                    .px(t.space.xs)
                    .text_size(t.text.body_sm)
                    .text_color(t.colors.text_muted)
                    .child(
                        div()
                            .w(t.size.chevron)
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(super::button::animated_disclosure(&sub_key, sub_open, t.colors.text_muted, t)),
                    )
                    .child(
                        div()
                            .size(t.size.step_icon)
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(kind.icon(), t.size.step_icon, t.colors.text_muted)),
                    )
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(t.colors.text)
                            .child(label.clone()),
                    )
                    .child(div().flex_1())
                    .when(
                        total_lines > 0 && adds + dels == 0 && kind != SubKind::Look,
                        |d| {
                            d.child(hover_meta(
                                &sub_hover_key,
                                div()
                                    .flex_none()
                                    .font_family(t.font_mono.clone())
                                    .text_size(t.text.caption)
                                    .child(lines_label(total_lines)),
                                t,
                            ))
                        },
                    )
                    .when(adds + dels > 0, |d| d.child(message::diff_counts(adds, dels, t)));

                let group_header = super::button::KeyRow::new(
                    SharedString::from(format!("subgrp-btn-{chat}-{msg}-{start}-{first_i}")),
                    SharedString::from(format!(
                        "{label}, {}",
                        if sub_open { "expanded" } else { "collapsed" }
                    )),
                    div()
                        .flex()
                        .items_center()
                        .min_w_0()
                        .child(div().flex_1().min_w_0().child(hover_bg_fill(&sub_hover_key, sub_row, t)))
                        .children(
                            (!sub_open)
                                .then(|| {
                                    message::step_pictures(
                                        pictures.iter().copied(),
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
                .on_hover({
                    let k = sub_hover_key.clone();
                    move |h, window, _| {
                        if super::step_state::set_hovered(&k, h) {
                            window.refresh();
                        }
                    }
                })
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
                                .pl(t.size.step_indent)
                                .mt(px(2.))
                                .children(
                                    indices
                                        .iter()
                                        .enumerate()
                                        .filter_map(|(k, &i)| {
                                            render_step_row(blocks, i, cx, t).map(|row| {
                                                wrap_row_appear(
                                                    &format!("wg-row-{chat}-{msg}-{i}"),
                                                    k,
                                                    row,
                                                    t,
                                                )
                                            })
                                        }),
                                ),
                        )
                    })
                    .into_any_element();
                step_rows.push((first_i, el));
            }
        }
    }

    let exp_key = format!("wg-exp-{chat}-{msg}-{start}");
    let reduced = super::motion::reduced_motion();
    let frame = super::step_state::group_expand_frame(&exp_key, open, t.motion.step_expand_ms);
    let show_steps = if reduced { open } else { frame.open || frame.animating };
    // Before the group has ever been laid out open there is no measured
    // height to animate to: the first open grows a height cap from 0 to a
    // generous estimate (a row and its spacing per step) instead.
    let first_open_cap = f32::from(t.size.row + t.space.xs) * step_rows.len() as f32
        + f32::from(t.space.xs);
    let steps = show_steps.then(|| {
        let mut inner = div()
            .flex()
            .flex_col()
            .pl(t.size.step_indent)
            .mt(t.space.xs)
            .relative()
            .child(
                gpui::canvas(
                    {
                        let k = exp_key.clone();
                        move |b, _, _| {
                            super::step_state::set_measured_height(&k, f32::from(b.size.height));
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .children(step_rows.into_iter().enumerate().map(|(n, (i, row))| {
                let appeared = wrap_row_appear(&format!("wg-row-{chat}-{msg}-{i}"), n, row, t);
                div().py(px(1.)).child(appeared)
            }))
            .into_any_element();

        use gpui::AnimationExt as _;
        if reduced {
            if let Some(_) = super::motion::changed_at(&exp_key, open as u64, t.motion.reduced_fade_ms) {
                let ms = super::motion::played(t.motion.reduced_fade_ms).max(1);
                inner = div()
                    .with_animation(
                        SharedString::from(format!("{exp_key}-r")),
                        gpui::Animation::new(std::time::Duration::from_millis(ms)),
                        move |d, k| d.opacity(k),
                    )
                    .child(inner)
                    .into_any_element();
            }
            return inner;
        }

        if frame.animating {
            let ms = super::motion::played(frame.remaining_ms).max(1);
            let start_p = frame.progress;
            let from_h = frame.from_height;
            let to_h = frame.to_height;
            let fade_start = t.motion.step_expand_fade_start;
            let expanding = to_h > from_h;
            return div()
                .overflow_hidden()
                .with_animation(
                    SharedString::from(format!("{exp_key}-anim-{open}")),
                    gpui::Animation::new(std::time::Duration::from_millis(ms)),
                    move |d, k| {
                        let p = (start_p + (1. - start_p) * k).clamp(0., 1.);
                        let e = crate::theme::easing::step_expand(p);
                        let h = (from_h + (to_h - from_h) * e).max(0.);
                        let alpha = if expanding {
                            super::step_state::expand_content_opacity(e, fade_start)
                        } else {
                            super::step_state::expand_content_opacity(1. - e, fade_start)
                        };
                        d.h(px(h)).opacity(alpha)
                    },
                )
                .child(inner)
                .into_any_element();
        }

        if open && super::motion::changed_at(&exp_key, 1, t.motion.step_expand_ms).is_some() {
            let ms = super::motion::played(t.motion.step_expand_ms).max(1);
            let fade_start = t.motion.step_expand_fade_start;
            return div()
                .with_animation(
                    SharedString::from(format!("{exp_key}-first-open")),
                    gpui::Animation::new(std::time::Duration::from_millis(ms)),
                    move |d, k| {
                        let e = crate::theme::easing::step_expand(k);
                        let d = d
                            .opacity(super::step_state::expand_content_opacity(e, fade_start));
                        // Done: no cap, so nothing is clipped at rest.
                        if k >= 1. {
                            d
                        } else {
                            d.overflow_hidden().max_h(px(first_open_cap * e))
                        }
                    },
                )
                .child(inner)
                .into_any_element();
        }

        inner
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

    #[test]
    fn one_line_reads_singular() {
        assert_eq!(lines_label(1), "· 1 line");
        assert_eq!(lines_label(3), "· 3 lines");
    }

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
