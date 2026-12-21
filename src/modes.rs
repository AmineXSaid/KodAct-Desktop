//! KodAct's modes are KodAct CLI's permission modes (`--permission-mode`),
//! with the CLI's own names, meanings and Shift+Tab round
//! (`kodact-permissions/src/mode.rs`). The ones KodAct CLI offers are the
//! ones offered here: Manual, Auto, Plan, Don't ask and Dangerous (its
//! `--permission-mode` list and `/config`). Accept edits is not offered
//! (Auto replaced it in KodAct CLI), but a chat a settings file starts in it
//! shows it, and Shift+Tab goes on to Auto from there, as in KodAct CLI.
//!
//! The desktop decides nothing about a tool call itself: KodAct CLI applies
//! the mode, the allow / ask / deny rules and the working directories, and
//! the desktop shows the questions it asks. When the mode changes while a
//! question waits, KodAct CLI checks it again and withdraws it if the new
//! mode decides it. The one exception is a web read (`kodact.askBeforeWebAccess`
//! off), answered without a card in every mode, which you asked for.
//!
//! Dangerous (`bypassPermissions`) is offered only once you have allowed it,
//! behind a warning, and never when managed settings turn it off
//! (`permissions.disableBypassPermissionsMode: "disable"`), as KodAct CLI
//! refuses it then. Teaching is not a mode: it is the bundled `expert` skill
//! (`/kodact:expert`), which works in any mode.

/// A permission mode, as the CLI names it (`--permission-mode`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Permission {
    Default,
    AcceptEdits,
    Plan,
    BypassPermissions,
    /// Does the job; stops before damage or something leaving the machine.
    Auto,
    /// Never asks: what would ask is denied.
    DontAsk,
}

impl Permission {
    pub fn cli_name(self) -> &'static str {
        match self {
            Permission::Default => "default",
            Permission::AcceptEdits => "acceptEdits",
            Permission::Plan => "plan",
            Permission::BypassPermissions => "bypassPermissions",
            Permission::Auto => "auto",
            Permission::DontAsk => "dontAsk",
        }
    }
}

/// A row of the Modes menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ModeId {
    Manual,
    AcceptEdits,
    Auto,
    Plan,
    Bypass,
    DontAsk,
}

impl ModeId {
    /// The modes KodAct CLI offers, in its order (`--permission-mode`:
    /// manual, auto, plan, dontAsk, bypassPermissions).
    pub const ALL: [ModeId; 5] = [
        ModeId::Manual,
        ModeId::Auto,
        ModeId::Plan,
        ModeId::DontAsk,
        ModeId::Bypass,
    ];

    /// Every mode KodAct CLI knows: the offered ones and Accept edits, which
    /// a settings file can still start a session in.
    pub const KNOWN: [ModeId; 6] = [
        ModeId::Manual,
        ModeId::AcceptEdits,
        ModeId::Auto,
        ModeId::Plan,
        ModeId::DontAsk,
        ModeId::Bypass,
    ];

    /// The modes a list offers while `current` is chosen: KodAct CLI's, and
    /// Accept edits only while it is the one in use, in its place before Auto.
    pub fn offered(current: Option<ModeId>) -> Vec<ModeId> {
        let mut modes = ModeId::ALL.to_vec();
        if current == Some(ModeId::AcceptEdits) {
            modes.insert(1, ModeId::AcceptEdits);
        }
        modes
    }

    /// The mode KodAct CLI names `name` (`system/status`'s `permissionMode`,
    /// a settings file's `permissions.defaultMode`).
    pub fn from_cli(name: &str) -> Option<ModeId> {
        Some(match name {
            "default" | "manual" => ModeId::Manual,
            "acceptEdits" => ModeId::AcceptEdits,
            "auto" => ModeId::Auto,
            "plan" => ModeId::Plan,
            "bypassPermissions" => ModeId::Bypass,
            "dontAsk" => ModeId::DontAsk,
            _ => return None,
        })
    }

    /// How a project keeps it (`projects.json`).
    pub fn key(self) -> &'static str {
        match self {
            ModeId::Manual => "manual",
            ModeId::AcceptEdits => "accept_edits",
            ModeId::Auto => "auto",
            ModeId::Plan => "plan",
            ModeId::Bypass => "bypass",
            ModeId::DontAsk => "dont_ask",
        }
    }

    /// A kept mode. The Expert mode some projects and chats saved is Manual
    /// now (teaching moved to the `expert` skill).
    pub fn from_key(key: &str) -> Option<ModeId> {
        if key == "expert" {
            return Some(ModeId::Manual);
        }
        ModeId::KNOWN.into_iter().find(|m| m.key() == key)
    }

    /// KodAct CLI's name for the mode (`PermissionMode::label`).
    pub fn label(self) -> &'static str {
        match self {
            ModeId::Manual => "Manual",
            ModeId::AcceptEdits => "Accept edits",
            ModeId::Auto => "Auto",
            ModeId::Plan => "Plan",
            ModeId::Bypass => "Dangerous",
            ModeId::DontAsk => "Don't ask",
        }
    }

    /// The name as the composer's setup chip says it, beside the
    /// reasoning level.
    pub fn short(self) -> &'static str {
        self.label()
    }

    /// What the mode does, in KodAct CLI's words (`PermissionMode::definition`).
    pub fn description(self) -> &'static str {
        match self {
            ModeId::Manual => {
                "Reads and searches freely; asks before editing files or running shell commands."
            }
            ModeId::AcceptEdits => {
                "Reads and edits files in the project automatically; asks before running shell commands."
            }
            ModeId::Auto => {
                "Does the job without asking; stops only before damage (deletes, sudo, history rewrites, writes outside the project and /tmp, secrets) or something leaving your machine (push, publish, uploads, ssh). MCP tools run, unless their server marks them destructive."
            }
            ModeId::Plan => {
                "Reads anything (the project, the rest of the machine, the web) and plans; cannot edit files or run commands that change anything until the plan is approved."
            }
            ModeId::DontAsk => {
                "Never prompts; reads and pre-allowed tools run, and anything that would ask is denied."
            }
            ModeId::Bypass => {
                "Runs all tools, file edits, and shell commands without asking for confirmation."
            }
        }
    }

    /// The mode in a few words, as KodAct CLI's status line says it
    /// (`PermissionMode::short_rule`).
    pub fn rule(self) -> &'static str {
        match self {
            ModeId::Manual => "asks edits & shell",
            ModeId::AcceptEdits => "auto-edits · asks shell",
            ModeId::Auto => "asks before damage or sending out",
            ModeId::Plan => "read-only",
            ModeId::DontAsk => "denies unallowed",
            ModeId::Bypass => "no prompts",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            ModeId::Manual => "icons/shield-check.svg",
            ModeId::AcceptEdits => "icons/pencil.svg",
            ModeId::Auto => "icons/zap.svg",
            ModeId::Plan => "icons/scroll-text.svg",
            ModeId::Bypass => "icons/route.svg",
            ModeId::DontAsk => "icons/sliders-horizontal.svg",
        }
    }

    /// What the CLI runs in.
    pub fn permission(self) -> Permission {
        match self {
            ModeId::Manual => Permission::Default,
            ModeId::AcceptEdits => Permission::AcceptEdits,
            ModeId::Auto => Permission::Auto,
            ModeId::Plan => Permission::Plan,
            ModeId::Bypass => Permission::BypassPermissions,
            ModeId::DontAsk => Permission::DontAsk,
        }
    }

    /// Whether a chat keeps this mode when it is reopened: every mode you
    /// can start a session in (Dangerous only while it may be used). Plan
    /// lasts for the session: approving the plan leaves it.
    pub fn kept(self, bypass_allowed: bool) -> bool {
        match self {
            ModeId::Manual | ModeId::AcceptEdits | ModeId::Auto | ModeId::DontAsk => true,
            ModeId::Bypass => bypass_allowed,
            ModeId::Plan => false,
        }
    }
}

/// Shift+Tab, as KodAct CLI cycles (`PermissionMode::next`): Manual, Auto,
/// Plan, and Dangerous when it may be used. Accept edits and Don't ask are
/// not in the round: from Accept edits it goes on to Auto, from Don't ask
/// back to Manual.
pub fn next(current: ModeId, bypass_available: bool) -> ModeId {
    match current {
        ModeId::Manual | ModeId::AcceptEdits => ModeId::Auto,
        ModeId::Auto => ModeId::Plan,
        ModeId::Plan if bypass_available => ModeId::Bypass,
        _ => ModeId::Manual,
    }
}

/// A new chat's mode from the setting: Dangerous falls back to Manual when
/// it may not be used.
pub fn initial(setting: ModeId, bypass_available: bool) -> ModeId {
    match setting {
        ModeId::Bypass if !bypass_available => ModeId::Manual,
        m => m,
    }
}

/// Where KodAct CLI reads managed settings (`kodact-config`'s `managed_path`).
pub const MANAGED_SETTINGS: &str = "/etc/kodact/managed-settings.json";

/// Whether managed settings turn Dangerous off, as KodAct CLI reads them:
/// `permissions.disableBypassPermissionsMode` is `"disable"`.
pub fn managed_disables_bypass(managed: &serde_json::Value) -> bool {
    managed
        .pointer("/permissions/disableBypassPermissionsMode")
        .and_then(serde_json::Value::as_str)
        == Some("disable")
}

/// Whether this computer's managed settings turn Dangerous off. Read once:
/// managed policy doesn't change while the app runs.
pub fn bypass_blocked() -> bool {
    static BLOCKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *BLOCKED.get_or_init(|| {
        std::fs::read_to_string(MANAGED_SETTINGS)
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .is_some_and(|v| managed_disables_bypass(&v))
    })
}

/// The `permissions.defaultMode` KodAct CLI would start a session in, from
/// its settings files in the order it merges them (each later one wins):
/// yours, the project's, the project's local one, the settings profile
/// (`--settings`) and managed policy. `None` when none names a mode.
pub fn settings_default_mode(files: &[std::path::PathBuf]) -> Option<ModeId> {
    files
        .iter()
        .filter_map(|f| std::fs::read_to_string(f).ok())
        .filter_map(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .filter_map(|v| {
            v.pointer("/permissions/defaultMode")
                .and_then(serde_json::Value::as_str)
                .and_then(ModeId::from_cli)
        })
        .last()
}

/// `--settings` for a chat's process: the settings profile's file, if any.
pub fn flag_settings(profile: Option<&std::path::Path>) -> Option<String> {
    profile.map(|p| p.to_string_lossy().into_owned())
}

/// The flags a chat's `kodact` process starts with for `mode`. The switch
/// that lets KodAct CLI enter Dangerous later is always passed: the gate is
/// the desktop's own warning, and `bypass_allowed` is not kept between
/// launches, so a chat started before you allowed it would otherwise refuse
/// the switch (2026-11-24). The flag only permits the switch; it changes no
/// mode, and managed settings that turn Dangerous off still win in KodAct CLI.
pub fn cli_args(mode: ModeId, _bypass_allowed: bool) -> Vec<String> {
    vec![
        "--permission-mode".to_string(),
        mode.permission().cli_name().to_string(),
        "--allow-dangerously-skip-permissions".to_string(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_tab_cycles_as_kodact_cli_does() {
        // KodAct CLI: Manual -> Auto -> Plan (-> Dangerous) -> Manual.
        assert_eq!(next(ModeId::Manual, false), ModeId::Auto);
        assert_eq!(next(ModeId::Auto, false), ModeId::Plan);
        assert_eq!(next(ModeId::Plan, false), ModeId::Manual);
        assert_eq!(next(ModeId::Plan, true), ModeId::Bypass);
        assert_eq!(next(ModeId::Bypass, true), ModeId::Manual);
        // Accept edits and Don't ask are outside the round.
        assert_eq!(next(ModeId::AcceptEdits, false), ModeId::Auto);
        assert_eq!(next(ModeId::DontAsk, true), ModeId::Manual);
        // A mode that left the round (Dangerous, now disallowed) starts it again.
        assert_eq!(next(ModeId::Bypass, false), ModeId::Manual);
    }

    #[test]
    fn names_and_meanings_are_kodact_clis() {
        // What KodAct CLI offers, in its order; Accept edits isn't offered.
        let names: Vec<_> = ModeId::ALL.iter().map(|m| m.label()).collect();
        assert_eq!(names, ["Manual", "Auto", "Plan", "Don't ask", "Dangerous"]);
        assert_eq!(ModeId::AcceptEdits.label(), "Accept edits");
        // A chat in Accept edits (a settings file started it there) still shows it.
        assert_eq!(ModeId::offered(Some(ModeId::Manual)), ModeId::ALL.to_vec());
        assert_eq!(
            ModeId::offered(Some(ModeId::AcceptEdits)),
            [
                ModeId::Manual,
                ModeId::AcceptEdits,
                ModeId::Auto,
                ModeId::Plan,
                ModeId::DontAsk,
                ModeId::Bypass
            ]
        );
        assert_eq!(ModeId::DontAsk.rule(), "denies unallowed");
        assert_eq!(ModeId::Bypass.rule(), "no prompts");
        assert!(ModeId::AcceptEdits
            .description()
            .contains("asks before running shell commands"));
    }

    #[test]
    fn a_saved_expert_mode_is_manual_now() {
        assert_eq!(ModeId::from_key("expert"), Some(ModeId::Manual));
        for m in ModeId::KNOWN {
            assert_eq!(ModeId::from_key(m.key()), Some(m));
        }
        assert_eq!(ModeId::from_key("nonsense"), None);
    }

    #[test]
    fn every_mode_the_cli_reports_is_known() {
        for m in ModeId::KNOWN {
            assert_eq!(ModeId::from_cli(m.permission().cli_name()), Some(m));
        }
        assert_eq!(ModeId::from_cli("manual"), Some(ModeId::Manual));
        assert_eq!(ModeId::from_cli("nonsense"), None);
    }

    #[test]
    fn what_the_cli_is_given() {
        for (mode, name) in [
            (ModeId::Manual, "default"),
            (ModeId::AcceptEdits, "acceptEdits"),
            (ModeId::Auto, "auto"),
            (ModeId::Plan, "plan"),
            (ModeId::DontAsk, "dontAsk"),
            (ModeId::Bypass, "bypassPermissions"),
        ] {
            assert_eq!(
                cli_args(mode, false),
                [
                    "--permission-mode",
                    name,
                    "--allow-dangerously-skip-permissions"
                ]
            );
        }
        assert_eq!(initial(ModeId::Bypass, false), ModeId::Manual);
        assert_eq!(initial(ModeId::Bypass, true), ModeId::Bypass);
        assert_eq!(initial(ModeId::DontAsk, false), ModeId::DontAsk);
    }

    #[test]
    fn only_some_modes_are_kept() {
        assert!(ModeId::Manual.kept(false) && ModeId::AcceptEdits.kept(false));
        assert!(ModeId::Auto.kept(false) && ModeId::DontAsk.kept(false));
        assert!(!ModeId::Plan.kept(true));
        assert!(ModeId::Bypass.kept(true) && !ModeId::Bypass.kept(false));
    }

    #[test]
    fn managed_settings_can_turn_dangerous_off() {
        let off = serde_json::json!({"permissions": {"disableBypassPermissionsMode": "disable"}});
        assert!(managed_disables_bypass(&off));
        assert!(!managed_disables_bypass(&serde_json::json!({})));
        let other = serde_json::json!({"permissions": {"disableBypassPermissionsMode": "allow"}});
        assert!(!managed_disables_bypass(&other));
    }

    #[test]
    fn the_settings_default_mode_is_read_as_kodact_cli_merges_it() {
        let d = std::env::temp_dir().join(format!("kodact-modes-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (user, project, local) = (d.join("u.json"), d.join("p.json"), d.join("l.json"));
        std::fs::write(&user, r#"{"permissions":{"defaultMode":"auto"}}"#).unwrap();
        std::fs::write(&project, r#"{"model":"x"}"#).unwrap();
        assert_eq!(
            settings_default_mode(&[user.clone(), project.clone(), local.clone()]),
            Some(ModeId::Auto)
        );
        std::fs::write(&local, r#"{"permissions":{"defaultMode":"dontAsk"}}"#).unwrap();
        assert_eq!(
            settings_default_mode(&[user.clone(), project.clone(), local.clone()]),
            Some(ModeId::DontAsk)
        );
        assert_eq!(settings_default_mode(&[project.clone()]), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_profile_goes_as_flag_settings() {
        assert_eq!(flag_settings(None), None);
        let p = std::path::Path::new("/x/work.json");
        assert_eq!(flag_settings(Some(p)).as_deref(), Some("/x/work.json"));
    }

    #[test]
    fn a_mode_never_borrows_the_hand_that_means_waiting_on_you() {
        // The hand marks a chat that waits on you (the sidebar, the top
        // bar's badge); a permission mode is a setting, so it has its own.
        for m in ModeId::KNOWN {
            assert_ne!(m.icon(), "icons/hand.svg", "{m:?}");
        }
        let mut icons: Vec<_> = ModeId::KNOWN.iter().map(|m| m.icon()).collect();
        icons.sort();
        icons.dedup();
        assert_eq!(icons.len(), ModeId::KNOWN.len(), "each mode its own icon");
    }
}
