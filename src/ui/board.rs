//! The board: every chat at work, waiting on you, failed, or done in the
//! last two hours, one row each and the most urgent first (`AppState::board`).
//! A row says where the chat stands (the sidebar's mark), its name, what it
//! is doing or did (the sidebar's second line), its project and worktree
//! branch, and how long its turn has run or how long ago it ended. A click
//! opens the chat.

use gpui::{div, prelude::*, px, AnyElement, Entity, FontWeight, SharedString};

use crate::state::{AppState, ChatStatus};
use crate::theme::Theme;
use crate::ui::scroll_cue::{Cue as _, Ground};

/// A section's caption, by the status of its rows.
fn section(status: ChatStatus) -> &'static str {
    match status {
        ChatStatus::NeedsYou => "Needs you",
        ChatStatus::Working => "Working",
        ChatStatus::Error => "Stopped on an error",
        ChatStatus::Unread => "Ready for review",
        ChatStatus::Idle => "Done",
    }
}

pub fn render(t: &Theme, state: &Entity<AppState>, s: &AppState) -> AnyElement {
    let rows = s.board();
    let count = rows.len();
    let in_section = |caption: &str| rows.iter().filter(|(_, st)| section(*st) == caption).count();
    let hover = t.colors.hover;
    let mut list = div().flex().flex_col().gap(t.space.sm);
    let mut last: Option<&'static str> = None;
    for &(id, status) in &rows {
        let Some(c) = s.chats.iter().find(|c| c.id == id) else { continue };
        // A caption where the kind of row changes.
        let caption = section(status);
        if last != Some(caption) {
            let n = in_section(caption);
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(t.space.xs)
                    .pt(if last.is_some() { t.space.lg } else { t.space.xs })
                    .text_size(t.text.caption)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(match caption {
                        "Working" => t.extra.working,
                        "Ready for review" => t.extra.ready,
                        _ => t.colors.text_muted,
                    })
                    .child(caption)
                    .child(div().text_color(t.colors.text_subtle).child(format!("{n}"))),
            );
            last = Some(caption);
        }
        let project = s.project(c.project).map(|p| p.name.clone()).unwrap_or_default();
        let branch = s.chat_worktree(id).map(|w| w.branch.clone());
        // How long its turn has run, counting; else how long ago it ended.
        let when: AnyElement = match s.turn_started(id) {
            Some(since) if matches!(status, ChatStatus::Working | ChatStatus::NeedsYou) => {
                super::sidebar::ticking(t, since, id)
            }
            _ => div()
                .font_family(t.font_mono.clone())
                .text_size(t.size.text_tiny)
                .text_color(t.colors.text_subtle)
                .child(super::sidebar::ago(super::sidebar::minutes_since(c.updated)))
                .into_any_element(),
        };
        let go = state.clone();
        let place = div()
            .flex()
            .items_center()
            .gap(t.space.xs)
            .min_w_0()
            .text_size(t.text.caption)
            .text_color(t.colors.text_subtle)
            .child(div().flex_none().child(project))
            .children(branch.map(|b| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .min_w_0()
                    .child("·")
                    .child(super::icon("icons/git-branch.svg", t.size.icon_xs, t.colors.text_subtle))
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis_middle()
                            .font_family(t.font_mono.clone())
                            .child(b),
                    )
            }));
        list = list.child(
            div()
                .id(SharedString::from(format!("board-row-{id}")))
                .map(|d| super::button::reachable(d, t))
                .role(gpui::accesskit::Role::Button)
                .aria_label(SharedString::from(format!("{}: {}", c.title, caption)))
                .flex()
                .items_center()
                .gap(t.space.md)
                .px(t.space.md)
                .py(t.space.sm)
                .rounded(t.radius.card)
                .border_1()
                .border_color(if status == ChatStatus::NeedsYou {
                    t.waiting_edge()
                } else {
                    t.colors.border
                })
                .bg(t.colors.surface)
                .cursor_pointer()
                .hover(move |d| d.bg(hover))
                .child(super::sidebar::status_mark(status, id, t))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(t.space.sm)
                                .min_w_0()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(t.colors.text_strong)
                                        .child(c.title.clone()),
                                )
                                .child(div().flex_none().child(when)),
                        )
                        .children(super::sidebar::second_line(s, c, status, t))
                        .child(place),
                )
                .on_click(move |_, _, cx| go.update(cx, |s, cx| s.open_chat(id, cx))),
        );
    }
    let working = s.working_chats();
    div()
        .id("board")
        .size_full()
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
                .gap(t.space.md)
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
                                .child("Board"),
                        )
                        .child(
                            div()
                                .text_size(t.text.body)
                                .text_color(t.colors.text_muted)
                                .child(match (count, working) {
                                    (0, _) => "Chats at work, waiting on you, or done in the last two hours show here.".to_string(),
                                    (_, 0) => "Nothing is running. Chats from the last two hours, newest first.".to_string(),
                                    (_, 1) => "1 chat at work. The ones that need you come first.".to_string(),
                                    (_, n) => format!("{n} chats at work. The ones that need you come first."),
                                }),
                        ),
                )
                .child(list),
        )
        .cued(Ground::flat(t.extra.stage), t)
        .into_any_element()
}
