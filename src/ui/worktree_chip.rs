//! The composer's Worktree chip, beside the project's (`worktree.rs`).
//!
//! - Before a chat's first message, in a git project: a toggle (a branch
//!   icon while off, "Worktree" in words while on). On, the chat
//!   gets its own worktree and branch as it starts, so it never edits the
//!   files another chat is working on. Each project remembers the setting.
//! - In a chat that has one: the branch's name; a click opens its folder.
//!   Removing it is in the chat's menu and the command palette.

use gpui::{accesskit, div, prelude::*, Entity, IntoElement, SharedString};

use super::icon;
use crate::state::AppState;
use crate::theme::Theme;

/// The chip, or None when there is nothing to say: a plain chat, a folder
/// that isn't a repository, a started chat without a worktree.
pub fn chip(
    t: &Theme,
    state: &Entity<AppState>,
    narrow: bool,
    started: bool,
    cx: &gpui::App,
) -> Option<gpui::AnyElement> {
    let s = state.read(cx);
    let state = state.clone();
    if started {
        let id = s.current?;
        let wt = s.chat_worktree(id)?;
        let branch: SharedString = wt.branch.clone().into();
        let short: SharedString = wt.short_branch().to_string().into();
        return Some(
            super::button::selector(t, "worktree-branch", false)
                .min_w_0()
                .flex_shrink(1.)
                .aria_label(SharedString::from(format!("Worktree branch {branch}")))
                .child(icon("icons/git-branch.svg", t.size.icon_sm, t.colors.text_muted))
                .when(!narrow, |d| {
                    d.child(
                        div()
                            .min_w_0()
                            .max_w(t.size.model_name_narrow)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(t.colors.text_muted)
                            .child(short),
                    )
                })
                .tooltip(move |window, cx| {
                    gpui::component::tooltip::Tooltip::new(format!(
                        "Works in its own worktree, on {branch}. Click to open its folder."
                    ))
                    .build(window, cx)
                })
                .on_click(move |_, _, cx| {
                    state.update(cx, |s, cx| s.open_chat_folder(id, cx));
                })
                .into_any_element(),
        );
    }
    if !s.can_worktree(s.current_project) {
        return None;
    }
    let on = s.worktree_next();
    // Off, a quiet icon (the row is full); on, it says so in words.
    let fg = if on { t.colors.primary } else { t.colors.text_muted };
    Some(
        super::button::selector(t, "worktree-toggle", false)
            .flex_none()
            .role(accesskit::Role::CheckBox)
            .aria_label(SharedString::from(if on {
                "Worktree: on"
            } else {
                "Worktree: off"
            }))
            .when(on, |d| d.bg(t.colors.primary_tint))
            .child(icon("icons/git-branch.svg", t.size.icon_sm, fg))
            .when(on && !narrow, |d| {
                d.child(div().whitespace_nowrap().text_color(fg).child("Worktree"))
            })
            .tooltip(move |window, cx| {
                gpui::component::tooltip::Tooltip::new(if on {
                    "On: this chat gets its own worktree and branch, so other chats' edits never meet its own"
                } else {
                    "Off: this chat works in the project's folder. Turn on to give it its own worktree and branch"
                })
                .build(window, cx)
            })
            .on_click(move |_, _, cx| {
                state.update(cx, |s, cx| s.toggle_worktree_next(cx));
            })
            .into_any_element(),
    )
}
