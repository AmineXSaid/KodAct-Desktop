//! An error, calmly: a quiet card with a small amber mark, what happened in
//! a few words, what to do next, the one button that fixes it, and the raw
//! text folded behind Details (`error_words::problem` says which is which).
//! It rises into place once, as other arrivals do; the raw text never shows
//! unless asked for.

use std::cell::RefCell;
use std::collections::HashSet;

use gpui::{
    div, prelude::*, px, relative, AnimationExt as _, AnyElement, ClipboardItem, FontWeight,
    SharedString,
};

use super::button::Button;
use super::icon;
use crate::error_words::Problem;
use crate::theme::Theme;

thread_local! {
    /// The cards whose Details are open, and those whose details were just
    /// copied: view memory, by key.
    static OPEN: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static COPIED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

/// Whether the card `key` shows its details.
pub fn details_open(key: &str) -> bool {
    OPEN.with(|o| o.borrow().contains(key))
}

fn toggle(key: &str) {
    OPEN.with(|o| {
        let mut o = o.borrow_mut();
        if !o.remove(key) {
            o.insert(key.to_string());
        }
    });
    COPIED.with(|c| c.borrow_mut().remove(key));
}

/// The card. `key` keeps its Details open across redraws and plays its
/// arrival once; `actions` go first in its row of buttons (Retry, the fix);
/// `arrive` lets it rise in (a fresh error, not one in an old chat).
pub fn render(
    key: &str,
    p: &Problem,
    actions: Vec<AnyElement>,
    arrive: bool,
    t: &Theme,
) -> AnyElement {
    let open = details_open(key);
    let has_detail = p.detail.is_some();
    let has_row = has_detail || !actions.is_empty();
    let headline: SharedString = p.headline.clone().into();
    let named: SharedString = if p.todo.is_empty() {
        headline.clone()
    } else {
        format!("{}. {}", p.headline, p.todo).into()
    };
    let row = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(t.space.xs)
        .children(actions)
        .when(has_detail, |d| {
            let k = key.to_string();
            d.child(
                Button::ghost(SharedString::from(format!("{key}-details")), "Details")
                    .compact()
                    .with_icon(if open {
                        "icons/chevron-down.svg"
                    } else {
                        "icons/chevron-right.svg"
                    })
                    .selected(open)
                    .on_click(move |_, window, _| {
                        toggle(&k);
                        window.refresh();
                    }),
            )
        });
    let details = p.detail.clone().filter(|_| open).map(|raw| {
        let k = key.to_string();
        let copied = COPIED.with(|c| c.borrow().contains(key));
        let to_copy = raw.clone();
        let panel = div()
            .id(SharedString::from(format!("{key}-raw")))
            .w_full()
            .flex()
            .flex_col()
            .gap(t.space.xs)
            .p(t.space.sm)
            .rounded(t.radius.field)
            .bg(t.extra.inset)
            .child(
                div()
                    .w_full()
                    .font_family(t.font_mono.clone())
                    .text_size(t.text.caption)
                    .line_height(relative(1.5))
                    .text_color(t.colors.text_muted)
                    .child(raw),
            )
            .child(
                div().flex().justify_end().child(
                    Button::ghost(
                        SharedString::from(format!("{key}-copy")),
                        if copied { "Copied" } else { "Copy" },
                    )
                    .compact()
                    .with_icon(if copied {
                        "icons/check.svg"
                    } else {
                        "icons/copy.svg"
                    })
                    .on_click(move |_, window, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(to_copy.clone()));
                        COPIED.with(|c| c.borrow_mut().insert(k.clone()));
                        window.refresh();
                    }),
                ),
            );
        super::motion::rise_in(panel, SharedString::from(format!("{key}-raw-in")), 4., t)
    });
    let card = div()
        .id(SharedString::from(format!("{key}-problem")))
        .role(gpui::accesskit::Role::Alert)
        .aria_label(named)
        .w_full()
        .flex()
        .items_start()
        .gap(t.space.snug)
        .px(t.space.md)
        .py(t.space.snug)
        .rounded(t.radius.card)
        .border_1()
        .border_color(t.colors.border)
        .bg(t.colors.surface)
        .child(
            div()
                .flex_none()
                .pt(px(2.))
                .child(icon("icons/circle-alert.svg", t.size.icon_sm, t.extra.warning)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .line_height(relative(1.45))
                .child(
                    div()
                        .text_size(t.text.body_sm)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.colors.text_strong)
                        .child(headline),
                )
                .when(!p.todo.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(t.text.body_sm)
                            .text_color(t.colors.text_muted)
                            .child(p.todo.clone()),
                    )
                })
                .when(has_row, |d| d.child(row.mt(t.space.xs)))
                .children(details.map(|d| div().mt(t.space.xs).child(d))),
        );
    arrival(card, key, arrive, t)
}

/// The card's arrival: it fades in as it rises 6px into place, once, the
/// first time it is drawn (`motion::first_seen`), never again on a redraw.
fn arrival(card: gpui::Stateful<gpui::Div>, key: &str, arrive: bool, t: &Theme) -> AnyElement {
    let ms = super::motion::played(t.size.panel_in_ms);
    if !arrive || super::motion::reduced_motion() {
        return card.into_any_element();
    }
    match super::motion::first_seen(&format!("{key}-arrive"), ms) {
        Some(at) => {
            let gone = (at.elapsed().as_millis() as u64).min(ms);
            let start = gone as f32 / ms.max(1) as f32;
            card.with_animation(
                gpui::ElementId::Name(format!("{key}-arrive").into()),
                gpui::Animation::new(std::time::Duration::from_millis((ms - gone).max(1))),
                move |d, k| {
                    let e = super::motion::ease_out(start + (1. - start) * k);
                    d.opacity(e).mt(px(6. * (1. - e)))
                },
            )
            .into_any_element()
        }
        None => card.into_any_element(),
    }
}
