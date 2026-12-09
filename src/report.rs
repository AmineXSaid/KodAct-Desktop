//! Report a problem, with no server of ours: the report is a GitHub issue
//! the person opens in their browser, filled in from here, and submits
//! there themselves (or copies, to send some other way). Nothing leaves the
//! machine until they do.
//!
//! What goes in: what they wrote, KodAct's version and the system it runs
//! on, and, if they keep it ticked, the last entry of `crash.log` (written by
//! the panic hook in `main.rs`) with their home folder put as `~`.

use std::path::Path;

/// Where a new issue is opened.
pub const ISSUES: &str = "https://github.com/AmineXSaid/KodAct-Desktop/issues/new";
/// Lines of a crash kept: the panic and the top of its backtrace.
const MOST_LINES: usize = 40;
/// Characters of a crash kept.
const MOST_CHARS: usize = 3000;
/// Longest address a browser takes without trouble.
const MOST_URL: usize = 7500;

/// One entry of `crash.log`: when it happened (as the log stamps it) and
/// what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crash {
    pub stamp: String,
    pub text: String,
}

/// "KodAct 0.1.0 · windows x86_64".
pub fn system_info() -> String {
    format!(
        "KodAct {} · {} {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}

pub fn log_path() -> Option<std::path::PathBuf> {
    crate::profile::dir().map(|d| d.join("crash.log"))
}

/// The last crash in the log, if there is one, trimmed and with `home` put
/// as `~`. Entries start with `--- {stamp} (KodAct {version})`.
pub fn last_crash(log: &str, home: Option<&Path>) -> Option<Crash> {
    // An entry starts a line; "--- " inside a panic message doesn't count.
    let start = match log.rfind("\n--- ") {
        Some(i) => i + 1,
        None if log.starts_with("--- ") => 0,
        None => return None,
    };
    let entry = &log[start + 4..];
    let (head, rest) = entry.split_once('\n').unwrap_or((entry, ""));
    let stamp = head.split(" (KodAct").next().unwrap_or(head).trim().to_string();
    if stamp.is_empty() {
        return None;
    }
    let mut text: String = std::iter::once(format!("--- {head}"))
        .chain(rest.lines().map(str::to_string))
        .take(MOST_LINES)
        .collect::<Vec<_>>()
        .join("\n");
    text = redact(text.trim_end(), home);
    if text.chars().count() > MOST_CHARS {
        text = text.chars().take(MOST_CHARS).collect::<String>() + "\n…";
    }
    Some(Crash { stamp, text })
}

impl Crash {
    /// "Dec 8, 09:12", as people say it; the stamp itself if it won't read.
    pub fn when(&self) -> String {
        chrono::NaiveDateTime::parse_from_str(&self.stamp, "%Y-%m-%d %H:%M:%S")
            .map(|d| d.format("%b %-d, %H:%M").to_string())
            .unwrap_or_else(|_| self.stamp.clone())
    }
}

/// Reads the log; nothing if there is none.
pub fn read_last_crash() -> Option<Crash> {
    let log = std::fs::read_to_string(log_path()?).ok()?;
    let home = crate::rules::home_dir();
    last_crash(&log, home.as_deref())
}

/// The home folder, written either way round, becomes `~`.
fn redact(text: &str, home: Option<&Path>) -> String {
    let Some(home) = home.map(|h| h.to_string_lossy().to_string()) else {
        return text.to_string();
    };
    let home = home.trim_end_matches(['/', '\\']);
    if home.len() < 2 {
        return text.to_string();
    }
    let mut out = text.replace(home, "~");
    let flipped = if home.contains('\\') {
        home.replace('\\', "/")
    } else {
        home.replace('/', "\\")
    };
    if flipped != home {
        out = out.replace(&flipped, "~");
    }
    out
}

/// The issue's title: the first line of what they wrote, clipped.
pub fn title(what: &str) -> String {
    let first = what.trim().lines().next().unwrap_or("").trim();
    if first.is_empty() {
        return "Problem report".into();
    }
    let mut t: String = first.chars().take(80).collect();
    if first.chars().count() > 80 {
        t.push('…');
    }
    t
}

/// The issue's body, in Markdown, as it is shown before sending.
pub fn body(what: &str, system: &str, crash: Option<&Crash>) -> String {
    let what = what.trim();
    let mut b = format!(
        "### What happened\n\n{}\n\n### System\n\n{system}\n",
        if what.is_empty() { "_(not described)_" } else { what }
    );
    if let Some(c) = crash {
        b.push_str(&format!(
            "\n### Last crash ({})\n\n```\n{}\n```\n",
            c.stamp, c.text
        ));
    }
    b
}

/// The new-issue page, filled in. A crash too long for the address is cut
/// from its end until it fits.
pub fn issue_url(what: &str, system: &str, crash: Option<&Crash>) -> String {
    let encode = |body: &str| {
        let q = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("title", &title(what))
            .append_pair("body", body)
            .finish();
        format!("{ISSUES}?{q}")
    };
    let mut crash = crash.cloned();
    loop {
        let url = encode(&body(what, system, crash.as_ref()));
        if url.len() <= MOST_URL {
            return url;
        }
        match crash.as_mut() {
            Some(c) if c.text.lines().count() > 3 => {
                let keep = c.text.lines().count() * 2 / 3;
                c.text = c.text.lines().take(keep).collect::<Vec<_>>().join("\n") + "\n…";
            }
            _ => {
                // Their own words are too long: the issue says so, and Copy
                // report carries all of it.
                let short: String = what.chars().take(2000).collect();
                return encode(&body(
                    &format!("{short}\n\n_(cut short: the full report was copied)_"),
                    system,
                    None,
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "--- 2026-12-01 10:00:00 (KodAct 0.1.0)\nold panic\n\
--- 2026-12-08 09:12:44 (KodAct 0.1.0)\npanicked at src/ui/chat_view.rs:12:5:\nindex out of bounds\n   0: kodact::main\n             at /home/amina/src/kodact/src/main.rs:40\n";

    #[test]
    fn the_last_crash_is_read_with_the_home_folder_hidden() {
        let c = last_crash(LOG, Some(Path::new("/home/amina"))).unwrap();
        assert_eq!(c.stamp, "2026-12-08 09:12:44");
        assert_eq!(c.when(), "Dec 8, 09:12");
        assert!(c.text.starts_with("--- 2026-12-08 09:12:44 (KodAct 0.1.0)"));
        assert!(c.text.contains("index out of bounds"));
        assert!(c.text.contains("~/src/kodact/src/main.rs"));
        assert!(!c.text.contains("amina"));
        assert!(!c.text.contains("old panic"));
        assert_eq!(last_crash("", None), None);
        assert_eq!(last_crash("nothing here\n", None), None);
    }

    #[test]
    fn a_windows_home_is_hidden_either_way_round() {
        let home = Path::new(r"C:\Users\Amina");
        let text = r"at C:\Users\Amina\kodact\src\x.rs and C:/Users/Amina/y";
        assert_eq!(redact(text, Some(home)), r"at ~\kodact\src\x.rs and ~/y");
    }

    #[test]
    fn a_long_crash_is_cut_to_its_top() {
        let long = format!(
            "--- 2026-12-08 09:00:00 (KodAct 0.1.0)\n{}",
            (0..500).map(|i| format!("frame {i}\n")).collect::<String>()
        );
        let c = last_crash(&long, None).unwrap();
        assert_eq!(c.text.lines().count(), MOST_LINES);
        assert!(c.text.contains("frame 0") && !c.text.contains("frame 100"));
    }

    #[test]
    fn the_issue_is_filled_in_and_fits_an_address() {
        let c = last_crash(LOG, None);
        let url = issue_url("The chat froze\nwhen I pasted", "KodAct 0.1.0 · linux x86_64", c.as_ref());
        assert!(url.starts_with(ISSUES));
        assert!(url.contains("title=The+chat+froze&"));
        assert!(url.contains("index+out+of+bounds"));
        let huge = Crash { stamp: "x".into(), text: "frame\n".repeat(5000) };
        assert!(issue_url("x", "s", Some(&huge)).len() <= MOST_URL);
        assert!(issue_url(&"words ".repeat(5000), "s", None).len() <= MOST_URL);
        assert_eq!(title("   "), "Problem report");
        assert!(body("", "s", None).contains("_(not described)_"));
    }
}
