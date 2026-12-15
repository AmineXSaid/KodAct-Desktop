//! A permission request (`session/request_permission`) as the app's card,
//! and the card's answer as the option the agent offered.

use serde_json::{json, Value};

use crate::backend::Scope;

/// One button the agent offered: its id and kind (`allow_once`,
/// `allow_always`, `reject_once`, `reject_always`).
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub id: String,
    pub kind: String,
    pub name: String,
}

pub fn choices(params: &Value) -> Vec<Choice> {
    params["options"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|o| {
            Some(Choice {
                id: o["optionId"].as_str()?.to_string(),
                kind: o["kind"].as_str().unwrap_or_default().to_string(),
                name: o["name"].as_str().unwrap_or_default().to_string(),
            })
        })
        .collect()
}

/// The agent's option for the card's verdict: "always" when the card was
/// answered for longer than this once and the agent offers it, else once.
/// None when the agent offered nothing that fits (the answer is then
/// "cancelled", which every agent must take).
pub fn pick(choices: &[Choice], allow: bool, scope: Scope) -> Option<&Choice> {
    let (always, once) = if allow {
        ("allow_always", "allow_once")
    } else {
        ("reject_always", "reject_once")
    };
    let want_always = allow && !matches!(scope, Scope::Once);
    let find = |k: &str| choices.iter().find(|c| c.kind == k);
    if want_always {
        find(always).or_else(|| find(once))
    } else {
        find(once).or_else(|| find(always))
    }
}

/// The JSON-RPC result for the card's answer.
pub fn outcome(choice: Option<&Choice>) -> Value {
    match choice {
        Some(c) => json!({ "outcome": { "outcome": "selected", "optionId": c.id } }),
        None => cancelled(),
    }
}

pub fn cancelled() -> Value {
    json!({ "outcome": { "outcome": "cancelled" } })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> Vec<Choice> {
        choices(&json!({"options":[
            {"optionId":"a1","name":"Allow once","kind":"allow_once"},
            {"optionId":"a2","name":"Always allow","kind":"allow_always"},
            {"optionId":"r1","name":"Reject","kind":"reject_once"}]}))
    }

    #[test]
    fn the_cards_verdict_picks_the_agents_option() {
        let o = opts();
        assert_eq!(pick(&o, true, Scope::Once).unwrap().id, "a1");
        assert_eq!(pick(&o, true, Scope::Chat).unwrap().id, "a2");
        assert_eq!(pick(&o, false, Scope::Once).unwrap().id, "r1");
        assert_eq!(pick(&o, false, Scope::Chat).unwrap().id, "r1");
        assert_eq!(
            outcome(pick(&o, true, Scope::Once)),
            json!({"outcome":{"outcome":"selected","optionId":"a1"}})
        );
    }

    #[test]
    fn falls_back_when_the_agent_offers_less() {
        let only_once = choices(&json!({"options":[{"optionId":"y","kind":"allow_once"}]}));
        assert_eq!(pick(&only_once, true, Scope::Chat).unwrap().id, "y");
        assert_eq!(pick(&only_once, false, Scope::Once), None);
        assert_eq!(outcome(None), json!({"outcome":{"outcome":"cancelled"}}));
    }
}
