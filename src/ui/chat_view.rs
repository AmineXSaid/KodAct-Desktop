//! The conversation: a virtualized list (GPUI's `list`) that follows the
//! newest message while you are at the bottom and stays put when you scroll
//! up to read. While a reply plays, a working line sits at the end.

use std::time::Duration;

use std::time::Instant;

use gpui::{
    div, list, prelude::*, px, Animation, AnimationExt, Context, Entity, FollowMode,
    FontWeight, IntoElement, ListAlignment, ListState, Render, SharedString, Task, Window,
};

use super::activity::Activity;
use super::message::{self, ItemContext};
use crate::state::{AppState, Block, Chat, Message, ToolKind, ToolStatus, Verdict};
use crate::theme::ActiveTheme;

/// How near the end (px) the transcript keeps following it.
const FOLLOW: f32 = 160.;

pub struct ChatView {
    state: Entity<AppState>,
    /// The open list of earlier versions, kept while it leaves.
    versions_presence: super::motion::Presence<(usize, usize)>,
    list: ListState,
    shown_chat: Option<usize>,
    shown_count: usize,
    /// The chat's version, and how many messages are queued.
    shown_version: (u64, usize),
    /// The chat and version whose document cards were last given previews.
    thumbs_checked: (Option<usize>, u64),
    /// Re-renders the working line's timer every second while a reply plays.
    ticker: Option<Task<()>>,
    /// The working line: the step's mark, what the work is about (its
    /// headline), the step in words (its tooltip), and when the headline
    /// began (its timer restarts when the work moves on, not at each step).
    step: Option<(Activity, String, Option<String>, Instant)>,
    /// You scrolled more than `FOLLOW` px up from the end: the transcript
    /// stops following it, and "Jump to latest" shows.
    away: bool,
    /// Something new arrived below while you were away: the pill's dot.
    new_below: bool,
    /// The list follows the end (as it last said, scrolling).
    following: bool,
    /// Gliding to the end after "Jump to latest": when it began, and how
    /// far from the end it began.
    glide: Option<(Instant, f32)>,
    /// The find move last scrolled to.
    shown_find: u64,
    /// The jump (tasks, approvals) last scrolled to.
    shown_jump: u64,
    /// A jump to a block still finding it: its message, and where the
    /// block turned out to be drawn (`message::Reveal`).
    reveal: Option<(usize, std::rc::Rc<message::Reveal>)>,
    /// Frames the reveal has looked for its block; it gives up after a few.
    reveal_tries: u8,
    /// The comment box's field, and the line it was last emptied for.
    comment: Option<gpui::Entity<gpui::component::input::TextareaState>>,
    comment_for: Option<(usize, usize, usize, usize)>,
    /// The waiting command's editor, and the card it was last filled for.
    command: Option<gpui::Entity<gpui::component::input::TextareaState>>,
    command_for: Option<(usize, usize, usize)>,
    _other_subs: Vec<gpui::Subscription>,
}

impl ChatView {
    pub fn new(state: Entity<AppState>, cx: &mut Context<Self>) -> Self {
        let list = ListState::new(0, ListAlignment::Top, px(800.));
        list.set_follow_mode(FollowMode::Tail);
        // Following the tail stops when you scroll up and starts again at
        // the bottom; the button shows in between.
        let me = cx.weak_entity();
        // The list is still borrowed while it reports a scroll: note only
        // whether it follows, and let `render` measure how far up you are.
        list.set_scroll_handler(move |ev, _, cx| {
            let following = ev.is_following_tail;
            let _ = me.update(cx, |v: &mut ChatView, cx| {
                v.following = following;
                // The turn map's thumb follows the scroll.
                cx.notify();
            });
        });
        cx.observe(&state, |this, _, cx| {
            this.sync(cx);
            cx.notify();
        })
        .detach();
        let mut view = Self {
            state,
            versions_presence: Default::default(),
            list,
            shown_chat: None,
            shown_count: 0,
            shown_version: (0, 0),
            thumbs_checked: (None, 0),
            ticker: None,
            step: None,
            away: false,
            new_below: false,
            following: true,
            glide: None,
            shown_find: 0,
            shown_jump: 0,
            reveal: None,
            reveal_tries: 0,
            comment: None,
            comment_for: None,
            command: None,
            command_for: None,
            _other_subs: vec![],
        };
        view.sync(cx);
        view
    }

    /// Bring the list in line with the state: a new chat resets it, new
    /// messages are spliced in, and any change re-measures (streaming grows
    /// the last item; opening a tool row grows another).
    fn sync(&mut self, cx: &mut Context<Self>) {
        let s = self.state.read(cx);
        // The last row holds the working line and what you queued.
        let busy = s.busy();
        let tail = busy;
        let (id, count, version) = match s.chat() {
            Some(c) => (Some(c.id), c.messages.len() + tail as usize, (c.version, 0)),
            None => (None, 0, (0, 0)),
        };
        if id != self.shown_chat {
            self.list.reset(count);
            self.list.set_follow_mode(FollowMode::Tail);
            self.following = true;
            self.away = false;
        } else if count > self.shown_count {
            self.list
                .splice(self.shown_count..self.shown_count, count - self.shown_count);
            self.list.remeasure();
        } else if count < self.shown_count {
            self.list.reset(count);
        } else if version != self.shown_version {
            self.list.remeasure();
        }
        let grew = id == self.shown_chat && (count != self.shown_count || version != self.shown_version);
        (self.shown_chat, self.shown_count, self.shown_version) = (id, count, version);
        // Within `FOLLOW` px of the end, new content keeps the end in view;
        // further up it waits, and the pill's dot says something came.
        if grew && self.glide.is_none() {
            if !self.list.is_following_tail() && self.from_end() <= FOLLOW {
                self.list.set_follow_mode(FollowMode::Tail);
            self.following = true;
            } else if self.away {
                self.new_below = true;
            }
        }

        // The chat's document cards get their first page and page count, drawn
        // off the UI thread; looked for when the chat changes, not every frame
        // (finding a card's preview hashes the file).
        if (id, version.0) != self.thumbs_checked {
            self.thumbs_checked = (id, version.0);
            let s = self.state.read(cx);
            let want: Vec<crate::state::FileRef> = s
                .chat()
                .map(|c| {
                    c.messages
                        .iter()
                        .filter_map(|m| match m {
                            Message::Assistant { blocks } => Some(blocks.iter()),
                            _ => None,
                        })
                        .flatten()
                        .filter_map(|b| match b {
                            Block::File(f) if crate::strip::applies(f) => (!s
                                .card_strips
                                .contains_key(&crate::strip::key(f)))
                            .then(|| f.clone()),
                            _ => None,
                        })
                        .collect()
                })
                .unwrap_or_default();
            if !want.is_empty() {
                let st = self.state.clone();
                cx.defer(move |cx| st.update(cx, |s, cx| s.want_strips(want, cx)));
            }
        }

        // A find move: its match comes to the top of the view.
        let find = self
            .state
            .read(cx)
            .find
            .as_ref()
            .map(|f| (f.seq, f.current()));
        if let Some((seq, Some(ix))) = find {
            if seq != self.shown_find && ix < count {
                self.list.scroll_to(gpui::ListOffset {
                    item_ix: ix,
                    offset_in_item: px(0.),
                });
                self.away = true;
            }
        }
        self.shown_find = find.map_or(0, |(seq, _)| seq);

        // A jump from the task panel or the approvals list.
        // A block in it: the message comes to the top first, so it is laid
        // out, then the block's row is scrolled to once its place is known.
        if let Some((seq, ix, block)) = self.state.read(cx).jump {
            if seq != self.shown_jump && ix < count {
                self.list.scroll_to(gpui::ListOffset {
                    item_ix: ix,
                    offset_in_item: px(0.),
                });
                self.away = true;
                self.reveal_tries = 0;
                self.reveal = block.map(|block| {
                    (
                        ix,
                        std::rc::Rc::new(message::Reveal {
                            block,
                            root: Default::default(),
                            row: Default::default(),
                        }),
                    )
                });
            }
            self.shown_jump = seq;
        }

        if busy && self.ticker.is_none() {
            self.ticker = Some(cx.spawn(async move |this, cx| loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            }));
        } else if !busy {
            self.ticker = None;
        }

        // Follow the step, restarting its timer when it changes.
        let step = if busy {
            let s = self.state.read(cx);
            s.chat().and_then(|c| {
                // Between a goal's turns KodAct CLI checks it, then goes on.
                let between = !matches!(c.messages.last(), Some(Message::Assistant { .. }));
                if between
                    && s.goals.get(&c.id).map(|g| g.status) == Some(crate::state::GoalStatus::Working)
                {
                    let words = match c.messages.last() {
                        Some(Message::Notice { .. }) => "Going on toward the goal",
                        _ => "Checking the goal",
                    };
                    return Some((Activity::Waiting, words.to_string(), None));
                }
                let (activity, words) = step_of(s, c)?;
                // The step itself shows in its own row above (Reading a
                // file, Running the tests): the line says what the work is
                // about instead, and keeps the step for its tooltip. States
                // with no row of their own, and a turn with no headline yet,
                // keep their words. Never your own message read back.
                let about = headline(c, s.headlines.get(&c.id).map(String::as_str));
                // A step with a row of its own, before the headline comes:
                // just "Working", not the row's words again.
                let own_row = !matches!(
                    activity,
                    Activity::Waiting | Activity::Thinking | Activity::Replying
                );
                // The thought being written already says so, pulsing.
                let thought = matches!(
                    c.messages.last(),
                    Some(Message::Assistant { blocks }) if matches!(blocks.last(), Some(Block::Thinking { .. }))
                );
                if thought || activity == Activity::Agents {
                    return None;
                }
                // A question waits in the composer, under its own line.
                if activity == Activity::AwaitingYou && asks_question(c) {
                    return None;
                }
                Some(match (activity, about) {
                    (Activity::AwaitingYou, _) => (activity, "Waiting for you".into(), waiting_on(c)),
                    (Activity::Compacting, _) => (activity, words, None),
                    (_, Some(about)) => (activity, about, Some(words)),
                    (_, None) if own_row => (activity, "Working".into(), Some(words)),
                    (_, None) => (activity, words, None),
                })
            })
        } else {
            None
        };
        // One timer for the turn, whatever the line says meanwhile: the
        // turn's own start, so the side panel's live line reads the same.
        let turn_at = {
            let s = self.state.read(cx);
            s.chat().and_then(|c| s.turn_started(c.id))
        };
        match (step, &mut self.step) {
            (Some((activity, label, detail)), Some((a, shown, d, _))) => {
                *a = activity;
                *shown = label;
                *d = detail;
            }
            (Some((activity, label, detail)), _) => {
                self.step = Some((activity, label, detail, turn_at.unwrap_or_else(Instant::now)))
            }
            (None, _) => self.step = None,
        }
    }
}

/// What the reply is doing right now, as the working line shows it: the
/// kind of work (its mark) and the step in words.
pub(super) fn step_of(s: &crate::state::AppState, c: &Chat) -> Option<(Activity, String)> {
    let mode = s.mode;
    let runs: &[crate::state::AgentRun] = s.agents.get(&c.id).map_or(&[], |r| r.as_slice());
    let clip = |s: &str| {
        if s.chars().count() > 48 {
            format!("{}…", s.chars().take(47).collect::<String>())
        } else {
            s.to_string()
        }
    };
    let blocks = match c.messages.last() {
        Some(Message::Assistant { blocks }) => blocks.as_slice(),
        Some(Message::Notice { text, .. }) if text.as_ref() == crate::state::COMPACTING => {
            return Some((Activity::Compacting, "Compacting the conversation".into()));
        }
        _ => &[],
    };
    // Agents started in this reply, and how many still run: as Claude
    // Code says it, "Running 3 agents", then "Running 2 of 3 agents".
    let (running, started) = blocks.iter().fold((0, 0), |(r, n), b| match b {
        Block::Tool(t) if crate::state::is_agent_tool(&t.target) => {
            (r + usize::from(t.status == ToolStatus::Running), n + 1)
        }
        _ => (r, n),
    });
    if running > 1 {
        return Some((Activity::Agents, agents_line(running, started)));
    }
    let doc = writing_doc(c, mode);
    Some(match blocks.last() {
        Some(Block::Permission {
            verdict: Verdict::Pending,
            ..
        }) => (Activity::AwaitingYou, "Waiting for your answer".into()),
        Some(Block::Tool(t)) if t.status == ToolStatus::Running => {
            let target = clip(&t.target);
            match t.kind {
                ToolKind::Read => (Activity::Reading, format!("Reading {target}")),
                ToolKind::Edit if doc => (Activity::WritingDoc, format!("Writing {target}")),
                ToolKind::Edit => (Activity::Editing, format!("Editing {target}")),
                ToolKind::Write if doc => (Activity::WritingDoc, format!("Writing {target}")),
                ToolKind::Write => (Activity::WritingCode, format!("Writing {target}")),
                ToolKind::Bash => match &t.note {
                    Some(note) => (Activity::Running, clip(note)),
                    None => (Activity::Running, format!("Running {target}")),
                },
                ToolKind::Search => (
                    Activity::Searching,
                    format!("Searching the project for {target}"),
                ),
                ToolKind::WebSearch => (
                    Activity::SearchingWeb,
                    format!("Searching the web for {target}"),
                ),
                ToolKind::Web => (
                    Activity::Fetching,
                    format!(
                        "Fetching {}",
                        t.target
                            .split("://")
                            .nth(1)
                            .unwrap_or(&t.target)
                            .split('/')
                            .next()
                            .unwrap_or_default()
                    ),
                ),
                // The agent's task, then what it does now:
                // "Map the chat pipeline · Reading backend.rs".
                ToolKind::Other if crate::state::is_agent_tool(&t.target) => {
                    let task = t.note.as_deref().filter(|n| !n.trim().is_empty());
                    let run = runs
                        .iter()
                        .filter(|r| r.ended.is_none())
                        .find(|r| task.is_some_and(|n| r.task == n))
                        .or_else(|| runs.iter().rev().find(|r| r.ended.is_none()));
                    let task = task.map(str::to_string).or_else(|| run.map(|r| r.task.clone()));
                    (Activity::Agent, agent_line(task.as_deref(), run.map_or(&[], |r| r.steps.as_slice())))
                }
                ToolKind::Other if doc => (Activity::WritingDoc, "Writing the plan".into()),
                ToolKind::Other => match &t.note {
                    Some(note) => (Activity::Tool, clip(note)),
                    None => (Activity::Tool, format!("Using {}", tool_name(&t.target))),
                },
            }
        }
        Some(Block::Thinking { .. }) => (Activity::Thinking, "Thinking it through".into()),
        Some(Block::Text(_)) if doc => (Activity::WritingDoc, "Writing the plan".into()),
        Some(Block::Text(_)) => (Activity::Replying, "Writing the reply".into()),
        // A step just ended, or a question was answered: the model goes
        // over what it got, said with what that was.
        Some(_) => (
            Activity::Thinking,
            after_steps(blocks).unwrap_or_else(|| "Thinking about the result".into()),
        ),
        None => (Activity::Waiting, "Waiting…".into()),
    })
}

/// One agent at work: its task, then the step it is on ("Map the chat
/// pipeline · Reading backend.rs"); its task alone between its steps;
/// "Running an agent" when it has no task to name.
fn agent_line(task: Option<&str>, steps: &[crate::state::AgentStep]) -> String {
    let task = task.map(|t| clip_words(t.trim())).filter(|t| !t.is_empty());
    let now = steps.iter().rev().find(|s| s.ended.is_none()).map(|s| {
        let what = s.what.trim();
        let file = what.rsplit(['/', '\\']).next().unwrap_or(what);
        match s.kind {
            ToolKind::Read => format!("Reading {file}"),
            ToolKind::Edit => format!("Editing {file}"),
            ToolKind::Write => format!("Writing {file}"),
            ToolKind::Bash if s.described => clip_words(what),
            ToolKind::Bash => format!("Running {}", clip_words(what)),
            ToolKind::Search => format!("Searching for {}", clip_words(what)),
            ToolKind::WebSearch => format!("Searching the web for {}", clip_words(what)),
            ToolKind::Web => "Fetching a page".to_string(),
            ToolKind::Other => clip_words(what),
        }
    });
    match (task, now) {
        (Some(task), Some(now)) => format!("{task} · {now}"),
        (Some(task), None) => task,
        (None, Some(now)) => format!("Agent · {now}"),
        (None, None) => "Running an agent".into(),
    }
}

/// Several agents at once: "Running 3 agents", then, as they end,
/// "Running 2 of 3 agents".
fn agents_line(running: usize, started: usize) -> String {
    if started > running {
        format!("Running {running} of {started} agents")
    } else {
        format!("Running {running} agents")
    }
}

/// Between two steps: what the model goes over, named after the step that
/// just ended ("Going over chat_view.rs and markdown.rs", "Looking at what
/// cargo test printed"). Calls of one kind in a row count together. None
/// when the last block is no finished call.
fn after_steps(blocks: &[Block]) -> Option<String> {
    let name = |s: &str| -> String {
        let base = s.rsplit(['/', '\\']).next().unwrap_or(s);
        if base.chars().count() > 40 {
            format!("{}…", base.chars().take(39).collect::<String>())
        } else {
            base.to_string()
        }
    };
    match blocks.last()? {
        Block::Permission { .. } => Some("Carrying on with your answer".into()),
        Block::Tool(last) if last.status != ToolStatus::Running => {
            // The run of finished calls of this kind at the end.
            let run: Vec<&crate::state::ToolCall> = blocks
                .iter()
                .rev()
                .map_while(|b| match b {
                    Block::Tool(t) if t.kind == last.kind && t.status != ToolStatus::Running => Some(t),
                    _ => None,
                })
                .collect();
            let files = |verb: &str, rest: &str| -> String {
                let mut names: Vec<String> = vec![];
                for t in run.iter().rev() {
                    let n = name(&t.target);
                    if !names.contains(&n) {
                        names.push(n);
                    }
                }
                match names.as_slice() {
                    [one] => format!("{verb} {one}{rest}"),
                    [a, b] => format!("{verb} {a} and {b}{rest}"),
                    _ => format!("{verb} the {} files{rest}", names.len()),
                }
            };
            // A command by itself (`cargo test`), not its description.
            let what = |t: &crate::state::ToolCall| t.target.to_string();
            Some(match last.status {
                ToolStatus::Failed => format!(
                    "Looking into why {} failed",
                    match last.kind {
                        ToolKind::Bash => clip_words(&what(last)),
                        ToolKind::Read => format!("reading {}", name(&last.target)),
                        ToolKind::Edit | ToolKind::Write => format!("the change to {}", name(&last.target)),
                        ToolKind::Search => "the search".into(),
                        ToolKind::WebSearch => "the web search".into(),
                        ToolKind::Web => "fetching the page".into(),
                        ToolKind::Other if crate::state::is_agent_tool(&last.target) => "the agent".into(),
                        ToolKind::Other => tool_name(&last.target),
                    }
                ),
                ToolStatus::Declined => "Finding another way, since you said no".into(),
                ToolStatus::Interrupted => "Picking up after the stop".into(),
                _ => match last.kind {
                    ToolKind::Read => files("Going over", ""),
                    ToolKind::Edit | ToolKind::Write => files("Checking the change to", ""),
                    ToolKind::Bash if run.len() > 1 => {
                        format!("Looking at what the {} commands printed", run.len())
                    }
                    ToolKind::Bash => format!("Looking at what {} printed", clip_words(&what(last))),
                    ToolKind::Search => format!("Going over the matches for {}", clip_words(&last.target)),
                    ToolKind::WebSearch => {
                        format!("Going over the results for {}", clip_words(&last.target))
                    }
                    ToolKind::Web => "Reading the page it fetched".into(),
                    // As Claude Code's "Done", then what comes of it.
                    ToolKind::Other if crate::state::is_agent_tool(&last.target) => {
                        match (run.len(), last.note.as_deref().filter(|n| !n.trim().is_empty())) {
                            (1, Some(task)) => format!("Going over what {} found", lower_first(&clip_words(task))),
                            (1, None) => "Going over what the agent found".into(),
                            (n, _) => format!("Going over what the {n} agents found"),
                        }
                    }
                    ToolKind::Other => format!("Looking at what {} returned", tool_name(&last.target)),
                },
            })
        }
        _ => None,
    }
}

/// "Map the chat pipeline" as it reads mid-sentence: "map the chat
/// pipeline". A word in capitals (API, README) stays as it is.
fn lower_first(s: &str) -> String {
    let first = s.split_whitespace().next().unwrap_or_default();
    if first.chars().skip(1).any(char::is_uppercase) {
        return s.to_string();
    }
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_lowercase().collect::<String>() + c.as_str())
}

/// A command or query cut to fit the working line, at a word.
fn clip_words(s: &str) -> String {
    let s = s.lines().next().unwrap_or_default().trim();
    if s.chars().count() <= 36 {
        return s.to_string();
    }
    let cut: String = s.chars().take(35).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(a, _)| a).to_string();
    format!("{cut}…")
}

/// What the reply waits on you for, as the waiting line says it:
/// "permission · cargo bench", "question · Which stack?".
/// The chat waits on a question (AskUserQuestion), not a permission.
fn asks_question(c: &Chat) -> bool {
    matches!(c.messages.last(), Some(Message::Assistant { blocks }) if blocks.iter().any(|b| matches!(b, Block::Permission { verdict: Verdict::Pending, info, .. } if !info.questions.is_empty())))
}

pub(super) fn waiting_on(c: &Chat) -> Option<String> {
    let Some(Message::Assistant { blocks }) = c.messages.last() else {
        return None;
    };
    let Some(Block::Permission {
        title,
        detail,
        verdict: Verdict::Pending,
        info,
    }) = blocks.last()
    else {
        return None;
    };
    let clip = |s: &str| crate::preview_text::first_line(s, 56).unwrap_or_default();
    // What it is about: the command's first two words, the file's name, or
    // the page's host; never the why.
    let what = info.row.and_then(|r| match blocks.get(r) {
        Some(Block::Tool(call)) => Some(match call.kind {
            ToolKind::Bash => call
                .target
                .split_whitespace()
                .take(2)
                .collect::<Vec<_>>()
                .join(" "),
            ToolKind::Edit | ToolKind::Write | ToolKind::Read => call
                .target
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or_default()
                .to_string(),
            ToolKind::Web => call
                .target
                .split("://")
                .nth(1)
                .unwrap_or(&call.target)
                .split('/')
                .next()
                .unwrap_or_default()
                .to_string(),
            _ => String::new(),
        }),
        _ => None,
    });
    Some(match info.questions.first() {
        Some(q) => format!("question · {}", clip(&q.text)),
        None => match what.filter(|w| !w.is_empty()) {
            Some(w) => format!("permission · {}", clip(&w)),
            None if !detail.trim().is_empty() => format!("permission · {}", clip(detail)),
            None => format!("permission · {}", clip(title)),
        },
    })
}

/// What the work is about, for the working line: the task the model marked
/// in progress in its task list; else what the model said, in a few words,
/// it is doing about your latest message (`title::headline`). None until
/// then: the line shows the step, never your own message read back.
fn headline(c: &Chat, about: Option<&str>) -> Option<String> {
    let clip = |s: &str| {
        let s = s.trim();
        if s.chars().count() > 60 {
            format!("{}…", s.chars().take(59).collect::<String>().trim_end())
        } else {
            s.to_string()
        }
    };
    // The task in progress, from the reply's own list: only what came after
    // your latest message, so a task an earlier reply left marked in
    // progress never names the work of a later one.
    let task = c
        .messages
        .iter()
        .rev()
        .take_while(|m| !matches!(m, Message::User { .. }))
        .find_map(|m| match m {
        Message::Assistant { blocks } => blocks.iter().rev().find_map(|b| match b {
            Block::Tool(t) if super::todo_card::is_todo(t) => Some(
                super::todo_card::TodoList::from_call(t)
                    .items
                    .into_iter()
                    .find(|x| x.state == super::todo_card::TodoState::Active)
                    .map(|x| x.doing.unwrap_or(x.text)),
            ),
            _ => None,
        }),
        _ => None,
    });
    match (task, about) {
        (Some(Some(task)), _) => Some(clip(&task)),
        (_, Some(about)) if !about.trim().is_empty() => Some(clip(about)),
        _ => None,
    }
}

/// A tool's name as people say it: an MCP tool (`mcp__github__create_issue`)
/// as "create issue (github)".
fn tool_name(target: &str) -> String {
    match target
        .strip_prefix("mcp__")
        .and_then(|r| r.split_once("__"))
    {
        Some((server, tool)) => format!("{} ({server})", tool.replace('_', " ")),
        None => target.to_string(),
    }
}

/// Files KodAct writes for people to read: plans, notes, docs.
const DOC_EXTENSIONS: &[&str] = &["md", "mdx", "markdown", "txt", "rst", "adoc", "org", "docx"];

/// KodAct is writing a plan or a document right now: writing or editing a
/// document file, presenting its plan, or replying in plan mode (the reply
/// is the plan).
fn writing_doc(c: &Chat, mode: crate::modes::ModeId) -> bool {
    let Some(Message::Assistant { blocks }) = c.messages.last() else {
        return false;
    };
    match blocks.last() {
        Some(Block::Tool(t)) if t.status == ToolStatus::Running => match t.kind {
            ToolKind::Write | ToolKind::Edit => std::path::Path::new(t.target.as_ref())
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| DOC_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str())),
            ToolKind::Other => t.target.to_ascii_lowercase().contains("plan"),
            _ => false,
        },
        Some(Block::Text(_)) => mode == crate::modes::ModeId::Plan,
        _ => false,
    }
}

impl ChatView {
    /// How far the view is from the end of the conversation, in px.
    fn from_end(&self) -> f32 {
        let max = f32::from(self.list.max_offset_for_scrollbar().y);
        let at = -f32::from(self.list.scroll_px_offset_for_scrollbar().y);
        (max - at).max(0.)
    }

    /// Back to the newest message: a glide to the end (280ms, move), then
    /// following it again. At once under reduced motion.
    pub fn jump_to_latest(&mut self, cx: &mut Context<Self>) {
        self.away = false;
        self.new_below = false;
        if super::motion::reduced_motion() {
            self.list.set_follow_mode(FollowMode::Tail);
            self.following = true;
        } else {
            self.glide = Some((Instant::now(), self.from_end()));
        }
        cx.notify();
    }

    /// One frame of the glide to the end.
    fn step_glide(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((at, from)) = self.glide else { return };
        let ms = super::motion::played(cx.theme().size.panel_in_ms) as f32;
        let k = (at.elapsed().as_millis() as f32 / ms).min(1.);
        if k >= 1. {
            self.glide = None;
            self.list.set_follow_mode(FollowMode::Tail);
            self.following = true;
            return;
        }
        let want = from * (1. - super::motion::ease_move(k));
        let now = self.from_end();
        if now > want {
            self.list.scroll_by(px(now - want));
        }
        window.request_animation_frame();
        cx.notify();
    }

    /// "Jump to latest": a pill at the reading column's right edge, 14px
    /// above the transcript's foot, rising 8px as it fades in (200ms, out);
    /// an ember dot once something new has landed below. Off centre, it
    /// stays clear of the Open buttons on file cards, which end short of
    /// the column's edge.
    fn jump_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let hover = t.colors.hover;
        let fresh = self.new_below;
        let ease = t.motion_ms;
        div()
            .absolute()
            .bottom(px(14.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .px(t.space.xl)
            .child(
                div()
                    .w_full()
                    .max_w(t.size.column)
                    .flex()
                    .justify_end()
                    .child(
                        div()
                            .id("jump-latest")
                            .map(|d| super::button::reachable(d, &t))
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .h(t.size.row)
                            .pl(px(10.))
                            .pr(px(12.))
                            .rounded(t.radius.pill)
                            .bg(t.colors.surface)
                            .border_1()
                            .border_color(t.extra.border_strong)
                            .shadow(t.elevation_popover())
                            .text_size(t.size.text_small)
                            .text_color(t.colors.text_strong)
                            .cursor_pointer()
                            .map(crate::ui::button::press)
                            .hover(move |d| d.bg(hover))
                            .child(icon_arrow(&t))
                            .child("Jump to latest")
                            .when(fresh, |d| {
                                d.child(
                                    div()
                                        .size(px(6.))
                                        .rounded_full()
                                        .bg(t.heat())
                                        .shadow(vec![t.ember_glow(6., 0., 1.)]),
                                )
                            })
                            .tooltip(move |w, cx| {
                                gpui::component::tooltip::Tooltip::new(format!(
                                    "Jump to latest ({})",
                                    super::shortcut("End")
                                ))
                                .build(w, cx)
                            })
                            .on_click(cx.listener(|this, _, _, cx| this.jump_to_latest(cx)))
                            .with_animation(
                                "jump-in",
                                Animation::new(Duration::from_millis(super::motion::played(ease)))
                                    .with_easing(gpui::ease_out_quint()),
                                |d, k| d.opacity(k).mb(px(-8.) * (1. - k)),
                            ),
                    ),
            )
    }
}

/// The pill's arrow: played once each time the pill appears.
fn icon_arrow(t: &crate::theme::Theme) -> gpui::AnyElement {
    super::anim_icon::anim_icon(
        "arrow-down",
        "jump-arrow",
        t.size.icon_sm,
        t.colors.text_strong,
        super::anim_icon::Play::Replay { n: 0, first: true },
    )
}

impl ChatView {
    /// A jump's block, once drawn: scroll so its row sits just under the
    /// top (clear of the task pill). Until then, look again next frame.
    fn finish_reveal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((ix, r)) = &self.reveal else { return };
        match (r.root.get(), r.row.get()) {
            (Some(root), Some(row)) => {
                let t = cx.theme();
                let margin = t.space.lg;
                self.list.scroll_to(gpui::ListOffset {
                    item_ix: *ix,
                    offset_in_item: (row - root - margin).max(px(0.)),
                });
                self.reveal = None;
                cx.notify();
            }
            // Not drawn (yet): look again, a few frames at most.
            _ if self.reveal_tries < 8 => {
                self.reveal_tries += 1;
                window.request_animation_frame();
            }
            _ => self.reveal = None,
        }
    }
}

impl ChatView {
    /// The "Other" field of the question card waiting on you: made once,
    /// and showing what you typed for the question the card shows.
    /// The open comment box's field, made with the first frame that needs
    /// it (it needs the window), emptied for each new line. Ctrl Enter saves.
    fn comment_field(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Entity<gpui::component::input::TextareaState>> {
        use gpui::component::input::{InputEvent, TextareaState};
        let draft = self.state.read(cx).comment_draft?;
        let input = match &self.comment {
            Some(i) => i.clone(),
            None => {
                let i = cx.new(|cx| {
                    TextareaState::new(window, cx)
                        .auto_grow(2, 6)
                        .placeholder("Comment on this line. KodAct reads it with your next message.")
                });
                let state = self.state.clone();
                self._other_subs.push(cx.subscribe_in(&i, window, move |_, i, ev: &InputEvent, _, cx| {
                    if let InputEvent::PressEnter { secondary: true, .. } = ev {
                        let text = i.read(cx).value().to_string();
                        state.update(cx, |s, cx| s.save_comment(text, cx));
                    }
                }));
                self.comment = Some(i.clone());
                i
            }
        };
        if self.comment_for != Some(draft) {
            self.comment_for = Some(draft);
            input.update(cx, |i, cx| {
                i.set_value("", window, cx);
                i.focus(window, cx);
            });
        }
        Some(input)
    }
}

impl ChatView {
    /// The editor of a waiting command, filled with it when you open it;
    /// Ctrl Enter allows what you wrote.
    fn command_field(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Entity<gpui::component::input::TextareaState>> {
        use gpui::component::input::{InputEvent, TextareaState};
        let draft = self.state.read(cx).command_draft?;
        let input = match &self.command {
            Some(i) => i.clone(),
            None => {
                let i = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 8));
                let state = self.state.clone();
                self._other_subs.push(cx.subscribe_in(&i, window, move |_, i, ev: &InputEvent, _, cx| {
                    if let InputEvent::PressEnter { secondary: true, .. } = ev {
                        let text = i.read(cx).value().to_string();
                        state.update(cx, |s, cx| s.allow_edited(text, cx));
                    }
                }));
                self.command = Some(i.clone());
                i
            }
        };
        if self.command_for != Some(draft) {
            self.command_for = Some(draft);
            let text = self
                .state
                .read(cx)
                .waiting_command()
                .map(|(.., c)| c)
                .unwrap_or_default();
            input.update(cx, |i, cx| {
                i.set_value(text, window, cx);
                i.focus(window, cx);
            });
        }
        Some(input)
    }
}

impl Render for ChatView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let comment = self.comment_field(window, cx);
        let command = self.command_field(window, cx);
        self.finish_reveal(window, cx);
        self.step_glide(window, cx);
        // Away once you are more than `FOLLOW` px up from the end.
        let away = !self.following && self.glide.is_none() && self.from_end() > FOLLOW;
        if away != self.away {
            self.away = away;
            if !away {
                self.new_below = false;
            }
        }
        let versions_frame = {
            let (now, out) = (
                self.state.read(cx).versions_open,
                cx.theme().size.menu_out_ms,
            );
            self.versions_presence.frame(now, out, window)
        };
        let reveal = self.reveal.clone();
        let state = self.state.clone();
        let step = self.step.clone();
        // A plain ask floats above the composer, below the chat.
        let docked = super::perm_panel::waiting(state.read(cx)).is_some();
        // Only when there is something below to jump to: a short chat, or
        // one that stopped following while nothing more came, has none.
        let below = self.list.is_scrolled_to_end() == Some(false);
        let jump = (self.away && below && self.glide.is_none()).then(|| self.jump_button(cx));
        if jump.is_none() {
            super::anim_icon::forget("jump-arrow");
        }
        // The turn map down the right edge: where each block sits, what is
        // live, what needs you; a click scrolls there.
        let map = {
            let s = self.state.read(cx);
            let t = cx.theme().clone();
            let count = self.list.item_count();
            let me = cx.weak_entity();
            s.chat().and_then(|chat| {
                let id = chat.id;
                super::turn_map::render(
                    chat,
                    count,
                    s.busy(),
                    &self.list,
                    move |y, _, cx| {
                        let _ = me.update(cx, |v: &mut ChatView, cx| {
                            v.glide = None;
                            v.list.scroll_to(super::turn_map::locate(id, count, y));
                            cx.notify();
                        });
                    },
                    &t,
                )
            })
        };
        let list = list(self.list.clone(), move |ix, window, cx| {
            let t = cx.theme().clone();
            let s = state.read(cx);
            let Some(chat) = s.chat() else {
                return div().into_any_element();
            };
            let agents = std::rc::Rc::new(s.agents.get(&chat.id).cloned().unwrap_or_default());
            let body = match chat.messages.get(ix) {
                Some(m) => {
                    let agent_offset: usize = chat.messages[..ix]
                        .iter()
                        .filter_map(|m| match m {
                            Message::Assistant { blocks } => Some(blocks.as_slice()),
                            _ => None,
                        })
                        .flatten()
                        .filter(|b| {
                            matches!(b, Block::Tool(t) if crate::state::is_agent_tool(&t.target))
                        })
                        .count();
                    let inspected_agent = (s.doc.is_none()
                        && s.panel == Some(crate::state::PanelTab::Agents))
                    .then(|| s.selected_agent_id().map(str::to_string))
                    .flatten();
                    // The files earlier messages made: a card for a file
                    // made before says which version it is.
                    let earlier_files: std::rc::Rc<Vec<crate::state::FileRef>> = std::rc::Rc::new(
                        chat.messages[..ix]
                            .iter()
                            .filter_map(|m| match m {
                                Message::Assistant { blocks } => Some(blocks.as_slice()),
                                _ => None,
                            })
                            .flatten()
                            .filter_map(|b| match b {
                                Block::File(f) => Some(f.clone()),
                                _ => None,
                            })
                            .collect(),
                    );
                    let ctx = ItemContext {
                        earlier_files,
                        state: state.clone(),
                        marks: match m {
                            Message::User { text, .. } => super::autocomplete::marks(text, s, true),
                            _ => vec![],
                        },
                        place: s
                            .chat_remote(chat.id)
                            .map(|r| (r.target.short().into(), r.target.icon())),
                        thumbs: s.card_thumbs.clone(),
                        pages: s.card_pages.clone(),
                        drawn: s.card_drawn.clone(),
                        strips: s.card_strips.clone(),
                        // Paths read from where the chat works: its
                        // worktree, when it has one.
                        root: chat
                            .worktree
                            .as_ref()
                            .filter(|w| w.remote().is_none())
                            .map(|w| w.path.to_string_lossy().into_owned().into())
                            .or_else(|| {
                                s.project(chat.project)
                                    .map(|p| p.path.to_string_lossy().into_owned().into())
                            }),
                        chat: chat.id,
                        index: ix,
                        copied: s.copied.clone(),
                        busy: s.busy(),
                        last: ix + 1 == chat.messages.len(),
                        open_doc: s.doc.clone(),
                        writing: s.writing(chat.id),
                        scale: window.scale_factor(),
                        rating: s.ratings.get(&(chat.id, ix)).copied(),
                        newest_turn: !s.busy()
                            && chat.messages[ix + 1..].iter().all(|m| {
                                !matches!(m, Message::TurnEnd { .. } | Message::User { .. })
                            }),
                        can_continue: s.can_continue(),
                        memory: matches!(m, Message::TurnEnd { .. })
                            .then(|| s.memory_changes.get(&chat.id).cloned())
                            .flatten()
                            .filter(|_| {
                                !chat.messages[ix + 1..].iter().any(|m| {
                                    matches!(m, Message::TurnEnd { .. } | Message::User { .. })
                                })
                            }),
                        after_error: ix > 0
                            && matches!(
                                chat.messages.get(ix - 1),
                                Some(Message::Notice { error: true, .. })
                            ),
                        in_last_turn: !chat.messages[ix + 1..]
                            .iter()
                            .any(|m| matches!(m, Message::User { .. })),
                        versions: if matches!(m, Message::User { .. }) {
                            chat.versions
                                .iter()
                                .enumerate()
                                .filter(|(_, v)| v.at == ix)
                                .map(|(index, v)| super::versions::Row {
                                    index,
                                    when: v.when,
                                    asked: v.asked(),
                                    preview: v.preview(),
                                })
                                .collect()
                        } else {
                            vec![]
                        },
                        versions_open: versions_frame == Some(((chat.id, ix), false)),
                        versions_leaving: versions_frame == Some(((chat.id, ix), true)),
                        edited_open: s.edited_open.contains(&(chat.id, ix)),
                        agents: agents.clone(),
                        agent_offset,
                        inspected_agent,
                        sources: s.diagram_code.clone(),
                        zooms: s.diagram_zoom.clone(),
                        detailed: chat.detailed,
                        open_groups: s
                            .open_groups
                            .iter()
                            .filter(|(c, m, _)| *c == chat.id && *m == ix)
                            .map(|(_, _, start)| *start)
                            .collect(),
                        ui_toggles: std::sync::Arc::new(s.ui_toggles.clone()),
                        flash: s
                            .flash
                            .filter(|(c, m, _)| *c == chat.id && *m == ix)
                            .map(|(_, _, b)| b),
                        comments: s
                            .line_comments
                            .iter()
                            .filter(|c| c.chat == chat.id && c.msg == ix)
                            .cloned()
                            .collect(),
                        comment_open: s
                            .comment_draft
                            .filter(|(c, m, _, _)| *c == chat.id && *m == ix)
                            .map(|(_, _, b, l)| (b, l)),
                        comment_field: comment.clone(),
                        command_field: s
                            .command_draft
                            .filter(|(c, m, _)| *c == chat.id && *m == ix)
                            .and(command.clone())
                            .map(|f| (s.command_draft.map_or(0, |d| d.2), f)),
                        budget: s
                            .goals
                            .get(&chat.id)
                            .and_then(|g| super::measure_card::budget(&g.condition)),
                        goal: matches!(m, Message::TurnEnd { .. })
                            .then(|| s.goals.get(&chat.id).cloned())
                            .flatten()
                            .filter(|g| g.status != crate::state::GoalStatus::Cleared)
                            .filter(|_| {
                                !chat.messages[ix + 1..].iter().any(|m| {
                                    matches!(m, Message::TurnEnd { .. } | Message::User { .. })
                                })
                            }),
                        initials: s
                            .user_name
                            .as_deref()
                            .unwrap_or("You")
                            .chars()
                            .filter(|c| c.is_alphanumeric())
                            .take(2)
                            .flat_map(char::to_uppercase)
                            .collect::<String>()
                            .into(),
                        thoughts: match m {
                            Message::Assistant { blocks } => blocks
                                .iter()
                                .enumerate()
                                .filter(|(_, b)| matches!(b, Block::Thinking { .. }))
                                .filter_map(|(b, _)| Some((b, s.thought_secs(chat.id, ix, b)?)))
                                .collect(),
                            _ => vec![],
                        },
                        reveal: reveal
                            .as_ref()
                            .filter(|(m, _)| *m == ix)
                            .map(|(_, r)| r.clone()),
                    };
                    // A reply rises into place as it arrives (and as it
                    // scrolls back into view), as the reference's sections do.
                    let drawn = message::render(m, &ctx, &t);
                    // Text still writing itself in draws the next frame too;
                    // once settled, the chat draws none.
                    let caret = super::markdown::take_caret();
                    if caret || super::reveal::live_where(|k| !super::reveal::panel_key(k)) {
                        window.request_animation_frame();
                    }
                    let id = SharedString::from(format!("msg-in-{}-{ix}", chat.id));
                    match m {
                        // Your message rises into place once, as you send it.
                        Message::User { sent, .. } => super::reveal::sent_rise(drawn, id, *sent, &t),
                        _ => super::motion::row_in_full(drawn, id, 0, &t),
                    }
                }
                None => {
                    let line = match &step {
                        // Waiting on you: rose words and what for, no heat.
                        Some((Activity::AwaitingYou, _, detail, _)) => {
                            waiting_line(&t, detail.clone(), docked)
                        }
                        Some((activity, label, detail, since)) => working_line(
                            &t,
                            *activity,
                            label,
                            detail.clone(),
                            *since,
                            written(chat.messages.last()),
                            chat.turn_files(),
                        ),
                        None => div().into_any_element(),
                    };
                    // What the steps just finished came to, as small chips
                    // at the line's right end (`pop.rs`).
                    let chips = chat
                        .messages
                        .iter()
                        .rposition(|m| matches!(m, Message::User { .. }))
                        .map_or(0, |u| u + 1);
                    let chips = chat.messages[chips..]
                        .iter()
                        .enumerate()
                        .rev()
                        .find_map(|(i, m)| match m {
                            Message::Assistant { blocks } => Some((chips + i, blocks)),
                            _ => None,
                        })
                        .and_then(|(i, blocks)| super::pop::chips(blocks, chat.id, i, &t));
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .child(line)
                        .children(chips.map(|c| {
                            div()
                                .absolute()
                                .right_0()
                                .top(px(4.))
                                .h(px(24.))
                                .flex()
                                .items_center()
                                .child(c)
                        }))
                        .into_any_element()
                }
            };
            // Turn hierarchy: strong separation between turns, tighter rhythm inside a turn.
            let msg = chat.messages.get(ix);
            let next_msg = chat.messages.get(ix + 1);
            let is_user = matches!(msg, Some(Message::User { .. }));
            let is_turn_end = matches!(msg, Some(Message::TurnEnd { .. } | Message::Notice { .. }));
            let has_turn_footer_next = matches!(
                next_msg,
                Some(Message::TurnEnd { .. } | Message::Notice { .. })
            );
            // The first item clears the tasks pill over the corner.
            let top_pad = if ix == 0 {
                t.space.xl + t.size.control
            } else if is_user {
                t.space.lg
            } else {
                px(0.)
            };
            let is_very_last = ix + 1 == chat.messages.len() + usize::from(s.busy());
            let bot_pad = if is_turn_end {
                t.space.lg
            } else if is_user || has_turn_footer_next {
                t.space.sm
            } else {
                t.space.md
            }
            .max(if is_very_last { t.size.jump_clearance } else { px(0.) });
            // Find: every match gets a faint bar at its left, the one shown a strong one.
            let mark = s
                .find
                .as_ref()
                .filter(|f| !f.query.trim().is_empty())
                .and_then(|f| {
                    if f.current() == Some(ix) {
                        Some(t.colors.primary)
                    } else {
                        f.hits.contains(&ix).then(|| t.colors.primary.opacity(0.3))
                    }
                });
            div()
                .relative()
                .w_full()
                .flex()
                .justify_center()
                .px(t.space.xl)
                .when(top_pad > px(0.), |d| d.pt(top_pad))
                // Where the item lies, for the turn map.
                .child(super::turn_map::item_marker(chat.id, ix))
                .child(
                    div()
                        .relative()
                        .w_full()
                        .max_w(t.size.column)
                        .pb(bot_pad)
                        .child(body)
                        .children(mark.map(|c| {
                            div()
                                .absolute()
                                .top_0()
                                .bottom(bot_pad)
                                .left(-t.space.md)
                                .w(px(3.))
                                .rounded(t.radius.line)
                                .bg(c)
                        })),
                )
                .into_any_element()
        })
        .size_full()
        .flex_1();
        // Scrolled off its top, the transcript fades out under the head, as
        // Claude Code's does, rather than ending on a cut line.
        let top = self.list.logical_scroll_top();
        let scrolled = top.item_ix > 0 || top.offset_in_item > px(0.);
        let t = cx.theme().clone();
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .child(list)
            .when(scrolled, |d| {
                d.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .h(t.size.edge_fade)
                        .bg(gpui::linear_gradient(
                            180.,
                            gpui::linear_color_stop(t.extra.stage, 0.),
                            gpui::linear_color_stop(t.extra.stage.opacity(0.), 1.),
                        )),
                )
            })
            // Scrolled up, the words fade out where the composer starts, so
            // text running under it reads as "there's more". At the end
            // nothing covers the newest lines.
            .when(self.away && below, |d| {
                d.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .h(t.size.edge_fade)
                        .bg(gpui::linear_gradient(
                            180.,
                            gpui::linear_color_stop(t.extra.stage.opacity(0.), 0.),
                            gpui::linear_color_stop(t.extra.stage, 1.),
                        )),
                )
            })
            // The turn map stands for the scrollbar: its thumb shows the part
            // in view, and a click or a drag on it scrolls.
            .children(map)
            .children(jump)
    }
}

/// `12s`, `1m 7s`, `1h 3m`.
pub(super) fn elapsed(seconds: u64) -> String {
    match seconds {
        0..=59 => format!("{seconds}s"),
        60..=3599 => format!("{}m {}s", seconds / 60, seconds % 60),
        _ => format!("{}h {}m", seconds / 3600, seconds / 60 % 60),
    }
}

/// About how many tokens the reply in progress has written: its words,
/// thoughts and what its calls returned, at four characters a token (the
/// engine reports the true count when the turn ends).
fn written(last: Option<&Message>) -> usize {
    let Some(Message::Assistant { blocks }) = last else {
        return 0;
    };
    let chars: usize = blocks
        .iter()
        .map(|b| match b {
            Block::Text(t) => t.len(),
            Block::Thinking { text, .. } => text.len(),
            Block::Tool(c) => c.output.len() + c.target.len(),
            _ => 0,
        })
        .sum();
    chars / 4
}

/// `11.5k`, `840`.
fn tokens(n: usize) -> String {
    if n >= 1000 {
        format!("{:.1}k", n as f32 / 1000.)
    } else {
        n.to_string()
    }
}

/// The working line while a permission or question waits on you: the hand
/// and "Waiting for you" in plum (`waits`). A permission's card above names
/// its keys on its buttons, so the line adds only where to answer: "above"
/// for a card in the chat, "below" for one floating over the composer. Anything
/// else says what it waits for in the quiet mono. Nothing here is heat; no
/// work runs.
fn waiting_line(t: &crate::theme::Theme, detail: Option<String>, docked: bool) -> gpui::AnyElement {
    let permission = detail.as_deref().is_some_and(|d| d.starts_with("permission"));
    div()
        .id("working-line")
        .w_full()
        .min_w_0()
        .flex()
        .items_center()
        .gap(t.space.tight)
        .min_h(px(WORKING_MARK + 2.))
        .mt(px(4.))
        .text_size(t.text.body_sm)
        // The gyro holding still and beating, the words in plum, as
        // everywhere a chat waits on you.
        .child(
            super::lead(
                super::activity::mark(t, Activity::AwaitingYou, WORKING_MARK, "working-mark-awaiting"),
                t,
            )
            .mr(px(6.)),
        )
        .child(
            div()
                .flex_none()
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.extra.waits)
                .child("Waiting for you"),
        )
        .when(permission, |d| {
            d.child(
                div()
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_subtle)
                    .child(if docked {
                        "· answer on the card below"
                    } else {
                        "· answer on the card above"
                    }),
            )
        })
        .when_some(detail.filter(|_| !permission), |d, what| {
            d.child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_family(t.font_mono.clone())
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_subtle)
                    .child(what),
            )
        })
        .into_any_element()
}

/// KodAct's working line: the ember mark (`activity.rs`), the step in bold
/// words, then for how long and about how much it has written. The mark
/// alone moves: the words hold still so they can be read.
/// The working line's mark, px: big enough that its rings read as 3D.
const WORKING_MARK: f32 = 34.;

fn working_line(
    t: &crate::theme::Theme,
    activity: Activity,
    label: &str,
    detail: Option<String>,
    since: Instant,
    written: usize,
    // Files the turn has changed so far.
    files: usize,
) -> gpui::AnyElement {
    let text = label.to_string();
    div()
        .id("working-line")
        .w_full()
        .min_w_0()
        .flex()
        .items_center()
        .gap(t.space.tight)
        .min_h(px(24.))
        .mt(px(4.))
        .text_size(t.text.body_sm)
        // The garnet gyro, as everywhere work is going on; the
        // words say what kind of step it is. In the lead gutter, so it
        // stands in the column of the calls above it.
        .child(
            super::lead(
                // The gyro, moving the way this kind of work does. Drawn at
                // WORKING_MARK, wider than the gutter: it spills evenly
                // both sides, so its orbits have room to turn.
                super::activity::mark(
                    t,
                    activity,
                    WORKING_MARK,
                    SharedString::from(format!("working-mark-{activity:?}")),
                ),
                t,
            )
            .mr(px(6.)),
        )
        .child({
            // New words rise into place as the old give way.
            let hash = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                text.hash(&mut h);
                h.finish()
            };
            let words = div()
                .relative()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.colors.text_strong)
                .child(text);
            match super::motion::changed_at("working-words", hash, t.motion.swap_ms) {
                Some(at) => {
                    let ms = super::motion::played(t.motion.swap_ms).max(1);
                    let gone = (at.elapsed().as_millis() as u64).min(ms);
                    let (from, left) = (gone as f32 / ms as f32, (ms - gone).max(1));
                    let rise = t.motion.pop_rise_px;
                    words
                        .with_animation(
                            SharedString::from(format!("working-words-{hash}")),
                            Animation::new(Duration::from_millis(left)),
                            move |d, k| {
                                let e = crate::theme::easing::ease_out(from + (1. - from) * k);
                                d.opacity(e).top(px(rise * (1. - e)))
                            },
                        )
                        .into_any_element()
                }
                None => words.into_any_element(),
            }
        })
        .child(
            div()
                .flex_none()
                .ml(px(2.))
                .text_size(t.text.caption)
                .text_color(t.colors.text_subtle)
                .child(elapsed(since.elapsed().as_secs())),
        )
        .when(written > 0, |d| {
            d.child(
                div()
                    .flex_none()
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_subtle)
                    .child(format!("· ~{} tokens", tokens(written))),
            )
        })
        .when(files > 0, |d| {
            d.child(
                div()
                    .flex_none()
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_subtle)
                    .child(format!("· {files} file{}", if files == 1 { "" } else { "s" })),
            )
        })
        .when_some(detail, |d, step| {
            let step: SharedString = step.into();
            d.tooltip(move |w, cx| {
                gpui::component::tooltip::Tooltip::new(step.clone()).build(w, cx)
            })
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::elapsed;

    #[test]
    fn mcp_tools_read_as_people_say_them() {
        assert_eq!(
            super::tool_name("mcp__github__create_issue"),
            "create issue (github)"
        );
        assert_eq!(super::tool_name("TodoWrite"), "TodoWrite");
    }

    #[test]
    fn token_counts_read_short() {
        assert_eq!(super::tokens(840), "840");
        assert_eq!(super::tokens(11_540), "11.5k");
    }

    #[test]
    fn between_steps_it_names_what_just_ended() {
        use crate::state::{Block, ToolStatus};
        let call = |name: &str, input: serde_json::Value, status: ToolStatus| {
            let mut t = crate::backend::tool_call(name, &input);
            t.status = status;
            Block::Tool(t)
        };
        let read = |p: &str| call("Read", serde_json::json!({"file_path": p}), ToolStatus::Done);
        let after = |b: &[Block]| super::after_steps(b).unwrap();
        assert_eq!(
            after(&[read("/a/src/ui/chat_view.rs"), read("C:\\a\\markdown.rs")]),
            "Going over chat_view.rs and markdown.rs"
        );
        assert_eq!(
            after(&[read("/a/x.rs"), read("/a/y.rs"), read("/a/z.rs")]),
            "Going over the 3 files"
        );
        let bash = |c: &str, s| call("Bash", serde_json::json!({"command": c}), s);
        assert_eq!(
            after(&[bash("cargo test", ToolStatus::Done)]),
            "Looking at what cargo test printed"
        );
        assert_eq!(
            after(&[bash("cargo bench", ToolStatus::Failed)]),
            "Looking into why cargo bench failed"
        );
        assert_eq!(
            after(&[call("Edit", serde_json::json!({"file_path": "/a/theme.rs"}), ToolStatus::Done)]),
            "Checking the change to theme.rs"
        );
        // Only finished calls: a running one says itself.
        assert!(super::after_steps(&[Block::Text("hi".into())]).is_none());
    }

    #[test]
    fn an_agent_reads_as_its_task_and_its_step() {
        use crate::state::{AgentStep, ToolKind, ToolStatus};
        let step = |kind, what: &str, described, running: bool| AgentStep {
            id: "s".into(),
            kind,
            what: what.into(),
            described,
            detail: what.into(),
            output: String::new(),
            started: std::time::Instant::now(),
            ended: (!running).then(std::time::Instant::now),
            status: if running { ToolStatus::Running } else { ToolStatus::Done },
            open: false,
        };
        let line = |task, steps: &[AgentStep]| super::agent_line(task, steps);
        let task = Some("Map the chat pipeline");
        assert_eq!(line(task, &[]), "Map the chat pipeline");
        assert_eq!(
            line(task, &[step(ToolKind::Read, "/a/src/backend.rs", false, true)]),
            "Map the chat pipeline · Reading backend.rs"
        );
        // Between its steps: the task alone, not a finished step.
        assert_eq!(
            line(task, &[step(ToolKind::Read, "/a/x.rs", false, false)]),
            "Map the chat pipeline"
        );
        assert_eq!(
            line(task, &[step(ToolKind::Bash, "Run the test suite", true, true)]),
            "Map the chat pipeline · Run the test suite"
        );
        assert_eq!(
            line(task, &[step(ToolKind::Bash, "cargo test", false, true)]),
            "Map the chat pipeline · Running cargo test"
        );
        assert_eq!(
            line(task, &[step(ToolKind::Search, "fn layout", false, true)]),
            "Map the chat pipeline · Searching for fn layout"
        );
        assert_eq!(
            line(None, &[step(ToolKind::Edit, "C:\\a\\theme.rs", false, true)]),
            "Agent · Editing theme.rs"
        );
        assert_eq!(line(None, &[]), "Running an agent");
        assert_eq!(line(Some("  "), &[]), "Running an agent");
        // Several at once, as Claude Code counts them.
        assert_eq!(super::agents_line(3, 3), "Running 3 agents");
        assert_eq!(super::agents_line(2, 3), "Running 2 of 3 agents");
    }

    #[test]
    fn every_finished_step_has_its_words() {
        use crate::state::{Block, ToolStatus};
        use serde_json::json;
        let call = |name: &str, input: serde_json::Value, status: ToolStatus| {
            let mut t = crate::backend::tool_call(name, &input);
            t.status = status;
            Block::Tool(t)
        };
        let done = |name: &str, input| call(name, input, ToolStatus::Done);
        let after = |b: &[Block]| super::after_steps(b).unwrap();
        assert_eq!(
            after(&[done("Grep", json!({"pattern": "fn layout"}))]),
            "Going over the matches for fn layout"
        );
        assert_eq!(
            after(&[done("WebSearch", json!({"query": "gpui list"}))]),
            "Going over the results for gpui list"
        );
        assert_eq!(
            after(&[done("WebFetch", json!({"url": "https://zed.dev/blog"}))]),
            "Reading the page it fetched"
        );
        assert_eq!(
            after(&[done("Write", json!({"file_path": "/a/new.rs"}))]),
            "Checking the change to new.rs"
        );
        assert_eq!(
            after(&[done("Bash", json!({"command": "a"})), done("Bash", json!({"command": "b"}))]),
            "Looking at what the 2 commands printed"
        );
        assert_eq!(
            after(&[done("mcp__github__create_issue", json!({}))]),
            "Looking at what create issue (github) returned"
        );
        let agent = |task: &str| done("Task", json!({"description": task, "prompt": "x"}));
        assert_eq!(
            after(&[agent("Map the chat pipeline")]),
            "Going over what map the chat pipeline found"
        );
        assert_eq!(
            after(&[agent("README check")]),
            "Going over what README check found"
        );
        assert_eq!(
            after(&[agent("One"), agent("Two"), agent("Three")]),
            "Going over what the 3 agents found"
        );
        assert_eq!(
            after(&[call("Bash", json!({"command": "rm -rf build"}), ToolStatus::Declined)]),
            "Finding another way, since you said no"
        );
        assert_eq!(
            after(&[call("Bash", json!({"command": "sleep 99"}), ToolStatus::Interrupted)]),
            "Picking up after the stop"
        );
        assert_eq!(
            after(&[call("Read", json!({"file_path": "/a/gone.rs"}), ToolStatus::Failed)]),
            "Looking into why reading gone.rs failed"
        );
        // Long commands are cut at a word.
        let long = super::after_steps(&[done(
            "Bash",
            json!({"command": "cargo test --workspace --all-features -- --nocapture"}),
        )])
        .unwrap();
        assert!(long.ends_with("… printed"), "{long}");
        // The last read follows an edit: only the reads count.
        assert_eq!(
            after(&[
                done("Edit", json!({"file_path": "/a/x.rs"})),
                done("Read", json!({"file_path": "/a/y.rs"})),
            ]),
            "Going over y.rs"
        );
    }

    #[test]
    fn elapsed_reads_short() {
        assert_eq!(elapsed(12), "12s");
        assert_eq!(elapsed(67), "1m 7s");
        assert_eq!(elapsed(3780), "1h 3m");
    }
}
