//! The demo's world (`KODACT_DEMO=1`): three endpoints with a health record,
//! so the status bar and the model chip have something to say. Held in
//! memory only; nothing here is read from or written to your config.

use crate::endpoints::{Auth, Capabilities, Effort, Endpoints, Profile, Wire};
use crate::health::{EndpointHealth, ModelHealth, Store};
use crate::reasoning_detect::Reasoning;

fn profile(name: &str, url: &str, model: &str) -> Profile {
    Profile {
        name: name.into(),
        base_url: url.into(),
        wire: Wire::Anthropic,
        model: model.into(),
        display_name: Some(model.into()),
        chat_path: None,
        headers: Default::default(),
        auth: Auth::None,
        capabilities: Capabilities {
            context_window: Some(200_000),
            effort: true,
            effort_levels: Some(vec![Effort::Low, Effort::Medium, Effort::High]),
            reasoning: Some(Reasoning::Levels(vec![
                Effort::Low,
                Effort::Medium,
                Effort::High,
            ])),
            ..Default::default()
        },
    }
}

/// The three profiles: opus-5.5 and sonnet-5.5 on this computer, haiku-5.5
/// on a hosted gateway. opus-5.5 is the one in use.
pub fn endpoints() -> Endpoints {
    Endpoints {
        selected: Some("opus-5.5".into()),
        sync_interval_minutes: 0.,
        profiles: vec![
            profile("opus-5.5", "http://127.0.0.1:4610", "opus-5.5"),
            profile("sonnet-5.5", "http://127.0.0.1:4611", "sonnet-5.5"),
            profile("haiku-5.5", "https://gateway.example.com", "haiku-5.5"),
        ],
    }
}

/// Each profile answered its last check: the local ones in 41 and 63 ms.
pub fn health(e: &Endpoints) -> Store {
    let now = crate::health::now_ms();
    e.profiles
        .iter()
        .zip([41, 63, 212])
        .map(|(p, ms)| {
            (
                p.name.clone(),
                EndpointHealth {
                    fingerprint: p.fingerprint(),
                    last_synced_at: Some(now),
                    error: None,
                    models: vec![ModelHealth {
                        id: p.model.clone(),
                        servable: true,
                        ms,
                        detail: None,
                        checked_at: now,
                    }],
                    listed_context: Some(200_000),
                    syncing: false,
                },
            )
        })
        .collect()
}
