//! Markdown that turns into what it means as you type, as in Claude's chat
//! box. `* ` becomes a bullet the moment you press space, `# ` makes the
//! line a heading, `> ` a quote, and closing `**bold**`, `*italic*`,
//! `` `code` `` or `~~struck~~` takes its marks away and leaves the words
//! styled. A Shift+Enter in a list starts its next item; on an empty item
//! it ends the list.
//!
//! The box holds the text as you see it (`shown`); the styles that took
//! the marks' place are kept here, as ranges of it, and move as you edit.
//! What is sent is Markdown again (`markdown`), so KodAct reads exactly
//! what you meant.

use std::ops::Range;

/// The bullet a `-`, `*` or `+` list item shows.
pub const BULLET: &str = "• ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Bold,
    Italic,
    Code,
    Strike,
    /// The whole line is a heading of this level.
    Heading(u8),
    /// The whole line is a quote.
    Quote,
}

impl Mark {
    /// A line's mark grows as you type at its end; a word's doesn't
    /// (after `**bold**`, what you type next is plain).
    fn grows(self) -> bool {
        matches!(self, Mark::Heading(_) | Mark::Quote)
    }

    /// The Markdown around a word's mark.
    fn delimiter(self) -> &'static str {
        match self {
            Mark::Bold => "**",
            Mark::Italic => "*",
            Mark::Code => "`",
            Mark::Strike => "~~",
            Mark::Heading(_) | Mark::Quote => "",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RichDraft {
    /// The text as the box shows it.
    pub shown: String,
    /// The styles that took the marks' place, as ranges of `shown`.
    pub spans: Vec<(Range<usize>, Mark)>,
}

/// What an edit asks of the box: its new text, and where the caret goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rewrite {
    pub text: String,
    pub caret: usize,
}

impl RichDraft {
    /// A draft from Markdown (a message put back in the box to edit): its
    /// marks turn into what they mean, as if typed.
    pub fn from_markdown(md: &str) -> Self {
        let mut out = RichDraft::default();
        let mut fence = false;
        for (n, line) in md.split('\n').enumerate() {
            if n > 0 {
                out.shown.push('\n');
            }
            let t = line.trim_start();
            if t.starts_with("```") || t.starts_with("~~~") {
                fence = !fence;
                out.shown.push_str(line);
                continue;
            }
            if fence {
                out.shown.push_str(line);
                continue;
            }
            let (line_mark, rest) = line_rule(line);
            match &line_mark {
                Some(LineRule::Bullet(indent)) => {
                    out.shown.push_str(indent);
                    out.shown.push_str(BULLET);
                }
                Some(LineRule::Mark(_)) | None => {}
            }
            let body_start = out.shown.len();
            out.push_inline(rest);
            if let Some(LineRule::Mark(m)) = line_mark {
                out.spans.push((body_start..out.shown.len(), m));
            }
        }
        out.spans.sort_by_key(|(r, _)| r.start);
        out
    }

    /// Append `s` to `shown`, its closed inline marks turned into spans.
    fn push_inline(&mut self, s: &str) {
        let mut i = 0;
        while i < s.len() {
            let found = ["`", "**", "~~", "*", "_"].iter().find_map(|m| {
                if !s[i..].starts_with(m) {
                    return None;
                }
                let inner = i + m.len();
                let close = find_close(s, inner, m)?;
                Some((*m, inner, close))
            });
            match found {
                Some((m, inner, close)) => {
                    let mark = match m {
                        "`" => Mark::Code,
                        "**" => Mark::Bold,
                        "~~" => Mark::Strike,
                        _ => Mark::Italic,
                    };
                    let at = self.shown.len();
                    self.shown.push_str(&s[inner..close]);
                    self.spans.push((at..self.shown.len(), mark));
                    i = close + m.len();
                }
                None => {
                    let c = s[i..].chars().next().expect("in bounds");
                    self.shown.push(c);
                    i += c.len_utf8();
                }
            }
        }
    }

    /// What to send: the Markdown the draft means.
    pub fn markdown(&self) -> String {
        let mut out = String::with_capacity(self.shown.len() + 16);
        let mut spans = self.spans.clone();
        spans.sort_by_key(|(r, _)| r.start);
        let mut line_start = true;
        let s = &self.shown;
        let mut i = 0;
        loop {
            // Closings first, then openings, at this position.
            for (r, m) in spans.iter().rev() {
                if r.end == i && !m.grows() {
                    out.push_str(m.delimiter());
                }
            }
            if line_start {
                // A line's mark says itself at the line's start.
                if let Some((_, m)) = spans.iter().find(|(r, m)| m.grows() && r.start == i) {
                    match m {
                        Mark::Heading(n) => {
                            out.push_str(&"#".repeat(*n as usize));
                            out.push(' ');
                        }
                        Mark::Quote => out.push_str("> "),
                        _ => {}
                    }
                }
                let lead = s[i..].len() - s[i..].trim_start_matches(' ').len();
                if s[i + lead..].starts_with(BULLET) {
                    out.push_str(&s[i..i + lead]);
                    out.push_str("- ");
                    i += lead + BULLET.len();
                    line_start = false;
                    continue;
                }
                line_start = false;
            }
            for (r, m) in &spans {
                if r.start == i && !m.grows() && r.end > r.start {
                    out.push_str(m.delimiter());
                }
            }
            let Some(c) = s[i..].chars().next() else { break };
            out.push(c);
            i += c.len_utf8();
            if c == '\n' {
                line_start = true;
            }
        }
        out
    }

    /// The box's text changed to `now`: move the spans with the edit, then
    /// apply what a single key typed asks (a bullet, a heading, a closed
    /// mark, the next list item). `caret` is where the caret is in `now`.
    /// Returns the box's new text and caret when a rule rewrote it.
    pub fn edit(&mut self, now: &str, caret: usize) -> Option<Rewrite> {
        if now == self.shown {
            return None;
        }
        let old = std::mem::take(&mut self.shown);
        let (a, del_end, ins) = diff(&old, now);
        let delta = ins as isize - (del_end - a) as isize;
        let map = |x: usize| -> usize {
            if x <= a {
                x
            } else if x >= del_end {
                (x as isize + delta) as usize
            } else {
                a
            }
        };
        let pure_insert = del_end == a;
        let mut spans = vec![];
        for (r, m) in std::mem::take(&mut self.spans) {
            // Typing at a word's mark's edges stays outside it; at a
            // line's mark's edges, inside (the heading goes on).
            let start = if pure_insert {
                if r.start > a || (r.start == a && !m.grows()) {
                    r.start + ins
                } else {
                    r.start
                }
            } else {
                map(r.start)
            };
            let end = if pure_insert {
                if r.end > a || (r.end == a && m.grows()) {
                    r.end + ins
                } else {
                    r.end
                }
            } else {
                map(r.end)
            };
            let mut range = start..end.max(start);
            // A line's mark never runs past its line.
            if m.grows() {
                if let Some(nl) = now[range.clone()].find('\n') {
                    range.end = range.start + nl;
                }
            }
            if !range.is_empty() || m.grows() {
                spans.push((range, m));
            }
        }
        // A line's mark whose line is gone goes with it.
        spans.retain(|(r, m)| !m.grows() || r.start <= now.len());
        self.shown = now.to_string();
        self.spans = spans;
        let typed = &now[a..a + ins];
        if !pure_insert || typed.chars().count() != 1 || caret != a + ins {
            return None;
        }
        self.apply_rule(a, typed)
    }

    /// The rules a key typed at `at` sets off.
    fn apply_rule(&mut self, at: usize, typed: &str) -> Option<Rewrite> {
        let s = self.shown.clone();
        let line_start = s[..at].rfind('\n').map_or(0, |i| i + 1);
        let in_code = self.spans.iter().any(|(r, m)| *m == Mark::Code && r.start < at && at <= r.end);
        // Inside a code span, closed or still open, nothing turns.
        let open_tick = s[line_start..at].matches('`').count() % 2 == 1;
        if in_fence(&s, line_start) || in_code || (open_tick && typed != "`") {
            return None;
        }
        match typed {
            " " => {
                let before = &s[line_start..at];
                if self.spans.iter().any(|(r, m)| m.grows() && r.start == line_start && !r.is_empty()) {
                    return None;
                }
                let indent_len = before.len() - before.trim_start_matches(' ').len();
                let word = &before[indent_len..];
                if matches!(word, "*" | "-" | "+") {
                    let text = format!("{}{BULLET}{}", &s[..line_start + indent_len], &s[at + 1..]);
                    let caret = line_start + indent_len + BULLET.len();
                    return Some(self.replace(text, caret, line_start + indent_len, at + 1, BULLET.len()));
                }
                let hashes = word.chars().take_while(|c| *c == '#').count();
                if indent_len == 0 && (1..=6).contains(&hashes) && hashes == word.len() {
                    let text = format!("{}{}", &s[..line_start], &s[at + 1..]);
                    let mut r = self.replace(text, line_start, line_start, at + 1, 0);
                    self.add_line_mark(line_start, Mark::Heading(hashes as u8));
                    r.text = self.shown.clone();
                    return Some(r);
                }
                if indent_len == 0 && word == ">" {
                    let text = format!("{}{}", &s[..line_start], &s[at + 1..]);
                    let mut r = self.replace(text, line_start, line_start, at + 1, 0);
                    self.add_line_mark(line_start, Mark::Quote);
                    r.text = self.shown.clone();
                    return Some(r);
                }
                None
            }
            "\n" => self.continue_list(at, line_start),
            "`" | "*" | "_" | "~" => self.close_mark(at, line_start),
            _ => None,
        }
    }

    /// Shift+Enter after a list item starts the next; after an empty one,
    /// ends the list.
    fn continue_list(&mut self, at: usize, line_start: usize) -> Option<Rewrite> {
        let s = self.shown.clone();
        let line = &s[line_start..at];
        let indent_len = line.len() - line.trim_start_matches(' ').len();
        let body = &line[indent_len..];
        let next = if let Some(rest) = body.strip_prefix(BULLET) {
            Some((BULLET.to_string(), rest.trim().is_empty()))
        } else {
            let digits = body.chars().take_while(|c| c.is_ascii_digit()).count();
            let rest = &body[digits..];
            if (1..=9).contains(&digits) && (rest.starts_with(". ") || rest.starts_with(") ")) {
                let n: u32 = body[..digits].parse().ok()?;
                Some((format!("{}{} ", n + 1, &rest[..1]), rest[2..].trim().is_empty()))
            } else {
                None
            }
        }?;
        let (marker, empty) = next;
        if empty {
            // An empty item: the list ends, the line is blank again.
            let text = format!("{}{}", &s[..line_start], &s[at + 1..]);
            return Some(self.replace(text, line_start, line_start, at + 1, 0));
        }
        let indent = &line[..indent_len];
        let text = format!("{}{indent}{marker}{}", &s[..at + 1], &s[at + 1..]);
        let caret = at + 1 + indent.len() + marker.len();
        Some(self.replace(text, caret, at + 1, at + 1, indent.len() + marker.len()))
    }

    /// A closing mark typed at `at`: `**x**`, `*x*`, `_x_`, `` `x` `` or
    /// `~~x~~` on this line loses its marks and keeps its words, styled.
    fn close_mark(&mut self, at: usize, line_start: usize) -> Option<Rewrite> {
        let s = self.shown.clone();
        let end = at + 1;
        for (m, mark) in [("**", Mark::Bold), ("~~", Mark::Strike), ("`", Mark::Code), ("*", Mark::Italic), ("_", Mark::Italic)] {
            if !s[..end].ends_with(m) || end - m.len() < line_start {
                continue;
            }
            let close = end - m.len();
            // `**` half typed is not an italic's close.
            if m == "*" && (s[..close].ends_with('*') || s[end..].starts_with('*')) {
                continue;
            }
            if m == "~~" && s[..close].ends_with('~') {
                continue;
            }
            let Some(open) = find_open(&s[line_start..close], m).map(|o| o + line_start) else {
                continue;
            };
            let inner = open + m.len();
            if close <= inner {
                continue;
            }
            let words = &s[inner..close];
            if mark != Mark::Code && (words.starts_with(char::is_whitespace) || words.ends_with(char::is_whitespace)) {
                continue;
            }
            // `_` inside a word (snake_case) is not emphasis.
            if m == "_" && s[..open].chars().last().is_some_and(char::is_alphanumeric) {
                continue;
            }
            // Its words keep any style they had, now inside the new one.
            let text = format!("{}{words}{}", &s[..open], &s[end..]);
            let shift_in = m.len();
            let mut spans = vec![];
            for (r, k) in std::mem::take(&mut self.spans) {
                let fix = |x: usize| {
                    if x <= open {
                        x
                    } else if x <= close {
                        x - shift_in
                    } else {
                        x - 2 * shift_in
                    }
                };
                spans.push((fix(r.start)..fix(r.end), k));
            }
            spans.push((open..open + words.len(), mark));
            spans.sort_by_key(|(r, _)| r.start);
            self.spans = spans;
            self.shown = text.clone();
            return Some(Rewrite { text, caret: open + words.len() });
        }
        None
    }

    /// Replace `from..to` of `shown` (already done in `text`) with `put`
    /// bytes, moving the spans after it.
    fn replace(&mut self, text: String, caret: usize, from: usize, to: usize, put: usize) -> Rewrite {
        let delta = put as isize - (to - from) as isize;
        for (r, _) in &mut self.spans {
            let fix = |x: usize| {
                if x >= to {
                    (x as isize + delta) as usize
                } else if x > from {
                    from + put
                } else {
                    x
                }
            };
            *r = fix(r.start)..fix(r.end);
        }
        self.shown = text.clone();
        Rewrite { text, caret }
    }

    /// Make the line starting at `line_start` a heading or quote.
    fn add_line_mark(&mut self, line_start: usize, mark: Mark) {
        let end = self.shown[line_start..]
            .find('\n')
            .map_or(self.shown.len(), |i| line_start + i);
        self.spans.retain(|(r, m)| !(m.grows() && r.start == line_start));
        self.spans.push((line_start..end, mark));
        self.spans.sort_by_key(|(r, _)| r.start);
    }
}

/// A line's own Markdown: a list's bullet or a heading's or quote's mark,
/// and the rest of the line.
enum LineRule {
    Bullet(String),
    Mark(Mark),
}

fn line_rule(line: &str) -> (Option<LineRule>, &str) {
    let indent_len = line.len() - line.trim_start_matches(' ').len();
    let body = &line[indent_len..];
    for m in ["- ", "* ", "+ "] {
        if let Some(rest) = body.strip_prefix(m) {
            return (Some(LineRule::Bullet(line[..indent_len].to_string())), rest);
        }
    }
    if indent_len == 0 {
        let hashes = body.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && body[hashes..].starts_with(' ') {
            return (Some(LineRule::Mark(Mark::Heading(hashes as u8))), &body[hashes + 1..]);
        }
        if let Some(rest) = body.strip_prefix("> ") {
            return (Some(LineRule::Mark(Mark::Quote)), rest);
        }
    }
    (None, line)
}

/// Where `m` closes after `inner` in `s`, when what it holds is words.
fn find_close(s: &str, inner: usize, m: &str) -> Option<usize> {
    let close = s[inner..].find(m).map(|k| inner + k)?;
    if close == inner {
        return None;
    }
    let words = &s[inner..close];
    if m != "`" && (words.starts_with(char::is_whitespace) || words.ends_with(char::is_whitespace)) {
        return None;
    }
    if m == "*" && (words.starts_with('*') || s[close + 1..].starts_with('*')) {
        return None;
    }
    if m == "_" {
        let before = s[..inner - 1].chars().last();
        let after = s[close + 1..].chars().next();
        if before.is_some_and(char::is_alphanumeric) || after.is_some_and(char::is_alphanumeric) {
            return None;
        }
    }
    Some(close)
}

/// The last opening `m` in `s` (before the close just typed).
fn find_open(s: &str, m: &str) -> Option<usize> {
    let mut at = s.rfind(m)?;
    // `**` must not be the tail of a longer run, nor `*` half of a `**`.
    if m == "*" {
        while at > 0 && s[..at].ends_with('*') {
            at = s[..at - 1].rfind('*')?;
        }
        if s[at + 1..].starts_with('*') {
            return None;
        }
    }
    Some(at)
}

/// Whether the line at `line_start` sits inside a ``` code block.
fn in_fence(s: &str, line_start: usize) -> bool {
    s[..line_start]
        .lines()
        .filter(|l| {
            let t = l.trim_start();
            t.starts_with("```") || t.starts_with("~~~")
        })
        .count()
        % 2
        == 1
}

/// Where `old` and `now` differ: the edit's start, where it ends in `old`,
/// and how many bytes it put in.
fn diff(old: &str, now: &str) -> (usize, usize, usize) {
    let mut a = old
        .bytes()
        .zip(now.bytes())
        .take_while(|(x, y)| x == y)
        .count();
    while !old.is_char_boundary(a) || !now.is_char_boundary(a) {
        a -= 1;
    }
    let max_tail = old.len().min(now.len()) - a;
    let mut b = old
        .bytes()
        .rev()
        .zip(now.bytes().rev())
        .take(max_tail)
        .take_while(|(x, y)| x == y)
        .count();
    while !old.is_char_boundary(old.len() - b) || !now.is_char_boundary(now.len() - b) {
        b -= 1;
    }
    (a, old.len() - b, now.len() - b - a)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Type `keys` one at a time at the end, as the box would, applying
    /// each rewrite.
    fn typed(keys: &str) -> RichDraft {
        let mut d = RichDraft::default();
        let mut text = String::new();
        for c in keys.chars() {
            text.push(c);
            if let Some(r) = d.edit(&text, text.len()) {
                assert_eq!(r.caret, r.text.len(), "the caret stays at the end");
                text = r.text;
            }
        }
        assert_eq!(d.shown, text);
        d
    }

    #[test]
    fn a_star_and_space_become_a_bullet_at_once() {
        let d = typed("* ");
        assert_eq!(d.shown, BULLET);
        let d = typed("- milk\n");
        assert_eq!(d.shown, format!("{BULLET}milk\n{BULLET}"), "the list goes on");
        let d = typed("- milk\n\n");
        assert_eq!(d.shown, format!("{BULLET}milk\n"), "an empty item ends it");
        assert_eq!(typed("- milk\neggs").markdown(), "- milk\n- eggs");
        let d = typed("1. one\n");
        assert_eq!(d.shown, "1. one\n2. ");
        // Not at a line's start: a plain star.
        assert_eq!(typed("2 * 3").shown, "2 * 3");
    }

    #[test]
    fn closed_marks_leave_styled_words() {
        let d = typed("make **this** bold");
        assert_eq!(d.shown, "make this bold");
        assert_eq!(d.spans, vec![(5..9, Mark::Bold)]);
        assert_eq!(d.markdown(), "make **this** bold");
        let d = typed("an *aside* and `code` and ~~gone~~");
        assert_eq!(d.shown, "an aside and code and gone");
        assert_eq!(d.markdown(), "an *aside* and `code` and ~~gone~~");
        // Half typed, or about spaces, stays as typed.
        assert_eq!(typed("a ** b").shown, "a ** b");
        assert_eq!(typed("snake_case_name").shown, "snake_case_name");
        assert_eq!(typed("**half").shown, "**half");
    }

    #[test]
    fn headings_and_quotes_lose_their_marks_and_keep_the_line() {
        let d = typed("## Plan\nnext");
        assert_eq!(d.shown, "Plan\nnext");
        assert_eq!(d.spans, vec![(0..4, Mark::Heading(2))]);
        assert_eq!(d.markdown(), "## Plan\nnext");
        let d = typed("> careful");
        assert_eq!(d.shown, "careful");
        assert_eq!(d.markdown(), "> careful");
    }

    #[test]
    fn spans_move_with_edits_elsewhere() {
        let mut d = typed("a **b** c");
        assert_eq!(d.shown, "a b c");
        // Typed in front: the bold word moves along.
        d.edit("xa b c", 1);
        assert_eq!(d.spans, vec![(3..4, Mark::Bold)]);
        // Typed right after it: plain.
        d.edit("xa bz c", 5);
        assert_eq!(d.markdown(), "xa **b**z c");
        // Deleted: gone.
        d.edit("xa z c", 3);
        assert!(d.spans.is_empty());
    }

    #[test]
    fn markdown_round_trips_through_the_box() {
        let md = "## Fix\nMake the **cache** hold *shaped* lines, see `MdBlock`.\n- keep ~~all~~ some\n> careful\n```rust\nlet **x** = 1;\n```";
        let d = RichDraft::from_markdown(md);
        assert!(!d.shown.contains("**cache**"));
        assert!(d.shown.contains("let **x** = 1;"), "code blocks stay as written");
        assert_eq!(d.markdown(), md);
    }

    #[test]
    fn nothing_in_code_turns() {
        let d = typed("`a *b* c`");
        assert_eq!(d.shown, "a *b* c");
        assert_eq!(d.spans, vec![(0..7, Mark::Code)]);
        let d = typed("```\n* x");
        assert_eq!(d.shown, "```\n* x");
    }
}
