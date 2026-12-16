//! Which coding CLI runs a chat, and what that CLI can do.
//!
//! Every chat today runs KodAct CLI. Other CLIs (OpenCode and OMP first,
//! over ACP) come later; this is the layer they plug into. The UI asks a
//! chat's `Capabilities` what to show, never the agent's name, so an agent
//! that lacks a feature simply hides it.

use serde::{Deserialize, Serialize};

pub mod detect;
pub mod profile_map;

/// The coding CLI behind a chat. Fixed for the life of the chat.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "snake_case")]
pub enum AgentKind {
    /// KodAct CLI over stream-json (`backend.rs`).
    #[default]
    Kodact,
    /// OpenCode over ACP (`opencode acp`).
    Opencode,
    /// oh-my-pi over ACP (`omp acp`).
    Omp,
}

impl AgentKind {
    /// Every CLI, in the order the app lists them.
    pub const ALL: [AgentKind; 3] = [AgentKind::Kodact, AgentKind::Opencode, AgentKind::Omp];

    /// Its name as shown in the app.
    pub fn label(self) -> &'static str {
        match self {
            AgentKind::Kodact => "KodAct",
            AgentKind::Opencode => "OpenCode",
            AgentKind::Omp => "OMP",
        }
    }

    /// What this agent can do, as far as the app drives it today.
    pub fn capabilities(self) -> Capabilities {
        match self {
            AgentKind::Kodact => Capabilities::KODACT,
            // ACP agents: what the protocol carries for both. Their fix files
            // (`acp/dialects/`) turn more on as they are built.
            AgentKind::Opencode | AgentKind::Omp => Capabilities::ACP,
        }
    }

    /// Whether the app can start a chat on it (the ACP client drives
    /// OpenCode and OMP; another CLI is listed only once it can).
    pub fn available(self) -> bool {
        matches!(self, AgentKind::Kodact | AgentKind::Opencode | AgentKind::Omp)
    }

    /// What it is, in a line, for the picker and Settings.
    pub fn blurb(self) -> &'static str {
        match self {
            AgentKind::Kodact => "KodAct's own CLI, with every feature",
            AgentKind::Opencode => "OpenCode, over ACP, on your profile",
            AgentKind::Omp => "oh-my-pi, over ACP, on your profile",
        }
    }

    /// The icon it's shown with.
    pub fn icon(self) -> &'static str {
        match self {
            AgentKind::Kodact => "icons/code-xml.svg",
            AgentKind::Opencode | AgentKind::Omp => "icons/terminal.svg",
        }
    }
}

/// What a chat's agent can do. The UI branches on these, not on names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capabilities {
    /// `/goal` and its status line.
    pub goal: bool,
    /// Revert to an earlier message (KodAct's turn ids).
    pub rewind: bool,
    /// Nudges in the system prompt (`behaviour.rs`).
    pub nudges: bool,
    /// A thinking budget the app can set.
    pub thinking_budget: bool,
    /// KodAct's own modes (`modes.rs`). Other agents bring their own.
    pub kodact_modes: bool,
    /// Sub-agents, for the Agents tab.
    pub subagents: bool,
    /// Plan updates, for the Plan tab.
    pub plan: bool,
    /// Images in a message.
    pub images: bool,
    /// Slash commands the agent lists itself.
    pub slash_commands: bool,
    /// A chat can carry on after the app restarts.
    pub resume: bool,
    /// A message sent while a reply runs reaches it before the reply ends.
    pub steering: bool,
    /// MCP servers the app can list, restart and switch.
    pub mcp_control: bool,
    /// The context ring's breakdown (`context.rs`).
    pub context_usage: bool,
}

impl Capabilities {
    pub const KODACT: Capabilities = Capabilities {
        goal: true,
        rewind: true,
        nudges: true,
        thinking_budget: true,
        kodact_modes: true,
        subagents: true,
        plan: true,
        images: true,
        slash_commands: true,
        resume: true,
        steering: true,
        mcp_control: true,
        context_usage: true,
    };

    /// What any ACP agent gives without a fix file: plans, images and slash
    /// commands are in the protocol; the rest is KodAct's own.
    pub const ACP: Capabilities = Capabilities {
        goal: false,
        rewind: false,
        nudges: false,
        thinking_budget: false,
        kodact_modes: false,
        subagents: false,
        plan: true,
        images: true,
        slash_commands: true,
        resume: true,
        steering: false,
        mcp_control: false,
        context_usage: false,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kodact_is_the_default_and_can_do_everything() {
        assert_eq!(AgentKind::default(), AgentKind::Kodact);
        let c = AgentKind::Kodact.capabilities();
        assert!(c.goal && c.rewind && c.nudges && c.thinking_budget && c.kodact_modes);
        assert!(c.subagents && c.plan && c.mcp_control && c.context_usage);
    }

    #[test]
    fn acp_agents_hide_kodact_only_features() {
        for kind in [AgentKind::Opencode, AgentKind::Omp] {
            let c = kind.capabilities();
            assert!(!c.goal, "{kind:?} goal");
            assert!(!c.rewind, "{kind:?} rewind");
            assert!(!c.nudges, "{kind:?} nudges");
            assert!(!c.thinking_budget, "{kind:?} thinking budget");
            assert!(!c.kodact_modes, "{kind:?} modes");
            assert!(!c.subagents, "{kind:?} subagents");
            assert!(c.plan && c.slash_commands, "{kind:?} protocol features");
        }
    }

    #[test]
    fn every_listed_cli_can_start_a_chat() {
        for kind in AgentKind::ALL {
            assert!(kind.available(), "{kind:?}");
        }
    }

    #[test]
    fn names_on_disk_are_stable() {
        assert_eq!(
            serde_json::to_string(&AgentKind::Kodact).unwrap(),
            "\"kodact\""
        );
        assert_eq!(
            serde_json::to_string(&AgentKind::Opencode).unwrap(),
            "\"opencode\""
        );
        assert_eq!(serde_json::to_string(&AgentKind::Omp).unwrap(), "\"omp\"");
        let back: AgentKind = serde_json::from_str("\"omp\"").unwrap();
        assert_eq!(back, AgentKind::Omp);
    }

    #[test]
    fn labels() {
        assert_eq!(AgentKind::Kodact.label(), "KodAct");
        assert_eq!(AgentKind::Opencode.label(), "OpenCode");
        assert_eq!(AgentKind::Omp.label(), "OMP");
    }
}
