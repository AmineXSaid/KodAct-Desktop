//! OMP, oh-my-pi (`omp acp`). Its quirks, as Orca found them:
//!
//! - It runs without a pseudo-terminal under a client (`PI_NO_PTY=1`).
//! - It reads providers only from `~/.omp/agent/models.yml`: the profile
//!   goes in as the `kodact` block (`profile_map.rs`), and the chat starts
//!   on `--model kodact/<model>`.
//! - A prompt sent while it still works is turned away with `-32003`: the
//!   message is held and sent again.
//! - "No API key" means the profile's key didn't reach it.
//! - Its modes are `default` and `plan`.

use crate::acp::dialect::{plain_error, Dialect};
use crate::acp::transport::RpcError;
use crate::agents::{profile_map, AgentKind};
use crate::endpoints::Profile;

pub struct Omp;

impl Dialect for Omp {
    fn kind(&self) -> AgentKind {
        AgentKind::Omp
    }
    fn model_id(&self, model: &str) -> String {
        format!("{}/{model}", profile_map::PROVIDER)
    }
    fn is_busy(&self, e: &RpcError) -> bool {
        e.code == -32003 || e.message.to_lowercase().contains("busy")
    }
    fn error_text(&self, e: &RpcError) -> String {
        let lower = format!("{} {}", e.message, e.data).to_lowercase();
        if lower.contains("no api key")
            || lower.contains("api key not")
            || lower.contains("missing api key")
        {
            return "OMP didn't get the profile's key. Check the key in Settings > Models, then start the chat again.".into();
        }
        plain_error(AgentKind::Omp, e)
    }
}

/// Arguments and environment for `omp acp` on the profile. The profile's
/// block in models.yml is written separately (`write_models`), since a
/// remote chat writes it on the remote.
pub fn launch(profile: &Profile, token: Option<String>) -> (Vec<String>, Vec<(String, String)>) {
    let args = vec![
        "acp".to_string(),
        "--model".to_string(),
        profile_map::omp_model(profile),
    ];
    let mut env = vec![("PI_NO_PTY".to_string(), "1".to_string())];
    env.extend(profile_map::omp_env(token));
    (args, env)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::endpoints::{Auth, Wire};
    use serde_json::Value;

    #[test]
    fn starts_on_the_kodact_model_without_a_pty() {
        let p = Profile {
            name: "p".into(),
            base_url: "https://gw.example/v1".into(),
            wire: Wire::Openai,
            model: "kimi-k2".into(),
            display_name: None,
            chat_path: None,
            headers: Default::default(),
            auth: Auth::None,
            capabilities: Default::default(),
        };
        let (args, env) = launch(&p, Some("sk".into()));
        assert_eq!(args, vec!["acp", "--model", "kodact/kimi-k2"]);
        assert!(env.contains(&("PI_NO_PTY".into(), "1".into())));
        assert!(env.contains(&(profile_map::OMP_KEY_VAR.into(), "sk".into())));
        assert!(!args.iter().any(|a| a.contains("sk")));
    }

    #[test]
    fn busy_and_missing_key() {
        let d = Omp;
        assert!(d.is_busy(&RpcError {
            code: -32003,
            message: "Prompt already running".into(),
            data: Value::Null
        }));
        assert!(!d.is_busy(&RpcError {
            code: -32603,
            message: "x".into(),
            data: Value::Null
        }));
        let e = RpcError {
            code: -32000,
            message: "No API key for provider kodact".into(),
            data: Value::Null,
        };
        assert!(d.error_text(&e).contains("Settings > Models"));
        assert_eq!((d.default_mode(), d.plan_mode()), ("default", "plan"));
    }
}
