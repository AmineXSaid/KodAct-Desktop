//! An endpoint profile, in the form each other CLI reads it. The key never
//! goes into a file or onto a command line: each CLI is told the name of an
//! environment variable, and the key is only in that variable.
//!
//! - OpenCode takes its whole config inline (`OPENCODE_CONFIG_CONTENT`), so
//!   nothing is written.
//! - OMP reads providers only from `~/.omp/agent/models.yml`. You chose to
//!   have KodAct keep a `kodact` block there; nothing else in the file is
//!   touched, comments included.

use std::path::PathBuf;

use serde_json::{json, Map, Value};

use crate::endpoints::{Profile, Wire};

/// The variables the key travels in.
pub const OPENCODE_KEY_VAR: &str = "KODACT_OPENCODE_KEY";
pub const OMP_KEY_VAR: &str = "KODACT_OMP_KEY";

/// The provider id both CLIs know the profile by: models are `kodact/<id>`.
pub const PROVIDER: &str = "kodact";

/// The base URL each SDK wants: it adds its own route (`/chat/completions`,
/// `/messages`, `/models/<id>:generateContent`).
pub fn sdk_base_url(p: &Profile) -> String {
    let url = p.chat_url();
    match p.wire {
        Wire::Openai => url
            .strip_suffix("/chat/completions")
            .unwrap_or(&url)
            .to_string(),
        Wire::Anthropic => url.strip_suffix("/messages").unwrap_or(&url).to_string(),
        Wire::Gemini => p.base_url.trim().trim_end_matches('/').to_string(),
    }
}

/// A remote chat's model calls come back here through `model_proxy`, so
/// the remote CLI gets `base` in place of the real address and no headers
/// (the proxy adds them, with the key). The SDK base URL it ends up with is
/// exactly `base`.
pub fn through_proxy(p: &Profile, base: &str) -> Profile {
    let mut out = p.clone();
    out.headers.clear();
    out.base_url = base.trim_end_matches('/').to_string();
    out.chat_path = match p.wire {
        Wire::Openai => Some("/chat/completions".into()),
        Wire::Anthropic => Some("/messages".into()),
        Wire::Gemini => None,
    };
    out
}

/// What the proxy keeps for such a chat: the real SDK base URL and the
/// headers that carry the key and the profile's own ones.
pub fn proxy_route(p: &Profile, token: Option<&str>) -> (String, Vec<(String, String)>) {
    let base = sdk_base_url(p);
    let mut headers: Vec<(String, String)> = token
        .map(|t| {
            crate::endpoints::auth_headers(p.wire, &base, t)
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect()
        })
        .unwrap_or_default();
    headers.extend(p.headers.iter().map(|(k, v)| (k.clone(), v.clone())));
    (base, headers)
}

fn model(p: &Profile) -> String {
    p.model.trim().trim_start_matches("models/").to_string()
}

// ---------------------------------------------------------------- OpenCode

/// The AI SDK package OpenCode loads for the profile's wire.
fn opencode_package(w: Wire) -> &'static str {
    match w {
        Wire::Openai => "@ai-sdk/openai-compatible",
        Wire::Anthropic => "@ai-sdk/anthropic",
        Wire::Gemini => "@ai-sdk/google",
    }
}

/// OpenCode's inline config with the profile as the `kodact` provider and
/// its model as the default, laid over any config already in
/// `OPENCODE_CONFIG_CONTENT`.
pub fn opencode_config(p: &Profile, existing: Option<&str>) -> Result<String, String> {
    let mut root: Value = match existing.map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => serde_json::from_str(s)
            .map_err(|e| format!("OPENCODE_CONFIG_CONTENT isn't JSON: {e}"))?,
        None => json!({}),
    };
    if !root.is_object() {
        return Err("OPENCODE_CONFIG_CONTENT isn't a JSON object".into());
    }
    let id = model(p);
    let mut options = json!({
        "baseURL": sdk_base_url(p),
        "apiKey": format!("{{env:{OPENCODE_KEY_VAR}}}"),
    });
    if !p.headers.is_empty() {
        options["headers"] = json!(p.headers);
    }
    let mut entry = json!({ "name": p.display_name.clone().unwrap_or_else(|| id.clone()) });
    if let Some(w) = p.capabilities.context_window.filter(|w| *w > 0) {
        entry["limit"] = json!({ "context": w, "output": (w / 4).min(32_000) });
    }
    let provider = json!({
        "npm": opencode_package(p.wire),
        "name": format!("KodAct: {}", p.name),
        "options": options,
        "models": { id.clone(): entry },
    });
    let obj = root.as_object_mut().expect("checked above");
    let providers = obj
        .entry("provider")
        .or_insert_with(|| Value::Object(Map::new()));
    if !providers.is_object() {
        *providers = Value::Object(Map::new());
    }
    providers[PROVIDER] = provider;
    obj.insert("model".into(), json!(format!("{PROVIDER}/{id}")));
    Ok(root.to_string())
}

/// OpenCode's environment for the profile.
pub fn opencode_env(
    p: &Profile,
    token: Option<String>,
    existing: Option<&str>,
) -> Result<Vec<(String, String)>, String> {
    let mut env = vec![(
        "OPENCODE_CONFIG_CONTENT".to_string(),
        opencode_config(p, existing)?,
    )];
    env.push((OPENCODE_KEY_VAR.into(), token.unwrap_or_default()));
    Ok(env)
}

// ---------------------------------------------------------------- OMP

/// OMP's name for the profile's wire.
fn omp_api(w: Wire) -> &'static str {
    match w {
        Wire::Openai => "openai-completions",
        Wire::Anthropic => "anthropic-messages",
        Wire::Gemini => "google-generative-ai",
    }
}

/// A header that likely carries a secret: OMP would need it written into
/// models.yml, so the profile isn't used with OMP.
fn secret_header(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    ["auth", "key", "token", "secret", "cookie", "password"]
        .iter()
        .any(|w| n.contains(w))
}

/// A YAML string: JSON's quoting is YAML's double-quoted style.
fn q(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// The `kodact:` block for `providers:`, indented by `indent` spaces.
pub fn omp_block(p: &Profile, indent: usize) -> Result<String, String> {
    if let Some(h) = p.headers.keys().find(|h| secret_header(h)) {
        return Err(format!(
            "This profile sends a secret in its {h} header. OMP can only read headers from models.yml, so the profile can't be used with OMP without writing that secret to disk."
        ));
    }
    let i = " ".repeat(indent);
    let id = model(p);
    let mut lines = vec![
        format!("{i}{PROVIDER}:"),
        format!("{i}  # Written by KodAct desktop from the \"{}\" profile. KodAct rewrites this block; the rest of the file is yours.", p.name.replace('"', "'")),
        format!("{i}  baseUrl: {}", q(&sdk_base_url(p))),
        format!("{i}  api: {}", omp_api(p.wire)),
        format!("{i}  apiKey: {OMP_KEY_VAR}"),
    ];
    if !p.headers.is_empty() {
        lines.push(format!("{i}  headers:"));
        for (k, v) in &p.headers {
            lines.push(format!("{i}    {}: {}", q(k), q(v)));
        }
    }
    lines.push(format!("{i}  models:"));
    lines.push(format!("{i}    - id: {}", q(&id)));
    lines.push(format!(
        "{i}      name: {}",
        q(p.display_name.as_deref().unwrap_or(&id))
    ));
    if let Some(w) = p.capabilities.context_window.filter(|w| *w > 0) {
        lines.push(format!("{i}      contextWindow: {w}"));
    }
    Ok(lines.join("\n"))
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// A line that says something (not blank, not only a comment).
fn content(line: &str) -> bool {
    let t = line.trim();
    !t.is_empty() && !t.starts_with('#')
}

fn is_key(line: &str, key: &str) -> bool {
    let t = line.trim_start();
    let rest = t
        .strip_prefix(key)
        .or_else(|| t.strip_prefix(&format!("\"{key}\"")))
        .or_else(|| t.strip_prefix(&format!("'{key}'")));
    match rest.and_then(|r| r.strip_prefix(':')) {
        Some(after) => {
            let after = after.trim();
            after.is_empty() || after.starts_with('#')
        }
        None => false,
    }
}

/// `text` (a models.yml) with its `providers.kodact` block set to the
/// profile's: replaced where it is, else added at the end of `providers:`.
/// Everything else stays as written.
pub fn put_omp_block(text: &str, p: &Profile) -> Result<String, String> {
    let before = parse(text)?;
    let lines: Vec<&str> = text.lines().collect();
    let providers = lines
        .iter()
        .position(|l| indent_of(l) == 0 && content(l) && l.trim_start().starts_with("providers:"));
    let out = match providers {
        None => {
            let mut s = text.trim_end().to_string();
            if !s.is_empty() {
                s.push_str("\n\n");
            }
            s.push_str("providers:\n");
            s.push_str(&omp_block(p, 2)?);
            s.push('\n');
            s
        }
        Some(at) => {
            if !is_key(lines[at], "providers") {
                return Err("models.yml writes providers on one line; KodAct only edits the usual block form, so add the kodact provider by hand or change it to a block.".into());
            }
            // The section runs to the next top-level key.
            let end = (at + 1..lines.len())
                .find(|&k| content(lines[k]) && indent_of(lines[k]) == 0)
                .unwrap_or(lines.len());
            let child = (at + 1..end)
                .find(|&k| content(lines[k]))
                .map(|k| indent_of(lines[k]))
                .unwrap_or(2)
                .max(1);
            let block = omp_block(p, child)?;
            let mine =
                (at + 1..end).find(|&k| indent_of(lines[k]) == child && is_key(lines[k], PROVIDER));
            let mut out: Vec<String> = vec![];
            match mine {
                Some(start) => {
                    let stop = (start + 1..end)
                        .find(|&k| content(lines[k]) && indent_of(lines[k]) <= child)
                        .unwrap_or(end);
                    // Blank lines and comments just before the next entry
                    // belong to it.
                    let mut stop = stop;
                    while stop > start + 1 && !content(lines[stop - 1]) {
                        stop -= 1;
                    }
                    out.extend(lines[..start].iter().map(|s| s.to_string()));
                    out.extend(block.lines().map(str::to_string));
                    out.extend(lines[stop..].iter().map(|s| s.to_string()));
                }
                None => {
                    let mut last = end;
                    while last > at + 1 && !content(lines[last - 1]) {
                        last -= 1;
                    }
                    out.extend(lines[..last].iter().map(|s| s.to_string()));
                    out.extend(block.lines().map(str::to_string));
                    out.extend(lines[last..].iter().map(|s| s.to_string()));
                }
            }
            let mut s = out.join("\n");
            s.push('\n');
            s
        }
    };
    // Checked before it is written: it parses, the block reads back as the
    // profile, and every other provider and key is as it was.
    let after = parse(&out)?;
    let strip = |mut d: yaml_rust2::Yaml| {
        if let yaml_rust2::Yaml::Hash(h) = &mut d {
            if let Some(yaml_rust2::Yaml::Hash(ps)) =
                h.get_mut(&yaml_rust2::Yaml::String("providers".into()))
            {
                ps.remove(&yaml_rust2::Yaml::String(PROVIDER.into()));
            }
            h.remove(&yaml_rust2::Yaml::String("providers".into()))
                .filter(|v| !matches!(v, yaml_rust2::Yaml::Hash(m) if m.is_empty()))
                .map(|v| h.insert(yaml_rust2::Yaml::String("providers".into()), v));
        }
        d
    };
    if strip(before) != strip(after.clone()) {
        return Err("KodAct couldn't add its block to models.yml without changing the rest, so it left the file alone.".into());
    }
    let got = &after["providers"][PROVIDER];
    if got["baseUrl"].as_str() != Some(sdk_base_url(p).as_str())
        || got["models"][0]["id"].as_str() != Some(model(p).as_str())
    {
        return Err(
            "KodAct's block in models.yml didn't read back as written, so it left the file alone."
                .into(),
        );
    }
    Ok(out)
}

fn parse(text: &str) -> Result<yaml_rust2::Yaml, String> {
    if text.trim().is_empty() {
        return Ok(yaml_rust2::Yaml::Hash(Default::default()));
    }
    let docs = yaml_rust2::YamlLoader::load_from_str(text)
        .map_err(|e| format!("models.yml doesn't parse ({e}), so KodAct left it alone"))?;
    match docs.into_iter().next() {
        Some(d @ yaml_rust2::Yaml::Hash(_)) => Ok(d),
        Some(yaml_rust2::Yaml::Null) | None => Ok(yaml_rust2::Yaml::Hash(Default::default())),
        Some(_) => Err("models.yml isn't a map of settings, so KodAct left it alone".into()),
    }
}

/// OMP's models.yml: `~/.omp/agent/models.yml`.
pub fn omp_models_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)?;
    Some(home.join(".omp").join("agent").join("models.yml"))
}

/// Sets the `kodact` block in OMP's models.yml, making the file if needed.
/// Unchanged files aren't rewritten.
pub fn write_omp_models(p: &Profile) -> Result<PathBuf, String> {
    let path = omp_models_path().ok_or("no home folder to find OMP's models.yml in")?;
    let old = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("couldn't read {}: {e}", path.display())),
    };
    let new = put_omp_block(&old, p)?;
    if new != old {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let part = path.with_extension("yml.kodact-part");
        std::fs::write(&part, &new)
            .map_err(|e| format!("couldn't write {}: {e}", path.display()))?;
        std::fs::rename(&part, &path)
            .map_err(|e| format!("couldn't write {}: {e}", path.display()))?;
    }
    Ok(path)
}

/// The same on a remote machine (WSL, SSH, a dev container), for the
/// setting that allows it: the file is read there, changed here, and
/// written back in one step.
pub fn write_remote_omp_models(
    target: &crate::remote::Target,
    p: &Profile,
    extra: &crate::remote::Extra,
) -> Result<(), String> {
    let wait = std::time::Duration::from_secs(20);
    let read = r#"f="$HOME/.omp/agent/models.yml"; if [ -f "$f" ]; then cat "$f"; fi"#;
    let old = crate::remote::run(target, read, &[], b"", wait, extra)
        .map_err(|e| format!("couldn't read OMP's models.yml there: {e}"))?;
    let old = String::from_utf8(old).map_err(|_| "OMP's models.yml there isn't text")?;
    let new = put_omp_block(&old, p)?;
    if new == old {
        return Ok(());
    }
    let write = r#"d="$HOME/.omp/agent"; mkdir -p "$d" && cat > "$d/models.yml.kodact-part" && mv "$d/models.yml.kodact-part" "$d/models.yml""#;
    crate::remote::run(target, write, &[], new.as_bytes(), wait, extra)
        .map(|_| ())
        .map_err(|e| format!("couldn't write OMP's models.yml there: {e}"))
}

/// OMP's environment for the profile.
pub fn omp_env(token: Option<String>) -> Vec<(String, String)> {
    vec![(OMP_KEY_VAR.into(), token.unwrap_or_default())]
}

/// The model OMP is started on.
pub fn omp_model(p: &Profile) -> String {
    format!("{PROVIDER}/{}", model(p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::endpoints::{Auth, Capabilities};

    fn profile(wire: Wire, url: &str) -> Profile {
        Profile {
            name: "Work gateway".into(),
            base_url: url.into(),
            wire,
            model: "glm-4.6".into(),
            display_name: None,
            chat_path: None,
            headers: Default::default(),
            auth: Auth::Bearer {
                token: "${secret:work}".into(),
            },
            capabilities: Capabilities {
                context_window: Some(200_000),
                ..Default::default()
            },
        }
    }

    #[test]
    fn base_urls_end_where_each_sdk_adds_its_route() {
        assert_eq!(
            sdk_base_url(&profile(Wire::Openai, "https://gw.example/v1")),
            "https://gw.example/v1"
        );
        assert_eq!(
            sdk_base_url(&profile(Wire::Openai, "https://gw.example")),
            "https://gw.example/v1"
        );
        assert_eq!(
            sdk_base_url(&profile(Wire::Anthropic, "https://api.anthropic.com")),
            "https://api.anthropic.com/v1"
        );
        assert_eq!(
            sdk_base_url(&profile(
                Wire::Gemini,
                "https://generativelanguage.googleapis.com/v1beta/"
            )),
            "https://generativelanguage.googleapis.com/v1beta"
        );
    }

    #[test]
    fn opencode_gets_the_profile_inline_with_the_key_only_named() {
        let mut p = profile(Wire::Openai, "https://gw.example/v1");
        p.headers.insert("X-Team".into(), "core".into());
        let env = opencode_env(
            &p,
            Some("sk-secret".into()),
            Some(r#"{"theme":"dark","provider":{"other":{"npm":"x"}}}"#),
        )
        .unwrap();
        let cfg: Value = serde_json::from_str(&env[0].1).unwrap();
        assert_eq!(env[0].0, "OPENCODE_CONFIG_CONTENT");
        assert_eq!(cfg["model"], "kodact/glm-4.6");
        assert_eq!(cfg["theme"], "dark", "the rest of an existing config stays");
        assert_eq!(cfg["provider"]["other"]["npm"], "x");
        let k = &cfg["provider"]["kodact"];
        assert_eq!(k["npm"], "@ai-sdk/openai-compatible");
        assert_eq!(k["options"]["baseURL"], "https://gw.example/v1");
        assert_eq!(k["options"]["apiKey"], "{env:KODACT_OPENCODE_KEY}");
        assert_eq!(k["options"]["headers"]["X-Team"], "core");
        assert_eq!(k["models"]["glm-4.6"]["limit"]["context"], 200_000);
        assert!(
            !env[0].1.contains("sk-secret"),
            "the key is never in the config"
        );
        assert_eq!(
            env[1],
            (OPENCODE_KEY_VAR.to_string(), "sk-secret".to_string())
        );
        assert_eq!(
            serde_json::from_str::<Value>(
                &opencode_config(&profile(Wire::Anthropic, "https://api.anthropic.com"), None)
                    .unwrap()
            )
            .unwrap()["provider"]["kodact"]["npm"],
            "@ai-sdk/anthropic"
        );
        assert!(opencode_config(&p, Some("[1]")).is_err());
    }

    #[test]
    fn a_new_models_yml_holds_only_our_block() {
        let p = profile(Wire::Anthropic, "https://api.anthropic.com");
        let out = put_omp_block("", &p).unwrap();
        let y = &yaml_rust2::YamlLoader::load_from_str(&out).unwrap()[0];
        let k = &y["providers"]["kodact"];
        assert_eq!(k["api"].as_str(), Some("anthropic-messages"));
        assert_eq!(k["apiKey"].as_str(), Some(OMP_KEY_VAR));
        assert_eq!(k["baseUrl"].as_str(), Some("https://api.anthropic.com/v1"));
        assert_eq!(k["models"][0]["contextWindow"].as_i64(), Some(200_000));
        assert_eq!(omp_model(&p), "kodact/glm-4.6");
    }

    #[test]
    fn your_models_yml_keeps_everything_but_our_block() {
        let mine = "# my providers\nproviders:\n    local:\n        baseUrl: http://localhost:11434/v1   # ollama\n        api: openai-completions\n\n    kodact:\n        baseUrl: \"https://old.example/v1\"\n        api: openai-completions\n        models:\n            - id: old\n\n    zed:\n        api: openai-completions\n# trailing\ndefaults:\n    model: local/llama\n";
        let p = profile(Wire::Openai, "https://gw.example/v1");
        let out = put_omp_block(mine, &p).unwrap();
        assert!(
            out.contains("baseUrl: http://localhost:11434/v1   # ollama"),
            "comments stay"
        );
        assert!(out.contains("# my providers") && out.contains("# trailing"));
        assert!(!out.contains("old.example"));
        let y = &yaml_rust2::YamlLoader::load_from_str(&out).unwrap()[0];
        assert_eq!(
            y["providers"]["kodact"]["baseUrl"].as_str(),
            Some("https://gw.example/v1")
        );
        assert_eq!(
            y["providers"]["zed"]["api"].as_str(),
            Some("openai-completions")
        );
        assert_eq!(y["defaults"]["model"].as_str(), Some("local/llama"));
        // Writing it again changes nothing.
        assert_eq!(put_omp_block(&out, &p).unwrap(), out);

        // No kodact yet: added at the end of providers, before the next key.
        let mine =
            "providers:\n  local:\n    api: openai-completions\n\ndefaults:\n  model: local/x\n";
        let out = put_omp_block(mine, &p).unwrap();
        let y = &yaml_rust2::YamlLoader::load_from_str(&out).unwrap()[0];
        assert_eq!(
            y["providers"]["kodact"]["api"].as_str(),
            Some("openai-completions")
        );
        assert_eq!(
            y["providers"]["local"]["api"].as_str(),
            Some("openai-completions")
        );
        assert_eq!(y["defaults"]["model"].as_str(), Some("local/x"));

        // A file without providers gets them added.
        let out = put_omp_block("defaults:\n  model: a/b\n", &p).unwrap();
        let y = &yaml_rust2::YamlLoader::load_from_str(&out).unwrap()[0];
        assert_eq!(y["defaults"]["model"].as_str(), Some("a/b"));
        assert!(!y["providers"]["kodact"].is_badvalue());
    }

    #[test]
    fn a_file_kodact_cant_edit_safely_is_left_alone() {
        let p = profile(Wire::Openai, "https://gw.example/v1");
        assert!(put_omp_block("providers: {local: {api: x}}\n", &p).is_err());
        assert!(put_omp_block("providers:\n  - not: a map\n  bad: [\n", &p).is_err());
        let mut s = p.clone();
        s.headers.insert("X-Api-Key".into(), "sk".into());
        assert!(omp_block(&s, 2).unwrap_err().contains("X-Api-Key"));
    }

    #[test]
    fn the_key_never_lands_in_the_yaml() {
        let p = profile(Wire::Openai, "https://gw.example/v1");
        let out = put_omp_block("", &p).unwrap();
        assert!(!out.contains("secret:work") && !out.contains("sk-"));
        assert_eq!(
            omp_env(Some("sk-1".into())),
            vec![(OMP_KEY_VAR.to_string(), "sk-1".to_string())]
        );
    }

    #[test]
    fn a_proxied_profile_points_the_sdk_at_the_proxy() {
        let base = "http://127.0.0.1:41234/p/tok";
        for (wire, url) in [
            (Wire::Openai, "https://gw.example/v1"),
            (Wire::Anthropic, "https://api.anthropic.example"),
            (
                Wire::Gemini,
                "https://generativelanguage.googleapis.com/v1beta",
            ),
        ] {
            let mut p = profile(wire, url);
            p.headers.insert("x-team".into(), "a".into());
            let q = through_proxy(&p, base);
            assert_eq!(sdk_base_url(&q), base, "{wire:?}");
            assert!(q.headers.is_empty());
            let (real, headers) = proxy_route(&p, Some("sk-1"));
            assert_eq!(real, sdk_base_url(&p));
            assert!(headers.iter().any(|(k, v)| k == "x-team" && v == "a"));
            assert!(headers.iter().any(|(_, v)| v.contains("sk-1")));
            // The key is never in what the remote CLI reads.
            assert!(!opencode_config(&q, None).unwrap().contains("sk-1"));
        }
    }
}
