//! A line of text taken from Markdown for a place that shows only a line: a
//! sidebar row, a search hit, the palette, a notification. The syntax goes
//! (backticks, `**`, `#`, link brackets) and the words stay, and a line too
//! long is cut at a word with an ellipsis, never mid-word.

/// `md` as one plain line: its inline Markdown taken out, its whitespace
/// run together.
pub fn plain(md: &str) -> String {
    let mut out = String::with_capacity(md.len());
    for line in md.lines() {
        let line = block_marks(line.trim());
        if line.is_empty() || line.chars().all(|c| matches!(c, '`' | '-' | '*' | '_' | '=' | '~')) {
            continue;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&inline(line));
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The first line of `md` that says something, plain, cut to `max`.
pub fn first_line(md: &str, max: usize) -> Option<String> {
    md.lines()
        .map(plain)
        .find(|l| !l.is_empty())
        .map(|l| clip(&l, max))
}

/// `text` on one line, cut to at most `max` characters at the last word
/// that fits, with an ellipsis.
pub fn clip(text: &str, max: usize) -> String {
    let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() <= max {
        return one;
    }
    let room: String = one.chars().take(max.saturating_sub(1)).collect();
    // Back to the last space, unless that would leave almost nothing (one
    // long word): then the cut stays where it fell.
    let whole_word = one.chars().nth(room.chars().count()) == Some(' ');
    let cut = match room.rfind(' ') {
        _ if whole_word => room.as_str(),
        Some(at) if room[..at].chars().count() >= max / 2 => &room[..at],
        _ => room.as_str(),
    };
    format!("{}…", cut.trim_end_matches([' ', ',', ';', ':', '.', '-']))
}

/// A line without what makes it a heading, a list item or a quote.
fn block_marks(line: &str) -> &str {
    let mut l = line;
    loop {
        let before = l;
        l = l.trim_start_matches('>').trim_start();
        let hashes = l.len() - l.trim_start_matches('#').len();
        if hashes > 0 && hashes <= 6 && l[hashes..].starts_with(' ') {
            l = l[hashes..].trim_start();
        }
        for mark in ["- [ ] ", "- [x] ", "- [X] ", "- ", "* ", "+ "] {
            if let Some(rest) = l.strip_prefix(mark) {
                l = rest.trim_start();
            }
        }
        // "1. " and "1) ".
        let digits = l.len() - l.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits > 0 && (l[digits..].starts_with(". ") || l[digits..].starts_with(") ")) {
            l = l[digits + 2..].trim_start();
        }
        if l == before {
            return l;
        }
    }
}

/// A line's inline marks taken out: code spans keep their text, emphasis
/// marks go, a link or picture keeps its words. A `_` or `*` inside a word
/// (`snake_case`, `2*3`) is a character, not emphasis, and stays.
fn inline(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '`' => {
                // A code span: its text, without the fence.
                let run = chars[i..].iter().take_while(|&&x| x == '`').count();
                let fence: String = "`".repeat(run);
                let rest: String = chars[i + run..].iter().collect();
                if let Some(end) = rest.find(&fence) {
                    out.push_str(rest[..end].trim());
                    i += run + rest[..end].chars().count() + run;
                } else {
                    i += run;
                }
                continue;
            }
            '*' | '_' | '~' => {
                let run = chars[i..].iter().take_while(|&&x| x == c).count();
                let before = i.checked_sub(1).map(|j| chars[j]);
                let after = chars.get(i + run).copied();
                let inside = before.is_some_and(char::is_alphanumeric)
                    && after.is_some_and(char::is_alphanumeric);
                if inside && c != '*' || (c == '*' && inside && run == 1) {
                    out.extend(std::iter::repeat_n(c, run));
                } else if c == '~' && run == 1 {
                    out.push('~');
                }
                i += run;
                continue;
            }
            '!' if chars.get(i + 1) == Some(&'[') => {
                i += 1;
                continue;
            }
            '[' => {
                // [words](url): the words.
                let rest: String = chars[i + 1..].iter().collect();
                if let Some(close) = rest.find("](") {
                    let after = &rest[close + 2..];
                    if let Some(end) = after.find(')') {
                        out.push_str(&rest[..close]);
                        i += 1 + rest[..close].chars().count() + 2 + after[..end].chars().count() + 1;
                        continue;
                    }
                }
            }
            '<' => {
                // <https://…> autolinks and stray tags: the address, no brackets.
                let rest: String = chars[i + 1..].iter().collect();
                if let Some(end) = rest.find('>') {
                    let inner = &rest[..end];
                    if inner.contains("://") || inner.contains('@') {
                        out.push_str(inner);
                    }
                    if !inner.contains(' ') {
                        i += 1 + inner.chars().count() + 1;
                        continue;
                    }
                }
            }
            _ => {}
        }
        out.push(c);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_leaves_only_its_words() {
        assert_eq!(plain("Fixed the `redirect` in **auth.ts**."), "Fixed the redirect in auth.ts.");
        assert_eq!(plain("## Summary\n- Ran `cargo test`"), "Summary Ran cargo test");
        assert_eq!(plain("See [the docs](https://x.dev/a) and ![logo](l.png)"), "See the docs and logo");
        assert_eq!(plain("> _quoted_ and ~~gone~~ words"), "quoted and gone words");
        assert_eq!(plain("1. First\n2) Second"), "First Second");
        assert_eq!(plain("```rust\nfn main() {}\n```"), "rust fn main() {}");
        assert_eq!(plain("- [x] Done it"), "Done it");
    }

    #[test]
    fn characters_inside_words_stay() {
        assert_eq!(plain("set snake_case and 2*3 in __init__"), "set snake_case and 2*3 in init");
        assert_eq!(plain("use `a_b` then *c*"), "use a_b then c");
        assert_eq!(plain("a #hashtag, not a heading"), "a #hashtag, not a heading");
        assert_eq!(plain("x < y and y > z"), "x < y and y > z");
    }

    #[test]
    fn a_long_line_is_cut_at_a_word() {
        assert_eq!(clip("short", 10), "short");
        assert_eq!(clip("Fixed the login redirect loop", 16), "Fixed the login…");
        assert_eq!(clip("one, two, three", 11), "one, two…");
        // One long word is cut where it falls.
        assert_eq!(clip("abcdefghijklmnop", 8), "abcdefg…");
        assert!(clip(&"word ".repeat(40), 30).chars().count() <= 30);
    }

    #[test]
    fn the_first_line_that_says_something() {
        assert_eq!(first_line("\n---\n## **Done**\nrest", 40).as_deref(), Some("Done"));
        assert_eq!(first_line("```\n\n```", 40), None);
    }
}
