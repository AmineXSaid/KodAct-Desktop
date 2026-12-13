//! What Excel draws over a sheet's own cell styles, which the grid used to
//! leave out: its Tables' styles (a header row in the style's colour, banded
//! rows) and its conditional formats (a rule's fill, bold and font colour,
//! and colour scales). Read from the file's XML by `xlsx_style.rs`, applied
//! by `office.rs` to the cells it read, so the panel's grid looks as the
//! workbook does in Excel.
//!
//! Rules KodAct can't evaluate (a formula beyond `cell op value`, data bars,
//! icon sets, top-10) are skipped: the cell keeps its own look.

use std::collections::HashMap;

use quick_xml::events::Event;
use quick_xml::Reader;

use crate::office::CellText;
use crate::xlsx_style::{attr, cell_ref, rgb};

/// A rectangle of cells, from 0: top-left and bottom-right, inclusive.
pub type Area = ((usize, usize), (usize, usize));

/// An Excel Table on a sheet, and the parts of its style it shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub area: Area,
    pub header: bool,
    pub totals: bool,
    pub stripes: bool,
    /// `TableStyleMedium2` and the like.
    pub style: Option<String>,
}

/// A differential format (`<dxf>`): what a matching rule changes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dxf {
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub color: Option<u32>,
    pub fill: Option<u32>,
}

/// One side of a comparison.
#[derive(Clone, Debug, PartialEq)]
pub enum Operand {
    Number(f64),
    Text(String),
    /// A cell: row and column, each absolute (`$`) or relative to the
    /// rule's first cell.
    Cell { row: usize, col: usize, abs_row: bool, abs_col: bool },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Eq,
    Ne,
    Gt,
    Lt,
    Ge,
    Le,
    Between,
    NotBetween,
}

/// A colour scale's stop: where it sits and its colour.
#[derive(Clone, Debug, PartialEq)]
pub enum Stop {
    Min,
    Max,
    Number(f64),
    Percent(f64),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Test {
    /// `$F2="Fail"`: a comparison the rule's formula makes.
    Expr { left: Operand, op: Op, right: Operand },
    /// `cellIs`: the cell itself against one value (or two, for between).
    CellIs { op: Op, a: Operand, b: Option<Operand> },
    /// A 2- or 3-colour scale over the range's numbers.
    Scale(Vec<(Stop, u32)>),
}

/// A conditional format on a sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub areas: Vec<Area>,
    pub test: Test,
    pub dxf: Option<Dxf>,
    pub priority: i64,
    pub stop: bool,
}

// ---------- reading ----------

/// `A1:C5 E2` as areas.
pub fn areas(sqref: &str) -> Vec<Area> {
    sqref
        .split_whitespace()
        .filter_map(|part| {
            let (a, b) = part.split_once(':').unwrap_or((part, part));
            let a = cell_ref(&a.replace('$', ""))?;
            let b = cell_ref(&b.replace('$', ""))?;
            Some(((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1))))
        })
        .collect()
}

/// A table part (`xl/tables/table1.xml`).
pub fn table(xml: &str) -> Option<Table> {
    let mut reader = Reader::from_str(xml);
    let mut out: Option<Table> = None;
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => match e.local_name().as_ref() {
                b"table" => {
                    let area = *areas(&attr(&e, b"ref")?).first()?;
                    out = Some(Table {
                        area,
                        header: attr(&e, b"headerRowCount").is_none_or(|v| v != "0"),
                        totals: attr(&e, b"totalsRowCount").is_some_and(|v| v != "0"),
                        stripes: false,
                        style: None,
                    });
                }
                b"tableStyleInfo" => {
                    if let Some(t) = out.as_mut() {
                        t.style = attr(&e, b"name");
                        t.stripes = attr(&e, b"showRowStripes").is_some_and(|v| v == "1" || v == "true");
                    }
                }
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

/// The workbook's differential formats (`<dxfs>` in styles.xml), in order.
pub fn dxfs(styles_xml: &str) -> Vec<Dxf> {
    let mut reader = Reader::from_str(styles_xml);
    let mut out: Vec<Dxf> = vec![];
    let (mut in_dxfs, mut in_font, mut in_fill) = (false, false, false);
    loop {
        let ev = reader.read_event();
        match &ev {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let empty = matches!(ev, Ok(Event::Empty(_)));
                match e.local_name().as_ref() {
                    b"dxfs" => in_dxfs = !empty,
                    b"dxf" if in_dxfs => out.push(Dxf::default()),
                    b"font" if in_dxfs => in_font = !empty,
                    b"fill" if in_dxfs => in_fill = !empty,
                    b"b" if in_font => {
                        if let Some(d) = out.last_mut() {
                            d.bold = Some(attr(e, b"val").is_none_or(|v| v != "0" && v != "false"));
                        }
                    }
                    b"i" if in_font => {
                        if let Some(d) = out.last_mut() {
                            d.italic = Some(attr(e, b"val").is_none_or(|v| v != "0" && v != "false"));
                        }
                    }
                    b"color" if in_font => {
                        if let Some(d) = out.last_mut() {
                            d.color = rgb(e).or(d.color);
                        }
                    }
                    // A rule's fill is its background colour; some writers
                    // give only the foreground.
                    b"bgColor" if in_fill => {
                        if let Some(d) = out.last_mut() {
                            d.fill = rgb(e).or(d.fill);
                        }
                    }
                    b"fgColor" if in_fill => {
                        if let Some(d) = out.last_mut() {
                            d.fill = d.fill.or(rgb(e));
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                b"dxfs" => in_dxfs = false,
                b"font" => in_font = false,
                b"fill" => in_fill = false,
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

fn op(name: &str) -> Option<Op> {
    Some(match name {
        "equal" => Op::Eq,
        "notEqual" => Op::Ne,
        "greaterThan" => Op::Gt,
        "lessThan" => Op::Lt,
        "greaterThanOrEqual" => Op::Ge,
        "lessThanOrEqual" => Op::Le,
        "between" => Op::Between,
        "notBetween" => Op::NotBetween,
        _ => return None,
    })
}

/// One operand of a formula: `"Fail"`, `0.5`, `TRUE`, `$F2`, `B$3`.
pub fn operand(text: &str) -> Option<Operand> {
    let s = text.trim();
    if let Some(inner) = s.strip_prefix('"').and_then(|r| r.strip_suffix('"')) {
        return Some(Operand::Text(inner.replace("\"\"", "\"")));
    }
    if let Ok(n) = s.parse::<f64>() {
        return Some(Operand::Number(n));
    }
    match s.to_ascii_uppercase().as_str() {
        "TRUE" => return Some(Operand::Text("TRUE".into())),
        "FALSE" => return Some(Operand::Text("FALSE".into())),
        _ => {}
    }
    // A cell: [$]letters[$]digits, nothing else.
    let abs_col = s.starts_with('$');
    let rest = s.trim_start_matches('$');
    let letters: String = rest.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    let after = &rest[letters.len()..];
    let abs_row = after.starts_with('$');
    let digits = after.trim_start_matches('$');
    if letters.is_empty() || digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let (row, col) = cell_ref(&format!("{letters}{digits}"))?;
    Some(Operand::Cell { row, col, abs_row, abs_col })
}

/// `left op right`, the one shape of formula rule the grid evaluates.
pub fn comparison(formula: &str) -> Option<(Operand, Op, Operand)> {
    let f = formula.trim().trim_start_matches('=');
    // The operator outside quotes, the two-character ones first.
    let mut quoted = false;
    let chars: Vec<(usize, char)> = f.char_indices().collect();
    for (k, &(i, ch)) in chars.iter().enumerate() {
        if ch == '"' {
            quoted = !quoted;
            continue;
        }
        if quoted {
            continue;
        }
        let next = chars.get(k + 1).map(|&(_, c)| c);
        let (o, len) = match (ch, next) {
            ('<', Some('>')) => (Op::Ne, 2),
            ('>', Some('=')) => (Op::Ge, 2),
            ('<', Some('=')) => (Op::Le, 2),
            ('=', _) => (Op::Eq, 1),
            ('>', _) => (Op::Gt, 1),
            ('<', _) => (Op::Lt, 1),
            _ => continue,
        };
        let left = operand(&f[..i])?;
        let right = operand(&f[i + len..])?;
        return Some((left, o, right));
    }
    None
}

fn stop(e: &quick_xml::events::BytesStart) -> Option<Stop> {
    let val = || attr(e, b"val").and_then(|v| v.parse::<f64>().ok());
    Some(match attr(e, b"type")?.as_str() {
        "min" => Stop::Min,
        "max" => Stop::Max,
        "num" => Stop::Number(val()?),
        "percent" | "percentile" => Stop::Percent(val()?),
        _ => return None,
    })
}

/// A sheet's conditional formats, with their formats from `dxfs`.
pub fn rules(sheet_xml: &str, dxfs: &[Dxf]) -> Vec<Rule> {
    let mut reader = Reader::from_str(sheet_xml);
    let mut out = vec![];
    let mut sq: Vec<Area> = vec![];
    // The rule being read: its type, operator, format, priority, stop, formulas, scale.
    struct Open {
        kind: String,
        op: Option<Op>,
        dxf: Option<Dxf>,
        priority: i64,
        stop: bool,
        formulas: Vec<String>,
        stops: Vec<Stop>,
        colors: Vec<u32>,
    }
    let mut open: Option<Open> = None;
    let mut in_formula = false;
    loop {
        let ev = reader.read_event();
        match &ev {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let empty = matches!(ev, Ok(Event::Empty(_)));
                match e.local_name().as_ref() {
                    b"conditionalFormatting" => sq = areas(&attr(e, b"sqref").unwrap_or_default()),
                    b"cfRule" => {
                        open = Some(Open {
                            kind: attr(e, b"type").unwrap_or_default(),
                            op: attr(e, b"operator").and_then(|o| op(&o)),
                            dxf: attr(e, b"dxfId")
                                .and_then(|i| i.parse::<usize>().ok())
                                .and_then(|i| dxfs.get(i).cloned()),
                            priority: attr(e, b"priority").and_then(|p| p.parse().ok()).unwrap_or(i64::MAX),
                            stop: attr(e, b"stopIfTrue").is_some_and(|v| v == "1" || v == "true"),
                            formulas: vec![],
                            stops: vec![],
                            colors: vec![],
                        });
                        if empty {
                            open = None;
                        }
                    }
                    b"formula" if open.is_some() && !empty => {
                        in_formula = true;
                        if let Some(o) = open.as_mut() {
                            o.formulas.push(String::new());
                        }
                    }
                    b"cfvo" => {
                        if let (Some(o), Some(s)) = (open.as_mut(), stop(e)) {
                            o.stops.push(s);
                        }
                    }
                    b"color" => {
                        if let (Some(o), Some(c)) = (open.as_mut(), rgb(e)) {
                            o.colors.push(c);
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Text(t)) if in_formula => {
                if let Some(f) = open.as_mut().and_then(|o| o.formulas.last_mut()) {
                    f.push_str(&t.decode().unwrap_or_default());
                }
            }
            Ok(Event::GeneralRef(r)) if in_formula => {
                if let Some(f) = open.as_mut().and_then(|o| o.formulas.last_mut()) {
                    f.push_str(&crate::office::entity(&r.decode().unwrap_or_default()));
                }
            }
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                b"formula" => in_formula = false,
                b"cfRule" => {
                    if let Some(o) = open.take() {
                        let test = match o.kind.as_str() {
                            "expression" => o
                                .formulas
                                .first()
                                .and_then(|f| comparison(f))
                                .map(|(left, op, right)| Test::Expr { left, op, right }),
                            "cellIs" => o.op.and_then(|op| {
                                let a = operand(o.formulas.first()?)?;
                                let b = o.formulas.get(1).and_then(|f| operand(f));
                                Some(Test::CellIs { op, a, b })
                            }),
                            "colorScale" if o.stops.len() >= 2 && o.stops.len() == o.colors.len() => {
                                Some(Test::Scale(o.stops.into_iter().zip(o.colors).collect()))
                            }
                            _ => None,
                        };
                        if let Some(test) = test {
                            out.push(Rule {
                                areas: sq.clone(),
                                test,
                                dxf: o.dxf,
                                priority: o.priority,
                                stop: o.stop,
                            });
                        }
                    }
                }
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

// ---------- applying ----------

/// Excel's default theme accents, as its built-in Table styles use them:
/// the workbook's own colours, so drawn as they are (the grid fits every
/// workbook colour to the theme it shows in).
const ACCENTS: [u32; 7] = [0x000000, 0x4472c4, 0xed7d31, 0xa5a5a5, 0xffc000, 0x5b9bd5, 0x70ad47];

/// `c` mixed with white, `share` of it kept (0.2: a pale band).
fn tint(c: u32, share: f32) -> u32 {
    let ch = |shift: u32| {
        let v = ((c >> shift) & 0xff) as f32;
        (v * share + 255. * (1. - share)).round() as u32
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

fn shade(c: u32, share: f32) -> u32 {
    let ch = |shift: u32| (((c >> shift) & 0xff) as f32 * share).round() as u32;
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// What a built-in Table style draws: the header's fill and font colour
/// (`None`: no fill, the header bold in the cell's colour), and the band's
/// fill. Close to Excel's, by family and number; an unknown or custom style
/// reads as Medium 2, Excel's default.
pub fn table_look(style: Option<&str>) -> (Option<(u32, u32)>, u32) {
    let name = style.unwrap_or("TableStyleMedium2");
    let (family, n) = ["Light", "Medium", "Dark"]
        .iter()
        .find_map(|f| {
            let n = name.strip_prefix("TableStyle")?.strip_prefix(f)?.parse::<usize>().ok()?;
            Some((*f, n))
        })
        .unwrap_or(("Medium", 2));
    let accent = ACCENTS[(n.max(1) - 1) % 7];
    match family {
        // Light 1–7 and 15–21: a bold header on white; 8–14 fill it.
        "Light" if (8..=14).contains(&n) => (Some((accent, 0xffffff)), tint(accent, 0.15)),
        "Light" => (None, tint(accent, 0.2)),
        "Dark" => (Some((shade(accent, 0.6), 0xffffff)), tint(accent, 0.45)),
        _ => (Some((accent, 0xffffff)), tint(accent, 0.2)),
    }
}

/// A cell's value for a comparison: its number, or its text.
enum Value<'a> {
    Number(f64),
    Text(&'a str),
}

fn value_at(rows: &[Vec<CellText>], at: (usize, usize)) -> Value<'_> {
    match rows.get(at.0).and_then(|r| r.get(at.1)) {
        Some(c) => match c.value {
            Some(v) => Value::Number(v),
            None => Value::Text(&c.text),
        },
        None => Value::Text(""),
    }
}

/// Compare as Excel does: numbers as numbers, text without regard to case,
/// an empty cell as 0 beside a number.
fn compare(a: &Value, b: &Value) -> Option<std::cmp::Ordering> {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.partial_cmp(y),
        (Value::Text(""), Value::Number(y)) => 0f64.partial_cmp(y),
        (Value::Number(x), Value::Text("")) => x.partial_cmp(&0.),
        (Value::Text(x), Value::Text(y)) => Some(x.to_lowercase().cmp(&y.to_lowercase())),
        // A number and text are never equal; Excel ranks text above numbers.
        (Value::Number(_), Value::Text(_)) => Some(std::cmp::Ordering::Less),
        (Value::Text(_), Value::Number(_)) => Some(std::cmp::Ordering::Greater),
    }
}

fn resolve<'a>(o: &'a Operand, rows: &'a [Vec<CellText>], at: (usize, usize), origin: (usize, usize)) -> Value<'a> {
    match o {
        Operand::Number(n) => Value::Number(*n),
        Operand::Text(t) => Value::Text(t),
        Operand::Cell { row, col, abs_row, abs_col } => {
            let r = if *abs_row { *row } else { (*row + at.0).saturating_sub(origin.0) };
            let c = if *abs_col { *col } else { (*col + at.1).saturating_sub(origin.1) };
            value_at(rows, (r, c))
        }
    }
}

fn holds(op: Op, a: &Value, b: &Value, c: Option<&Value>) -> bool {
    use std::cmp::Ordering::*;
    let ab = compare(a, b);
    match op {
        Op::Eq => ab == Some(Equal),
        Op::Ne => ab != Some(Equal),
        Op::Gt => ab == Some(Greater),
        Op::Lt => ab == Some(Less),
        Op::Ge => matches!(ab, Some(Greater | Equal)),
        Op::Le => matches!(ab, Some(Less | Equal)),
        Op::Between | Op::NotBetween => {
            let Some(c) = c else { return false };
            let (lo, hi) = match compare(b, c) {
                Some(Greater) => (c, b),
                _ => (b, c),
            };
            let inside = matches!(compare(a, lo), Some(Greater | Equal))
                && matches!(compare(a, hi), Some(Less | Equal));
            inside == (op == Op::Between)
        }
    }
}

fn mix(a: u32, b: u32, k: f64) -> u32 {
    let ch = |shift: u32| {
        let (x, y) = (((a >> shift) & 0xff) as f64, ((b >> shift) & 0xff) as f64);
        (x + (y - x) * k.clamp(0., 1.)).round() as u32
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// A colour scale's colour for `v`, given the range's numbers' bounds.
fn scale_color(stops: &[(Stop, u32)], v: f64, lo: f64, hi: f64) -> u32 {
    let at = |s: &Stop| match s {
        Stop::Min => lo,
        Stop::Max => hi,
        Stop::Number(n) => *n,
        Stop::Percent(p) => lo + (hi - lo) * p / 100.,
    };
    let points: Vec<(f64, u32)> = stops.iter().map(|(s, c)| (at(s), *c)).collect();
    if v <= points[0].0 {
        return points[0].1;
    }
    for w in points.windows(2) {
        let ((x0, c0), (x1, c1)) = (w[0], w[1]);
        if v <= x1 {
            let k = if x1 > x0 { (v - x0) / (x1 - x0) } else { 1. };
            return mix(c0, c1, k);
        }
    }
    points[points.len() - 1].1
}

/// Draw a sheet's Tables and conditional formats into its cells' looks.
/// Tables lie under the cells' own fills and colours; a matching rule lies
/// over them, the most important rule (lowest priority number) winning
/// where two set the same thing.
pub fn apply(tables: &[Table], rules: &[Rule], rows: &mut [Vec<CellText>]) {
    for t in tables {
        let (header, band) = table_look(t.style.as_deref());
        let ((r0, c0), (r1, c1)) = t.area;
        let first_data = r0 + usize::from(t.header);
        let last_data = if t.totals { r1.saturating_sub(1) } else { r1 };
        for r in r0..=r1.min(rows.len().saturating_sub(1)) {
            for c in c0..=c1 {
                let Some(cell) = rows.get_mut(r).and_then(|row| row.get_mut(c)) else {
                    continue;
                };
                let look = &mut cell.look;
                if t.header && r == r0 {
                    look.bold = true;
                    if let Some((fill, fg)) = header {
                        look.fill = look.fill.or(Some(fill));
                        look.color = look.color.or(Some(fg));
                    }
                } else if t.totals && r == r1 {
                    look.bold = true;
                } else if t.stripes && r >= first_data && r <= last_data && (r - first_data) % 2 == 0 {
                    look.fill = look.fill.or(Some(band));
                }
            }
        }
    }

    let mut order: Vec<&Rule> = rules.iter().collect();
    order.sort_by_key(|r| r.priority);
    // What a rule already set, cell by cell, so a less important one doesn't
    // overwrite it; and the cells a stop-if-true rule closed.
    let mut set: HashMap<(usize, usize), (bool, bool, bool, bool)> = HashMap::new();
    let mut stopped: std::collections::HashSet<(usize, usize)> = Default::default();
    for rule in order {
        let Some(origin) = rule.areas.first().map(|a| a.0) else { continue };
        let cells: Vec<(usize, usize)> = rule
            .areas
            .iter()
            .flat_map(|&((r0, c0), (r1, c1))| {
                let r1 = r1.min(rows.len().saturating_sub(1));
                (r0..=r1).flat_map(move |r| (c0..=c1).map(move |c| (r, c)))
            })
            .filter(|at| rows.get(at.0).is_some_and(|row| at.1 < row.len()))
            .collect();
        let mut outcome: Vec<((usize, usize), Dxf)> = vec![];
        match &rule.test {
            Test::Scale(stops) => {
                let nums: Vec<f64> = cells.iter().filter_map(|&(r, c)| rows[r][c].value).collect();
                let (lo, hi) = nums
                    .iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
                for &(r, c) in &cells {
                    if let Some(v) = rows[r][c].value {
                        let fill = Some(scale_color(stops, v, lo, hi));
                        outcome.push(((r, c), Dxf { fill, ..Default::default() }));
                    }
                }
            }
            Test::Expr { left, op, right } => {
                let Some(dxf) = &rule.dxf else { continue };
                for &at in &cells {
                    let (a, b) = (resolve(left, rows, at, origin), resolve(right, rows, at, origin));
                    if holds(*op, &a, &b, None) {
                        outcome.push((at, dxf.clone()));
                    }
                }
            }
            Test::CellIs { op, a, b } => {
                let Some(dxf) = &rule.dxf else { continue };
                for &at in &cells {
                    if rows[at.0][at.1].text.is_empty() {
                        continue;
                    }
                    let me = value_at(rows, at);
                    let x = resolve(a, rows, at, origin);
                    let y = b.as_ref().map(|b| resolve(b, rows, at, origin));
                    if holds(*op, &me, &x, y.as_ref()) {
                        outcome.push((at, dxf.clone()));
                    }
                }
            }
        }
        for (at, d) in outcome {
            if stopped.contains(&at) {
                continue;
            }
            let done = set.entry(at).or_default();
            let look = &mut rows[at.0][at.1].look;
            if let (Some(f), false) = (d.fill, done.0) {
                look.fill = Some(f);
                done.0 = true;
            }
            if let (Some(c), false) = (d.color, done.1) {
                look.color = Some(c);
                done.1 = true;
            }
            if let (Some(b), false) = (d.bold, done.2) {
                look.bold = b;
                done.2 = true;
            }
            if let (Some(i), false) = (d.italic, done.3) {
                look.italic = i;
                done.3 = true;
            }
            if rule.stop {
                stopped.insert(at);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(text: &str, value: Option<f64>) -> CellText {
        CellText {
            text: text.into(),
            numeric: value.is_some(),
            value,
            ..Default::default()
        }
    }

    #[test]
    fn formulas_read_as_a_comparison() {
        let (l, o, r) = comparison("$F2=\"Fail\"").unwrap();
        assert_eq!(l, Operand::Cell { row: 1, col: 5, abs_row: false, abs_col: true });
        assert_eq!((o, r), (Op::Eq, Operand::Text("Fail".into())));
        assert_eq!(comparison("B3>=0.5").unwrap().1, Op::Ge);
        assert_eq!(comparison("$A1<>\"a=b\"").unwrap().2, Operand::Text("a=b".into()));
        assert!(comparison("AND($A1>1,$B1<2)").is_none());
    }

    #[test]
    fn a_rule_paints_the_rows_it_matches_and_a_table_bands_the_rest() {
        let mut rows = vec![
            vec![cell("Test", None), cell("Result", None)],
            vec![cell("T1", None), cell("Pass", None)],
            vec![cell("T2", None), cell("fail", None)],
            vec![cell("T3", None), cell("Pass", None)],
        ];
        let table = Table {
            area: ((0, 0), (3, 1)),
            header: true,
            totals: false,
            stripes: true,
            style: Some("TableStyleMedium2".into()),
        };
        let red = Dxf { fill: Some(0xffc7ce), bold: Some(true), ..Default::default() };
        let rule = Rule {
            areas: areas("A2:B4"),
            test: Test::Expr {
                left: operand("$B2").unwrap(),
                op: Op::Eq,
                right: Operand::Text("Fail".into()),
            },
            dxf: Some(red),
            priority: 1,
            stop: false,
        };
        apply(&[table], &[rule], &mut rows);
        // The header: the style's blue under white bold words.
        assert_eq!(rows[0][0].look.fill, Some(0x4472c4));
        assert_eq!(rows[0][0].look.color, Some(0xffffff));
        assert!(rows[0][0].look.bold);
        // The first data row is banded, the Fail row (case aside) is red and bold.
        assert_eq!(rows[1][1].look.fill, Some(tint(0x4472c4, 0.2)));
        assert_eq!(rows[2][0].look.fill, Some(0xffc7ce));
        assert!(rows[2][0].look.bold && !rows[3][0].look.bold);
    }

    #[test]
    fn a_colour_scale_runs_between_its_stops() {
        let mut rows = vec![vec![cell("0.5", Some(0.5)), cell("0.8", Some(0.8)), cell("1", Some(1.))]];
        let stops = vec![
            (Stop::Number(0.5), 0xf8696b),
            (Stop::Number(0.8), 0xffeb84),
            (Stop::Number(1.), 0x63be7b),
        ];
        let rule = Rule { areas: areas("A1:C1"), test: Test::Scale(stops), dxf: None, priority: 1, stop: false };
        apply(&[], &[rule], &mut rows);
        let fills: Vec<_> = rows[0].iter().map(|c| c.look.fill).collect();
        assert_eq!(fills, [Some(0xf8696b), Some(0xffeb84), Some(0x63be7b)]);
    }

    #[test]
    fn styles_and_sheets_read_their_formats_and_rules() {
        let styles = r#"<styleSheet><dxfs count="2"><dxf><font><b/></font></dxf><dxf><fill><patternFill><bgColor rgb="FFFFC7CE"/></patternFill></fill></dxf></dxfs></styleSheet>"#;
        let d = dxfs(styles);
        assert_eq!(d, [Dxf { bold: Some(true), ..Default::default() }, Dxf { fill: Some(0xffc7ce), ..Default::default() }]);
        let sheet = r#"<worksheet><conditionalFormatting sqref="A2:J121"><cfRule type="expression" dxfId="1" priority="1"><formula>$F2="Fail"</formula></cfRule></conditionalFormatting><conditionalFormatting sqref="N20:Q23"><cfRule type="colorScale" priority="2"><colorScale><cfvo type="min"/><cfvo type="max"/><color rgb="FFF8696B"/><color rgb="FF63BE7B"/></colorScale></cfRule></conditionalFormatting></worksheet>"#;
        let r = rules(sheet, &d);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].dxf, Some(d[1].clone()));
        assert!(matches!(r[1].test, Test::Scale(ref s) if s.len() == 2));
        let t = table(r#"<table ref="A1:J121" headerRowCount="1"><tableStyleInfo name="TableStyleMedium2" showRowStripes="1"/></table>"#).unwrap();
        assert_eq!((t.area, t.stripes, t.style.as_deref()), (((0, 0), (120, 9)), true, Some("TableStyleMedium2")));
    }
}
