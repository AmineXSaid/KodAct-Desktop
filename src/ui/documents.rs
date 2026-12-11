//! Documents: every file KodAct made, across your chats, newest first. Each
//! is a row (its mark, its title, its type and the chat it came from) with
//! View, which opens it in the side panel, and Download; nothing is drawn
//! in place until you ask for it. The chat's name opens that chat.

use gpui::{div, prelude::*, px, AnyElement, Entity, FontWeight, SharedString};

use crate::state::{AppState, Block, FileRef, Message};
use crate::theme::Theme;

/// A file in the list: its newest version, the chat that made it, and how
/// many versions that chat holds of it.
pub struct Doc {
    pub file: FileRef,
    pub chat: usize,
    pub chat_title: SharedString,
    pub versions: usize,
}

/// Each file once per chat (its newest version, keyed by where it is, so a
/// file written again, or named two ways, is one row), chats newest first.
pub fn all(s: &AppState) -> Vec<Doc> {
    let mut chats: Vec<_> = s.chats.iter().filter(|c| !c.archived).collect();
    chats.sort_by(|a, b| b.updated.cmp(&a.updated));
    let mut out: Vec<Doc> = vec![];
    for c in chats {
        out.extend(of_chat(&c.messages, c.id, &c.title));
    }
    out
}

/// One chat's files, newest first, each once with its version count.
fn of_chat(messages: &[Message], chat: usize, title: &SharedString) -> Vec<Doc> {
    let mut out: Vec<Doc> = vec![];
    // Each file's key, and the contents seen of it (newest first), to count
    // versions the way the side panel steps them.
    let mut seen: Vec<(String, FileRef)> = vec![];
    for m in messages.iter().rev() {
        let Message::Assistant { blocks } = m else {
            continue;
        };
        for b in blocks.iter().rev() {
            let Block::File(f) = b else { continue };
            let key = crate::doc_versions::file_key(f);
            match out
                .iter_mut()
                .find(|d| crate::doc_versions::same_file(&d.file, f))
            {
                Some(d) => {
                    let last = seen.iter().rev().find(|(k, _)| *k == key).map(|(_, f)| f);
                    if last.is_none_or(|l| l.content != f.content || l.bytes.as_deref() != f.bytes.as_deref()) {
                        d.versions += 1;
                    }
                }
                None => out.push(Doc {
                    file: f.clone(),
                    chat,
                    chat_title: title.clone(),
                    versions: 1,
                }),
            }
            seen.push((key, f.clone()));
        }
    }
    out
}

pub fn render(t: &Theme, state: &Entity<AppState>, s: &AppState, scale: f32) -> AnyElement {
    let files = all(s);
    let open = s.doc.as_ref().map(|d| (d.name.clone(), d.path.clone()));
    let count = files.len();
    let hover = t.colors.hover;
    let list = files.into_iter().enumerate().map(|(i, doc)| {
        let Doc { file: f, chat, chat_title: title, versions } = doc;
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
                            // A file written more than once: one row, and how
                            // many versions it has (the panel steps them).
                            .when(versions > 1, |d| {
                                d.child("·").child(
                                    div()
                                        .flex_none()
                                        .child(format!("{versions} versions")),
                                )
                            })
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

#[cfg(test)]
mod tests {
    use super::*;

    fn card(path: &str, content: &str) -> Block {
        Block::File(FileRef {
            name: path.rsplit('/').next().unwrap().into(),
            path: Some(path.into()),
            content: content.into(),
            bytes: None,
        })
    }

    #[test]
    fn a_file_written_again_is_one_row_with_its_versions() {
        let messages = vec![
            Message::Assistant { blocks: vec![card("/p/v.html", "<h1>A</h1>"), card("/p/can.html", "x")] },
            Message::Assistant { blocks: vec![card("/p/./v.html", "<h1>B</h1>")] },
            // The same content shown again is not a new version.
            Message::Assistant { blocks: vec![card("/p/v.html", "<h1>B</h1>")] },
        ];
        let docs = of_chat(&messages, 7, &"Chat".into());
        assert_eq!(docs.len(), 2);
        assert_eq!(docs[0].file.content.as_ref(), "<h1>B</h1>");
        assert_eq!(docs[0].versions, 2);
        assert_eq!(docs[1].versions, 1);
        assert!(docs.iter().all(|d| d.chat == 7));
    }
}
