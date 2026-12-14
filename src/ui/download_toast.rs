//! The notice a saved file leaves at the foot of the window: the file's own
//! icon with a green tick, its name, the folder it landed in (in full, so it
//! can be found), and Open, Show in folder and ×. The pointer resting on it
//! keeps it up.

use std::path::Path;

use gpui::{div, prelude::*, Entity, FontWeight, SharedString};

use super::button::Button;
use super::icon;
use crate::state::AppState;
use crate::theme::{self, Theme};

/// The card for the file at `path`; the caller springs it up (`motion::notice`).
pub fn card(t: &Theme, state: &Entity<AppState>, path: &Path) -> gpui::Stateful<gpui::Div> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let folder = path
        .parent()
        .map(|d| d.display().to_string())
        .unwrap_or_default();
    let glyph = super::file_icon::asset(&name, false, &path.to_string_lossy());
    let (holder, opener, revealer, closer) =
        (state.clone(), state.clone(), state.clone(), state.clone());

    theme::popover(t)
        .id("download-notice")
        .w(t.size.notice_w)
        .px(t.space.md)
        .py(t.space.sm)
        .flex()
        .items_center()
        .gap(t.space.md)
        .on_hover(move |held, _, cx| holder.update(cx, |s, cx| s.toast_hold(*held, cx)))
        // The file, ticked: it is saved.
        .child(
            div()
                .relative()
                .flex_none()
                .size(t.size.control)
                .flex()
                .items_center()
                .justify_center()
                .rounded(t.radius.button)
                .bg(t.extra.inset)
                .child(gpui::img(glyph).size(t.size.icon_lg))
                .child(
                    div()
                        .absolute()
                        .right(-t.space.xs)
                        .bottom(-t.space.xs)
                        .rounded(t.radius.pill)
                        .bg(t.colors.surface)
                        .child(icon("icons/circle-check.svg", t.size.icon_xs, t.extra.success)),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(t.text.body_sm)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.colors.text)
                        .truncate()
                        .child(SharedString::from(name)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(t.space.xs)
                        .min_w_0()
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_muted)
                        .child(div().flex_none().child("Saved in"))
                        .child(
                            div()
                                .min_w_0()
                                .font_family(t.font_mono.clone())
                                .truncate()
                                .child(SharedString::from(folder)),
                        ),
                ),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(t.space.xs)
                .child(
                    Button::ghost("toast-open", "Open")
                        .compact()
                        .on_click(move |_, _, cx| opener.update(cx, |s, cx| s.toast_open(cx))),
                )
                .child(
                    Button::secondary("toast-reveal", "Show in folder")
                        .with_icon("icons/folder-open.svg")
                        .compact()
                        .on_click(move |_, _, cx| revealer.update(cx, |s, cx| s.toast_reveal(cx))),
                )
                .child(
                    Button::icon("toast-close", "icons/x.svg", "Dismiss")
                        .compact()
                        .on_click(move |_, _, cx| closer.update(cx, |s, cx| s.toast_dismiss(cx))),
                ),
        )
}
