//! The task list as the agent keeps it (`TodoWrite`), in the transcript: a
//! bordered card with one row per task, each marked by one ring that changes
//! with it (empty while it waits, an arc turning while it runs, full with a
//! check when done), and under
//! it a compact live bar, `··· <current task> X/Y ›`, that opens the side
//! panel's Plan tab. A reply that rewrites its list shows one card, where
//! the list first appeared, always holding the latest version: the card
//! updates in place rather than being added again. The Plan tab reads the
//! same list (`TodoList::latest`).

use gpui::{div, prelude::*, px, relative, AnimationExt, AnyElement, Entity, FontWeight, SharedString};

use super::icon;
use crate::state::{AppState, Block, Message, ToolCall};
use crate::theme::Theme;

/// The tool whose calls are the task list.
pub const TOOL: &str = "TodoWrite";

/// Where a task stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TodoState {
    Done,
    Active,
    Pending,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Todo {
    pub state: TodoState,
    pub text: String,
    /// What the task is called while it is being done ("Running the tests"),
    /// when the model gave it (`activeForm`).
    pub doing: Option<String>,
}

/// One version of the list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TodoList {
    pub items: Vec<Todo>,
}

pub fn is_todo(call: &ToolCall) -> bool {
    call.target.as_ref() == TOOL
}

impl TodoList {
    /// The list a `TodoWrite` call carries: its rows as `backend::tool_call`
    /// writes them, `[x]` done, `[~]` in progress, `[ ]` to do.
    pub fn from_call(call: &ToolCall) -> Self {
        let items = call
            .diff
            .iter()
            .filter_map(|l| {
                let line = l.text.trim();
                let (state, text) = if let Some(rest) = line.strip_prefix("[x]") {
                    (TodoState::Done, rest)
                } else if let Some(rest) = line.strip_prefix("[~]") {
                    (TodoState::Active, rest)
                } else if let Some(rest) = line.strip_prefix("[ ]") {
                    (TodoState::Pending, rest)
                } else {
                    (TodoState::Pending, line)
                };
                // The backend keeps the working form after a unit separator.
                let (text, doing) = match text.split_once('\u{1f}') {
                    Some((t, d)) => (t, Some(d.trim().to_string()).filter(|d| !d.is_empty())),
                    None => (text, None),
                };
                let text = text.trim();
                (!text.is_empty()).then(|| Todo {
                    state,
                    text: text.to_string(),
                    doing,
                })
            })
            .collect();
        Self { items }
    }

    /// The chat's latest list, for the Plan tab.
    pub fn latest(messages: &[Message]) -> Self {
        messages
            .iter()
            .rev()
            .find_map(|m| match m {
                Message::Assistant { blocks } => blocks.iter().rev().find_map(|b| match b {
                    Block::Tool(t) if is_todo(t) => Some(Self::from_call(t)),
                    _ => None,
                }),
                _ => None,
            })
            .unwrap_or_default()
    }

    pub fn total(&self) -> usize {
        self.items.len()
    }

    pub fn done(&self) -> usize {
        self.items
            .iter()
            .filter(|t| t.state == TodoState::Done)
            .count()
    }
}

/// What block `b` of a reply shows, if it is a `TodoWrite` call: the card,
/// holding the reply's latest list (`Some(index of the latest call)`), on
/// the reply's first `TodoWrite`; nothing (`None`) on the later ones, which
/// only update that card.
pub fn slot(blocks: &[Block], b: usize) -> Option<usize> {
    let calls: Vec<usize> = blocks
        .iter()
        .enumerate()
        .filter(|(_, x)| matches!(x, Block::Tool(t) if is_todo(t)))
        .map(|(i, _)| i)
        .collect();
    (calls.first() == Some(&b)).then(|| *calls.last().unwrap_or(&b))
}

/// A task's mark, the same in the reply's card and the side panel's Plan:
/// done, a small solid disc with a check reversed out of it (quiet ink, not
/// a colour); in progress, the strike mark in ember while the chat works
/// (cooled to ink once it stops); to do, a thin ring.
pub fn mark(state: TodoState, hot: bool, key: SharedString, t: &Theme) -> AnyElement {
    let size = t.size.icon_sm;
    let stroke = px(1.75);
    let track = t.colors.border;
    // One ring through a task's life: empty while it waits, an arc turning
    // in the working ember while it runs (still, in muted ink, where a turn
    // stopped it), then full with a check when done.
    match ring_look(state, hot) {
        RingLook::Empty => {
            super::context_ring::ring(size, stroke, 0., t.colors.text_subtle.opacity(0.6), track)
                .into_any_element()
        }
        RingLook::Turning => {
            let ember = t.extra.ember;
            if super::motion::reduced_motion() {
                return super::context_ring::arc(size, stroke, 0., 0.3, track, ember).into_any_element();
            }
            div()
                .size(size)
                .flex_none()
                .with_animation(
                    key,
                    gpui::Animation::new(std::time::Duration::from_millis(t.motion.todo_pulse_ms)).repeat(),
                    move |d, k| d.child(super::context_ring::arc(size, stroke, k, 0.3, track, ember)),
                )
                .into_any_element()
        }
        RingLook::Stopped => {
            super::context_ring::arc(size, stroke, 0., 0.3, track, t.colors.text_muted).into_any_element()
        }
        RingLook::Full => div()
            .relative()
            .size(size)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .child(div().absolute().inset_0().child(super::context_ring::ring(
                size,
                stroke,
                1.,
                track,
                t.colors.text_muted,
            )))
            .child(icon("icons/check.svg", size * 0.6, t.colors.text_muted))
            .into_any_element(),
    }
}

/// How the task's ring is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
enum RingLook {
    Empty,
    Turning,
    Stopped,
    Full,
}

fn ring_look(state: TodoState, hot: bool) -> RingLook {
    match state {
        TodoState::Pending => RingLook::Empty,
        TodoState::Active if hot => RingLook::Turning,
        TodoState::Active => RingLook::Stopped,
        TodoState::Done => RingLook::Full,
    }
}

/// The card for `list`; `key` names its animations.
pub fn render(
    list: &TodoList,
    hot: bool,
    key: &str,
    state: &Entity<AppState>,
    t: &Theme,
) -> AnyElement {
    let rows = list.items.iter().enumerate().map(|(i, todo)| {
        let mark = mark(
            todo.state,
            hot,
            SharedString::from(format!("todo-run-{key}-{i}")),
            t,
        );
        let (fg, weight) = match todo.state {
            TodoState::Done => (t.colors.text_muted, FontWeight::NORMAL),
            TodoState::Active => (t.colors.text_strong, FontWeight::MEDIUM),
            TodoState::Pending => (t.colors.text, FontWeight::NORMAL),
        };
        div()
            .flex()
            .items_start()
            .gap(t.space.sm)
            .child(div().pt(px(2.)).flex_none().child(mark))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(t.text.body_sm)
                    .line_height(relative(1.45))
                    .font_weight(weight)
                    .text_color(fg)
                    .child(todo.text.clone()),
            )
    });
    // Its name and how far it has come, over the list (Signal, live): the
    // count is a quiet button that opens the Plan beside the chat. No live
    // bar at the foot: "working" shows on the working line (SPEC §1), the
    // task in progress by its mark.
    let opener = state.clone();
    let hover = t.colors.hover;
    let strong = t.colors.text;
    let head = div()
        .flex()
        .items_center()
        .text_size(t.text.caption)
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.colors.text_subtle)
        .child(div().flex_1().child("Plan"))
        .child(
            div()
                .id(SharedString::from(format!("todo-count-{key}")))
                .role(gpui::accesskit::Role::Button)
                .aria_label(SharedString::from(format!(
                    "{} of {} done. Open the plan",
                    list.done(),
                    list.total()
                )))
                .tab_index(0)
                .px(t.space.xs)
                .rounded(t.radius.small)
                .font_family(t.font_mono.clone())
                .font_weight(FontWeight::NORMAL)
                .cursor_pointer()
                .hover(move |s| s.bg(hover).text_color(strong))
                .on_click(move |_, _, cx| {
                    opener.update(cx, |s, cx| s.show_panel(crate::state::PanelTab::Plan, cx));
                })
                .child(format!("{} of {}", list.done(), list.total())),
        );
    let list_rows = div()
        .px(t.space.md)
        .pt(t.space.snug)
        .pb(t.space.sm)
        .flex()
        .flex_col()
        .gap(t.space.xs)
        .child(head)
        .when(list.items.is_empty(), |d| {
            d.child(
                div()
                    .text_size(t.text.body_sm)
                    .text_color(t.colors.text_muted)
                    .child("The task list is empty."),
            )
        })
        .children(rows);
    div()
        .rounded(t.radius.card)
        .border_1()
        .border_color(t.colors.border)
        .bg(t.colors.surface)
        .shadow(vec![t.top_light()])
        .overflow_hidden()
        .child(list_rows)
        .into_any_element()
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_task_keeps_one_ring_through_its_states() {
        use super::{ring_look, RingLook, TodoState};
        assert_eq!(ring_look(TodoState::Pending, true), RingLook::Empty);
        assert_eq!(ring_look(TodoState::Active, true), RingLook::Turning);
        // A turn that stopped mid-task leaves the ring still, never a logo.
        assert_eq!(ring_look(TodoState::Active, false), RingLook::Stopped);
        assert_eq!(ring_look(TodoState::Done, false), RingLook::Full);
    }
    use super::*;
    use serde_json::json;

    fn call(todos: serde_json::Value) -> ToolCall {
        crate::backend::tool_call(TOOL, &json!({ "todos": todos }))
    }

    #[test]
    fn the_card_is_built_from_the_todo_write_input() {
        let list = TodoList::from_call(&call(json!([
            {"content": "Read the budget sheet", "status": "completed"},
            {"content": "Update and recalculate", "status": "in_progress"},
            {"content": "Write the memo", "status": "pending"}
        ])));
        assert_eq!(
            list.items,
            vec![
                Todo { state: TodoState::Done, text: "Read the budget sheet".into(), doing: None },
                Todo { state: TodoState::Active, text: "Update and recalculate".into(), doing: None },
                Todo { state: TodoState::Pending, text: "Write the memo".into(), doing: None },
            ]
        );
    }

    #[test]
    fn counts_what_is_done_of_the_whole_list() {
        let list = TodoList::from_call(&call(json!([
            {"content": "A", "status": "completed"},
            {"content": "B", "status": "completed"},
            {"content": "C", "status": "in_progress"},
            {"content": "D", "status": "pending"}
        ])));
        assert_eq!((list.done(), list.total()), (2, 4));
        assert_eq!(list.items[2].state, TodoState::Active);
    }

    #[test]
    fn a_reply_shows_one_card_with_its_latest_list() {
        let first = call(json!([{"content": "A", "status": "in_progress"}]));
        let read = crate::backend::tool_call("Read", &json!({"file_path": "a.rs"}));
        let second = call(json!([{"content": "A", "status": "completed"}]));
        let blocks = vec![
            Block::Tool(first),
            Block::Tool(read),
            Block::Tool(second),
        ];
        // The first call holds the card, showing the latest list (block 2).
        assert_eq!(slot(&blocks, 0), Some(2));
        // The later call adds nothing; non-todo blocks have no slot.
        assert_eq!(slot(&blocks, 2), None);
        assert_eq!(slot(&blocks, 1), None);
    }

    #[test]
    fn the_plan_tab_reads_the_chats_latest_list() {
        let messages = vec![
            Message::Assistant {
                blocks: vec![Block::Tool(call(json!([{"content": "Old", "status": "pending"}])))],
            },
            Message::Assistant {
                blocks: vec![Block::Tool(call(json!([
                    {"content": "New", "status": "completed"},
                    {"content": "Next", "status": "pending"}
                ])))],
            },
        ];
        let list = TodoList::latest(&messages);
        assert_eq!((list.done(), list.total()), (1, 2));
        assert_eq!(list.items[0].text, "New");
        assert_eq!(TodoList::latest(&[]), TodoList::default());
    }
}
