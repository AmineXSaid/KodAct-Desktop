//! The status bar at the foot of the window, as in VS Code: the remote
//! indicator leftmost (`remote_menu.rs`; its quick pick opens above it),
//! then the branch (the open chat's worktree branch, else the project's); on the right the endpoint in use and how fast
//! it last answered, and the terminal's button with its key (the model is
//! chosen in the composer).

use gpui::{div, prelude::*, px, AnyElement, Entity};

use super::icon;
use crate::state::AppState;
use crate::theme::Theme;

pub fn render(
    s: &AppState,
    state: Entity<AppState>,
    picker: Entity<super::remote_menu::RemotePicker>,
    t: &Theme,
) -> AnyElement {
    let (hover, open) = (t.colors.hover, s.terminal_open);
    // The endpoint in use, and its last check's round trip, toned as the
    // model window tones it (never red: a failed one says so in words).
    let endpoint = s.active_profile().map(|p| {
        let (check, _) = crate::health::pair_check(&p.model, s.health.get(&p.name));
        let (dot, ping): (gpui::Hsla, Option<String>) = match check {
            crate::health::Check::Answered { ms, .. } => (
                match crate::health::ping_tone(ms) {
                    crate::health::Tone::Fast => t.extra.success,
                    crate::health::Tone::Fair => t.colors.text_subtle,
                    crate::health::Tone::Slow => t.extra.warning,
                },
                Some(if ms < 1000 {
                    format!("{ms} ms")
                } else {
                    crate::health::ping_text(ms)
                }),
            ),
            crate::health::Check::Failed { .. } | crate::health::Check::Unreachable { .. } => {
                (t.extra.danger, Some("not answering".into()))
            }
            _ => (t.colors.text_subtle, None),
        };
        let words = match ping {
            Some(p_) => format!("{} · {p_}", p.locality()),
            None => p.locality().to_string(),
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(t.space.xs + px(2.))
            .child(div().size(px(6.)).rounded_full().bg(dot))
            .child(words)
    });
    div()
        .relative()
        .flex_none()
        .h(t.size.statusbar)
        .flex()
        .items_center()
        .gap(t.space.md)
        .bg(t.extra.chrome)
        .text_size(t.text.caption)
        .text_color(t.colors.text_muted)
        .child(super::remote_menu::indicator(s, state.clone(), t))
        .when_some(
            shown_branch(
                &s.branch,
                s.current.and_then(|c| s.chat_worktree(c)).map(|w| w.branch.as_str()),
            ),
            |d, (branch, own)| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(t.space.xs)
                        .child(icon(
                            "icons/git-branch.svg",
                            t.size.icon_xs,
                            t.colors.text_muted,
                        ))
                        .child(branch)
                        // How far the project's branch is from its upstream
                        // ("↑1"); a chat's own worktree branch has none.
                        .when(!own, |d| d.children(drift(s))),
                )
            },
        )
        .child(div().flex_1())
        // A downloaded update (`update.rs`): one quiet place that says so,
        // and one press installs it. Nothing shows while it checks or downloads.
        .children(match &s.update {
            crate::update::Status::Ready { release, .. } => Some(
                div()
                    .id("status-update")
                    .map(|d| super::button::reachable(d, &t))
                    .role(gpui::accesskit::Role::Button)
                    .aria_label(gpui::SharedString::from(format!("KodAct {} is ready to install", release.version)))
                    .h(t.size.statusbar - px(4.))
                    .px(t.space.sm)
                    .flex()
                    .items_center()
                    .gap(t.space.xs + px(2.))
                    .rounded(t.radius.small)
                    .cursor_pointer()
                    .text_color(t.colors.primary)
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .hover(move |d| d.bg(hover))
                    .child(icon("icons/refresh-cw.svg", t.size.icon_xs, t.colors.primary))
                    .child(format!("KodAct {} is ready", release.version))
                    // The card again: what's new, and Restart or Later.
                    .on_click({
                        let st = state.clone();
                        move |_, _, cx| {
                            st.update(cx, |s, cx| {
                                s.update_card = !s.update_card;
                                cx.notify();
                            })
                        }
                    }),
            ),
            _ => None,
        })
        .children(endpoint)
        .child(
            div()
                .id("status-terminal")
                .map(|d| super::button::reachable(d, &t))
                .role(gpui::accesskit::Role::Button)
                .aria_label(if open { "Hide the terminal" } else { "Show the terminal" })
                .mr(t.space.sm)
                .h(t.size.statusbar - px(4.))
                .px(t.space.sm)
                .flex()
                .items_center()
                .gap(t.space.xs + px(2.))
                .rounded(t.radius.small)
                .cursor_pointer()
                .when(open, |d| d.bg(hover))
                .hover(move |d| d.bg(hover))
                .when(open, |d| d.text_color(t.colors.text))
                // Hovered, the terminal's prompt plays once.
                .on_hover(super::anim_icon::track("status-terminal"))
                .child(super::anim_icon::anim_icon(
                    "terminal",
                    "status-terminal",
                    t.size.icon_xs,
                    if open {
                        t.colors.text
                    } else {
                        t.colors.text_muted
                    },
                    super::anim_icon::Play::Replay {
                        n: super::anim_icon::hovers("status-terminal"),
                        first: false,
                    },
                ))
                .child("Terminal")
                .tooltip(move |w, cx| {
                    gpui::component::tooltip::Tooltip::new(if open {
                        "Hide the terminal (Ctrl+`)"
                    } else {
                        "Show the terminal (Ctrl+`)"
                    })
                    .build(w, cx)
                })
                .on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(crate::ToggleTerminal), cx)
                }),
        )
        // Always there: the picker draws itself while open and as it leaves.
        .child(gpui::deferred(picker).with_priority(3))
        .into_any_element()
}

/// Under the title bar while the current remote doesn't answer: that it's
/// reconnecting, or why it gave up, with Retry and Close remote connection.
pub fn banner(s: &AppState, state: Entity<AppState>, t: &Theme) -> Option<AnyElement> {
    let r = s.current_remote()?;
    let failed = s
        .remote_failed
        .as_ref()
        .filter(|(target, _)| *target == r.target)
        .map(|(_, why)| why.clone());
    let lost = s
        .remote_lost
        .as_ref()
        .is_some_and(|(target, _)| *target == r.target);
    if failed.is_none() && !lost {
        return None;
    }
    let (bg, fg, text): (gpui::Hsla, gpui::Hsla, gpui::SharedString) = match &failed {
        Some(why) => (
            t.extra.danger_tint,
            t.extra.danger,
            format!("Couldn't reach {}. {why}", r.target.label()).into(),
        ),
        None => (
            t.extra.warning_tint,
            t.extra.warning,
            "Connection lost. Reconnecting…".into(),
        ),
    };
    let (retry, close) = (state.clone(), state);
    Some(
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(t.space.md)
            .px(t.space.lg)
            .py(t.space.xs)
            .bg(bg)
            .border_b_1()
            .border_color(t.colors.border)
            .text_size(t.text.caption)
            .child(icon("icons/triangle-alert.svg", t.size.icon_xs, fg))
            .child(div().flex_1().min_w_0().text_color(fg).child(text))
            .child(
                crate::theme::ghost_button(t, "Retry")
                    .id("remote-retry")
                    .role(gpui::accesskit::Role::Button)
                    .aria_label("Retry")
                    .map(|d| crate::ui::button::reachable(d, t))
                    .on_click(move |_, _, cx| retry.update(cx, |s, cx| s.retry_remote(cx))),
            )
            .child(
                crate::theme::text_button(t, "Close remote connection")
                    .id("remote-banner-close")
                    .role(gpui::accesskit::Role::Button)
                    .aria_label("Close remote connection")
                    .map(|d| crate::ui::button::reachable(d, t))
                    .on_click(move |_, _, cx| close.update(cx, |s, cx| s.close_remote(cx))),
            )
            .into_any_element(),
    )
}

/// The branch the bar names: the open chat's own worktree branch when it
/// works in one (that is where its changes go), else the project's. The
/// flag says it is the chat's own.
fn shown_branch(project: &str, worktree: Option<&str>) -> Option<(String, bool)> {
    match worktree.filter(|b| !b.is_empty()) {
        Some(b) => Some((b.to_string(), true)),
        None => (!project.is_empty()).then(|| (project.to_string(), false)),
    }
}

/// "↑1 ↓2" for the current project's branch against its upstream, when the
/// repository has been read; nothing when level.
fn drift(s: &AppState) -> Option<String> {
    let (_, repo) = s.repo.as_ref().filter(|(id, _)| *id == s.current_project)?;
    let r = repo.as_ref().as_ref()?;
    let d = [(r.ahead, "↑"), (r.behind, "↓")]
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, sign)| format!("{sign}{n}"))
        .collect::<Vec<_>>()
        .join(" ");
    (!d.is_empty()).then_some(d)
}

#[cfg(test)]
mod tests {
    use super::shown_branch;

    #[test]
    fn the_bar_names_the_chats_worktree_branch_first() {
        assert_eq!(
            shown_branch("main", Some("kodact/fix-scroll-a1b2")),
            Some(("kodact/fix-scroll-a1b2".into(), true))
        );
        assert_eq!(shown_branch("main", None), Some(("main".into(), false)));
        assert_eq!(shown_branch("main", Some("")), Some(("main".into(), false)));
        assert_eq!(shown_branch("", None), None);
        assert_eq!(shown_branch("", Some("kodact/x")), Some(("kodact/x".into(), true)));
    }
}
