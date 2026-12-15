//! OpenCode (`opencode acp`). Its quirks, as Orca found them:
//!
//! - It must be told it runs under an ACP client (`OPENCODE_CLIENT=acp`).
//! - 1.x can't ask its own questions over ACP: its question tool is
//!   switched off there (`OPENCODE_ENABLE_QUESTION_TOOL=false`).
//! - Its modes are `build` and `plan`.
//! - A diff with no old text is a new file.

use crate::acp::dialect::{plain_error, Dialect};
use crate::acp::transport::RpcError;
use crate::agents::detect::Version;
use crate::agents::{profile_map, AgentKind};
use crate::endpoints::Profile;

pub struct OpenCode;

impl Dialect for OpenCode {
    fn kind(&self) -> AgentKind {
        AgentKind::Opencode
    }
    fn diff_without_old_text_is_new_file(&self) -> bool {
        true
    }
    fn default_mode(&self) -> &'static str {
        "build"
    }
    fn model_id(&self, model: &str) -> String {
        format!("{}/{model}", profile_map::PROVIDER)
    }
    fn error_text(&self, e: &RpcError) -> String {
        let lower = e.message.to_lowercase();
        if lower.contains("providermodelnotfound") || lower.contains("model not found") {
            return "OpenCode doesn't know the profile's model. Check the model name in Settings > Models.".into();
        }
        plain_error(AgentKind::Opencode, e)
    }
}

/// Arguments and environment for `opencode acp` on the profile.
/// `existing` is any `OPENCODE_CONFIG_CONTENT` already set, kept under ours.
pub fn launch(
    profile: &Profile,
    token: Option<String>,
    version: Option<Version>,
    existing: Option<&str>,
) -> Result<(Vec<String>, Vec<(String, String)>), String> {
    let mut env = vec![("OPENCODE_CLIENT".to_string(), "acp".to_string())];
    if version.is_some_and(|v| v.0 < 2) {
        env.push(("OPENCODE_ENABLE_QUESTION_TOOL".into(), "false".into()));
    }
    env.extend(profile_map::opencode_env(profile, token, existing)?);
    Ok((vec!["acp".to_string()], env))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::endpoints::{Auth, Wire};
    use serde_json::Value;

    fn p() -> Profile {
        Profile {
            name: "p".into(),
            base_url: "https://gw.example/v1".into(),
            wire: Wire::Openai,
            model: "qwen3-coder".into(),
            display_name: None,
            chat_path: None,
            headers: Default::default(),
            auth: Auth::None,
            capabilities: Default::default(),
        }
    }

    #[test]
    fn starts_as_an_acp_client_and_hides_questions_on_1x() {
        let (args, env) = launch(&p(), Some("k".into()), Some((1, 18, 31)), None).unwrap();
        assert_eq!(args, vec!["acp"]);
        let get = |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        assert_eq!(get("OPENCODE_CLIENT").as_deref(), Some("acp"));
        assert_eq!(
            get("OPENCODE_ENABLE_QUESTION_TOOL").as_deref(),
            Some("false")
        );
        assert_eq!(get(profile_map::OPENCODE_KEY_VAR).as_deref(), Some("k"));
        assert!(get("OPENCODE_CONFIG_CONTENT")
            .unwrap()
            .contains("kodact/qwen3-coder"));
        let (_, env) = launch(&p(), None, Some((2, 0, 14)), None).unwrap();
        assert!(!env
            .iter()
            .any(|(n, _)| n == "OPENCODE_ENABLE_QUESTION_TOOL"));
        assert!(
            !env.iter().any(|(_, v)| v.contains("acp ")),
            "nothing secret on a command line"
        );
    }

    #[test]
    fn its_fixes() {
        let d = OpenCode;
        assert!(d.diff_without_old_text_is_new_file());
        assert_eq!((d.default_mode(), d.plan_mode()), ("build", "plan"));
        assert_eq!(d.model_id("x"), "kodact/x");
        let e = RpcError {
            code: -32603,
            message: "ProviderModelNotFoundError".into(),
            data: Value::Null,
        };
        assert!(d.error_text(&e).contains("Settings > Models"));
    }
}
