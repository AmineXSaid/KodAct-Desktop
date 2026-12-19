//! An error in words: what happened, what to do next, and the raw text
//! behind a Details disclosure. Used by the chat's error card, the endpoint
//! form in Settings, and the toasts, so a failure reads as a calm sentence
//! instead of a server's reply thrown at you.

/// The message a chat gets when it is sent with no model to answer it.
/// The composer stops that send before it happens (`AppState::send`), so
/// this only shows for a retry or an old chat that has it.
pub const NO_MODEL: &str =
    "Set up an endpoint first: KodAct needs a model to answer. Open the model menu to add one.";

/// The one step that would fix it, offered as a button beside the words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fix {
    /// Nothing more than the words (and Retry, where the card has it).
    None,
    /// Pick another model: the composer's model menu.
    ChooseModel,
    /// The endpoint itself (its key, its address): Settings › Models.
    Endpoints,
    /// KodAct CLI (or another coding CLI) couldn't start: Settings › Coding CLIs.
    Clis,
}

/// An error, said for a person.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    /// What happened, in a few words.
    pub headline: String,
    /// What to do about it, in a sentence. May be empty.
    pub todo: String,
    /// The raw text, for the Details disclosure. None when the words above
    /// already are the whole of it.
    pub detail: Option<String>,
    pub fix: Fix,
}

/// The recognised errors: headline, what to do, the fix.
fn known(raw: &str) -> Option<(&'static str, &'static str, Fix)> {
    let s = raw.to_lowercase();
    let has = |needles: &[&str]| needles.iter().any(|n| s.contains(n));
    if remote_sentence(&s) {
        return None;
    }
    Some(if raw == NO_MODEL || has(&["set up an endpoint first"]) {
        (
            "Choose a model to start",
            "KodAct needs a model to answer. Pick one in the model menu, or set up an endpoint.",
            Fix::ChooseModel,
        )
    } else if has(&["thought_signature", "thought signature"]) {
        (
            "This model can't use tools through this route",
            "It needs its \"thought signature\" sent back with every tool call, and the \
             OpenAI-compatible route through the gateway drops it. Plain answers still work; \
             for work that uses tools, pick another model.",
            Fix::ChooseModel,
        )
    } else if has(&["no active connection", "no credentials", "not connected"]) {
        (
            "The gateway has no account for this model's provider",
            "Connect the provider in the gateway's dashboard, or pick another model.",
            Fix::ChooseModel,
        )
    } else if has(&[
        "invalid api key",
        "invalid_api_key",
        "incorrect api key",
        "invalid x-api-key",
        "authentication_error",
        "unauthorized",
        "http 401",
        "401 ",
    ]) {
        (
            "The endpoint refused the key",
            "Check the key for this endpoint in Settings › Models.",
            Fix::Endpoints,
        )
    } else if has(&[
        "insufficient_quota",
        "insufficient balance",
        "insufficient credit",
        "credit balance",
        "payment required",
        "billing",
        "http 402",
    ]) {
        (
            "The provider account is out of credit",
            "Add credit with the provider, or pick another model.",
            Fix::ChooseModel,
        )
    } else if has(&[
        "rate limit",
        "rate_limit",
        "too many requests",
        "http 429",
        "quota",
    ]) {
        (
            "The model is busy or out of quota",
            "Wait a moment and retry, or pick another model.",
            Fix::None,
        )
    } else if has(&[
        "context length",
        "context_length",
        "maximum context",
        "too many tokens",
        "prompt is too long",
    ]) {
        (
            "The conversation is too long for this model",
            "Compact the chat (/compact), or pick a model with a longer context.",
            Fix::ChooseModel,
        )
    } else if has(&[
        "model_not_found",
        "model not found",
        "does not exist",
        "unknown model",
        "no such model",
    ]) {
        (
            "The endpoint doesn't know this model",
            "Pick another model, or check its id in Settings › Models.",
            Fix::ChooseModel,
        )
    } else if has(&["forbidden", "http 403", "permission_denied"]) {
        (
            "The endpoint turned the request away",
            "The key may not have access to this model. Check it in Settings › Models, or pick another model.",
            Fix::Endpoints,
        )
    } else if has(&["kodact cli wasn't found"]) {
        (
            "KodAct CLI wasn't found",
            "Reinstall KodAct, or set KODACT_CLI to its full path. Settings › Coding CLIs shows where KodAct looked.",
            Fix::Clis,
        )
    } else if has(&["could not start", "couldn't start kodact"]) {
        (
            "KodAct couldn't start the coding CLI",
            "Check that it's installed in Settings › Coding CLIs, then retry.",
            Fix::Clis,
        )
    } else if has(&[
        "certificate",
        "tls handshake",
        "ssl",
        "self signed",
        "self-signed",
    ]) {
        (
            "The endpoint's certificate wasn't trusted",
            "Check the address in Settings › Models. A local server usually wants http://, not https://.",
            Fix::Endpoints,
        )
    } else if has(&[
        "connection refused",
        "error sending request",
        "dns error",
        "failed to lookup address",
        "tcp connect",
        "network is unreachable",
        "no route to host",
        "connection reset",
        "could not connect",
        "couldn't connect",
        "connect error",
        "failed to connect",
    ]) {
        (
            "Couldn't reach the endpoint",
            "Check that the server is running and that its address in Settings › Models is right.",
            Fix::Endpoints,
        )
    } else if has(&["timed out", "timeout", "deadline exceeded"]) {
        (
            "The endpoint took too long to answer",
            "It may be busy or starting up. Wait a moment and retry.",
            Fix::None,
        )
    } else if has(&[
        "http 500",
        "http 502",
        "http 503",
        "http 504",
        "internal server error",
        "bad gateway",
        "service unavailable",
        "gateway timeout",
        "overloaded",
    ]) {
        (
            "The endpoint had a problem on its side",
            "This is usually brief. Wait a moment and retry.",
            Fix::None,
        )
    } else if has(&["http 404", "404 not found", "status 404", "404 page not found"]) {
        (
            "Nothing answered at that address",
            "Check the endpoint's address in Settings › Models. Many end in /v1.",
            Fix::Endpoints,
        )
    } else if has(&[
        "exited before answering",
        "kodact stopped",
        "kodact isn't running",
        "broken pipe",
        "stopped before it answered",
    ]) {
        (
            "KodAct stopped before it finished",
            "Retry, and it picks the conversation up where it was.",
            Fix::None,
        )
    } else {
        return None;
    })
}

/// Whether a line reads as a sentence someone wrote for a person, rather
/// than a server's reply or a program's error: short, one line, no JSON,
/// no address, no code.
/// A remote connection's own sentences (`remote::Error`) already say what
/// happened and what to do, often starting with the host's name: they pass
/// through as written.
fn remote_sentence(lower: &str) -> bool {
    [
        "isn't a known host",
        "refused the sign-in",
        "name not resolved",
        "refused the connection",
        "connection timed out)",
        "key has changed since",
        "your next message reconnects",
    ]
    .iter()
    .any(|n| lower.contains(n))
}

fn plain(line: &str) -> bool {
    let l = line.trim();
    let lower = l.to_lowercase();
    if remote_sentence(&lower) && !l.is_empty() && !l.contains(['{', '}']) {
        return true;
    }
    !l.is_empty()
        && l.chars().count() <= 220
        && l.chars().next().is_some_and(|c| c.is_uppercase())
        && !l.contains(['{', '}', '[', ']', '<', '>', '`'])
        && !lower.contains("http://")
        && !lower.contains("https://")
        && !lower.contains("os error")
        && !lower.starts_with("error")
        && !lower.contains("panicked")
        && !lower.contains("traceback")
}

/// `raw` said for a person: a known error in KodAct's words (the raw text
/// kept for Details); a sentence already written for a person as it is;
/// anything else under a plain headline, the raw text behind Details.
pub fn problem(raw: &str) -> Problem {
    let raw = raw.trim();
    if let Some((headline, todo, fix)) = known(raw) {
        // Our own words need no Details.
        let detail = (raw != NO_MODEL).then(|| raw.to_string());
        return Problem {
            headline: headline.into(),
            todo: todo.into(),
            detail,
            fix,
        };
    }
    let mut lines = raw.lines();
    let first = lines.next().unwrap_or_default().trim();
    let rest: Vec<&str> = lines.map(str::trim).filter(|l| !l.is_empty()).collect();
    if plain(first) {
        // "Headline. What to do." splits at its first sentence.
        let (headline, todo) = match first.find(". ") {
            Some(at) => (&first[..at], first[at + 2..].trim()),
            None => (first.trim_end_matches('.'), ""),
        };
        return Problem {
            headline: headline.to_string(),
            todo: todo.to_string(),
            detail: (!rest.is_empty()).then(|| rest.join("\n")),
            fix: Fix::None,
        };
    }
    Problem {
        headline: "Something went wrong".into(),
        todo: "Retry, or open Details to see what happened.".into(),
        detail: (!raw.is_empty()).then(|| raw.to_string()),
        fix: Fix::None,
    }
}

/// An endpoint's answer to a check or a model list (`health.rs`,
/// `endpoints.rs` write these as clauses: "nothing answers at host. Start
/// the server…", "it lists models only with a key (HTTP 401) (it said:
/// …): paste one"), as a card for the form: its own first sentence for the
/// headline when it has one, else `doing`; what it says to do, then
/// `extra`; the server's own words ("it said") folded into Details.
pub fn endpoint_problem(doing: &str, raw: &str, extra: &str) -> Problem {
    let raw = raw.trim();
    let mut clause = raw.to_string();
    // "(it said: …)" and "(HTTP 401)": the details, not the sentence.
    for open in ["(it said: ", "(HTTP "] {
        while let Some(at) = clause.find(open) {
            let end = clause[at..].find(')').map_or(clause.len(), |e| at + e + 1);
            clause.replace_range(at..end, "");
        }
    }
    let clause = clause.split_whitespace().collect::<Vec<_>>().join(" ");
    let clause = clause.replace(" :", ":");
    let clause = clause.trim().trim_end_matches('.').to_string();
    let detail = (clause != raw.trim_end_matches('.')).then(|| raw.to_string());
    let join = |a: &str, b: &str| match (a.is_empty(), b.is_empty()) {
        (true, _) => b.to_string(),
        (_, true) => a.to_string(),
        _ => format!("{a} {b}"),
    };
    let readable = !clause.is_empty()
        && clause.chars().count() <= 400
        && !clause.contains(['{', '[', '<'])
        && !clause.to_lowercase().contains("os error");
    if !readable {
        return match known(raw) {
            Some((headline, todo, fix)) => Problem {
                headline: headline.into(),
                todo: join(todo, extra),
                detail: Some(raw.to_string()),
                fix,
            },
            None => Problem {
                headline: doing.into(),
                todo: join("Open Details to see what the endpoint said.", extra),
                detail: (!raw.is_empty()).then(|| raw.to_string()),
                fix: Fix::None,
            },
        };
    }
    // "Headline. What to do" or "headline: what to do".
    let split = [". ", ": "]
        .iter()
        .filter_map(|sep| clause.find(sep).map(|at| (at, sep.len())))
        .min();
    let (headline, todo) = match split {
        Some((at, n)) => (
            sentence_case(&clause[..at]),
            join(&format!("{}.", sentence_case(clause[at + n..].trim())), extra),
        ),
        // Nothing to lead with: the sentence is the headline.
        None if doing.is_empty() => (sentence_case(&clause), extra.to_string()),
        None => (
            doing.to_string(),
            join(&format!("{}.", sentence_case(&clause)), extra),
        ),
    };
    Problem {
        headline,
        todo,
        detail,
        fix: Fix::None,
    }
}

/// The first letter capitalised.
fn sentence_case(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// A toast that carries an error ("Couldn't save it: Permission denied (os
/// error 13)"): its lead as written, the reason said plainly and cut to a
/// line, so it can be read before the toast leaves. The answer says
/// whether it was an error (such a toast stays up longer).
pub fn tidy_toast(text: &str) -> (String, bool) {
    let lower = text.to_lowercase();
    let error = ["couldn't ", "could not ", "can't ", "cannot ", "failed"]
        .iter()
        .any(|w| lower.starts_with(w))
        || lower.contains(" didn't work")
        || lower.contains("os error");
    if !error {
        return (text.to_string(), false);
    }
    let Some(at) = text.find(": ") else {
        return (text.to_string(), true);
    };
    let (lead, reason) = (&text[..at], text[at + 2..].trim());
    let reason = os_words(reason);
    let reason = reason.trim_end_matches('.').trim();
    if reason.is_empty() {
        return (format!("{lead}."), true);
    }
    // One line, not a paragraph.
    let first = reason.lines().next().unwrap_or_default();
    let cut: String = if first.chars().count() > 140 {
        let mut s: String = first.chars().take(139).collect();
        s.push('…');
        s
    } else {
        first.to_string()
    };
    let mut c = cut.chars();
    let cut: String = c
        .next()
        .map(|f| f.to_lowercase().chain(c).collect())
        .unwrap_or_default();
    (format!("{lead}: {cut}."), true)
}

/// The operating system's and the network's errors in words, the code
/// dropped.
fn os_words(reason: &str) -> String {
    let lower = reason.to_lowercase();
    let said = [
        ("connection refused", "the server couldn't be reached"),
        ("error sending request", "the server couldn't be reached"),
        ("dns error", "the server couldn't be reached"),
        ("failed to lookup address", "the server couldn't be reached"),
        ("network is unreachable", "the network couldn't be reached"),
        ("timed out", "it took too long to answer"),
        ("certificate", "the server's certificate wasn't trusted"),
        ("no such file or directory", "it wasn't found"),
        ("the system cannot find the file", "it wasn't found"),
        ("the system cannot find the path", "it wasn't found"),
        ("permission denied", "permission was denied"),
        ("access is denied", "permission was denied"),
        ("file exists", "something with that name is already there"),
        ("already exists", "something with that name is already there"),
        ("no space left", "the disk is full"),
        ("read-only file system", "that place is read-only"),
        ("directory not empty", "the folder isn't empty"),
        ("is a directory", "that's a folder"),
        ("not a directory", "that isn't a folder"),
    ];
    if let Some((_, words)) = said.iter().find(|(k, _)| lower.contains(k)) {
        return words.to_string();
    }
    // A leftover code: "(os error 5)".
    match reason.find(" (os error") {
        Some(at) => reason[..at].to_string(),
        None => reason.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_errors_are_said_in_words() {
        let gemini = r#"API Error: HTTP 400 (error) from http://127.0.0.1:36036/p/x/chat/completions: [{"error":{"code":400,"message":"Function call is missing a thought_signature in functionCall parts."}}]"#;
        assert_eq!(
            problem(gemini).headline,
            "This model can't use tools through this route"
        );
        assert_eq!(
            problem("HTTP 429: Too Many Requests").headline,
            "The model is busy or out of quota"
        );
        assert!(known("something else entirely").is_none());
    }

    #[test]
    fn no_model_offers_the_model_menu_and_no_details() {
        let p = problem(NO_MODEL);
        assert_eq!(p.headline, "Choose a model to start");
        assert_eq!(p.fix, Fix::ChooseModel);
        assert!(p.detail.is_none());
    }

    #[test]
    fn a_missing_cli_points_at_coding_clis() {
        let p = problem("could not start KodAct CLI: No such file or directory (os error 2)");
        assert_eq!(p.headline, "KodAct couldn't start the coding CLI");
        assert_eq!(p.fix, Fix::Clis);
        assert!(p.detail.unwrap().contains("os error 2"));
    }

    #[test]
    fn an_unreachable_endpoint_points_at_its_settings() {
        for raw in [
            "error sending request for url (http://127.0.0.1:9/v1/chat/completions): tcp connect error: Connection refused (os error 111)",
            "API Error: dns error: failed to lookup address information",
        ] {
            let p = problem(raw);
            assert_eq!(p.headline, "Couldn't reach the endpoint", "{raw}");
            assert_eq!(p.fix, Fix::Endpoints);
            assert_eq!(p.detail.as_deref(), Some(raw));
        }
        assert_eq!(problem("HTTP 401 Unauthorized").fix, Fix::Endpoints);
        assert_eq!(
            problem("HTTP 503 Service Unavailable").headline,
            "The endpoint had a problem on its side"
        );
        assert_eq!(
            problem("HTTP 404 page not found").headline,
            "Nothing answered at that address"
        );
    }

    #[test]
    fn a_remote_sentence_passes_through() {
        let p = problem("devbox didn't answer (connection timed out).");
        assert_eq!(p.headline, "devbox didn't answer (connection timed out)");
        assert!(p.detail.is_none());
        let p = problem("The connection to devbox ended. Your next message reconnects and picks the conversation up.");
        assert_eq!(p.headline, "The connection to devbox ended");
        assert_eq!(p.todo, "Your next message reconnects and picks the conversation up.");
    }

    #[test]
    fn a_plain_sentence_keeps_its_words_and_the_rest_goes_to_details() {
        let p = problem("This endpoint needs a key.");
        assert_eq!(p.headline, "This endpoint needs a key");
        assert!(p.todo.is_empty() && p.detail.is_none());
        let p = problem("KodAct stopped (exit code 3).\nthread 'main' panicked at src/x.rs");
        assert_eq!(p.headline, "KodAct stopped before it finished");
        assert!(p.detail.unwrap().contains("panicked"));
    }

    #[test]
    fn anything_else_hides_behind_details() {
        let raw = r#"{"error":{"message":"weird","type":"x"}}"#;
        let p = problem(raw);
        assert_eq!(p.headline, "Something went wrong");
        assert_eq!(p.detail.as_deref(), Some(raw));
    }

    #[test]
    fn an_endpoint_check_reads_as_a_headline_and_a_step() {
        let p = endpoint_problem(
            "The check didn't go through",
            "nothing answers at 127.0.0.1:9. Start the server on this PC, then check again",
            "",
        );
        assert_eq!(p.headline, "Nothing answers at 127.0.0.1:9");
        assert_eq!(p.todo, "Start the server on this PC, then check again.");
        assert!(p.detail.is_none());
        let p = endpoint_problem(
            "Couldn't list the models",
            "it lists models only with a key (HTTP 401) (it said: invalid x-api-key): paste one",
            "You can still type the model id.",
        );
        assert_eq!(p.headline, "It lists models only with a key");
        assert_eq!(p.todo, "Paste one. You can still type the model id.");
        assert!(p.detail.unwrap().contains("invalid x-api-key"));
        let p = endpoint_problem("Couldn't list the models", "HTTP 500", "");
        assert_eq!(p.headline, "Couldn't list the models");
        let p = endpoint_problem(
            "The model didn't answer the check",
            r#"{"error":{"message":"boom"}}"#,
            "",
        );
        assert_eq!(p.headline, "The model didn't answer the check");
        assert!(p.detail.is_some());
        // A form's own sentence, alone.
        let p = endpoint_problem("", "Pick or type a model.", "");
        assert_eq!((p.headline.as_str(), p.todo.as_str()), ("Pick or type a model", ""));
        let p = endpoint_problem("", "The endpoint listed no chat models: type the model id.", "");
        assert_eq!(p.headline, "The endpoint listed no chat models");
        assert_eq!(p.todo, "Type the model id.");
    }

    #[test]
    fn error_toasts_are_tidied_and_last_longer() {
        assert_eq!(
            tidy_toast("Couldn't save it: Permission denied (os error 13)"),
            ("Couldn't save it: permission was denied.".to_string(), true)
        );
        assert_eq!(
            tidy_toast("Could not open it: weird failure (os error 99)"),
            ("Could not open it: weird failure.".to_string(), true)
        );
        assert_eq!(
            tidy_toast("Duplicated the chat."),
            ("Duplicated the chat.".to_string(), false)
        );
        let long = format!("Couldn't push: {}", "x".repeat(300));
        assert!(tidy_toast(&long).0.chars().count() < 170);
        assert_eq!(
            tidy_toast("Couldn't check for updates: error sending request for url (https://x): connection refused."),
            ("Couldn't check for updates: the server couldn't be reached.".to_string(), true)
        );
    }
}
