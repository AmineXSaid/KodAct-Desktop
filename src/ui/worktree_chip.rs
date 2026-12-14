//! The composer's Worktree chip, beside the project's (`worktree.rs`).
//!
//! In a chat that has its own worktree: the branch's name; a click opens its
//! folder. Removing it is in the chat's menu and the command palette.
//! Before a chat starts, whether it gets one is set in the setup chip's
//! menu (`setup_chip.rs`); each project remembers the setting.

use gpui::{div, prelude::*, Entity, IntoElement, SharedString};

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
        // What waits in it, said quietly after the name ("3 to commit").
        let pending = s.wt_status.get(&id).cloned();
        let waits = pending.as_ref().and_then(|p| {
            if p.dirty > 0 {
                Some(format!("{} to commit", p.dirty))
            } else if p.ahead > 0 {
                Some(format!("{} ahead", p.ahead))
            } else {
                None
            }
        });
        let said = pending.map(|p| p.summary(&wt.base));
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
                .children(waits.filter(|_| !narrow).map(|w| {
                    div()
                        .flex_none()
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_muted)
                        .child(w)
                }))
                .tooltip(move |window, cx| {
                    let held = said.as_deref().map(|w| format!(" {w}.")).unwrap_or_default();
                    gpui::component::tooltip::Tooltip::new(format!(
                        "Works in its own worktree, on {branch}.{held} Click to open its folder; \
                         commit, push and merge it from the Session panel."
                    ))
                    .build(window, cx)
                })
                .on_click(move |_, _, cx| {
                    state.update(cx, |s, cx| s.open_chat_folder(id, cx));
                })
                .into_any_element(),
        );
    }
    // Before it starts, the switch is in the setup chip's menu.
    None
}
