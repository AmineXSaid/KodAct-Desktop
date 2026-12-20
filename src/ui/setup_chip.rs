//! The composer's setup chip: one chip for how the next turn runs, in place
//! of three. It says the mode and the reasoning level ("Accept edits · High"),
//! and "Worktree" when the chat will get its own. Its menu holds all three:
//! the modes (`mode_menu`), the reasoning levels (`reasoning_menu`) and,
//! before a chat starts in a git project, the worktree switch
//! (`worktree.rs`). The menu stays open while you set them; a press outside
//! it or Esc closes it. Shift+Tab still cycles the mode.

use gpui::{accesskit, div, prelude::*, px, App, Entity, FontWeight, IntoElement, SharedString};

use super::icon;
use crate::modes::ModeId;
use crate::state::AppState;
use crate::theme::Theme;
use crate::ui::scroll_cue::{Cue as _, Ground};

/// What the chip says: the mode's short name, then the reasoning level
/// when the model's is known.
pub fn summary(mode: ModeId, effort: Option<&str>) -> String {
    match effort {
        Some(e) => format!("{} · {e}", mode.short()),
        None => mode.short().to_string(),
    }
}

/// The chip. `started`: the chat has begun, so its worktree is settled (the
/// branch chip says it). `skip` says a click is the one that just closed
/// the menu, so it doesn't reopen it.
pub fn trigger(
    t: &Theme,
    state: &Entity<AppState>,
    narrow: bool,
    started: bool,
    cx: &App,
    skip: impl Fn(&gpui::ClickEvent, &mut App) -> bool + 'static,
) -> impl IntoElement {
    let s = state.read(cx);
    let (mode, open) = (s.mode, s.modes_open);
    let caps = s.chat_caps();
    // The CLI, named when it isn't KodAct's own.
    let agent = s.chat_agent();
    let other = (agent != crate::agents::AgentKind::Kodact).then(|| agent.label());
    let effort = super::reasoning_menu::chip_label(s).filter(|_| caps.thinking_budget);
    // Narrow, the mode alone: the level is in the menu.
    let words: SharedString =
        summary(mode, effort.as_deref().filter(|_| !narrow)).into();
    let worktree = !started && s.can_worktree(s.current_project) && s.worktree_next();
    // Muted ink; the louder modes keep their tint.
    let fg = match mode {
        ModeId::AcceptEdits | ModeId::Manual | ModeId::DontAsk => t.colors.text_muted,
        _ => super::mode_menu::tint(t, mode).unwrap_or(t.colors.text_muted),
    };
    let named: SharedString = format!(
        "Setup: {}{}{}{}",
        other.map(|a| format!("{a}, ")).unwrap_or_default(),
        mode.label(),
        effort.as_ref().map(|e| format!(", reasoning {e}")).unwrap_or_default(),
        if worktree { ", in its own worktree" } else { "" }
    )
    .into();
    let state = state.clone();
    super::button::selector(t, "setup-trigger", open)
        .flex_none()
        .aria_label(named)
        .text_color(fg)
        .children(other.map(|a| {
            div()
                .flex_none()
                .whitespace_nowrap()
                .text_color(t.colors.text)
                .child(a)
        }))
        .child(icon(mode.icon(), t.size.icon_sm, fg))
        .child(div().whitespace_nowrap().child(words))
        // On, the worktree is a tag of its own: a branch on the selected
        // ground (the tooltip and the menu say it in words), so the
        // project's name keeps its room.
        .when(worktree, |d| {
            d.child(
                crate::theme::selected(
                    t,
                    div()
                        .flex()
                        .items_center()
                        .gap(t.space.tight)
                        .px(t.space.xs)
                        .py(px(2.))
                        .rounded(t.radius.small),
                )
                .child(icon("icons/git-branch.svg", t.size.icon_xs, t.colors.text)),
            )
        })
        .child(super::button::chevron(t, open))
        // Not over its own open menu.
        .when(!open, |d| {
            let tip: SharedString = if worktree {
                "Coding CLI, mode, reasoning and worktree. In its own worktree. Shift+Tab cycles the mode."
            } else {
                "Coding CLI, mode, reasoning and worktree. Shift+Tab cycles the mode."
            }
            .into();
            d.tooltip(move |window, cx| {
                gpui::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
            })
        })
        .on_click(move |ev, _, cx| {
            if skip(ev, cx) {
                return;
            }
            state.update(cx, |s, cx| {
                s.modes_open = !s.modes_open;
                // What's installed, for the menu's Coding CLI rows.
                if s.modes_open && !started {
                    s.check_clis(false, cx);
                }
                s.reasoning_open = false;
                s.bypass_warning = false;
                s.picker_open = false;
                s.design_menu = None;
                s.project_menu = false;
                s.context_open = false;
                s.title_menu = None;
                s.title_menu_dismissed = None;
                cx.notify();
            })
        })
}

/// The worktree switch: a row naming what it does, and a check box.
fn worktree_row(t: &Theme, state: &Entity<AppState>, on: bool) -> impl IntoElement {
    let hover = t.colors.hover;
    let state = state.clone();
    div()
        .id("setup-worktree")
        .map(|d| super::button::reachable(d, t))
        .role(accesskit::Role::CheckBox)
        .aria_label("Worktree")
        .aria_toggled(if on { accesskit::Toggled::True } else { accesskit::Toggled::False })
        .mx(px(4.))
        .px(px(8.))
        .py(px(5.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(t.radius.button)
        .cursor_pointer()
        .map(crate::ui::button::press)
        .hover(move |d| d.bg(hover))
        .child(icon("icons/git-branch.svg", t.size.icon_lg, t.colors.text))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_color(t.colors.text_strong)
                        .font_weight(if on { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                        .child("Worktree"),
                )
                .child(div().text_size(t.text.caption).text_color(t.colors.text_subtle).child(if on {
                    "Its own branch and folder, apart from other chats"
                } else {
                    "Works in the project's folder"
                })),
        )
        .child(
            div()
                .size(t.size.icon)
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(t.radius.small)
                .map(|d| {
                    if on {
                        d.bg(t.colors.primary)
                            .child(icon("icons/check.svg", t.size.icon_xs, t.colors.primary_fg))
                    } else {
                        d.border_1().border_color(t.extra.border_strong)
                    }
                }),
        )
        .on_click(move |_, _, cx| state.update(cx, |s, cx| s.toggle_worktree_next(cx)))
}

/// The menu, above the chip. A press anywhere outside it calls `on_out`.
pub fn menu(
    t: &Theme,
    state: &Entity<AppState>,
    started: bool,
    window: &gpui::Window,
    cx: &App,
    on_out: impl Fn(gpui::Point<gpui::Pixels>, &mut App) + 'static,
    leaving: bool,
) -> impl IntoElement {
    let s = state.read(cx);
    let worktree = (!started && s.can_worktree(s.current_project)).then(|| s.worktree_next());
    let reasoning = s.chat_caps().thinking_budget;
    let rule = || div().mx(px(12.)).my(px(6.)).h(px(1.)).bg(t.colors.border);
    // It opens upward from its chip and is kept inside the window: moved
    // down when the chip sits high, and scrolling when the window is short.
    let menu = crate::theme::fit_window(div().id("setup-menu"), window, t, t.size.viewport_margin, None)
        .when(!leaving, |d| d.on_mouse_down_out(move |ev, _, cx| on_out(ev.position, cx)))
        .relative()
        .w(px(380.))
        .pt(px(6.))
        .pb(px(6.))
        .bg(t.colors.surface)
        .border_1()
        .border_color(t.colors.border)
        .rounded(t.radius.card)
        .shadow(t.elevation_popover())
        .occlude()
        .text_size(t.text.body_sm)
        // Before a chat begins, which CLI runs it; fixed after.
        .when(!started, |d| d.child(super::cli_menu::section(t, state, cx)).child(rule()))
        .child(super::mode_menu::section(t, state, cx))
        .when(reasoning, |d| {
            d.child(rule()).child(super::reasoning_menu::section(t, state, cx))
        })
        .when_some(worktree, |d, on| d.child(rule()).child(worktree_row(t, state, on)))
        .cued(Ground::popover(t), t);
    // Above its chip, opening from the chip's left edge as the composer's
    // other menus do, so it never spills over the sidebar.
    div().absolute().top_0().left_0().child(
        gpui::deferred(
            gpui::anchored()
                .anchor(gpui::Anchor::BottomLeft)
                .snap_to_window_with_margin(t.size.viewport_margin)
                .child(div().pb(px(8.)).child(super::motion::composer_menu(menu, "setup", 0., leaving, t))),
        )
        .with_priority(2),
    )
}

#[cfg(test)]
mod tests {
    use super::summary;
    use crate::modes::ModeId;

    #[test]
    fn the_chip_says_the_mode_then_the_level() {
        assert_eq!(summary(ModeId::AcceptEdits, Some("High")), "Accept edits · High");
        assert_eq!(summary(ModeId::Manual, Some("Auto")), "Manual · Auto");
        assert_eq!(summary(ModeId::Bypass, None), "Dangerous");
        assert_eq!(summary(ModeId::Plan, Some("No reasoning")), "Plan · No reasoning");
    }
}
