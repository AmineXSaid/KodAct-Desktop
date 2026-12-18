//! Lines picked in a file in the side panel, put to the chat, as in Claude
//! Code's file view: select code in the editor and a small bar by the
//! selection offers **Attach as context** and **Add comment**; a right-click
//! offers the same at the top of the editor's menu, over Cut, Copy, Paste
//! and Select all.
//!
//! - Attach as context puts the lines in the composer as a Code card
//!   (`attach::code_selection`): the file, its line range and the text,
//!   read whole with your next message.
//! - Add comment opens a box by the selection; what you write waits with the
//!   chat's other comments (`review_bar.rs`) and goes with your next message,
//!   quoting the file, the lines and the code (`LineComment::on_lines`).
//!
//! The editor itself is `text_editor.rs`; this file holds what is drawn over
//! it and the arithmetic of a selection's lines.

use std::ops::Range;
use std::rc::Rc;

use gpui::{div, prelude::*, px, AnyElement, App, Pixels, Point, SharedString, Window};

use super::button::Button;
use super::icon;
use crate::theme::Theme;
use crate::ui::scroll_cue::{Cue as _, Ground};

/// What a choice over a selection does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Attach,
    Comment,
    Cut,
    Copy,
    Paste,
    SelectAll,
}

/// Runs a choice; the editor view owns what it does.
pub type OnAct = Rc<dyn Fn(Act, &mut Window, &mut App)>;

/// Lines picked in a file: where, which lines, and the text itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    /// The file as the chat names it: its path in the project, else its name.
    pub file: String,
    /// First and last line, counted from 1.
    pub lines: (usize, usize),
    pub text: String,
}

/// The lines a selection (UTF-8 byte offsets into `text`) covers, first and
/// last, counted from 1. None for an empty selection. A selection that ends
/// at the very start of a line (a whole line picked, newline and all) ends on
/// the line before.
pub fn line_span(text: &str, range: Range<usize>) -> Option<(usize, usize)> {
    let (start, end) = (range.start.min(range.end), range.start.max(range.end));
    if start == end {
        return None;
    }
    let lines_before = |at: usize| {
        let at = at.min(text.len());
        text.as_bytes()[..at]
            .iter()
            .filter(|b| **b == b'\n')
            .count()
    };
    let first = lines_before(start) + 1;
    let ends_at_line_start = text.as_bytes().get(end.saturating_sub(1)) == Some(&b'\n');
    let last_end = if ends_at_line_start { end - 1 } else { end };
    let last = (lines_before(last_end) + 1).max(first);
    Some((first, last))
}

/// The bar by a selection: Attach as context, Add comment. `at` is in the
/// window, under the selection's last line.
pub fn bar(at: Point<Pixels>, on: OnAct, t: &Theme) -> AnyElement {
    let item = |id: &'static str, glyph: &'static str, label: &'static str, act: Act| {
        let on = on.clone();
        let hover = t.colors.hover;
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(t.space.xs + px(2.))
            .h(t.size.menu_row)
            .px(t.space.sm)
            .rounded(t.radius.small)
            .cursor_pointer()
            .map(crate::ui::button::press)
            .whitespace_nowrap()
            .text_color(t.colors.text)
            .hover(move |s| s.bg(hover))
            .child(icon(glyph, t.size.icon_xs, t.colors.text_muted))
            .child(label)
            // Taken on the press, before the editor sees a click elsewhere
            // and lets go of the selection.
            .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                cx.stop_propagation();
                on(act, window, cx);
            })
    };
    let body = crate::theme::popover(t)
        .id("code-pick-bar")
        .flex()
        .items_center()
        .gap(px(2.))
        .text_size(t.text.body_sm)
        .occlude()
        .child(item(
            "code-pick-attach",
            "icons/paperclip.svg",
            "Attach as context",
            Act::Attach,
        ))
        .child(crate::theme::vrule(t).h(t.size.icon_sm))
        .child(item(
            "code-pick-comment",
            "icons/message-square-plus.svg",
            "Add comment",
            Act::Comment,
        ));
    gpui::deferred(
        gpui::anchored()
            .position(at)
            .snap_to_window_with_margin(t.space.sm)
            .child(super::motion::drop_menu(body, "code-pick-bar", false, t)),
    )
    .with_priority(2)
    .into_any_element()
}

/// The right-click menu over the editor: the two choices for a selection
/// first, then the editor's own. Without a selection the first two, Cut and
/// Copy are greyed.
pub fn menu(
    at: Point<Pixels>,
    picked: bool,
    leaving: bool,
    on: OnAct,
    on_close: Rc<dyn Fn(&mut Window, &mut App)>,
    window: &Window,
    t: &Theme,
) -> AnyElement {
    let hover = t.colors.hover;
    let item = |id: &'static str,
                glyph: &'static str,
                label: &'static str,
                keys: SharedString,
                act: Act,
                live: bool| {
        let on = on.clone();
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(t.space.sm)
            .h(t.size.row)
            .px(t.space.md)
            .rounded(t.radius.small)
            .when(live, |d| d.cursor_pointer().hover(move |s| s.bg(hover)))
            .text_color(if live {
                t.colors.text
            } else {
                t.colors.text_subtle
            })
            .child(icon(
                glyph,
                t.size.icon_sm,
                if live {
                    t.colors.text_muted
                } else {
                    t.colors.text_subtle
                },
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(label),
            )
            .child(
                div()
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_subtle)
                    .child(keys),
            )
            .when(live, |d| {
                d.on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                    cx.stop_propagation();
                    on(act, window, cx);
                })
            })
    };
    let key = |k: &str| super::shortcut(k);
    let menu = crate::theme::fit_window(
        crate::theme::popover(t).id("code-pick-menu"),
        window,
        t,
        t.size.viewport_margin,
        None,
    )
    .relative()
    .w(px(232.))
    .occlude()
    .text_size(t.text.body_sm)
    .child(item(
        "code-pick-menu-attach",
        "icons/paperclip.svg",
        "Attach as context",
        SharedString::default(),
        Act::Attach,
        picked,
    ))
    .child(item(
        "code-pick-menu-comment",
        "icons/message-square-plus.svg",
        "Add comment",
        SharedString::default(),
        Act::Comment,
        picked,
    ))
    .child(crate::theme::rule(t).my(t.space.xs))
    .child(item(
        "code-pick-menu-cut",
        "icons/scissors.svg",
        "Cut",
        key("X"),
        Act::Cut,
        picked,
    ))
    .child(item(
        "code-pick-menu-copy",
        "icons/copy.svg",
        "Copy",
        key("C"),
        Act::Copy,
        picked,
    ))
    .child(item(
        "code-pick-menu-paste",
        "icons/clipboard-paste.svg",
        "Paste",
        key("V"),
        Act::Paste,
        true,
    ))
    .child(crate::theme::rule(t).my(t.space.xs))
    .child(item(
        "code-pick-menu-all",
        "icons/scan.svg",
        "Select all",
        key("A"),
        Act::SelectAll,
        true,
    ))
    .on_mouse_down_out(move |_, window, cx| on_close(window, cx))
    .cued(Ground::popover(t), t);
    gpui::deferred(
        gpui::anchored()
            .position(at)
            .snap_to_window_with_margin(t.space.sm)
            .child(super::motion::drop_menu(menu, "code-pick-menu", leaving, t)),
    )
    .with_priority(2)
    .into_any_element()
}

/// The box a comment is written in, by the lines it is on: which lines, the
/// field, Cancel and Comment. Ctrl/⌘ Enter saves, Esc cancels.
pub fn comment_box(
    at: Point<Pixels>,
    pick: &Pick,
    field: &gpui::Entity<gpui::component::input::TextareaState>,
    on_save: Rc<dyn Fn(&mut Window, &mut App)>,
    on_cancel: Rc<dyn Fn(&mut Window, &mut App)>,
    t: &Theme,
) -> AnyElement {
    let short = pick
        .file
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(&pick.file)
        .to_string();
    let (cancel, cancel_key, save) = (on_cancel.clone(), on_cancel, on_save);
    let body = crate::theme::popover(t)
        .id("code-pick-comment")
        .w(px(320.))
        .flex()
        .flex_col()
        .gap(t.space.sm)
        .p(t.space.md)
        .occlude()
        .child(
            div()
                .flex()
                .items_center()
                .gap(t.space.xs + px(2.))
                .min_w_0()
                .text_size(t.text.caption)
                .text_color(t.colors.text_muted)
                .child(icon(
                    "icons/message-square-plus.svg",
                    t.size.icon_xs,
                    t.colors.text_muted,
                ))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(format!(
                            "{short} · {}",
                            crate::attach::lines_word(pick.lines)
                        )),
                ),
        )
        .child(
            div()
                .min_h(px(52.))
                .text_size(t.text.body_sm)
                .child(gpui::component::input::Textarea::new(field).appearance(false)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(t.space.sm)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_subtle)
                        .child("Goes with your next message"),
                )
                .child(
                    Button::ghost("code-pick-comment-cancel", "Cancel")
                        .compact()
                        .on_click(move |_, window, cx| cancel(window, cx)),
                )
                .child(
                    Button::primary("code-pick-comment-save", "Comment")
                        .compact()
                        .on_click(move |_, window, cx| save(window, cx)),
                ),
        )
        // It stays open while you look elsewhere; Esc or Cancel closes it.
        .on_key_down(move |ev, window, cx| {
            if ev.keystroke.key == "escape" {
                cx.stop_propagation();
                cancel_key(window, cx);
            }
        });
    gpui::deferred(
        gpui::anchored()
            .position(at)
            .snap_to_window_with_margin(t.space.sm)
            .child(super::motion::drop_menu(
                body,
                "code-pick-comment",
                false,
                t,
            )),
    )
    .with_priority(2)
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::line_span;

    const TEXT: &str = "fn main() {\n    let x = 1;\n    println!(\"{x}\");\n}\n";

    #[test]
    fn an_empty_selection_picks_no_lines() {
        assert_eq!(line_span(TEXT, 5..5), None);
    }

    #[test]
    fn a_selection_inside_one_line_is_that_line() {
        let at = TEXT.find("let").unwrap();
        assert_eq!(line_span(TEXT, at..at + 3), Some((2, 2)));
        assert_eq!(line_span(TEXT, 0..2), Some((1, 1)));
    }

    #[test]
    fn a_selection_across_lines_spans_them() {
        let (a, b) = (TEXT.find("let").unwrap(), TEXT.find("println").unwrap() + 4);
        assert_eq!(line_span(TEXT, a..b), Some((2, 3)));
        // Picked backwards (dragged upward), the same lines.
        assert_eq!(line_span(TEXT, b..a), Some((2, 3)));
    }

    #[test]
    fn whole_lines_with_their_newline_end_on_the_last_of_them() {
        let second = TEXT.find("    let").unwrap();
        let third = TEXT.find("    println").unwrap();
        // Line 2 whole, its newline included: the caret sits at line 3's start.
        assert_eq!(line_span(TEXT, second..third), Some((2, 2)));
        // Everything: lines 1 to 4 (the last newline ends line 4).
        assert_eq!(line_span(TEXT, 0..TEXT.len()), Some((1, 4)));
    }

    #[test]
    fn offsets_past_the_end_are_held_to_it() {
        assert_eq!(line_span("ab", 0..10), Some((1, 1)));
    }
}
