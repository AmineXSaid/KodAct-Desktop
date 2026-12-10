//! Documents: every file KodAct made, across your chats, newest first. Each
//! is a row (its mark, its title, its type and the chat it came from) with
//! View, which opens it in the side panel, and Download; nothing is drawn
//! in place until you ask for it. The chat's name opens that chat.

use gpui::{div, prelude::*, px, AnyElement, Entity, FontWeight, SharedString};

use crate::state::{AppState, Block, FileRef, Message};
use crate::theme::Theme;

/// Each file once (its newest version), with the chat that made it.
pub fn all(s: &AppState) -> Vec<(FileRef, usize, SharedString)> {
    let mut chats: Vec<_> = s.chats.iter().filter(|c| !c.archived).collect();
    chats.sort_by(|a, b| b.updated.cmp(&a.updated));
    let mut out: Vec<(FileRef, usize, SharedString)> = vec![];
    for c in chats {
        for m in c.messages.iter().rev() {
            let Message::Assistant { blocks } = m else {
                continue;
            };
            for b in blocks.iter().rev() {
                if let Block::File(f) = b {
                    if !out
                        .iter()
                        .any(|(o, _, _)| o.name == f.name && o.path == f.path)
                    {
                        out.push((f.clone(), c.id, c.title.clone()));
                    }
                }
            }
        }
    }
    out
}

pub fn render(t: &Theme, state: &Entity<AppState>, s: &AppState, scale: f32) -> AnyElement {
    let files = all(s);
    let open = s.doc.as_ref().map(|d| (d.name.clone(), d.path.clone()));
    let count = files.len();
    let hover = t.colors.hover;
    let list = files.into_iter().enumerate().map(|(i, (f, chat, title))| {
        let is_open = open
            .as_ref()
            .is_some_and(|(n, p)| *n == f.name && *p == f.path);
        let (go_chat, view, view_row) = (state.clone(), state.clone(), state.clone());
        let (to_view, to_view_row) = (f.clone(), f.clone());
        let key = format!("documents-{i}");
        let mark: AnyElement = match f.office() {
            Some(kind) => super::file_mark::render(kind, 24., scale),
            None if crate::diagram::extract_svg(&f.content).is_some() => {
                super::icon("icons/network.svg", t.size.icon, t.colors.sky).into_any_element()
            }
            None => gpui::img(super::file_icon::asset(
                &f.name,
                false,
                f.path.as_deref().unwrap_or(&f.name),
            ))
            .flex_none()
            .size(px(20.))
            .into_any_element(),
        };
        div()
            .id(("document-row", i))
            .flex()
            .items_center()
            .gap(t.space.md)
            .px(t.space.md)
            .py(t.space.sm)
            .rounded(t.radius.card)
            .border_1()
            .border_color(t.colors.border)
            .bg(t.colors.surface)
            .cursor_pointer()
            .when(is_open, |d| crate::theme::selected(t, d))
            .when(!is_open, |d| d.hover(move |st| st.bg(hover)))
            .child(
                div()
                    .w(px(28.))
                    .flex_none()
                    .flex()
                    .justify_center()
                    .child(mark),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.colors.text_strong)
                            .child(f.title()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(t.space.xs)
                            .min_w_0()
                            .text_size(t.text.caption)
                            .text_color(t.colors.text_subtle)
                            .child(div().flex_none().child(f.kind()))
                            .child("·")
                            .child(
                                div()
                                    .id(("document-chat", i))
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .cursor_pointer()
                                    .hover(|d| d.underline())
                                    .child(format!("From \u{201c}{title}\u{201d}"))
                                    .on_click(move |_, _, cx| {
                                        cx.stop_propagation();
                                        go_chat.update(cx, |s, cx| s.open_chat(chat, cx))
                                    }),
                            ),
                    ),
            )
            .child(
                crate::theme::ghost_button(t, if is_open { "Viewing" } else { "View" })
                    .id(("document-view", i))
                    .role(gpui::accesskit::Role::Button)
                    .aria_label(if is_open { "Viewing" } else { "View" })
                    .map(|d| crate::ui::button::reachable(d, t))
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        let f = to_view.clone();
                        view.update(cx, |s, cx| s.open_doc(f, cx))
                    }),
            )
            .child(super::file_card::download_button(
                &f,
                &key,
                state.clone(),
                t,
            ))
            .on_click(move |_, _, cx| {
                let f = to_view_row.clone();
                view_row.update(cx, |s, cx| s.open_doc(f, cx))
            })
            .into_any_element()
    });
    div()
        .id("documents")
        .size_full()
        .overflow_y_scroll()
        .flex()
        .justify_center()
        .child(
            div()
                .w_full()
                .max_w(t.size.column)
                .px(t.space.xl)
                .py(t.space.xxl)
                .flex()
                .flex_col()
                .gap(t.space.sm)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(t.space.xs)
                        .child(
                            div()
                                .font_family(t.font_display.clone())
                                .font_weight(t.display_weight)
                                .text_size(t.text.heading_sm + px(4.))
                                .text_color(t.colors.text_strong)
                                .child("Documents"),
                        )
                        .child(
                            div()
                                .text_size(t.text.body)
                                .text_color(t.colors.text_muted)
                                .child(if count == 0 {
                                    "Files KodAct makes in your chats gather here.".to_string()
                                } else {
                                    format!(
                                        "{count} {} KodAct made in your chats, newest first.",
                                        if count == 1 { "file" } else { "files" }
                                    )
                                }),
                        ),
                )
                .when(count == 0, |d| d.child(empty(t, scale)))
                .children(list),
        )
        .into_any_element()
}

/// No files yet: the kinds KodAct makes, what to ask for, and a way to ask.
fn empty(t: &Theme, scale: f32) -> AnyElement {
    use crate::office::Kind;
    div()
        .mt(t.space.lg)
        .flex()
        .flex_col()
        .items_center()
        .gap(t.space.md)
        .px(t.space.xl)
        .py(t.space.xxl)
        .rounded(t.radius.card)
        .border_1()
        .border_color(t.colors.border)
        .bg(t.colors.surface)
        .child(
            div()
                .flex()
                .gap(t.space.md)
                .children([Kind::Docx, Kind::Xlsx, Kind::Pptx, Kind::Pdf].map(|k| super::file_mark::render(k, 28., scale))),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(t.space.xs)
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.colors.text_strong)
                        .child("No documents yet"),
                )
                .child(
                    div()
                        .text_size(t.text.body_sm)
                        .text_color(t.colors.text_muted)
                        .child("Ask for a document, a sheet, a deck or a diagram in any chat."),
                ),
        )
        .child(
            super::button::Button::secondary("documents-new-chat", "New chat")
                .with_icon("icons/plus.svg")
                .on_click(|_, window, cx| window.dispatch_action(Box::new(super::NewChat), cx)),
        )
        .into_any_element()
}
