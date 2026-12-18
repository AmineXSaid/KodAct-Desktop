//! One transcript item, as KodAct draws it:
//! - your message: a white card on the right;
//! - a reply: flush with the column, with no header (your message above it
//!   already starts the turn); it holds text (markdown), thinking (a
//!   disclosure), tool calls (one row each; Bash as a terminal block, a
//!   picture as a thumbnail) and permission prompts;
//! - the end of a turn: how long it took;
//! - a notice (interrupted, an error).

use std::time::{Duration, SystemTime};

use gpui::{
    div, img, prelude::*, px, relative, Animation, AnimationExt, AnyElement,
    ClipboardItem, Entity, FontWeight, ObjectFit, SharedString, };

use super::icon;
use super::markdown::{self, CopyContext};
use super::terminal;
use crate::state::{
    AppState, Block, Decider, DiffKind, Message, PermInfo, Rating, Review, ToolCall, ToolImage,
    ToolKind, ToolStatus, Verdict,
};
use crate::theme::{self, Theme};
use crate::ui::scroll_cue::{Cue as _, Ground};

pub struct ItemContext {
    pub state: Entity<AppState>,
    /// The file cards of the chat's earlier messages, oldest first: a card
    /// for a file made before says "v2 · Updated".
    pub earlier_files: std::rc::Rc<Vec<crate::state::FileRef>>,
    /// Your message's mentions (`/skill`, `/command`, `@path`), shown bold as
    /// in the box: a skill in its colour, the others in the accent.
    pub marks: Vec<(std::ops::Range<usize>, super::autocomplete::Mark)>,
    /// Where this chat's agent runs: the remote's label and icon, or None
    /// for this computer. Commands and approvals carry it as a badge.
    pub place: Option<(SharedString, &'static str)>,
    /// The chat's project folder (a plain chat's workspace), to show the
    /// files its calls touch relative to it (`display_path`).
    pub root: Option<SharedString>,
    /// Each document card's first page and page count (`AppState::card_thumbs`,
    /// `card_pages`), by `office_render::key`.
    pub thumbs: std::sync::Arc<std::collections::HashMap<u64, Option<std::sync::Arc<gpui::Image>>>>,
    pub pages: std::sync::Arc<std::collections::HashMap<u64, usize>>,
    /// The cards whose first page is drawn, or failed to be (`card_drawn`).
    pub drawn: std::sync::Arc<std::collections::HashSet<u64>>,
    /// Each file card's strip (`AppState::card_strips`), by `strip::key`.
    pub strips: std::sync::Arc<
        std::collections::HashMap<u64, Option<std::sync::Arc<crate::strip::Strip>>>,
    >,
    pub chat: usize,
    pub index: usize,
    pub copied: Option<SharedString>,
    pub busy: bool,
    pub last: bool,
    /// The file open beside the chat, so its card shows it is open.
    pub open_doc: Option<crate::state::FileRef>,
    /// The documents this chat is making now: their cards say "Writing…".
    pub writing: Vec<String>,
    /// Device pixels per logical pixel, for diagrams drawn to exact size.
    pub scale: f32,
    /// The rating given to the reply this turn end closes.
    pub rating: Option<Rating>,
    /// No later turn: this one's actions stay shown, not only on hover.
    pub newest_turn: bool,
    /// The chat ended on Stop and its last row offers Continue.
    pub can_continue: bool,
    /// Nothing you sent comes after this item: it belongs to the newest turn.
    pub in_last_turn: bool,
    /// The item just before is an error: a turn's footer says it failed.
    pub after_error: bool,
    /// Earlier versions from your message here on (edits and retries), and
    /// whether their list is open.
    pub versions: Vec<super::versions::Row>,
    pub versions_open: bool,
    /// Just closed: its list is drawn while it leaves.
    pub versions_leaving: bool,
    /// Diagrams showing their source (`AppState::diagram_code`).
    pub sources: std::sync::Arc<std::collections::HashSet<SharedString>>,
    pub zooms: std::sync::Arc<std::collections::HashMap<SharedString, f32>>,
    /// What the newest turn changed in the project's memory, under its reply.
    pub memory: Option<crate::state::MemoryChange>,
    /// The runs of calls opened to their steps, by their first block (in
    /// the detailed view, the ones closed).
    pub open_groups: Vec<usize>,
    /// Transient presentation-only toggles (`ui_toggles` from AppState).
    pub ui_toggles: std::sync::Arc<std::collections::HashSet<String>>,
    /// The chat's transcript view is Detailed: runs and thoughts open.
    pub detailed: bool,
    /// The block a jump just landed on, to mark it for a moment.
    pub flash: Option<usize>,
    /// A jump to a block of this message: where the block sits in it.
    pub reveal: Option<std::rc::Rc<Reveal>>,
    /// Comments you left on lines of this message's changes, waiting to go
    /// with your next message; the line whose comment box is open (block,
    /// line) and its field; your initials, for a comment's avatar.
    pub comments: Vec<crate::state::LineComment>,
    pub comment_open: Option<(usize, usize)>,
    pub comment_field: Option<gpui::Entity<gpui::component::input::TextareaState>>,
    /// The waiting command being edited on this message: its card's block,
    /// and the field.
    pub command_field: Option<(usize, gpui::Entity<gpui::component::input::TextareaState>)>,
    pub initials: SharedString,
    /// The chat's goal, on the newest turn's end only: its check's card.
    pub goal: Option<crate::state::Goal>,
    /// The frame budget the chat's goal names ("120 fps": 8.3 ms), for a
    /// measurement card's line.
    pub budget: Option<(f32, u32)>,
    /// How long each finished thought here took, in seconds, by block.
    pub thoughts: Vec<(usize, u64)>,
    /// This reply's "Edited N files" card shows every file.
    pub edited_open: bool,
    /// The chat's sub-agents, for their rows' details.
    pub agents: std::rc::Rc<Vec<crate::state::AgentRun>>,
    /// Number of sub-agent calls in earlier messages of this chat.
    pub agent_offset: usize,
    /// Currently inspected sub-agent id in the Agents panel, if active.
    pub inspected_agent: Option<String>,
}

/// Where a jump's block is drawn, so the list can scroll it into view: the
/// window tops of its message and of its row, set as they are laid out.
pub struct Reveal {
    pub block: usize,
    pub root: std::cell::Cell<Option<gpui::Pixels>>,
    pub row: std::cell::Cell<Option<gpui::Pixels>>,
}

/// `el`, noting its top in `cell` as it is laid out.
fn noted(el: AnyElement, cell: std::rc::Rc<Reveal>, root: bool) -> AnyElement {
    div()
        .relative()
        .child(el)
        .child(
            gpui::canvas(
                move |bounds, _, _| {
                    let top = Some(bounds.origin.y);
                    if root {
                        cell.root.set(top);
                    } else {
                        cell.row.set(top);
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        )
        .into_any_element()
}

/// The row for block `b`, noted when a jump looks for it.
pub(super) fn mark(el: AnyElement, b: usize, cx: &ItemContext) -> AnyElement {
    match &cx.reveal {
        Some(r) if r.block == b => noted(el, r.clone(), false),
        _ => el,
    }
}

pub fn render(m: &Message, cx: &ItemContext, t: &Theme) -> AnyElement {
    let shown = render_shown(m, cx, t);
    // A screen reader reads the message as one node, in plain words; the
    // buttons under it stay reachable inside it.
    match spoken(m) {
        Some(words) => div()
            .id(SharedString::from(format!("msg-{}-{}", cx.chat, cx.index)))
            .role(gpui::accesskit::Role::Article)
            .aria_label(words)
            .w_full()
            .child(shown)
            .into_any_element(),
        None => shown,
    }
}

/// What a screen reader says for a message: who said it and its words, as
/// plain text (no Markdown marks); a reply's tool calls and asks in a line
/// each. Nothing for a turn's footer.
pub fn spoken(m: &Message) -> Option<String> {
    match m {
        Message::User { text, .. } => Some(format!("You: {}", plain(text))),
        Message::Assistant { blocks } => {
            let lines: Vec<String> = blocks
                .iter()
                .filter_map(|b| match b {
                    Block::Text(text) => Some(plain(text)),
                    Block::Thinking { .. } => None,
                    Block::Tool(call) => Some(
                        format!("{} {}", call.kind.verb(call.status), call.target)
                            .trim()
                            .to_string(),
                    ),
                    Block::Permission { title, verdict, .. } => Some(format!(
                        "Asked: {title}{}",
                        if *verdict == Verdict::Pending {
                            " (waiting for you)"
                        } else {
                            ""
                        }
                    )),
                    Block::File(f) => Some(format!("Made a file: {}", f.name)),
                })
                .filter(|l| !l.is_empty())
                .collect();
            Some(format!("KodAct: {}", lines.join("\n")))
        }
        Message::Notice { text, .. } => Some(plain(text)),
        Message::TurnEnd { .. } => None,
    }
}

/// Markdown as the words it shows: marks dropped, code kept, a line between
/// blocks.
fn plain(md: &str) -> String {
    use pulldown_cmark::{Event, Parser, TagEnd};
    let mut out = String::new();
    for ev in Parser::new(md) {
        match ev {
            Event::Text(s) | Event::Code(s) => out.push_str(&s),
            Event::SoftBreak => out.push(' '),
            Event::HardBreak => out.push('\n'),
            Event::End(TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item | TagEnd::CodeBlock)
                if !out.ends_with('\n') =>
            {
                out.push('\n');
            }
            _ => {}
        }
    }
    out.trim().to_string()
}

fn render_shown(m: &Message, cx: &ItemContext, t: &Theme) -> AnyElement {
    match m {
        Message::User {
            text,
            sent,
            attachments,
            ..
        } => user(text, *sent, attachments, cx, t),
        Message::Assistant { blocks } => match &cx.reveal {
            Some(r) => noted(assistant(blocks, cx, t), r.clone(), true),
            None => assistant(blocks, cx, t),
        },
        Message::TurnEnd { seconds, usage } => match &cx.goal {
            // The turn read against the goal, above its footer.
            Some(g) => div()
                .flex()
                .flex_col()
                .gap(t.space.md)
                .child(super::goal_check::render(g, &format!("{}-{}", cx.chat, cx.index), t))
                .child(turn_footer(*seconds, usage.as_ref(), cx, t))
                .into_any_element(),
            None => turn_footer(*seconds, usage.as_ref(), cx, t),
        },
        Message::Notice { text, error } => notice(text, *error, cx, t),
    }
}

/// Under a message, the action that quotes it into your next one: the
/// reply arrow, named for what it does.
const QUOTE_ICON: &str = "icons/reply.svg";
const QUOTE_TIP: &str = "Quote in your next message";

/// A small icon button under a message: a full-size icon in muted ink, so
/// the row reads at a glance, each named in its tooltip.
fn action_button(
    id: SharedString,
    path: &'static str,
    color: gpui::Hsla,
    tip: &'static str,
    t: &Theme,
) -> gpui::Stateful<gpui::Div> {
    let hover = t.colors.hover;
    div()
        .id(id)
        .role(gpui::accesskit::Role::Button)
        .aria_label(tip)
        .map(|d| super::button::reachable(d, t))
        .size(t.size.hit_sm)
        .flex()
        .items_center()
        .justify_center()
        .rounded(t.radius.button)
        .cursor_pointer()
        .map(crate::ui::button::press)
        .hover(move |s| s.bg(hover))
        .child(icon(path, t.size.icon, color))
        .tooltip(move |window, cx| gpui::component::tooltip::Tooltip::new(tip).build(window, cx))
}

/// Under a finished reply: Copy, Good, Bad, Regenerate, then how long it
/// took. The newest reply's row is always shown; older ones on hover.
fn turn_footer(
    seconds: f32,
    usage: Option<&crate::context::Usage>,
    cx: &ItemContext,
    t: &Theme,
) -> AnyElement {
    let key = format!("{}-{}", cx.chat, cx.index);
    let group: SharedString = format!("turn-{key}").into();
    let copied = cx.copied.as_deref() == Some(format!("turn-{key}").as_str());
    let (chat, end) = (cx.chat, cx.index);
    let (s_copy, s_good, s_bad, s_again) = (
        cx.state.clone(),
        cx.state.clone(),
        cx.state.clone(),
        cx.state.clone(),
    );
    let rated = |r: Rating| cx.rating == Some(r);
    let pinned = cx.newest_turn || copied || cx.rating.is_some();
    let actions = div()
        .flex()
        .items_center()
        .gap(px(2.))
        .when(!pinned, |d| {
            d.invisible().group_hover(group.clone(), |s| s.visible())
        })
        .child(
            action_button(
                format!("copy-turn-{key}").into(),
                if copied {
                    "icons/check.svg"
                } else {
                    "icons/copy.svg"
                },
                if copied {
                    t.extra.success
                } else {
                    t.colors.text_muted
                },
                "Copy the reply",
                t,
            )
            .on_click(move |_, _, app| s_copy.update(app, |s, cx| s.copy_turn(chat, end, cx))),
        )
        .child({
            let s_attach = cx.state.clone();
            action_button(
                format!("attach-turn-{key}").into(),
                QUOTE_ICON,
                t.colors.text_muted,
                QUOTE_TIP,
                t,
            )
            .on_click(move |_, window, app| {
                s_attach.update(app, |s, cx| s.attach_turn(chat, end, cx));
                window.dispatch_action(Box::new(super::FocusComposer), app);
            })
        })
        .child(
            action_button(
                format!("good-{key}").into(),
                "icons/thumbs-up.svg",
                if rated(Rating::Good) {
                    t.extra.success
                } else {
                    t.colors.text_muted
                },
                "Good reply",
                t,
            )
            .when(rated(Rating::Good), |d| d.bg(t.extra.success_tint))
            .on_click(move |_, _, app| {
                s_good.update(app, |s, cx| s.rate(chat, end, Rating::Good, cx))
            }),
        )
        .child(
            action_button(
                format!("bad-{key}").into(),
                "icons/thumbs-down.svg",
                if rated(Rating::Bad) {
                    t.extra.danger
                } else {
                    t.colors.text_muted
                },
                "Bad reply",
                t,
            )
            .when(rated(Rating::Bad), |d| d.bg(t.extra.danger_tint))
            // Sending a rating is wired later (`stubs::FEEDBACK_UPLOAD`); the rating itself is kept.
            .on_click(move |_, _, app| {
                s_bad.update(app, |s, cx| s.rate(chat, end, Rating::Bad, cx))
            }),
        )
        .when(!cx.busy, |d| {
            d.child(
                action_button(
                    format!("again-{key}").into(),
                    "icons/rotate-ccw.svg",
                    t.colors.text_muted,
                    "Regenerate this reply",
                    t,
                )
                .on_click(move |_, _, app| {
                    s_again.update(app, |s, cx| s.regenerate(chat, end, cx))
                }),
            )
        });
    let memory = cx
        .memory
        .as_ref()
        .map(|m| memory_line(m, chat, cx.state.clone(), t));
    let row = div()
        .group(group.clone())
        .flex()
        .items_center()
        .gap(t.space.sm)
        // The actions lead, under the reply's first words; the time and
        // length sit quiet at the row's far end. On an older reply both
        // wait for the pointer.
        .child(actions)
        .child(div().flex_1())
        .child(
            div()
                .id(SharedString::from(format!("turn-took-{key}")))
                .when(!pinned && !cx.after_error, |d| {
                    d.invisible().group_hover(group.clone(), |s| s.visible())
                })
                .text_size(t.text.caption)
                .text_color(t.colors.text_subtle)
                .child(if cx.after_error {
                    // A failed turn made no reply to count.
                    format!(
                        "Failed after {}",
                        took(seconds, None).trim_start_matches("Took ")
                    )
                    .into_any_element()
                } else {
                    readout(&telemetry(seconds, usage), t)
                })
                .when_some(usage.map(read_and_wrote), |d, tip| {
                    d.tooltip(move |w, cx| {
                        gpui::component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
                    })
                }),
        );
    match memory {
        Some(line) => div()
            .flex()
            .flex_col()
            .gap(t.space.xs)
            .child(row)
            .child(line)
            .into_any_element(),
        None => row.into_any_element(),
    }
}

/// Under the newest reply, when it changed the project's memory: what it
/// remembered or forgot, every fact in the tooltip, and Undo.
fn memory_line(
    m: &crate::state::MemoryChange,
    chat: usize,
    state: Entity<AppState>,
    t: &Theme,
) -> AnyElement {
    let quote = |f: &str| {
        let f: String = f.chars().take(60).collect();
        format!("“{f}”")
    };
    let text = match (m.added.first(), m.removed.first()) {
        (Some(a), _) if m.added.len() == 1 => format!("Remembered {}", quote(a)),
        (Some(_), _) => format!("Remembered {} things", m.added.len()),
        (None, Some(r)) if m.removed.len() == 1 => format!("Forgot {}", quote(r)),
        _ => format!("Forgot {} things", m.removed.len()),
    };
    let tip: SharedString = m
        .added
        .iter()
        .map(|f| format!("+ {f}"))
        .chain(m.removed.iter().map(|f| format!("− {f}")))
        .collect::<Vec<_>>()
        .join("\n")
        .into();
    div()
        .id(SharedString::from(format!("memory-line-{chat}")))
        .flex()
        .items_center()
        .gap(t.space.xs)
        .text_size(t.text.caption)
        .text_color(t.colors.text_muted)
        .child(icon(
            "icons/notebook-pen.svg",
            t.size.icon_xs,
            t.colors.coral,
        ))
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(text),
        )
        .child(div().text_color(t.colors.text_subtle).child("·"))
        .child(
            div()
                .id(SharedString::from(format!("memory-undo-{chat}")))
                .map(|d| super::button::reachable(d, t))
                .cursor_pointer()
                .map(crate::ui::button::press)
                .text_color(t.colors.text)
                .hover(|st| st.underline())
                .child("Undo")
                .on_click(move |_, _, cx| state.update(cx, |s, cx| s.undo_memory(chat, cx))),
        )
        .tooltip(move |w, cx| gpui::component::tooltip::Tooltip::new(tip.clone()).build(w, cx))
        .into_any_element()
}

/// Under a reply: how long it took and how long the reply is ("Took 4.8s ·
/// 1.2K-token reply"); "~" when the count is estimated.
fn took(seconds: f32, usage: Option<&crate::context::Usage>) -> String {
    let time = if seconds >= 60. {
        format!("Took {}m {:.0}s", (seconds / 60.).floor(), seconds % 60.)
    } else {
        format!("Took {seconds:.1}s")
    };
    match usage.filter(|u| u.output > 0) {
        Some(u) => format!(
            "{time} · {}{}-token reply",
            if u.estimated { "~" } else { "" },
            crate::context::short(u.output)
        ),
        None => time,
    }
}

/// The turn's readings, each an icon and a value: the time, the reply's
/// length in tokens ("~" when estimated), and its speed when both are known.
fn telemetry(
    seconds: f32,
    usage: Option<&crate::context::Usage>,
) -> Vec<(&'static str, String, &'static str)> {
    let time = if seconds >= 60. {
        format!("{}m {:.0}s", (seconds / 60.).floor(), seconds % 60.)
    } else {
        format!("{seconds:.1}s")
    };
    let mut out = vec![("icons/clock.svg", time, "")];
    if let Some(u) = usage.filter(|u| u.output > 0) {
        let tilde = if u.estimated { "~" } else { "" };
        out.push((
            "icons/hash.svg",
            format!("{tilde}{}", crate::context::short(u.output)),
            "tokens",
        ));
        if !u.estimated && seconds >= 0.5 {
            out.push((
                "icons/zap.svg",
                format!("{:.0}", u.output as f32 / seconds),
                "tok/s",
            ));
        }
    }
    out
}

/// The readings as one quiet strip: mono values on the inset well, a
/// hairline between them, each unit a step quieter than its value.
fn readout(parts: &[(&'static str, String, &'static str)], t: &Theme) -> AnyElement {
    let mut strip = div()
        .flex()
        .items_center()
        .gap(t.space.sm)
        .px(t.space.sm)
        .h(t.size.control)
        .rounded(t.radius.button)
        .border_1()
        .border_color(t.colors.border)
        .bg(t.extra.inset)
        .font_family(t.font_mono.clone())
        .text_size(t.text.caption)
        .whitespace_nowrap();
    for (i, (glyph, value, unit)) in parts.iter().enumerate() {
        if i > 0 {
            strip = strip.child(theme::vrule(t).h(t.size.icon_xs));
        }
        strip = strip.child(
            div()
                .flex()
                .items_center()
                .gap(t.space.xs)
                .child(icon(glyph, t.size.icon_xs, t.colors.text_subtle))
                .child(div().text_color(t.colors.text_muted).child(value.clone()))
                .when(!unit.is_empty(), |d| {
                    d.child(div().text_color(t.colors.text_subtle).child(*unit))
                }),
        );
    }
    strip.into_any_element()
}

/// The tooltip: what the model read to write it.
fn read_and_wrote(u: &crate::context::Usage) -> String {
    let read = u.input + u.cache_creation + u.cache_read;
    let mut s = format!(
        "The model read {} tokens of this chat and wrote {} (about {} words)",
        crate::context::short(read),
        crate::context::short(u.output),
        crate::context::short(u.output * 3 / 4)
    );
    if u.cache_read > 0 {
        s.push_str(&format!(
            " · {} of it from the cache",
            crate::context::short(u.cache_read)
        ));
    }
    if u.estimated {
        s.push_str(" · counted from the text, no model reported it");
    }
    s
}

/// Something the app says: Stop (with Continue on the last one), or an error
/// (wrapped in full, with Retry and Copy).
/// A notice that is not an error: an event in the chat's course (a goal
/// checked or met, the reply stopped, the context compacted). A quiet line,
/// with its mark in the lead gutter, the event in a few words, then the rest.
fn event_line(
    text: &SharedString,
    interrupted: bool,
    key: &str,
    cx: &ItemContext,
    t: &Theme,
) -> AnyElement {
    let words = text.as_ref();
    let (path, accent) = if words.starts_with("Goal achieved") {
        ("icons/target.svg", t.extra.success)
    } else if words.starts_with("Goal") {
        ("icons/target.svg", t.colors.primary)
    } else if interrupted {
        ("icons/circle-pause.svg", t.colors.text_muted)
    } else if words.starts_with("Compact") {
        ("icons/layers.svg", t.colors.text_muted)
    } else if words.starts_with("Finish check: met") || words.starts_with("Finished, verified") {
        ("icons/check.svg", t.colors.text_muted)
    } else if words.starts_with("Finish")
        || words.starts_with("Changes not checked")
        || words.starts_with("Last check failed")
        || words.starts_with("Built, not run")
    {
        ("icons/list-todo.svg", t.colors.primary)
    } else if words.starts_with("Background command") {
        ("icons/file-terminal.svg", t.colors.text_muted)
    } else if words.starts_with("File no longer parses") || words.starts_with("Errors after") {
        ("icons/bug.svg", t.extra.danger)
    } else if words.starts_with("Nudge") {
        // KodAct stepping in: marigold, a nudge, never an alarm.
        ("icons/zap.svg", t.extra.nudge)
    } else if words.starts_with("Loop guard") || words.starts_with("Tool call repaired") {
        ("icons/refresh-cw.svg", t.colors.text_muted)
    } else {
        ("icons/info.svg", t.colors.text_muted)
    };
    // A reply you stopped: no mark and no button, a hairline across the
    // column with the event in its middle, as a break in the conversation,
    // and the way on as a word in the accent beside it.
    if interrupted {
        let rule = || div().flex_1().h(px(1.)).bg(t.colors.border);
        let on = cx.last && cx.can_continue;
        let accent = t.colors.primary;
        return div()
            .flex()
            .items_center()
            .gap(t.space.sm)
            .py(t.space.sm)
            .text_size(t.text.caption)
            .text_color(t.colors.text_subtle)
            .child(rule())
            .child(div().flex_none().child("Stopped by you"))
            .when(on, |d| {
                d.child(div().flex_none().child("·")).child(
                    div()
                        .id(SharedString::from(format!("continue-{key}")))
                        .flex_none()
                        .text_color(accent)
                        .font_weight(FontWeight::MEDIUM)
                        .cursor_pointer()
                        .map(crate::ui::button::press)
                        .hover(|st| st.underline())
                        .tooltip(|w, cx| {
                            gpui::component::tooltip::Tooltip::new("Continue the reply where it stopped")
                                .build(w, cx)
                        })
                        .on_click(|_, window, app| {
                            window.dispatch_action(Box::new(super::ContinueReply), app)
                        })
                        .child("Continue"),
                )
            })
            .child(rule())
            .into_any_element();
    }
    // "Goal not met yet: what is missing" leads with its event.
    let (lead, rest) = match words.split_once(": ") {
        Some((lead, rest)) if lead.len() <= 32 => (format!("{lead}:"), Some(rest.to_string())),
        // "Interrupted. Tell KodAct…": the word leads, the advice is quiet.
        _ => match words.split_once(". ") {
            Some((lead, rest)) if lead.len() <= 32 => {
                (format!("{lead}."), Some(rest.to_string()))
            }
            _ => (words.to_string(), None),
        },
    };
    div()
        .flex()
        .items_start()
        .gap(t.space.sm)
        .py(t.space.xs)
        .text_size(t.text.body_sm)
        // The same gutter as the calls above and below it (`lead`): the
        // colour of the glyph says what kind of event, no disc behind it.
        .child(super::lead_icon(path, accent, t).mt(px(2.)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .items_start()
                .gap(t.space.sm)
                .child(
                    div()
                        .line_height(relative(1.5))
                        .text_color(t.colors.text_muted)
                        .child(
                            gpui::StyledText::new(match &rest {
                                Some(r) => format!("{lead} {r}"),
                                None => lead.clone(),
                            })
                            .with_highlights([(
                                0..lead.len(),
                                gpui::HighlightStyle {
                                    color: Some(t.colors.text),
                                    font_weight: Some(FontWeight::MEDIUM),
                                    ..Default::default()
                                },
                            )]),
                        ),
                )
                // A reply cut off when KodAct closed: one press picks it up.
                .when(
                    words == crate::state::CLOSED_MID_REPLY && cx.last && !cx.busy,
                    |d| {
                        let (state, chat) = (cx.state.clone(), cx.chat);
                        d.child(
                            super::button::Button::secondary(
                                SharedString::from(format!("resume-{key}")),
                                "Resume",
                            )
                            .with_icon("icons/play.svg")
                            .compact()
                            .on_click(move |_, _, app| {
                                state.update(app, |s, cx| {
                                    if s.current == Some(chat) {
                                        s.send("Continue where you left off.".into(), cx);
                                    }
                                })
                            }),
                        )
                    },
                ),
        )
        .into_any_element()
}

fn notice(text: &SharedString, error: bool, cx: &ItemContext, t: &Theme) -> AnyElement {
    let key = format!("{}-{}", cx.chat, cx.index);
    // Red only on the error card; an event line's links are plain ink.
    let fg = if error { t.extra.danger } else { t.colors.text };
    let interrupted = !error && text.as_ref() == crate::state::INTERRUPTED;
    let copy_key: SharedString = format!("notice-{key}").into();
    let copied = cx.copied.as_ref() == Some(&copy_key);
    let (state_copy, state_retry, to_copy) = (cx.state.clone(), cx.state.clone(), text.to_string());
    let (chat, at) = (cx.chat, cx.index);
    let hover = t.colors.hover;
    let link = |id: String, label: &'static str, path: &'static str| {
        div()
            .id(SharedString::from(id))
            .flex()
            .flex_none()
            .items_center()
            .gap(t.space.xs)
            .px(t.space.sm)
            .h(t.size.control - px(2.))
            .rounded(t.radius.button)
            .cursor_pointer()
            .map(crate::ui::button::press)
            .text_size(t.text.caption)
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .hover(move |s| s.bg(hover))
            .child(icon(path, t.size.icon_xs, fg))
            .child(label)
    };
    if !error {
        return event_line(text, interrupted, &key, cx, t);
    }
    div()
        .flex()
        .items_start()
        .gap(t.space.sm)
        .px(t.space.md)
        .py(t.space.snug)
        .rounded(t.radius.card)
        .border_1()
        .border_color(t.extra.danger.opacity(0.28))
        .bg(t.colors.surface)
        .text_color(t.extra.danger)
        .child(
            div()
                .pt(px(7.))
                .flex_none()
                .child(div().size(px(6.)).rounded(px(3.)).bg(fg)),
        )
        // A known error in words, the server's reply under it; else the
        // reply itself, wrapped rather than run off the card.
        .child(match crate::error_words::explain(text).filter(|_| error) {
            Some((headline, todo)) => div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .line_height(relative(1.45))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(headline))
                .child(div().text_color(t.colors.text).child(todo))
                .child({
                    let full = text.clone();
                    div()
                        .id(SharedString::from(format!("notice-raw-{key}")))
                        .map(|d| super::button::reachable(d, t))
                        .mt(t.space.xs)
                        .line_clamp(2)
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_subtle)
                        .child(text.clone())
                        .tooltip(move |w, cx| {
                            gpui::component::tooltip::Tooltip::new(full.clone()).build(w, cx)
                        })
                })
                .into_any_element(),
            None => div()
                .flex_1()
                .min_w_0()
                .line_height(relative(1.45))
                .child(text.clone())
                .into_any_element(),
        })
        .when(error && cx.in_last_turn && !cx.busy, |d| {
            d.child(
                link(format!("retry-{key}"), "Retry", "icons/rotate-ccw.svg").on_click(
                    move |_, _, app| {
                        state_retry.update(app, |s, cx| {
                            let q = s
                                .chats
                                .iter()
                                .find(|c| c.id == chat)
                                .and_then(|c| crate::state::turn_question(&c.messages, at));
                            if let Some(q) = q {
                                s.retry(chat, q, cx);
                            }
                        })
                    },
                ),
            )
        })
        .when(error, |d| {
            d.child(
                link(
                    format!("copy-notice-{key}"),
                    if copied { "Copied" } else { "Copy" },
                    if copied {
                        "icons/check.svg"
                    } else {
                        "icons/copy.svg"
                    },
                )
                .on_click(move |_, _, app| {
                    app.write_to_clipboard(ClipboardItem::new_string(to_copy.clone()));
                    let key = copy_key.clone();
                    state_copy.update(app, |s, cx| s.mark_copied(key, cx));
                }),
            )
        })
        .into_any_element()
}

/// `just now`, `4 min ago`, `5 hours ago`, `3 days ago`.
fn sent_ago(sent: SystemTime) -> String {
    let secs = sent.elapsed().map(|d| d.as_secs()).unwrap_or(0);
    match secs {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", secs / 60),
        3600..=86_399 => match secs / 3600 {
            1 => "1 hour ago".into(),
            h => format!("{h} hours ago"),
        },
        _ => match secs / 86_400 {
            1 => "yesterday".into(),
            d => format!("{d} days ago"),
        },
    }
}

/// Your message: a card on the right. Hovering it shows when you sent it
/// and three actions under it: retry, edit, copy.
fn user(
    text: &SharedString,
    sent: SystemTime,
    attachments: &[crate::attach::Attachment],
    cx: &ItemContext,
    t: &Theme,
) -> AnyElement {
    let key = format!("{}-{}", cx.chat, cx.index);
    let group: SharedString = format!("user-{key}").into();
    let copy_key: SharedString = format!("msg-{key}").into();
    let copied = cx.copied.as_ref() == Some(&copy_key);
    let hover = t.colors.hover;
    // Each action's icon plays under the pointer: `replay` once per hover,
    // else forward while hovered and back when left.
    let action = |name: &str, anim: &'static str, replay: bool, tip_color: gpui::Hsla| {
        use super::anim_icon::{anim_icon, hovered, hovers, track, Play};
        let id = format!("{name}-{key}");
        // A check that just replaced the copy icon draws in as it shows.
        let play = if replay {
            Play::Replay { n: hovers(&id), first: name == "copied" }
        } else {
            Play::Hold { on: hovered(&id) }
        };
        let glyph = if anim.ends_with(".svg") {
            icon(anim, t.size.icon, tip_color).into_any_element()
        } else {
            anim_icon(anim, id.clone(), t.size.icon, tip_color, play)
        };
        div()
            .id(SharedString::from(id.clone()))
            .map(|d| super::button::reachable(d, t))
            .size(t.size.control - px(4.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(t.radius.button)
            .cursor_pointer()
            .map(crate::ui::button::press)
            .hover(move |s| s.bg(hover))
            .on_hover(track(id))
            .child(glyph)
    };
    let (state, chat, msg) = (cx.state.clone(), cx.chat, cx.index);
    let (state_edit, state_copy) = (state.clone(), state.clone());
    let to_copy = text.to_string();
    let (to_attach, state_attach) = (to_copy.clone(), state.clone());
    let actions = div()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(2.))
        .when(!copied, |d| {
            d.invisible().group_hover(group.clone(), |s| s.visible())
        })
        .child(
            div()
                .pr(t.space.xs)
                .text_size(t.text.caption)
                .text_color(t.colors.text_subtle)
                .child(sent_ago(sent)),
        )
        .child(
            action("retry", "retry", true, t.colors.text_muted)
                .tooltip(|w, cx| gpui::component::tooltip::Tooltip::new("Send again").build(w, cx))
                .on_click(move |_, _, app| state.update(app, |s, cx| s.retry(chat, msg, cx))),
        )
        .child(
            action("edit", "edit", false, t.colors.text_muted)
                .tooltip(|w, cx| gpui::component::tooltip::Tooltip::new("Edit").build(w, cx))
                .on_click(
                move |_, window, app| {
                    state_edit.update(app, |s, cx| s.edit(chat, msg, cx));
                    window.dispatch_action(Box::new(super::FocusComposer), app);
                },
            ),
        )
        .child(
            // Copied, a check draws itself in where the copy icon was.
            action(
                if copied { "copied" } else { "copy" },
                if copied { "check" } else { "copy" },
                copied,
                if copied {
                    t.extra.success
                } else {
                    t.colors.text_muted
                },
            )
            .tooltip(move |w, cx| {
                gpui::component::tooltip::Tooltip::new(if copied { "Copied" } else { "Copy" }).build(w, cx)
            })
            .on_click(move |_, _, app| {
                app.write_to_clipboard(ClipboardItem::new_string(to_copy.clone()));
                let key = copy_key.clone();
                state_copy.update(app, |s, cx| s.mark_copied(key, cx));
            }),
        )
        .child(
            action("attach", QUOTE_ICON, false, t.colors.text_muted)
                .tooltip(|w, cx| gpui::component::tooltip::Tooltip::new(QUOTE_TIP).build(w, cx))
                .on_click(move |_, window, app| {
                    let text = to_attach.clone();
                    state_attach.update(app, |s, cx| s.attach_text("Your message".into(), text, cx));
                    window.dispatch_action(Box::new(super::FocusComposer), app);
                }),
        );
    div()
        .group(group)
        .flex()
        .flex_col()
        .items_end()
        .gap(px(2.))
        .children(super::attachments::sent(t, attachments, &key, &cx.state))
        // A message of only attachments has no text card.
        .when(!text.trim().is_empty(), |d| {
            d.child(
                // A raised bubble: your words, set apart by their ground, the
                // light along its top edge and a hairline ring.
                div()
                    .max_w(relative(0.8))
                    .px(t.space.lg)
                    .py(t.space.sm + px(2.))
                    .bg(t.extra.user_bubble)
                    .shadow(vec![t.top_light(), t.hairline_ring()])
                    .rounded(t.radius.card)
                    .text_size(t.size.chat_text)
                    .line_height(relative(t.size.line_height_chat))
                    .flex()
                    .flex_col()
                    .gap(t.space.sm)
                    .children(user_parts(text, &key, cx, t)),
            )
        })
        .child(actions)
        .when(!cx.versions.is_empty(), |d| {
            d.child(super::versions::render(
                t,
                &cx.state,
                cx.chat,
                cx.index,
                &cx.versions,
                cx.versions_open,
                cx.versions_leaving,
            ))
        })
        .into_any_element()
}

/// Your message as Claude shows it: its Markdown rendered (bold, lists,
/// code), as the composer styled it while you typed. A message that names
/// a `/skill` or an `@path` keeps its text as typed, so the mentions keep
/// their colour.
fn user_parts(text: &SharedString, key: &str, cx: &ItemContext, t: &Theme) -> Vec<AnyElement> {
    let body = text.trim_matches('\n');
    if body.trim().is_empty() {
        return vec![];
    }
    let from = text.find(body).unwrap_or(0);
    let marks: Vec<_> = cx
        .marks
        .iter()
        .filter(|(m, _)| m.start >= from && m.end <= from + body.len())
        .map(|(m, k)| (m.start - from..m.end - from, *k))
        .collect();
    if marks.is_empty() {
        return vec![markdown::render(
            body,
            t,
            &CopyContext {
                state: cx.state.clone(),
                key: format!("user-{key}"),
                copied: cx.copied.clone(),
                scale: cx.scale,
                sources: cx.sources.clone(),
                zooms: cx.zooms.clone(),
                streaming: false,
            },
        )];
    }
    vec![markdown::selectable_plain(
        SharedString::from(format!("user-text-{key}")),
        &SharedString::from(body.to_string()),
        &marks,
        t,
    )]
}

fn assistant(blocks: &[Block], cx: &ItemContext, t: &Theme) -> AnyElement {
    // Answers in a row that say the same thing show as one row.
    let mut rows = vec![];
    // Calls in a row fold into one line (`work_group`).
    let mut work = super::work_group::runs(blocks, cx.busy && cx.last)
        .into_iter()
        .peekable();
    let mut b = 0;
    while b < blocks.len() {
        let (from, before) = (b, rows.len());
        let group = assistant_row(blocks, &mut b, &mut rows, &mut work, cx, t);
        // Whatever arrives while the reply works (a step, a run of them, a
        // thought, a result card, a question line) springs into place
        // (`pop.rs`); an old chat's are simply there. Text writes itself in
        // and a permission card draws its own arrival.
        let pops = cx.busy
            && cx.last
            && rows.len() > before
            && !matches!(blocks[from], Block::Text(..) | Block::Permission { .. });
        if pops {
            let key = format!("pop-{}-{}-{from}", cx.chat, cx.index);
            let seen = super::motion::first_seen(&key, t.motion.pop_ms);
            let row = rows.remove(before);
            rows.insert(before, super::pop::arrive(SharedString::from(key), seen, row, t));
        }
        // A benchmark the row ran, measured against its baseline: its card
        // right after it (what the run printed, drawn to one scale).
        let bench = blocks[from..b].iter().enumerate().find_map(|(k, blk)| match blk {
            Block::Tool(c) if c.kind == ToolKind::Bash && c.status == ToolStatus::Done => {
                super::measure_card::parse(&c.output)
                    .into_iter()
                    .find(|m| m.change.is_some())
                    .map(|m| (from + k, m, c.output.contains("[optimized]")))
            }
            _ => None,
        });
        if let Some((at, m, optimized)) = bench {
            let place = cx.place.as_ref().map_or("this computer".to_string(), |(l, _)| l.to_string());
            if let Some(card) = super::measure_card::render(
                &m,
                &place,
                optimized,
                cx.budget,
                &format!("{}-{}-{at}", cx.chat, cx.index),
                t,
            ) {
                rows.push(card);
            }
        }
        // The row notes where it lies, for the turn map.
        if rows.len() > before {
            let row = rows.remove(before);
            rows.insert(
                before,
                div()
                    .relative()
                    .child(super::turn_map::row_marker(cx.chat, cx.index, from))
                    .child(row)
                    .into_any_element(),
            );
        }
        // A jump's block inside the row just made: note the row. An open
        // run's steps note themselves, closer.
        if let Some(r) = &cx.reveal {
            let opened = group && (cx.detailed != cx.open_groups.contains(&from));
            if rows.len() > before && (from..b).contains(&r.block) && !opened {
                let last = rows.pop().expect("a row was pushed");
                rows.push(noted(last, r.clone(), false));
            }
        }
    }
    // A finished reply that changed files ends on what it changed.
    let edited = super::changed_files::changed(blocks);
    let shows_edited = !edited.is_empty() && !(cx.busy && cx.last);
    let edited_key = format!("edited-in-{}-{}", cx.chat, cx.index);
    let edited_at = super::motion::changed_at(&edited_key, shows_edited as u64, t.motion.pop_ms);
    if shows_edited {
        // It springs in as the reply finishes; an old chat's is simply there.
        let card = super::changed_files::render(&edited, cx.edited_open, cx, t);
        rows.push(super::pop::arrive(SharedString::from(edited_key), edited_at, card, t));
    }
    // Rows inside a reply sit closer than paragraphs do.
    div()
        .flex()
        .flex_col()
        .gap(t.space.sm)
        .children(rows)
        .into_any_element()
}

/// The row starting at block `*b`, if it shows one; moves `*b` past what
/// it covers. True when it is a run of calls folded into one line.
fn assistant_row(
    blocks: &[Block],
    b: &mut usize,
    rows: &mut Vec<AnyElement>,
    work: &mut std::iter::Peekable<std::vec::IntoIter<std::ops::Range<usize>>>,
    cx: &ItemContext,
    t: &Theme,
) -> bool {
    let at = *b;
    let run = same_answers(blocks, at);
    if let Some(w) = work.next_if(|w| w.start == at) {
        *b = w.end;
        rows.push(super::work_group::render(blocks, w, cx, t));
        return true;
    }
    // Up to three files in a row: a card each, their strips shown. More: one
    // framed list, not a long stack of cards.
    let files = blocks[at..]
        .iter()
        .take_while(|blk| matches!(blk, Block::File(f) if !f.is_diagram()))
        .count();
    if files > 3 {
        let list = (at..at + files)
            .filter_map(|i| match &blocks[i] {
                Block::File(f) => Some((f.clone(), format!("{}-{}-{i}", cx.chat, cx.index))),
                _ => None,
            })
            .collect();
        rows.push(super::file_card::list(
            list,
            cx.state.clone(),
            cx.open_doc.as_ref(),
            t,
        ));
        *b += files;
        return false;
    }
    // A command or a change that waits on you has no row: its card shows
    // it whole, so the change never shows twice.
    let waiting_command = matches!(
        &blocks[at],
        Block::Tool(c) if matches!(c.kind, ToolKind::Bash | ToolKind::Edit | ToolKind::Write)
    ) && awaits_you(blocks, at);
    if denied_call(blocks, at)
        || folded_answer(blocks, at)
        || asked_call(blocks, at)
        || waiting_command
    {
        // A denied call never ran: its denial says all there is. An
        // allowed one shows once, its row carrying the answer.
        *b += 1;
    } else if let Some(p) = answer_for(blocks, at) {
        rows.push(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(self::block(blocks, at, cx, t))
                .child(approval_line(&blocks[p], cx, t))
                .into_any_element(),
        );
        *b += 1;
    } else if let waiting @ 2.. = docked_run(blocks, at) {
        rows.push(waiting_group(&blocks[at..at + waiting], t));
        *b += waiting;
    } else if run > 1 {
        rows.push(answer_group(&blocks[at..at + run], blocks, at, cx, t));
        *b += run;
    } else {
        rows.push(self::block(blocks, at, cx, t));
        *b += 1;
    }
    false
}

/// The allowed answer about the call at `b`, when it names `b` as its row.
/// A question card stands on its own, so it is never folded into its call.
pub(super) fn answer_for(blocks: &[Block], b: usize) -> Option<usize> {
    if !matches!(blocks.get(b), Some(Block::Tool(_))) {
        return None;
    }
    blocks.iter().enumerate().skip(b + 1).find_map(|(i, blk)| {
        matches!(blk, Block::Permission { verdict: Verdict::Allowed | Verdict::AllowedAlways | Verdict::AllowedChat, info, .. } if info.row == Some(b) && info.questions.is_empty() && info.by != Decider::You)
            .then_some(i)
    })
}

/// `b` is an AskUserQuestion call: its question card says all there is.
pub(super) fn asked_call(blocks: &[Block], b: usize) -> bool {
    matches!(blocks[b], Block::Tool(_))
        && blocks[b + 1..].iter().any(|blk| {
            matches!(blk, Block::Permission { info, .. } if info.row == Some(b) && !info.questions.is_empty())
        })
}

/// `b` is an allowed answer shown on its call's own row instead.
pub(super) fn folded_answer(blocks: &[Block], b: usize) -> bool {
    match &blocks[b] {
        Block::Permission {
            verdict: Verdict::Allowed | Verdict::AllowedAlways | Verdict::AllowedChat,
            info,
            ..
        } => info
            .row
            .is_some_and(|r| r < b && answer_for(blocks, r) == Some(b)),
        _ => false,
    }
}

/// Under a call's row: who allowed it, where and when.
pub(super) fn approval_line(answer: &Block, cx: &ItemContext, t: &Theme) -> AnyElement {
    let Block::Permission { verdict, info, .. } = answer else {
        return div().into_any_element();
    };
    let mut parts = vec![format!("{} {}", verdict_word(*verdict), decider(info))];
    if let Some((label, _)) = &cx.place {
        parts.push(format!("on {label}"));
    }
    parts.extend(info.at.map(super::versions::ago));
    div()
        .flex()
        .items_center()
        .gap(t.space.xs)
        .pl(t.space.lg)
        .py(px(1.))
        .text_size(t.text.caption)
        .text_color(t.colors.text_subtle)
        // One line, within the column: a long rule ends in an ellipsis.
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(parts.join(" · ")),
        )
        .into_any_element()
}

/// `b` is a call whose question still waits on you.
pub(crate) fn awaits_you(blocks: &[Block], b: usize) -> bool {
    blocks[b + 1..].iter().any(|blk| {
        matches!(blk, Block::Permission { verdict: Verdict::Pending, info, .. } if info.row == Some(b))
    })
}

/// `b` is a call whose question was denied (the question names it as its row).
pub(super) fn denied_call(blocks: &[Block], b: usize) -> bool {
    matches!(blocks[b], Block::Tool(_))
        && blocks[b + 1..].iter().any(|blk| {
            matches!(blk, Block::Permission { verdict: Verdict::Denied, info, .. } if info.row == Some(b))
        })
}

/// How many answered questions from `b` on say the same (same question,
/// same answer): 0 when `b` isn't one.
/// Asks of one kind in a row that wait in the popup over the composer
/// (`perm_panel.rs`): how many from `b`.
fn docked_run(blocks: &[Block], b: usize) -> usize {
    let kind = |blk: &Block| match blk {
        Block::Permission { title, detail, verdict: Verdict::Pending, info } => {
            let call = info.row.and_then(|r| match blocks.get(r) {
                Some(Block::Tool(c)) => Some(c),
                _ => None,
            });
            super::perm_panel::subject(title, detail, info, call).map(|(k, ..)| k)
        }
        _ => None,
    };
    let Some(first) = blocks.get(b).and_then(kind) else {
        return 0;
    };
    blocks[b..].iter().take_while(|blk| kind(blk) == Some(first)).count()
}

/// Several asks waiting below, as one quiet line where they were asked:
/// "4 web searches wait for your answer".
fn waiting_group(run: &[Block], t: &Theme) -> AnyElement {
    let kind = run.iter().find_map(|blk| match blk {
        Block::Permission { info, .. } => info.kind,
        _ => None,
    });
    let noun = match kind {
        Some(ToolKind::Bash) => "commands",
        Some(ToolKind::WebSearch) => "web searches",
        Some(ToolKind::Web) => "pages to open",
        Some(ToolKind::Read | ToolKind::Search) => "reads",
        _ => "requests",
    };
    div()
        .flex()
        .items_center()
        .gap(t.space.sm)
        .min_h(t.size.quiet_line)
        .text_size(t.text.body_sm)
        .text_color(t.colors.text_muted)
        .child(icon("icons/shield-check.svg", t.size.icon_sm, t.extra.waits))
        .child(format!("{} {noun} wait for your answer", run.len()))
        .child(div().flex_1())
        .child(
            div()
                .flex_none()
                .text_size(t.text.caption)
                .text_color(t.colors.text_subtle)
                .child("Waiting below"),
        )
        .into_any_element()
}

fn same_answers(blocks: &[Block], b: usize) -> usize {
    let key = |blk: &Block| match blk {
        Block::Permission {
            title,
            verdict,
            info,
            ..
        } if info.questions.is_empty()
            && matches!(
                verdict,
                Verdict::Allowed | Verdict::AllowedAlways | Verdict::AllowedChat | Verdict::Denied
            ) =>
        {
            Some((title.clone(), *verdict))
        }
        _ => None,
    };
    let Some(first) = blocks.get(b).and_then(key) else {
        return 0;
    };
    blocks[b..]
        .iter()
        .take_while(|blk| key(blk).as_ref() == Some(&first))
        .count()
}

/// `newest`: the reply's last block, the one still growing while it streams.
pub(super) fn block(blocks: &[Block], b: usize, cx: &ItemContext, t: &Theme) -> AnyElement {
    let (block, newest) = (&blocks[b], b + 1 == blocks.len());
    match block {
        // The reply writes itself in as it arrives (`reveal`).
        Block::Text(text) => markdown::render_revealing(
            text,
            t,
            &CopyContext {
                state: cx.state.clone(),
                key: format!("{}-{}-{b}", cx.chat, cx.index),
                copied: cx.copied.clone(),
                scale: cx.scale,
                sources: cx.sources.clone(),
                zooms: cx.zooms.clone(),
                streaming: cx.busy && cx.last && newest,
            },
            markdown::Look::Chat,
        ),
        Block::Thinking { text, open } => thinking(text, *open != cx.detailed, newest, b, cx, t),
        Block::Tool(call) => tool(call, b, blocks, cx, t),
        Block::Permission { verdict, info, .. } if !info.questions.is_empty() => {
            super::question_card::render(*verdict, info, b, cx, t)
        }
        Block::Permission {
            title,
            detail,
            verdict,
            info,
        } => permission(title, detail, *verdict, info, blocks, b, cx, t),
        Block::File(file) => {
            let key = format!("{}-{}-{b}", cx.chat, cx.index);
            let view = super::file_card::DiagramView {
                zoom: cx
                    .zooms
                    .get(&super::file_card::zoom_key(&key))
                    .copied()
                    .unwrap_or(1.),
                text_open: cx.sources.contains(&super::file_card::text_key(&key)),
            };
            let version = crate::doc_versions::version_number(&cx.earlier_files, file);
            if crate::strip::applies(file) {
                let k = crate::strip::key(file);
                return super::file_strip::render(
                    file,
                    &key,
                    version,
                    cx.state.clone(),
                    cx.open_doc.as_ref() == Some(file),
                    file.path
                        .as_ref()
                        .is_some_and(|p| cx.writing.iter().any(|w| w == p.as_ref())),
                    cx.drawn
                        .contains(&k)
                        .then(|| cx.strips.get(&k).cloned().flatten()),
                    t,
                );
            }
            let doc_key = file
                .office()
                .and(file.bytes.as_ref())
                .map(crate::office_render::key_of);
            super::file_card::render(
                file,
                &key,
                version,
                cx.state.clone(),
                cx.open_doc.as_ref() == Some(file),
                file.path
                    .as_ref()
                    .is_some_and(|p| cx.writing.iter().any(|w| w == p.as_ref())),
                cx.scale,
                Some(view),
                super::file_card::Preview {
                    page: doc_key.and_then(|k| cx.thumbs.get(&k).cloned().flatten()),
                    count: doc_key.and_then(|k| cx.pages.get(&k).copied()),
                    ready: doc_key.is_none_or(|k| cx.drawn.contains(&k)),
                },
                t,
            )
        }
    }
}

fn toggle(
    cx: &ItemContext,
    b: usize,
) -> impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static {
    let (state, chat, msg) = (cx.state.clone(), cx.chat, cx.index);
    move |_, _, app| state.update(app, |s, cx| s.toggle_block(chat, msg, b, cx))
}

/// The model's reasoning, folded to one quiet line: "Thinking" (a soft
/// pulsing sparkle) while it runs, "Thought for 12s" after. Opened, it is
/// set small and muted, as Markdown, under a rule, and a long one scrolls
/// in its own well rather than pushing the reply away.
fn thinking(
    text: &SharedString,
    open: bool,
    newest: bool,
    b: usize,
    cx: &ItemContext,
    t: &Theme,
) -> AnyElement {
    let streaming = cx.busy && cx.last && newest;
    let label = match (streaming, cx.thoughts.iter().find(|(i, _)| *i == b)) {
        (true, _) => "Thinking".to_string(),
        (false, Some((_, s))) if *s >= 1 => {
            format!("Thought for {}", super::chat_view::elapsed(*s))
        }
        _ => "Thought".to_string(),
    };
    let key = format!("{}-{}-{b}", cx.chat, cx.index);
    let hover_key = format!("think-hv-{key}");
    let long = text.len() > 900;
    let (st_click, chat, msg) = (cx.state.clone(), cx.chat, cx.index);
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
                .child(super::button::animated_disclosure(
                    &format!("think-chev-{key}"),
                    open,
                    t.colors.text_muted,
                    t,
                )),
        )
        .child(
            div()
                .size(t.size.step_icon)
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(if streaming {
                    super::activity::thinking(
                        t,
                        f32::from(t.size.icon_sm),
                        SharedString::from(format!("think-moon-{key}")),
                    )
                } else {
                    icon("icons/bubble-text.svg", t.size.step_icon, t.extra.thought).into_any_element()
                }),
        )
        .child({
            // "Thinking" becomes "Thought for 12s" once, in a soft fade.
            let changed = super::motion::changed_at(
                &format!("think-label-{key}"),
                u64::from(streaming),
                t.motion_ms,
            );
            let text = div().child(label.clone());
            match changed {
                Some(_) => text
                    .with_animation(
                        SharedString::from(format!("think-label-{key}-{label}")),
                        Animation::new(Duration::from_millis(super::motion::played(t.motion_ms)))
                            .with_easing(gpui::ease_out_quint()),
                        |d, k| d.opacity(k),
                    )
                    .into_any_element(),
                None => text.into_any_element(),
            }
        });

    div()
        .flex()
        .flex_col()
        .child(
            super::button::KeyRow::new(
                SharedString::from(format!("think-{key}")),
                SharedString::from(format!(
                    "{label}, {}",
                    if open { "expanded" } else { "collapsed" }
                )),
                super::work_group::hover_bg_fill(&hover_key, header_row, t),
            )
            .w_full()
            .expanded(open)
            .on_hover({
                let k = hover_key.clone();
                move |h, window, _| {
                    if super::step_state::set_hovered(&k, h) {
                        window.refresh();
                    }
                }
            })
            .on_activate(move |_, app| {
                st_click.update(app, |s, cx| s.toggle_block(chat, msg, b, cx));
            }),
        )
        .children(super::motion::fold(&format!("think-fold-{key}"), open, t, || {
            Some(
                div()
                    .id(SharedString::from(format!("think-body-{key}")))
                    .mt(px(2.))
                    .mb(t.space.xs)
                    // The rule under the middle of the lead gutter.
                    .ml(t.size.icon / 2. - px(1.))
                    .pl(t.space.md)
                    .border_l_2()
                    .border_color(t.colors.border)
                    .max_h(t.size.thinking_max)
                    .when(long, super::hold_wheel)
                    .child(markdown::render_revealing(
                        text,
                        t,
                        &CopyContext {
                            state: cx.state.clone(),
                            key: format!("{key}-think"),
                            copied: cx.copied.clone(),
                            scale: cx.scale,
                            sources: cx.sources.clone(),
                            zooms: cx.zooms.clone(),
                            streaming,
                        },
                        markdown::Look::Aside,
                    ))
                    .cued(Ground::flat(t.extra.stage), t)
                    .into_any_element(),
            )
        }))
        .into_any_element()
}

/// What a change's row shows beside its text: its line numbers in the
/// file as it was and as it will be (when the change's place is known),
/// and the bytes to mark as the words that changed.
#[derive(Debug, PartialEq)]
struct RowMeta {
    old: Option<usize>,
    new: Option<usize>,
    marks: Vec<std::ops::Range<usize>>,
}

/// Each row's numbers, counted from `start` (the line the change's first
/// row sits on: above a single edit the file is the same before and
/// after), and inside each removed line paired with the added one at the
/// same place in its run, what changed.
fn row_meta(diff: &[crate::state::DiffLine], start: Option<usize>) -> Vec<RowMeta> {
    let (mut o, mut n) = (start.unwrap_or(0), start.unwrap_or(0));
    let mut out: Vec<RowMeta> = diff
        .iter()
        .map(|l| {
            let (old, new) = match l.kind {
                DiffKind::Same => {
                    (o, n) = (o + 1, n + 1);
                    (Some(o - 1), Some(n - 1))
                }
                DiffKind::Del => {
                    o += 1;
                    (Some(o - 1), None)
                }
                DiffKind::Add => {
                    n += 1;
                    (None, Some(n - 1))
                }
            };
            let known = start.is_some();
            RowMeta {
                old: old.filter(|_| known),
                new: new.filter(|_| known),
                marks: vec![],
            }
        })
        .collect();
    let mut i = 0;
    while i < diff.len() {
        if diff[i].kind != DiffKind::Del {
            i += 1;
            continue;
        }
        let dels = i;
        while i < diff.len() && diff[i].kind == DiffKind::Del {
            i += 1;
        }
        let adds = i;
        while i < diff.len() && diff[i].kind == DiffKind::Add {
            i += 1;
        }
        for k in 0..(adds - dels).min(i - adds) {
            let (gone, came) =
                crate::text_diff::changed_spans(&diff[dels + k].text, &diff[adds + k].text);
            out[dels + k].marks = gone;
            out[adds + k].marks = came;
        }
    }
    out
}

/// The line a change's first row sits on, from what the transcript numbers
/// (`first_changed_line`'s sources): a whole file written starts at 1.
fn diff_start(call: &ToolCall, read_before: Option<&str>) -> Option<usize> {
    if call.kind == ToolKind::Write {
        return Some(1);
    }
    let solid = |l: &&crate::state::DiffLine| l.text.trim().len() >= 3;
    // An added row the result numbers, less the rows above it in the new file.
    let from_result = call
        .diff
        .iter()
        .enumerate()
        .filter(|(_, l)| l.kind == DiffKind::Add && solid(l))
        .find_map(|(i, l)| numbered_line(&call.output, &l.text).map(|n| (i, n)))
        .and_then(|(i, n)| {
            n.checked_sub(call.diff[..i].iter().filter(|l| l.kind != DiffKind::Del).count())
        });
    if from_result.is_some() {
        return from_result;
    }
    // Else a kept or removed row an earlier Read numbers, less the rows
    // above it in the old file.
    let listing = read_before?;
    call.diff
        .iter()
        .enumerate()
        .filter(|(_, l)| l.kind != DiffKind::Add && solid(l))
        .find_map(|(i, l)| numbered_line(listing, &l.text).map(|n| (i, n)))
        .and_then(|(i, n)| {
            n.checked_sub(call.diff[..i].iter().filter(|l| l.kind != DiffKind::Add).count())
        })
        .filter(|n| *n > 0)
}

/// A row's two line numbers, in the data face, quiet.
fn gutter(m: &RowMeta, t: &Theme) -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .text_color(t.colors.text_subtle)
        .children([m.old, m.new].map(|n| {
            div()
                .w(t.size.diff_gutter)
                .pr(t.space.sm)
                .text_right()
                .child(n.map(|n| n.to_string()).unwrap_or_default())
        }))
}

/// A row's text, coloured by its language, the changed words marked.
fn row_text(l: &crate::state::DiffLine, m: Option<&RowMeta>, lang: &str, t: &Theme) -> gpui::StyledText {
    let mark = match l.kind {
        DiffKind::Add => t.extra.diff_add_strong,
        _ => t.extra.diff_del_strong,
    };
    markdown::code_text_marked(
        if l.text.is_empty() { " " } else { &l.text },
        lang,
        t,
        m.map_or(&[][..], |m| m.marks.as_slice()),
        mark,
    )
}

/// A change, a line per row: added and removed lines tinted, coloured by
/// the file's language, numbered from `start` when it is known, the words a
/// rewritten line changed marked.
fn diff_lines(diff: &[crate::state::DiffLine], start: Option<usize>, lang: &str, t: &Theme) -> gpui::Div {
    let meta = row_meta(diff, start);
    div()
        .py(t.space.xs)
        .font_family(t.font_mono.clone())
        .text_size(t.text.caption + px(0.5))
        .line_height(relative(1.65))
        .children(diff.iter().zip(&meta).map(|(l, m)| {
            let (bg, sign, fg) = match l.kind {
                DiffKind::Add => (Some(t.extra.diff_add), "+", t.extra.success),
                DiffKind::Del => (Some(t.extra.diff_del), "−", t.extra.danger),
                DiffKind::Same => (None, " ", t.colors.text_subtle),
            };
            div()
                .flex()
                .pr(t.space.md)
                .pl(if start.is_some() { px(0.) } else { t.space.md })
                .when_some(bg, |d, bg| d.bg(bg))
                .when(start.is_some(), |d| d.child(gutter(m, t)))
                .child(div().w(t.space.lg).flex_none().text_color(fg).child(sign))
                .child(div().whitespace_nowrap().child(row_text(l, Some(m), lang, t)))
        }))
}

/// A change's lines as `diff_lines` draws them, each open to a comment:
/// hovered, a 2px mark on its left edge and a "Comment" chip on its right;
/// clicked, a box under it to write in; saved, your comment under it with
/// your avatar. The comments go with your next message (`review_bar.rs`).
fn diff_review(
    diff: &[crate::state::DiffLine],
    start: Option<usize>,
    lang: &str,
    b: usize,
    cx: &ItemContext,
    t: &Theme,
) -> gpui::Div {
    use gpui::AnimationExt as _;
    let (chat, msg) = (cx.chat, cx.index);
    let meta = row_meta(diff, start);
    let mut rows = div()
        .py(t.space.xs)
        .font_family(t.font_mono.clone())
        .text_size(t.text.caption + px(0.5))
        .line_height(relative(1.65));
    for (i, l) in diff.iter().enumerate() {
        let (bg, sign, fg) = match l.kind {
            DiffKind::Add => (Some(t.extra.diff_add), "+", t.extra.success),
            DiffKind::Del => (Some(t.extra.diff_del), "−", t.extra.danger),
            DiffKind::Same => (None, " ", t.colors.text_subtle),
        };
        let group = SharedString::from(format!("dl-{chat}-{msg}-{b}-{i}"));
        let st = cx.state.clone();
        rows = rows.child(
            div()
                .id(group.clone())
                .map(|d| super::button::reachable(d, t))
                .group(group.clone())
                .relative()
                .flex()
                .pr(t.space.md)
                .pl(if start.is_some() { px(0.) } else { t.space.md })
                .cursor_pointer()
                .map(crate::ui::button::press)
                .when_some(bg, |d, bg| d.bg(bg))
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .top_0()
                        .bottom_0()
                        .w(px(2.))
                        .bg(t.colors.text_subtle)
                        .opacity(0.)
                        .group_hover(group.clone(), |s| s.opacity(1.)),
                )
                .when(start.is_some(), |d| d.child(gutter(&meta[i], t)))
                .child(div().w(t.space.lg).flex_none().text_color(fg).child(sign))
                .child(div().flex_1().min_w_0().whitespace_nowrap().child(row_text(l, meta.get(i), lang, t)))
                .child(
                    div()
                        .absolute()
                        .right(t.space.sm)
                        .top(px(1.))
                        .px(t.space.xs + px(2.))
                        .rounded(t.radius.small)
                        .bg(t.colors.surface)
                        .border_1()
                        .border_color(t.extra.border_strong)
                        .font_family(t.font_sans.clone())
                        .text_size(t.text.caption)
                        .text_color(t.colors.text)
                        .opacity(0.)
                        .group_hover(group.clone(), |s| s.opacity(1.))
                        .child("Comment"),
                )
                .on_click(move |_, _, app| {
                    st.update(app, |s, cx| s.open_comment(chat, msg, b, i, cx));
                }),
        );
        // Saved comments on this line.
        for c in cx.comments.iter().filter(|c| c.block == b && c.line == i) {
            rows = rows.child(
                div()
                    .flex()
                    .items_start()
                    .gap(t.space.sm)
                    .px(t.space.md)
                    .py(t.space.sm)
                    .bg(t.colors.surface)
                    .border_t_1()
                    .border_b_1()
                    .border_color(t.colors.border)
                    .font_family(t.font_sans.clone())
                    .child(
                        div()
                            .flex_none()
                            .size(px(20.))
                            .rounded_full()
                            .bg(t.extra.selected)
                            .border_1()
                            .border_color(t.extra.key_line)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(t.size.text_micro)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.colors.text_body)
                            .child(cx.initials.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(t.text.body_sm)
                            .line_height(relative(1.5))
                            .text_color(t.colors.text_body)
                            .child(c.body.clone()),
                    ),
            );
        }
        // The open box under the line.
        if cx.comment_open == Some((b, i)) {
            if let Some(field) = cx.comment_field.clone() {
                let (save, cancel) = (cx.state.clone(), cx.state.clone());
                let read = field.clone();
                let rise = super::motion::played(t.motion_ms);
                rows = rows.child(
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .gap(t.space.sm)
                        .p(px(10.))
                        .bg(t.colors.surface)
                        .border_t_1()
                        .border_b_1()
                        .border_color(t.colors.border)
                        .font_family(t.font_sans.clone())
                        .child(
                            div()
                                .min_h(px(52.))
                                .text_size(t.text.body_sm)
                                .child(gpui::component::input::Textarea::new(&field).appearance(false)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap(t.space.sm)
                                .child(
                                    super::button::Button::ghost(
                                        SharedString::from(format!("{group}-cancel")),
                                        "Cancel",
                                    )
                                    .compact()
                                    .on_click(move |_, _, app| {
                                        cancel.update(app, |s, cx| s.cancel_comment(cx))
                                    }),
                                )
                                .child(
                                    super::button::Button::primary(
                                        SharedString::from(format!("{group}-save")),
                                        "Comment",
                                    )
                                    .compact()
                                    .on_click(move |_, _, app| {
                                        let text = read.read(app).value().to_string();
                                        save.update(app, |s, cx| s.save_comment(text, cx))
                                    }),
                                ),
                        )
                        .with_animation(
                            SharedString::from(format!("{group}-box")),
                            gpui::Animation::new(Duration::from_millis(rise))
                                .with_easing(gpui::ease_out_quint()),
                            |d, k| d.opacity(k).top(px(4. * (1. - k))),
                        ),
                );
            }
        }
    }
    rows
}

/// The first line of a failed call's error, for its header.
/// A call stopped mid-way gives its reason too: it may have taken effect.
pub(super) fn failure_line(call: &ToolCall) -> Option<SharedString> {
    if !matches!(call.status, ToolStatus::Failed | ToolStatus::Interrupted) {
        return None;
    }
    call.output
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(|l| SharedString::from(l.to_string()))
}

/// The call has something to open: a command's terminal, a change, output.
pub(super) fn has_body(call: &ToolCall) -> bool {
    call.kind == ToolKind::Bash
        || !call.diff.is_empty()
        || !call.output.is_empty()
        || !call.images.is_empty()
}

/// A change's size as two tinted chips, "+76" and "−90", as Claude Code
/// shows it; a side with nothing to count is left out.
pub(super) fn diff_counts(adds: usize, dels: usize, t: &Theme) -> gpui::Div {
    // Plain figures in the data face, as the mock sets a diffstat
    // (`+48 −9`): the colour says which, no tint behind it.
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(t.space.xs)
        .font_family(t.font_mono.clone())
        .font_features(Theme::tabular_nums())
        .text_size(t.size.text_meta)
        .when(adds > 0, |d| d.child(div().text_color(t.extra.success).child(format!("+{adds}"))))
        .when(dels > 0, |d| d.child(div().text_color(t.extra.danger).child(format!("−{dels}"))))
}

/// Thumbnails shown before "+N more".
const THUMBS_SHOWN: usize = 4;

/// The pictures calls returned, as small thumbnails at the right end of
/// the step's row, so every step's pictures stand in one column down the
/// chat: each one size, cropped to fill, rounded; a click opens it whole in
/// the side panel, and Enter does too. Four at most, then how many more.
pub(super) fn step_pictures<'a>(
    images: impl Iterator<Item = &'a ToolImage>,
    key: &str,
    cx: &ItemContext,
    t: &Theme,
) -> Option<gpui::Div> {
    let all: Vec<&ToolImage> = images.collect();
    if all.is_empty() {
        return None;
    }
    let edge = t.extra.border_strong;
    Some(
        div()
            .flex_none()
            .pl(t.space.sm)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(t.space.xs)
                    .children(all.iter().take(THUMBS_SHOWN).enumerate().map(|(n, i)| {
                        let st = cx.state.clone();
                        let picture = (*i).clone();
                        let name = i.name.clone();
                        let thumb = div()
                            .w(t.size.thumb_w)
                            .h(t.size.thumb_h)
                            .rounded(t.radius.small)
                            .overflow_hidden()
                            .border_1()
                            .border_color(t.colors.border)
                            .bg(t.colors.surface)
                            .hover(move |s| s.border_color(edge))
                            .child(
                                img(i.image.clone())
                                    .size_full()
                                    .rounded(t.radius.small - px(1.))
                                    .object_fit(ObjectFit::Cover),
                            );
                        // The row it sits in opens on a click too: a click
                        // here goes no further.
                        div()
                            .id(SharedString::from(format!("thumb-stop-{key}-{n}")))
                            .flex_none()
                            .on_click(|_, _, app| app.stop_propagation())
                            .tooltip(move |w, cx| {
                                gpui::component::tooltip::Tooltip::new(name.clone()).build(w, cx)
                            })
                            .child(
                                super::button::KeyRow::new(
                                    SharedString::from(format!("thumb-{key}-{n}")),
                                    SharedString::from(format!("Open {}", i.name)),
                                    thumb,
                                )
                                .radius(t.radius.small)
                                .on_activate(move |_, app| {
                                    let picture = picture.clone();
                                    st.update(app, |s, cx| s.open_picture(picture, cx));
                                }),
                            )
                    }))
                    .when(all.len() > THUMBS_SHOWN, |d| {
                        d.child(
                            div()
                                .text_size(t.text.caption)
                                .text_color(t.colors.text_subtle)
                                .child(format!("+{} more", all.len() - THUMBS_SHOWN)),
                        )
                    }),
            ),
    )
}

/// The pictures a call returned, opened: each whole, letterboxed in a frame
/// of one size (the path bar above already names a file's).
fn pictures(call: &ToolCall, t: &Theme) -> gpui::Div {
    div()
        .flex()
        .flex_wrap()
        .gap(t.space.md)
        .p(t.space.md)
        .children(call.images.iter().map(|i| {
            div()
                .w(t.size.tool_image)
                .h(t.size.tool_image * 0.625)
                .rounded(t.radius.button)
                .overflow_hidden()
                .bg(t.colors.canvas)
                .child(
                    img(i.image.clone())
                        .size_full()
                        .rounded(t.radius.button)
                        .object_fit(ObjectFit::Contain),
                )
        }))
}

/// Maximum lines rendered initially for tool output before "Show more".
const OUTPUT_FOLD: usize = 10;
/// A change shows this many lines before "Show more": every hunk of most
/// edits, whole.
const DIFF_FOLD: usize = 24;

/// A path as a person reads it: relative to the chat's folder when inside it
/// (a plain chat's own `chats/<id>/` dropped too), `~/…` under the home
/// folder, else whole. Git Bash's `/c/Users/…` and Windows' `C:\Users\…` are
/// the same place. Pure: no disk is read while drawing.
pub fn display_path(path: &str, root: Option<&str>, home: Option<&str>) -> String {
    fn norm(p: &str) -> String {
        let mut s = p.replace('\\', "/");
        // `/c/Users` (Git Bash, MSYS) → `c:/Users`.
        let b = s.as_bytes();
        if b.len() >= 3 && b[0] == b'/' && b[1].is_ascii_alphabetic() && b[2] == b'/' {
            s = format!("{}:{}", &s[1..2], &s[2..]);
        }
        s.trim_end_matches('/').to_string()
    }
    let shown = norm(path);
    let lower = shown.to_lowercase();
    let under = |base: &str| -> Option<usize> {
        let b = norm(base).to_lowercase();
        (!b.is_empty() && lower.starts_with(&b) && lower[b.len()..].starts_with('/'))
            .then_some(b.len() + 1)
    };
    if let Some(at) = root.and_then(under) {
        let rel = &shown[at..];
        if let Some(rest) = rel.strip_prefix("chats/") {
            if let Some((_, inner)) = rest.split_once('/') {
                return inner.to_string();
            }
        }
        return rel.to_string();
    }
    if let Some(at) = home.and_then(under) {
        return format!("~/{}", &shown[at..]);
    }
    path.to_string()
}

/// What a call's line names: a file by its name alone (`app.ts`; the whole
/// path shows on hover and is copied on a click), anything else as its row
/// says it.
fn target_label(call: &ToolCall) -> SharedString {
    if names_a_file(call) {
        super::changed_files::file_name(call.target.as_ref())
            .to_string()
            .into()
    } else {
        call.shown_target()
    }
}

/// The call's target is a file path (Read, Edit, Write).
fn names_a_file(call: &ToolCall) -> bool {
    matches!(call.kind, ToolKind::Read | ToolKind::Edit | ToolKind::Write)
        && !call.target.trim().is_empty()
}

/// A finished edit with lines to show: its line opens the change in the
/// side panel, and its chevron opens the change in place.
pub(super) fn opens_in_panel(call: &ToolCall) -> bool {
    matches!(call.kind, ToolKind::Edit | ToolKind::Write)
        && call.status == ToolStatus::Done
        && !call.diff.is_empty()
}

pub(super) fn run_fold_key(chat: usize, msg: usize, b: usize) -> String {
    format!("run-fold-{chat}-{msg}-{b}")
}

pub(super) fn is_problem(status: ToolStatus) -> bool {
    matches!(status, ToolStatus::Failed | ToolStatus::Interrupted)
}

pub(super) fn prob_fold_key(chat: usize, msg: usize, b: usize) -> String {
    format!("prob-fold-{chat}-{msg}-{b}")
}

/// Effective open state of a tool block: a problem starts expanded (never
/// hidden behind a collapse) until toggled via `ui_toggles`, unless a later
/// step of the reply succeeded: a failure KodAct recovered from (a missing
/// tool it looked for, a retried command) folds to its one line, so the
/// chat isn't a wall of error output. Toggling still opens it.
pub(super) fn tool_is_open(call: &ToolCall, b: usize, blocks: &[Block], cx: &ItemContext) -> bool {
    // The step at work shows what it is doing until you fold it; once it
    // lands it folds to its line with the others.
    if call.status == ToolStatus::Running {
        return !cx.ui_toggles.contains(&run_fold_key(cx.chat, cx.index, b));
    }
    if is_problem(call.status) {
        let toggled = cx.ui_toggles.contains(&prob_fold_key(cx.chat, cx.index, b));
        if recovered(blocks, b) {
            toggled
        } else {
            !toggled
        }
    } else {
        call.open
    }
}

/// A later step of this reply finished well.
pub(super) fn recovered(blocks: &[Block], b: usize) -> bool {
    blocks
        .iter()
        .skip(b + 1)
        .any(|x| matches!(x, Block::Tool(c) if c.status == ToolStatus::Done))
}

/// Concise single-line outcome suffix (e.g. `"42 lines"`, `"exit 0"`, `"failed"`).
pub(super) fn tool_outcome(call: &ToolCall) -> Option<String> {
    match call.status {
        ToolStatus::Running => None,
        ToolStatus::Declined => {
            if call.output.starts_with(crate::state::AGENT_STOPPED) {
                None
            } else {
                Some("skipped".into())
            }
        }
        ToolStatus::Interrupted => Some("stopped".into()),
        ToolStatus::Failed => {
            if call.kind == ToolKind::Bash {
                Some("failed".into())
            } else if call.output.trim().is_empty() {
                Some("failed".into())
            } else {
                None
            }
        }
        ToolStatus::Done => {
            let trimmed = call.output.trim();
            let lines = if trimmed.is_empty() {
                0
            } else {
                trimmed.lines().count()
            };
            match call.kind {
                ToolKind::Read if lines > 0 => {
                    Some(format!("{lines} line{}", if lines == 1 { "" } else { "s" }))
                }
                // A test run says what passed, as the runner sums it up.
                ToolKind::Bash if test_passed(trimmed).is_some() => test_passed(trimmed),
                ToolKind::Bash if lines > 0 => Some(format!(
                    "exit 0 · {lines} line{}",
                    if lines == 1 { "" } else { "s" }
                )),
                ToolKind::Bash => Some("exit 0".into()),
                ToolKind::Search => {
                    let hits = trimmed.lines().filter(|l| !l.trim().is_empty()).count();
                    if hits > 0 {
                        Some(format!("{hits} match{}", if hits == 1 { "" } else { "es" }))
                    } else {
                        Some("no matches".into())
                    }
                }
                ToolKind::Edit | ToolKind::Write if call.diff.is_empty() => Some("saved".into()),
                ToolKind::Edit | ToolKind::Write => None,
                _ if lines > 0 => {
                    Some(format!("{lines} line{}", if lines == 1 { "" } else { "s" }))
                }
                _ => None,
            }
        }
    }
}

/// Keyboard-accessible "Show more / Show less" toggle row backed by `ui_toggles`.
pub(super) fn show_more_toggle(
    id: String,
    toggle_key: String,
    more_label: String,
    chat: Option<usize>,
    expanded: bool,
    state: Entity<AppState>,
    t: &Theme,
) -> AnyElement {
    let label = if expanded {
        "Show less".to_string()
    } else {
        more_label
    };
    let hover = t.colors.hover;
    let accent = t.colors.primary;
    let inner = div()
        .flex()
        .items_center()
        .gap(t.space.xs)
        .px(t.space.md)
        .h(px(26.))
        .border_t_1()
        .border_color(t.colors.border)
        .bg(t.extra.sunk)
        .hover(move |s| s.bg(hover))
        .text_size(t.text.caption)
        .font_weight(FontWeight::MEDIUM)
        .text_color(accent)
        .child(super::button::disclosure(&id, expanded, t.size.icon_xs, accent, t))
        .child(label.clone());
    super::button::KeyRow::new(
        SharedString::from(id),
        SharedString::from(format!(
            "{label}, {}",
            if expanded { "expanded" } else { "collapsed" }
        )),
        inner,
    )
    .w_full()
    .radius(px(0.))
    .expanded(expanded)
    .on_activate(move |_, app| {
        state.update(app, |s, cx| s.toggle_ui(toggle_key.clone(), chat, cx));
    })
    .into_any_element()
}

/// A tool call's one quiet line: `icon + action + target + outcome`. Clicking
/// (or pressing Enter/Space) toggles details; errors stay expanded by default.
/// A step's file name: the whole path on hover, copied on a click (the
/// click goes no further, so the line doesn't also open).
fn file_label(label: gpui::Div, call: &ToolCall, key: &str, cx: &ItemContext) -> AnyElement {
    if !names_a_file(call) {
        return label.into_any_element();
    }
    let full = SharedString::from(call.target.to_string());
    let tip = SharedString::from(format!("{full}\nClick to copy the path"));
    let st = cx.state.clone();
    label
        .id(SharedString::from(format!("tool-path-{key}")))
        .cursor_pointer()
        .tooltip(move |w, cx| gpui::component::tooltip::Tooltip::new(tip.clone()).build(w, cx))
        .on_click(move |_, _, app| {
            app.stop_propagation();
            app.write_to_clipboard(gpui::ClipboardItem::new_string(full.to_string()));
            st.update(app, |s, cx| s.show_toast("Path copied", cx));
        })
        .into_any_element()
}

fn shimmer_text(
    id: impl Into<gpui::ElementId>,
    text: String,
    mono: bool,
    bold: bool,
    t: &Theme,
) -> AnyElement {
    shimmer_sized(id, text, mono, bold, None, t)
}

/// A line of muted text with the step shimmer running through it (still
/// under reduced motion), at `size` when given, else the step's own size.
pub(super) fn shimmer_sized(
    id: impl Into<gpui::ElementId>,
    text: String,
    mono: bool,
    bold: bool,
    size: Option<gpui::Pixels>,
    t: &Theme,
) -> AnyElement {
    let muted = t.colors.text_muted;
    let main = t.colors.text;
    let base = div()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .when(mono, |d| {
            d.font_family(t.font_mono.clone())
                .text_size(t.text.caption + px(0.5))
        })
        .when(!mono, |d| d.text_size(t.text.body_sm))
        .when_some(size, |d, size| d.text_size(size))
        .when(bold, |d| d.font_weight(FontWeight::MEDIUM))
        .text_color(muted);
    if super::motion::reduced_motion() || text.is_empty() {
        return base.text_ellipsis().child(text).into_any_element();
    }
    let ms = super::motion::played(t.motion.step_shimmer_ms).max(1);
    let full_text: SharedString = text.clone().into();
    let total_chars = text.chars().count().max(1);
    let char_bytes: Vec<usize> = text
        .char_indices()
        .map(|(b, _)| b)
        .chain(std::iter::once(text.len()))
        .collect();
    base.with_animation(
        id,
        Animation::new(Duration::from_millis(ms)).repeat(),
        move |d, phase| {
            let buckets = total_chars.min(24).max(1);
            let mut runs = Vec::with_capacity(buckets);
            for bi in 0..buckets {
                let c0 = bi * total_chars / buckets;
                let c1 = (bi + 1) * total_chars / buckets;
                if c0 >= c1 {
                    continue;
                }
                let b0 = char_bytes[c0];
                let b1 = char_bytes[c1];
                let frac = ((c0 + c1) as f32 * 0.5) / (total_chars as f32);
                let m = super::step_state::shimmer_mix(frac, phase);
                let color = if m > 0.01 {
                    super::activity::blend(muted, main, m)
                } else {
                    muted
                };
                runs.push((
                    b0..b1,
                    gpui::HighlightStyle {
                        color: Some(color),
                        ..Default::default()
                    },
                ));
            }
            d.child(gpui::StyledText::new(full_text.clone()).with_highlights(runs))
        },
    )
    .into_any_element()
}

pub(super) fn tool_header(
    call: &ToolCall,
    b: usize,
    blocks: &[Block],
    cx: &ItemContext,
    t: &Theme,
) -> AnyElement {
    if crate::state::is_agent_tool(&call.target) {
        return super::agent_row::render(call, b, blocks, cx, t);
    }
    let failed = call.status == ToolStatus::Failed;
    let unknown = call.status == ToolStatus::Interrupted;
    let adds = call
        .diff
        .iter()
        .filter(|l| l.kind == DiffKind::Add && !failed && !unknown)
        .count();
    let dels = call
        .diff
        .iter()
        .filter(|l| l.kind == DiffKind::Del && !failed && !unknown)
        .count();
    let shell = call.kind == ToolKind::Bash;
    let has_body = has_body(call);
    let shown_open = has_body && tool_is_open(call, b, blocks, cx);
    let outcome = tool_outcome(call);
    // A test run's sum, once it is done; and when it got done in view, so
    // its pill pops in then (and not when an old chat is opened).
    let tests = (shell && call.status != ToolStatus::Running)
        .then(|| super::pop::test_summary(&call.output))
        .flatten();
    let tests_at = super::motion::changed_at(
        &format!("tests-{}-{}-{b}", cx.chat, cx.index),
        (call.status != ToolStatus::Running) as u64,
        t.motion.pop_ms,
    );
    let waiting = call.status == ToolStatus::Running && awaits_you(blocks, b);
    let live = cx.busy && cx.last;
    let visual = super::step_state::map_step_state(call.status, waiting, live);
    let why = failure_line(call)
        .filter(|_| !shell && super::step_state::shows_failure_reason(visual));
    let icon_spec = super::step_state::step_icon_spec(visual);
    let shimmer = super::step_state::step_label_style(visual) == super::step_state::StepLabelStyle::Shimmer;
    let verb = if call.status == ToolStatus::Declined
        && call.output.starts_with(crate::state::AGENT_STOPPED)
    {
        "Stopped"
    } else {
        call.kind.verb(call.status)
    };
    let mono_target = matches!(
        call.kind,
        ToolKind::Read | ToolKind::Edit | ToolKind::Write | ToolKind::Search | ToolKind::Bash
    );
    let one_line = |d: gpui::Div| {
        d.min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
    };
    let is_recovered = failed && recovered(blocks, b);
    let key = format!("{}-{}-{b}", cx.chat, cx.index);
    let hover_key = format!("tool-hv-{key}");
    let in_panel = opens_in_panel(call);

    let leading_chev: AnyElement = if has_body && !in_panel {
        super::button::animated_disclosure(
            &format!("tool-chev-{key}"),
            shown_open,
            t.colors.text_muted,
            t,
        )
    } else if has_body && in_panel {
        let (st, chat, msg) = (cx.state.clone(), cx.chat, cx.index);
        let tip = if shown_open {
            "Hide the change here"
        } else {
            "Show the change here"
        };
        div()
            .id(SharedString::from(format!("tool-fold-{key}")))
            .size(t.size.chevron)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .map(crate::ui::button::press)
            .rounded(t.radius.small)
            .hover({
                let bg = t.colors.hover;
                move |s| s.bg(bg)
            })
            .child(super::button::animated_disclosure(
                &format!("tool-pchev-{key}"),
                shown_open,
                t.colors.text_muted,
                t,
            ))
            .tooltip(move |w, cx| gpui::component::tooltip::Tooltip::new(tip).build(w, cx))
            .on_click(move |_, _, app| {
                app.stop_propagation();
                st.update(app, |s, cx| s.toggle_block(chat, msg, b, cx));
            })
            .into_any_element()
    } else {
        div().into_any_element()
    };

    let step_icon: AnyElement = match icon_spec {
        super::step_state::StepIconSpec::Spinner => {
            super::spinner::step_spinner(t, SharedString::from(format!("step-spin-{key}")))
        }
        super::step_state::StepIconSpec::ToolIcon { danger: false } => {
            let settled_path = if call.status == ToolStatus::Interrupted {
                "icons/circle-pause.svg"
            } else {
                call.kind.icon()
            };
            match super::step_state::done_crossfade_at(&key, visual, t.motion.step_done_fade_ms) {
                Some(at) => {
                    let fade_ms = super::motion::fade_only_ms(
                        t.motion.step_done_fade_ms,
                        t.motion.reduced_fade_ms,
                    )
                    .max(1);
                    let gone = at.elapsed().as_millis() as u64;
                    let start = (gone as f32 / fade_ms as f32).clamp(0., 1.);
                    let left = fade_ms.saturating_sub(gone).max(1);
                    let muted = t.colors.text_muted;
                    let sz = t.size.step_icon;
                    let t_clone = t.clone();
                    let reduced = super::motion::reduced_motion();
                    div()
                        .size(sz)
                        .flex_none()
                        .with_animation(
                            SharedString::from(format!("step-xf-{key}")),
                            Animation::new(Duration::from_millis(left)),
                            move |d, k| {
                                let e = start + (1. - start) * k;
                                if reduced {
                                    d.child(div().opacity(e).child(icon(settled_path, sz, muted)))
                                } else {
                                    d.child(
                                        div()
                                            .relative()
                                            .size(sz)
                                            .child(
                                                div()
                                                    .absolute()
                                                    .inset_0()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .opacity(1. - e)
                                                    .child(super::spinner::step_spinner_frame(
                                                        &t_clone,
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .absolute()
                                                    .inset_0()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .opacity(e)
                                                    .child(icon(settled_path, sz, muted)),
                                            ),
                                    )
                                }
                            },
                        )
                        .into_any_element()
                }
                None => icon(settled_path, t.size.step_icon, t.colors.text_muted).into_any_element(),
            }
        }
        super::step_state::StepIconSpec::ToolIcon { danger: true } => {
            let full = SharedString::from(call.output.trim().to_string());
            let tint = if is_recovered {
                t.colors.text_muted
            } else {
                t.extra.danger
            };
            div()
                .id(SharedString::from(format!("tool-why-{key}")))
                .size(t.size.step_icon)
                .flex()
                .items_center()
                .justify_center()
                .child(icon(call.kind.icon(), t.size.step_icon, tint))
                .when(!full.is_empty(), |d| {
                    d.tooltip(move |w, cx| {
                        gpui::component::tooltip::Tooltip::new(full.clone()).build(w, cx)
                    })
                })
                .into_any_element()
        }
        super::step_state::StepIconSpec::HandWaiting => {
            icon("icons/hand.svg", t.size.step_icon, t.extra.waits).into_any_element()
        }
    };

    let row_content = div()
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
                .child(leading_chev),
        )
        .child(
            div()
                .size(t.size.step_icon)
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(step_icon),
        )
        .map(|d| match (&call.note, shell) {
            (Some(note), true) if shimmer => d.child(shimmer_text(
                SharedString::from(format!("shim-note-{key}")),
                note.to_string(),
                false,
                !is_recovered,
                t,
            )),
            (Some(note), true) => d.child(
                one_line(div())
                    .text_color(if is_recovered {
                        t.colors.text_muted
                    } else {
                        t.colors.text
                    })
                    .font_weight(if is_recovered {
                        FontWeight::NORMAL
                    } else {
                        FontWeight::MEDIUM
                    })
                    .child(note.clone()),
            ),
            _ if shimmer => d.child({
                let label_box = div()
                    .min_w_0()
                    .when(call.note.is_some() || why.is_some(), |d| {
                        d.flex_none().max_w(px(300.))
                    })
                    .child(shimmer_text(
                        SharedString::from(format!("shim-call-{key}")),
                        format!("{verb} {}", target_label(call)),
                        mono_target,
                        !is_recovered,
                        t,
                    ));
                file_label(label_box, call, &key, cx)
            }),
            _ => d
                .when(!failed, |d| d.child(div().flex_none().child(verb)))
                .child({
                    let label = one_line(div())
                        .when(call.note.is_some() || why.is_some(), |d| {
                            d.flex_none().max_w(px(260.))
                        })
                        .when(mono_target, |d| d.font_family(t.font_mono.clone()))
                        .text_size(if mono_target {
                            t.text.caption + px(0.5)
                        } else {
                            t.text.body_sm
                        })
                        .font_weight(if is_recovered {
                            FontWeight::NORMAL
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(if is_recovered {
                            t.colors.text_muted
                        } else {
                            t.colors.text
                        })
                        .child(target_label(call));
                    file_label(label, call, &key, cx)
                })
                .children(
                    call.note
                        .clone()
                        .filter(|_| why.is_none() && outcome.is_none())
                        .map(|n| one_line(div()).text_color(t.colors.text_subtle).child(n)),
                ),
        })
        .children(why.as_ref().map(|w| {
            one_line(div())
                .text_size(t.text.caption)
                .text_color(if is_recovered {
                    t.colors.text_subtle
                } else {
                    t.colors.text_muted
                })
                .child(format!("· {w}"))
        }))
        // A test run's sum pops in as a small result pill: what passed, or
        // what failed, in the soft tint of how it went.
        .children(tests.map(|(passed, bad)| {
            let (ink, ground, words) = if bad > 0 {
                (t.extra.danger, t.extra.danger_tint, format!("{bad} failed · {passed} passed"))
            } else {
                (t.extra.success, t.extra.success_tint, format!("{passed} passed"))
            };
            let pill = div()
                .flex_none()
                .ml(t.space.xs)
                .px(t.space.sm)
                .rounded(t.radius.pill)
                .bg(ground)
                .text_color(ink)
                .font_family(t.font_mono.clone())
                .text_size(t.text.caption)
                .child(words)
                .into_any_element();
            super::pop::arrive(
                SharedString::from(format!("tests-{}-{}-{b}", cx.chat, cx.index)),
                tests_at,
                pill,
                t,
            )
        }))
        .children(outcome.as_ref().filter(|_| tests.is_none()).map(|out| {
            let reason = if failed && shell {
                "exit 1".to_string()
            } else {
                out.clone()
            };
            one_line(div())
                .flex_none()
                .text_size(t.text.caption)
                .text_color(if failed {
                    t.colors.text_muted
                } else {
                    t.colors.text_subtle
                })
                .child(format!("· {reason}"))
                .into_any_element()
        }))
        .when(adds + dels > 0, |d| {
            d.child(div().flex_1()).child(diff_counts(adds, dels, t))
        })
        .when_some(
            call.took.map(took_words).filter(|_| adds + dels == 0),
            |d, w| {
                d.child(div().flex_1()).child(super::work_group::hover_meta(
                    &hover_key,
                    div()
                        .flex_none()
                        .font_family(t.font_mono.clone())
                        .text_size(t.text.caption)
                        .child(w),
                    t,
                ))
            },
        );

    let pictures = step_pictures(
        call.images.iter(),
        &key,
        cx,
        t,
    )
    .filter(|_| !shown_open);
    let inner = div()
        .flex()
        .items_center()
        .min_w_0()
        .child(div().flex_1().min_w_0().child(super::work_group::hover_bg_fill(&hover_key, row_content, t)))
        .children(pictures);
    let aria = format!(
        "{verb} {}{}{}",
        call.shown_target(),
        outcome
            .as_deref()
            .or_else(|| why.as_deref())
            .map(|o| format!(", {o}"))
            .unwrap_or_default(),
        if !has_body {
            ""
        } else if shown_open {
            ", expanded"
        } else {
            ", collapsed"
        }
    );
    let aria = if in_panel {
        format!("{aria}, opens the change beside the chat")
    } else {
        aria
    };
    let mut row =
        super::button::KeyRow::new(SharedString::from(format!("tool-{key}")), aria, inner)
            .w_full()
            .on_hover({
                let k = hover_key.clone();
                move |h, window, _| {
                    if super::step_state::set_hovered(&k, h) {
                        window.refresh();
                    }
                }
            });
    if in_panel {
        let (st, chat, msg) = (cx.state.clone(), cx.chat, cx.index);
        let path = call.target.to_string();
        row = row.on_activate(move |_, app| {
            st.update(app, |s, cx| s.open_change(chat, msg, &path, Some(b), cx));
        });
    } else if has_body {
        let (st, chat, msg) = (cx.state.clone(), cx.chat, cx.index);
        let fold_key = if call.status == ToolStatus::Running {
            Some(run_fold_key(chat, msg, b))
        } else if is_problem(call.status) {
            Some(prob_fold_key(chat, msg, b))
        } else {
            None
        };
        row = row.expanded(shown_open).on_activate(move |_, app| {
            st.update(app, |s, cx| match &fold_key {
                Some(k) => s.toggle_ui(k.clone(), Some(chat), cx),
                None => s.toggle_block(chat, msg, b, cx),
            });
        });
    }
    row.into_any_element()
}

/// The file line `text` sits on in a numbered listing (`cat -n`, as Read
/// and some edit results give it: `  212\ttext` or `212→text`).
fn numbered_line(listing: &str, text: &str) -> Option<usize> {
    let want = text.trim_end();
    if want.trim().is_empty() {
        return None;
    }
    listing.lines().find_map(|line| {
        let rest = line.trim_start();
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        if digits == 0 {
            return None;
        }
        let (n, after) = rest.split_at(digits);
        let text = after.strip_prefix('\t').or_else(|| after.strip_prefix('→'))?;
        (text.trim_end() == want).then(|| n.parse().ok()).flatten()
    })
}

/// The line a change starts at, from what the transcript itself numbers:
/// the edit's result when it carries the edited snippet (its first added
/// row), else the latest Read of the same file before it (where the
/// change's first kept or removed row sat: the hunk's start in the file as
/// it was, as `@@ -n` counts it). None when neither numbers it: the line is
/// never guessed.
fn first_changed_line(
    diff: &[crate::state::DiffLine],
    output: &str,
    read_before: Option<&str>,
) -> Option<usize> {
    if let Some(n) = diff
        .iter()
        .find(|l| l.kind == DiffKind::Add)
        .and_then(|added| numbered_line(output, &added.text))
    {
        return Some(n);
    }
    let listing = read_before?;
    let old = diff
        .iter()
        .find(|l| l.kind != DiffKind::Add && !l.text.trim().is_empty())?;
    numbered_line(listing, &old.text)
}

/// The latest Read of `path` before block `b` in this reply: its listing.
fn read_before<'a>(blocks: &'a [Block], b: usize, path: &str) -> Option<&'a str> {
    blocks[..b.min(blocks.len())].iter().rev().find_map(|block| match block {
        Block::Tool(c) if c.kind == ToolKind::Read && c.target.as_ref() == path => {
            Some(c.output.as_ref())
        }
        _ => None,
    })
}

/// What a tool call's line opens to, in one quiet frame: a file change
/// headed by its full path (with Keep and Revert), a command's terminal
/// block, or what went in and came out. A failed/interrupted call starts
/// expanded with its error/warning first, and long outputs (>10 lines)
/// collapse cleanly behind a "Show more" toggle without losing text.
pub(super) fn tool_body(
    call: &ToolCall,
    b: usize,
    blocks: &[Block],
    cx: &ItemContext,
    t: &Theme,
) -> Option<AnyElement> {
    // It folds open and shut under its line, and eases to its new height
    // when Show more (or less) changes what it shows.
    let open = tool_is_open(call, b, blocks, cx) && has_body(call);
    let key = format!("{}-{}-{b}", cx.chat, cx.index);
    let more = [format!("diff-more-{key}"), format!("out-more-{key}")]
        .iter()
        .enumerate()
        .fold(0u64, |v, (i, k)| v | ((cx.ui_toggles.contains(k) as u64) << i));
    let fold_key = format!("tool-body-{key}");
    super::motion::fold(&fold_key, open, t, || {
        tool_body_now(call, b, blocks, cx, t).map(|el| super::motion::grow(&fold_key, more, el, t))
    })
}

/// A tool call's body as it is now, open.
fn tool_body_now(
    call: &ToolCall,
    b: usize,
    blocks: &[Block],
    cx: &ItemContext,
    t: &Theme,
) -> Option<AnyElement> {
    if !has_body(call) {
        return None;
    }
    let frame = || {
        div()
            .mt(t.space.xs)
            .mb(t.space.xs)
            .rounded(t.radius.button)
            .border_1()
            .border_color(t.colors.border)
            .bg(t.extra.sunk)
            .overflow_hidden()
            .flex()
            .flex_col()
    };
    let key = format!("{}-{}-{b}", cx.chat, cx.index);
    let lang = markdown::lang_of(&call.target);
    if call.kind == ToolKind::Bash {
        let at = terminal::Where {
            state: cx.state.clone(),
            place: cx.place.clone(),
            chat: cx.chat,
            msg: cx.index,
            block: b,
            copied: cx.copied.clone(),
            busy: cx.busy,
        };
        return Some(
            frame()
                .child(terminal::block(call, &at, t))
                .into_any_element(),
        );
    }
    let file = matches!(call.kind, ToolKind::Read | ToolKind::Edit | ToolKind::Write);
    let path_bar = file.then(|| {
        div()
            .flex()
            .items_center()
            .gap(t.space.sm)
            .px(t.space.md)
            .min_h(t.size.row + px(4.))
            .bg(t.colors.surface)
            .border_b_1()
            .border_color(t.colors.border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_family(t.font_mono.clone())
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_muted)
                    .child(display_path(
                        &call.target,
                        cx.root.as_deref(),
                        crate::rules::home_dir().as_deref().and_then(|h| h.to_str()),
                    )),
            )
            // Where the change starts in the file, when the tool's result
            // said so: `@@ 214`.
            .children(first_changed_line(
                &call.diff,
                &call.output,
                read_before(blocks, b, &call.target),
            )
            .map(|n| {
                div()
                    .flex_none()
                    .font_family(t.font_mono.clone())
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_subtle)
                    .child(format!("@@ {n}"))
            }))
            .children(review_controls(call, b, cx, t))
    });
    if !call.images.is_empty() {
        return Some(
            frame()
                .children(path_bar)
                .child(pictures(call, t))
                .into_any_element(),
        );
    }
    let diff_more_key = format!("diff-more-{key}");
    let diff_expanded = cx.ui_toggles.contains(&diff_more_key);
    // Folded, a change shows its first `DIFF_FOLD` rows, every hunk in
    // them; the rest are one click on.
    let fold_at = DIFF_FOLD;
    let diff_truncated = call.diff.len() > fold_at;
    let start = diff_start(call, read_before(blocks, b, &call.target));
    let shown_diff = if diff_truncated && !diff_expanded {
        &call.diff[..fold_at]
    } else {
        call.diff.as_slice()
    };

    let out_more_key = format!("out-more-{key}");
    let out_expanded = cx.ui_toggles.contains(&out_more_key);

    if matches!(call.status, ToolStatus::Failed | ToolStatus::Interrupted) {
        let stopped = call.status == ToolStatus::Interrupted;
        let err_trunc = super::truncate_lines(&call.output, OUTPUT_FOLD);
        let err_text = if err_trunc.truncated && !out_expanded {
            err_trunc.shown.to_string()
        } else {
            call.output.trim().to_string()
        };
        return Some(
            frame()
                .border_color(if stopped {
                    t.extra.warning.opacity(0.45)
                } else {
                    t.extra.danger.opacity(0.45)
                })
                .children(path_bar)
                .when(!call.output.trim().is_empty(), |d| {
                    d.child(
                        div()
                            .px(t.space.md)
                            .py(t.space.sm)
                            .bg(if stopped {
                                t.extra.warning_tint
                            } else {
                                t.extra.danger_tint
                            })
                            .font_family(t.font_mono.clone())
                            .text_size(t.text.caption + px(0.5))
                            .line_height(relative(1.45))
                            .text_color(t.colors.text)
                            .child(err_text),
                    )
                    .when(err_trunc.truncated, |d| {
                        let more_lbl = if err_trunc.hidden_lines > 0 {
                            format!("Show {} more lines", err_trunc.hidden_lines)
                        } else {
                            "Show full error".to_string()
                        };
                        d.child(show_more_toggle(
                            format!("err-more-{key}"),
                            out_more_key.clone(),
                            more_lbl,
                            Some(cx.chat),
                            out_expanded,
                            cx.state.clone(),
                            t,
                        ))
                    })
                })
                .when(!call.diff.is_empty(), |d| {
                    d.child(
                        div()
                            .px(t.space.md)
                            .pt(t.space.sm)
                            .text_size(t.text.caption)
                            .text_color(t.colors.text_muted)
                            .child(if stopped {
                                "May or may not have been applied"
                            } else {
                                "Not applied"
                            }),
                    )
                    .child(diff_lines(shown_diff, start, lang, t).opacity(0.75))
                    .when(diff_truncated, |d| {
                        d.child(show_more_toggle(
                            format!("diff-more-btn-{key}"),
                            diff_more_key.clone(),
                            format!("Show {} more lines", call.diff.len() - fold_at),
                            Some(cx.chat),
                            diff_expanded,
                            cx.state.clone(),
                            t,
                        ))
                    })
                })
                .into_any_element(),
        );
    }
    Some(if !call.diff.is_empty() {
        frame()
            .children(path_bar)
            .child(diff_review(shown_diff, start, lang, b, cx, t))
            .when(diff_truncated, |d| {
                d.child(show_more_toggle(
                    format!("diff-more-btn-{key}"),
                    diff_more_key,
                    format!("Show {} more lines", call.diff.len() - fold_at),
                    Some(cx.chat),
                    diff_expanded,
                    cx.state.clone(),
                    t,
                ))
            })
            .into_any_element()
    } else {
        let out_trunc = super::truncate_lines(&call.output, OUTPUT_FOLD);
        let out_text: SharedString = if out_trunc.truncated && !out_expanded {
            out_trunc.shown.to_string().into()
        } else {
            call.output.clone()
        };
        let out_lang = if call.kind == ToolKind::Read {
            lang
        } else {
            ""
        };
        // Seen while it runs: its output, when it comes, writes in.
        if call.output.trim().is_empty() {
            super::reveal::step_lines(
                &format!("{key}-out"),
                "",
                call.status == ToolStatus::Running,
                &t.motion,
            );
        }
        frame()
            .children(path_bar)
            .child(io_row("IN", call.target.clone(), "", t))
            .when(!call.output.trim().is_empty(), |d| {
                d.child(io_row_out(&key, out_text, out_lang, false, t))
                    .when(out_trunc.truncated, |d| {
                        let more_lbl = if out_trunc.hidden_lines > 0 {
                            format!("Show {} more lines", out_trunc.hidden_lines)
                        } else {
                            "Show full output".to_string()
                        };
                        d.child(show_more_toggle(
                            format!("out-more-btn-{key}"),
                            out_more_key,
                            more_lbl,
                            Some(cx.chat),
                            out_expanded,
                            cx.state.clone(),
                            t,
                        ))
                    })
            })
            .into_any_element()
    })
}

/// A row a jump landed on: an accent ring that fades, so the eye finds it.
pub(super) fn flash(row: gpui::Div, b: usize, cx: &ItemContext, t: &Theme) -> AnyElement {
    if cx.flash != Some(b) {
        return row.into_any_element();
    }
    let ring = t.colors.primary;
    // The ring sits just outside the row, so nothing moves when it shows.
    row.rounded(t.radius.button)
        .mx(-t.space.sm)
        .px(t.space.sm - px(2.))
        .border_2()
        .border_color(ring)
        .with_animation(
            SharedString::from(format!("flash-{}-{}-{b}", cx.chat, cx.index)),
            Animation::new(Duration::from_millis(t.motion.flash_ms)).with_easing(gpui::ease_in_out),
            move |d, delta| d.border_color(ring.opacity(1. - delta)),
        )
        .into_any_element()
}

fn tool(call: &ToolCall, b: usize, blocks: &[Block], cx: &ItemContext, t: &Theme) -> AnyElement {
    // The task list is a card, never a plain tool row: the reply's first
    // `TodoWrite` holds it, showing the latest list; later ones add nothing.
    if super::todo_card::is_todo(call) {
        return match super::todo_card::slot(blocks, b) {
            Some(latest) => {
                let list = match &blocks[latest] {
                    Block::Tool(c) => super::todo_card::TodoList::from_call(c),
                    _ => super::todo_card::TodoList::from_call(call),
                };
                let key = format!("{}-{}", cx.chat, cx.index);
                flash(
                    div().child(super::todo_card::render(&list, cx.busy && cx.last, &key, &cx.state, t)),
                    b,
                    cx,
                    t,
                )
            }
            None => div().into_any_element(),
        };
    }
    let is_agent = crate::state::is_agent_tool(&call.target);
    // A lone call is a quiet line, as one in a run is; its body opens under it
    // (sub-agent cards open in the right-side Agents inspector instead).
    let row = div()
        .flex()
        .flex_col()
        .child(tool_header(call, b, blocks, cx, t))
        .when(!is_agent, |d| d.children(tool_body(call, b, blocks, cx, t)));
    flash(row, b, cx, t)
}

/// A finished file change's review: Keep and Revert… while undecided; then
/// "Kept", or "Reverted" with Re-apply (which KodAct CLI can't do yet).
fn review_controls(call: &ToolCall, b: usize, cx: &ItemContext, t: &Theme) -> Option<AnyElement> {
    if !matches!(call.kind, ToolKind::Edit | ToolKind::Write) || call.status != ToolStatus::Done {
        return None;
    }
    let review = file_review(call, b, cx, t);
    // A web page KodAct wrote here: a look at it in the side panel's browser.
    let page = matches!(
        markdown::lang_of(&call.target)
            .to_ascii_lowercase()
            .as_str(),
        "html" | "htm"
    );
    if !page || cx.place.is_some() || call.review == Review::Reverted {
        return review;
    }
    let (state, chat, path) = (cx.state.clone(), cx.chat, call.target.to_string());
    let hover = t.colors.hover;
    let key = format!("{}-{}-{b}", cx.chat, cx.index);
    let preview = div()
        .id(SharedString::from(format!("preview-{key}")))
        .map(|d| super::button::reachable(d, t))
        .flex()
        .items_center()
        .gap(px(3.))
        .px(t.space.sm)
        .h(t.size.control - px(4.))
        .rounded(t.radius.button)
        .cursor_pointer()
        .map(crate::ui::button::press)
        .hover(move |s| s.bg(hover))
        .text_size(t.text.caption)
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.colors.primary)
        .child(icon("icons/globe.svg", t.size.icon_xs, t.colors.primary))
        .child("Preview")
        .tooltip(|window, cx| {
            gpui::component::tooltip::Tooltip::new("Open the page in the side panel's browser")
                .build(window, cx)
        })
        .on_click(move |_, _, app| {
            app.stop_propagation();
            state.update(app, |s, cx| s.preview_page(chat, &path, cx));
        });
    Some(
        div()
            .flex()
            .items_center()
            .gap(px(2.))
            .child(preview)
            .children(review)
            .into_any_element(),
    )
}

/// Keep or revert a file change, or what was decided.
fn file_review(call: &ToolCall, b: usize, cx: &ItemContext, t: &Theme) -> Option<AnyElement> {
    let key = format!("{}-{}-{b}", cx.chat, cx.index);
    let hover = t.colors.hover;
    let small = |id: String, label: &'static str, path: &'static str, color: gpui::Hsla| {
        div()
            .id(SharedString::from(id))
            .map(|d| super::button::reachable(d, t))
            .flex()
            .items_center()
            .gap(px(3.))
            .px(t.space.sm)
            .h(t.size.control - px(4.))
            .rounded(t.radius.button)
            .cursor_pointer()
            .map(crate::ui::button::press)
            .hover(move |s| s.bg(hover))
            .text_size(t.text.caption)
            .font_weight(FontWeight::MEDIUM)
            .text_color(color)
            .child(icon(path, t.size.icon_xs, color))
            .child(label)
    };
    let (state, chat, msg) = (cx.state.clone(), cx.chat, cx.index);
    let el = match call.review {
        Review::Open if !cx.busy => {
            let keep = state.clone();
            div()
                .flex()
                .items_center()
                .gap(px(2.))
                .child(
                    small(
                        format!("keep-{key}"),
                        "Keep",
                        "icons/check.svg",
                        t.colors.text_muted,
                    )
                    .on_click(move |_, _, app| {
                        app.stop_propagation();
                        keep.update(app, |s, cx| s.keep_change(chat, msg, b, cx));
                    }),
                )
                .child(
                    small(
                        format!("revert-{key}"),
                        "Revert…",
                        "icons/rotate-ccw.svg",
                        t.colors.text_muted,
                    )
                    .tooltip(|window, cx| {
                        gpui::component::tooltip::Tooltip::new(
                            "Put the files back as they were before this message",
                        )
                        .build(window, cx)
                    })
                    .on_click(move |_, _, app| {
                        app.stop_propagation();
                        state.update(app, |s, cx| s.ask_revert(chat, msg, cx));
                    }),
                )
                .into_any_element()
        }
        Review::Open => return None,
        Review::Kept => div()
            .text_size(t.text.caption)
            .text_color(t.colors.text_subtle)
            .child("Kept")
            .into_any_element(),
        Review::Reverted => div()
            .flex()
            .items_center()
            .gap(px(2.))
            .child(theme::pill(
                t,
                t.colors.hover,
                t.colors.text_muted,
                "Reverted",
            ))
            .into_any_element(),
    };
    Some(el)
}

/// KodAct's tool I/O row: a small label, then the text in a quiet well.
/// A tool's output row: it writes in a line at a time when it comes, each
/// line fading in (`reveal`); output there when first seen shows at once.
fn io_row_out(key: &str, text: SharedString, lang: &str, running: bool, t: &Theme) -> impl IntoElement {
    let reveal_key = format!("{key}-out");
    let body = text.trim_end();
    let shown = super::reveal::step_lines(&reveal_key, body, running, &t.motion);
    let (styled, vis) = markdown::with_fades(shown.fades, || {
        markdown::code_text(body[..shown.upto].trim_end(), lang, t)
    });
    super::reveal::measured(&reveal_key, vis);
    io_frame("OUT", styled, t)
}

fn io_row(label: &'static str, text: SharedString, lang: &str, t: &Theme) -> impl IntoElement {
    io_frame(label, markdown::code_text(text.trim_end(), lang, t), t)
}

fn io_frame(label: &'static str, body: gpui::StyledText, t: &Theme) -> impl IntoElement {
    div()
        .flex()
        .gap(t.space.md)
        .px(t.space.md)
        .py(t.space.sm)
        .child(
            div()
                .w(px(30.))
                .flex_none()
                .pt(px(2.))
                .text_size(t.text.caption - px(1.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.colors.text_subtle)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .px(t.space.md)
                .py(t.space.sm)
                .rounded(t.radius.button)
                .bg(t.extra.inset)
                .font_family(t.font_mono.clone())
                .text_size(t.text.caption)
                .line_height(relative(1.5))
                .text_color(t.colors.text)
                .child(body),
        )
}

/// What an answered question's call did, from its row: "exit 0",
/// "failed", "+3 −1 lines", or nothing while it runs or when unknown.
fn outcome(info: &PermInfo, blocks: &[Block]) -> Option<String> {
    let Some(Block::Tool(call)) = info.row.and_then(|r| blocks.get(r)) else {
        return None;
    };
    let (add, del) = call.diff.iter().fold((0, 0), |(a, d), l| match l.kind {
        DiffKind::Add => (a + 1, d),
        DiffKind::Del => (a, d + 1),
        _ => (a, d),
    });
    match (call.status, call.kind) {
        (ToolStatus::Running | ToolStatus::Declined, _) => None,
        (ToolStatus::Interrupted, _) => Some("stopped, outcome unknown".into()),
        (ToolStatus::Failed, ToolKind::Bash) => Some("exit 1, failed".into()),
        (ToolStatus::Failed, _) => Some("failed".into()),
        (_, ToolKind::Bash) => Some("exit 0".into()),
        (_, ToolKind::Edit | ToolKind::Write) if add + del > 0 => {
            Some(format!("+{add} −{del} lines"))
        }
        (_, ToolKind::Edit | ToolKind::Write) => Some("edited".into()),
        _ => Some("done".into()),
    }
}

/// Who answered: "by you", "by the rule Bash(npm test:*)", or that the
/// reply was stopped while it waited.
fn decider(info: &PermInfo) -> String {
    match &info.by {
        Decider::Stopped => "the reply was stopped".into(),
        // A long rule (a whole command) is cut: the row stays one line.
        Decider::Rule(r) if r.chars().count() > 48 => {
            format!(
                "by the rule {}…",
                r.chars().take(47).collect::<String>().trim_end()
            )
        }
        Decider::Rule(r) => format!("by the rule {r}"),
        Decider::Mode(m) => format!("by switching to {m}"),
        Decider::You => "by you".into(),
    }
}

/// "Allowed", "Always allowed" or "Denied".
fn verdict_word(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Denied => "Denied",
        Verdict::AllowedAlways => "Always allowed",
        Verdict::AllowedChat => "Allowed for this chat",
        _ => "Allowed",
    }
}

/// The muted line under an answer: who, where, when, and what came of it.
fn answer_meta(verdict: Verdict, info: &PermInfo, blocks: &[Block], cx: &ItemContext) -> String {
    let mut parts = vec![match info.by {
        Decider::Stopped => format!("{}: {}", verdict_word(verdict), decider(info)),
        _ => format!("{} {}", verdict_word(verdict), decider(info)),
    }];
    if let Some((label, _)) = &cx.place {
        parts.push(format!("on {label}"));
    }
    if let Some(at) = info.at {
        parts.push(super::versions::ago(at));
    }
    if verdict != Verdict::Denied {
        parts.extend(outcome(info, blocks));
    }
    parts.join(" · ")
}

/// What the call said it was for ("Clean the build"), from its own row.
fn call_note(info: &PermInfo, blocks: &[Block]) -> Option<SharedString> {
    match blocks.get(info.row?)? {
        Block::Tool(c) => c.note.clone().filter(|n| !n.trim().is_empty()),
        _ => None,
    }
}

/// The call an answer was about, in mono, cut to one line (all of it in
/// the tooltip).
fn subject(text: &SharedString, id: SharedString, t: &Theme) -> AnyElement {
    let full = text.clone();
    let line: String = text.lines().next().unwrap_or_default().to_string();
    div()
        .id(id)
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .font_family(t.font_mono.clone())
        .text_size(t.text.caption)
        .text_color(t.colors.text)
        .child(line)
        .tooltip(move |w, cx| gpui::component::tooltip::Tooltip::new(full.clone()).build(w, cx))
        .into_any_element()
}

/// An answered question as one quiet row: a crisp check/minus mark (no
/// antivirus shield), what it ran on, then who answered and how it went.
#[allow(clippy::too_many_arguments)]
fn answered(
    title: &SharedString,
    detail: &SharedString,
    verdict: Verdict,
    info: &PermInfo,
    blocks: &[Block],
    b: usize,
    cx: &ItemContext,
    t: &Theme,
) -> AnyElement {
    let denied = verdict == Verdict::Denied;
    let tone = if denied {
        t.extra.danger
    } else {
        t.colors.text_muted
    };
    let what = if detail.trim().is_empty() {
        title.clone()
    } else {
        detail.clone()
    };
    // A bare absolute path reads as the card showed it: its last folders.
    let what = if is_bare_path(&what) {
        short_path(&what)
    } else {
        what
    };
    // A plan is named by its heading, in words, not by the call's note.
    let plan_name = (title.as_ref() == crate::backend::PLAN_ASK_TITLE)
        .then(|| match info.row.and_then(|r| blocks.get(r)) {
            Some(Block::Tool(c)) => c
                .diff
                .iter()
                .map(|l| l.text.trim())
                .find(|l| l.starts_with('#'))
                .map(|l| l.trim_start_matches('#').trim().to_string()),
            _ => None,
        })
        .map(|n| n.unwrap_or_else(|| "The plan".into()));
    let subject_row: AnyElement = match plan_name {
        Some(name) => div()
            .min_w_0()
            .truncate()
            .text_size(t.text.body_sm)
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.colors.text_strong)
            .child(name)
            .into_any_element(),
        None => subject(
            &what,
            SharedString::from(format!("perm-what-{}-{}-{b}", cx.chat, cx.index)),
            t,
        ),
    };
    // A step's weight, not a card's: no frame, the answer on the line's
    // right edge, as a step's meta sits.
    div()
        .flex()
        .items_start()
        .gap(t.space.xs + px(2.))
        .px(px(2.))
        .py(px(1.))
        .text_size(t.text.body_sm)
        .text_color(t.colors.text_muted)
        .child(div().flex().items_center().min_h(t.size.quiet_line).child(icon(
            if denied {
                "icons/minus.svg"
            } else {
                "icons/check.svg"
            },
            t.size.icon_sm,
            tone,
        )))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(t.space.sm)
                        .min_w_0()
                        .min_h(t.size.quiet_line)
                        .children(
                            info.kind
                                .map(|k| icon(k.icon(), t.size.icon_xs, t.colors.text_subtle)),
                        )
                        .child(subject_row)
                        .children(call_note(info, blocks).map(|n| {
                            div()
                                .flex_none()
                                .text_size(t.text.caption)
                                .text_color(t.colors.text_muted)
                                .child(n)
                        }))
                        .child(div().flex_1())
                        .child(
                            div()
                                .flex_none()
                                .max_w(relative(0.5))
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(t.text.caption)
                                .text_color(if denied {
                                    t.extra.danger
                                } else {
                                    t.colors.text_subtle
                                })
                                .child(answer_meta(verdict, info, blocks, cx)),
                        ),
                )
                // What you told KodAct to do instead, in your words.
                .children(info.note.as_ref().map(|n| {
                    div()
                        .mt(t.space.xs)
                        .pl(t.space.sm)
                        .border_l_2()
                        .border_color(t.colors.border)
                        .text_size(t.text.body_sm)
                        .text_color(t.colors.text_body)
                        .child(note_body(n, format!("note-{}-{}-{b}", cx.chat, cx.index), cx, t))
                })),
        )
        .into_any_element()
}

/// Answers in a row that say the same, as one row ("Allowed 3 commands")
/// that opens to list them.
fn answer_group(
    run: &[Block],
    blocks: &[Block],
    b: usize,
    cx: &ItemContext,
    t: &Theme,
) -> AnyElement {
    let Some(Block::Permission { verdict, info, .. }) = run.first() else {
        return div().into_any_element();
    };
    let (verdict, open) = (*verdict, info.open);
    let denied = verdict == Verdict::Denied;
    let tone = if denied {
        t.extra.danger
    } else {
        t.colors.text_muted
    };
    let n = run.len();
    let noun = match info.kind {
        Some(ToolKind::Bash) => "commands",
        Some(ToolKind::Edit | ToolKind::Write) => "edits",
        Some(ToolKind::Web | ToolKind::WebSearch) => "web requests",
        Some(ToolKind::Read | ToolKind::Search) => "reads",
        _ => "requests",
    };
    // The newest answer's time stands for the group.
    let last = run.iter().rev().find_map(|blk| match blk {
        Block::Permission { info, .. } => info.at,
        _ => None,
    });
    let first_what = run.iter().find_map(|blk| match blk {
        Block::Permission { title, detail, .. } => Some(if detail.trim().is_empty() {
            title.clone()
        } else {
            detail.clone()
        }),
        _ => None,
    });
    let mut meta = vec![decider(info)];
    if let Some((label, _)) = &cx.place {
        meta.push(format!("on {label}"));
    }
    meta.extend(last.map(super::versions::ago));
    let title_words = format!("{} {n} {noun}", verdict_word(verdict));
    let perm_key = format!("perm-group-{}-{}-{b}", cx.chat, cx.index);
    let perm_hover_key = format!("perm-group-hv-{}-{}-{b}", cx.chat, cx.index);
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
                .child(super::button::animated_disclosure(
                    &format!("perm-chev-{}-{}-{b}", cx.chat, cx.index),
                    open,
                    t.colors.text_muted,
                    t,
                )),
        )
        .child(
            div()
                .size(t.size.step_icon)
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(icon(
                    if denied {
                        "icons/minus.svg"
                    } else {
                        "icons/check.svg"
                    },
                    t.size.step_icon,
                    tone,
                )),
        )
        .child(
            div()
                .flex_none()
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.colors.text)
                .child(title_words.clone()),
        )
        // Closed, it names the first call and counts the rest.
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(t.space.xs)
                .when(!open, |d| {
                    d.children(first_what.clone().map(|w| {
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_family(t.font_mono.clone())
                            .text_size(t.text.caption)
                            .text_color(t.colors.text)
                            .child(w.lines().next().unwrap_or_default().to_string())
                    }))
                    .child(
                        div()
                            .flex_none()
                            .text_size(t.text.caption)
                            .text_color(t.colors.text_muted)
                            .font_features(Theme::tabular_nums())
                            .child(format!("+{}", n - 1)),
                    )
                }),
        )
        .child(super::work_group::hover_meta(
            &perm_hover_key,
            div()
                .flex_none()
                .text_size(t.text.caption)
                .child(meta.join(" · ")),
            t,
        ));
    let (st, chat, msg) = (cx.state.clone(), cx.chat, cx.index);
    let header = super::button::KeyRow::new(
        SharedString::from(perm_key),
        SharedString::from(title_words),
        super::work_group::hover_bg_fill(&perm_hover_key, header_row, t),
    )
    .w_full()
    .expanded(open)
    .on_hover({
        let k = perm_hover_key.clone();
        move |h, window, _| {
            if super::step_state::set_hovered(&k, h) {
                window.refresh();
            }
        }
    })
    .on_activate(move |_, app| st.update(app, |s, cx| s.toggle_block(chat, msg, b, cx)));
    div()
        .flex()
        .flex_col()
        .child(header)
        .children(super::motion::fold(&format!("{perm_hover_key}-fold"), open, t, || {
            Some(
                div()
                    .flex()
                    .flex_col()
                    .gap(t.space.xs)
                    .ml(t.space.md)
                    .pl(t.space.md)
                    .py(px(2.))
                    .border_l_1()
                    .border_color(t.colors.border)
                    .children(run.iter().enumerate().filter_map(|(j, blk)| {
                        let Block::Permission {
                            title,
                            detail,
                            info,
                            ..
                        } = blk
                        else {
                            return None;
                        };
                        let what = if detail.trim().is_empty() {
                            title.clone()
                        } else {
                            detail.clone()
                        };
                        Some(
                            div()
                                .flex()
                                .items_center()
                                .gap(t.space.sm)
                                .min_w_0()
                                .children(
                                    info.kind.map(|k| {
                                        icon(k.icon(), t.size.icon_xs, t.colors.text_muted)
                                    }),
                                )
                                .child(div().flex_1().min_w_0().child(subject(
                                    &what,
                                    SharedString::from(format!(
                                        "perm-item-{}-{}-{b}-{j}",
                                        cx.chat, cx.index
                                    )),
                                    t,
                                )))
                                .children(outcome(info, blocks).filter(|_| !denied).map(|o| {
                                    div()
                                        .flex_none()
                                        .text_size(t.text.caption)
                                        .text_color(t.colors.text_muted)
                                        .child(o)
                                })),
                        )
                    }))
                    .into_any_element(),
            )
        }))
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
/// A permission card, and what it becomes once you answer it: the card
/// folds shut (280ms, move) and fades, and one line arrives in its place
/// ("Allowed once: cargo bench · by you", 200ms, out). Answers a rule or a
/// mode gave never had a card: they keep their quiet row.
#[allow(clippy::too_many_arguments)]
fn permission(
    title: &SharedString,
    detail: &SharedString,
    verdict: Verdict,
    info: &PermInfo,
    blocks: &[Block],
    b: usize,
    cx: &ItemContext,
    t: &Theme,
) -> AnyElement {
    use super::motion::{ease_move, ease_out, played};
    let key = format!("perm-{}-{}-{b}", cx.chat, cx.index);
    let code = match verdict {
        Verdict::Pending => 0,
        Verdict::Allowed => 1,
        Verdict::AllowedAlways => 2,
        Verdict::Denied => 3,
        Verdict::AllowedChat => 5,
        _ => 4,
    };
    let (fold, rise) = (played(t.size.panel_in_ms), played(t.motion_ms));
    let since = super::motion::changed_at(&key, code, fold + rise);
    let yours = info.by == Decider::You
        && info.questions.is_empty()
        && title.as_ref() != crate::backend::PLAN_ASK_TITLE
        && matches!(
            verdict,
            Verdict::Allowed | Verdict::AllowedAlways | Verdict::AllowedChat | Verdict::Denied
        );
    if !yours {
        // A command being edited has its field on the full card.
        let editing = cx.command_field.as_ref().is_some_and(|(blk, _)| *blk == b);
        if verdict == Verdict::Pending && !editing {
            if let Some(line) = docked_line(title, detail, info, blocks, &key, true, t) {
                return line;
            }
        }
        return permission_card(title, detail, verdict, info, blocks, b, true, cx, t);
    }
    let line = answer_line(verdict, info, detail, blocks, since.is_some(), &key, cx, t);
    let Some(at) = since.filter(|_| !super::motion::reduced_motion()) else {
        return line;
    };
    // Both halves run off one clock from the answer, so each ends where it
    // stays: the card at no height, the line in place.
    let total = fold + rise;
    let gone = (at.elapsed().as_millis() as u64).min(total);
    let start = gone as f32 / total as f32;
    let left = (total - gone).max(1);
    let (fold_f, total_f) = (fold as f32, total as f32);
    let height = super::motion::measured(&key).unwrap_or(0.);
    let card = div()
        .overflow_hidden()
        .child(
            docked_line(title, detail, info, blocks, &key, false, t).unwrap_or_else(|| {
                permission_card(title, detail, Verdict::Pending, info, blocks, b, false, cx, t)
            }),
        )
        .with_animation(
            gpui::ElementId::Name(format!("{key}-fold").into()),
            Animation::new(Duration::from_millis(left)),
            move |d, k| {
                let ms = (start + (1. - start) * k) * total_f;
                let f = (ms / fold_f).min(1.);
                d.h(px(height * (1. - ease_move(f))))
                    .opacity(1. - ease_out(ms / 200.))
            },
        );
    let arrive = div()
        .relative()
        .child(line)
        .with_animation(
            gpui::ElementId::Name(format!("{key}-line").into()),
            Animation::new(Duration::from_millis(left)),
            move |d, k| {
                let ms = (start + (1. - start) * k) * total_f;
                let r = ease_out((ms - fold_f) / (total_f - fold_f));
                d.opacity(r).top(px(4. * (1. - r)))
            },
        );
    div().flex().flex_col().child(card).child(arrive).into_any_element()
}

/// Where a plain ask was made, while it waits in the popup over the
/// composer (`perm_panel.rs`): one quiet line, what it asks about and that
/// the answer is below. None for an ask that keeps its full card.
fn docked_line(
    title: &SharedString,
    detail: &SharedString,
    info: &PermInfo,
    blocks: &[Block],
    key: &str,
    measured: bool,
    t: &Theme,
) -> Option<AnyElement> {
    let call = info.row.and_then(|r| match blocks.get(r) {
        Some(Block::Tool(c)) => Some(c),
        _ => None,
    });
    let (kind, target, _) = super::perm_panel::subject(title, detail, info, call)?;
    let what = match kind {
        ToolKind::Read | ToolKind::Edit | ToolKind::Write => short_path(&target).to_string(),
        _ => target.lines().next().unwrap_or_default().to_string(),
    };
    let asks = super::perm_panel::short(kind, title);
    Some(
        div()
            .flex()
            .items_center()
            .gap(t.space.sm)
            .min_h(t.size.quiet_line)
            .text_size(t.text.body_sm)
            .text_color(t.colors.text_muted)
            .when(measured, |d| d.child(super::motion::measure(key.to_string())))
            .child(icon("icons/shield-check.svg", t.size.icon_sm, t.extra.waits))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(t.space.xs)
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(div().flex_none().child(asks))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .font_family(t.font_mono.clone())
                            .text_size(t.text.caption)
                            .text_color(t.colors.text)
                            .child(what),
                    ),
            )
            .child(div().flex_1())
            .child(
                div()
                    .flex_none()
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_subtle)
                    .child("Waiting below"),
            )
            .into_any_element(),
    )
}

/// The line an answered card leaves: a check (an x for Deny), what you
/// said ("Allowed once: cargo bench · by you") and when, on the right.
#[allow(clippy::too_many_arguments)]
fn answer_line(
    verdict: Verdict,
    info: &PermInfo,
    detail: &SharedString,
    blocks: &[Block],
    fresh: bool,
    key: &str,
    cx: &ItemContext,
    t: &Theme,
) -> AnyElement {
    let denied = verdict == Verdict::Denied;
    let word = match verdict {
        Verdict::Denied => "Denied",
        Verdict::AllowedAlways => "Always allowed",
        Verdict::AllowedChat => "Allowed for this chat",
        _ => "Allowed once",
    };
    let call = info.row.and_then(|r| match blocks.get(r) {
        Some(Block::Tool(c)) => Some(c),
        _ => None,
    });
    // What it was, as briefly as it is known: the rule's command
    // (`Bash(cargo bench:*)` is "cargo bench"), a command's first words, a
    // file's name.
    let what: String = info
        .offer
        .as_deref()
        .and_then(|r| r.strip_prefix("Bash(")?.strip_suffix(":*)").map(str::to_string))
        .or_else(|| {
            call.map(|c| match c.kind {
                ToolKind::Bash => c.target.split_whitespace().take(2).collect::<Vec<_>>().join(" "),
                _ => c.target.rsplit(['/', '\\']).next().unwrap_or_default().to_string(),
            })
        })
        // A sub-agent's call has no row here: the ask's own words name it.
        .or_else(|| {
            call.is_none()
                .then(|| detail.lines().next().unwrap_or_default().trim().to_string())
        })
        .filter(|w| !w.is_empty())
        .unwrap_or_else(|| "the request".into());
    let when = info.at.map(|at| {
        chrono::DateTime::<chrono::Local>::from(at)
            .format("%-H:%M")
            .to_string()
    });
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_center()
                .gap(t.space.sm)
                .min_h(t.size.quiet_line)
                .text_size(t.text.body_sm)
                .text_color(t.colors.text_muted)
                // Allowed, the check draws itself in as the line arrives.
                .child(if denied {
                    icon("icons/x.svg", t.size.icon_sm, t.colors.text_muted).into_any_element()
                } else {
                    super::anim_icon::anim_icon(
                        "check",
                        SharedString::from(format!("{key}-check")),
                        t.size.icon_sm,
                        t.colors.text_muted,
                        super::anim_icon::Play::Replay { n: 0, first: fresh },
                    )
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(t.space.xs)
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(format!("{word}:"))
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.colors.text_strong)
                                .truncate()
                                .child(what),
                        )
                        // You changed the command first: what KodAct asked
                        // for is on hover.
                        .children(info.edited.as_ref().map(|was| {
                            let tip = SharedString::from(format!("KodAct asked to run: {was}"));
                            div()
                                .id(SharedString::from(format!("{key}-edited")))
                                .flex_none()
                                .child(
                                    theme::pill(t, t.extra.inset, t.colors.text_muted, "edited")
                                        .text_size(t.text.caption),
                                )
                                .tooltip(move |w, cx| {
                                    gpui::component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
                                })
                        }))
                        .child(format!("· {}", decider(info))),
                )
                .child(div().flex_1())
                .children(when.map(|w| {
                    div()
                        .flex_none()
                        .font_family(t.font_mono.clone())
                        .text_size(t.size.text_tiny)
                        .text_color(t.colors.text_subtle)
                        .child(w)
                })),
        )
        // What you told KodAct to do instead, in your words.
        .children(info.note.as_ref().map(|n| {
            div()
                .ml(t.size.icon_sm + t.space.sm)
                .mb(t.space.xs)
                .pl(t.space.sm)
                .border_l_2()
                .border_color(t.colors.border)
                .text_size(t.text.body_sm)
                .text_color(t.colors.text_body)
                .child(note_body(n, format!("note-{key}"), cx, t))
        }))
        .into_any_element()
}

/// What you said with an answer: a line as it is; several (comments on the
/// change, quoted) as the Markdown they are.
fn note_body(n: &SharedString, key: String, cx: &ItemContext, t: &Theme) -> AnyElement {
    if !n.contains('\n') {
        return div().child(n.clone()).into_any_element();
    }
    markdown::render_as(
        n,
        t,
        &CopyContext {
            state: cx.state.clone(),
            key,
            copied: cx.copied.clone(),
            scale: cx.scale,
            sources: cx.sources.clone(),
            zooms: cx.zooms.clone(),
            streaming: false,
        },
        markdown::Look::Aside,
    )
    .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn permission_card(
    title: &SharedString,
    detail: &SharedString,
    verdict: Verdict,
    info: &PermInfo,
    blocks: &[Block],
    b: usize,
    // Note its height for the fold (off while it is folding).
    measured: bool,
    cx: &ItemContext,
    t: &Theme,
) -> AnyElement {
    let answer = |v: Verdict| {
        let (state, chat, msg) = (cx.state.clone(), cx.chat, cx.index);
        move |_: &gpui::ClickEvent, _: &mut gpui::Window, app: &mut gpui::App| {
            state.update(app, |s, cx| s.answer(chat, msg, b, v, cx))
        }
    };
    if matches!(
        verdict,
        Verdict::Allowed | Verdict::AllowedAlways | Verdict::AllowedChat | Verdict::Denied
    ) {
        return answered(title, detail, verdict, info, blocks, b, cx, t);
    }

    if verdict != Verdict::Pending {
        let (label, bg, fg) = match verdict {
            Verdict::Denied => ("Denied", t.extra.danger_tint, t.extra.danger),
            Verdict::KeepPlanning => ("Keep planning", t.extra.warning_tint, t.extra.warning),
            Verdict::PlanAutoAccept => (
                "Approved · Edit automatically",
                t.extra.success_tint,
                t.extra.success,
            ),
            Verdict::PlanApprove => ("Approved · Manual", t.extra.success_tint, t.extra.success),
            Verdict::AllowedAlways => ("Always allowed", t.extra.success_tint, t.extra.success),
            Verdict::AllowedChat => ("Allowed for this chat", t.extra.success_tint, t.extra.success),
            _ => ("Allowed", t.extra.success_tint, t.extra.success),
        };
        return div()
            .flex()
            .items_center()
            .gap(t.space.sm)
            .text_color(t.colors.text_muted)
            .min_w_0()
            .child(theme::pill(t, bg, fg, label).flex_none())
            .child(div().min_w_0().truncate().child(title.clone()))
            .into_any_element();
    }
    let id = |name: &str| SharedString::from(format!("perm-{name}-{}-{}-{b}", cx.chat, cx.index));
    let is_plan = title.as_ref() == crate::backend::PLAN_ASK_TITLE;
    let is_js = title.as_ref() == crate::backend::JS_ASK_TITLE;
    // The call it asks about: what you allow is shown, not described.
    let call = info.row.and_then(|r| match blocks.get(r) {
        Some(Block::Tool(c)) => Some(c),
        _ => None,
    });
    let diff = call.filter(|c| !c.diff.is_empty());
    let command = call
        .filter(|c| c.kind == ToolKind::Bash)
        .map(|c| c.target.clone());
    // The command can be changed before it runs, while the card waits.
    let editing = cx
        .command_field
        .as_ref()
        .filter(|(blk, _)| *blk == b && verdict == Verdict::Pending)
        .map(|(_, f)| f.clone());
    let editable = command.is_some() && editing.is_none() && verdict == Verdict::Pending && measured;
    use super::button::Button;
    // Comments on the waiting change go with Deny as its reason: it says so.
    let commented = info
        .row
        .map_or(0, |row| cx.comments.iter().filter(|c| c.block == row).count());
    let deny_label: SharedString = match commented {
        0 => "Deny".into(),
        1 => "Deny with 1 comment".into(),
        n => format!("Deny with {n} comments").into(),
    };
    // What it is about, as the header names it: the verb and its icon.
    let verb: SharedString = match (call.map(|c| c.kind), is_plan, is_js) {
        (_, true, _) => "KodAct has a plan".into(),
        (_, _, true) => "KodAct wants to run a script".into(),
        (Some(ToolKind::Edit), ..) => "KodAct wants to edit this file".into(),
        (Some(ToolKind::Write), ..) => "KodAct wants to write this file".into(),
        (Some(ToolKind::Bash), ..) => "KodAct wants to run a command".into(),
        (Some(ToolKind::Web), ..) => "KodAct wants to fetch a page".into(),
        (Some(ToolKind::WebSearch), ..) => "KodAct wants to search the web".into(),
        _ => title.clone(),
    };
    let target = call
        .filter(|c| !is_plan && !is_js && c.kind != ToolKind::Bash && c.kind != ToolKind::Other)
        .map(|c| short_path(&c.target));
    // A change: its size, and whether it makes a new file.
    let counts = diff.map(|c| {
        let (adds, dels) = c.diff.iter().fold((0, 0), |(a, d), l| match l.kind {
            DiffKind::Add => (a + 1, d),
            DiffKind::Del => (a, d + 1),
            DiffKind::Same => (a, d),
        });
        let new_file = c.kind == ToolKind::Write
            && dels == 0
            && c.diff.iter().all(|l| l.kind == DiffKind::Add);
        (adds, dels, new_file)
    });
    let chip = |text: &'static str| {
        div()
            .flex_none()
            .px(t.space.sm)
            .h(px(18.))
            .flex()
            .items_center()
            .rounded(t.radius.pill)
            .border_1()
            .border_color(t.colors.border)
            .text_size(t.text.caption)
            .text_color(t.colors.text_muted)
            .child(text)
    };
    let new_file = counts.is_some_and(|c| c.2);
    // One line says what it asks, the time it has waited at its end; the
    // file itself is named on the change's own tab below, as an editor
    // names it.
    let verb: SharedString = if new_file {
        "KodAct wants to create this file".into()
    } else {
        verb
    };
    let header = super::ask_card::header(
        t,
        super::anim_icon::anim_icon(
            "shield",
            SharedString::from(format!("perm-shield-{}-{}-{b}", cx.chat, cx.index)),
            t.size.icon_sm,
            t.extra.waits,
            super::anim_icon::Play::Replay { n: 0, first: true },
        ),
        verb,
        // A command names no file: its path stays on this line.
        target.clone().filter(|_| diff.is_none()).map(|path| super::ask_card::aside(t, path)),
        info.at.map(|at| {
            super::ask_card::waiting_clock(
                at,
                SharedString::from(format!("perm-clock-{}-{}-{b}", cx.chat, cx.index)),
                t,
            )
        }),
    );
    // The change's tab: the file's icon and path, what it adds and removes.
    let tab = diff.filter(|_| !is_plan).map(|c| {
        let name = c.target.rsplit(['/', '\\']).next().unwrap_or(&c.target).to_string();
        let (glyph, tint) = super::file_icon::for_name(&name, false, t);
        div()
            .flex()
            .items_center()
            .gap(t.space.sm)
            .px(t.space.md)
            .h(t.size.row + px(4.))
            .bg(t.colors.surface)
            .border_b_1()
            .border_color(t.colors.border)
            .child(icon(glyph, t.size.icon_sm, tint))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .font_family(t.font_mono.clone())
                    .text_size(t.text.caption)
                    .text_color(t.colors.text)
                    .child(target.clone().unwrap_or_else(|| short_path(&c.target))),
            )
            .when(new_file, |d| d.child(chip("New file")))
            .children(counts.map(|(a, d, _)| diff_counts(a, d, t)))
            // The whole change, beside the chat, before you answer.
            .children(info.row.map(|row| {
                let (st, chat, msg, path) = (cx.state.clone(), cx.chat, cx.index, c.target.to_string());
                Button::icon(id("open"), "icons/panel-right.svg", "Open the whole change beside the chat")
                    .compact()
                    .on_click(move |_, _, app| {
                        st.update(app, |s, cx| s.open_change(chat, msg, &path, Some(row), cx))
                    })
            }))
    });
    // The code it would run or write: a change folds to its first lines
    // until you open all of it; a command or script shows whole.
    let folded = !info.open;
    let subject: Option<AnyElement> = if is_js {
        let long = detail.lines().count() > 10 || detail.len() > 600;
        Some(
            div()
                .id(id("script"))
                .max_h(px(240.))
                .when(long, super::hold_wheel)
                .bg(t.extra.inset)
                .p(t.space.md)
                .font_family(t.font_mono.clone())
                .text_size(t.text.body_sm)
                .child(super::markdown::code_text(detail, "js", t))
                .cued(Ground::flat(t.extra.inset), t)
                .into_any_element(),
        )
    } else if let (true, Some(c)) = (is_plan, diff) {
        // A plan reads as the reply it is: Markdown, not its source.
        let plan: String = c
            .diff
            .iter()
            .filter(|l| l.kind != DiffKind::Del)
            .map(|l| l.text.as_ref())
            .collect::<Vec<_>>()
            .join("\n");
        Some(
            div()
                .id(id("plan"))
                .max_h(px(360.))
                .when(plan.lines().count() > 14, super::hold_wheel)
                .px(t.space.lg)
                .pt(t.space.md)
                .child(markdown::render(
                    &plan,
                    t,
                    &CopyContext {
                        state: cx.state.clone(),
                        key: format!("plan-{}-{}-{b}", cx.chat, cx.index),
                        copied: cx.copied.clone(),
                        scale: cx.scale,
                        sources: cx.sources.clone(),
                        zooms: cx.zooms.clone(),
                        streaming: false,
                    },
                ))
                .cued(Ground::flat(t.colors.surface), t)
                .into_any_element(),
        )
    } else if let (Some(c), Some(row)) = (diff, info.row) {
        let lang = markdown::lang_of(&c.target);
        let total = c.diff.len();
        // Numbered where the transcript places it; each line open to a
        // comment, as an applied change's are: comments go with Deny as its
        // reason, or with your next message.
        let start = diff_start(c, read_before(blocks, row, &c.target));
        Some(if folded && total > ASK_FOLD {
            div()
                .relative()
                .overflow_hidden()
                .bg(t.extra.inset)
                .child(diff_lines(&c.diff[..ASK_FOLD], start, lang, t))
                // The cut fades into the card, so it reads as more below.
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .h(px(28.))
                        .bg(gpui::linear_gradient(
                            180.,
                            gpui::linear_color_stop(t.colors.surface.opacity(0.), 0.),
                            gpui::linear_color_stop(t.colors.surface, 1.),
                        )),
                )
                .into_any_element()
        } else {
            div()
                .id(id("diff"))
                .max_h(px(560.))
                .when(total > 28, super::hold_wheel)
                .bg(t.extra.inset)
                .child(diff_review(&c.diff, start, lang, row, cx, t))
                .cued(Ground::flat(t.extra.inset), t)
                .into_any_element()
        })
        // Show all / Show fewer: the change eases to its new height.
        .map(|el| {
            super::motion::grow(&format!("ask-diff-{}-{}-{b}", cx.chat, cx.index), folded as u64, el, t)
        })
    } else {
        // A command reads on one line as it would be typed: it scrolls
        // sideways when long, and never wraps.
        command.map(|cmd| match editing.clone() {
            // Being edited: a field in the well, the command as you change it.
            Some(field) => div()
                .px(t.space.md)
                .py(t.space.sm)
                .flex()
                .font_family(t.font_mono.clone())
                .text_size(t.size.text_small)
                .text_color(t.colors.text_strong)
                .child(div().flex_none().text_color(t.colors.text_subtle).child("$ "))
                .child(
                    // The least inner padding, so the field's text sits
                    // where the command's did.
                    div().flex_1().min_w_0().child(
                        gpui::component::Sizable::with_size(
                            gpui::component::input::Textarea::new(&field),
                            gpui::component::Size::XSmall,
                        )
                        .appearance(false)
                        .font_family(t.font_mono.clone())
                        .text_size(t.size.text_small)
                        .text_color(t.colors.text_strong),
                    ),
                )
                .into_any_element(),
            None => div()
                .relative()
                .child(div()
                .id(id("command"))
                .overflow_x_scroll()
                .bg(t.extra.inset)
                .px(t.space.md)
                .py(t.space.sm)
                .flex()
                .flex_col()
                .font_family(t.font_mono.clone())
                .text_size(t.size.text_small)
                .text_color(t.colors.text_strong)
                .whitespace_nowrap()
                .children(cmd.lines().enumerate().map(|(i, l)| {
                    div()
                        .flex()
                        .flex_none()
                        .child(
                            div()
                                .flex_none()
                                .text_color(t.colors.text_subtle)
                                .child(if i == 0 { "$ " } else { "  " }),
                        )
                        .child(l.to_string())
                }))
                // Room for the Edit button in the corner.
                .when(editable, |d| d.pr(px(36.))))
                .when(editable, |d| {
                    let st = cx.state.clone();
                    d.child(
                        div().absolute().top(px(4.)).right(px(4.)).child(
                            Button::icon(id("edit"), "icons/pencil.svg", "Edit the command before allowing it")
                                .compact()
                                .on_click(move |_, _, app| st.update(app, |s, cx| s.edit_command(cx))),
                        ),
                    )
                })
                .into_any_element(),
        })
    };
    // The command or change sits in a sunk well inside the card.
    let subject = subject.map(|body| super::ask_card::well(t, tab.map(|d| d.into_any_element()), body, editing.is_some()));
    // The ask in words, as the loudest line on the card: what the call says
    // it is for (its description), when that is not the command itself.
    let shown = call.map(|c| c.target.as_ref());
    // Only the call's own words: the CLI's reason stays the quiet line below.
    let ask = call
        .and_then(|c| c.note.clone())
        .filter(|q| !is_js && !is_plan && Some(q.as_ref()) != shown && !q.trim().is_empty())
        .map(|q| {
            let q = q.trim().to_string();
            div()
                .px(t.space.lg)
                .pt(t.space.xs)
                .pb(t.space.sm)
                .text_size(t.size.chat_text)
                .line_height(px(22.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.colors.text_strong)
                .child(q)
        });
    // Facts the app can tell for certain, never guessed: where it runs and
    // in which folder.
    let fact = |path: &'static str, text: String| {
        div()
            .flex()
            .items_center()
            .min_w_0()
            .max_w_full()
            .gap(t.space.xs + px(2.))
            .child(icon(path, t.size.icon_xs, t.colors.text_subtle))
            // A long folder is cut from its start: its end names it.
            .child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis_start().child(text))
    };
    let facts = (!is_plan && !is_js && call.is_some()).then(|| {
        let host = match &cx.place {
            Some((label, glyph)) => fact(glyph, format!("Runs on {label}")),
            None => fact("icons/laptop.svg", "Runs on this computer".into()),
        };
        div()
            .flex()
            .flex_wrap()
            .gap_x(t.space.md)
            .gap_y(t.space.xs)
            .px(t.space.lg)
            .pt(t.space.sm)
            .text_size(t.size.text_small)
            .text_color(t.colors.text_muted)
            .child(host)
            .children(cx.root.as_ref().map(|r| {
                // The folder's end on the card, the whole path on hover,
                // copied on a click (as a step's file name is).
                let full = r.to_string();
                let tip = SharedString::from(format!("{full}\nClick to copy the path"));
                let st = cx.state.clone();
                fact("icons/folder.svg", format!("In {}", short_path(r)))
                    .id("perm-root")
                    .map(|d| super::button::reachable(d, t))
                    .cursor_pointer()
                    .hover(|d| d.text_color(t.colors.text_strong))
                    .tooltip(move |w, cx| {
                        gpui::component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
                    })
                    .on_click(move |_, _, app| {
                        app.write_to_clipboard(gpui::ClipboardItem::new_string(full.clone()));
                        st.update(app, |s, cx| s.show_toast("Path copied", cx));
                    })
            }))
    });
    let more = diff
        .filter(|_| !is_plan)
        .map(|c| c.diff.len())
        .filter(|n| *n > ASK_FOLD)
        .map(|n| {
            div()
                .id(id("more"))
                .map(|d| super::button::reachable(d, t))
                .w_full()
                .px(t.space.lg)
                .pt(t.space.sm)
                .text_size(t.text.caption)
                .text_color(t.colors.primary)
                .cursor_pointer()
                .map(crate::ui::button::press)
                .hover(|d| d.underline())
                .child(if folded {
                    format!("Show all {n} lines")
                } else {
                    "Show fewer lines".to_string()
                })
                .on_click(toggle(cx, b))
        });
    // "Always allow" and the rule it adds, in mono: `cargo bench *`.
    let (always, always_rule) = match info.offer.as_deref() {
        Some(rule) => {
            let (tool, content) = rule.split_once('(').unwrap_or((rule, ""));
            let content = content.trim_end_matches(')');
            match (tool, content.strip_suffix(":*")) {
                ("Bash", Some(c)) => ("Always allow".to_string(), Some(format!("{c} *"))),
                _ => (crate::state::always_label(Some(rule)), None),
            }
        }
        None => (crate::state::always_label(None), None),
    };
    // For this chat: the same rule, kept with the chat only.
    let chat_tip = match &info.offer {
        Some(rule) => format!("Adds the rule {rule} until this chat ends, even if KodAct restarts."),
        None => "KodAct won't ask again for this in this chat.".to_string(),
    };
    let always_tip = match (&info.offer, info.scope) {
        (Some(rule), Some(scope)) => format!("Adds the rule {rule}, {scope}."),
        (Some(rule), None) => format!("Adds the rule {rule}."),
        _ => "KodAct won't ask again for this.".to_string(),
    };
    // Said in words when nothing above shows it.
    // The why: what the ask says beyond the call itself.
    let shown_target = call.map(|c| c.target.as_ref());
    let words = (!detail.is_empty() && !is_js && !is_plan && shown_target != Some(detail.as_ref()))
        .then(|| {
            div()
                .text_size(t.text.body_sm)
                .text_color(t.colors.text_muted)
                .child(detail.clone())
        });
    let words = words.or_else(|| {
        (is_plan && !detail.is_empty()).then(|| {
            div()
                .text_size(t.text.body_sm)
                .text_color(t.colors.text_muted)
                .child(detail.clone())
        })
    });
    let long_script = is_js && (detail.lines().count() > 10 || detail.len() > 600);
    let footer = (words.is_some() || long_script).then(|| div()
        .flex()
        .flex_col()
        .gap(t.space.md)
        .px(t.space.lg)
        .pt(t.space.md)
        .child(div().flex().flex_col().gap(px(3.)).children(words))
        // A long script scrolls: say so, so its end isn't missed.
        .when(
            long_script,
            |d| {
                d.child(
                    div()
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_muted)
                        .child(format!(
                            "{} lines, {} characters: scroll the script to read all of it.",
                            detail.lines().count(),
                            detail.chars().count()
                        )),
                )
            },
        ));
    // The answers on a tray of their own along the card's foot (Signal).
    let tray = super::ask_card::tray(t)
        // A plan: start on it (edits automatically, or each one asked), or
        // keep planning; as KodAct for VS Code has it.
        .when(is_plan, |d| {
            d.child(
                Button::accent(id("plan-auto"), "Yes, edit automatically")
                    .on_click(answer(Verdict::PlanAutoAccept)),
            )
            .child(
                Button::ghost(id("plan-manual"), "Yes, ask before edits")
                    .on_click(answer(Verdict::PlanApprove)),
            )
            .child(div().flex_1())
            .child(
                Button::ghost(id("keep"), "No, keep planning")
                    .on_click(answer(Verdict::KeepPlanning)),
            )
        })
        // The command being edited: allow your version, or put it back.
        .when_some(editing.clone().filter(|_| !is_plan), |d, field| {
            let (st, back) = (cx.state.clone(), cx.state.clone());
            d.child(
                Button::accent(id("allow-edited"), "Allow edited")
                    .hint(super::shortcut("Enter"))
                    .on_click(move |_, _, app| {
                        let text = field.read(app).value().to_string();
                        st.update(app, |s, cx| s.allow_edited(text, cx))
                    }),
            )
            .child(
                Button::ghost(id("cancel-edit"), "Cancel")
                    .hint("Esc")
                    .on_click(move |_, _, app| back.update(app, |s, cx| s.cancel_command_edit(cx))),
            )
            .child(div().flex_1())
            .child(
                Button::ghost(id("deny"), deny_label.clone())
                    .on_click(answer(Verdict::Denied)),
            )
        })
        // A tool: allow it this once (the one filled action), for the rest
        // of this chat, or always; or deny it.
        .when(!is_plan && editing.is_none(), |d| {
            // The allows wrap as a group when the column is narrow; Deny
            // keeps its place at the end of the first line.
            d.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(t.space.sm)
            .child(
                Button::accent(id("allow"), "Allow once")
                    .hint(ASK_KEYS.0)
                    .on_click(answer(Verdict::Allowed)),
            )
            .when(!info.every_time, |d| {
                d.child(
                    Button::ghost(id("chat"), "Allow for this chat")
                        .hint(ASK_CHAT_KEY)
                        .describe(chat_tip.clone())
                        .tooltip(true)
                        .on_click(answer(Verdict::AllowedChat)),
                )
                .child(
                    Button::ghost(id("always"), always)
                        .note(always_rule.unwrap_or_default())
                        .hint(ASK_KEYS.1)
                        .describe(always_tip)
                        .tooltip(true)
                        .on_click(answer(Verdict::AllowedAlways)),
                )
            }))
            .child(
                Button::ghost(id("deny"), deny_label.clone())
                    .hint(ASK_KEYS.2)
                    .on_click(answer(Verdict::Denied)),
            )
        });
    let key = format!("perm-{}-{}-{b}", cx.chat, cx.index);
    let parts = [Some(header.into_any_element())]
        .into_iter()
        .chain([
            ask.map(|d| d.into_any_element()),
            subject,
            more.map(|d| d.into_any_element()),
            facts.map(|d| d.into_any_element()),
            footer.map(|d| d.into_any_element()),
        ])
        .flatten();
    super::ask_card::frame(t, &key, measured, parts, tray)
}

/// A path as the card's header shows it: its last three parts (the file
/// and the folders that place it), the rest as "…/".
fn short_path(path: &str) -> SharedString {
    super::paths::tail(path, 3).into()
}

/// One absolute path and nothing else ("/home/me/proj/notes.txt",
/// "C:\\work\\a.rs"): a command or a sentence is left as written.
fn is_bare_path(s: &str) -> bool {
    let s = s.trim();
    let rooted = s.starts_with('/') || s.as_bytes().get(1) == Some(&b':');
    rooted && !s.contains(char::is_whitespace) && s.contains(['/', '\\'])
}

/// A waiting change shows this many lines until you open all of it: most
/// changes whole, so you see what you allow.
const ASK_FOLD: usize = DIFF_FOLD;
/// The keys that answer a waiting tool while you are not typing: allow
/// once, always allow, deny (bound in `main.rs`). From an empty composer
/// Enter, Shift Enter and Esc answer too.
pub const ASK_KEYS: (&str, &str, &str) = ("Y", "A", "N");
/// Allow the waiting tool for the rest of this chat.
pub const ASK_CHAT_KEY: &str = "C";
/// Edit the waiting command before allowing it.
pub const ASK_EDIT_KEY: &str = "E";

/// A call's time as its row shows it: "0.4s", "19s", "1m 02s".
fn took_words(d: std::time::Duration) -> String {
    let ms = d.as_millis();
    if ms < 10_000 {
        format!("{:.1}s", ms as f64 / 1000.)
    } else if ms < 60_000 {
        format!("{}s", ms / 1000)
    } else {
        format!("{}m {:02}s", ms / 60_000, (ms / 1000) % 60)
    }
}

/// "3 passed" from a test runner's summary ("test result: ok. 3 passed; …").
fn test_passed(out: &str) -> Option<String> {
    let line = out.lines().rev().find(|l| l.contains("test result:"))?;
    let n = line
        .split(|c: char| c == '.' || c == ';')
        .map(str::trim)
        .find_map(|p| p.strip_suffix(" passed"))?;
    Some(format!("{n} passed"))
}

#[cfg(test)]
mod tests {
    fn rows(spec: &[(char, &str)]) -> Vec<crate::state::DiffLine> {
        spec.iter()
            .map(|(k, t)| crate::state::DiffLine {
                kind: match k {
                    '+' => super::DiffKind::Add,
                    '-' => super::DiffKind::Del,
                    _ => super::DiffKind::Same,
                },
                text: (*t).into(),
            })
            .collect()
    }

    #[test]
    fn a_changes_rows_are_numbered_old_and_new_and_rewrites_marked() {
        let diff = rows(&[
            ('+', "pub fn greeting() {}"),
            ('+', ""),
            (' ', "fn main() {"),
            ('-', "    println!(\"Hello, world\");"),
            ('+', "    println!(\"{}\", greeting());"),
            (' ', "}"),
        ]);
        let m = super::row_meta(&diff, Some(10));
        let nums: Vec<_> = m.iter().map(|r| (r.old, r.new)).collect();
        assert_eq!(
            nums,
            vec![
                (None, Some(10)),
                (None, Some(11)),
                (Some(10), Some(12)),
                (Some(11), None),
                (None, Some(13)),
                (Some(12), Some(14)),
            ]
        );
        // The rewritten println: its words marked on both sides, nothing
        // else.
        assert!(!m[3].marks.is_empty() && !m[4].marks.is_empty());
        assert!(m.iter().enumerate().all(|(i, r)| r.marks.is_empty() || i == 3 || i == 4));
        // Its place unknown: no numbers, still the marks.
        let bare = super::row_meta(&diff, None);
        assert!(bare.iter().all(|r| r.old.is_none() && r.new.is_none()));
        assert_eq!(bare[3].marks, m[3].marks);
    }

    #[test]
    fn a_waiting_edit_is_placed_by_the_read_before_it() {
        let mut call = crate::backend::tool_call(
            "Edit",
            &serde_json::json!({
                "file_path": "/p/src/main.rs",
                "old_string": "fn main() {\n    println!(\"Hello, world\");\n}",
                "new_string": "fn main() {\n    println!(\"{}\", greeting());\n}",
            }),
        );
        // Kept context rows now, not removed and added again.
        assert_eq!(call.diff.iter().filter(|l| l.kind == super::DiffKind::Same).count(), 2);
        let read = "     1\tuse std::io;\n     2\t\n     3\tfn main() {\n     4\t    println!(\"Hello, world\");\n     5\t}";
        assert_eq!(super::diff_start(&call, Some(read)), Some(3));
        // Nothing numbers it: never guessed.
        assert_eq!(super::diff_start(&call, None), None);
        // A whole file written starts at its first line.
        call.kind = super::ToolKind::Write;
        assert_eq!(super::diff_start(&call, None), Some(1));
    }

    #[test]
    fn the_quote_action_says_what_it_does() {
        // A quote mark alone read as "format as a quote"; the reply arrow and
        // its tip say the message goes into your next one.
        assert_eq!(super::QUOTE_ICON, "icons/reply.svg");
        assert!(super::QUOTE_TIP.starts_with("Quote"));
        let used = include_str!("message.rs").matches("QUOTE_ICON").count();
        assert!(used >= 3, "both quote buttons share one icon");
        assert!(!include_str!("message.rs").contains(concat!("text-", "quote.svg")));
    }

    #[test]
    fn a_screen_reader_hears_plain_words() {
        assert_eq!(
            super::plain("## Plan\n\nRun **`cargo test`**, then\nship.\n\n- one\n- two"),
            "Plan\nRun cargo test, then ship.\none\ntwo"
        );
        let said = super::spoken(&crate::state::Message::Notice {
            text: "Stopped *here*".into(),
            error: false,
        });
        assert_eq!(said.as_deref(), Some("Stopped here"));
    }

    #[test]
    fn a_calls_time_reads_as_the_rail_shows_it() {
        use std::time::Duration;
        assert_eq!(super::took_words(Duration::from_millis(400)), "0.4s");
        assert_eq!(super::took_words(Duration::from_secs(19)), "19s");
        assert_eq!(super::took_words(Duration::from_secs(62)), "1m 02s");
    }

    #[test]
    fn a_test_run_says_what_passed() {
        let out = "running 3 tests\ntest a ... ok\n\ntest result: ok. 3 passed; 0 failed; finished in 1.92s";
        assert_eq!(super::test_passed(out).as_deref(), Some("3 passed"));
        assert_eq!(super::test_passed("Compiling kodact"), None);
    }

    #[test]
    fn a_change_starts_where_the_result_snippet_numbers_it() {
        use crate::state::{DiffKind, DiffLine};
        let row = |kind, text: &str| DiffLine { kind, text: text.into() };
        let diff = vec![
            row(DiffKind::Del, "old();"),
            row(DiffKind::Add, "    new();"),
        ];
        let out = "The file a.rs has been updated. Here's the result of running `cat -n` on a snippet of the edited file:\n   212\tfn f() {\n   213\t    new();\n   214\t}";
        assert_eq!(super::first_changed_line(&diff, out, None), Some(213));
        let arrows = "   40→a\n   41→    new();";
        assert_eq!(super::first_changed_line(&diff, arrows, None), Some(41));
        // No snippet, or a row that isn't in it: nothing is guessed.
        assert_eq!(super::first_changed_line(&diff, "ok", None), None);
        assert_eq!(super::first_changed_line(&diff, "  7\tother", None), None);
        assert_eq!(super::first_changed_line(&[], out, None), None);
    }

    #[test]
    fn a_change_starts_where_the_read_before_it_numbered_it() {
        use crate::state::{DiffKind, DiffLine};
        let row = |kind, text: &str| DiffLine { kind, text: text.into() };
        // As KodAct CLI answers: the Read numbers the file, the Edit's own
        // result says only that the file was updated.
        let read = "1\tfn greeting() -> &'static str {\n2\t    \"Hello\"\n3\t}\n4\t\n5\tfn main() {\n6\t    println!(\"Hello, world\");\n7\t}\n8\t";
        let result = "The file main.rs has been updated successfully.";
        let diff = vec![
            row(DiffKind::Del, "    println!(\"Hello, world\");"),
            row(DiffKind::Add, "    println!(\"{}\", greeting());"),
        ];
        assert_eq!(super::first_changed_line(&diff, result, Some(read)), Some(6));
        // Rows added above the first kept one: the hunk starts at that
        // kept row in the file as it was.
        let above = vec![
            row(DiffKind::Add, "// new"),
            row(DiffKind::Same, "fn main() {"),
        ];
        assert_eq!(super::first_changed_line(&above, result, Some(read)), Some(5));
        // A file the Read never showed: nothing is guessed.
        assert_eq!(super::first_changed_line(&diff, result, None), None);
        let gone = vec![row(DiffKind::Del, "not in the file")];
        assert_eq!(super::first_changed_line(&gone, result, Some(read)), None);
    }


    #[test]
    fn paths_read_relative_to_the_chat_folder() {
        use super::display_path;
        let home = Some("C:/Users/amis");
        let ws = Some("C:\\Users\\amis\\AppData\\Roaming\\forge\\workspace");
        // A plain chat's file, as Windows and as Git Bash write it.
        let win = "C:\\Users\\amis\\AppData\\Roaming\\forge\\workspace\\chats\\11b1\\pages\\slide\\Slide1.PNG";
        assert_eq!(display_path(win, ws, home), "pages/slide/Slide1.PNG");
        let bash = "/c/Users/amis/AppData/Roaming/forge/workspace/chats/11b1/deck.pptx";
        assert_eq!(display_path(bash, ws, home), "deck.pptx");
        // A project's file; one under home but outside the project; elsewhere.
        assert_eq!(
            display_path(
                "/home/a/proj/src/x.rs",
                Some("/home/a/proj"),
                Some("/home/a")
            ),
            "src/x.rs"
        );
        assert_eq!(
            display_path("/home/a/notes/y.md", Some("/home/a/proj"), Some("/home/a")),
            "~/notes/y.md"
        );
        assert_eq!(
            display_path("/etc/hosts", Some("/home/a/proj"), Some("/home/a")),
            "/etc/hosts"
        );
        // A folder that merely starts with the same letters is not inside.
        assert_eq!(
            display_path("/home/a/project2/z", Some("/home/a/proj"), None),
            "/home/a/project2/z"
        );
    }

    use super::{denied_call, same_answers};
    use crate::state::{Block, PermInfo, Verdict};

    fn ask(title: &str, verdict: Verdict) -> Block {
        Block::Permission {
            title: title.to_string().into(),
            detail: "".into(),
            verdict,
            info: PermInfo::default(),
        }
    }

    #[test]
    fn only_a_bare_path_is_shortened() {
        assert!(super::is_bare_path("/tmp/x/proj/notes.txt"));
        assert!(super::is_bare_path("C:\\work\\proj\\a.rs"));
        assert!(!super::is_bare_path("rm junk.txt"));
        assert!(!super::is_bare_path("Delete /tmp/junk.txt"));
    }

    #[test]
    fn identical_answers_group_and_others_stand_alone() {
        let blocks = [
            ask("Run a command", Verdict::Denied),
            ask("Run a command", Verdict::Allowed),
            ask("Run a command", Verdict::Allowed),
            ask("Run a command", Verdict::Allowed),
            ask("Edit a file", Verdict::AllowedAlways),
            Block::Text("done".into()),
            ask("Run a command", Verdict::Pending),
        ];
        assert_eq!(same_answers(&blocks, 0), 1);
        assert_eq!(same_answers(&blocks, 1), 3);
        assert_eq!(same_answers(&blocks, 2), 2);
        assert_eq!(same_answers(&blocks, 4), 1);
        // Text and unanswered questions are not answers.
        assert_eq!(same_answers(&blocks, 5), 0);
        assert_eq!(same_answers(&blocks, 6), 0);
    }

    #[test]
    fn the_footer_says_how_long_and_how_much() {
        use crate::context::Usage;
        assert_eq!(super::took(4.83, None), "Took 4.8s");
        let u = Usage {
            output: 1_250,
            ..Default::default()
        };
        assert_eq!(super::took(75., Some(&u)), "Took 1m 15s · 1.2K-token reply");
        let u = Usage {
            output: 40,
            estimated: true,
            ..Default::default()
        };
        assert_eq!(super::took(2., Some(&u)), "Took 2.0s · ~40-token reply");
    }

    #[test]
    fn the_readout_shows_time_tokens_and_speed() {
        use crate::context::Usage;
        let vals = |p: Vec<(&str, String, &str)>| -> Vec<String> {
            p.into_iter().map(|(_, v, u)| format!("{v} {u}").trim().to_string()).collect()
        };
        assert_eq!(vals(super::telemetry(4.83, None)), ["4.8s"]);
        let u = Usage { output: 140, ..Default::default() };
        assert_eq!(vals(super::telemetry(9.4, Some(&u))), ["9.4s", "140 tokens", "15 tok/s"]);
        // An estimate gives no speed: it would only be a guess of a guess.
        let u = Usage { output: 40, estimated: true, ..Default::default() };
        assert_eq!(vals(super::telemetry(75., Some(&u))), ["1m 15s", "~40 tokens"]);
    }

    #[test]
    fn an_allowed_call_shows_once_with_its_answer() {
        let call = Block::Tool(crate::backend::tool_call(
            "Edit",
            &serde_json::json!({ "file_path": "src/main.rs" }),
        ));
        // A rule's answer never had a card: it rides on the call's row.
        let mut ok = ask("Edit a file", Verdict::AllowedAlways);
        if let Block::Permission { info, .. } = &mut ok {
            info.row = Some(0);
            info.by = crate::state::Decider::Rule("Edit".into());
        }
        let blocks = [call.clone(), ok, ask("Edit a file", Verdict::Allowed)];
        assert_eq!(super::answer_for(&blocks, 0), Some(1));
        assert!(super::folded_answer(&blocks, 1));
        // An answer with no row of its own stands alone.
        assert!(!super::folded_answer(&blocks, 2));
        // Yours stands where its card was, as one line.
        let mut mine = ask("Edit a file", Verdict::Allowed);
        if let Block::Permission { info, .. } = &mut mine {
            info.row = Some(0);
        }
        let blocks = [call, mine];
        assert_eq!(super::answer_for(&blocks, 0), None);
        assert!(!super::folded_answer(&blocks, 1));
    }

    #[test]
    fn a_denied_call_shows_only_its_denial() {
        let call = Block::Tool(crate::backend::tool_call(
            "Bash",
            &serde_json::json!({ "command": "rm -rf target" }),
        ));
        let mut denied = ask("Run a command", Verdict::Denied);
        if let Block::Permission { info, .. } = &mut denied {
            info.row = Some(0);
        }
        let blocks = [call.clone(), denied, call];
        assert!(denied_call(&blocks, 0));
        assert!(!denied_call(&blocks, 1));
        assert!(!denied_call(&blocks, 2));
    }

    #[test]
    fn a_steps_picture_opens_as_a_picture_file() {
        let pic = |name: &str| crate::state::ToolImage {
            name: name.into(),
            path: Some("/tmp/shot".into()),
            image: std::sync::Arc::new(gpui::Image::from_bytes(
                gpui::ImageFormat::Png,
                vec![1, 2, 3],
            )),
        };
        let f = crate::state::picture_file(&pic("slide-3.png"));
        assert_eq!(f.name.as_ref(), "slide-3.png");
        assert_eq!(f.bytes.as_deref(), Some(&[1u8, 2, 3][..]));
        assert!(f.is_image());
        // A name the tool gave without an extension takes the picture's own.
        let g = crate::state::picture_file(&pic("Screenshot"));
        assert_eq!(g.name.as_ref(), "Screenshot.png");
        assert!(g.is_image());
        assert_eq!(crate::state::picture_file(&pic(" ")).name.as_ref(), "picture.png");
    }

    #[test]
    fn tool_outcome_reports_concise_counts_and_failures() {
        let mut read = crate::backend::tool_call(
            "Read",
            &serde_json::json!({ "file_path": "/repo/src/app.ts" }),
        );
        read.status = crate::state::ToolStatus::Done;
        read.output = "line 1\nline 2\nline 3".into();
        assert_eq!(super::tool_outcome(&read).as_deref(), Some("3 lines"));
        // The line names the file alone; the whole path is on hover.
        assert_eq!(super::target_label(&read).as_ref(), "app.ts");

        let mut bash_fail =
            crate::backend::tool_call("Bash", &serde_json::json!({ "command": "npm test" }));
        bash_fail.status = crate::state::ToolStatus::Failed;
        assert_eq!(super::tool_outcome(&bash_fail).as_deref(), Some("failed"));
    }

    /// A failure a later step recovered from folds (the PATH dump of a tool
    /// looked for and not found); the last failure of a reply stays open.
    #[test]
    fn a_recovered_failure_folds() {
        use crate::state::{Block, ToolStatus};
        let step = |status| {
            let mut c = crate::backend::tool_call("Bash", &serde_json::json!({ "command": "which soffice" }));
            c.status = status;
            Block::Tool(c)
        };
        let blocks = vec![step(ToolStatus::Failed), step(ToolStatus::Done), step(ToolStatus::Failed)];
        assert!(super::recovered(&blocks, 0), "a later step succeeded");
        assert!(!super::recovered(&blocks, 2), "nothing after it: still a problem");
    }
}
