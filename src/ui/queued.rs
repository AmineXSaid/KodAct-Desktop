//! Docked rows above the composer holding messages sent while KodAct works:
//! one slim row each, with its place in the queue, its words, "Sends after
//! KodAct finishes", and **Send now**, **Edit** and **Remove**.

use gpui::{div, img, prelude::*, px, AnyElement, Entity, FontWeight, ObjectFit, SharedString};

use super::button::Button;
use super::icon;
use crate::attach::Attachment;
use crate::state::{AppState, Queued};
use crate::theme::Theme;

pub fn render(
    t: &Theme,
    state: &Entity<AppState>,
    chat: usize,
    queued: &[Queued],
    // Under the goal's tab: square at the top, so the two stack as one.
    under_tab: bool,
) -> AnyElement {
    if queued.is_empty() {
        return div().into_any_element();
    }
    let subtitle = if queued.len() == 1 {
        "Sends after KodAct finishes"
    } else {
        "Send in order after KodAct finishes"
    };
    // A tray on the box's top edge (Signal), a step in from its sides and a
    // shade under the box, open at its foot: a slim row per message.
    div()
        .flex_none()
        .w_full()
        .bg(t.extra.composer_bg)
        .border_1()
        .border_b_0()
        .border_color(t.extra.composer_edge)
        .when(!under_tab, |d| d.rounded_t(t.size.composer_radius))
        .overflow_hidden()
        .flex()
        .flex_col()
        .children(
            queued
                .iter()
                .enumerate()
                .map(|(i, q)| row(t, state, chat, q, i + 1, subtitle)),
        )
        .into_any_element()
}

fn row(
    t: &Theme,
    state: &Entity<AppState>,
    chat: usize,
    q: &Queued,
    n: usize,
    subtitle: &'static str,
) -> AnyElement {
    let id = |name: &str| SharedString::from(format!("queued-{name}-{}", q.uuid));
    let (send_now, edit, remove) = (state.clone(), state.clone(), state.clone());
    let (uuid_send, uuid_edit, uuid_remove) = (q.uuid.clone(), q.uuid.clone(), q.uuid.clone());
    let text = q.text.trim();
    let preview_text = if text.is_empty() {
        format!(
            "{} attachment{}",
            q.attachments.len(),
            if q.attachments.len() == 1 { "" } else { "s" }
        )
    } else {
        text.lines().next().unwrap_or_default().to_string()
    };

    div()
        .flex()
        .items_center()
        .gap(t.space.md)
        .h(px(36.))
        .pl(t.space.md)
        .pr(t.space.sm)
        .when(n > 1, |d| d.border_t_1().border_color(t.colors.border))
        .text_size(t.text.body_sm)
        .text_color(t.colors.text_muted)
        // The place in the queue, as a small cap.
        .child(
            div()
                .flex_none()
                .size(px(18.))
                .rounded(t.radius.small)
                .bg(t.colors.surface)
                .border_1()
                .border_color(t.extra.border_strong)
                .flex()
                .items_center()
                .justify_center()
                .font_family(t.font_mono.clone())
                .text_size(t.text.caption)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.colors.text_strong)
                .child(n.to_string()),
        )
        .when(!q.attachments.is_empty(), |d| {
            d.child(attachment_tiles(t, &q.attachments))
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(t.colors.text_strong)
                .child(preview_text),
        )
        .child(
            div()
                .flex_none()
                .whitespace_nowrap()
                .text_size(t.text.caption)
                .text_color(t.colors.text_subtle)
                .child(subtitle),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(2.))
                .child(
                    Button::ghost(id("send"), "Send now")
                        .compact()
                        .on_click(move |_, _, app| {
                            send_now.update(app, |s, cx| {
                                s.send_queued_now(chat, uuid_send.clone(), cx)
                            });
                        }),
                )
                .child(
                    Button::ghost(id("edit"), "Edit")
                        .compact()
                        .on_click(move |_, window, app| {
                            edit.update(app, |s, cx| {
                                s.remove_queued(chat, uuid_edit.clone(), true, cx)
                            });
                            window.dispatch_action(Box::new(super::FocusComposer), app);
                        }),
                )
                .child(
                    Button::icon(id("remove"), "icons/trash.svg", "Remove")
                        .compact()
                        .animated(false)
                        .on_click(move |_, _, app| {
                            remove.update(app, |s, cx| {
                                s.remove_queued(chat, uuid_remove.clone(), false, cx)
                            })
                        }),
                ),
        )
        .into_any_element()
}

fn attachment_tiles(t: &Theme, attachments: &[Attachment]) -> AnyElement {
    const MAX_TILES: usize = 2;
    let extra = attachments.len().saturating_sub(MAX_TILES);
    let tile = |a: &Attachment| {
        let thumb = match super::attachments::thumbnail(a) {
            Some(image) => img(image)
                .size_full()
                .rounded(t.radius.compact)
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => icon(a.icon(), t.size.icon_xs, t.colors.text_muted).into_any_element(),
        };
        div()
            .flex_none()
            .size(px(28.))
            .rounded(t.radius.compact)
            .border_1()
            .border_color(t.colors.border)
            .bg(t.extra.sunk)
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .child(thumb)
    };

    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.))
        .pt(px(2.))
        .children(attachments.iter().take(MAX_TILES).map(tile))
        .when(extra > 0, |d| {
            d.child(
                div()
                    .flex_none()
                    .h(px(28.))
                    .min_w(px(28.))
                    .px(px(5.))
                    .rounded(t.radius.compact)
                    .border_1()
                    .border_color(t.colors.border)
                    .bg(t.extra.sunk)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(t.text.caption)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.colors.text_muted)
                    .child(format!("+{extra}")),
            )
        })
        .into_any_element()
}
