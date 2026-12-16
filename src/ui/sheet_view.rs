//! A workbook in the side panel, as a spreadsheet looks: its sheets as tabs,
//! column letters across the top, row numbers down the side, numbers aligned
//! right and in the workbook's own formats, its bold, fills, font colours and
//! column widths, a line under the frozen header. Click a cell (Shift-click
//! for a range) and the formula bar shows its address and formula. Read by
//! `office.rs` and `xlsx_style.rs`.

use gpui::component::input::{Input, InputEvent, InputState};
use gpui::{
    div, prelude::*, px, relative, AnyElement, Context, Entity, FontWeight, IntoElement, Render,
    SharedString, Subscription, Window,
};

use super::icon;
use crate::office::{column_letters, Sheet};
use crate::state::AppState;
use crate::theme::{self, ActiveTheme, Theme};

/// Live interactive spreadsheet formula/action bar rendered above the grid.
pub struct SheetEditor {
    /// The grid's focus and scrolls, shared with the grid it draws.
    pub nav: SheetNav,
    state: Entity<AppState>,
    input: Entity<InputState>,
    last_cell: Option<(usize, usize, usize, String)>,
    last_focus_seq: u64,
    last_cancel_seq: u64,
    _subs: Vec<Subscription>,
}

impl SheetEditor {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Pick a cell; double-click to edit, or type =formula")
        });
        let subs = vec![
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.subscribe_in(&input, window, |this, _, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    this.commit(true, cx);
                    // Back to the grid, so the arrows walk on from the
                    // next cell.
                    window.focus(&this.nav.focus, cx);
                    this.nav.reveal(this.state.read(cx).doc_pick);
                }
            }),
        ];
        Self {
            nav: SheetNav {
                focus: cx.focus_handle(),
                across: gpui::ScrollHandle::new(),
                down: state.read(cx).doc_scroll.clone(),
                grid: Default::default(),
            },
            state,
            input,
            last_cell: None,
            last_focus_seq: 0,
            last_cancel_seq: 0,
            _subs: subs,
        }
    }

    fn current_cell_value(s: &AppState) -> Option<(usize, usize, usize, String)> {
        let sheet_idx = s.doc_sheet;
        let ((r, c), _) = s.doc_pick?;
        if let Some(edited) = s.sheet_edits.get(&(sheet_idx, r, c)) {
            return Some((sheet_idx, r, c, edited.clone()));
        }
        let val = s
            .doc_preview
            .as_ref()
            .and_then(|(_, res)| res.as_ref().ok())
            .and_then(|p| match p.as_ref() {
                crate::office::Preview::Sheets(sheets) => sheets.get(sheet_idx),
                _ => None,
            })
            .and_then(|sh| sh.rows.get(r))
            .and_then(|row| row.get(c))
            .map(|cell| cell.look.formula.clone().unwrap_or_else(|| cell.text.clone()))
            .unwrap_or_default();
        Some((sheet_idx, r, c, val))
    }

    fn commit(&mut self, advance: bool, cx: &mut Context<Self>) {
        let val = self.input.read(cx).value().to_string();
        let Some((si, r, c)) = self
            .state
            .read(cx)
            .doc_pick
            .map(|((r, c), _)| (self.state.read(cx).doc_sheet, r, c))
        else {
            return;
        };
        // Confirming a cell without changing it is not an edit: the box holds
        // the cell as shown ("27,500", "€1,172.28"), and writing that back
        // would turn a number into text.
        let unchanged = Self::current_cell_value(self.state.read(cx))
            .is_some_and(|(.., shown)| shown == val);
        self.last_cell = Some((si, r, c, val.clone()));
        self.state.update(cx, |s, cx| {
            if !unchanged {
                s.set_sheet_cell(si, r, c, val, cx);
            }
            if advance {
                s.pick_cell((r + 1, c), false, cx);
            }
        });
    }
}

impl Render for SheetEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let (cell_info, focus_seq, pick, sheet_idx) = {
            let s = self.state.read(cx);
            (
                Self::current_cell_value(s),
                s.sheet_focus_seq,
                s.doc_pick,
                s.doc_sheet,
            )
        };
        if self.last_cell != cell_info {
            self.last_cell = cell_info.clone();
            let text = cell_info
                .as_ref()
                .map(|(_, _, _, v)| v.clone())
                .unwrap_or_default();
            self.input
                .update(cx, |i, cx| i.set_value(text, window, cx));
        }
        let cancel_seq = self.state.read(cx).sheet_cancel_seq;
        if cancel_seq != self.last_cancel_seq {
            self.last_cancel_seq = cancel_seq;
            let shown = cell_info.as_ref().map(|(.., v)| v.clone()).unwrap_or_default();
            self.input.update(cx, |i, cx| i.set_value(shown, window, cx));
            window.focus(&self.nav.focus, cx);
        }
        if focus_seq != self.last_focus_seq {
            self.last_focus_seq = focus_seq;
            // Typing on a cell starts its box with the key typed.
            if let Some(seed) = self.state.read(cx).sheet_seed.clone() {
                self.input.update(cx, |i, cx| i.set_value(seed, window, cx));
            }
            self.input.update(cx, |i, cx| i.focus(window, cx));
        }

        let line = t.colors.border;
        let has_pick = pick.is_some();
        let addr = pick.map(address).unwrap_or_else(|| "—".to_string());
        let st_row = self.state.clone();
        let st_col = self.state.clone();
        let current_input_val = self.input.read(cx).value().to_string();
        let synced_val = cell_info.map(|(_, _, _, v)| v).unwrap_or_default();
        let input_dirty = has_pick && current_input_val != synced_val;

        // One strip, as a spreadsheet's formula bar: the cell, its value or
        // formula, then adding rows and columns. Save and Discard are on the
        // file view's toolbar.
        let add = |id: &'static str, label: &'static str| {
            theme::ghost_button(&t, "")
                .id(id)
                .role(gpui::accesskit::Role::Button)
                .aria_label("")
                .map(|d| crate::ui::button::reachable(d, &t))
                .h(t.size.control)
                .px(t.space.sm)
                .gap(px(4.))
                .text_size(t.text.caption)
                .child(icon("icons/plus.svg", t.size.icon_xs, t.colors.text_muted))
                .child(label)
        };
        div()
            .key_context("SheetBar")
            .flex()
            .flex_wrap()
            .items_center()
            .gap(t.space.xs)
            .child(
                div()
                    .flex_none()
                    .min_w(px(44.))
                    .h(t.size.control)
                    .px(t.space.sm)
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(t.radius.field)
                    .bg(t.extra.sunk)
                    .border_1()
                    .border_color(line)
                    .font_family(t.font_mono.clone())
                    .text_size(t.text.caption)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if has_pick {
                        t.colors.text_strong
                    } else {
                        t.colors.text_subtle
                    })
                    .child(addr),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(160.))
                    .h(t.size.control)
                    .pl(t.space.sm)
                    .pr(px(2.))
                    .flex()
                    .items_center()
                    .gap(t.space.xs)
                    .rounded(t.radius.field)
                    .border_1()
                    .border_color(if input_dirty {
                        t.colors.primary.opacity(0.6)
                    } else {
                        line
                    })
                    .bg(t.colors.surface)
                    .child(
                        div()
                            .flex_none()
                            .font_family(t.font_mono.clone())
                            .text_size(t.text.caption)
                            .text_color(t.colors.text_subtle)
                            .child("fx"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(t.font_mono.clone())
                            .text_size(t.text.caption)
                            .child(Input::new(&self.input).appearance(false)),
                    )
                    .when(input_dirty, |d| {
                        d.child(
                            super::button::Button::icon(
                                "sheet-apply",
                                "icons/check.svg",
                                "Apply (Enter)",
                            )
                            .compact()
                            .on_click(cx.listener(|this, _, _, cx| this.commit(false, cx))),
                        )
                    }),
            )
            .child(add("sheet-add-row", "Row").on_click(move |_, _, cx| {
                st_row.update(cx, |s, cx| s.add_sheet_row(sheet_idx, cx))
            }))
            .child(add("sheet-add-col", "Column").on_click(move |_, _, cx| {
                st_col.update(cx, |s, cx| s.add_sheet_col(sheet_idx, cx))
            }))
    }
}

/// The grid's keyboard focus, its two scrolls (across: the grid's own;
/// down: the panel body's) and where its cells were last laid out, so a
/// cell walked to with the keys is brought into view.
#[derive(Clone)]
pub struct SheetNav {
    pub focus: gpui::FocusHandle,
    pub across: gpui::ScrollHandle,
    pub down: gpui::ScrollHandle,
    pub grid: std::rc::Rc<std::cell::RefCell<GridLayout>>,
}

/// The grid as last drawn: its top-left in the window (scrolled), the
/// column edges from the grid's left, and a row's height.
#[derive(Default, Clone)]
pub struct GridLayout {
    pub origin: gpui::Point<gpui::Pixels>,
    /// The two scrolls' offsets when `origin` was taken: keys repeating
    /// faster than frames scroll again before the grid is laid out anew.
    pub scrolled: (f32, f32),
    pub edges: Vec<f32>,
    pub row_h: f32,
}

impl SheetNav {
    /// Scroll so the picked cell (its moving end) is in view.
    pub fn reveal(&self, pick: Pick) {
        let Some((_, (r, c))) = pick else { return };
        let g = self.grid.borrow();
        let (Some(&left), Some(&right)) = (g.edges.get(c), g.edges.get(c + 1)) else {
            return;
        };
        let top = g.row_h * (r + 1) as f32;
        let x = f32::from(g.origin.x) + f32::from(self.across.offset().x) - g.scrolled.0;
        let y = f32::from(g.origin.y) + f32::from(self.down.offset().y) - g.scrolled.1;
        let gutter = g.edges.first().copied().unwrap_or(0.);
        // Across: the cell's edges against the grid's own view.
        let v = self.across.bounds();
        let off = self.across.offset();
        let dx = shift_into(
            x + left,
            x + right,
            f32::from(v.left()) + gutter,
            f32::from(v.right()) - BAR,
        );
        if dx != 0. {
            let most = f32::from(self.across.max_offset().x);
            let nx = (f32::from(off.x) + dx).clamp(-most, 0.);
            self.across.set_offset(gpui::point(px(nx), off.y));
        }
        // Down: the cell (and the column letters above row 1) against
        // the panel's body.
        let v = self.down.bounds();
        let off = self.down.offset();
        let lead = if r == 0 { g.row_h } else { 0. };
        let dy = shift_into(
            y + top - lead,
            y + top + g.row_h,
            f32::from(v.top()),
            f32::from(v.bottom()) - BAR,
        );
        if dy != 0. {
            let most = f32::from(self.down.max_offset().y);
            let ny = (f32::from(off.y) + dy).clamp(-most, 0.);
            self.down.set_offset(gpui::point(off.x, px(ny)));
        }
    }
}

/// How far to scroll (added to the offset) so `lo..hi` sits within
/// `view_lo..view_hi`; 0 when it already does.
fn shift_into(lo: f32, hi: f32, view_lo: f32, view_hi: f32) -> f32 {
    if lo < view_lo {
        view_lo - lo
    } else if hi > view_hi {
        (view_hi - hi).max(view_lo - lo)
    } else {
        0.
    }
}

/// Where a key moves the pick in a grid of `rows` × `cols`: arrows (Shift
/// stretches the range), Tab and Shift Tab across, Enter and Shift Enter
/// down and up, Home to the row's start, Page Up and Down by `page` rows.
/// `None` for any other key.
pub fn step(
    pick: ((usize, usize), (usize, usize)),
    key: &str,
    shift: bool,
    rows: usize,
    cols: usize,
    page: usize,
) -> Option<((usize, usize), (usize, usize))> {
    let (anchor, (r, c)) = pick;
    let (r, c) = (r as i64, c as i64);
    let page = page.max(1) as i64;
    let (to, stretch) = match key {
        "up" => ((r - 1, c), shift),
        "down" => ((r + 1, c), shift),
        "left" => ((r, c - 1), shift),
        "right" => ((r, c + 1), shift),
        "tab" => ((r, if shift { c - 1 } else { c + 1 }), false),
        "enter" => ((if shift { r - 1 } else { r + 1 }, c), false),
        "home" => ((r, 0), shift),
        "pageup" => ((r - page, c), shift),
        "pagedown" => ((r + page, c), shift),
        _ => return None,
    };
    let at = (
        to.0.clamp(0, rows.max(1) as i64 - 1) as usize,
        to.1.clamp(0, cols.max(1) as i64 - 1) as usize,
    );
    Some(if stretch { (anchor, at) } else { (at, at) })
}

/// A scrollbar's thickness (gpui-component's: a 4px inset each side of an
/// 8px thumb). A cell brought into view with the keys stays clear of it.
pub const BAR: f32 = 16.;

/// One of the sheet's scrollbars: always shown, as a spreadsheet's are, on
/// a quiet track with a thumb that reads at a glance (the app's default
/// thumb is faint, for views that show it only while scrolling).
pub fn bar(b: gpui::component::scroll::Scrollbar, t: &Theme) -> gpui::component::scroll::Scrollbar {
    let (track, thumb, hover) = (t.extra.inset, t.colors.text_subtle.opacity(0.6), t.colors.text_muted);
    // Placed by the view it sits in, not by the scroll's own bounds: the
    // grid scrolls across in a strip as tall as all its rows, so its bar
    // was drawn under the last row, off screen or over it.
    b.viewport_from_layout().mode(gpui::component::scroll::ScrollbarMode::Always).styles(move |s| {
        s.track(move |st| st.bg(track))
            .thumb(move |st| st.bg(thumb))
            .thumb_hover(move |st| st.bg(hover))
            .thumb_active(move |st| st.bg(hover))
    })
}

/// The last cell in use on a sheet, as Excel's Ctrl+End finds it: the
/// lowest row and the rightmost column holding anything (edits not yet
/// saved count), each on its own; (0, 0) on an empty sheet.
pub fn last_used(rows: &[Vec<crate::office::CellText>], edits: impl Iterator<Item = (usize, usize)>) -> (usize, usize) {
    let mut last = (0, 0);
    for (r, row) in rows.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            if !cell.text.trim().is_empty() || cell.look.formula.is_some() {
                last = (last.0.max(r), last.1.max(c));
            }
        }
    }
    for (r, c) in edits {
        last = (last.0.max(r), last.1.max(c));
    }
    last
}

/// The fewest columns the grid shows, data or not.
const MIN_COLS: usize = 8;

/// A column's width: the workbook's own (Excel counts characters), else
/// from its longest cell, within reason.
fn width(sheet: &Sheet, c: usize, edits: &crate::office::CellEdits, selected: usize) -> f32 {
    if let Some(w) = sheet.widths.get(c).copied().flatten() {
        return (w * 7.2 + 8.).clamp(48., 360.);
    }
    let mut longest = sheet
        .rows
        .iter()
        .take(200)
        .filter_map(|r| r.get(c))
        .map(|cell| cell.text.chars().count())
        .max()
        .unwrap_or(0);
    for (&(si, _, ec), val) in edits {
        if si == selected && ec == c {
            longest = longest.max(val.chars().count());
        }
    }
    (longest as f32 * 7.4 + 24.).clamp(64., 260.)
}

/// A colour from the workbook, made to sit in this theme: as it is on
/// paper; at night a fill is a tint and a font colour lifts toward white.
fn fill_color(rgb: u32, t: &Theme) -> gpui::Hsla {
    let c: gpui::Hsla = gpui::rgb(rgb).into();
    if t.is_dark {
        if c.l > 0.6 {
            // A pale fill (a band, a rule's pink) is its hue as a faint
            // wash, the paler the fainter: made grey by a flat opacity it
            // reads louder than the data.
            let a = if c.s < 0.05 { 0. } else { ((1. - c.l) * 1.6).clamp(0.12, 0.5) };
            gpui::hsla(c.h, c.s, 0.5, a)
        } else {
            c.opacity(0.28)
        }
    } else {
        c
    }
}

fn font_color(rgb: u32, t: &Theme) -> gpui::Hsla {
    let c: gpui::Hsla = gpui::rgb(rgb).into();
    if t.is_dark {
        gpui::hsla(c.h, c.s, c.l.max(0.72), 1.)
    } else {
        c
    }
}

/// Text that runs on to the right over empty cells, as in Excel: for each
/// cell of text followed by empty, unfilled cells, its column and how many
/// it runs over. Numbers never run on (Excel shows ### instead).
fn overflow_spans(row: &[crate::office::CellText]) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let mut c = 0;
    while c < row.len() {
        let cell = &row[c];
        let free = |x: &crate::office::CellText| x.text.is_empty() && x.look.fill.is_none();
        let n = if cell.text.is_empty() || cell.numeric {
            0
        } else {
            row[c + 1..].iter().take_while(|x| free(x)).count()
        };
        if n > 0 {
            out.push((c, n));
        }
        c += n + 1;
    }
    out
}

/// The cells picked: from the anchor to the other end, inclusive.
pub type Pick = Option<((usize, usize), (usize, usize))>;

/// `A1`, or `B2:C5` for a range.
pub fn address(pick: ((usize, usize), (usize, usize))) -> String {
    let ((r0, c0), (r1, c1)) = pick;
    let (top, left, bottom, right) = (r0.min(r1), c0.min(c1), r0.max(r1), c0.max(c1));
    let a = format!("{}{}", column_letters(left), top + 1);
    if (top, left) == (bottom, right) {
        a
    } else {
        format!("{a}:{}{}", column_letters(right), bottom + 1)
    }
}

fn picked(pick: Pick, r: usize, c: usize) -> bool {
    pick.is_some_and(|((r0, c0), (r1, c1))| {
        (r0.min(r1)..=r0.max(r1)).contains(&r) && (c0.min(c1)..=c0.max(c1)).contains(&c)
    })
}

#[allow(clippy::too_many_arguments)]
pub fn render(
    sheets: &[Sheet],
    selected: usize,
    pick: Pick,
    changed: Option<
        &std::collections::HashMap<String, std::collections::HashMap<(usize, usize), String>>,
    >,
    edits: &crate::office::CellEdits,
    extra_rows: usize,
    extra_cols: usize,
    zoom: f32,
    nav: &SheetNav,
    state: Entity<AppState>,
    t: &Theme,
) -> AnyElement {
    let selected = selected.min(sheets.len().saturating_sub(1));
    let Some(sheet) = sheets.get(selected) else {
        return div()
            .text_color(t.colors.text_muted)
            .child("This workbook has no sheets.")
            .into_any_element();
    };
    let hover = t.colors.hover;
    let line = t.colors.border;
    // The cells this version changed, and what they held before.
    let changed = changed.and_then(|c| c.get(&sheet.name));
    let gutter = 44. * zoom;
    let sized = |size: gpui::Pixels| px(f32::from(size) * zoom);

    let max_edit_r = edits
        .keys()
        .filter(|&&(si, _, _)| si == selected)
        .map(|&(_, r, _)| r + 1)
        .max()
        .unwrap_or(0);
    let max_edit_c = edits
        .keys()
        .filter(|&&(si, _, _)| si == selected)
        .map(|&(_, _, c)| c + 1)
        .max()
        .unwrap_or(0);
    let base_cols = sheet.rows.first().map_or(0, |r| r.len());
    let row_count = (sheet.rows.len() + extra_rows).max(max_edit_r);
    // At least a screen's worth of columns, as Excel shows past the data:
    // a narrow sheet's titles have room to run on.
    let col_count = (base_cols + extra_cols).max(max_edit_c).max(MIN_COLS);

    let widths: Vec<f32> = (0..col_count)
        .map(|c| width(sheet, c, edits, selected) * zoom)
        .collect();
    // A workbook with no styles of its own: its first row reads as a header
    // when it is all text over a row with numbers.
    let styled = sheet
        .rows
        .iter()
        .flatten()
        .any(|c| c.look.bold || c.look.fill.is_some());
    let header = !styled
        && sheet.rows.len() > 1
        && sheet.rows[0].iter().all(|c| !c.numeric)
        && sheet.rows[1].iter().any(|c| c.numeric);

    let cell = |w: f32| {
        div()
            .flex_none()
            .w(px(w))
            .h(px(28. * zoom))
            .px(px(8. * zoom))
            .flex()
            .items_center()
            .border_r_1()
            .border_b_1()
            .border_color(line)
            .overflow_hidden()
            .whitespace_nowrap()
    };
    let mut grid = div().flex().flex_col().text_size(sized(t.text.body_sm));
    // Column letters.
    let mut letters = div()
        .flex()
        .bg(t.extra.inset)
        .text_size(sized(t.text.caption))
        .text_color(t.colors.text_muted)
        .child(cell(gutter));
    for (c, w) in widths.iter().enumerate() {
        letters = letters.child(cell(*w).justify_center().child(column_letters(c)));
    }
    grid = grid.child(letters);
    for r in 0..row_count {
        let row = sheet.rows.get(r);
        let mut line_el = div().flex().child(
            cell(gutter)
                .justify_end()
                .bg(t.extra.inset)
                .text_size(sized(t.text.caption))
                .text_color(t.colors.text_muted)
                .child((r + 1).to_string()),
        );
        let frozen_edge = sheet.frozen_rows > 0 && r + 1 == sheet.frozen_rows;
        let values: Vec<crate::office::CellText> = (0..widths.len())
            .map(|c| {
                let mut value = row.and_then(|row| row.get(c)).cloned().unwrap_or_default();
                if let Some(raw) = edits.get(&(selected, r, c)) {
                    value.text = raw.clone();
                    value.numeric = raw.trim().parse::<f64>().is_ok_and(f64::is_finite);
                }
                value
            })
            .collect();
        let spans = overflow_spans(&values);
        // Text that runs on over empty cells, as Excel draws it: over the
        // row, after its cells, so their washes don't hide it.
        let mut overlays = vec![];
        for (c, w) in widths.iter().enumerate() {
            let value = values[c].clone();
            let locally_edited = edits.get(&(selected, r, c)).cloned();
            // Inside a run of overflowing text: no line between the cells.
            let open_right = spans.iter().any(|&(from, n)| c >= from && c < from + n);
            let runs = spans.iter().find(|&&(from, _)| from == c).map(|&(_, n)| n);
            let bold = value.look.bold || (header && r == 0);
            let on = picked(pick, r, c);
            let st = state.clone();
            let focus = nav.focus.clone();
            let was = changed.and_then(|m| m.get(&(r, c))).cloned();
            line_el = line_el.child(
                cell(*w)
                    .id(SharedString::from(format!("cell-{r}-{c}")))
                    .cursor_pointer()
                    .when(value.numeric, |d| d.justify_end())
                    .when_some(value.look.fill, |d, f| d.bg(fill_color(f, t)))
                    .when(bold, |d| d.font_weight(FontWeight::SEMIBOLD))
                    .when(value.look.italic, |d| d.italic())
                    .text_color(match value.look.color {
                        Some(rgb) => font_color(rgb, t),
                        None if bold => t.colors.text_strong,
                        None => t.colors.text,
                    })
                    .when(frozen_edge, |d| d.border_b_2())
                    .when(open_right && !on, |d| d.border_r_0())
                    .when_some(was, |d, was| {
                        let tip: SharedString = if was.is_empty() {
                            "New in this version".into()
                        } else {
                            format!("Was {was}").into()
                        };
                        d.bg(t.extra.warning_tint).tooltip(move |w, cx| {
                            gpui::component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
                        })
                    })
                    .when(locally_edited.is_some(), |d| d.bg(t.extra.warning_tint))
                    .when(on, |d| {
                        d.bg(t.colors.primary_tint).border_color(t.colors.primary)
                    })
                    .when(runs.is_none(), |d| d.child(value.text.clone()))
                    .on_click(move |e, window, cx| {
                        let extend = e.modifiers().shift;
                        let dbl = e.click_count() >= 2;
                        if !dbl {
                            // The keys walk on from here.
                            window.focus(&focus, cx);
                        }
                        st.update(cx, |s, cx| {
                            if dbl {
                                s.edit_sheet_cell((r, c), cx);
                            } else {
                                s.pick_cell((r, c), extend, cx);
                            }
                        })
                    }),
            );
            if let Some(n) = runs {
                let left = gutter + widths[..c].iter().sum::<f32>();
                let span = widths[c..=c + n].iter().sum::<f32>();
                overlays.push(
                    div()
                        .absolute()
                        .top_0()
                        .left(px(left))
                        .w(px(span))
                        .h(px(28. * zoom))
                        .px(px(8. * zoom))
                        .flex()
                        .items_center()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .when(bold, |d| d.font_weight(FontWeight::SEMIBOLD))
                        .when(value.look.italic, |d| d.italic())
                        .text_color(match value.look.color {
                            Some(rgb) => font_color(rgb, t),
                            None if bold => t.colors.text_strong,
                            None => t.colors.text,
                        })
                        .child(value.text),
                );
            }
        }
        grid = grid.child(line_el.relative().children(overlays));
    }

    // The sheets, as tabs in the panel's own tokens: the open one on the
    // neutral wash, the others quiet until hovered.
    let tabs = (sheets.len() > 1).then(|| {
        let mut row = div().flex().gap(px(2.)).pb(t.space.xs);
        for (i, s) in sheets.iter().enumerate() {
            let on = i == selected;
            let st = state.clone();
            let tab = div()
                .id(SharedString::from(format!("sheet-{i}")))
                .px(t.space.md)
                .h(t.size.tool_btn)
                .flex()
                .items_center()
                .rounded(t.radius.card)
                .cursor_pointer()
                .map(crate::ui::button::press)
                .text_size(t.text.body_sm)
                .map(|d| {
                    if on {
                        theme::selected(t, d.text_color(t.colors.text_strong))
                    } else {
                        d.text_color(t.colors.text_muted)
                            .hover(move |st| st.bg(hover))
                    }
                })
                .child(s.name.clone())
                .on_click(move |_, _, cx| st.update(cx, |s, cx| s.select_sheet(i, cx)));
            row = row.child(tab);
        }
        row
    });

    // The keys, on the focused grid: walk, edit, clear.
    {
        let mut edges = vec![gutter];
        for w in &widths {
            edges.push(edges.last().copied().unwrap_or(0.) + w);
        }
        let mut g = nav.grid.borrow_mut();
        g.edges = edges;
        g.row_h = 28. * zoom;
    }
    let keys = {
        let (st, nav) = (state.clone(), nav.clone());
        let cols = widths.len();
        let page = (f32::from(nav.down.bounds().size.height) / (28. * zoom)).floor() as usize;
        move |ev: &gpui::KeyDownEvent, _: &mut Window, cx: &mut gpui::App| {
            let k = &ev.keystroke;
            let m = &k.modifiers;
            if m.control || m.alt || m.platform {
                return;
            }
            let pick = st.read(cx).doc_pick;
            let from = pick.unwrap_or(((0, 0), (0, 0)));
            if let Some(to) = step(from, &k.key, m.shift, row_count, cols, page.saturating_sub(1)) {
                cx.stop_propagation();
                st.update(cx, |s, cx| {
                    s.doc_pick = Some(to);
                    cx.notify();
                });
                nav.reveal(Some(to));
                return;
            }
            if pick.is_none() {
                return;
            }
            match k.key.as_str() {
                "delete" | "backspace" => {
                    cx.stop_propagation();
                    let ((r0, c0), (r1, c1)) = from;
                    st.update(cx, |s, cx| {
                        let si = s.doc_sheet;
                        for r in r0.min(r1)..=r0.max(r1) {
                            for c in c0.min(c1)..=c0.max(c1) {
                                s.sheet_edits.insert((si, r, c), String::new());
                            }
                        }
                        cx.notify();
                    });
                }
                _ => {
                    if let Some(text) = k.key_char.as_deref().filter(|t| {
                        !t.is_empty() && t.chars().all(|c| !c.is_control())
                    }) {
                        cx.stop_propagation();
                        st.update(cx, |s, cx| s.type_in_cell(text, cx));
                    }
                }
            }
        }
    };

    let shown = row_count;
    let note = (sheet.total_rows > shown || sheet.total_cols > widths.len()).then(|| {
        format!(
            "Showing {shown} of {} rows and {} of {} columns.",
            sheet.total_rows,
            widths.len(),
            sheet.total_cols
        )
    });

    // The grid draws cells, not charts: a sheet of charts would look
    // empty here, so say they are there, and where they show.
    let charts = (sheet.charts > 0).then(|| {
        let n = sheet.charts;
        let what = format!("{n} chart{} on this sheet", if n == 1 { "" } else { "s" });
        let drawable = crate::office_render::can_draw();
        let st = state.clone();
        div()
            .flex()
            .items_center()
            .gap(t.space.sm)
            .text_size(t.text.body_sm)
            .text_color(t.colors.text_muted)
            .child(if drawable {
                format!("{what}. Cells shows values only; Pages draws the charts.")
            } else {
                format!("{what}. Cells shows values only; open the file to see them.")
            })
            .when(drawable, |d| {
                d.child(
                    theme::text_button(t, "Show in Pages")
                        .id("sheet-show-charts")
                        .role(gpui::accesskit::Role::Button)
                        .aria_label("Show the charts in Pages")
                        .map(|d| super::button::reachable(d, t))
                        .on_click(move |_, _, cx| st.update(cx, |s, cx| s.set_sheet_print(true, cx))),
                )
            })
    });

    div()
        .flex()
        .flex_col()
        .gap(t.space.sm)
        .children(tabs)
        .children(charts)
        .child(
            div()
                .id(SharedString::from(format!("sheet-grid-{selected}")))
                .track_focus(&nav.focus)
                .key_context("SheetGrid")
                .on_key_down(keys)
                .track_scroll(&nav.across)
                // The wheel scrolls the sheet down (the body), not across;
                // Shift + the wheel scrolls across.
                .restrict_scroll_to_axis()
                .on_scroll_wheel({
                    let across = nav.across.clone();
                    move |ev, window, cx| {
                        if !ev.modifiers.shift {
                            return;
                        }
                        let d = ev.delta.pixel_delta(window.line_height());
                        let step = if f32::from(d.x) != 0. { d.x } else { d.y };
                        let off = across.offset();
                        let most = f32::from(across.max_offset().x);
                        let x = (f32::from(off.x) + f32::from(step)).clamp(-most, 0.);
                        across.set_offset(gpui::point(px(x), off.y));
                        cx.stop_propagation();
                        window.refresh();
                    }
                })
                .w_full()
                .overflow_x_scroll()
                .rounded(t.radius.button)
                .border_l_1()
                .border_t_1()
                .border_color(line)
                .bg(t.colors.surface)
                // As wide as its columns, so the strip scrolls across to the
                // last of them (left to the strip's width, the grid was
                // clipped there and could not be scrolled to).
                .child(grid.relative().flex_none().w(px(gutter + widths.iter().sum::<f32>())).child({
                    // Where the grid lands, for bringing a cell into view.
                    let layout = nav.grid.clone();
                    let (across, down) = (nav.across.clone(), nav.down.clone());
                    gpui::canvas(
                        move |b, _, _| {
                            let mut g = layout.borrow_mut();
                            g.origin = b.origin;
                            g.scrolled = (f32::from(across.offset().x), f32::from(down.offset().y));
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_0()
                })),
        )
        .children(note.map(|n| {
            div()
                .text_size(t.text.caption)
                .text_color(t.colors.text_muted)
                .line_height(relative(1.4))
                .child(n)
        }))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use crate::office::CellText;

    fn text(s: &str) -> CellText {
        CellText { text: s.into(), ..Default::default() }
    }

    #[test]
    fn text_runs_on_over_empty_cells_and_numbers_do_not() {
        let filled = CellText { look: crate::xlsx_style::Look { fill: Some(0xffffff), ..Default::default() }, ..Default::default() };
        let number = CellText { text: "12".into(), numeric: true, ..Default::default() };
        let row = [text("ECU security campaign"), text(""), text(""), text("x"), number, text(""), text("Note"), filled, text("")];
        assert_eq!(super::overflow_spans(&row), [(0, 2)]);
        assert!(super::overflow_spans(&[text("a"), text("b")]).is_empty());
    }
}

#[cfg(test)]
mod nav_tests {
    use super::{shift_into, step};

    #[test]
    fn keys_walk_the_grid_and_stop_at_its_edges() {
        let at = |r, c| ((r, c), (r, c));
        assert_eq!(step(at(2, 2), "down", false, 10, 5, 4), Some(at(3, 2)));
        assert_eq!(step(at(0, 0), "up", false, 10, 5, 4), Some(at(0, 0)));
        assert_eq!(step(at(2, 4), "right", false, 10, 5, 4), Some(at(2, 4)));
        assert_eq!(step(at(2, 2), "tab", true, 10, 5, 4), Some(at(2, 1)));
        assert_eq!(step(at(2, 2), "enter", false, 10, 5, 4), Some(at(3, 2)));
        assert_eq!(step(at(2, 2), "pagedown", false, 10, 5, 4), Some(at(6, 2)));
        assert_eq!(step(at(8, 2), "pagedown", false, 10, 5, 4), Some(at(9, 2)));
        assert_eq!(step(at(2, 3), "home", false, 10, 5, 4), Some(at(2, 0)));
        // Shift with an arrow stretches the range from where it began.
        assert_eq!(step(at(2, 2), "right", true, 10, 5, 4), Some(((2, 2), (2, 3))));
        assert_eq!(step(at(2, 2), "x", false, 10, 5, 4), None);
    }

    #[test]
    fn ctrl_end_finds_the_last_row_and_column_in_use() {
        use crate::office::CellText;
        let t = |s: &str| CellText { text: s.into(), ..Default::default() };
        let rows = vec![
            vec![t("Name"), t("Q1"), t("")],
            vec![t("A"), t("1"), t("")],
            vec![t(""), t(""), t("note")],
            vec![t(""), t(""), t("")],
        ];
        assert_eq!(super::last_used(&rows, std::iter::empty()), (2, 2));
        // An edit further out counts, as typed.
        assert_eq!(super::last_used(&rows, [(5, 1)].into_iter()), (5, 2));
        assert_eq!(super::last_used(&[], std::iter::empty()), (0, 0));
    }

    #[test]
    fn a_cell_out_of_view_is_scrolled_just_into_it() {
        assert_eq!(shift_into(10., 20., 0., 100.), 0.);
        assert_eq!(shift_into(-30., -10., 0., 100.), 30.);
        assert_eq!(shift_into(90., 130., 0., 100.), -30.);
        // Taller than the view: its start shows.
        assert_eq!(shift_into(50., 300., 0., 100.), -50.);
    }
}
