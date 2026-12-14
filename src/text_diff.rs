//! What changed between two versions of a document, as a person reads it:
//! paragraph by paragraph, and inside a changed paragraph word by word.
//! Shown by the side panel's Changes view (`ui/doc_changes.rs`).

/// One run of words in a changed paragraph.
#[derive(Clone, Debug, PartialEq)]
pub enum Run {
    Same(String),
    Added(String),
    Removed(String),
}

/// A paragraph of the new version, against the old.
#[derive(Clone, Debug, PartialEq)]
pub enum Para {
    /// Unchanged.
    Same(String),
    /// New in this version.
    Added(String),
    /// Gone from this version.
    Removed(String),
    /// Reworded: its words, kept, added and removed.
    Changed(Vec<Run>),
}

/// The longest common subsequence's pairs (old index, new index), for
/// short lists (a document's paragraphs, a paragraph's words, a change's
/// lines).
pub fn common<T: PartialEq>(a: &[T], b: &[T]) -> Vec<(usize, usize)> {
    let (n, m) = (a.len(), b.len());
    let mut len = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            len[i][j] = if a[i] == b[j] {
                len[i + 1][j + 1] + 1
            } else {
                len[i + 1][j].max(len[i][j + 1])
            };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, vec![]);
    while i < n && j < m {
        if a[i] == b[j] {
            out.push((i, j));
            i += 1;
            j += 1;
        } else if len[i + 1][j] >= len[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// How alike two paragraphs are, 0 to 1, by the words they share.
fn likeness(a: &str, b: &str) -> f32 {
    let (wa, wb): (Vec<&str>, Vec<&str>) = (
        a.split_whitespace().collect(),
        b.split_whitespace().collect(),
    );
    if wa.is_empty() || wb.is_empty() {
        return 0.;
    }
    if wa.len() * wb.len() > 250_000 {
        return 0.;
    }
    2. * common(&wa, &wb).len() as f32 / (wa.len() + wb.len()) as f32
}

/// A paragraph's words. A line break that starts a list item, a heading
/// or a table row is kept as a word of its own, so those stay on their
/// lines; one that only wraps prose is a space.
fn tokens(text: &str) -> Vec<&str> {
    let starts_block = |line: &str| {
        let l = line.trim_start();
        l.starts_with("- ")
            || l.starts_with("* ")
            || l.starts_with('#')
            || l.starts_with('|')
            || l.starts_with('>')
            || l.split_once(". ")
                .is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
    };
    let mut out = vec![];
    for (i, line) in text.lines().enumerate() {
        if i > 0 && starts_block(line) {
            out.push("\n");
        }
        out.extend(line.split_whitespace());
    }
    out
}

/// Words joined back: a space between them, none around a line break.
pub fn join(left: &mut String, word: &str) {
    if !left.is_empty() && !left.ends_with('\n') && word != "\n" {
        left.push(' ');
    }
    left.push_str(word);
}

/// A paragraph reworded, word by word.
fn words(old: &str, new: &str) -> Vec<Run> {
    let (a, b) = (tokens(old), tokens(new));
    let pairs = common(&a, &b);
    let mut out: Vec<Run> = vec![];
    let push = |out: &mut Vec<Run>, run: Run| match (out.last_mut(), &run) {
        (Some(Run::Same(s)), Run::Same(t))
        | (Some(Run::Added(s)), Run::Added(t))
        | (Some(Run::Removed(s)), Run::Removed(t)) => join(s, t),
        _ => out.push(run),
    };
    let (mut i, mut j) = (0, 0);
    for (pi, pj) in pairs.into_iter().chain([(a.len(), b.len())]) {
        for w in &a[i..pi] {
            push(&mut out, Run::Removed(w.to_string()));
        }
        for w in &b[j..pj] {
            push(&mut out, Run::Added(w.to_string()));
        }
        if pi < a.len() {
            push(&mut out, Run::Same(a[pi].to_string()));
        }
        (i, j) = (pi + 1, pj + 1);
    }
    out
}

/// The paragraphs of `text`: blocks split by blank lines.
fn paragraphs(text: &str) -> Vec<String> {
    text.split("\n\n")
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .take(1500)
        .collect()
}

/// `new` against `old`, paragraph by paragraph.
pub fn diff(old: &str, new: &str) -> Vec<Para> {
    let (a, b) = (paragraphs(old), paragraphs(new));
    let pairs = common(&a, &b);
    let mut out = vec![];
    let (mut i, mut j) = (0, 0);
    for (pi, pj) in pairs.into_iter().chain([(a.len(), b.len())]) {
        // Between two kept paragraphs: pair the reworded ones, the rest
        // were removed or added.
        let (gone, new_here) = (&a[i..pi], &b[j..pj]);
        let mut used = vec![false; gone.len()];
        let mut removed_first = vec![];
        for n in new_here {
            let best = gone
                .iter()
                .enumerate()
                .filter(|(k, _)| !used[*k])
                .map(|(k, g)| (k, likeness(g, n)))
                .max_by(|x, y| x.1.total_cmp(&y.1));
            match best {
                Some((k, score)) if score >= 0.4 => {
                    // Paragraphs removed before this one show first.
                    for (r, g) in gone.iter().enumerate().take(k) {
                        if !used[r] {
                            used[r] = true;
                            removed_first.push(Para::Removed(g.clone()));
                        }
                    }
                    out.append(&mut removed_first);
                    used[k] = true;
                    out.push(Para::Changed(words(&gone[k], n)));
                }
                _ => out.push(Para::Added(n.clone())),
            }
        }
        for (k, g) in gone.iter().enumerate() {
            if !used[k] {
                out.push(Para::Removed(g.clone()));
            }
        }
        if pi < a.len() {
            out.push(Para::Same(a[pi].clone()));
        }
        (i, j) = (pi + 1, pj + 1);
    }
    out
}

/// A line of code as diff tokens, by byte range: a run of letters, digits
/// and `_`, a run of spaces, or one other character.
fn code_tokens(line: &str) -> Vec<std::ops::Range<usize>> {
    let kind = |c: char| {
        if c.is_alphanumeric() || c == '_' {
            0
        } else if c.is_whitespace() {
            1
        } else {
            2
        }
    };
    let mut out: Vec<std::ops::Range<usize>> = vec![];
    let mut last = None;
    for (i, c) in line.char_indices() {
        let k = kind(c);
        match out.last_mut() {
            Some(r) if last == Some(k) && k != 2 => r.end = i + c.len_utf8(),
            _ => out.push(i..i + c.len_utf8()),
        }
        last = Some(k);
    }
    out
}

/// Joined where they touch, or where only spaces or a short bit of
/// punctuation part them (", "), so a change reads as one mark.
fn merge(line: &str, spans: Vec<std::ops::Range<usize>>) -> Vec<std::ops::Range<usize>> {
    let mut out: Vec<std::ops::Range<usize>> = vec![];
    for r in spans {
        let gap = |l: &std::ops::Range<usize>| {
            let g = &line[l.end..r.start];
            g.trim().is_empty() || (g.len() <= 2 && !g.chars().any(|c| c.is_alphanumeric()))
        };
        match out.last_mut() {
            Some(l) if gap(l) => l.end = r.end,
            _ => out.push(r),
        }
    }
    out
}

/// What changed inside a line that was rewritten: the byte ranges of
/// `old` that went and of `new` that came, token by token. Empty when the
/// two share too little to be one line edited (then the whole line is the
/// change, and marking inside it would only be noise).
pub fn changed_spans(
    old: &str,
    new: &str,
) -> (Vec<std::ops::Range<usize>>, Vec<std::ops::Range<usize>>) {
    let (a, b) = (code_tokens(old), code_tokens(new));
    if a.len() * b.len() > 40_000 {
        return (vec![], vec![]);
    }
    let (ta, tb): (Vec<&str>, Vec<&str>) = (
        a.iter().map(|r| &old[r.clone()]).collect(),
        b.iter().map(|r| &new[r.clone()]).collect(),
    );
    let pairs = common(&ta, &tb);
    // Alike by what isn't space: at least half of the shorter line kept.
    let solid = |t: &[&str]| t.iter().filter(|w| !w.trim().is_empty()).count();
    let kept = pairs.iter().filter(|(i, _)| !ta[*i].trim().is_empty()).count();
    if kept * 2 < solid(&ta).min(solid(&tb)) || kept == 0 {
        return (vec![], vec![]);
    }
    let gone: Vec<_> = (0..a.len())
        .filter(|i| !pairs.iter().any(|(p, _)| p == i))
        .map(|i| a[i].clone())
        .collect();
    let came: Vec<_> = (0..b.len())
        .filter(|j| !pairs.iter().any(|(_, q)| q == j))
        .map(|j| b[j].clone())
        .collect();
    (merge(old, gone), merge(new, came))
}

/// Removed lines and added lines as a line diff, in order: kept lines
/// between them, and within a gap the removed ones first. Too long to
/// compare (more than `limit` cells), every old line is removed and every
/// new one added.
pub fn line_kinds(old: &[&str], new: &[&str], limit: usize) -> Vec<(LineKind, usize)> {
    if old.len() * new.len() > limit {
        return (0..old.len())
            .map(|i| (LineKind::Removed, i))
            .chain((0..new.len()).map(|j| (LineKind::Added, j)))
            .collect();
    }
    let mut out = vec![];
    let (mut i, mut j) = (0, 0);
    for (pi, pj) in common(old, new).into_iter().chain([(old.len(), new.len())]) {
        out.extend((i..pi).map(|k| (LineKind::Removed, k)));
        out.extend((j..pj).map(|k| (LineKind::Added, k)));
        if pi < old.len() {
            out.push((LineKind::Kept, pj));
        }
        (i, j) = (pi + 1, pj + 1);
    }
    out
}

/// A line of a line diff: kept (its index is the new line's), removed (the
/// old line's) or added (the new line's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Kept,
    Removed,
    Added,
}

/// How many paragraphs changed, were added and were removed.
pub fn counts(paras: &[Para]) -> (usize, usize, usize) {
    paras.iter().fold((0, 0, 0), |(c, a, r), p| match p {
        Para::Changed(_) => (c + 1, a, r),
        Para::Added(_) => (c, a + 1, r),
        Para::Removed(_) => (c, a, r + 1),
        Para::Same(_) => (c, a, r),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_diff_keeps_the_lines_both_sides_share() {
        let old = ["fn main() {", "    println!(\"Hello, world\");", "}"];
        let new = ["pub fn greeting() {}", "", "fn main() {", "    println!(\"{}\", greeting());", "}"];
        let got = line_kinds(&old, &new, 10_000);
        use LineKind::*;
        assert_eq!(
            got,
            vec![(Added, 0), (Added, 1), (Kept, 2), (Removed, 1), (Added, 3), (Kept, 4)]
        );
        // Over the limit: all out, then all in.
        assert_eq!(line_kinds(&old, &new, 3).len(), 8);
    }

    #[test]
    fn a_rewritten_line_marks_only_what_changed() {
        let (old, new) = ("    println!(\"Hello, world\");", "    println!(\"{}\", greeting());");
        let (gone, came) = changed_spans(old, new);
        let gone: Vec<&str> = gone.iter().map(|r| &old[r.clone()]).collect();
        let came: Vec<&str> = came.iter().map(|r| &new[r.clone()]).collect();
        assert_eq!(gone, vec!["Hello, world\""]);
        assert_eq!(came, vec!["{}\", greeting())"]);
        // A renamed word in a long line.
        let (o, n) = ("let total = items.len();", "let count = items.len();");
        let (g, c) = changed_spans(o, n);
        assert_eq!((&o[g[0].clone()], &n[c[0].clone()]), ("total", "count"));
        // Two different lines: nothing marked inside.
        assert_eq!(changed_spans("use std::fs;", "fn main() {}"), (vec![], vec![]));
    }

    #[test]
    fn a_reworded_paragraph_shows_its_words() {
        let old = "# Budget\n\nLicences fall to 640 EUR.\n\nTravel is flat.";
        let new = "# Budget\n\nLicences fall to 700 EUR.\n\nTravel is flat.\n\nNext: sign off.";
        let d = diff(old, new);
        assert_eq!(d[0], Para::Same("# Budget".into()));
        assert_eq!(
            d[1],
            Para::Changed(vec![
                Run::Same("Licences fall to".into()),
                Run::Removed("640".into()),
                Run::Added("700".into()),
                Run::Same("EUR.".into()),
            ])
        );
        assert_eq!(d[2], Para::Same("Travel is flat.".into()));
        assert_eq!(d[3], Para::Added("Next: sign off.".into()));
        assert_eq!(counts(&d), (1, 1, 0));
    }

    #[test]
    fn a_dropped_paragraph_is_removed_not_reworded() {
        let d = diff(
            "A one.\n\nSomething else entirely here.\n\nC three.",
            "A one.\n\nC three.",
        );
        assert_eq!(
            d,
            vec![
                Para::Same("A one.".into()),
                Para::Removed("Something else entirely here.".into()),
                Para::Same("C three.".into()),
            ]
        );
    }

    #[test]
    fn list_items_keep_their_lines_and_prose_rejoins() {
        let d = diff(
            "Wrapped\nprose here.\n\n1. Read it.\n2. Keep it for a release.",
            "Wrapped\nprose there.\n\n1. Read it.\n2. Keep it for two releases.",
        );
        let Para::Changed(runs) = &d[0] else {
            panic!("{d:?}")
        };
        assert_eq!(runs[0], Run::Same("Wrapped prose".into()));
        let Para::Changed(runs) = &d[1] else {
            panic!("{d:?}")
        };
        assert_eq!(runs[0], Run::Same("1. Read it.\n2. Keep it for".into()));
    }

    #[test]
    fn the_same_text_has_no_changes() {
        assert_eq!(counts(&diff("a\n\nb", "a\n\nb")), (0, 0, 0));
    }
}
