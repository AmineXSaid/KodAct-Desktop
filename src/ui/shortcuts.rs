//! The keyboard shortcuts sheet (F1, or "Keyboard shortcuts" in the
//! palette): every binding `main.rs` makes, grouped, with its keys drawn
//! for this platform. A test reads `main.rs` and fails when a binding is
//! missing here, so the sheet can't drift from the keymap.

use gpui::{div, prelude::*, px, Entity, FontWeight, IntoElement, SharedString};

use crate::state::AppState;
use crate::theme::{self, Theme};
use crate::ui::scroll_cue::{Cue as _, Ground};

/// (keystroke as bound in `main.rs`, what it does, its group).
pub const SHORTCUTS: &[(&str, &str, &str)] = &[
    ("secondary-k", "Search files, chats and commands", "General"),
    ("f1", "Keyboard shortcuts", "General"),
    ("secondary-,", "Settings", "General"),
    ("secondary-shift-l", "Light or dark theme", "General"),
    ("secondary-b", "Show or hide the sidebar", "General"),
    ("secondary-q", "Quit", "General"),
    ("secondary-n", "New chat", "Chats"),
    ("f2", "Rename this chat (in a sheet: edit the picked cell)", "Chats"),
    ("secondary-shift-p", "Projects", "Chats"),
    ("secondary-shift-b", "Board: every chat at work", "Chats"),
    ("secondary-shift-r", "Rules and memory", "Chats"),
    ("secondary-shift-d", "Design: start from the library", "Chats"),
    ("secondary-shift-i", "Install a skill", "General"),
    ("secondary-l", "Focus the composer", "Conversation"),
    ("secondary-u", "Attach files and images", "Conversation"),
    ("secondary-shift-t", "This turn's tasks", "Conversation"),
    ("secondary-j", "What needs you: every ask, answered in place", "Chats"),
    ("secondary-shift-m", "The project map", "Chats"),
    (
        "secondary-alt-o",
        "Remote: WSL, SSH host or container",
        "Chats",
    ),
    ("alt-left", "Back to the chat or page you were on", "Chats"),
    ("alt-right", "Forward again", "Chats"),
    ("secondary-[", "Back (also Alt+Left)", "Chats"),
    ("secondary-]", "Forward (also Alt+Right)", "Chats"),
    ("ctrl-`", "Show or hide the terminal", "General"),
    ("ctrl-~", "New terminal", "General"),
    (
        "secondary-shift-e",
        "Side panel: plan, files, browser",
        "Conversation",
    ),
    ("secondary-1", "Side panel: Session", "Conversation"),
    ("secondary-2", "Side panel: Plan", "Conversation"),
    ("secondary-3", "Side panel: Agents", "Conversation"),
    ("secondary-shift-j", "Jump to an agent", "Conversation"),
    ("secondary-alt-f", "Agents panel: full view", "Conversation"),
    ("secondary-alt-c", "Copy the shown agent's output", "Conversation"),
    ("secondary-4", "Side panel: Files", "Conversation"),
    ("secondary-5", "Side panel: Browser", "Conversation"),
    ("alt-f", "Open file: full screen, or back", "Conversation"),
    ("secondary-s", "Open file: save your edits", "Conversation"),
    ("secondary-=", "Open file: zoom in", "Conversation"),
    ("secondary-+", "Open file: zoom in", "Conversation"),
    ("secondary--", "Open file: zoom out", "Conversation"),
    ("secondary-0", "Open file: fit to the panel's width", "Conversation"),
    ("secondary-alt-t", "Open file: thumbnails", "Conversation"),
    ("secondary-g", "Open file: go to a page", "Conversation"),
    (
        "secondary-\\",
        "Side panel beside or below the chat",
        "Conversation",
    ),
    ("secondary-f", "Find in the conversation", "Conversation"),
    (
        "secondary-shift-f",
        "Find in the file beside the chat (else search the chats)",
        "Conversation",
    ),
    (
        "alt-down",
        "The file beside the chat: next page or slide",
        "Conversation",
    ),
    (
        "alt-up",
        "The file beside the chat: previous page or slide",
        "Conversation",
    ),
    ("secondary-end", "Jump to the latest message (in a sheet: its last cell in use)", "Conversation"),
    ("secondary-home", "Open sheet: go to its first cell", "Conversation"),
    ("secondary-shift-home", "Open sheet: select to its first cell", "Conversation"),
    ("secondary-shift-end", "Open sheet: select to its last cell in use", "Conversation"),
    ("secondary-shift-c", "Copy the last reply", "Conversation"),
    ("secondary-/", "Choose a model", "Conversation"),
    ("shift-tab", "Next permission mode", "Conversation"),
    (
        "escape",
        "Stop the reply, or close what's open",
        "Conversation",
    ),
    ("y", "Allow the waiting permission once", "Conversation"),
    ("c", "Allow the waiting permission for this chat", "Conversation"),
    ("a", "Always allow what the permission asks", "Conversation"),
    ("e", "Edit the waiting command before allowing it", "Conversation"),
    ("n", "Deny the waiting permission", "Conversation"),
    ("down", "Inbox: the next ask", "Conversation"),
    ("up", "Inbox: the ask before", "Conversation"),
    ("enter", "Inbox: open the ask's chat", "Conversation"),
    (
        "secondary-shift-x",
        "Stop every agent; the reply goes on",
        "Conversation",
    ),
    ("secondary-alt-x", "Stop the shown agent", "Conversation"),
    ("secondary-=", "Zoom the page in", "Browser"),
    ("secondary--", "Zoom the page out", "Browser"),
    ("secondary-0", "The page at its own size", "Browser"),
    ("f11", "Present the page: it fills the window", "Browser"),
];

pub const GROUPS: [&str; 4] = ["General", "Chats", "Conversation", "Browser"];

/// The keys of a binding as this platform writes them: `Ctrl Shift L`, `⌘⇧L`.
pub fn keys(binding: &str) -> Vec<String> {
    let mac = cfg!(target_os = "macos");
    // `secondary--` is the minus key: the last `-` is the key itself.
    let (mods, minus) = match binding.strip_suffix("--") {
        Some(mods) => (mods, true),
        None => (binding, false),
    };
    mods.split('-')
        .filter(|p| !p.is_empty())
        .chain(minus.then_some("-"))
        .map(|p| match p {
            "secondary" => if mac { "⌘" } else { "Ctrl" }.to_string(),
            "ctrl" => if mac { "⌃" } else { "Ctrl" }.to_string(),
            "shift" => if mac { "⇧" } else { "Shift" }.to_string(),
            "alt" => if mac { "⌥" } else { "Alt" }.to_string(),
            "escape" => "Esc".to_string(),
            "end" => "End".to_string(),
            "tab" => "Tab".to_string(),
            "enter" => "Enter".to_string(),
            "up" => "↑".to_string(),
            "down" => "↓".to_string(),
            k if k.len() == 1 => k.to_uppercase(),
            k => k.to_uppercase(),
        })
        .collect()
}

pub fn keycap(t: &Theme, text: String) -> impl IntoElement {
    super::kbd(t, text)
}

/// The sheet, over a scrim; a click outside or Esc closes it.
pub fn render(t: &Theme, state: &Entity<AppState>, leaving: bool) -> impl IntoElement {
    let mut groups = div().flex().flex_col().gap(t.space.lg);
    for g in GROUPS {
        let mut rows = div().flex().flex_col();
        for (binding, label, _) in SHORTCUTS.iter().filter(|(_, _, group)| *group == g) {
            rows = rows.child(
                div()
                    .flex()
                    .items_center()
                    .gap(t.space.md)
                    .h(t.size.row)
                    .border_b_1()
                    .border_color(t.colors.border)
                    .child(div().flex_1().text_color(t.colors.text).child(*label))
                    .child(
                        div()
                            .flex()
                            .gap(t.space.xs)
                            .children(keys(binding).into_iter().map(|k| keycap(t, k))),
                    ),
            );
        }
        groups = groups.child(
            div()
                .flex()
                .flex_col()
                .gap(t.space.xs)
                .child(
                    div()
                        .text_size(t.text.caption)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.colors.text_subtle)
                        .child(g),
                )
                .child(rows),
        );
    }
    let (close, close_btn) = (state.clone(), state.clone());
    let title: SharedString = "Keyboard shortcuts".into();
    super::motion::backdrop(
        div()
            .id("shortcuts-scrim")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(t.extra.scrim)
            .on_mouse_down(gpui::MouseButton::Left, move |_, _, cx| {
                close.update(cx, |s, cx| {
                    s.shortcuts_open = false;
                    cx.notify();
                })
            })
            .child(super::motion::dialog(
                super::panel_chrome::window(
                    t,
                    theme::popover(t)
                        .id("shortcuts")
                        .occlude()
                        .w(px(460.))
                        .max_h(gpui::relative(0.85))
                        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation()),
                    "shortcuts",
                    title,
                    Some("icons/keyboard.svg"),
                    move |_, _, cx| {
                        close_btn.update(cx, |s, cx| {
                            s.shortcuts_open = false;
                            cx.notify();
                        })
                    },
                    div()
                        .flex()
                        .flex_col()
                        .gap(t.space.lg)
                        .min_h_0()
                        .child(
                            div()
                                .id("shortcuts-list")
                                .flex_1()
                                .min_h_0()
                                // Room for the thumb, clear of the keys.
                                .pr(t.space.md)
                                .child(groups)
                                .cued(Ground::flat(t.colors.surface), t),
                        )
                        .child(
                            div()
                                .text_size(t.text.caption)
                                .text_color(t.colors.text_subtle)
                                .child(
                                    "Every command is also in the palette, with or without a shortcut.",
                                ),
                        ),
                    vec![],
                ),
                "shortcuts",
                leaving,
                t,
            )),
        "shortcuts",
        t.extra.scrim,
        leaving,
        t,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `KeyBinding::new("…"` in main.rs is on the sheet, and the sheet
    /// shows nothing main.rs doesn't bind.
    /// Every action of the plan and the agents (the side panel's Plan and
    /// Agents tabs, the jumper, Stop, Stop all, Copy output and Full view) is
    /// bound to keys and also reachable from the command palette.
    #[test]
    fn every_agent_action_has_keys_and_a_palette_entry() {
        let main = include_str!("../main.rs");
        let palette = include_str!("command_palette.rs");
        for action in [
            "ShowPlanView",
            "ShowAgentsView",
            "ToggleAgentJumper",
            "StopShownAgent",
            "StopAgents",
            "CopyAgentOutput",
            "TogglePanelFull",
        ] {
            assert!(
                main.contains(&format!(", {action}, Some(")),
                "{action} has no key binding in main.rs"
            );
            assert!(
                palette.contains(&format!("Box::new({action})")),
                "{action} is not in the command palette"
            );
        }
    }

    #[test]
    fn the_sheet_matches_the_keymap() {
        let main = include_str!("../main.rs");
        // As written in the source: `\\` there is one backslash.
        let bound: Vec<String> = main
            .split("KeyBinding::new(\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .map(|k| k.replace("\\\\", "\\"))
            .collect();
        assert!(bound.len() > 10, "{bound:?}");
        for b in &bound {
            assert!(
                SHORTCUTS.iter().any(|(k, _, _)| k == b),
                "{b} is bound in main.rs but missing from the shortcuts sheet"
            );
        }
        for (k, _, _) in SHORTCUTS {
            assert!(
                bound.iter().any(|b| b == k),
                "{k} is on the sheet but main.rs doesn't bind it"
            );
        }
    }

    /// The README's key table lists every binding on the sheet.
    #[test]
    fn the_readme_lists_every_key() {
        let readme = include_str!("../../README.md");
        for (_, what, _) in SHORTCUTS {
            assert!(
                readme.contains(&format!("| {what} |")),
                "README.md's key table is missing \"{what}\""
            );
        }
    }

    #[test]
    fn keys_read_naturally() {
        if !cfg!(target_os = "macos") {
            assert_eq!(keys("secondary-shift-l"), vec!["Ctrl", "Shift", "L"]);
            assert_eq!(keys("escape"), vec!["Esc"]);
            assert_eq!(keys("f1"), vec!["F1"]);
            assert_eq!(keys("secondary-,"), vec!["Ctrl", ","]);
            assert_eq!(keys("secondary--"), vec!["Ctrl", "-"]);
            assert_eq!(keys("secondary-="), vec!["Ctrl", "="]);
        }
    }
}
