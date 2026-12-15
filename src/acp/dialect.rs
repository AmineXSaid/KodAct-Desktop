//! Where ACP agents differ. The protocol is one, but each CLI reads it a
//! little its own way (Orca keeps a fix file per agent for the same
//! reason). A dialect fills in only the hooks its agent needs; the rest
//! keep the protocol's plain meaning.

use serde_json::{json, Value};

use super::transport::RpcError;
use crate::agents::AgentKind;

pub trait Dialect: Send + Sync {
    fn kind(&self) -> AgentKind;

    /// What we tell the agent we can do in `initialize`. The app doesn't
    /// read or write files or run terminals for the agent: each CLI uses
    /// its own tools, and the app asks before they run.
    fn client_capabilities(&self) -> Value {
        json!({
            "fs": { "readTextFile": false, "writeTextFile": false },
            "terminal": false
        })
    }

    /// A diff with no old text is a new file, not an edit of an empty one.
    fn diff_without_old_text_is_new_file(&self) -> bool {
        false
    }

    /// The agent's mode for KodAct's Plan chip, and the one for every
    /// other chip (where the app itself decides what to approve).
    fn plan_mode(&self) -> &'static str {
        "plan"
    }
    fn default_mode(&self) -> &'static str {
        "default"
    }

    /// The model id the agent knows a profile's model by.
    fn model_id(&self, model: &str) -> String {
        model.to_string()
    }

    /// The agent is still on the last message: hold this one and send it
    /// when the turn ends.
    fn is_busy(&self, e: &RpcError) -> bool {
        let _ = e;
        false
    }

    /// One plain line for an error the agent answered with.
    fn error_text(&self, e: &RpcError) -> String {
        plain_error(self.kind(), e)
    }
}

/// An error as one line: the agent's own words, with what it is about when
/// that is a known case.
pub fn plain_error(kind: AgentKind, e: &RpcError) -> String {
    let words = if e.message.trim().is_empty() {
        format!("error {}", e.code)
    } else {
        e.message.trim().to_string()
    };
    let lower = words.to_lowercase();
    let detail = e.data["message"]
        .as_str()
        .or(e.data["error"].as_str())
        .or(e.data.as_str())
        .filter(|d| !d.trim().is_empty() && !lower.contains(&d.to_lowercase()));
    if lower.contains("rate limit") || lower.contains("too many requests") || e.code == 429 {
        let when = e.data["resetsAt"]
            .as_str()
            .or(e.data["retryAfter"].as_str())
            .map(|w| format!(" It resets at {w}."))
            .unwrap_or_default();
        return format!("{} hit the endpoint's rate limit.{when}", kind.label());
    }
    if lower.contains("quota") || lower.contains("insufficient") && lower.contains("credit") {
        return format!(
            "{} says the endpoint's quota is used up: {words}",
            kind.label()
        );
    }
    match detail {
        Some(d) => format!("{}: {words} ({d})", kind.label()),
        None => format!("{}: {words}", kind.label()),
    }
}

/// The protocol as written, for agents with no fix file (and the tests).
pub struct Plain(pub AgentKind);

impl Dialect for Plain {
    fn kind(&self) -> AgentKind {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn err(code: i64, message: &str, data: Value) -> RpcError {
        RpcError {
            code,
            message: message.into(),
            data,
        }
    }

    #[test]
    fn errors_read_as_one_plain_line() {
        let k = AgentKind::Opencode;
        assert_eq!(
            plain_error(
                k,
                &err(
                    -32603,
                    "Internal error",
                    json!({"message": "model not found"})
                )
            ),
            "OpenCode: Internal error (model not found)"
        );
        assert_eq!(
            plain_error(
                k,
                &err(429, "Too Many Requests", json!({"resetsAt": "18:05"}))
            ),
            "OpenCode hit the endpoint's rate limit. It resets at 18:05."
        );
        assert_eq!(
            plain_error(k, &err(-1, "", Value::Null)),
            "OpenCode: error -1"
        );
        assert!(plain_error(k, &err(-1, "Quota exceeded", Value::Null)).contains("quota"));
    }
}
