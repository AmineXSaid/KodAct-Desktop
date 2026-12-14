//! The frame every ask that waits on you shares (a tool's permission, a
//! plan, a question): one header line saying what it asks, the thing asked
//! about in a sunk well, and the answers on a tray along its foot. The
//! permission and plan cards sit in the transcript in it (`message.rs`);
//! the question panel opens the composer with the same header and tray
//! (`ask_panel.rs`), so they read as one kind of thing.

use std::time::Duration;

use gpui::{div, prelude::*, px, Animation, AnimationExt as _, AnyElement, Div, FontWeight, SharedString};

use crate::theme::Theme;

/// The header line: its lead icon, what it asks in words, an aside (a path
/// or a count), and how long it has waited at the end.
pub fn header(
    t: &Theme,
    lead: AnyElement,
    verb: impl Into<SharedString>,
    aside: Option<AnyElement>,
    clock: Option<AnyElement>,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(t.space.sm)
        .px(t.space.lg)
        .pt(t.space.md)
        .pb(t.space.sm)
        .child(lead)
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_size(t.text.body_sm)
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.colors.text_strong)
                .child(verb.into()),
        )
        .children(aside)
        .child(div().flex_1())
        .children(clock)
}

/// The header's aside in mono: a path, cut where it must be.
pub fn aside(t: &Theme, text: impl Into<SharedString>) -> AnyElement {
    div()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .font_family(t.font_mono.clone())
        .text_size(t.text.caption)
        .text_color(t.colors.text_muted)
        .child(text.into())
        .into_any_element()
}

/// The sunk well the command, change or script sits in, with its tab (the
/// file's name and counts) along the top when it has one. Being edited, it
/// takes the focus edge, so it reads as a field.
pub fn well(t: &Theme, tab: Option<AnyElement>, body: AnyElement, editing: bool) -> AnyElement {
    div()
        .mx(t.space.lg)
        .rounded(t.radius.button)
        .overflow_hidden()
        .bg(t.extra.inset)
        .border_1()
        .border_color(if editing { t.colors.primary } else { t.colors.border })
        .children(tab)
        .child(body)
        .into_any_element()
}

/// The tray of answers along the card's foot: add the buttons.
pub fn tray(t: &Theme) -> Div {
    div()
        .flex()
        .items_start()
        .flex_wrap()
        .gap(t.space.sm)
        .px(t.space.lg)
        .py(t.space.md)
        .border_t_1()
        .border_color(t.colors.border)
        .bg(t.extra.perm_bar)
}

/// The card: its parts on the surface with the waiting edge and lift, room
/// above the tray, and its arrival (it rises in, the edge and wash
/// settling) the first time `key` is seen.
pub fn frame(
    t: &Theme,
    key: &str,
    measured: bool,
    parts: impl IntoIterator<Item = AnyElement>,
    tray: Div,
) -> AnyElement {
    let card = div()
        .relative()
        .flex()
        .flex_col()
        .overflow_hidden()
        .bg(t.colors.surface)
        .border_1()
        .border_color(t.waiting_edge())
        .rounded(t.radius.card)
        .shadow(t.waiting_lift())
        .when(measured, |d| d.child(super::motion::measure(key.to_string())))
        .children(parts)
        .child(div().h(t.space.md))
        .child(tray);
    let arrive = super::motion::played(t.size.panel_in_ms);
    match super::motion::first_seen(key, arrive) {
        Some(at) if measured && !super::motion::reduced_motion() => {
            let gone = (at.elapsed().as_millis() as u64).min(arrive);
            let start = gone as f32 / arrive as f32;
            let (edge, wash, mut lift) = (t.waiting_edge(), t.extra.waits_tint, t.waiting_lift());
            let ring = lift.pop();
            card.with_animation(
                gpui::ElementId::Name(format!("{key}-in").into()),
                Animation::new(Duration::from_millis((arrive - gone).max(1))),
                move |d, k| {
                    let e = super::motion::ease_out(start + (1. - start) * k);
                    let mut shadows = lift.clone();
                    shadows.extend(ring.clone().map(|mut r| {
                        r.spread_radius = px(12. - 8. * e);
                        r.color = wash.opacity(wash.a * e);
                        r
                    }));
                    d.opacity(e)
                        .top(px(8. * (1. - e)))
                        .border_color(edge.opacity(edge.a * e))
                        .shadow(shadows)
                },
            )
            .into_any_element()
        }
        _ => card.into_any_element(),
    }
}

/// "42s": how long the ask has waited, counting on while it does.
pub fn waiting_clock(since: std::time::SystemTime, id: SharedString, t: &Theme) -> AnyElement {
    let words = move || {
        let secs = since.elapsed().map_or(0, |d| d.as_secs());
        super::chat_view::elapsed(secs)
    };
    div()
        .flex_none()
        .font_family(t.font_mono.clone())
        .text_size(t.size.text_tiny)
        .text_color(t.colors.text_subtle)
        .font_features(Theme::tabular_nums())
        .with_animation(
            id,
            Animation::new(Duration::from_millis(t.motion.pulse_ms)).repeat(),
            move |d, _| d.child(words()),
        )
        .into_any_element()
}
