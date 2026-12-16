//! Each ACP agent's fix file: how it starts, and where it reads the
//! protocol its own way.

pub mod omp;
pub mod opencode;

use crate::agents::AgentKind;

use super::dialect::{Dialect, Plain};

/// The fix file for `kind`.
pub fn dialect(kind: AgentKind) -> Box<dyn Dialect> {
    match kind {
        AgentKind::Opencode => Box::new(opencode::OpenCode),
        AgentKind::Omp => Box::new(omp::Omp),
        AgentKind::Kodact => Box::new(Plain(kind)),
    }
}
