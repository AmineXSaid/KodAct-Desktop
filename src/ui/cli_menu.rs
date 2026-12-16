//! The coding CLIs, as a section of the composer's setup menu
//! (`setup_chip.rs`), before a chat begins: a "Coding CLI" header, then one
//! row per CLI (icon, name, what was found of it, a check on the picked
//! one). A chat keeps the CLI it began on, so the section is gone once it
//! has. A CLI that isn't found or is too old opens Settings > Coding CLIs,
//! which says what to do about it.

use gpui::{div, prelude::*, px, App, Entity, FontWeight, SharedString};

use super::icon;
use crate::agents::detect::State;
use crate::agents::AgentKind;
use crate::state::{AppState, SettingsTab};
use crate::theme::Theme;

/// What a row says on its right about the CLI, or None when it's ready (or
/// KodAct's own, which the app carries).
pub fn note(kind: AgentKind, found: Option<&crate::agents::detect::Found>) -> Option<&'static str> {
    if kind == AgentKind::Kodact {
        return None;
    }
    match found.map(|f| f.state) {
        None => Some("Checking"),
        Some(State::Ready) | Some(State::Unknown) => None,
        Some(State::TooOld) => Some("Update needed"),
        Some(State::Missing) => Some("Not installed"),
    }
}

/// Whether a chat can begin on it now.
fn usable(kind: AgentKind, found: Option<&crate::agents::detect::Found>) -> bool {
    kind == AgentKind::Kodact || found.is_some_and(|f| f.ready().is_ok())
}

pub fn section(t: &Theme, state: &Entity<AppState>, cx: &App) -> gpui::Div {
    let s = state.read(cx);
    let current = s.agent_next;
    let active_bg = t.colors.hover;
    let mut rows = div().flex().flex_col().gap(px(2.));
    let mut n = 0;
    for kind in AgentKind::ALL.into_iter().filter(|k| k.available()) {
        let found = s.clis.get(&kind);
        let picked = kind == current;
        let ok = usable(kind, found);
        let note = note(kind, found);
        let st = state.clone();
        let fg = if ok {
            t.colors.text
        } else {
            t.colors.text_subtle
        };
        let named: SharedString = match note {
            Some(n) => format!("{}, {n}", kind.label()),
            None => kind.label().to_string(),
        }
        .into();
        rows = super::motion::cascade(
            rows,
            &mut n,
            "cli-in",
            t,
            div()
                .id(SharedString::from(format!("cli-{}", kind.label())))
                .map(|d| super::button::reachable(d, t))
                .role(gpui::accesskit::Role::RadioButton)
                .aria_label(named)
                .aria_toggled(if picked {
                    gpui::accesskit::Toggled::True
                } else {
                    gpui::accesskit::Toggled::False
                })
                .mx(px(4.))
                .px(px(8.))
                .py(px(5.))
                .flex()
                .items_center()
                .gap(px(10.))
                .rounded(t.radius.button)
                .cursor_pointer()
                .when(picked, |d| crate::theme::selected(t, d))
                .when(!picked, |d| d.hover(move |d| d.bg(active_bg)))
                .child(icon(kind.icon(), t.size.icon, fg))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(if ok {
                            t.colors.text_strong
                        } else {
                            t.colors.text_muted
                        })
                        .font_weight(if picked {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::NORMAL
                        })
                        .child(kind.label()),
                )
                .children(note.map(|n| {
                    div()
                        .flex_none()
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_subtle)
                        .child(n)
                }))
                .child(div().w(px(14.)).flex_none().when(picked, |d| {
                    d.child(icon("icons/check.svg", t.size.icon_sm, t.colors.text))
                }))
                .tooltip(move |window, cx| {
                    gpui::component::tooltip::Tooltip::new(kind.blurb()).build(window, cx)
                })
                .on_click(move |_, _, cx| {
                    st.update(cx, |s, cx| {
                        if ok {
                            s.set_agent_next(kind, cx);
                        } else {
                            s.modes_open = false;
                            s.open_settings(SettingsTab::Clis, cx);
                        }
                    })
                }),
        );
    }
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .px(px(12.))
                .py(px(4.))
                .text_size(t.text.caption)
                .text_color(t.colors.text_subtle)
                .child("Coding CLI"),
        )
        .child(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::detect::Found;

    fn found(kind: AgentKind, state: State) -> Found {
        Found {
            kind,
            path: Some("/usr/bin/x".into()),
            version: Some((2, 0, 14)),
            state,
        }
    }

    #[test]
    fn rows_say_only_what_stops_a_cli() {
        assert_eq!(note(AgentKind::Kodact, None), None);
        assert_eq!(note(AgentKind::Opencode, None), Some("Checking"));
        let k = AgentKind::Omp;
        assert_eq!(note(k, Some(&found(k, State::Ready))), None);
        assert_eq!(
            note(k, Some(&found(k, State::TooOld))),
            Some("Update needed")
        );
        assert_eq!(
            note(k, Some(&found(k, State::Missing))),
            Some("Not installed")
        );
        assert!(usable(k, Some(&found(k, State::Ready))));
        assert!(!usable(k, Some(&found(k, State::Missing))));
        assert!(usable(AgentKind::Kodact, None));
    }
}
