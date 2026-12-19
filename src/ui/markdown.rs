//! Markdown for replies: pulldown-cmark events turned into a few block kinds,
//! each drawn with theme tokens. Inline styles become text runs (bold,
//! italic, strikethrough, links, and inline code in the mono face on a tint).
//! Links (`[text](url)`, `<url>` and bare `http(s)://` addresses) open in
//! the system browser when clicked; a link to a path opens that file from
//! the chat's folder; one that can open nothing reads as plain text. Links
//! carry a faint underline, and under the pointer a full one and their
//! address in a bubble at the window's bottom-left (`address_bubble`).
//! Code blocks get a header with the language and a Copy button.
//!
//! Partial input is fine: a reply is re-parsed as it streams, and an
//! unclosed fence simply runs to the end.
//!
//! Two looks: `Chat` for replies, and `Document` for a file opened in the
//! side panel (`doc_pane.rs`): a larger reading size, more leading, and the
//! title in the display serif. Both draw tables and task lists, and
//! GitHub's callouts (`> [!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]`,
//! `[!CAUTION]`) as tinted boxes with their kind named.

use gpui::{
    canvas, div, fill, font, point, prelude::*, px, relative, size, AnyElement, App, Bounds,
    ClipboardItem, ElementId, Entity, FontStyle, FontWeight, InteractiveText, SharedString,
    StrikethroughStyle, StyledText, TextLayout, TextRun,
};
use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use super::icon;
use crate::state::AppState;
use crate::theme::Theme;

#[derive(Clone, Default, Debug, PartialEq)]
struct Span {
    text: String,
    bold: bool,
    italic: bool,
    code: bool,
    strike: bool,
    /// The address, when the text is a link.
    link: Option<String>,
}

#[derive(Debug, PartialEq)]
enum Block {
    Para(Vec<Span>),
    Heading(u8, Vec<Span>),
    /// A list item; `task` is its checkbox, when it has one.
    Item {
        number: Option<u64>,
        depth: usize,
        spans: Vec<Span>,
        task: Option<bool>,
    },
    Code {
        lang: String,
        code: String,
    },
    Quote(Vec<Span>),
    /// A paragraph of a callout; `first` carries its title row.
    Alert {
        kind: Alert,
        first: bool,
        spans: Vec<Span>,
    },
    Rule,
    Table {
        align: Vec<Alignment>,
        head: Vec<Vec<Span>>,
        rows: Vec<Vec<Vec<Span>>>,
    },
}

/// GitHub's callout kinds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Alert {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

impl Alert {
    fn from_kind(k: pulldown_cmark::BlockQuoteKind) -> Alert {
        use pulldown_cmark::BlockQuoteKind as K;
        match k {
            K::Note => Alert::Note,
            K::Tip => Alert::Tip,
            K::Important => Alert::Important,
            K::Warning => Alert::Warning,
            K::Caution => Alert::Caution,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Alert::Note => "Note",
            Alert::Tip => "Tip",
            Alert::Important => "Important",
            Alert::Warning => "Warning",
            Alert::Caution => "Caution",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Alert::Note | Alert::Important => "icons/info.svg",
            Alert::Tip => "icons/lightbulb.svg",
            Alert::Warning | Alert::Caution => "icons/triangle-alert.svg",
        }
    }

    /// Neutral surface and muted left border (crimson reserved for brand & primary action).
    fn colors(self, t: &Theme) -> (gpui::Hsla, gpui::Hsla) {
        let _ = self;
        (t.extra.callout_border, t.extra.callout_bg)
    }
}

/// How a piece of markdown is drawn.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look {
    /// A reply in the transcript.
    Chat,
    /// A document in the side panel.
    Document,
    /// Text beside the reply (the model's thinking): smaller and muted.
    Aside,
}

#[derive(Default)]
struct TableBuild {
    align: Vec<Alignment>,
    head: Vec<Vec<Span>>,
    rows: Vec<Vec<Vec<Span>>>,
    in_head: bool,
}

/// Box-drawing and block characters (`U+2500..=U+259F`) plus diagram pointer
/// triangles (`▲▼◀▶`): prose arrows (`→`, `←`, `⇒`) are excluded so bullet
/// lists and navigation paths (`Security → Your devices`) stay Markdown prose.
fn drawing_char(c: char) -> bool {
    matches!(c, '\u{2500}'..='\u{259F}' | '▲' | '▼' | '◀' | '▶')
}

/// A line that only a drawing would have: box drawing, `+--+` corners or
/// multi-character ASCII diagram connectors.
fn drawing_line(l: &str) -> bool {
    l.chars().any(drawing_char)
        || [
            "+--", "--+", "-+-", "-->", "<--", "==>", "<==", "|--", "--|", "-.->",
        ]
        .iter()
        .any(|p| l.contains(p))
}

/// Width of a leading Markdown list marker (`- `, `* `, `+ `, `1. `, `1) `)
/// on an already left-trimmed line.
fn list_marker_width(trimmed: &str) -> Option<usize> {
    if trimmed.starts_with("- ") || trimmed.starts_with("* ") || trimmed.starts_with("+ ") {
        return Some(2);
    }
    let digits = trimmed.bytes().take_while(|b| b.is_ascii_digit()).count();
    if (1..=9).contains(&digits)
        && (trimmed[digits..].starts_with(". ") || trimmed[digits..].starts_with(") "))
    {
        return Some(digits + 2);
    }
    None
}

/// Whether a line carries Markdown list, heading, quote or inline formatting
/// syntax that should never be auto-wrapped as raw ASCII art.
fn markdown_prose_line(l: &str) -> bool {
    let t = l.trim_start();
    list_marker_width(t).is_some()
        || t.starts_with("• ")
        || t.starts_with('#')
        || t.starts_with("> ")
        || t == ">"
        || l.contains("**")
        || l.contains('`')
        || l.contains("](")
}

/// Leading indentation width in spaces (tabs count as 4 spaces).
fn indent_cols(l: &str) -> usize {
    let mut cols = 0;
    for b in l.bytes() {
        match b {
            b' ' => cols += 1,
            b'\t' => cols += 4,
            _ => break,
        }
    }
    cols
}

fn strip_indent_cols(l: &str, mut drop_cols: usize) -> String {
    let mut idx = 0;
    let mut extra_spaces = 0usize;
    for (i, ch) in l.char_indices() {
        if drop_cols == 0 {
            break;
        }
        match ch {
            ' ' => {
                drop_cols -= 1;
                idx = i + 1;
            }
            '\t' => {
                if drop_cols >= 4 {
                    drop_cols -= 4;
                } else {
                    extra_spaces = 4 - drop_cols;
                    drop_cols = 0;
                }
                idx = i + 1;
            }
            _ => break,
        }
    }
    if extra_spaces > 0 {
        format!("{}{}", " ".repeat(extra_spaces), &l[idx..])
    } else {
        l[idx..].to_string()
    }
}

/// Models often indent bullet or numbered lists by 4 spaces after a paragraph
/// (which CommonMark otherwise turns into an indented `text` code block).
/// Dedent such list blocks outside fenced code so they render as real lists.
fn dedent_indented_lists(src: &str) -> std::borrow::Cow<'_, str> {
    let lines: Vec<&str> = src.split('\n').collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut changed = false;
    let mut fence: Option<&str> = None;
    let mut parent_list_col: Option<usize> = None;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim_start();
        if let Some(f) = fence {
            if trimmed.starts_with(f) {
                fence = None;
            }
            out.push(line.to_string());
            i += 1;
            continue;
        }
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            fence = Some(&trimmed[..3]);
            parent_list_col = None;
            out.push(line.to_string());
            i += 1;
            continue;
        }
        if trimmed.is_empty() {
            out.push(line.to_string());
            i += 1;
            continue;
        }
        let ind = indent_cols(line);
        if ind < 4 {
            if let Some(mw) = list_marker_width(trimmed) {
                parent_list_col = Some(ind + mw);
            } else if ind == 0 {
                parent_list_col = None;
            }
            out.push(line.to_string());
            i += 1;
            continue;
        }
        // Under an active list item, CommonMark already treats `ind < parent_col + 4`
        // as a nested list or item continuation; only `parent_list_col.is_none()` or
        // `ind >= parent_col + 4` would trigger `CodeBlockKind::Indented`.
        let triggers_indented_code = match parent_list_col {
            None => true,
            Some(pcol) => ind >= pcol + 4,
        };
        if triggers_indented_code && list_marker_width(trimmed).is_some() && !drawing_line(line) {
            let base_ind = ind;
            let mut j = i + 1;
            while j < lines.len() {
                let lj = lines[j];
                let tj = lj.trim_start();
                if tj.starts_with("```") || tj.starts_with("~~~") {
                    break;
                }
                if tj.is_empty() || indent_cols(lj) >= 4 {
                    j += 1;
                } else {
                    break;
                }
            }
            // Trim trailing blank lines from the span so they stay outside.
            let mut end = j;
            while end > i && lines[end - 1].trim().is_empty() {
                end -= 1;
            }
            let block = &lines[i..end];
            let looks_like_list = block.iter().all(|l| {
                let t = l.trim_start();
                if t.is_empty() {
                    return true;
                }
                if drawing_line(l) {
                    return false;
                }
                let c = indent_cols(l);
                c > base_ind || list_marker_width(t).is_some()
            });
            if looks_like_list {
                let target = parent_list_col.unwrap_or(0);
                let shift = base_ind.saturating_sub(target);
                if shift > 0 {
                    changed = true;
                    for &bl in block {
                        if bl.trim().is_empty() {
                            out.push(bl.to_string());
                        } else {
                            out.push(strip_indent_cols(bl, shift));
                        }
                    }
                    if let Some(mw) = list_marker_width(trimmed) {
                        parent_list_col = Some(target + mw);
                    }
                    i = end;
                    continue;
                }
            }
        }
        out.push(line.to_string());
        i += 1;
    }
    if changed {
        out.join("\n").into()
    } else {
        src.into()
    }
}

/// A line laid out in columns: a drawing's line, a run of three spaces
/// inside it, or nothing but connectors (`|`, `v`, `^`…).
fn laid_out_line(l: &str) -> bool {
    let t = l.trim();
    !t.is_empty()
        && (drawing_line(l)
            || t.contains("   ")
            || t.split_whitespace().all(|w| {
                matches!(
                    w,
                    "|" | "v" | "^" | "V" | "/" | "\\" | "+" | "*" | "<" | ">"
                )
            }))
}

/// A table's `|---|:-:|` row.
fn table_rule(l: &str) -> bool {
    let t = l.trim();
    t.contains('-') && t.contains('|') && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

/// ASCII drawings a reply wrote without a fence are wrapped in one, so they
/// keep their columns in the mono face instead of running together as prose.
fn fence_ascii_art(src: &str) -> std::borrow::Cow<'_, str> {
    let lines: Vec<&str> = src.split('\n').collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut changed = false;
    let mut fence: Option<&str> = None;
    let mut i = 0;
    while i < lines.len() {
        let t = lines[i].trim_start();
        if let Some(f) = fence {
            if t.starts_with(f) {
                fence = None;
            }
            out.push(lines[i].to_string());
            i += 1;
            continue;
        }
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = Some(&t[..3]);
            out.push(lines[i].to_string());
            i += 1;
            continue;
        }
        // A paragraph: the lines up to the next blank one or fence.
        let mut j = i;
        while j < lines.len() && !lines[j].trim().is_empty() && {
            let tj = lines[j].trim_start();
            j == i || !(tj.starts_with("```") || tj.starts_with("~~~"))
        } {
            j += 1;
        }
        let para = &lines[i..j.max(i + 1)];
        let laid = para.iter().filter(|l| laid_out_line(l)).count();
        let is_art = para.len() >= 2
            && laid >= 2
            && laid * 5 >= para.len() * 3
            && para.iter().any(|l| drawing_line(l))
            && !para.iter().any(|l| table_rule(l))
            && !para.iter().any(|l| markdown_prose_line(l))
            && !para
                .iter()
                .all(|l| l.starts_with("    ") || l.starts_with('\t'));
        if is_art {
            changed = true;
            out.push("```text".into());
            out.extend(para.iter().map(|l| l.to_string()));
            out.push("```".into());
        } else {
            out.extend(para.iter().map(|l| l.to_string()));
        }
        i = j.max(i + 1);
    }
    if changed {
        out.join("\n").into()
    } else {
        src.into()
    }
}

/// A file's YAML front matter (`---` lines around it, at the very top) as a
/// `yaml` code block: Markdown would read it as a rule and one big heading.
pub fn fence_front_matter(src: &str) -> std::borrow::Cow<'_, str> {
    let Some(rest) = src
        .strip_prefix("---\n")
        .or_else(|| src.strip_prefix("---\r\n"))
    else {
        return src.into();
    };
    let mut at = 0;
    for line in rest.split_inclusive('\n') {
        if matches!(line.trim_end(), "---" | "...") {
            let (yaml, after) = (&rest[..at], &rest[at + line.len()..]);
            return format!("```yaml\n{yaml}```\n{after}").into();
        }
        at += line.len();
    }
    src.into()
}

fn parse(src: &str) -> Vec<Block> {
    let mut out = vec![];
    let mut spans: Vec<Span> = vec![];
    let (mut bold, mut italic, mut strike) = (false, false, false);
    let mut link: Option<String> = None;
    let mut lists: Vec<Option<u64>> = vec![];
    let mut item_number: Option<Option<u64>> = None;
    let mut quote = 0usize;
    // The callout being read, and whether its first paragraph is still to come.
    let mut alert: Option<(Alert, bool)> = None;
    let mut code: Option<(String, String)> = None;
    let mut heading: Option<u8> = None;
    let mut table: Option<TableBuild> = None;
    let mut task: Option<bool> = None;

    let push = |spans: &mut Vec<Span>, text: &str, s: Span| {
        if text.is_empty() {
            return;
        }
        match spans.last_mut() {
            Some(last)
                if Span {
                    text: String::new(),
                    ..last.clone()
                } == Span {
                    text: String::new(),
                    ..s.clone()
                } =>
            {
                last.text.push_str(text)
            }
            _ => spans.push(Span {
                text: text.to_string(),
                ..s
            }),
        }
    };

    let src = fence_front_matter(src);
    let src = dedent_indented_lists(&src);
    let src = fence_ascii_art(&src);
    for ev in Parser::new_ext(
        &src,
        Options::ENABLE_STRIKETHROUGH
            | Options::ENABLE_TABLES
            | Options::ENABLE_TASKLISTS
            | Options::ENABLE_GFM,
    ) {
        let style = Span {
            text: String::new(),
            bold,
            italic,
            code: false,
            strike,
            link: link.clone(),
        };
        match ev {
            Event::Start(Tag::CodeBlock(kind)) => {
                let lang = match kind {
                    CodeBlockKind::Fenced(l) => {
                        l.split_whitespace().next().unwrap_or("").to_string()
                    }
                    CodeBlockKind::Indented => String::new(),
                };
                code = Some((lang, String::new()));
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some((lang, mut c)) = code.take() {
                    if c.ends_with('\n') {
                        c.pop();
                    }
                    out.push(Block::Code { lang, code: c });
                }
            }
            Event::Text(t) if code.is_some() => code.as_mut().unwrap().1.push_str(&t),
            Event::Start(Tag::Heading { level, .. }) => {
                heading = Some(match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    _ => 3,
                })
            }
            Event::End(TagEnd::Heading(_)) => out.push(Block::Heading(
                heading.take().unwrap_or(3),
                std::mem::take(&mut spans),
            )),
            Event::Start(Tag::List(start)) => lists.push(start),
            Event::End(TagEnd::List(_)) => {
                lists.pop();
            }
            Event::Start(Tag::Item) => {
                let n = lists.last_mut().and_then(|l| {
                    let n = *l;
                    if let Some(v) = l.as_mut() {
                        *v += 1;
                    }
                    n
                });
                if !spans.is_empty() {
                    // A nested list starts: flush the parent item's text first.
                    if let Some(num) = item_number.take() {
                        out.push(Block::Item {
                            number: num,
                            depth: lists.len().saturating_sub(2),
                            spans: std::mem::take(&mut spans),
                            task: task.take(),
                        });
                    }
                }
                item_number = Some(n);
            }
            Event::End(TagEnd::Item) => {
                if let Some(num) = item_number.take() {
                    out.push(Block::Item {
                        number: num,
                        depth: lists.len().saturating_sub(1),
                        spans: std::mem::take(&mut spans),
                        task: task.take(),
                    });
                } else {
                    spans.clear();
                }
            }
            Event::TaskListMarker(done) => task = Some(done),
            Event::Start(Tag::Table(align)) => {
                table = Some(TableBuild {
                    align,
                    ..Default::default()
                })
            }
            Event::Start(Tag::TableHead) => {
                if let Some(t) = table.as_mut() {
                    t.in_head = true;
                }
            }
            Event::End(TagEnd::TableHead) => {
                if let Some(t) = table.as_mut() {
                    t.in_head = false;
                }
            }
            Event::Start(Tag::TableRow) => {
                if let Some(t) = table.as_mut() {
                    t.rows.push(vec![]);
                }
            }
            Event::End(TagEnd::TableCell) => {
                if let Some(t) = table.as_mut() {
                    let cell = std::mem::take(&mut spans);
                    if t.in_head {
                        t.head.push(cell);
                    } else if let Some(row) = t.rows.last_mut() {
                        row.push(cell);
                    }
                }
            }
            Event::End(TagEnd::Table) => {
                if let Some(t) = table.take() {
                    out.push(Block::Table {
                        align: t.align,
                        head: t.head,
                        rows: t.rows,
                    });
                }
            }
            Event::Start(Tag::BlockQuote(kind)) => {
                quote += 1;
                if let Some(k) = kind {
                    alert = Some((Alert::from_kind(k), true));
                }
            }
            Event::End(TagEnd::BlockQuote(kind)) => {
                quote = quote.saturating_sub(1);
                if kind.is_some() {
                    alert = None;
                }
            }
            Event::Start(Tag::Paragraph) => {}
            Event::End(TagEnd::Paragraph) => {
                if item_number.is_some() {
                    push(&mut spans, " ", style);
                } else if let Some((kind, first)) = alert.as_mut() {
                    out.push(Block::Alert {
                        kind: *kind,
                        first: *first,
                        spans: std::mem::take(&mut spans),
                    });
                    *first = false;
                } else if quote > 0 {
                    out.push(Block::Quote(std::mem::take(&mut spans)));
                } else {
                    out.push(Block::Para(std::mem::take(&mut spans)));
                }
            }
            Event::Start(Tag::Strong) => bold = true,
            Event::End(TagEnd::Strong) => bold = false,
            Event::Start(Tag::Emphasis) => italic = true,
            Event::End(TagEnd::Emphasis) => italic = false,
            Event::Start(Tag::Strikethrough) => strike = true,
            Event::End(TagEnd::Strikethrough) => strike = false,
            // A link that can't open anything stays plain text.
            Event::Start(Tag::Link { dest_url, .. }) => {
                link = usable_link(&dest_url).then(|| dest_url.to_string())
            }
            Event::End(TagEnd::Link) => link = None,
            // Bare addresses in plain text become links too.
            Event::Text(t) if link.is_none() => {
                for (piece, url) in split_urls(&t) {
                    push(
                        &mut spans,
                        piece,
                        Span {
                            link: url,
                            ..style.clone()
                        },
                    );
                }
            }
            Event::Text(t) => push(&mut spans, &t, style),
            Event::Code(t) => push(
                &mut spans,
                &t,
                Span {
                    code: true,
                    ..style
                },
            ),
            Event::SoftBreak => push(&mut spans, " ", style),
            Event::HardBreak => push(&mut spans, "\n", style),
            Event::Rule => out.push(Block::Rule),
            _ => {}
        }
    }
    if let Some((lang, c)) = code {
        out.push(Block::Code { lang, code: c });
    }
    if !spans.is_empty() {
        out.push(Block::Para(spans));
    }
    out
}

/// What a code block's Copy button needs.
pub struct CopyContext {
    pub state: Entity<AppState>,
    /// Unique per message: `<chat>-<message>-<block>`.
    pub key: String,
    pub copied: Option<SharedString>,
    /// Device pixels per logical pixel, for diagrams drawn to exact size.
    pub scale: f32,
    /// Diagrams showing their source instead of the drawing (`AppState::diagram_code`).
    pub sources: std::sync::Arc<std::collections::HashSet<SharedString>>,
    /// Diagrams zoomed in or out (`AppState::diagram_zoom`).
    pub zooms: std::sync::Arc<std::collections::HashMap<SharedString, f32>>,
    /// The text is still arriving (`render_revealing`): its first words write
    /// in rather than showing at once.
    pub streaming: bool,
}

fn runs(
    id: ElementId,
    spans: &[Span],
    t: &Theme,
    base_weight: FontWeight,
    color: gpui::Hsla,
) -> AnyElement {
    runs_in(id, spans, t, &t.font_reading, base_weight, color)
}

/// Text runs in `family` (code spans stay in the mono face).
fn runs_in(
    id: ElementId,
    spans: &[Span],
    t: &Theme,
    family: &SharedString,
    base_weight: FontWeight,
    color: gpui::Hsla,
) -> AnyElement {
    let (text, runs) = run_list(spans, t, family, base_weight, color);
    linked(id, spans, text, runs, t)
}

/// Your message, selectable to copy part of it, styled as it was in the
/// box (`compose_style`): its Markdown, and its mentions bold, a skill in the
/// skills' colour, a command or file in the accent.
pub fn selectable_plain(
    key: SharedString,
    text: &SharedString,
    marks: &[(std::ops::Range<usize>, super::autocomplete::Mark)],
    t: &Theme,
) -> AnyElement {
    let run = |len: usize, h: Option<gpui::HighlightStyle>| {
        let h = h.unwrap_or_default();
        let mut font = gpui::font(t.font_sans.clone());
        if let Some(w) = h.font_weight {
            font.weight = w;
        }
        if let Some(st) = h.font_style {
            font.style = st;
        }
        TextRun {
            len,
            font,
            color: h.color.unwrap_or(t.colors.text),
            background_color: h.background_color,
            underline: h.underline,
            strikethrough: h.strikethrough,
        }
    };
    let mut runs = vec![];
    let mut at = 0;
    for (r, h) in super::compose_style::styles(text, marks, t) {
        if r.start > at {
            runs.push(run(r.start - at, None));
        }
        runs.push(run(r.len(), Some(h)));
        at = r.end;
    }
    if at < text.len() || runs.is_empty() {
        runs.push(run(text.len() - at, None));
    }
    let runs = super::select::prepare(&key, text, runs, t.colors.primary_tint);
    let styled = StyledText::new(text.clone()).with_runs(runs);
    let layout = styled.layout().clone();
    super::select::wrap(key, layout, styled.into_any_element())
}

std::thread_local! {
    static HOVERED_LINKS: std::cell::RefCell<std::collections::HashMap<SharedString, Option<usize>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    /// What the stretch under the pointer opens (its address, or "Open
    /// name" for a file), and the text it is in.
    static HOVER_WORDS: std::cell::RefCell<Option<(SharedString, SharedString)>> =
        const { std::cell::RefCell::new(None) };
}

/// The words for the stretch under the pointer, for `address_bubble`.
fn hover_words(t: &Target) -> SharedString {
    match t {
        Target::Link(url) => url.clone().into(),
        Target::File(name) | Target::Path(name) => format!("Open {name}").into(),
    }
}

/// Whether a link's text already reads as where it goes, so the address
/// bubble would only repeat it: the address itself, give or take its
/// scheme, a `mailto:`, a `www.` or a closing slash.
fn says_the_same(shown: &str, words: &str) -> bool {
    fn bare(s: &str) -> &str {
        let s = s.trim();
        let s = ["https://", "http://", "mailto:"]
            .iter()
            .find_map(|p| s.strip_prefix(p))
            .unwrap_or(s);
        let s = s.strip_prefix("www.").unwrap_or(s);
        s.strip_suffix('/').unwrap_or(s)
    }
    !shown.trim().is_empty() && bare(shown).eq_ignore_ascii_case(bare(words))
}

/// Where the link under the pointer goes, in a small bubble at the window's
/// bottom-left corner, over the status bar, as a browser shows it: away from
/// the reply, so it never covers the words around the link.
pub fn address_bubble(t: &Theme) -> Option<AnyElement> {
    let words = HOVER_WORDS.with(|w| w.borrow().as_ref().map(|(_, words)| words.clone()))?;
    Some(
        div()
            .absolute()
            .left_0()
            .bottom_0()
            .h(t.size.statusbar)
            .max_w(px(640.))
            .px(t.space.md)
            .flex()
            .items_center()
            .bg(t.extra.composer_bg)
            .border_t_1()
            .border_r_1()
            .border_color(t.extra.composer_edge)
            .rounded_tr(t.radius.small)
            .text_size(t.text.caption)
            .text_color(t.colors.text_muted)
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(words),
            )
            .into_any_element(),
    )
}

/// How strongly a link's underline shows: a faint line at rest, so a link
/// can be told from the words around it without hunting for it with the
/// mouse, and a full, thicker one under the pointer, on a soft wash of the
/// link's own ink so the hover reads at a glance on a black ground too.
const LINK_LINE_REST: f32 = 0.38;
const LINK_LINE_HOVER: f32 = 1.0;
/// The wash under a hovered link: stronger for light ink on a dark ground,
/// where a faint grey barely shows against black.
const LINK_WASH_ON_DARK: f32 = 0.22;
const LINK_WASH_ON_LIGHT: f32 = 0.12;

/// A text's clickable stretches: range, what it opens, underlined or not.
type Stretches = [(std::ops::Range<usize>, SharedString, bool)];

/// Which stretch of a text is at `at`, if any. The text's own bounds: the
/// hover is about the words, wherever the hover layer sits.
fn stretch_at(
    layout: &TextLayout,
    stretches: &Stretches,
    at: gpui::Point<gpui::Pixels>,
) -> Option<usize> {
    if !layout.bounds().contains(&at) {
        return None;
    }
    let ix = layout.index_for_position(at).ok()?;
    stretches.iter().position(|(r, _, _)| r.contains(&ix))
}

/// Note which stretch of the text `key` is under the pointer, and what the
/// address bubble shows for it. True when that changed.
fn set_hover(key: &SharedString, stretches: &Stretches, next: Option<usize>) -> bool {
    let changed = HOVERED_LINKS.with(|m| {
        let mut m = m.borrow_mut();
        if m.get(key).copied().flatten() == next {
            return false;
        }
        match next {
            Some(v) => m.insert(key.clone(), Some(v)),
            None => m.remove(key),
        };
        true
    });
    if changed {
        // The bubble follows: this text's stretch, or none if the pointer
        // left the one this text had shown.
        HOVER_WORDS.with(|w| {
            let mut w = w.borrow_mut();
            match next.and_then(|i| stretches.get(i)) {
                Some((_, words, _)) if !words.is_empty() => {
                    *w = Some((key.clone(), words.clone()))
                }
                // Nothing to add (the text is the address): clear any
                // bubble this text had shown.
                Some(_) | None if w.as_ref().is_some_and(|(k, _)| k == key) => *w = None,
                _ => {}
            }
        });
    }
    changed
}

/// The hover layer over a text's clickable stretches: the underline under
/// each link (faint at rest, full under the pointer) and, for any stretch
/// under the pointer, what it opens for `address_bubble`. Each stretch:
/// its range, what it opens, and whether it is underlined (links are; file
/// chips have their pill).
fn link_underlines(
    key: SharedString,
    layout: TextLayout,
    stretches: Vec<(std::ops::Range<usize>, SharedString, bool)>,
    color: gpui::Hsla,
) -> impl IntoElement {
    let ranges = std::rc::Rc::new(stretches);
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            // Where the pointer is now: the text may have moved under a
            // still pointer (the side panel opened, the chat scrolled), and
            // a hover from where it was would stay stuck.
            let hovered = stretch_at(&layout, &ranges, window.mouse_position());
            if set_hover(&key, &ranges, hovered) {
                window.on_next_frame(|window, _| window.refresh());
            }
            let line = layout.line_height();
            let text = layout.text();
            let wash_strength = if color.l > 0.5 {
                LINK_WASH_ON_DARK
            } else {
                LINK_WASH_ON_LIGHT
            };
            for (ix, (r, _, underlined)) in ranges.iter().enumerate() {
                if !underlined {
                    continue;
                }
                let hover = hovered == Some(ix);
                let (strength, thick) = if hover {
                    (LINK_LINE_HOVER, px(1.5))
                } else {
                    (LINK_LINE_REST, px(1.))
                };
                for b in rows(&layout, &text, r.clone(), line) {
                    if hover {
                        let pad = px(2.);
                        let wash = Bounds::new(
                            point(b.origin.x - pad, b.origin.y - px(1.)),
                            size(b.size.width + pad * 2., b.size.height + px(2.)),
                        );
                        window.paint_quad(
                            fill(wash, color.opacity(wash_strength)).corner_radii(px(3.)),
                        );
                    }
                    let y = b.origin.y + b.size.height - thick;
                    let ul = Bounds::new(point(b.origin.x, y), size(b.size.width, thick));
                    window.paint_quad(fill(ul, color.opacity(strength)));
                }
            }
            let k_ev = key.clone();
            let l_ev = layout.clone();
            let r_ev = ranges.clone();
            window.on_mouse_event(move |ev: &gpui::MouseMoveEvent, phase, window, _| {
                if phase != gpui::DispatchPhase::Bubble {
                    return;
                }
                if set_hover(&k_ev, &r_ev, stretch_at(&l_ev, &r_ev, ev.position)) {
                    window.refresh();
                }
            });
        },
    )
    // Pinned to the top: an absolute element with no inset sits where the
    // flow would put it, which is below the text, one line too low.
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The text, with its links clickable (opened in the system browser, or a
/// path from the chat's folder) and underlined, faintly at rest and fully
/// under the pointer; plain text when it has none. Either way
/// it can be selected to copy part of it (`select.rs`).
fn linked(
    id: ElementId,
    spans: &[Span],
    text: String,
    runs: Vec<TextRun>,
    t: &Theme,
) -> AnyElement {
    let key = SharedString::from(format!("{id:?}"));
    let stretches: Vec<(std::ops::Range<usize>, SharedString, bool)> = targets(spans)
        .into_iter()
        .map(|(r, tgt)| {
            let underlined = matches!(tgt, Target::Link(_) | Target::Path(_));
            let words = hover_words(&tgt);
            // A link whose text is already its address needs no bubble
            // saying it again.
            let words = match text.get(r.clone()) {
                Some(shown) if says_the_same(shown, &words) => SharedString::default(),
                _ => words,
            };
            (r, words, underlined)
        })
        .collect();
    let runs = super::select::prepare(&key, &text, runs, t.colors.primary_tint);
    let text = StyledText::new(text).with_runs(runs);
    let layout = text.layout().clone();
    let code = code_ranges(spans);
    let files = file_chips(spans);
    let el = linked_text(id, spans, text);
    let el = if code.is_empty() && stretches.is_empty() {
        el
    } else {
        // The chips paint first, then text + hover underlines; file icons last.
        div()
            .relative()
            .when(!code.is_empty(), |d| d.child(chips(layout.clone(), code, t)))
            .child(el)
            .when(!stretches.is_empty(), |d| {
                d.child(link_underlines(
                    key.clone(),
                    layout.clone(),
                    stretches,
                    t.extra.reply_link,
                ))
            })
            .when(!files.is_empty(), |d| {
                d.child(file_icons(
                    layout.clone(),
                    files,
                    chip_icon(t),
                    t.size.code_chip_icon_shift,
                ))
            })
            .into_any_element()
    };
    super::select::wrap(key, layout, el)
}

/// The room a file chip keeps for its icon: one em space before the name.
/// The wrapper may break before it (not a word character) but never
/// between it and the name, so the icon always travels with its file.
/// Copying drops it (`select::selected_text`).
pub const ICON_GAP: char = '\u{2003}';

/// A file chip's icon size, from the icon scale.
fn chip_icon(t: &Theme) -> gpui::Pixels {
    t.size.icon_xs
}

/// Whether inline code names a file: one word, with a name or extension
/// the file icons know (`verify.rs`, `src/ui/markdown.rs`, `Cargo.toml`).
fn file_like(code: &str) -> bool {
    use super::file_icon_map::{EXTENSIONS, NAMES};
    if code.is_empty()
        || code.len() > 160
        || code.contains(char::is_whitespace)
        || code.contains("://")
        || code.starts_with('-')
    {
        return false;
    }
    let base = code
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(code)
        .to_lowercase();
    let known = |table: &[(&str, &str)], key: &str| {
        table.binary_search_by(|(k, _)| (*k).cmp(key)).is_ok()
    };
    if known(NAMES, &base) {
        return true;
    }
    match base.rsplit_once('.') {
        Some((stem, ext)) => {
            !stem.is_empty()
                && !ext.is_empty()
                && ext.chars().all(|c| c.is_ascii_alphanumeric())
                && !ext.chars().all(|c| c.is_ascii_digit())
                && known(EXTENSIONS, ext)
        }
        None => false,
    }
}

/// The room inline code keeps from the words beside it, laid outside its
/// chip: the chip's ground reaches past its glyphs
/// (`size.code_chip_reach`), so a plain space alone left the chip touching
/// the next word. A four-per-em space (a quarter em, about that reach),
/// added only where a space already parts the code from its neighbour, so
/// nothing is put before a full stop. Copying drops it
/// (`select::selected_text`).
pub const CODE_PAD: char = '\u{2005}';

/// The non-empty spans as they are laid out: each with the bytes of
/// padding before and after it (`CODE_PAD`, on inline code only) and its
/// own text (`shown`).
fn laid(spans: &[Span]) -> Vec<(&Span, usize, std::borrow::Cow<'_, str>, usize)> {
    let spans: Vec<&Span> = spans.iter().filter(|s| !s.text.is_empty()).collect();
    let pad = CODE_PAD.len_utf8();
    (0..spans.len())
        .map(|i| {
            let s = spans[i];
            let (mut lead, mut trail) = (0, 0);
            if s.code {
                let before = i.checked_sub(1).and_then(|j| spans[j].text.chars().last());
                let after = spans.get(i + 1).and_then(|n| n.text.chars().next());
                if before.is_some_and(char::is_whitespace) {
                    lead = pad;
                }
                if after.is_some_and(char::is_whitespace) {
                    trail = pad;
                }
            }
            (s, lead, shown(s), trail)
        })
        .collect()
}

/// A span's text as it is laid out: exactly its text, a file name with
/// room for its icon before it.
fn shown(s: &Span) -> std::borrow::Cow<'_, str> {
    if s.code && file_like(&s.text) {
        format!("{ICON_GAP}{}", s.text).into()
    } else {
        s.text.as_str().into()
    }
}

/// The file chips in the laid-out text: where each sits, and its name.
fn file_chips(spans: &[Span]) -> Vec<(std::ops::Range<usize>, String)> {
    let mut out = vec![];
    let mut at = 0;
    for (s, lead, body, trail) in laid(spans) {
        let start = at + lead;
        if s.code && file_like(&s.text) {
            out.push((start..start + body.len(), s.text.clone()));
        }
        at = start + body.len() + trail;
    }
    out
}

/// Where the code spans sit in the laid-out text.
fn code_ranges(spans: &[Span]) -> Vec<std::ops::Range<usize>> {
    let mut out = vec![];
    let mut at = 0;
    for (s, lead, body, trail) in laid(spans) {
        let start = at + lead;
        if s.code {
            out.push(start..start + body.len());
        }
        at = start + body.len() + trail;
    }
    out
}

/// Rounded grounds behind inline code, one per row a span wraps onto: text
/// runs can only fill square, so these are painted from the laid-out
/// glyph positions, under the text.
fn chips(layout: TextLayout, ranges: Vec<std::ops::Range<usize>>, t: &Theme) -> impl IntoElement {
    let (bg, edge, radius, reach, inset_frac) = (
        t.extra.code_inline_bg,
        t.extra.code_inline_edge,
        t.radius.small,
        t.size.code_chip_reach,
        t.size.code_chip_inset,
    );
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let line = layout.line_height();
            let text = layout.text();
            for r in &ranges {
                for b in rows(&layout, &text, r.clone(), line) {
                    let inset = b.size.height * inset_frac;
                    let b = Bounds::new(
                        point(b.origin.x - px(reach), b.origin.y + inset),
                        size(b.size.width + px(reach * 2.), b.size.height - inset * 2.),
                    );
                    window.paint_quad(
                        fill(b, bg).corner_radii(radius).border_widths(px(1.)).border_color(edge),
                    );
                }
            }
        },
    )
    .absolute()
    .size_full()
}

/// The file chips' icons (the file's own, full colour), each placed in the
/// room its chip keeps before the name, on whichever row the name landed.
/// Laid out once the text is (this sits after it), so the glyphs' places
/// are known.
fn file_icons(
    layout: TextLayout,
    files: Vec<(std::ops::Range<usize>, String)>,
    side: gpui::Pixels,
    icon_shift: gpui::Pixels,
) -> impl IntoElement {
    canvas(
        move |_, window, cx| {
            let line = layout.line_height();
            let text = layout.text();
            let mut out = vec![];
            for (r, name) in &files {
                let Some(first) = rows(&layout, &text, r.clone(), line).into_iter().next() else {
                    continue;
                };
                let at = point(
                    first.origin.x - icon_shift,
                    first.origin.y + (first.size.height - side) / 2.,
                );
                let mut el = gpui::img(super::file_icon::asset(name, false, name))
                    .size(side)
                    .into_any_element();
                el.prepaint_as_root(at, size(side, side).map(Into::into), window, cx);
                out.push(el);
            }
            out
        },
        |_, mut icons, window, cx| {
            for el in &mut icons {
                el.paint(window, cx);
            }
        },
    )
    .absolute()
    .size_full()
}

/// Group per-character `(ch, start_pos, end_pos)` pairs into `(x0, y, x1)` ink
/// spans per visual line.
///
/// In GPUI's `WrappedLineLayout::position_for_index`, a soft wrap right before
/// `char_start` returns `p0` at the end of the previous row (`p0.y`) while
/// `char_end` advances to the new row (`p1.y`, where `char_start` starts at
/// `origin_x`). Comparing `p0.y` and `p1.y` places wrapped glyphs cleanly on
/// `p1.y` from `origin_x..p1.x` and never paints a phantom box on `p0.y`.
///
/// A span on more than one row keeps only rows with real ink: a sliver
/// narrower than `min_w` (a glyph's edge left at a row's end, as Windows'
/// layout reports when the span wraps whole) would paint as an empty chip.
fn glyph_rows(
    origin_x: f32,
    min_w: f32,
    glyphs: &[(char, (f32, f32), (f32, f32))],
) -> Vec<(f32, f32, f32)> {
    let mut out: Vec<(f32, f32, f32)> = Vec::new();
    let mut cur: Option<(f32, f32, f32)> = None;
    for &(ch, p0, p1) in glyphs {
        let (y, x0, x1) = if (p0.1 - p1.1).abs() < 0.5 {
            (p0.1, p0.0, p1.0)
        } else {
            (p1.1, origin_x.min(p1.0), p1.0)
        };
        if ch.is_whitespace() {
            if let Some((cy, rx0, rx1)) = cur {
                if (cy - y).abs() >= 0.5 {
                    if rx1 > rx0 {
                        out.push((rx0, cy, rx1));
                    }
                    cur = None;
                }
            }
            continue;
        }
        if x1 <= x0 {
            continue;
        }
        match cur {
            Some((cy, rx0, rx1)) if (cy - y).abs() < 0.5 => {
                cur = Some((cy, rx0.min(x0), rx1.max(x1)));
            }
            Some((cy, rx0, rx1)) => {
                if rx1 > rx0 {
                    out.push((rx0, cy, rx1));
                }
                cur = Some((y, x0, x1));
            }
            None => {
                cur = Some((y, x0, x1));
            }
        }
    }
    if let Some((cy, rx0, rx1)) = cur {
        if rx1 > rx0 {
            out.push((rx0, cy, rx1));
        }
    }
    if out.len() > 1 {
        out.retain(|&(x0, _, x1)| x1 - x0 >= min_w);
    }
    out
}

/// The bounds a range covers on each row it wraps onto, trimmed to sit
/// inside the line's height.
fn rows(
    layout: &TextLayout,
    text: &str,
    r: std::ops::Range<usize>,
    line: gpui::Pixels,
) -> Vec<Bounds<gpui::Pixels>> {
    let Some(slice) = text.get(r.clone()) else {
        return vec![];
    };
    let origin_x = f32::from(layout.bounds().origin.x);
    let mut glyphs: Vec<(char, (f32, f32), (f32, f32))> = Vec::new();
    for (rel, ch) in slice.char_indices() {
        let start = r.start + rel;
        let end = start + ch.len_utf8();
        let (Some(p0), Some(p1)) = (
            layout.position_for_index(start),
            layout.position_for_index(end),
        ) else {
            continue;
        };
        // A file chip's icon room is ink, not a space to skip.
        let ch = if ch == ICON_GAP { 'I' } else { ch };
        glyphs.push((
            ch,
            (f32::from(p0.x), f32::from(p0.y)),
            (f32::from(p1.x), f32::from(p1.y)),
        ));
    }
    let inset = line * 0.13;
    // The narrowest real glyph is a fifth of the line or more (a full stop).
    let min_w = f32::from(line) * 0.18;
    glyph_rows(origin_x, min_w, &glyphs)
        .into_iter()
        .map(|(x0, y, x1)| {
            Bounds::new(
                point(px(x0), px(y) + inset),
                size(px(x1 - x0), line - inset * 2.),
            )
        })
        .collect()
}

/// What a clickable stretch of a reply opens.
#[derive(Clone, Debug, PartialEq)]
enum Target {
    /// A link: its address, opened in the system browser.
    Link(String),
    /// A file chip: the file's name or path, opened from the chat's folder.
    File(String),
    /// A link to a path (`[the plan](docs/PLAN.md)`): opened from the
    /// chat's folder, like a file chip.
    Path(String),
}

/// The clickable stretches of laid-out text: its links (neighbouring spans
/// of one link joined) and its file chips.
fn targets(spans: &[Span]) -> Vec<(std::ops::Range<usize>, Target)> {
    let mut out: Vec<(std::ops::Range<usize>, Target)> = vec![];
    let mut at = 0;
    // The address of the link the last pushed stretch belongs to.
    let mut last_link: Option<String> = None;
    for (s, lead, body, trail) in laid(spans) {
        let len = body.len();
        // A link's code keeps its padding inside the link.
        let (from, to) = if s.link.is_some() {
            (at, at + lead + len + trail)
        } else {
            (at + lead, at + lead + len)
        };
        if let Some(url) = &s.link {
            // Neighbouring spans of one link (bold inside it) join up.
            match out.last_mut() {
                Some((r, _)) if last_link.as_deref() == Some(url.as_str()) && r.end == from => {
                    r.end = to
                }
                _ => out.push((
                    from..to,
                    match file_link(url) {
                        Some(path) => Target::Path(path),
                        None => Target::Link(url.clone()),
                    },
                )),
            }
            last_link = Some(url.clone());
            at += lead + len + trail;
            continue;
        }
        last_link = None;
        if s.code && file_like(&s.text) {
            out.push((from..to, Target::File(s.text.clone())));
        }
        at += lead + len + trail;
    }
    out
}

fn linked_text(id: ElementId, spans: &[Span], text: StyledText) -> AnyElement {
    let found = targets(spans);
    if found.is_empty() {
        return text.into_any_element();
    }
    let ranges: Vec<_> = found.iter().map(|(r, _)| r.clone()).collect();
    let open = std::rc::Rc::new(found);
    InteractiveText::new(id, text)
        .on_click(ranges, move |i, window, cx| match &open[i].1 {
            Target::Link(url) => open_link(url, cx),
            Target::File(name) | Target::Path(name) => window.dispatch_action(
                Box::new(super::OpenFileChip {
                    name: name.clone().into(),
                }),
                cx,
            ),
        })
        .into_any_element()
}

/// A link to a path in the chat's folder (`docs/PLAN.md`, `./src/a.rs#L4`):
/// the path, without any `#part` or `?query`. None for an address with a
/// scheme (`https:`, `mailto:`, `javascript:`) or a link to a heading only.
fn file_link(url: &str) -> Option<String> {
    let u = url.trim();
    let scheme = u.find(':').is_some_and(|i| {
        i > 1
            && u[..i]
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
    });
    if scheme || u.starts_with("//") {
        return None;
    }
    let path = u.split(['#', '?']).next().unwrap_or_default();
    let path = path.replace("%20", " ");
    let path = path.trim_start_matches("./").trim();
    (!path.is_empty()).then(|| path.to_string())
}

/// Whether a link can do anything when clicked: open in the browser or
/// mail app, or open a file in the chat's folder. Anything else
/// (`javascript:`, `file:`, a link to a heading) reads as plain text.
fn usable_link(url: &str) -> bool {
    openable(url) || file_link(url).is_some()
}

/// Open a link from a reply: web and mail addresses go to the system's
/// handler; anything else (a relative path, `javascript:`) is left alone.
fn open_link(url: &str, cx: &mut App) {
    if openable(url) {
        cx.open_url(url);
    }
}

fn openable(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    ["http://", "https://", "mailto:"]
        .iter()
        .any(|p| lower.starts_with(p))
}

/// Text cut into plain pieces and bare `http(s)://` addresses, each address
/// with itself as its link. Closing punctuation after an address stays text.
fn split_urls(text: &str) -> Vec<(&str, Option<String>)> {
    let mut out = vec![];
    let mut rest = text;
    loop {
        let start = ["http://", "https://"]
            .iter()
            .filter_map(|p| rest.find(p))
            .filter(|&i| i == 0 || !rest[..i].ends_with(|c: char| c.is_alphanumeric()))
            .min();
        let Some(start) = start else { break };
        let tail = &rest[start..];
        let mut end = tail
            .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '`'))
            .unwrap_or(tail.len());
        // A sentence's full stop, a closing bracket nobody opened.
        while end > 0 {
            let c = tail[..end].chars().next_back().unwrap_or(' ');
            let open = |o: char| tail[..end].matches(o).count();
            let unbalanced =
                (c == ')' && open('(') < open(')')) || (c == ']' && open('[') < open(']'));
            if matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '*') || unbalanced {
                end -= c.len_utf8();
            } else {
                break;
            }
        }
        let url = &tail[..end];
        if url.len() <= "https://".len() {
            // "http://" on its own: plain text.
            out.push((&rest[..start + end.max(1)], None));
            rest = &rest[start + end.max(1)..];
            continue;
        }
        if start > 0 {
            out.push((&rest[..start], None));
        }
        out.push((url, Some(url.to_string())));
        rest = &tail[end..];
    }
    if !rest.is_empty() {
        out.push((rest, None));
    }
    out
}

/// The text of `spans` and its styled runs.
fn run_list(
    spans: &[Span],
    t: &Theme,
    family: &SharedString,
    base_weight: FontWeight,
    color: gpui::Hsla,
) -> (String, Vec<TextRun>) {
    let mut text = String::new();
    let mut runs = vec![];
    // Code's padding is laid in the reply's own face, so it is as wide
    // there as anywhere, and carries no ink.
    let pad_run = |len: usize| TextRun {
        len,
        font: font(family.clone()),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    for (s, lead, shown, trail) in laid(spans) {
        if lead > 0 {
            text.push(CODE_PAD);
            runs.push(pad_run(lead));
        }
        text.push_str(&shown);
        let mut f = font(if s.code {
            t.font_code_inline.clone()
        } else {
            family.clone()
        });
        // Code keeps the mono face's regular weight, in bold text too: the
        // mono faces ship Regular and Bold only, and bold mono shouts.
        f.weight = if s.code {
            FontWeight::NORMAL
        } else if s.bold {
            FontWeight::SEMIBOLD
        } else {
            base_weight
        };
        if s.italic {
            f.style = FontStyle::Italic;
        }
        runs.push(TextRun {
            len: shown.len(),
            font: f,
            // Links take reply_link (#f5f5f5) with a faint underline that
            // firms up on hover (`link_underlines`);
            // inline code sits on a neutral pill.
            color: if s.link.is_some() {
                t.extra.reply_link
            } else if s.code {
                t.extra.code_inline_fg
            } else {
                color
            },
            background_color: None,
            underline: None,
            strikethrough: s.strike.then(|| StrikethroughStyle {
                thickness: px(1.),
                color: Some(color),
            }),
        });
        if trail > 0 {
            text.push(CODE_PAD);
            runs.push(pad_run(trail));
        }
    }
    let runs = fade_here(&text, runs);
    (text, runs)
}

thread_local! {
    /// While a text writes itself in (`with_fades`): the shown characters
    /// drawn so far, and the stretches of them still fading.
    static FADING: std::cell::RefCell<Option<(usize, Vec<super::reveal::Fade>)>> =
        const { std::cell::RefCell::new(None) };
    /// The caret at the end of a reply being written: its ink now, while one
    /// is drawn (`render_revealing`).
    static CARET: std::cell::Cell<Option<f32>> = const { std::cell::Cell::new(None) };
    /// A caret was drawn since the last `take_caret`: its view draws on.
    static CARET_DRAWN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The caret a reply being written ends in: a thin bar after its last word.
const CARET_GLYPH: char = '\u{2502}';

/// Whether a caret was drawn since last asked: the view keeps drawing
/// frames, so it pulses.
pub fn take_caret() -> bool {
    CARET_DRAWN.with(|c| c.replace(false))
}

/// The caret's ink `ms` into its pulse: a soft breath between faint and
/// half, never a hard blink.
fn caret_ink(ms: f32, period: f32) -> f32 {
    let phase = (ms / period.max(1.)) * std::f32::consts::TAU;
    0.2 + 0.4 * (0.5 + 0.5 * phase.cos())
}

/// Whether a caret can follow `shown`: it ends mid-line in prose, not on a
/// new line, a fence or a table row, where a bar would read as text.
fn caret_fits(shown: &str) -> bool {
    let Some(last) = shown.lines().last() else { return false };
    let l = last.trim_start();
    !shown.ends_with('\n')
        && !l.is_empty()
        && !l.starts_with("```")
        && !l.starts_with("~~~")
        && !l.starts_with('|')
        // A heading's or list's marks alone ("##", "-") are not words yet.
        && l.chars().any(char::is_alphanumeric)
        && !shown.trim_end().ends_with(CARET_GLYPH)
}

/// `draw` with `fades` laid on the characters it shows, counted in the order
/// they are drawn (paragraphs, headings, list items, quotes, table cells and
/// code, top to bottom); returns what it drew and how many characters it
/// showed.
pub fn with_fades<R>(fades: Vec<super::reveal::Fade>, draw: impl FnOnce() -> R) -> (R, usize) {
    let before = FADING.with(|c| c.replace(Some((0, fades))));
    let drawn = draw();
    let shown = FADING
        .with(|c| c.replace(before))
        .map_or(0, |(at, _)| at);
    (drawn, shown)
}

/// The runs for `text`, drawn next: faded where a stretch still fading
/// covers it (`with_fades`); as they are otherwise.
pub(super) fn fade_here(text: &str, runs: Vec<TextRun>) -> Vec<TextRun> {
    FADING.with(|c| {
        let mut c = c.borrow_mut();
        let Some((at, fades)) = c.as_mut() else {
            return runs;
        };
        let n = text.chars().count();
        let mut here: Vec<(std::ops::Range<usize>, f32)> = fades
            .iter()
            .filter_map(|f| {
                let (a, b) = (f.from.max(*at), f.to.min(*at + n));
                (a < b).then(|| (a - *at..b - *at, f.alpha))
            })
            .collect();
        // The caret, at the very end of the text being written.
        if let Some(ink) = CARET.with(|c| c.get()).filter(|_| text.ends_with(CARET_GLYPH)) {
            here.retain(|(r, _)| r.end < n);
            here.push((n - 1..n, ink));
        }
        *at += n;
        if here.is_empty() {
            runs
        } else {
            fade_ranges(text, runs, &here)
        }
    })
}

/// Splits `runs` so each stretch of `text` in `ranges` (in characters) is
/// drawn at its opacity: ink, strike lines and code colours alike.
pub fn fade_ranges(
    text: &str,
    runs: Vec<TextRun>,
    ranges: &[(std::ops::Range<usize>, f32)],
) -> Vec<TextRun> {
    // Character index to byte, for every character and the end.
    let bytes: Vec<usize> = text
        .char_indices()
        .map(|(i, _)| i)
        .chain([text.len()])
        .collect();
    let at = |c: usize| bytes[c.min(bytes.len() - 1)];
    let spans: Vec<(usize, usize, f32)> = ranges
        .iter()
        .map(|(r, a)| (at(r.start), at(r.end), *a))
        .filter(|(a, b, _)| a < b)
        .collect();
    let alpha = |b: usize| {
        spans
            .iter()
            .find(|(lo, hi, _)| *lo <= b && b < *hi)
            .map_or(1., |s| s.2)
    };
    let mut out = vec![];
    let mut pos = 0;
    for run in runs {
        let (lo, hi) = (pos, pos + run.len);
        pos = hi;
        let mut cuts: Vec<usize> = spans
            .iter()
            .flat_map(|(a, b, _)| [*a, *b])
            .filter(|c| *c > lo && *c < hi)
            .collect();
        cuts.sort_unstable();
        cuts.dedup();
        let mut from = lo;
        for to in cuts.into_iter().chain([hi]) {
            let k = alpha(from);
            let mut r = run.clone();
            r.len = to - from;
            if k < 1. {
                r.color = r.color.opacity(k);
                if let Some(st) = r.strikethrough.as_mut() {
                    st.color = st.color.map(|c| c.opacity(k));
                }
                r.background_color = r.background_color.map(|c| c.opacity(k));
            }
            out.push(r);
            from = to;
        }
    }
    out
}

/// A text still writing itself in (`reveal`): what has arrived so far,
/// paced, its newest characters fading in. `copy.streaming`: still
/// arriving; `copy.key` keys its clock.
pub fn render_revealing(src: &str, t: &Theme, copy: &CopyContext, look: Look) -> AnyElement {
    let shown = super::reveal::step(&copy.key, src, copy.streaming, &t.motion);
    let text = &src[..shown.upto];
    // While the reply is written, a soft caret breathes after its last word.
    let caret = copy.streaming && super::reveal::animating() && caret_fits(text);
    if !caret {
        let (el, vis) = with_fades(shown.fades, || render_as(text, t, copy, look));
        super::reveal::measured(&copy.key, vis);
        return el;
    }
    static EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let ms = EPOCH.get_or_init(std::time::Instant::now).elapsed().as_millis() as f32;
    let period = super::motion::played(t.motion.cursor_blink_ms) as f32;
    CARET.with(|c| c.set(Some(caret_ink(ms, period))));
    CARET_DRAWN.with(|c| c.set(true));
    let with_caret = format!("{text}{CARET_GLYPH}");
    let (el, vis) = with_fades(shown.fades, || render_as(&with_caret, t, copy, look));
    CARET.with(|c| c.set(None));
    // The caret is no part of the text: the clock counts without it.
    super::reveal::measured(&copy.key, vis.saturating_sub(1));
    el
}

pub fn render(src: &str, t: &Theme, copy: &CopyContext) -> AnyElement {
    render_as(src, t, copy, Look::Chat)
}

pub fn render_as(src: &str, t: &Theme, copy: &CopyContext, look: Look) -> AnyElement {
    let doc = look == Look::Document;
    let aside = look == Look::Aside;
    let blocks = parse(src);
    let (size, leading) = match look {
        Look::Document => (t.size.doc_text, t.size.line_height_doc),
        Look::Aside => (t.text.body_sm, t.size.line_height_chat),
        Look::Chat => (t.size.chat_text, t.size.line_height_chat),
    };
    // Prose in the warm body ink, a shade under headings; an aside quieter.
    let prose = if aside {
        t.colors.text_muted
    } else {
        t.colors.text_body
    };
    let mut col = div()
        .flex()
        .flex_col()
        .w_full()
        .text_size(size)
        .line_height(relative(leading));
    let mut prev: Option<&'static str> = None;
    for (n, b) in blocks.into_iter().enumerate() {
        // Space above a block depends on what it follows: list items sit
        // close together, headings and code get room above them.
        let kind = match &b {
            Block::Item { .. } => "item",
            Block::Heading(..) => "heading",
            Block::Code { .. } | Block::Table { .. } => "code",
            _ => "text",
        };
        let gap = match (prev, kind, doc) {
            (None, _, _) => px(0.),
            (Some("item"), "item", false) => t.space.xs,
            (Some("item"), "item", true) => px(6.),
            (_, "heading", false) => t.space.lg + t.space.xs,
            (_, "heading", true) => t.space.xl + t.space.xs,
            (Some("heading"), _, false) => t.space.sm,
            (Some("heading"), _, true) => t.space.sm + px(2.),
            (_, "code", false) | (Some("code"), _, false) => t.space.md,
            (_, "code", true) | (Some("code"), _, true) => t.space.lg,
            // Paragraphs breathe apart, as a page's do.
            (_, _, false) => t.space.md,
            (_, _, true) => t.space.md,
        };
        prev = Some(kind);
        let id = ElementId::Name(format!("md-{}-{n}", copy.key).into());
        let el: AnyElement = match b {
            Block::Para(spans) => div()
                .child(runs(id, &spans, t, FontWeight::NORMAL, prose))
                .into_any_element(),
            // A document's title is set in the display serif, as the greeting is.
            Block::Heading(1, spans) if doc => div()
                .text_size(t.size.doc_title)
                .line_height(relative(1.2))
                .child(runs_in(
                    id,
                    &spans,
                    t,
                    &t.font_display,
                    t.display_weight,
                    t.colors.text_strong,
                ))
                .into_any_element(),
            Block::Heading(level, spans) => div()
                .text_size(match (level, doc) {
                    // A step above the 14px body each, on whole pixels.
                    (1, false) => t.size.chat_text + px(3.),
                    (2, false) => t.size.chat_text + px(2.),
                    (_, false) => t.size.chat_text + px(1.),
                    (2, true) => t.text.subheading,
                    (_, true) => t.text.body,
                })
                .line_height(relative(1.35))
                .child(runs(
                    id,
                    &spans,
                    t,
                    // The top two levels a weight heavier: one clear step.
                    if level <= 2 {
                        FontWeight::BOLD
                    } else {
                        FontWeight::SEMIBOLD
                    },
                    t.colors.text_strong,
                ))
                .into_any_element(),
            Block::Item {
                number,
                depth,
                spans,
                task,
            } => div()
                .flex()
                .gap(t.space.sm)
                .pl(t.space.xs + t.space.lg * depth as f32)
                .child(match task {
                    // A checkbox, centred on the first line.
                    Some(done) => div()
                        .flex_none()
                        .h(relative(1.))
                        .min_w(t.space.lg)
                        .pt((size * leading - t.size.icon_sm) / 2.)
                        .child(icon(
                            if done {
                                "icons/square-check.svg"
                            } else {
                                "icons/square.svg"
                            },
                            t.size.icon_sm,
                            if done {
                                t.colors.primary
                            } else {
                                t.colors.text_subtle
                            },
                        ))
                        .into_any_element(),
                    // Step numbers carry meaning, so they read at 4.5:1.
                    None => match number {
                        Some(n) => div()
                            .flex_none()
                            .min_w(t.space.lg)
                            .text_color(t.colors.text_muted)
                            .child(format!("{n}."))
                            .into_any_element(),
                        // A bullet per level, as a written outline: a dot, a
                        // ring, a dash. Drawn, not typed, so every face
                        // shows it round (some draw • square).
                        None => {
                            let ink = t.colors.text_muted;
                            let mark = match depth.min(2) {
                                0 => div().size(px(5.)).rounded(px(2.5)).bg(ink),
                                1 => div()
                                    .size(px(6.))
                                    .rounded(px(3.))
                                    .border_1()
                                    .border_color(ink),
                                _ => div().w(px(6.)).h(px(1.5)).rounded(px(1.)).bg(ink),
                            };
                            div()
                                .flex_none()
                                .w(t.space.lg)
                                .h(px(f32::from(size) * leading))
                                .flex()
                                .items_center()
                                .child(mark)
                                .into_any_element()
                        }
                    },
                })
                .child(div().flex_1().min_w_0().child(runs(
                    id,
                    &spans,
                    t,
                    FontWeight::NORMAL,
                    if task == Some(true) {
                        t.colors.text_muted
                    } else {
                        prose
                    },
                )))
                .into_any_element(),
            Block::Quote(spans) => div()
                .border_l_2()
                .border_color(t.colors.border)
                .pl(t.space.md)
                .child(runs(id, &spans, t, FontWeight::NORMAL, prose))
                .into_any_element(),
            Block::Alert { kind, first, spans } => {
                let (border, bg) = kind.colors(t);
                let mut b = div()
                    .flex()
                    .flex_col()
                    .gap(t.space.xs)
                    .border_l(px(3.))
                    .border_color(border)
                    .bg(bg)
                    .rounded_r(t.radius.button)
                    .px(t.space.md)
                    .py(t.space.sm);
                if first {
                    b = b.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(t.space.xs)
                            .child(icon(kind.icon(), t.size.icon_sm, t.colors.text_muted))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.colors.text_strong)
                                    .child(kind.title()),
                            ),
                    );
                }
                b.child(runs(id, &spans, t, FontWeight::NORMAL, prose))
                    .into_any_element()
            }
            Block::Rule => crate::theme::rule(t).mx_0().into_any_element(),
            Block::Code { lang, code } => {
                let key = format!("{}-{n}", copy.key);
                // A diagram (Mermaid, an SVG) is drawn, unless you asked for its source.
                let source_shown = copy.sources.contains(key.as_str());
                match super::diagram_view::fence(&lang, &code, t) {
                    Some(svg) => diagram_block(&lang, code, svg, &key, source_shown, t, copy),
                    None => code_block(&lang, code, &key, t, copy),
                }
            }
            Block::Table { align, head, rows } => table(&id.to_string(), &align, &head, &rows, t),
        };
        col = col.child(div().mt(gap).child(el));
    }
    col.into_any_element()
}

/// How a table shares its width: per column, a share that follows how much
/// text the column holds, and the fewest characters it may shrink to, its
/// longest word (so "Hartmann" never breaks into "Hartm|ann"; capped, so a
/// long link can't take the table).
fn column_fit(head: &[Vec<Span>], rows: &[Vec<Vec<Span>>], columns: usize) -> Vec<(f32, usize)> {
    let text = |c: Option<&Vec<Span>>| -> String {
        c.map(|c| c.iter().map(|s| s.text.as_str()).collect())
            .unwrap_or_default()
    };
    (0..columns)
        .map(|i| {
            let cells = std::iter::once(text(head.get(i)))
                .chain(rows.iter().map(|r| text(r.get(i))))
                .collect::<Vec<_>>();
            let longest = cells.iter().map(|c| c.chars().count()).max().unwrap_or(0);
            let word = cells
                .iter()
                .flat_map(|c| c.split_whitespace().map(|w| w.chars().count()))
                .max()
                .unwrap_or(0);
            (longest.clamp(3, 40) as f32, word.min(18))
        })
        .collect()
}

/// A table: columns as wide as their content asks, a tinted header,
/// hairlines between rows.
fn table(
    key: &str,
    align: &[Alignment],
    head: &[Vec<Span>],
    rows: &[Vec<Vec<Span>>],
    t: &Theme,
) -> AnyElement {
    let columns = head
        .len()
        .max(rows.iter().map(|r| r.len()).max().unwrap_or(0))
        .max(1);
    // A column of numbers with no alignment of its own sits right, so its
    // digits line up.
    let align: Vec<Alignment> = (0..columns)
        .map(|i| match align.get(i).copied().unwrap_or(Alignment::None) {
            Alignment::None if numeric_column(rows, i) => Alignment::Right,
            a => a,
        })
        .collect();
    let align = align.as_slice();
    // An average character at this size, bold included, for the floor.
    let char_w = f32::from(t.text.body_sm) * 0.62;
    let fit = column_fit(head, rows, columns);
    // Many columns: snugger cells, so more of them fit before it scrolls.
    let pad = if columns > 5 { t.space.sm } else { t.space.md };
    let floor = |word: usize| px(word as f32 * char_w) + pad * 2.;
    // The table's own floor: past the panel's width it scrolls sideways
    // rather than clip its last columns.
    let least = fit.iter().fold(px(0.), |w, f| w + floor(f.1));
    let row = |cells: &[Vec<Span>], header: bool, y: usize| {
        let mut r = div().flex().w_full();
        for i in 0..columns {
            let id = ElementId::Name(format!("{key}-{y}-{i}").into());
            let spans = cells.get(i).map(|c| c.as_slice()).unwrap_or(&[]);
            // A block, not a flex row, so long cells wrap inside their column.
            let (share, word) = fit[i];
            let cell = div()
                .flex_basis(px(0.))
                .flex_grow(share)
                .flex_shrink_1()
                .min_w(floor(word))
                .px(pad)
                .py(t.space.sm)
                .map(|d| match align.get(i) {
                    Some(Alignment::Right) => d.text_right(),
                    Some(Alignment::Center) => d.text_center(),
                    _ => d,
                })
                .child(runs(
                    id,
                    spans,
                    t,
                    if header {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    },
                    if header {
                        t.colors.text_strong
                    } else {
                        t.colors.text
                    },
                ));
            r = r.child(cell);
        }
        r
    };
    let mut out = div()
        .w_full()
        .min_w(least)
        .flex()
        .flex_col()
        .text_size(t.text.body_sm)
        .line_height(relative(1.45));
    if !head.is_empty() {
        out = out.child(row(head, true, 0).bg(t.extra.table_head));
    }
    for (y, r) in rows.iter().enumerate() {
        out = out.child(
            row(r, false, y + 1)
                .border_t_1()
                .border_color(t.colors.border),
        );
    }
    div()
        .id(ElementId::Name(format!("{key}-table").into()))
        .w_full()
        // On a card, as by day: its rows never sit on the bare session.
        .bg(t.colors.surface)
        .border_1()
        .border_color(t.colors.border)
        .rounded(t.radius.button)
        .overflow_x_scroll()
        .child(out)
        .into_any_element()
}

/// Whether every filled cell of column `i` is a number (`42`, `-3.5`,
/// `84.3%`, `$1,200`, `2.32M`, `96.9% (89.3M / 92.2M in)` is not).
fn numeric_column(rows: &[Vec<Vec<Span>>], i: usize) -> bool {
    let mut any = false;
    for r in rows {
        let text: String = r
            .get(i)
            .map(|c| c.iter().map(|s| s.text.as_str()).collect())
            .unwrap_or_default();
        let s = text.trim();
        if s.is_empty() || matches!(s, "-" | "—" | "–") {
            continue;
        }
        if !number(s) {
            return false;
        }
        any = true;
    }
    any
}

fn number(s: &str) -> bool {
    let s = s.trim_start_matches(['+', '-', '−', '~', '$', '€', '£', '≈']);
    let s = s.trim_end_matches(['%', 'x', '×', 'k', 'K', 'M', 'B', 's']);
    !s.is_empty()
        && s.starts_with(|c: char| c.is_ascii_digit())
        && s.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',')
}

fn code_block(lang: &str, code: String, key: &str, t: &Theme, copy: &CopyContext) -> AnyElement {
    let copied = copy.copied.as_deref() == Some(key);
    let shown: SharedString = code.clone().into();
    let state = copy.state.clone();
    let key_owned: SharedString = key.to_string().into();
    let hover = t.colors.hover;
    div()
        .w_full()
        .bg(t.colors.surface)
        .border_1()
        .border_color(t.colors.border)
        .rounded(t.radius.card)
        .overflow_hidden()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(t.space.md)
                .py(t.space.xs)
                .border_b_1()
                .border_color(t.colors.border)
                .text_size(t.text.caption)
                .text_color(t.colors.text_muted)
                .child(
                    div()
                        .font_family(t.font_mono.clone())
                        .child(if lang.is_empty() {
                            "text".to_string()
                        } else {
                            lang.to_string()
                        }),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("copy-{key}")))
                        .flex()
                        .items_center()
                        .gap(t.space.xs)
                        .px(t.space.sm)
                        .py(px(2.))
                        .rounded(t.radius.small)
                        .cursor_pointer()
                        .map(crate::ui::button::press)
                        .hover(move |s| s.bg(hover))
                        .text_color(if copied {
                            t.extra.success
                        } else {
                            t.colors.text_muted
                        })
                        .child(icon(
                            if copied {
                                "icons/check.svg"
                            } else {
                                "icons/copy.svg"
                            },
                            t.size.icon_sm,
                            if copied {
                                t.extra.success
                            } else {
                                t.colors.text_muted
                            },
                        ))
                        .child(if copied { "Copied" } else { "Copy" })
                        .on_click(move |_, _, cx: &mut App| {
                            cx.write_to_clipboard(ClipboardItem::new_string(code.clone()));
                            let key = key_owned.clone();
                            state.update(cx, |s, cx| s.mark_copied(key, cx));
                        }),
                ),
        )
        .child({
            let wrap_plain =
                matches!(lang.to_ascii_lowercase().as_str(), "" | "text" | "plaintext")
                    && !shown.lines().any(drawing_line);
            div()
                .id(SharedString::from(format!("code-{key}")))
                .when(!wrap_plain, |d| d.overflow_x_scroll().whitespace_nowrap())
                .px(t.space.md)
                .py(t.space.sm)
                .bg(t.extra.inset)
                .font_family(t.font_mono.clone())
                .text_size(t.text.caption)
                .line_height(relative(1.5))
                .text_color(t.colors.text)
                .child(code_text(&shown, lang, t))
        })
        .into_any_element()
}

/// A diagram a reply wrote: drawn in a card, with its kind, Code (show the
/// source instead), Open (the side panel, to zoom and download) and Copy.
fn diagram_block(
    lang: &str,
    code: String,
    svg: std::sync::Arc<str>,
    key: &str,
    source_shown: bool,
    t: &Theme,
    copy: &CopyContext,
) -> AnyElement {
    if source_shown {
        // The source, with a way back to the drawing.
        return div()
            .relative()
            .child(code_block(lang, code, key, t, copy))
            .child(
                div().absolute().top(px(3.)).right(px(84.)).child(
                    header_button(&format!("draw-{key}"), "icons/eye.svg", "Diagram", false, t)
                        .on_click({
                            let (state, key) =
                                (copy.state.clone(), SharedString::from(key.to_string()));
                            move |_, _, cx: &mut App| {
                                state.update(cx, |s, cx| s.toggle_diagram_code(key.clone(), cx))
                            }
                        }),
                ),
            )
            .into_any_element();
    }
    let copied = copy.copied.as_deref() == Some(key);
    let (copier, toggler, opener) = (copy.state.clone(), copy.state.clone(), copy.state.clone());
    let key_owned: SharedString = key.to_string().into();
    let toggle_key = key_owned.clone();
    let kind = match lang.to_ascii_lowercase().as_str() {
        "mermaid" | "mmd" => "Mermaid",
        _ => "SVG",
    };
    let natural = super::diagram_view::natural_width(&svg).unwrap_or(f32::from(t.size.column));
    let inner = (f32::from(t.size.column) - 2. * f32::from(t.space.md) - 2.).max(80.);
    let drawing = super::diagram_view::fluid(&svg, natural.min(inner), copy.scale);
    // Named for what it is, so the panel's title and a download read well.
    let first = code
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let stem = match first.as_str() {
        "sequencediagram" => "sequence-diagram",
        s if s.starts_with("statediagram") => "state-diagram",
        "graph" | "flowchart" => "flowchart",
        _ => "diagram",
    };
    let to_open = crate::state::FileRef {
        name: format!("{stem}.svg").into(),
        path: None,
        content: svg.to_string().into(),
        bytes: None,
    };
    // Zoomed: drawn at that width, scrolling inside the block when wider
    // than it. Fitted: at its own size or the column's, whichever is less.
    let zoom = copy.zooms.get(&key_owned).copied().unwrap_or(1.);
    let fit = natural.min(inner);
    let drawing = if (zoom - 1.).abs() < 0.01 {
        drawing
    } else {
        super::diagram_view::image(&svg, fit * zoom, copy.scale)
    };
    let zoomer = |id: &str, glyph: &'static str, tip: &'static str, by: Option<f32>| {
        let (state, key) = (copy.state.clone(), key_owned.clone());
        tool_button(&format!("{id}-{key_owned}"), glyph, tip, t).on_click(
            move |_, _, cx: &mut App| state.update(cx, |s, cx| s.zoom_diagram(key.clone(), by, cx)),
        )
    };
    let group: SharedString = format!("diagram-{key}").into();
    let fit_state = (copy.state.clone(), key_owned.clone());
    // The tools float over the drawing's corner, shown only while the
    // pointer is on the diagram, so at rest it is the drawing alone.
    let tools = div()
        .absolute()
        .top(t.space.sm)
        .right(t.space.sm)
        .flex()
        .items_center()
        .gap(px(2.))
        .p(px(3.))
        .rounded(t.radius.button)
        .bg(t.colors.surface)
        .border_1()
        .border_color(t.colors.border)
        .shadow(t.elevation_popover())
        .invisible()
        .group_hover(group.clone(), |d| d.visible())
        .child(zoomer(
            "zoom-out",
            "icons/minus.svg",
            "Zoom out",
            Some(1. / 1.25),
        ))
        .child(
            div()
                .id(SharedString::from(format!("zoom-fit-{key}")))
                .min_w(px(40.))
                .h(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(t.radius.button)
                .cursor_pointer()
                .map(crate::ui::button::press)
                .text_size(t.text.caption)
                .text_color(t.colors.text_muted)
                .hover({
                    let h = t.colors.hover;
                    move |d| d.bg(h)
                })
                .tooltip(|window, cx| {
                    gpui::component::tooltip::Tooltip::new("Fit to the column").build(window, cx)
                })
                .child(format!("{}%", (zoom * 100.).round()))
                .on_click(move |_, _, cx: &mut App| {
                    fit_state
                        .0
                        .update(cx, |s, cx| s.zoom_diagram(fit_state.1.clone(), None, cx))
                }),
        )
        .child(zoomer("zoom-in", "icons/plus.svg", "Zoom in", Some(1.25)))
        .child(div().w(px(1.)).h(px(16.)).mx(px(2.)).bg(t.colors.border))
        .child(
            tool_button(
                &format!("source-{key}"),
                "icons/code-xml.svg",
                "Show the code",
                t,
            )
            .on_click(move |_, _, cx: &mut App| {
                toggler.update(cx, |s, cx| s.toggle_diagram_code(toggle_key.clone(), cx))
            }),
        )
        .child(
            tool_button(
                &format!("open-{key}"),
                "icons/maximize-2.svg",
                "Open beside the chat",
                t,
            )
            .on_click(move |_, _, cx: &mut App| {
                opener.update(cx, |s, cx| s.open_doc(to_open.clone(), cx))
            }),
        )
        .child(
            tool_button(
                &format!("copy-{key}"),
                if copied {
                    "icons/check.svg"
                } else {
                    "icons/copy.svg"
                },
                if copied { "Copied" } else { "Copy the code" },
                t,
            )
            .on_click(move |_, _, cx: &mut App| {
                cx.write_to_clipboard(ClipboardItem::new_string(code.clone()));
                let key = key_owned.clone();
                copier.update(cx, |s, cx| s.mark_copied(key, cx));
            }),
        );
    let _ = kind;
    div()
        .id(SharedString::from(format!("diagram-block-{key}")))
        .group(group)
        .relative()
        .w_full()
        .bg(t.extra.sunk)
        .border_1()
        .border_color(t.colors.border)
        .rounded(t.radius.card)
        .overflow_hidden()
        .child(
            div()
                .id(SharedString::from(format!("diagram-scroll-{key}")))
                .w_full()
                .when(zoom > 1.01, |d| d.overflow_x_scroll())
                .child(
                    div()
                        .flex()
                        .when(zoom <= 1.01, |d| d.justify_center())
                        .px(t.space.lg)
                        .py(t.space.lg)
                        // The drawing fades in once it is ready, never a
                        // blank card snapping full.
                        .children(drawing.map(|d| {
                            // Fitted, the drawing takes its width from this
                            // wrapper; zoomed, it has its own.
                            let wrap = if zoom <= 1.01 {
                                div().w_full().flex().justify_center().child(d)
                            } else {
                                div().flex_none().child(d)
                            };
                            super::motion::rise_in(
                                wrap,
                                SharedString::from(format!("diagram-in-{key}")),
                                0.,
                                t,
                            )
                        })),
                ),
        )
        .child(tools)
        .into_any_element()
}

/// An icon button in a diagram's floating tools, its name as a tooltip.
fn tool_button(
    id: &str,
    path: &'static str,
    tip: &'static str,
    t: &Theme,
) -> gpui::Stateful<gpui::Div> {
    let hover = t.colors.hover;
    div()
        .id(SharedString::from(id.to_string()))
        .size(px(24.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(t.radius.button)
        .cursor_pointer()
        .map(crate::ui::button::press)
        .hover(move |d| d.bg(hover))
        .tooltip(move |window, cx| gpui::component::tooltip::Tooltip::new(tip).build(window, cx))
        .child(icon(path, t.size.icon_sm, t.colors.text_muted))
}

/// A small text button in a block's header.
fn header_button(
    id: &str,
    path: &'static str,
    label: &'static str,
    done: bool,
    t: &Theme,
) -> gpui::Stateful<gpui::Div> {
    let hover = t.colors.hover;
    let color = if done {
        t.extra.success
    } else {
        t.colors.text_muted
    };
    div()
        .id(SharedString::from(id.to_string()))
        .flex()
        .items_center()
        .gap(t.space.xs)
        .px(t.space.sm)
        .py(px(2.))
        .rounded(t.radius.small)
        .cursor_pointer()
        .map(crate::ui::button::press)
        .hover(move |s| s.bg(hover))
        .text_size(t.text.caption)
        .text_color(color)
        .child(icon(path, t.size.icon_xs, color))
        .child(label)
}

/// Code in `lang`, coloured with KodAct's code palette (comments italic).
pub fn code_text(code: &str, lang: &str, t: &Theme) -> StyledText {
    code_text_marked(code, lang, t, &[], t.colors.hover)
}

/// `code_text` with the byte ranges in `marks` laid on `mark`: the words a
/// change rewrote inside a line (`text_diff::changed_spans`).
pub fn code_text_marked(
    code: &str,
    lang: &str,
    t: &Theme,
    marks: &[std::ops::Range<usize>],
    mark: gpui::Hsla,
) -> StyledText {
    use crate::highlight::{highlight, Kind};
    let k = &t.code;
    let mut runs = vec![];
    for (range, kind) in highlight(code, lang).iter() {
        let mut f = font(t.font_mono.clone());
        if *kind == Kind::Comment {
            f.style = FontStyle::Italic;
        }
        let color = match kind {
            Kind::Plain => t.colors.text,
            Kind::Keyword => k.keyword,
            Kind::Str => k.string,
            Kind::Number => k.number,
            Kind::Comment => k.comment,
            Kind::Function => k.function,
            Kind::Type => k.type_,
            Kind::Variable => k.variable,
            Kind::Operator => k.operator,
            Kind::Meta => k.meta,
            Kind::Added => k.added,
            Kind::Removed => k.removed,
        };
        // Cut the run where a mark starts or ends inside it.
        let mut cuts: Vec<usize> = marks
            .iter()
            .flat_map(|m| [m.start, m.end])
            .filter(|&c| c > range.start && c < range.end && code.is_char_boundary(c))
            .collect();
        cuts.sort_unstable();
        cuts.dedup();
        let mut at = range.start;
        for end in cuts.into_iter().chain([range.end]) {
            let marked = marks.iter().any(|m| m.start <= at && at < m.end);
            runs.push(TextRun {
                len: end - at,
                font: f.clone(),
                color,
                background_color: marked.then_some(mark),
                underline: None,
                strikethrough: None,
            });
            at = end;
        }
    }
    let runs = fade_here(code, runs);
    StyledText::new(code.to_string()).with_runs(runs)
}

/// The language of a file, by its extension (for colouring its contents).
pub fn lang_of(path: &str) -> &str {
    path.rsplit_once('.')
        .map(|(_, ext)| ext)
        .filter(|e| !e.contains('/'))
        .unwrap_or("")
}

#[cfg(test)]
mod tests {

    #[test]
    fn a_link_that_shows_its_address_says_it_once() {
        assert!(says_the_same(
            "https://docs.kodact.dev/chat",
            "https://docs.kodact.dev/chat"
        ));
        assert!(says_the_same("kodact.dev", "https://www.kodact.dev/"));
        assert!(says_the_same("help@kodact.dev", "mailto:help@kodact.dev"));
        assert!(!says_the_same("the release notes", "https://kodact.dev/releases/0.9"));
        assert!(!says_the_same("support", "mailto:help@kodact.dev"));
    }

    #[test]
    fn front_matter_reads_as_yaml_not_a_heading() {
        let out = super::fence_front_matter("---\nname: KodAct\ncolors: x\n---\n# Title\n");
        assert_eq!(out, "```yaml\nname: KodAct\ncolors: x\n```\n# Title\n");
        // A rule later on, or an unclosed block, stays as written.
        assert_eq!(super::fence_front_matter("Hi\n---\n"), "Hi\n---\n");
        assert_eq!(super::fence_front_matter("---\nno end"), "---\nno end");
    }

    use super::*;

    #[test]
    fn a_url_in_code_keeps_its_text() {
        let b = parse("- Use the OpenAI portal (`https://chat.openai.com`) instead.");
        let Block::Item { spans, .. } = &b[0] else {
            panic!("{:?}", b[0])
        };
        let all: String = spans.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(
            all,
            "Use the OpenAI portal (https://chat.openai.com) instead."
        );
    }

    #[test]
    fn blocks_and_inline_styles() {
        let b = parse("# Title\n\nSome **bold** and `code`.\n\n- one\n- two\n\n1. first\n2. second\n\n```rust\nfn x() {}\n```\n\n> quoted\n\n---");
        assert_eq!(
            b[0],
            Block::Heading(
                1,
                vec![Span {
                    text: "Title".into(),
                    ..Default::default()
                }]
            )
        );
        let Block::Para(p) = &b[1] else {
            panic!("{:?}", b[1])
        };
        assert!(p.iter().any(|s| s.bold && s.text == "bold"));
        assert!(p.iter().any(|s| s.code && s.text == "code"));
        assert!(matches!(&b[2], Block::Item { number: None, .. }));
        assert!(matches!(
            &b[4],
            Block::Item {
                number: Some(1),
                ..
            }
        ));
        assert!(matches!(
            &b[5],
            Block::Item {
                number: Some(2),
                ..
            }
        ));
        assert_eq!(
            b[6],
            Block::Code {
                lang: "rust".into(),
                code: "fn x() {}".into()
            }
        );
        assert!(matches!(&b[7], Block::Quote(_)));
        // GitHub's callouts become their own blocks; a plain quote stays a quote.
        let a = parse("> [!WARNING]\n> Back up first.\n>\n> Then run it.\n\n> Just a quote.");
        assert!(matches!(&a[0], Block::Alert { kind: Alert::Warning, first: true, .. }));
        assert!(matches!(&a[1], Block::Alert { kind: Alert::Warning, first: false, .. }));
        assert!(matches!(&a[2], Block::Quote(_)));
        assert_eq!(b[8], Block::Rule);
    }

    #[test]
    fn inline_code_is_laid_out_as_itself() {
        let spans = vec![
            Span {
                text: "see ".into(),
                ..Default::default()
            },
            Span {
                text: "a.rs".into(),
                code: true,
                ..Default::default()
            },
            Span {
                text: ".".into(),
                ..Default::default()
            },
        ];
        let text = |spans: &[Span]| -> String {
            laid(spans)
                .into_iter()
                .map(|(_, lead, body, trail)| {
                    format!(
                        "{}{body}{}",
                        CODE_PAD.to_string().repeat(lead / CODE_PAD.len_utf8()),
                        CODE_PAD.to_string().repeat(trail / CODE_PAD.len_utf8())
                    )
                })
                .collect()
        };
        // A file keeps room for its icon before it, and a little room from
        // the word before; none before the full stop.
        assert_eq!(text(&spans), "see \u{2005}\u{2003}a.rs.", "no padding before the full stop");
        assert_eq!(code_ranges(&spans), vec![7..14]);
        let word = Span {
            text: "cargo test".into(),
            code: true,
            ..Default::default()
        };
        assert_eq!(shown(&word), "cargo test", "a command is laid out as itself");
    }

    #[test]
    fn file_chips_and_links_are_both_clickable() {
        let spans = vec![
            Span {
                text: "see ".into(),
                ..Default::default()
            },
            Span {
                text: "verify.rs".into(),
                code: true,
                ..Default::default()
            },
            Span {
                text: " and ".into(),
                ..Default::default()
            },
            Span {
                text: "the notes".into(),
                link: Some("https://example.com".into()),
                ..Default::default()
            },
            Span {
                text: " via ".into(),
                ..Default::default()
            },
            Span {
                text: "cargo test".into(),
                code: true,
                ..Default::default()
            },
        ];
        assert_eq!(
            targets(&spans),
            // Each 3 bytes of code padding (`CODE_PAD`) on either side of
            // the file chip, where a space parts it from its neighbours.
            vec![
                (7..19, Target::File("verify.rs".into())),
                (27..36, Target::Link("https://example.com".into())),
            ]
        );
    }

    #[test]
    fn number_columns_are_found() {
        let cell = |s: &str| {
            vec![Span {
                text: s.into(),
                ..Default::default()
            }]
        };
        let rows = vec![
            vec![cell("Pass@1"), cell("84.3%"), cell("75")],
            vec![cell("Tokens"), cell("2.32M"), cell("—")],
        ];
        assert!(!numeric_column(&rows, 0));
        assert!(numeric_column(&rows, 1));
        assert!(numeric_column(&rows, 2));
        assert!(!number("v1.2"));
        assert!(number("$1,200"));
    }

    #[test]
    fn file_names_are_told_from_other_code() {
        for f in ["verify.rs", "src/ui/markdown.rs", "Cargo.toml", "self_check.py", "report.py"] {
            assert!(file_like(f), "{f} is a file");
        }
        for c in ["cargo test", "3.14", "x.y", "https://a.com/b.rs", "--flag.rs", "fn", "a.b()"] {
            assert!(!file_like(c), "{c} is not a file");
        }
    }

    #[test]
    fn a_table_s_columns_follow_their_content() {
        let span = |s: &str| vec![Span { text: s.into(), ..Default::default() }];
        let head = vec![span("ECU"), span("Owner"), span("Next step")];
        let rows = vec![vec![span("HCP5"), span("J. Hartmann"), span("Close 2 open bugs to reach 92.0%")]];
        let fit = super::column_fit(&head, &rows, 3);
        // The step's column gets the most room; none shrinks below its longest word.
        assert!(fit[2].0 > fit[1].0 && fit[1].0 > fit[0].0);
        assert_eq!(fit.iter().map(|f| f.1).collect::<Vec<_>>(), [4, 8, 5]);
    }

    #[test]
    fn tables_and_task_lists() {
        let b = parse("| Field | Old | New |\n|:--|:-:|--:|\n| `theme` | string | enum |\n| fonts | – | list |\n\n- [x] Read the old file\n- [ ] Write the new one");
        let Block::Table { align, head, rows } = &b[0] else {
            panic!("{:?}", b[0])
        };
        assert_eq!(
            align,
            &vec![Alignment::Left, Alignment::Center, Alignment::Right]
        );
        assert_eq!(head.len(), 3);
        assert_eq!(head[0][0].text, "Field");
        assert_eq!(rows.len(), 2);
        assert!(rows[0][0][0].code && rows[0][0][0].text == "theme");
        assert_eq!(rows[1][2][0].text, "list");
        assert!(matches!(
            &b[1],
            Block::Item {
                task: Some(true),
                ..
            }
        ));
        assert!(matches!(
            &b[2],
            Block::Item {
                task: Some(false),
                ..
            }
        ));
    }

    #[test]
    fn ascii_drawings_without_a_fence_keep_their_columns() {
        let art = "+--------+      +---------+\n| Client | ---> | Server  |\n+--------+      +---------+\n     |               |\n     v               v";
        let b = parse(&format!("Here:\n\n{art}\n\nDone."));
        assert_eq!(
            b[1],
            Block::Code {
                lang: "text".into(),
                code: art.into()
            }
        );
        // Box drawing too, and a fenced drawing is left alone.
        let boxed = "┌──────┐\n│ KodAct │\n└──┬───┘\n   ▼";
        assert!(matches!(&parse(boxed)[0], Block::Code { lang, .. } if lang == "text"));
        let fenced = format!("```\n{art}\n```");
        assert_eq!(fence_ascii_art(&fenced), fenced);
        // Prose, lists with Unicode arrows, and tables are not drawings.
        for md in [
            "Run it, then --> check the log.\nIt should pass.",
            "- one --> two\n- three",
            "- Go to **myaccount.google.com → Security → Your devices** and sign out.\n- Check **Security → Recent activity** for anything unfamiliar.",
            "| a   | b |\n|---|---|\n| 1 --> 2 | 3 |",
        ] {
            assert_eq!(fence_ascii_art(md), md);
        }
    }

    #[test]
    fn indented_lists_and_arrow_bullets_render_as_items_not_code_blocks() {
        let md = "Since they've now been pasted, treat them as compromised:\n\n    - Go to **myaccount.google.com → Security → Your devices** and sign out of all sessions (this invalidates the `SID` family).\n    - Change the account password, which revokes the rest.\n    - Check **Security → Recent activity** for anything you don't recognise.\n\nWhat I can help with instead:\n\n  - **You're building an in-product assistant** → I can show you the supported path (`grpc-web`).\n  - **You're debugging a client** → tell me the error and I'll trace it.";
        let blocks = parse(md);
        assert!(
            !blocks.iter().any(|b| matches!(b, Block::Code { .. })),
            "expected native Markdown items, got: {blocks:?}"
        );
        let items: Vec<&Vec<Span>> = blocks
            .iter()
            .filter_map(|b| match b {
                Block::Item { spans, .. } => Some(spans),
                _ => None,
            })
            .collect();
        assert_eq!(items.len(), 5);
        assert!(items[0]
            .iter()
            .any(|s| s.bold && s.text.contains("myaccount.google.com → Security")));
        assert!(items[0].iter().any(|s| s.code && s.text == "SID"));
        assert!(items[3]
            .iter()
            .any(|s| s.code && s.text == "grpc-web"));

        // A real 4-space indented code block stays a code block.
        let code_md = "Example:\n\n    fn main() {\n        println!(\"hi\");\n    }";
        let code_blocks = parse(code_md);
        assert!(matches!(&code_blocks[1], Block::Code { code, .. } if code.contains("fn main()")));
    }

    #[test]
    fn wrapped_inline_code_never_emits_phantom_box_on_previous_line() {
        // Simulate GPUI's `WrappedLineLayout::position_for_index` when
        // `x-sec-ch-ua` wraps right before `x`: `p0` for `x` is at `(845, 100)`
        // on the previous line, while `p1` is at `(328, 124)` on the new line.
        let origin_x = 320.0;
        let glyphs = vec![
            ('x', (845.0, 100.0), (328.0, 124.0)),
            ('-', (328.0, 124.0), (336.0, 124.0)),
            ('s', (336.0, 124.0), (344.0, 124.0)),
        ];
        assert_eq!(glyph_rows(origin_x, 4., &glyphs), vec![(320.0, 124.0, 344.0)]);

        // Mid-span wrap after `a-` (`a-` on y=100, `b` wrapping to y=124), plus
        // trailing space before wrap ignored.
        let mid_wrap = vec![
            ('a', (820.0, 100.0), (828.0, 100.0)),
            ('-', (828.0, 100.0), (836.0, 100.0)),
            (' ', (836.0, 100.0), (842.0, 100.0)),
            ('b', (842.0, 100.0), (328.0, 124.0)),
            ('c', (328.0, 124.0), (336.0, 124.0)),
        ];
        assert_eq!(
            glyph_rows(origin_x, 4., &mid_wrap),
            vec![(820.0, 100.0, 836.0), (320.0, 124.0, 336.0)]
        );
    }

    #[test]
    fn a_sliver_left_at_a_rows_end_is_not_a_chip() {
        // `KODACT_NUDGES` wrapping whole after "or ": the layout leaves its
        // first glyph's edge as a 0.4px sliver at the end of the first row.
        let origin_x = 320.0;
        let glyphs = vec![
            ('K', (860.0, 100.0), (860.4, 100.0)),
            ('O', (860.4, 100.0), (338.0, 124.0)),
            ('D', (338.0, 124.0), (348.0, 124.0)),
        ];
        assert_eq!(glyph_rows(origin_x, 4., &glyphs), vec![(320.0, 124.0, 348.0)]);
        // A one-character span on one row is kept, however narrow.
        let dot = vec![('.', (400.0, 100.0), (403.0, 100.0))];
        assert_eq!(glyph_rows(origin_x, 4., &dot), vec![(400.0, 100.0, 403.0)]);
    }

    #[test]
    fn an_unclosed_fence_while_streaming_is_still_code() {
        let b = parse("Here:\n\n```sh\ncargo te");
        assert_eq!(
            b.last(),
            Some(&Block::Code {
                lang: "sh".into(),
                code: "cargo te".into()
            })
        );
    }

    #[test]
    fn links_keep_their_address() {
        let b = parse("See [the docs](https://example.com/docs), <https://a.test/x> and http://127.0.0.1:8765/p.html.");
        let Block::Para(p) = &b[0] else {
            panic!("{:?}", b[0])
        };
        let links: Vec<(&str, &str)> = p
            .iter()
            .filter_map(|s| s.link.as_deref().map(|l| (s.text.as_str(), l)))
            .collect();
        assert_eq!(
            links,
            [
                ("the docs", "https://example.com/docs"),
                ("https://a.test/x", "https://a.test/x"),
                (
                    "http://127.0.0.1:8765/p.html",
                    "http://127.0.0.1:8765/p.html"
                ),
            ]
        );
        // The full stop after the bare address stays text.
        assert_eq!(
            p.last().map(|s| (s.text.as_str(), s.link.is_none())),
            Some((".", true))
        );
        // Inside code, an address is not a link.
        let b = parse("`curl https://x.test`");
        let Block::Para(p) = &b[0] else { panic!() };
        assert!(p.iter().all(|s| s.link.is_none()));
    }

    #[test]
    fn bare_addresses_are_cut_cleanly() {
        let urls = |t: &str| {
            split_urls(t)
                .into_iter()
                .filter_map(|(_, u)| u)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            urls("(see https://en.wikipedia.org/wiki/Rust_(language))"),
            ["https://en.wikipedia.org/wiki/Rust_(language)"]
        );
        assert_eq!(
            urls("at https://a.test/b, then http://c.test!"),
            ["https://a.test/b", "http://c.test"]
        );
        assert_eq!(
            urls("xhttps://no.test and http:// alone"),
            Vec::<String>::new()
        );
        // Every piece put back together is the text.
        let t = "a https://a.test/b. c http:// d";
        assert_eq!(split_urls(t).iter().map(|(p, _)| *p).collect::<String>(), t);
    }

    #[test]
    fn only_web_and_mail_links_open() {
        assert!(openable("https://example.com"));
        assert!(openable("HTTP://x.test"));
        assert!(openable("mailto:a@b.test"));
        assert!(!openable("javascript:alert(1)"));
        assert!(!openable("file:///etc/passwd"));
        assert!(!openable("docs/readme.md"));
    }

    #[test]
    fn path_links_open_from_the_folder() {
        assert_eq!(file_link("docs/PLAN.md"), Some("docs/PLAN.md".into()));
        assert_eq!(file_link("./src/a.rs#L4"), Some("src/a.rs".into()));
        assert_eq!(
            file_link("notes/my%20plan.md?x=1"),
            Some("notes/my plan.md".into())
        );
        assert_eq!(file_link("C:/work/a.md"), Some("C:/work/a.md".into()));
        assert_eq!(file_link("#usage"), None);
        assert_eq!(file_link("https://x.test/a.md"), None);
        assert_eq!(file_link("mailto:a@b.test"), None);
        assert_eq!(file_link("javascript:alert(1)"), None);
        assert_eq!(file_link("file:///etc/passwd"), None);
        assert_eq!(file_link("//cdn.test/x.js"), None);
    }

    #[test]
    fn links_that_open_nothing_read_as_text() {
        let b = parse("[run](javascript:alert(1)), [top](#usage) and [the plan](docs/PLAN.md).");
        let Block::Para(p) = &b[0] else {
            panic!("{:?}", b[0])
        };
        let links: Vec<(&str, &str)> = p
            .iter()
            .filter_map(|s| s.link.as_deref().map(|l| (s.text.as_str(), l)))
            .collect();
        assert_eq!(links, [("the plan", "docs/PLAN.md")]);
        // A path link opens as a file, not in the browser.
        assert!(matches!(
            targets(p).as_slice(),
            [(_, Target::Path(path))] if path == "docs/PLAN.md"
        ));
    }

    #[test]
    fn one_link_in_two_styles_is_one_stretch() {
        let spans = [
            Span {
                text: "the ".into(),
                link: Some("docs/a.md".into()),
                ..Default::default()
            },
            Span {
                text: "plan".into(),
                bold: true,
                link: Some("docs/a.md".into()),
                ..Default::default()
            },
            Span {
                text: "next".into(),
                link: Some("docs/b.md".into()),
                ..Default::default()
            },
        ];
        assert_eq!(
            targets(&spans),
            vec![
                (0..8, Target::Path("docs/a.md".into())),
                (8..12, Target::Path("docs/b.md".into())),
            ]
        );
    }

    #[test]
    fn fading_stretches_cover_the_text_on_character_boundaries() {
        let t = crate::theme::Theme::light();
        let spans = [
            Span {
                text: "Hello ".into(),
                ..Default::default()
            },
            Span {
                text: "wörld".into(),
                bold: true,
                ..Default::default()
            },
            Span {
                text: ", the newest 🙂 words".into(),
                ..Default::default()
            },
        ];
        let (text, runs) =
            super::run_list(&spans, &t, &t.font_sans, FontWeight::NORMAL, t.colors.text);
        // Characters 3..8 at a half, 15..end at a third.
        let faded = super::fade_ranges(&text, runs, &[(3..8, 0.5), (15..usize::MAX, 0.35)]);
        assert_eq!(faded.iter().map(|r| r.len).sum::<usize>(), text.len());
        let mut at = 0;
        let mut seen = vec![];
        for r in &faded {
            assert!(text.is_char_boundary(at) && text.is_char_boundary(at + r.len));
            seen.push((text[at..at + r.len].to_string(), r.color.a));
            at += r.len;
        }
        let whole = t.colors.text.a;
        assert_eq!(seen[0], ("Hel".into(), whole));
        assert_eq!(seen[1], ("lo ".into(), whole * 0.5));
        // The bold run is cut where the stretch ends, inside "wörld".
        assert_eq!(seen[2], ("wö".into(), whole * 0.5));
        assert_eq!(seen[3], ("rld".into(), whole));
        assert!(seen.last().unwrap().0.ends_with("words"));
        assert!((seen.last().unwrap().1 - whole * 0.35).abs() < 1e-6);
        // With nothing fading, the runs are as they were.
        let (text, runs) =
            super::run_list(&spans, &t, &t.font_sans, FontWeight::NORMAL, t.colors.text);
        let n = runs.len();
        assert_eq!(super::fade_ranges(&text, runs, &[]).len(), n);
    }

    #[test]
    fn fades_follow_the_characters_as_they_are_drawn() {
        let t = crate::theme::Theme::light();
        let fade = |from, to| crate::ui::reveal::Fade { from, to, alpha: 0.5 };
        let para = |s: &str| {
            [Span {
                text: s.into(),
                ..Default::default()
            }]
        };
        // Two paragraphs: the stretch starting in the first runs on into
        // the second, counted in shown characters.
        let ((a, b), shown) = super::with_fades(vec![fade(3, 7)], || {
            let a = super::run_list(&para("Hello"), &t, &t.font_sans, FontWeight::NORMAL, t.colors.text).1;
            let b = super::run_list(&para("there"), &t, &t.font_sans, FontWeight::NORMAL, t.colors.text).1;
            (a, b)
        });
        assert_eq!(shown, 10);
        assert_eq!(a.iter().map(|r| r.len).collect::<Vec<_>>(), vec![3, 2]);
        assert_eq!(b.iter().map(|r| r.len).collect::<Vec<_>>(), vec![2, 3]);
        assert!(b[0].color.a < b[1].color.a);
        // Outside a reveal, nothing fades.
        let c = super::run_list(&para("Hello"), &t, &t.font_sans, FontWeight::NORMAL, t.colors.text).1;
        assert_eq!(c.len(), 1);
    }

}
