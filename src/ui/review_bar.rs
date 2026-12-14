//! The review bar: while comments you left on lines of a change wait, a
//! 34px strip in the dock (under the goal strip) says how many and where,
//! and that they go with your next message; Send now sends them on their
//! own, Discard drops them. It rises 4px as it first shows (200ms, out).

use std::time::Duration;

use gpui::{div, prelude::*, px, AnimationExt as _, AnyElement, Entity, FontWeight, SharedString};

use super::button::Button;
use super::icon;
use crate::state::{AppState, LineComment};
use crate::theme::Theme;

/// "1 comment on markdown.rs", "3 comments on 2 files".
pub fn summary(comments: &[&LineComment]) -> (String, String) {
    let n = comments.len();
    let mut files: Vec<&str> = comments.iter().map(|c| c.file.as_ref()).collect();
    files.sort_unstable();
    files.dedup();
    let count = format!("{n} comment{}", if n == 1 { "" } else { "s" });
    let place = match files.as_slice() {
        [one] => one.rsplit(['/', '\\']).next().unwrap_or(one).to_string(),
        many => format!("{} files", many.len()),
    };
    (count, place)
}

pub fn render(t: &Theme, state: &Entity<AppState>, chat: usize, comments: &[&LineComment]) -> AnyElement {
    let (count, place) = summary(comments);
    let (send, drop) = (state.clone(), state.clone());
    let bar = div()
        .relative()
        .flex()
        .items_center()
        .gap(t.space.sm)
        .h(px(34.))
        .w_full()
        .px(t.space.md)
        .bg(t.extra.composer_bg)
        .border_1()
        .border_b_0()
        .border_color(t.extra.composer_edge)
        .rounded_t(t.size.composer_radius)
        .text_size(t.size.text_small)
        .text_color(t.colors.text_muted)
        .child(icon("icons/pencil.svg", t.size.icon_xs, t.colors.text_muted))
        .child(
            div()
                .flex()
                .items_center()
                .gap(t.space.xs)
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .child(div().font_weight(FontWeight::MEDIUM).text_color(t.colors.text_strong).child(count))
                .child(format!("on {place} · goes with your next message")),
        )
        .child(div().flex_1())
        .child(
            Button::ghost("review-send", "Send now")
                .compact()
                .on_click(move |_, _, app| send.update(app, |s, cx| s.send_comments(cx))),
        )
        .child(
            Button::ghost("review-discard", "Discard")
                .compact()
                .on_click(move |_, _, app| drop.update(app, |s, cx| s.discard_comments(chat, cx))),
        );
    let key = format!("review-bar-{chat}");
    let rise = super::motion::played(t.motion_ms);
    match super::motion::first_seen(&key, rise) {
        Some(at) if !super::motion::reduced_motion() => {
            let gone = (at.elapsed().as_millis() as u64).min(rise);
            let start = gone as f32 / rise.max(1) as f32;
            bar.with_animation(
                SharedString::from(key),
                gpui::Animation::new(Duration::from_millis((rise - gone).max(1))),
                move |d, k| {
                    let e = super::motion::ease_out(start + (1. - start) * k);
                    d.opacity(e).top(px(4. * (1. - e)))
                },
            )
            .into_any_element()
        }
        _ => bar.into_any_element(),
    }
}

#[cfg(test)]
mod tests {
    use super::summary;
    use crate::state::{DiffKind, LineComment};

    fn c(file: &str) -> LineComment {
        LineComment {
            chat: 1,
            msg: 0,
            block: 0,
            line: 0,
            file: file.to_string().into(),
            code: "let x = 1;".into(),
            kind: DiffKind::Add,
            body: "Why?".into(),
            lines: None,
        }
    }

    #[test]
    fn it_counts_comments_and_files() {
        let (a, b) = (c("src/ui/markdown.rs"), c("src/ui/chat_view.rs"));
        assert_eq!(summary(&[&a]), ("1 comment".into(), "markdown.rs".into()));
        assert_eq!(summary(&[&a, &a, &b]), ("3 comments".into(), "2 files".into()));
    }

    #[test]
    fn a_comment_quotes_its_file_line_and_words() {
        let q = c("src/ui/markdown.rs").quoted();
        assert!(q.contains("`src/ui/markdown.rs`"));
        assert!(q.contains("+let x = 1;"));
        assert!(q.ends_with("> Why?"));
    }
}
