//! A tool's permission as a popup over the composer: while the chat you're
//! looking at waits on a plain ask (a web search, a page, a command, a
//! file read), it floats just above where you write, with what it asks in
//! one line, the thing asked about in a small well, and the answers in one
//! row. Several waiting show one at a time, "1 of 4", the oldest first.
//! The chat keeps one quiet line where each was asked (`message.rs`).
//! A change to review, a plan, a script or a command being edited keeps
//! its full card in the chat, where there is room to read it.

use gpui::{
    div, prelude::*, px, Animation, AnimationExt as _, AnyElement, Entity, FontWeight, SharedString,
};

use super::button::Button;
use super::icon;
use crate::state::{AppState, Block, Message, PermInfo, ToolCall, ToolKind, Verdict};
use crate::theme::Theme;

/// An ask the popup takes, rather than a card in the chat: a tool's
/// permission with nothing to read at length. Its kind, what it acts on
/// and what it says it is for; None for an ask that keeps its full card.
/// A sub-agent's call has no row of its own in the reply: the ask's own
/// words say what it acts on.
pub fn subject(
    title: &str,
    detail: &str,
    info: &PermInfo,
    call: Option<&ToolCall>,
) -> Option<(ToolKind, String, Option<SharedString>)> {
    if !info.questions.is_empty()
        || title == crate::backend::PLAN_ASK_TITLE
        || title == crate::backend::JS_ASK_TITLE
    {
        return None;
    }
    match call {
        Some(c) if c.diff.is_empty() => Some((c.kind, c.target.to_string(), c.note.clone())),
        Some(_) => None,
        None => match info.kind? {
            // A change with no row to show it keeps its card.
            ToolKind::Edit | ToolKind::Write => None,
            kind => Some((kind, detail.to_string(), None)),
        },
    }
}

/// The ask the popup shows, and how many wait with it.
pub struct Waiting {
    pub chat: usize,
    pub msg: usize,
    pub block: usize,
    pub title: SharedString,
    pub info: PermInfo,
    pub kind: ToolKind,
    pub target: String,
    pub note: Option<SharedString>,
    /// Its place among the asks waiting in the chat (from 1), and how many.
    pub nth: usize,
    pub of: usize,
    /// Every ask waiting in the chat, oldest first, as (message, block):
    /// "Allow all" answers them in one go.
    pub all: Vec<(usize, usize)>,
}

fn row_call(blocks: &[Block], info: &PermInfo) -> Option<ToolCall> {
    info.row.and_then(|r| match blocks.get(r) {
        Some(Block::Tool(c)) => Some(c.clone()),
        _ => None,
    })
}

/// Every popup ask waiting in `chat`, oldest first, as (message, block).
pub fn queue(s: &AppState, chat: usize) -> Vec<(usize, usize)> {
    let Some(c) = s.chats.iter().find(|c| c.id == chat) else {
        return vec![];
    };
    let mut out = vec![];
    for (m, msg) in c.messages.iter().enumerate() {
        let Message::Assistant { blocks } = msg else {
            continue;
        };
        for (b, block) in blocks.iter().enumerate() {
            let Block::Permission {
                title,
                detail,
                verdict: Verdict::Pending,
                info,
            } = block
            else {
                continue;
            };
            if subject(title, detail, info, row_call(blocks, info).as_ref()).is_some() {
                out.push((m, b));
            }
        }
    }
    out
}

/// The ask the popup shows in the chat you're looking at: the one the keys
/// answer when it is a popup ask, else the oldest. None while a command is
/// being edited (its card in the chat has the field).
pub fn waiting(s: &AppState) -> Option<Waiting> {
    let chat = s.current?;
    if s.command_draft.is_some() {
        return None;
    }
    let all = queue(s, chat);
    let keyed = s.waiting_tool().map(|(_, m, b, _)| (m, b));
    let nth = keyed
        .and_then(|k| all.iter().position(|x| *x == k))
        .unwrap_or(0);
    let (msg, block) = *all.get(nth)?;
    let c = s.chats.iter().find(|c| c.id == chat)?;
    let Some(Message::Assistant { blocks }) = c.messages.get(msg) else {
        return None;
    };
    let Some(Block::Permission {
        title,
        detail,
        info,
        ..
    }) = blocks.get(block)
    else {
        return None;
    };
    let (kind, target, note) = subject(title, detail, info, row_call(blocks, info).as_ref())?;
    Some(Waiting {
        chat,
        msg,
        block,
        title: title.clone(),
        info: info.clone(),
        kind,
        target,
        note,
        nth: nth + 1,
        of: all.len(),
        all,
    })
}

/// What the popup asks, in words.
pub fn verb(kind: ToolKind, title: &str) -> String {
    match kind {
        ToolKind::Bash => "Allow KodAct to run a command?".into(),
        ToolKind::Web => "Allow KodAct to open a page?".into(),
        ToolKind::WebSearch => "Allow KodAct to search the web?".into(),
        ToolKind::Read => "Allow KodAct to read a file?".into(),
        ToolKind::Search => "Allow KodAct to search files?".into(),
        ToolKind::Edit => "Allow KodAct to edit a file?".into(),
        ToolKind::Write => "Allow KodAct to write a file?".into(),
        ToolKind::Other if !title.is_empty() => title.to_string(),
        ToolKind::Other => "Allow KodAct to use a tool?".into(),
    }
}

/// What it asks for, as the quiet line in the chat names it.
pub fn short(kind: ToolKind, title: &str) -> String {
    match kind {
        ToolKind::Bash => "Run".into(),
        ToolKind::Web => "Open page".into(),
        ToolKind::WebSearch => "Search the web".into(),
        ToolKind::Read => "Read".into(),
        ToolKind::Search => "Search files".into(),
        ToolKind::Edit => "Edit".into(),
        ToolKind::Write => "Write".into(),
        ToolKind::Other if !title.is_empty() => title.to_string(),
        ToolKind::Other => "Use a tool".into(),
    }
}

/// The popup, while an ask waits.
pub fn render(t: &Theme, state: &Entity<AppState>, cx: &gpui::App) -> Option<AnyElement> {
    let s = state.read(cx);
    let w = waiting(s)?;
    let (chat, msg, b) = (w.chat, w.msg, w.block);
    let keyed = s
        .waiting_tool()
        .is_some_and(|(_, m, bl, _)| (m, bl) == (msg, b));
    let place = s
        .chat_remote(chat)
        .map(|r| (r.target.short().to_string(), r.target.icon()));
    let root = s.chats.iter().find(|c| c.id == chat).and_then(|c| {
        c.worktree
            .as_ref()
            .filter(|w| w.remote().is_none())
            .map(|w| w.path.to_string_lossy().into_owned())
            .or_else(|| {
                s.project(c.project)
                    .map(|p| p.path.to_string_lossy().into_owned())
            })
    });
    let id = |name: &str| SharedString::from(format!("perm-pop-{name}-{chat}-{msg}-{b}"));
    let answer = |v: Verdict| {
        let st = state.clone();
        move |_: &gpui::ClickEvent, _: &mut gpui::Window, app: &mut gpui::App| {
            st.update(app, |s, cx| s.answer(chat, msg, b, v, cx))
        }
    };

    // The head: what it asks, which of how many, how long it has waited.
    let head = div()
        .flex()
        .items_center()
        .gap(t.space.sm)
        .child(super::anim_icon::anim_icon(
            "shield",
            id("shield"),
            t.size.icon_sm,
            t.extra.waits,
            super::anim_icon::Play::Replay { n: 0, first: true },
        ))
        // The question wraps rather than lose its end when the box is narrow.
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(t.text.body_sm)
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.colors.text_strong)
                .child(verb(w.kind, &w.title)),
        )
        .when(w.of > 1, |d| {
            d.child(
                div()
                    .flex_none()
                    .px(t.space.xs + px(2.))
                    .rounded(t.radius.small)
                    .bg(t.extra.inset)
                    .font_features(Theme::tabular_nums())
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_muted)
                    .child(format!("{} of {}", w.nth, w.of)),
            )
        })
        .children(
            w.info
                .at
                .map(|at| super::ask_card::waiting_clock(at, id("clock"), t)),
        );

    // What it acts on, as it would be typed: one line, cut at the end.
    let shown: String = match w.kind {
        ToolKind::Bash => format!("$ {}", w.target.lines().next().unwrap_or_default()),
        ToolKind::Read | ToolKind::Edit | ToolKind::Write => super::paths::tail(&w.target, 3),
        _ => w.target.lines().next().unwrap_or_default().to_string(),
    };
    let well = div()
        .id(id("subject"))
        .w_full()
        .px(t.space.md)
        .py(t.space.sm)
        .rounded(t.radius.button)
        .bg(t.extra.inset)
        .border_1()
        .border_color(t.colors.border)
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .font_family(t.font_mono.clone())
        .text_size(t.size.text_small)
        .text_color(t.colors.text_strong)
        .tooltip({
            let full = SharedString::from(w.target.clone());
            move |win, cx| gpui::component::tooltip::Tooltip::new(full.clone()).build(win, cx)
        })
        .child(shown);

    // What it says it is for, and where it runs.
    let why = w
        .note
        .clone()
        .filter(|n| !n.trim().is_empty() && n.as_ref() != w.target.as_str());
    let host = match &place {
        Some((label, _)) => format!("Runs on {label}"),
        None => "Runs on this computer".to_string(),
    };
    let facts = div()
        .flex()
        .items_center()
        .gap(t.space.xs + px(2.))
        .min_w_0()
        .text_size(t.text.caption)
        .text_color(t.colors.text_subtle)
        .child(icon(
            place.as_ref().map_or("icons/laptop.svg", |(_, g)| *g),
            t.size.icon_xs,
            t.colors.text_subtle,
        ))
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis_start()
                .child(match &root {
                    Some(r) => format!("{host} · in {}", super::paths::tail(r, 2)),
                    None => host,
                }),
        );

    // The answers in one row: Deny on the left, the allows on the right,
    // Allow once filled. They wrap as a group when the box is narrow.
    let chat_tip = match &w.info.offer {
        Some(rule) => {
            format!("Adds the rule {rule} until this chat ends, even if KodAct restarts.")
        }
        None => "KodAct won't ask again for this in this chat.".to_string(),
    };
    let always_tip = match (&w.info.offer, w.info.scope) {
        (Some(rule), Some(scope)) => format!("Adds the rule {rule}, {scope}."),
        (Some(rule), None) => format!("Adds the rule {rule}."),
        _ => "KodAct won't ask again for this.".to_string(),
    };
    let hint = |b: Button, key: &'static str| if keyed { b.hint(key) } else { b };
    let keys = super::message::ASK_KEYS;
    let allows = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_wrap()
        .justify_end()
        .items_center()
        .gap(t.space.sm)
        .when(!w.info.every_time, |d| {
            d.child(
                hint(
                    Button::ghost(id("chat"), "Allow for this chat").compact(),
                    super::message::ASK_CHAT_KEY,
                )
                .describe(chat_tip)
                .tooltip(true)
                .on_click(answer(Verdict::AllowedChat)),
            )
            .child(
                hint(Button::ghost(id("always"), "Always").compact(), keys.1)
                    .describe(always_tip)
                    .tooltip(true)
                    .on_click(answer(Verdict::AllowedAlways)),
            )
        })
        .child({
            // With several waiting, "Allow all" is the filled answer and
            // this one steps back beside it.
            let once = if w.of > 1 {
                Button::ghost(id("allow"), "Allow once")
            } else {
                Button::accent(id("allow"), "Allow once")
            };
            hint(once.compact(), keys.0).on_click(answer(Verdict::Allowed))
        })
        .when(w.of > 1, |d| {
            let st = state.clone();
            let all = w.all.clone();
            d.child(
                Button::accent(id("all"), format!("Allow all {}", w.of))
                    .compact()
                    .describe("Allows each waiting ask once, so the agents can carry on")
                    .tooltip(true)
                    .on_click(move |_, _, app| {
                        st.update(app, |s, cx| {
                            for &(m, b) in &all {
                                s.answer(chat, m, b, Verdict::Allowed, cx);
                            }
                        })
                    }),
            )
        });
    // A command can be changed before it runs: the card in the chat opens
    // with the field (the keys' command only, as E does).
    let editable = keyed && w.kind == ToolKind::Bash && s.waiting_command().is_some();
    let edit_state = state.clone();
    let actions = div()
        .flex()
        .items_start()
        .gap(t.space.sm)
        .child(
            div()
                .flex_none()
                .flex()
                .gap(t.space.xs)
                .child(
                    hint(Button::ghost(id("deny"), "Deny").compact(), keys.2)
                        .on_click(answer(Verdict::Denied)),
                )
                .when(editable, |d| {
                    d.child(
                        Button::ghost(id("edit"), "Edit")
                            .compact()
                            .hint(super::message::ASK_EDIT_KEY)
                            .describe("Change the command before allowing it")
                            .tooltip(true)
                            .on_click(move |_, _, app| {
                                edit_state.update(app, |s, cx| s.edit_command(cx))
                            }),
                    )
                }),
        )
        .child(allows);

    let key = format!("perm-pop-{chat}-{msg}-{b}");
    let card = div()
        .id(id("card"))
        .relative()
        .mb(t.space.sm)
        .flex()
        .flex_col()
        .gap(t.space.sm + px(2.))
        .p(t.space.md)
        .rounded(t.radius.card)
        .bg(t.colors.surface)
        .border_1()
        .border_color(t.extra.border_strong)
        .shadow(t.elevation_popover())
        .child(head)
        .children(why.map(|n| {
            div()
                .text_size(t.text.body_sm)
                .text_color(t.colors.text)
                .child(n.trim().to_string())
        }))
        .child(well)
        .child(facts)
        .child(div().h(px(1.)).bg(t.colors.border))
        .child(actions);
    // Each new ask rises in a little; the next one after an answer too.
    let arrive = super::motion::played(t.size.panel_in_ms);
    Some(match super::motion::first_seen(&key, arrive) {
        Some(at) if !super::motion::reduced_motion() => {
            let gone = (at.elapsed().as_millis() as u64).min(arrive);
            let start = gone as f32 / arrive as f32;
            card.with_animation(
                gpui::ElementId::Name(format!("{key}-in").into()),
                Animation::new(std::time::Duration::from_millis((arrive - gone).max(1))),
                move |d, k| {
                    let e = super::motion::ease_out(start + (1. - start) * k);
                    d.opacity(e).top(px(6. * (1. - e)))
                },
            )
            .into_any_element()
        }
        _ => card.into_any_element(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(kind: ToolKind, diff: bool) -> ToolCall {
        ToolCall {
            kind,
            target: "q".into(),
            note: None,
            status: crate::state::ToolStatus::Running,
            output: "".into(),
            diff: if diff {
                vec![crate::state::DiffLine {
                    kind: crate::state::DiffKind::Add,
                    text: "x".into(),
                }]
            } else {
                vec![]
            },
            open: false,
            full: false,
            review: Default::default(),
            images: vec![],
            took: None,
        }
    }

    #[test]
    fn plain_asks_float_and_changes_plans_and_questions_stay_in_the_chat() {
        let info = PermInfo::default();
        let docks = |title: &str, info: &PermInfo, c: Option<&ToolCall>| {
            subject(title, "q", info, c).is_some()
        };
        assert!(docks(
            "WebSearch",
            &info,
            Some(&call(ToolKind::WebSearch, false))
        ));
        assert!(docks("Bash", &info, Some(&call(ToolKind::Bash, false))));
        assert!(!docks("Edit", &info, Some(&call(ToolKind::Edit, true))));
        assert!(!docks(
            crate::backend::PLAN_ASK_TITLE,
            &info,
            Some(&call(ToolKind::Other, false))
        ));
        assert!(!docks(
            crate::backend::JS_ASK_TITLE,
            &info,
            Some(&call(ToolKind::Other, false))
        ));
        // A sub-agent's ask has no row: its own words say what it acts on.
        assert!(!docks("WebSearch", &info, None));
        let web = PermInfo {
            kind: Some(ToolKind::WebSearch),
            ..Default::default()
        };
        assert_eq!(
            subject("Allow KodAct to search the web?", "AI trends", &web, None),
            Some((ToolKind::WebSearch, "AI trends".to_string(), None))
        );
        let edit = PermInfo {
            kind: Some(ToolKind::Edit),
            ..Default::default()
        };
        assert!(!docks("Edit", &edit, None));
        let asked = PermInfo {
            questions: vec![Default::default()],
            ..Default::default()
        };
        assert!(!docks(
            "AskUserQuestion",
            &asked,
            Some(&call(ToolKind::Other, false))
        ));
        assert_eq!(
            verb(ToolKind::WebSearch, ""),
            "Allow KodAct to search the web?"
        );
    }
}
