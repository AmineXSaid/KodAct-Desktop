//! Markdown as you type, as in Claude's chat box: what you write reads as it
//! will once sent. **Bold**, *italic*, `code`, ~~struck~~ and [links] take
//! their look, a heading's line is bold, a quote quiet, a list's marker and a
//! code block's fences stand back. The marks themselves stay in the text
//! (an editor can't hide characters) but fade to the subtle ink, so the
//! words lead. The mentions read as they do once sent: a `/skill` in its
//! colour, a `/command` or `@path` in the accent, both bold.
//!
//! The same styling serves the commit sheet (`commit_sheet.rs`), with no
//! mentions.

use std::ops::Range;

use gpui::{FontStyle, FontWeight, HighlightStyle, StrikethroughStyle, UnderlineStyle};

use super::autocomplete::Mark;
use crate::theme::Theme;

/// The styled ranges of `text`, in order and never overlapping (the editor
/// takes no overlaps): its Markdown, then its mentions (`marks`) over it.
pub fn styles(
    text: &str,
    marks: &[(Range<usize>, Mark)],
    t: &Theme,
) -> Vec<(Range<usize>, HighlightStyle)> {
    styles_rich(text, marks, &[], t)
}

/// As `styles`, with the styles a draft's marks turned into
/// (`rich_draft.rs`): bold, italic, code, struck, a heading's or a quote's
/// line.
pub fn styles_rich(
    text: &str,
    marks: &[(Range<usize>, Mark)],
    rich: &[(Range<usize>, super::rich_draft::Mark)],
    t: &Theme,
) -> Vec<(Range<usize>, HighlightStyle)> {
    use super::rich_draft::Mark as R;
    let mut all = markdown(text, t);
    for (r, m) in rich {
        let r = r.start.min(text.len())..r.end.min(text.len());
        if r.is_empty() || !text.is_char_boundary(r.start) || !text.is_char_boundary(r.end) {
            continue;
        }
        let style = match m {
            R::Bold => HighlightStyle::from(FontWeight::BOLD),
            R::Italic => HighlightStyle::from(FontStyle::Italic),
            R::Code => HighlightStyle {
                color: Some(t.colors.text_strong),
                background_color: Some(t.extra.code_inline_bg),
                ..Default::default()
            },
            R::Strike => HighlightStyle {
                strikethrough: Some(StrikethroughStyle {
                    thickness: gpui::px(1.),
                    color: Some(t.colors.text_muted),
                }),
                ..Default::default()
            },
            R::Heading(_) => HighlightStyle {
                color: Some(t.colors.text_strong),
                font_weight: Some(FontWeight::BOLD),
                ..Default::default()
            },
            R::Quote => HighlightStyle {
                color: Some(t.colors.text_muted),
                font_style: Some(FontStyle::Italic),
                ..Default::default()
            },
        };
        all.push((r, style));
    }
    for (r, mark) in marks {
        let r = r.start.min(text.len())..r.end.min(text.len());
        if r.is_empty() || !text.is_char_boundary(r.start) || !text.is_char_boundary(r.end) {
            continue;
        }
        let color = match mark {
            Mark::Skill => t.extra.skill,
            _ => t.colors.primary,
        };
        all.push((
            r,
            HighlightStyle {
                color: Some(color),
                font_weight: Some(FontWeight::SEMIBOLD),
                ..Default::default()
            },
        ));
    }
    flatten(text, all)
}

/// Styles that may overlap (a bold word in a heading), laid flat: one range
/// per stretch, each the blend of every style over it, later ones on top.
fn flatten(
    text: &str,
    all: Vec<(Range<usize>, HighlightStyle)>,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let mut cuts: Vec<usize> = all.iter().flat_map(|(r, _)| [r.start, r.end]).collect();
    cuts.sort_unstable();
    cuts.dedup();
    let mut out: Vec<(Range<usize>, HighlightStyle)> = vec![];
    for w in cuts.windows(2) {
        let (a, b) = (w[0], w[1]);
        if a >= b || !text.is_char_boundary(a) || !text.is_char_boundary(b) {
            continue;
        }
        let mut style: Option<HighlightStyle> = None;
        for (r, s) in &all {
            if r.start <= a && b <= r.end {
                style = Some(match style {
                    // Colours replace rather than blend: a mark's ink is exact.
                    Some(prev) => HighlightStyle {
                        color: s.color.or(prev.color),
                        ..prev.highlight(*s)
                    },
                    None => *s,
                });
            }
        }
        let Some(style) = style else { continue };
        // Touching stretches with the same look stay one range.
        match out.last_mut() {
            Some((r, s)) if r.end == a && *s == style => r.end = b,
            _ => out.push((a..b, style)),
        }
    }
    out
}

/// What `text`'s Markdown looks like, range by range (they may overlap).
fn markdown(text: &str, t: &Theme) -> Vec<(Range<usize>, HighlightStyle)> {
    let mark = HighlightStyle::color(t.colors.text_subtle);
    let code = HighlightStyle {
        background_color: Some(t.extra.code_inline_bg),
        ..Default::default()
    };
    let mut out = vec![];
    let mut fence: Option<&str> = None;
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let start = at;
        at += line.len();
        let body = line.trim_end_matches(['\n', '\r']);
        let end = start + body.len();
        let lead = body.len() - body.trim_start().len();
        let trimmed = body.trim_start();
        // A code block: its fences stand back, its lines are code.
        if let Some(open) = fence {
            if trimmed.starts_with(open) && trimmed.trim_end_matches(open.chars().next().unwrap_or('`')).trim().is_empty() {
                fence = None;
                out.push((start..end, mark));
            } else if end > start {
                out.push((start..end, code));
            }
            continue;
        }
        if lead < 4 && (trimmed.starts_with("```") || trimmed.starts_with("~~~")) {
            fence = Some(if trimmed.starts_with("```") { "```" } else { "~~~" });
            out.push((start..end, mark));
            continue;
        }
        let mut from = start + lead;
        // A heading: its #s stand back, its words are bold.
        let hashes = trimmed.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
            out.push((from..from + hashes, mark));
            out.push((
                from + hashes..end,
                HighlightStyle {
                    color: Some(t.colors.text_strong),
                    font_weight: Some(FontWeight::BOLD),
                    ..Default::default()
                },
            ));
            from += hashes + 1;
        } else if let Some(rest) = trimmed.strip_prefix('>') {
            // A quote: its > stands back, its words are quiet.
            out.push((from..from + 1, mark));
            out.push((
                from + 1..end,
                HighlightStyle {
                    color: Some(t.colors.text_muted),
                    font_style: Some(FontStyle::Italic),
                    ..Default::default()
                },
            ));
            from += 1 + (rest.len() - rest.trim_start().len());
        } else if let Some(n) = list_marker(trimmed) {
            // A list item: its marker in the muted ink, bold, as a bullet.
            out.push((
                from..from + n,
                HighlightStyle {
                    color: Some(t.colors.text_muted),
                    font_weight: Some(FontWeight::BOLD),
                    ..Default::default()
                },
            ));
            from += n;
        }
        inline(&text[from..end], from, t, &mut out);
    }
    out
}

/// A list item's marker and the space after it (`- `, `* `, `+ `, `12. `,
/// `3) `), as a byte count; None when the line isn't one. A `- [ ] ` task
/// counts its box too.
fn list_marker(line: &str) -> Option<usize> {
    let bytes = line.as_bytes();
    let n = if line.starts_with(super::rich_draft::BULLET) {
        // A bullet the draft made of a `* `.
        super::rich_draft::BULLET.len()
    } else if matches!(bytes.first(), Some(b'-' | b'*' | b'+')) && bytes.get(1) == Some(&b' ') {
        2
    } else {
        let digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
        if (1..=9).contains(&digits)
            && matches!(bytes.get(digits), Some(b'.' | b')'))
            && bytes.get(digits + 1) == Some(&b' ')
        {
            digits + 2
        } else {
            return None;
        }
    };
    let rest = &line[n..];
    for task in ["[ ] ", "[x] ", "[X] "] {
        if rest.starts_with(task) {
            return Some(n + task.len());
        }
    }
    Some(n)
}

/// The inline Markdown of one line's `s` (at byte `base` of the text):
/// code spans first (nothing inside them is Markdown), then links, bold,
/// italic and strikethrough in what is left.
fn inline(s: &str, base: usize, t: &Theme, out: &mut Vec<(Range<usize>, HighlightStyle)>) {
    let mark = HighlightStyle::color(t.colors.text_subtle);
    let b = s.as_bytes();
    // Code spans: `x` or ``x``, closed by the same run of backticks.
    let mut taken = vec![false; b.len()];
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'`' {
            i += 1;
            continue;
        }
        let ticks = b[i..].iter().take_while(|c| **c == b'`').count();
        let open_end = i + ticks;
        let close = (open_end..b.len()).find(|&j| {
            b[j..].starts_with(&vec![b'`'; ticks])
                && b.get(j + ticks) != Some(&b'`')
                && (j == 0 || b[j - 1] != b'`')
        });
        match close {
            Some(j) if j > open_end => {
                out.push((base + i..base + open_end, mark));
                out.push((
                    base + open_end..base + j,
                    HighlightStyle {
                        color: Some(t.colors.text_strong),
                        background_color: Some(t.extra.code_inline_bg),
                        ..Default::default()
                    },
                ));
                out.push((base + j..base + j + ticks, mark));
                taken[i..j + ticks].iter_mut().for_each(|x| *x = true);
                i = j + ticks;
            }
            _ => i = open_end,
        }
    }
    let free = |taken: &[bool], r: Range<usize>| !taken[r].iter().any(|x| *x);
    // Links: [words](address); the words underlined in the accent.
    let mut i = 0;
    while let Some(open) = s[i..].find('[').map(|k| i + k) {
        let Some(close) = s[open..].find("](").map(|k| open + k) else { break };
        let Some(end) = s[close + 2..].find(')').map(|k| close + 2 + k) else { break };
        if close > open + 1 && free(&taken, open..end + 1) && !s[open + 1..close].contains('\n') {
            out.push((base + open..base + open + 1, mark));
            out.push((
                base + open + 1..base + close,
                HighlightStyle {
                    color: Some(t.colors.primary),
                    underline: Some(UnderlineStyle {
                        thickness: gpui::px(1.),
                        color: Some(t.colors.primary),
                        wavy: false,
                    }),
                    ..Default::default()
                },
            ));
            out.push((base + close..base + end + 1, mark));
            taken[open..=end].iter_mut().for_each(|x| *x = true);
        }
        i = close + 2;
    }
    // Paired marks, longest first so ** isn't read as two *.
    let pairs: [(&str, HighlightStyle); 5] = [
        ("**", HighlightStyle::from(FontWeight::BOLD)),
        ("__", HighlightStyle::from(FontWeight::BOLD)),
        (
            "~~",
            HighlightStyle {
                strikethrough: Some(StrikethroughStyle {
                    thickness: gpui::px(1.),
                    color: Some(t.colors.text_muted),
                }),
                ..Default::default()
            },
        ),
        ("*", HighlightStyle::from(FontStyle::Italic)),
        ("_", HighlightStyle::from(FontStyle::Italic)),
    ];
    for (m, style) in pairs {
        let mut i = 0;
        while let Some(open) = s[i..].find(m).map(|k| i + k) {
            let inner = open + m.len();
            let Some(close) = s[inner..].find(m).map(|k| inner + k) else { break };
            let span = open..close + m.len();
            let opens_word = s[inner..].chars().next().is_some_and(|c| !c.is_whitespace());
            let closes_word = s[..close].chars().last().is_some_and(|c| !c.is_whitespace());
            // `_` inside a word (snake_case) is not emphasis.
            let in_word = m.starts_with('_')
                && (s[..open].chars().last().is_some_and(char::is_alphanumeric)
                    || s[close + m.len()..].chars().next().is_some_and(char::is_alphanumeric));
            if close > inner && opens_word && closes_word && !in_word && free(&taken, span.clone()) {
                out.push((base + open..base + inner, mark));
                out.push((base + inner..base + close, style));
                out.push((base + close..base + close + m.len(), mark));
                taken[span.clone()].iter_mut().for_each(|x| *x = true);
                i = span.end;
            } else {
                i = inner;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(text: &str, needle: &str) -> Option<HighlightStyle> {
        let t = Theme::light();
        let at = text.find(needle).unwrap();
        styles(text, &[], &t)
            .into_iter()
            .find(|(r, _)| r.start <= at && at + needle.len() <= r.end)
            .map(|(_, s)| s)
    }

    #[test]
    fn markdown_reads_as_it_will_once_sent() {
        let t = Theme::light();
        let text = "Make **this** bold, *this* slanted and `code` code.";
        assert_eq!(look(text, "this").unwrap().font_weight, Some(FontWeight::BOLD));
        assert_eq!(look(text, "slanted").map(|s| s.font_style), None);
        assert_eq!(look(text, "*this*").map(|s| s.font_style), None, "the marks are apart");
        let italic = text.find("this* s").unwrap();
        assert!(styles(text, &[], &t)
            .iter()
            .any(|(r, s)| r.start == italic && s.font_style == Some(FontStyle::Italic)));
        assert_eq!(look(text, "code").unwrap().background_color, Some(t.extra.code_inline_bg));
        // The marks fade back.
        assert_eq!(look(text, "**").unwrap().color, Some(t.colors.text_subtle));
    }

    #[test]
    fn lines_read_as_headings_quotes_lists_and_code() {
        let t = Theme::light();
        let text = "# Plan\n> a note\n- one **two**\n1. first\n```rust\nlet x = 1;\n```\nafter *it*";
        assert_eq!(look(text, "Plan").unwrap().font_weight, Some(FontWeight::BOLD));
        assert_eq!(look(text, "a note").unwrap().font_style, Some(FontStyle::Italic));
        assert_eq!(look(text, "- ").unwrap().color, Some(t.colors.text_muted));
        assert_eq!(look(text, "1. ").unwrap().font_weight, Some(FontWeight::BOLD));
        assert_eq!(look(text, "two").unwrap().font_weight, Some(FontWeight::BOLD));
        assert_eq!(look(text, "```rust").unwrap().color, Some(t.colors.text_subtle));
        let code = look(text, "let x = 1;").unwrap();
        assert_eq!(code.background_color, Some(t.extra.code_inline_bg));
        // Nothing inside a code block is Markdown, and it ends at its fence.
        assert_eq!(look(text, "it").unwrap().font_style, Some(FontStyle::Italic));
    }

    #[test]
    fn what_is_not_markdown_stays_plain() {
        for text in ["snake_case_name here", "2 * 3 * 4", "a ** b", "`unclosed", "[x] not a link"] {
            let t = Theme::light();
            assert!(styles(text, &[], &t).is_empty(), "{text}");
        }
        // Inside code, nothing is emphasis.
        let t = Theme::light();
        let text = "`**not bold**`";
        assert!(styles(text, &[], &t).iter().all(|(_, s)| s.font_weight.is_none()));
    }

    #[test]
    fn links_and_mentions() {
        let t = Theme::light();
        let text = "See [the docs](https://x.y) and /review @src/a.rs";
        let words = look(text, "the docs").unwrap();
        assert_eq!(words.color, Some(t.colors.primary));
        assert!(words.underline.is_some());
        assert_eq!(look(text, "https://x.y").unwrap().color, Some(t.colors.text_subtle));
        let at = text.find("/review").unwrap();
        let path = text.find("@src").unwrap();
        let marks = vec![(at..at + 7, Mark::Skill), (path..text.len(), Mark::File)];
        let out = styles(text, &marks, &t);
        let skill = out.iter().find(|(r, _)| r.start == at).unwrap();
        assert_eq!(skill.1.color, Some(t.extra.skill));
        assert_eq!(out.last().unwrap().1.color, Some(t.colors.primary));
        // In order, never overlapping.
        assert!(out.windows(2).all(|w| w[0].0.end <= w[1].0.start));
    }
}
