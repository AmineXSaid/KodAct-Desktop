//! Settings → Coding CLIs: the CLIs a chat can run on (`agents.rs`), each
//! with where it was found, its version, and whether KodAct can use it.
//! The look happens off the UI thread (`AppState::check_clis`); Check
//! again skips the minute-long cache. Which CLI a chat runs on is picked
//! in the composer's setup menu before the chat begins (`cli_menu.rs`).

use gpui::{div, prelude::*, px, Entity, IntoElement, SharedString};

use super::editor_kit as kit;
use super::icon;
use crate::agents::detect::{Found, State};
use crate::agents::AgentKind;
use crate::state::AppState;
use crate::theme::{self, Theme};

/// The badge on a CLI's card: its words and whether it's good news.
pub fn badge(kind: AgentKind, found: Option<&Found>) -> (&'static str, Option<bool>) {
    match found.map(|f| f.state) {
        _ if kind == AgentKind::Kodact && found.is_some_and(|f| f.path.is_some()) => {
            ("Built in", Some(true))
        }
        None => ("Checking", None),
        Some(State::Ready) => ("Ready", Some(true)),
        Some(State::Unknown) => ("Found", Some(true)),
        Some(State::TooOld) => ("Update needed", Some(false)),
        Some(State::Missing) if kind == AgentKind::Kodact => ("Not found", Some(false)),
        Some(State::Missing) => ("Not installed", Some(false)),
    }
}

/// What to do about a CLI that can't be used yet, in a line.
fn advice(kind: AgentKind, found: &Found) -> Option<String> {
    let var = match kind {
        AgentKind::Opencode => "KODACT_OPENCODE_CLI",
        AgentKind::Omp => "KODACT_OMP_CLI",
        AgentKind::Kodact => "KODACT_CLI",
    };
    match found.state {
        // KodAct CLI comes with the app.
        State::Missing if kind == AgentKind::Kodact => Some(
            "It comes with KodAct, in the bin folder beside the app. Reinstall KodAct, or set KODACT_CLI to its full path.".into(),
        ),
        State::Missing => Some(format!(
            "Install it so it's on your PATH, or set {var} to its full path, then press Check again."
        )),
        State::TooOld => Some("Update it, then press Check again.".into()),
        State::Unknown => Some("KodAct will try it; a chat says so if it doesn't answer.".into()),
        State::Ready => None,
    }
}

pub fn render(t: &Theme, state: &Entity<AppState>, cx: &gpui::App) -> impl IntoElement {
    let s = state.read(cx);
    let checking = s.clis_checking;
    let st = state.clone();
    let again = kit::chip(
        t,
        "clis-check-again",
        if checking {
            "Checking…"
        } else {
            "Check again"
        },
        false,
    )
    .role(gpui::accesskit::Role::Button)
    .aria_label("Check again")
    .map(|d| super::button::reachable(d, t))
    .when(!checking, |d| {
        d.on_click(move |_, _, cx| st.update(cx, |s, cx| s.check_clis(true, cx)))
    });
    let mut out = div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(kit::header(
            t,
            "Coding CLIs",
            "A chat runs on one of these, picked in the composer's setup menu before it begins. OpenCode and OMP use your endpoint profile; the key stays in their environment, never in a file.",
            Some(again.into_any_element()),
        ));
    for kind in AgentKind::ALL.into_iter().filter(|k| k.available()) {
        let found = s.clis.get(&kind);
        let (words, good) = badge(kind, found);
        let (bg, fg) = match good {
            Some(true) => (t.extra.success_tint, t.extra.success),
            Some(false) => (t.extra.warning_tint, t.extra.warning),
            None => (t.colors.hover, t.colors.text_muted),
        };
        let detail = found.map(|f| match &f.path {
            Some(p) => format!("{} · {}", f.summary(), p.display()),
            None => f.summary(),
        });
        let note = found
            .and_then(|f| advice(kind, f))
            .map(|a| (t.colors.text_muted, a));
        let named: SharedString = format!("{}, {words}", kind.label()).into();
        out = out.child(
            kit::card(t)
                .id(SharedString::from(format!("cli-card-{}", kind.label())))
                .role(gpui::accesskit::Role::Group)
                .aria_label(named)
                .child(icon(kind.icon(), t.size.icon, t.colors.text_muted))
                .child(kit::card_text(
                    t,
                    kind.label(),
                    false,
                    detail.or_else(|| Some(kind.blurb().to_string())),
                    note,
                ))
                .child(theme::pill(t, bg, fg, words)),
        );
    }
    out.child(
        div()
            .max_w(t.size.settings_measure)
            .text_size(t.text.caption)
            .text_color(t.colors.text_subtle)
            .child("On a remote machine, the CLI there is used. OMP there needs KodAct's block in its own models.yml: turn on \"agents.omp.writeRemoteModels\" in settings.json to allow that write."),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(kind: AgentKind, state: State, path: bool) -> Found {
        Found {
            kind,
            path: path.then(|| "/usr/local/bin/x".into()),
            version: Some((17, 0, 5)),
            state,
        }
    }

    #[test]
    fn each_card_says_where_its_cli_stands() {
        let k = AgentKind::Omp;
        assert_eq!(badge(k, None), ("Checking", None));
        assert_eq!(
            badge(k, Some(&found(k, State::Ready, true))),
            ("Ready", Some(true))
        );
        assert_eq!(
            badge(k, Some(&found(k, State::Missing, false))),
            ("Not installed", Some(false))
        );
        let kd = AgentKind::Kodact;
        assert_eq!(
            badge(kd, Some(&found(kd, State::Ready, true))),
            ("Built in", Some(true))
        );
        assert!(advice(k, &found(k, State::Missing, false))
            .unwrap()
            .contains("KODACT_OMP_CLI"));
        assert!(advice(k, &found(k, State::Ready, true)).is_none());
    }
}
