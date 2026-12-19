//! The turn map: a thin heat ribbon down the transcript's right edge, one
//! tick per block of the chat (your message, a reply, a run of work, a
//! card), placed where the block sits in the whole conversation. Your
//! messages are quiet ink, finished work a hairline, live work ember with a
//! glow, an ask that needs you rose. A thumb shows the part in view; a tick
//! names its block on hover and scrolls it to the middle on a click; a
//! click or a drag on the track scrolls there.
//!
//! Where blocks sit comes from the last frame that drew them: each message
//! and each row of a reply notes its place as it lays out (`item_marker`,
//! `row_marker`); a message not drawn yet is given the average height. The
//! map is worked out when the view renders (content or scroll changed),
//! never per frame.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

use gpui::{div, prelude::*, px, relative, AnyElement, Bounds, Hsla, ListOffset, ListState, Pixels};

use crate::state::{Block, Chat, Message, ToolStatus, Verdict};
use crate::theme::Theme;

thread_local! {
    /// (chat, item) → (top in the window, height), as last laid out.
    static ITEMS: RefCell<HashMap<(usize, usize), (f32, f32)>> = RefCell::new(HashMap::new());
    /// (chat, message) → the block each row starts at → its top in the window.
    static ROWS: RefCell<HashMap<(usize, usize), BTreeMap<usize, f32>>> = RefCell::new(HashMap::new());
    /// The ribbon's own bounds, for a click or a drag on its track.
    static STRIP: RefCell<Option<Bounds<Pixels>>> = const { RefCell::new(None) };
}

/// The first child of a list item: notes where the item lies (and starts
/// its rows afresh, as they note themselves after it).
pub fn item_marker(chat: usize, ix: usize) -> AnyElement {
    gpui::canvas(
        move |b, _, _| {
            ITEMS.with(|m| m.borrow_mut().insert((chat, ix), (f32::from(b.origin.y), f32::from(b.size.height))));
            ROWS.with(|m| {
                m.borrow_mut().remove(&(chat, ix));
            });
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// Inside a reply's row starting at block `from`: notes where it lies.
pub fn row_marker(chat: usize, msg: usize, from: usize) -> AnyElement {
    gpui::canvas(
        move |b, _, _| {
            ROWS.with(|m| {
                m.borrow_mut().entry((chat, msg)).or_default().insert(from, f32::from(b.origin.y));
            });
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// What a tick stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    You,
    Done,
    Live,
    Needs,
}

/// One tick: where its block starts in the conversation (0..1), how tall it
/// is (0..1), what it is, its label, and the place to scroll to.
#[derive(Clone, Debug, PartialEq)]
pub struct Tick {
    pub at: f32,
    pub size: f32,
    pub kind: Kind,
    pub label: String,
    pub item: usize,
    pub offset: f32,
}

/// The heights of the chat's `count` items: as last laid out, else the
/// average of those that were.
fn heights(chat: usize, count: usize) -> Vec<f32> {
    ITEMS.with(|m| {
        let m = m.borrow();
        let known: Vec<f32> = (0..count).filter_map(|i| m.get(&(chat, i)).map(|v| v.1)).collect();
        let avg = if known.is_empty() { 120. } else { known.iter().sum::<f32>() / known.len() as f32 };
        (0..count).map(|i| m.get(&(chat, i)).map_or(avg, |v| v.1)).collect()
    })
}

fn words(text: &str, n: usize) -> String {
    let w: Vec<&str> = text.split_whitespace().take(n + 1).collect();
    if w.len() > n {
        format!("{}…", w[..n].join(" "))
    } else {
        w.join(" ")
    }
}

/// A reply's row from block `from` to `to`: what it is, and its label.
fn row_kind(blocks: &[Block], from: usize, to: usize, live: bool) -> (Kind, String) {
    let part = &blocks[from..to.min(blocks.len()).max(from)];
    if let Some(Block::Permission { verdict: Verdict::Pending, title, detail, info }) =
        part.iter().find(|b| matches!(b, Block::Permission { verdict: Verdict::Pending, .. }))
    {
        let what = info
            .row
            .and_then(|r| match blocks.get(r) {
                Some(Block::Tool(c)) => Some(words(&c.target, 3)),
                _ => None,
            })
            .or_else(|| info.questions.first().map(|q| words(&q.text, 5)))
            .unwrap_or_else(|| words(if detail.is_empty() { title } else { detail }, 5));
        return (Kind::Needs, format!("Needs you · {what}"));
    }
    let running = part.iter().any(|b| matches!(b, Block::Tool(c) if c.status == ToolStatus::Running));
    let calls: Vec<&crate::state::ToolCall> = part
        .iter()
        .filter_map(|b| match b {
            Block::Tool(c) => Some(c),
            _ => None,
        })
        .collect();
    if let Some(c) = calls.iter().find(|c| super::todo_card::is_todo(c)) {
        let list = super::todo_card::TodoList::from_call(c);
        return (
            if running || live { Kind::Live } else { Kind::Done },
            format!("Plan · {} of {}", list.done(), list.total()),
        );
    }
    if !calls.is_empty() {
        let kind = if running && live { Kind::Live } else { Kind::Done };
        return (kind, super::work_group::summary(&calls));
    }
    match part.first() {
        Some(Block::Text(t)) => (
            if live && to >= blocks.len() { Kind::Live } else { Kind::Done },
            format!("Reply · {}", words(t, 5)),
        ),
        Some(Block::File(f)) => (Kind::Done, format!("File · {}", f.name)),
        Some(Block::Thinking { .. }) => (Kind::Done, "Thinking".into()),
        Some(Block::Permission { .. }) => (Kind::Done, "Answered".into()),
        _ => (Kind::Done, "Reply".into()),
    }
}

/// The chat's ticks, and the whole conversation's height in px.
pub fn ticks(chat: &Chat, count: usize, busy: bool) -> (Vec<Tick>, f32) {
    let hs = heights(chat.id, count);
    let total: f32 = hs.iter().sum::<f32>().max(1.);
    let mut out = vec![];
    let mut top = 0.;
    for (ix, h) in hs.iter().enumerate() {
        let last = ix + 1 == chat.messages.len();
        match chat.messages.get(ix) {
            Some(Message::User { text, .. }) => out.push(Tick {
                at: top / total,
                size: h / total,
                kind: Kind::You,
                label: format!("You · {}", words(text, 5)),
                item: ix,
                offset: 0.,
            }),
            Some(Message::Assistant { blocks }) => {
                let item_top = ITEMS.with(|m| m.borrow().get(&(chat.id, ix)).map(|v| v.0));
                let rows: Vec<(usize, f32)> = ROWS.with(|m| {
                    m.borrow()
                        .get(&(chat.id, ix))
                        .map(|r| r.iter().map(|(f, y)| (*f, *y)).collect())
                        .unwrap_or_default()
                });
                match item_top.filter(|_| !rows.is_empty()) {
                    Some(it) => {
                        for (n, (from, y)) in rows.iter().enumerate() {
                            let (to, next_y) = rows
                                .get(n + 1)
                                .map_or((blocks.len(), it + h), |(f, y)| (*f, *y));
                            let (kind, label) = row_kind(blocks, *from, to, busy && last);
                            let rel = (y - it).max(0.);
                            out.push(Tick {
                                at: (top + rel) / total,
                                size: (next_y - y).max(0.) / total,
                                kind,
                                label,
                                item: ix,
                                offset: rel,
                            });
                        }
                    }
                    None => {
                        let (kind, label) = row_kind(blocks, 0, blocks.len(), busy && last);
                        out.push(Tick { at: top / total, size: h / total, kind, label, item: ix, offset: 0. });
                    }
                }
            }
            _ => {}
        }
        top += h;
    }
    (out, total)
}

/// Where `y` px down the whole conversation lies, as a list offset.
pub fn locate(chat: usize, count: usize, y: f32) -> ListOffset {
    let hs = heights(chat, count);
    let mut top = 0.;
    for (ix, h) in hs.iter().enumerate() {
        if y < top + h || ix + 1 == hs.len() {
            return ListOffset { item_ix: ix, offset_in_item: px((y - top).max(0.)) };
        }
        top += h;
    }
    ListOffset { item_ix: 0, offset_in_item: px(0.) }
}

fn glow(color: Hsla) -> gpui::BoxShadow {
    gpui::BoxShadow {
        color,
        offset: gpui::point(px(0.), px(0.)),
        blur_radius: px(6.),
        spread_radius: px(0.),
        inset: false,
    }
}

/// The ribbon over the transcript's right edge. `on_scroll` is given the
/// place to scroll to, in px down the whole conversation.
pub fn render(
    chat: &Chat,
    count: usize,
    busy: bool,
    list: &ListState,
    on_scroll: impl Fn(f32, &mut gpui::Window, &mut gpui::App) + Clone + 'static,
    t: &Theme,
) -> Option<AnyElement> {
    let (ticks, total) = ticks(chat, count, busy);
    let view = f32::from(list.viewport_bounds().size.height);
    // Nothing to map until there is more than a screen of it.
    if ticks.is_empty() || total <= view + 1. {
        return None;
    }
    let scrolled = -f32::from(list.scroll_px_offset_for_scrollbar().y);
    let (thumb_at, thumb_h) = ((scrolled / total).clamp(0., 1.), (view / total).clamp(0., 1.));
    let hover_ring = t.colors.text_subtle;
    let thumb = div()
        .absolute()
        .left(px(4.))
        .w(px(10.))
        .top(relative(thumb_at))
        .h(relative(thumb_h))
        .min_h(px(10.))
        .rounded(px(5.))
        .bg(t.colors.hover)
        .border_1()
        .border_color(t.extra.border_strong)
        .group_hover("ribbon", move |s| s.border_color(hover_ring));
    let (down, drag) = (on_scroll.clone(), on_scroll.clone());
    let ticks: Vec<_> = ticks.into_iter().enumerate().map(|(i, tick)| {
        let (color, lit) = match tick.kind {
            Kind::You => (t.colors.text_muted, false),
            Kind::Done => (t.extra.border_strong, false),
            Kind::Live => (t.heat(), true),
            Kind::Needs => (t.extra.waits, true),
        };
        let go = on_scroll.clone();
        let label = tick.label.clone();
        let target = tick.at * total + tick.offset.min(0.);
        let mid = (target + tick.size * total / 2. - view / 2.).max(0.);
        div()
            .id(("turn-tick", i))
            .map(|d| super::button::reachable(d, t))
            .absolute()
            .left_0()
            .right_0()
            .top(relative(tick.at))
            .h(relative(tick.size))
            .min_h(px(5.))
            .max_h(px(18.))
            .flex()
            .justify_center()
            .cursor_pointer()
            .child(
                div()
                    .w(px(4.))
                    .h_full()
                    .min_h(px(3.))
                    .rounded(px(2.))
                    .bg(color)
                    .when(lit, |d| d.shadow(vec![glow(color)]))
                    .group_hover("ribbon", |s| s.w(px(6.))),
            )
            .tooltip(move |w, cx| gpui::component::tooltip::Tooltip::new(label.clone()).build(w, cx))
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, w, cx| go(mid, w, cx))
    }).collect();
    let at_y = move |y: Pixels| -> Option<f32> {
        let b = STRIP.with(|s| *s.borrow())?;
        let k = ((y - b.origin.y) / b.size.height).clamp(0., 1.);
        Some((k * total - view / 2.).max(0.))
    };
    Some(
        div()
            .id("turn-map")
            .group("ribbon")
            .absolute()
            .top(t.size.ribbon)
            .bottom(t.size.ribbon)
            .right(px(4.))
            .mr(t.space.xs)
            .w(t.size.ribbon)
            .occlude()
            .cursor_pointer()
            .child(
                gpui::canvas(
                    |b, _, _| STRIP.with(|s| *s.borrow_mut() = Some(b)),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            // The track: 2px of hairline down the middle.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(8.))
                    .w(px(2.))
                    .rounded(px(1.))
                    .bg(t.colors.border),
            )
            .child(thumb)
            .children(ticks)
            .on_mouse_down(gpui::MouseButton::Left, move |ev, w, cx| {
                if let Some(y) = at_y(ev.position.y) {
                    down(y, w, cx);
                }
            })
            .on_mouse_move(move |ev, w, cx| {
                if ev.pressed_button == Some(gpui::MouseButton::Left) {
                    if let Some(y) = at_y(ev.position.y) {
                        drag(y, w, cx);
                    }
                }
            })
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::words;

    #[test]
    fn a_label_keeps_its_first_words() {
        assert_eq!(words("Fix Windows scroll jank", 5), "Fix Windows scroll jank");
        assert_eq!(words("one two three four five six", 5), "one two three four five…");
    }
}
