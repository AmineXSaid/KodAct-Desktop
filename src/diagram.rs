//! Diagrams KodAct draws itself. The bundled Diagram Design skill
//! (`assets/kodact-plugin/skills/diagram-design`) writes each diagram as a
//! self-contained HTML page around one inline `<svg>`; KodAct takes that SVG
//! out and renders it natively (resvg, through GPUI's image pipeline), sized
//! to the exact device pixels it is shown at, so nothing is scaled twice.

/// Whether a file is a diagram KodAct can draw: an `.svg`, or an `.html`
/// page that holds one.
pub fn is_diagram(name: &str, content: &str) -> bool {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "svg" => content.contains("<svg"),
        "html" | "htm" => extract_svg(content).is_some_and(is_drawing),
        _ => false,
    }
}

/// Whether a page holds an SVG at all: such a page gets a card in the reply
/// (Diagram Design's pages do), drawn natively when it `is_diagram`, else
/// previewed as a page.
pub fn has_svg(name: &str, content: &str) -> bool {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    matches!(ext.as_str(), "html" | "htm") && extract_svg(content).is_some()
}

/// The smallest side, in its own units, an SVG needs to be a drawing and not
/// an icon (a 24×24 glyph, a 16×16 logo) on a page of text.
const DRAWING_MIN: f32 = 120.;

/// Whether a page's first SVG can be drawn natively as the page's drawing:
/// it says its size (a viewBox, else a width and height in px: an SVG sized
/// `100%` or filled in by a script has none, and drawing it gave an empty
/// box), it is bigger than an icon, and it holds something to draw.
fn is_drawing(svg: &str) -> bool {
    let Some((w, h)) = view_size(svg) else {
        return false;
    };
    let body = root_tag(svg).map_or("", |tag| &svg[tag.len()..]);
    w >= DRAWING_MIN && h >= DRAWING_MIN && body.trim_start().starts_with('<') && !body.trim_start().starts_with("</svg")
}

/// `svg` with every font it names set in Anthropic Sans Text: each
/// `font-family` attribute and CSS declaration, whatever face the drawing
/// asked for. KodAct draws in no other face.
pub fn brand_fonts(svg: &str) -> String {
    const FACE: &str = "'Anthropic Sans Text'";
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(at) = rest.find("font-family") {
        let after = &rest[at + "font-family".len()..];
        let lead = after.len() - after.trim_start().len();
        let sep = after[lead..].chars().next();
        out.push_str(&rest[..at + "font-family".len() + lead]);
        let value = &after[lead..];
        match sep {
            // An attribute: font-family="…" (or '…').
            Some('=') => {
                let v = value[1..].trim_start();
                let quote = v.chars().next().filter(|q| *q == '"' || *q == '\'');
                match quote.and_then(|q| v[1..].find(q).map(|end| (q, end))) {
                    Some((q, end)) => {
                        let face = if q == '"' {
                            FACE.to_string()
                        } else {
                            FACE.replace('\'', "\"")
                        };
                        out.push_str(&format!("={q}{face}{q}"));
                        rest = &v[1 + end + 1..];
                    }
                    None => {
                        out.push('=');
                        rest = &value[1..];
                    }
                }
            }
            // A declaration: font-family: …; up to `;`, `}` or the attribute's quote.
            Some(':') => {
                let body = &value[1..];
                let end = body.find([';', '}', '"', '<']).unwrap_or(body.len());
                out.push_str(": ");
                out.push_str(FACE);
                rest = &body[end..];
            }
            _ => rest = value,
        }
    }
    out.push_str(rest);
    out
}

/// The first top-level `<svg>…</svg>` in `content`, nested ones included.
pub fn extract_svg(content: &str) -> Option<&str> {
    let start = content.find("<svg")?;
    let mut depth = 0usize;
    let mut i = start;
    while i < content.len() {
        let rest = &content[i..];
        if rest.starts_with("<svg")
            && rest[4..].starts_with(|c: char| c.is_whitespace() || c == '>')
        {
            depth += 1;
            i += 4;
        } else if rest.starts_with("</svg>") {
            depth -= 1;
            i += 6;
            if depth == 0 {
                return Some(&content[start..i]);
            }
        } else {
            i += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
    None
}

/// The drawing a file holds, ready to draw on its own. A bare SVG is itself.
/// A page's SVG takes the page's CSS along: class-styled shapes keep their
/// fills (without it every one falls back to black, the skill's
/// `references/export.md` step 4), `var()`s are resolved (resvg reads
/// none), and the page's background goes behind the drawing, which the page
/// shows on white even when the SVG paints no paper of its own.
pub fn drawable(content: &str) -> Option<std::borrow::Cow<'_, str>> {
    let svg = extract_svg(content)?;
    let at = svg.as_ptr() as usize - content.as_ptr() as usize;
    let page = format!("{}{}", &content[..at], &content[at + svg.len()..]);
    if page.trim().is_empty() {
        return Some(svg.into());
    }
    let sheet = Sheet::read(&page);
    let mut out = String::with_capacity(svg.len() + sheet.rules.len() + 256);
    let tag = root_tag(svg)?;
    out.push_str(tag);
    let mut css = String::new();
    if !sheet.inherited.is_empty() {
        css.push_str(&format!("svg{{{}}}\n", sheet.inherited.join(";")));
    }
    css.push_str(&sheet.rules);
    if !css.trim().is_empty() && !css.contains("]]>") {
        out.push_str(&format!("<style><![CDATA[\n{css}]]></style>"));
    }
    // A drawing in the KodAct skin paints its own paper; any other sits on
    // the page's background, as in a browser.
    let bg = sheet.background.clone().unwrap_or_else(|| "#ffffff".into());
    if !svg.to_ascii_lowercase().contains("#f9f7f5") && is_paint(&bg) {
        let (x, y) = attr(tag, "viewBox")
            .map(|vb| {
                let n: Vec<f32> = vb
                    .split(|c: char| c.is_whitespace() || c == ',')
                    .filter_map(|s| s.parse().ok())
                    .collect();
                (
                    n.first().copied().unwrap_or(0.),
                    n.get(1).copied().unwrap_or(0.),
                )
            })
            .unwrap_or((0., 0.));
        if let Some((w, h)) = view_size(svg) {
            out.push_str(&format!(
                r#"<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{bg}"/>"#
            ));
        }
    }
    out.push_str(&svg[tag.len()..]);
    Some(sheet.resolve(&out).into())
}

/// Whether a CSS background value is a plain colour an SVG fill can take.
fn is_paint(v: &str) -> bool {
    let v = v.trim().to_ascii_lowercase();
    !v.is_empty()
        && !matches!(
            v.as_str(),
            "none" | "transparent" | "inherit" | "initial" | "unset"
        )
        && !v.contains(['"', '<', '>'])
        && (v.starts_with('#')
            || v.starts_with("rgb")
            || v.starts_with("hsl")
            || v.chars().all(|c| c.is_ascii_alphabetic()))
}

/// What a page's stylesheets say about the drawing inside it.
#[derive(Default)]
struct Sheet {
    /// Custom properties from `:root`, `html` and `body`.
    vars: Vec<(String, String)>,
    /// `color` and `font-family` the page sets on `html`/`body`, which SVG
    /// content inherits.
    inherited: Vec<String>,
    /// The page's background colour, if it sets one.
    background: Option<String>,
    /// Every other rule, as written (minus comments and at-rules).
    rules: String,
}

impl Sheet {
    fn read(page: &str) -> Self {
        let mut css = String::new();
        let lower = page.to_ascii_lowercase();
        let mut from = 0;
        while let Some(open) = lower[from..].find("<style").map(|i| from + i) {
            let Some(body) = lower[open..].find('>').map(|i| open + i + 1) else {
                break;
            };
            let end = lower[body..]
                .find("</style")
                .map_or(page.len(), |i| body + i);
            css.push_str(&page[body..end]);
            css.push('\n');
            from = end;
        }
        let css = strip_comments(&css);
        let mut s = Sheet::default();
        let mut rest = css.as_str();
        while let Some(brace) = rest.find(['{', ';', '}']) {
            let head = rest[..brace].trim();
            if rest.as_bytes()[brace] != b'{' {
                // A statement at-rule (`@import …;`) or a stray `}`.
                rest = &rest[brace + 1..];
                continue;
            }
            let Some(close) = block_end(&rest[brace..]).map(|i| brace + i) else {
                break;
            };
            let body = &rest[brace + 1..close];
            rest = &rest[close + 1..];
            // `@media`, `@font-face`, `@keyframes`: a dark scheme or a
            // print layout is not the drawing as the page first shows it.
            if head.starts_with('@') {
                continue;
            }
            let selectors: Vec<&str> = head
                .split(',')
                .map(str::trim)
                .filter(|sel| !sel.is_empty() && !sel.contains("::"))
                .collect();
            let page_level =
                |sel: &str| matches!(sel.to_ascii_lowercase().as_str(), ":root" | "html" | "body");
            if selectors.iter().any(|sel| page_level(sel)) {
                for decl in body.split(';') {
                    let Some((k, v)) = decl.split_once(':') else {
                        continue;
                    };
                    let (k, v) = (k.trim(), v.trim());
                    match k.to_ascii_lowercase().as_str() {
                        k if k.starts_with("--") => s.vars.push((k.to_string(), v.to_string())),
                        "color" | "font-family" => s.inherited.push(format!("{k}:{v}")),
                        "background-color" => s.background = Some(v.to_string()),
                        "background" => {
                            s.background = v.split_whitespace().next().map(str::to_string)
                        }
                        _ => {}
                    }
                }
            }
            let kept: Vec<&str> = selectors
                .into_iter()
                .filter(|sel| !page_level(sel))
                .collect();
            if !kept.is_empty() {
                s.rules
                    .push_str(&format!("{}{{{}}}\n", kept.join(","), body.trim()));
            }
        }
        // A background named by a variable.
        s.background = s.background.take().map(|b| s.resolve(&b));
        s.inherited = s.inherited.iter().map(|d| s.resolve(d)).collect();
        s
    }

    /// `text` with every `var(--name[, fallback])` replaced by its value.
    fn resolve(&self, text: &str) -> String {
        let mut text = text.to_string();
        // Variables naming variables: a few rounds, never forever.
        for _ in 0..8 {
            let Some(at) = text.find("var(") else { break };
            let inner = at + 4;
            let Some(end) = block_end_paren(&text[inner..]).map(|i| inner + i) else {
                break;
            };
            let call = &text[inner..end];
            let (name, fallback) = match top_level_comma(call) {
                Some(c) => (call[..c].trim(), Some(call[c + 1..].trim())),
                None => (call.trim(), None),
            };
            let value = self
                .vars
                .iter()
                .rev()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.as_str())
                .or(fallback)
                .unwrap_or("initial")
                .to_string();
            text.replace_range(at..=end, &value);
        }
        text
    }
}

fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(at) = rest.find("/*") {
        out.push_str(&rest[..at]);
        rest = rest[at + 2..]
            .find("*/")
            .map_or("", |e| &rest[at + 2 + e + 2..]);
    }
    out.push_str(rest);
    out
}

/// The index of the `}` closing the block `s` opens with `{`.
fn block_end(s: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (i, c) in s.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// The index of the `)` closing a call whose arguments `s` starts with.
fn block_end_paren(s: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => return Some(i),
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

fn top_level_comma(s: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => return Some(i),
            _ => {}
        }
    }
    None
}

/// The root tag of an SVG: `<svg …>`.
fn root_tag(svg: &str) -> Option<&str> {
    svg.find('>').map(|end| &svg[..=end])
}

/// Where attribute `name` sits in `tag`: the whole `name="value"` span and
/// (with the whitespace before it) and the value's. Either quote, after any whitespace (a tag split over lines
/// puts a newline before it).
fn attr_span(tag: &str, name: &str) -> Option<(std::ops::Range<usize>, std::ops::Range<usize>)> {
    let key = format!("{name}=");
    let mut from = 0;
    while let Some(i) = tag[from..].find(&key) {
        let at = from + i;
        from = at + key.len();
        if !tag[..at].ends_with(|c: char| c.is_whitespace()) {
            continue;
        }
        let quote = tag[from..].chars().next().filter(|q| *q == '"' || *q == '\'')?;
        let start = from + 1;
        let end = start + tag[start..].find(quote)?;
        // The whole span takes the whitespace before it, so removing it
        // leaves the tag as it would be written without it.
        let lead = tag[..at].trim_end().len();
        return Some((lead..end + 1, start..end));
    }
    None
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    attr_span(tag, name).map(|(_, v)| &tag[v])
}

/// The drawing's own size, from its viewBox (else its width and height).
pub fn view_size(svg: &str) -> Option<(f32, f32)> {
    let tag = root_tag(svg)?;
    if let Some(vb) = attr(tag, "viewBox") {
        let n: Vec<f32> = vb
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse().ok())
            .collect();
        if n.len() == 4 && n[2] > 0. && n[3] > 0. {
            return Some((n[2], n[3]));
        }
    }
    let num = |s: &str| {
        s.trim_end_matches("px")
            .parse::<f32>()
            .ok()
            .filter(|v| *v > 0.)
    };
    Some((num(attr(tag, "width")?)?, num(attr(tag, "height")?)?))
}

/// The SVG with its root sized to `width` pixels (height from its aspect).
pub fn sized(svg: &str, width: u32) -> Option<String> {
    let (w, h) = view_size(svg)?;
    let tag = root_tag(svg)?;
    let mut new_tag = tag.to_string();
    for name in ["width", "height"] {
        if let Some((whole, _)) = attr_span(&new_tag, name) {
            new_tag.replace_range(whole, "");
        }
    }
    let height = (width as f32 * h / w).round().max(1.) as u32;
    new_tag = new_tag.replacen(
        "<svg",
        &format!("<svg width=\"{width}\" height=\"{height}\""),
        1,
    );
    Some(format!("{new_tag}{}", &svg[tag.len()..]))
}

fn inner_text<'a>(content: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let at = content.find(open)?;
    let body = &content[at..];
    let start = body.find('>')? + 1;
    let end = body.find(close)?;
    (start <= end)
        .then(|| body[start..end].trim())
        .filter(|s| !s.is_empty())
}

/// What the diagram is called: the page's `<h1>`, else the SVG's `<title>`.
pub fn title(content: &str) -> Option<String> {
    inner_text(content, "<h1", "</h1>")
        .or_else(|| inner_text(extract_svg(content)?, "<title", "</title>"))
        .map(unescape)
}

/// Its one-sentence description, from the SVG's `<desc>`.
pub fn description(content: &str) -> Option<String> {
    inner_text(extract_svg(content)?, "<desc", "</desc>").map(unescape)
}

fn unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_font_a_drawing_names_becomes_anthropic_sans() {
        let svg = r#"<svg><style>text { font-family: 'Geist', sans-serif; fill: red } .m{font-family:JetBrains Mono}</style><text font-family="Hanken Grotesk, Arial" x="1">a</text><text style="font-family: Inter; font-size: 9px">b</text><text font-family='Lilex'>c</text></svg>"#;
        let out = super::brand_fonts(svg);
        for gone in [
            "Geist",
            "sans-serif",
            "JetBrains",
            "Hanken",
            "Arial",
            "Inter",
            "Lilex",
        ] {
            assert!(!out.contains(gone), "{gone} in {out}");
        }
        assert_eq!(out.matches("Anthropic Sans Text").count(), 5, "{out}");
        assert!(
            out.contains("fill: red") && out.contains("font-size: 9px") && out.contains(r#"x="1""#)
        );
        assert_eq!(super::brand_fonts("<svg/>"), "<svg/>");
    }

    use super::*;

    /// The CAN bus page a chat drew: shapes styled from the page `<style>`
    /// through `var()`s, no paper of its own. Drawn bare, every box was black.
    #[test]
    fn a_page_styled_drawing_keeps_its_css_and_background() {
        let page = r#"<!doctype html><html><head><style>
            /* tokens */ :root { --paper: #ffffff; --ink: #222; --line: var(--ink); }
            body { background: var(--paper); color: var(--ink); font-family: Inter, sans-serif; }
            .node rect { fill: var(--paper); stroke: var(--line); }
            .bus { stroke: var(--accent, #c33); }
            @media (prefers-color-scheme: dark) { .node rect { fill: #000; } }
            h1::after { content: "x"; }
        </style></head><body><h1>CAN</h1>
        <svg viewBox="10 20 400 200" xmlns="http://www.w3.org/2000/svg"><g class="node"><rect width="80" height="40"/></g><line class="bus" x2="9"/></svg></body></html>"#;
        let d = drawable(page).unwrap();
        assert!(d.starts_with("<svg viewBox=\"10 20 400 200\""), "{d}");
        assert!(
            d.contains(".node rect{fill: #ffffff; stroke: #222;}"),
            "{d}"
        );
        assert!(d.contains(".bus{stroke: #c33;}"), "{d}");
        assert!(
            d.contains("svg{color:#222;font-family:Inter, sans-serif}"),
            "{d}"
        );
        assert!(
            d.contains(r##"<rect x="10" y="20" width="400" height="200" fill="#ffffff"/>"##),
            "{d}"
        );
        assert!(
            !d.contains("var(")
                && !d.contains("#000")
                && !d.contains("tokens")
                && !d.contains("::after"),
            "{d}"
        );
        assert_eq!(view_size(&d), Some((400., 200.)));
    }

    #[test]
    fn a_bare_svg_and_a_skinned_page_draw_as_they_are() {
        let svg = r#"<svg viewBox="0 0 4 4"><rect/></svg>"#;
        assert!(matches!(drawable(svg), Some(std::borrow::Cow::Borrowed(s)) if s == svg));
        // The skin paints its own paper; none is added under it.
        let d = drawable(PAGE).unwrap();
        assert_eq!(d.matches("<rect").count(), 1, "{d}");
    }

    const PAGE: &str = r##"<!DOCTYPE html><html><body><p class="eyebrow">Architecture · Diagram Design</p><h1>How a chat reaches a model</h1>
<div class="diagram-container"><svg viewBox="0 0 960 600" xmlns="http://www.w3.org/2000/svg" role="img"><title id="t">Chat path</title><desc id="d">From KodAct to an endpoint &amp; back.</desc>
<g><svg x="4" y="4" width="16" height="16" viewBox="0 0 24 24"><path d="M0 0"/></svg></g><rect width="100%" height="100%" fill="#f9f7f5"/></svg></div></body></html>"##;

    #[test]
    fn finds_the_whole_drawing_with_nested_icons() {
        let svg = extract_svg(PAGE).unwrap();
        assert!(svg.starts_with("<svg viewBox=\"0 0 960 600\""));
        assert!(svg.ends_with(r##"fill="#f9f7f5"/></svg>"##), "{svg}");
        assert!(is_diagram("arch.html", PAGE));
        assert!(!is_diagram("notes.md", PAGE));
        assert!(!is_diagram(
            "page.html",
            "<html><body>no drawing</body></html>"
        ));
        assert!(extract_svg("<svg viewBox='0 0 1 1'>unclosed").is_none());
    }

    #[test]
    fn only_a_drawing_draws_natively_not_any_page_with_an_svg() {
        // An article with an icon in its header: a page, not a diagram (drawing
        // that icon alone was the empty box in the side panel).
        let icon = r#"<html><body><h1>Build down the V, verify up the V</h1><svg viewBox="0 0 24 24"><path d="M0 0h24"/></svg><p>Long text…</p></body></html>"#;
        assert!(!is_diagram("v-model.html", icon));
        assert!(has_svg("v-model.html", icon));
        // A chart a script fills in, or one sized 100%: no size to draw at.
        let scripted = r#"<html><body><svg id="chart" width="100%"></svg><script>draw()</script></body></html>"#;
        assert!(!is_diagram("can.html", scripted));
        let empty = r#"<html><body><svg viewBox="0 0 800 400"></svg></body></html>"#;
        assert!(!is_diagram("can.html", empty));
        // Single quotes and an attribute on its own line still say the size.
        let quoted = "<html><body><svg\n  viewBox='0 0 800 400'><rect width='9' height='9'/></svg></body></html>";
        assert!(is_diagram("can.html", quoted));
        assert_eq!(view_size(extract_svg(quoted).unwrap()), Some((800., 400.)));
        let out = sized(extract_svg(r#"<svg width='800' height='400'><rect/></svg>"#).unwrap(), 400).unwrap();
        assert!(out.starts_with(r#"<svg width="400" height="200"><rect/>"#), "{out}");
        // A page that is not HTML has no say.
        assert!(!has_svg("a.md", icon));
    }

    #[test]
    fn the_bundled_diagram_templates_are_still_drawings() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets/kodact-plugin/skills/diagram-design/assets");
        for name in ["template.html", "template-dark.html"] {
            let page = std::fs::read_to_string(dir.join(name)).unwrap();
            assert!(is_diagram(name, &page), "{name}");
        }
    }

    #[test]
    fn sizes_to_exact_pixels_keeping_the_aspect() {
        let svg = extract_svg(PAGE).unwrap();
        assert_eq!(view_size(svg), Some((960., 600.)));
        let out = sized(svg, 1360).unwrap();
        assert!(
            out.starts_with("<svg width=\"1360\" height=\"850\" viewBox=\"0 0 960 600\""),
            "{}",
            &out[..80]
        );
        // Only the root is resized; the nested icon keeps its 16px.
        assert!(out.contains(r#"<svg x="4" y="4" width="16" height="16""#));
        let sized_twice = sized(&out, 480).unwrap();
        assert!(
            sized_twice.starts_with("<svg width=\"480\" height=\"300\" viewBox"),
            "{}",
            &sized_twice[..60]
        );
        assert_eq!(
            view_size(r#"<svg width="200px" height="100px">"#),
            Some((200., 100.))
        );
    }

    #[test]
    fn the_bundled_skill_wears_the_forge_skin() {
        let root = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/kodact-plugin/skills/diagram-design"
        );
        let guide = std::fs::read_to_string(format!("{root}/references/style-guide.md")).unwrap();
        assert!(guide.starts_with("<!-- diagram-design-profile\nname: KodAct\nslug: forge"));
        for template in [
            "template.html",
            "template-full.html",
            "template-motion.html",
            "template-dark.html",
        ] {
            let t = std::fs::read_to_string(format!("{root}/assets/{template}")).unwrap();
            assert!(t.contains("'Anthropic Sans Text'"), "{template}");
            for old in [
                "Geist",
                "Instrument",
                "Hanken",
                "JetBrains",
                "googleapis",
                "#bf4520",
                "#2d3142",
                "#f5f5f5",
            ] {
                assert!(!t.contains(old), "{template} still has {old}");
            }
        }
        // The skin's colours meet the skill's own contrast contract, in both themes.
        use crate::palette_check::contrast;
        let c = |x: u32| -> gpui::Hsla { gpui::rgb(x).into() };
        for (fg, bg, floor) in [
            (0x1c1b19, 0xf9f7f5, 4.5),
            (0x615d59, 0xf9f7f5, 4.5),
            (0x6f6a64, 0xf9f7f5, 4.5),
            (0x005fb3, 0xf9f7f5, 4.5),
            (0x6a4fb4, 0xf9f7f5, 4.5),
            (0xf6f5f4, 0x1c1b19, 4.5),
            (0xb5b0aa, 0x1c1b19, 4.5),
            (0x9d978f, 0x1c1b19, 4.5),
            (0x4ba1f3, 0x1c1b19, 4.5),
            (0xac93e6, 0x1c1b19, 4.5),
        ] {
            let r = contrast(c(fg), c(bg));
            assert!(r >= floor, "#{fg:06x} on #{bg:06x} is {r:.2}:1");
        }
        let page = include_str!("../assets/docs/forge-chat-path.html");
        assert!(is_diagram("chat-path.html", page));
    }

    #[test]
    fn names_and_describes_it() {
        assert_eq!(title(PAGE).as_deref(), Some("How a chat reaches a model"));
        assert_eq!(
            description(PAGE).as_deref(),
            Some("From KodAct to an endpoint & back.")
        );
        let bare = r#"<svg viewBox="0 0 10 10"><title>Only a title</title></svg>"#;
        assert_eq!(title(bare).as_deref(), Some("Only a title"));
    }
}
