//! "Needs you": every ask waiting on you, from every chat, answered in
//! place. While any waits, the title bar shows a rose badge with the count
//! and Ctrl J; it opens the inbox under it, one row per ask, oldest first.
//! A permission answers here as on its card (Allow once, Deny), a question
//! with one button per choice; answering one answers the other. An answered
//! row slides out; with nothing left the inbox says so, then closes.

use std::time::Duration;

use gpui::{div, prelude::*, px, AnimationExt, AnyElement, Entity, FontWeight, SharedString};

use super::button::Button;
use crate::state::{AppState, AskAnswer, AskKind, InboxAsk};
use crate::theme::{self, Theme};
use crate::ui::scroll_cue::{Cue as _, Ground};

/// The title bar's badge and the inbox under it; None while nothing waits
/// and the inbox is shut.
pub fn render(
    t: &Theme,
    state: &Entity<AppState>,
    window: &gpui::Window,
    // The inbox: Some(leaving) while it shows or leaves.
    shown: Option<bool>,
    cx: &gpui::App,
) -> Option<AnyElement> {
    let s = state.read(cx);
    let asks = s.waiting_asks();
    if asks.is_empty() && shown.is_none() {
        return None;
    }
    let n = asks.len();
    // The row the keyboard is on (↑↓), by its ask.
    let focused = s.inbox_focused().map(|(_, a)| (a.chat, a.msg, a.block));
    // Rows just answered, sliding out where they stood.
    let out_ms = super::motion::played(t.motion_ms);
    let mut rows: Vec<(InboxAsk, Option<std::time::Instant>)> =
        asks.into_iter().map(|a| (a, None)).collect();
    for (ask, at, when) in &s.inbox_leaving {
        let gone = when.elapsed().as_millis() as u64;
        if gone < out_ms && !rows.iter().any(|(a, _)| a.chat == ask.chat && a.block == ask.block) {
            rows.insert((*at).min(rows.len()), (ask.clone(), Some(*when)));
        }
    }
    let toggle = state.clone();
    // When the newest ask came: a change rings the bell.
    let newest = s
        .waiting_asks()
        .iter()
        .filter_map(|a| a.since)
        .filter_map(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .max()
        .unwrap_or(0);
    if shown.is_none() {
        super::anim_icon::forget("inbox-title");
    }
    let badge = (n > 0).then(|| {
        let hover = t.extra.waits.opacity(0.22);
        div()
            .id("approvals")
            .map(|d| super::button::reachable(d, &t))
            .role(gpui::accesskit::Role::Button)
            .aria_label(SharedString::from(format!("{n} {} you", if n == 1 { "chat needs" } else { "chats need" })))
            // Occludes the title bar's drag area (see workspace.rs).
            .occlude()
            .flex()
            .items_center()
            .gap(px(6.))
            .h(px(24.))
            .pl(px(7.))
            .pr(px(9.))
            .rounded(t.radius.pill)
            .bg(t.extra.waits_tint)
            .text_color(t.extra.waits)
            .text_size(t.text.caption)
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            // The hand, as on the chat and in the sidebar: it waves once
            // each time a newer ask comes in (still, in reduced motion).
            .child(wave(t, newest))
            .child(format!("{n} {} you", if n == 1 { "needs" } else { "need" }))
            .on_click(move |ev, _, cx| {
                let at = super::click_down(ev);
                toggle.update(cx, |s, cx| s.toggle_approvals_at(Some(at), cx));
            })
            .with_animation(
                "approvals-in",
                gpui::Animation::new(Duration::from_millis(super::motion::played(t.motion_ms)))
                    .with_easing(gpui::ease_out_quint()),
                |d, k| d.opacity(k),
            )
            .into_any_element()
    });
    let list = shown.map(|leaving| {
        let body: AnyElement = if rows.is_empty() {
            div()
                .px(t.space.lg)
                .py(px(22.))
                .flex()
                .justify_center()
                .text_size(t.size.text_small)
                .text_color(t.colors.text_subtle)
                .child("Nothing needs you. Chats keep working.")
                .into_any_element()
        } else {
            let count = rows.len();
            div()
                .id("asks")
                .flex()
                .flex_col()
                .max_h(px(480.))
                .children(rows.into_iter().enumerate().map(|(i, (ask, gone))| {
                    let on = gone.is_none() && focused == Some((ask.chat, ask.msg, ask.block));
                    row(ask, i, i + 1 == count, gone, on, state, t)
                }))
                .cued(Ground::flat(t.colors.surface), t)
                .into_any_element()
        };
        let close = state.clone();
        let panel = theme::fit_window(
            theme::popover(t).id("approvals-list"),
            window,
            t,
            t.size.titlebar + t.size.control,
            None,
        )
        .occlude()
        .absolute()
        .top(px(24.) + t.space.sm)
        .right_0()
        .w(t.size.inbox_width)
        .p_0()
        .overflow_hidden()
        .when(!leaving, |d| {
            d.on_mouse_down_out(move |ev, _, cx| {
                close.update(cx, |s, cx| s.dismiss_approvals(ev.position, cx))
            })
        })
        .child(
            div()
                .flex()
                .items_center()
                .gap(t.space.sm)
                .h(px(40.))
                .px(t.space.lg)
                .border_b_1()
                .border_color(t.colors.border)
                .text_size(t.size.text_small)
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.colors.text_strong)
                // Once, as the inbox opens.
                .child(super::anim_icon::anim_icon(
                    "inbox",
                    "inbox-title",
                    t.size.icon_sm,
                    t.colors.text_strong,
                    super::anim_icon::Play::Replay { n: 0, first: true },
                ))
                .child("Needs you")
                .child(div().flex_1())
                .child(
                    div()
                        .font_weight(FontWeight::NORMAL)
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_subtle)
                        .child("answers go straight to the chat"),
                ),
        )
        .child(body)
        // The keys, once: they act on the lit row.
        .when(n > 0, |d| {
            d.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(t.space.md)
                    .gap_y(t.space.xs)
                    .px(t.space.lg)
                    .py(t.space.sm)
                    .border_t_1()
                    .border_color(t.colors.border)
                    .bg(t.extra.perm_bar)
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_muted)
                    .children([("↑↓", "to move"), ("Y C N", "to answer"), ("Enter", "opens the chat")].map(
                        |(k, what)| {
                            div().flex().items_center().gap(t.space.xs).child(super::kbd(t, k)).child(what)
                        },
                    )),
            )
        });
        // Arriving it fades in and rises 4px (200ms, out); leaving it fades
        // and settles back (140ms, in).
        let anim: AnyElement = if super::motion::reduced_motion() {
            panel.into_any_element()
        } else if leaving {
            panel
                .with_animation(
                    "approvals-out",
                    gpui::Animation::new(Duration::from_millis(super::motion::played(
                        t.size.menu_out_ms,
                    )))
                    .with_easing(|k: f32| k * k),
                    |d, k| d.opacity(1. - k).mt(px(-4. * k)),
                )
                .into_any_element()
        } else {
            panel
                .with_animation(
                    "approvals-pop",
                    gpui::Animation::new(Duration::from_millis(super::motion::played(
                        t.motion_ms,
                    )))
                    .with_easing(gpui::ease_out_quint()),
                    |d, k| d.opacity(k).mt(px(-4. * (1. - k))),
                )
                .into_any_element()
        };
        gpui::deferred(anim).with_priority(crate::overlay::MENU_LAYER)
    });
    // The badge's own height even once it has gone, so the inbox under it
    // stays put while it says "Nothing needs you" and closes.
    Some(
        div()
            .relative()
            .h(px(24.))
            .children(badge)
            .children(list)
            .into_any_element(),
    )
}

/// How long ago `since` was, as a row says it: "now", "3m", "2h".
fn age(since: Option<std::time::SystemTime>) -> String {
    let secs = since.and_then(|s| s.elapsed().ok()).map_or(0, |d| d.as_secs());
    match secs {
        0..=59 => "now".into(),
        60..=3599 => format!("{}m", secs / 60),
        _ => format!("{}h", secs / 3600),
    }
}

/// One ask: its chat (with its state mark) and age, what it asks, and its
/// answers. `gone`: answered, sliding 12px right as it fades (200ms, in).
fn row(
    ask: InboxAsk,
    index: usize,
    last: bool,
    gone: Option<std::time::Instant>,
    // The keyboard is on it: it is lit, and its buttons name their keys.
    focused: bool,
    state: &Entity<AppState>,
    t: &Theme,
) -> AnyElement {
    let key = format!("ask-{}-{}-{}", ask.chat, ask.msg, ask.block);
    // A permission waits on a running call (the rose mark, still); a
    // question on your words (the rose dot).
    let mark: AnyElement = match ask.kind {
        AskKind::Permission { .. } => super::activity::waiting(t, f32::from(t.size.icon_xs)),
        _ => div()
            .size(px(7.))
            .mx(px(2.5))
            .rounded_full()
            .bg(t.extra.waits)
            .into_any_element(),
    };
    let who = div()
        .flex()
        .items_center()
        .gap(px(7.))
        .text_size(t.text.caption)
        .text_color(t.colors.text_muted)
        .child(mark)
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.colors.text)
                .child(ask.title.clone()),
        )
        .child(div().flex_1())
        .child(
            div()
                .flex_none()
                .font_family(t.font_mono.clone())
                .text_size(t.size.text_tiny)
                .text_color(t.colors.text_subtle)
                .child(age(ask.since)),
        );
    // What it asks, wrapping; the command or file it names on its own line
    // in the data face, cut to one line (all of it is on the card).
    let question = div()
        .flex()
        .flex_col()
        .gap(t.space.xs)
        .min_w_0()
        .child(
            div()
                .w_full()
                .text_size(t.size.text_ui_plus)
                .line_height(px(20.))
                .text_color(t.colors.text_strong)
                .child(match &ask.code {
                    Some(_) => format!("{}:", ask.text),
                    None => ask.text.to_string(),
                }),
        )
        // A change names its file and its size, as its card's tab does.
        .children(ask.code.clone().map(|c| {
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(t.space.sm)
                .px(t.space.sm)
                .py(px(3.))
                .rounded(t.size.radius_tag)
                .bg(t.extra.inset)
                .border_1()
                .border_color(t.colors.border)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_family(t.font_mono.clone())
                        .text_size(t.size.text_small)
                        .text_color(t.colors.text_strong)
                        .truncate()
                        .child(c),
                )
                .children(ask.counts.map(|(a, d)| super::message::diff_counts(a, d, t).flex_none()))
        }));
    let answer = |a: AskAnswer| {
        let (st, ask) = (state.clone(), ask.clone());
        move |_: &gpui::ClickEvent, _: &mut gpui::Window, app: &mut gpui::App| {
            st.update(app, |s, cx| s.answer_ask(ask.clone(), index, a, cx))
        }
    };
    let open = {
        let (st, ask) = (state.clone(), ask.clone());
        move |_: &gpui::ClickEvent, _: &mut gpui::Window, app: &mut gpui::App| {
            st.update(app, |s, cx| s.open_ask(&ask, cx))
        }
    };
    let id = |name: &str| SharedString::from(format!("{key}-{name}"));
    // Y, C and N answer the row the keyboard is on: their keys show there.
    let here = focused;
    let acts = div().flex().flex_wrap().gap(px(6.)).map(|d| match &ask.kind {
        AskKind::Permission { for_chat } => d
            .child({
                let b = Button::primary(id("allow"), "Allow once").compact();
                if here { b.hint("Y") } else { b }.on_click(answer(AskAnswer::Allow))
            })
            .when(*for_chat, |d| {
                d.child({
                    let b = Button::ghost(id("chat"), "Allow for this chat").compact();
                    if here { b.hint(super::message::ASK_CHAT_KEY) } else { b }
                        .on_click(answer(AskAnswer::AllowChat))
                })
            })
            .child({
                let b = Button::ghost(id("deny"), "Deny").compact();
                if here { b.hint("N") } else { b }.on_click(answer(AskAnswer::Deny))
            }),
        AskKind::Choice(options) => d
            .children(options.iter().enumerate().map(|(o, label)| {
                let b = if o == 0 {
                    Button::primary(id(&format!("pick-{o}")), label.clone())
                } else {
                    Button::secondary(id(&format!("pick-{o}")), label.clone())
                };
                b.compact().on_click(answer(AskAnswer::Pick(o)))
            }))
            .child(Button::ghost(id("open"), "Open chat").compact().on_click(open)),
        AskKind::Open => d.child(Button::secondary(id("open"), "Open chat").compact().on_click(open)),
    });
    let el = div()
        .relative()
        .flex()
        .flex_col()
        .gap(t.space.sm)
        .px(t.space.lg)
        .py(t.space.md)
        .when(!last, |d| d.border_b_1().border_color(t.colors.border))
        .when(focused, |d| {
            // Lit, and marked along its left edge in the focus colour, so
            // the keyboard's row is plain on any ground.
            theme::selected(t, d).child(
                div().absolute().left_0().top_0().bottom_0().w(px(2.)).bg(t.colors.primary),
            )
        })
        .child(who)
        .child(question)
        .child(acts);
    match gone {
        Some(when) if !super::motion::reduced_motion() => {
            let out = super::motion::played(t.motion_ms);
            let past = (when.elapsed().as_millis() as u64).min(out);
            let start = past as f32 / out as f32;
            el.with_animation(
                SharedString::from(format!("{key}-out")),
                gpui::Animation::new(Duration::from_millis((out - past).max(1))),
                move |d, k| {
                    let p = start + (1. - start) * k;
                    let e = p * p;
                    d.opacity(1. - e).left(px(12. * e))
                },
            )
            .into_any_element()
        }
        Some(_) => div().into_any_element(),
        None => el.into_any_element(),
    }
}

/// The hand that marks what waits on you, waving once per new ask: a few
/// swings about its wrist that die away over the motion token's length.
fn wave(t: &Theme, newest: u64) -> AnyElement {
    let hand = super::icon("icons/hand.svg", t.size.icon_xs, t.extra.waits);
    if super::motion::reduced_motion() {
        return hand.into_any_element();
    }
    hand.with_animation(
        SharedString::from(format!("needs-wave-{newest}")),
        gpui::Animation::new(Duration::from_millis(super::motion::played(t.motion_ms * 3))),
        |svg, k| {
            // Up to about 14° either way (radians: a percentage can't swing back).
            let swing = (k * std::f32::consts::TAU * 2.).sin() * (1. - k) * 0.25;
            svg.with_transformation(gpui::Transformation::rotate(gpui::radians(swing)))
        },
    )
    .into_any_element()
}
