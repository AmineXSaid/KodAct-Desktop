//! The chrome every right-side surface shares: the side bar's tabs, the
//! Session column and the file view each hang their title row, tool row and
//! status line from here, so they stand at one height, on one background,
//! in one type (title 14 semibold, toolbar labels 12 medium, body 13).
//!
//! - [`header`]: the title row, `panel_header` (44px) tall.
//! - [`toolbar`]: the second row, `panel_toolbar` (36px) tall, in groups of
//!   compact icon buttons set apart by hairlines. When they don't fit, the
//!   trailing groups wrap to a second row of the same bar (`rows_for`),
//!   never into a popover over the content.
//! - [`footer`]: the status line, `panel_footer` (32px) tall.
//! - [`close_button`]: the one close control.

use gpui::{
    div, prelude::*, px, AnyElement, App, ClickEvent, ElementId, FontWeight, IntoElement,
    SharedString, Stateful, Window,
};

use super::button::Button;
use crate::theme::Theme;
use crate::ui::scroll_cue::{Cue as _, Ground};

/// A title in the panel's type: 14 semibold.
pub fn title(t: &Theme, text: impl Into<SharedString>) -> gpui::Div {
    div()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .text_size(t.text.body)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.colors.text_strong)
        .child(text.into())
}

/// The title row: `leading` controls, the title (it takes the room that is
/// left), then `trailing` controls, on the panel's own background under a
/// hairline.
pub fn header(
    t: &Theme,
    title: impl IntoElement,
    leading: Vec<AnyElement>,
    trailing: Vec<AnyElement>,
) -> gpui::Div {
    div()
        .relative()
        .flex_none()
        .h(t.size.panel_header)
        .flex()
        .items_center()
        .gap(t.space.xs)
        .pl(t.space.md)
        .pr(t.space.sm)
        .bg(t.extra.panel)
        .border_b_1()
        .border_color(t.colors.border)
        .children(leading)
        .child(div().flex_1().min_w_0().flex().items_center().child(title))
        .children(trailing)
}

/// The one close control: a compact ghost icon button.
pub fn close_button(
    id: impl Into<ElementId>,
    tip: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    Button::icon(id, "icons/x.svg", tip)
        .compact()
        .on_click(on_click)
        .into_any_element()
}

/// The panel's window controls: full screen where the view has one, then a
/// plain close. Where the panel sits (beside or below the chat) is not a
/// button here: Ctrl+\ and the command palette move it. `full` is the file
/// view's full screen state, None for a view with no full screen.
pub fn window_controls(
    id: &str,
    full: Option<bool>,
    on_full: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let full_btn = full.map(|full| {
        Button::icon(
            SharedString::from(format!("{id}-full")),
            if full {
                "icons/minimize-2.svg"
            } else {
                "icons/maximize-2.svg"
            },
            if full {
                "Exit full screen (Alt+F)"
            } else {
                "Full screen (Alt+F)"
            },
        )
        .compact()
        // The corners spread out to full screen and come back in, following
        // its state (LOTTIE_PLAYER.md: maximize, a toggle).
        .anim("maximize", super::anim_icon::Play::Hold { on: full })
        .on_click(on_full)
    });
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(1.))
        .ml(px(4.))
        .children(full_btn)
        .child(
            Button::icon(SharedString::from(format!("{id}-close")), "icons/x.svg", "Close (Esc)")
                .compact()
                .on_click(on_close),
        )
        .into_any_element()
}

/// A hairline between two groups of tools.
fn divider(t: &Theme) -> gpui::Div {
    div()
        .flex_none()
        .w(t.size.hairline)
        .h(px(16.))
        .mx(t.space.xs)
        .bg(t.colors.border)
}

/// One group of tools and the width it needs: `n` buttons of `tool_btn` and
/// the gaps between them.
pub struct Group {
    pub tools: Vec<AnyElement>,
    /// How wide it draws, in px.
    pub width: f32,
}

#[allow(dead_code)] // the file view's toolbar (next step) is its first user
impl Group {
    /// A group of `n` compact buttons (each `tool_btn` wide).
    pub fn of(t: &Theme, tools: Vec<AnyElement>) -> Self {
        let n = tools.len() as f32;
        let width = n * f32::from(t.size.tool_btn) + (n - 1.).max(0.) * GAP;
        Self { tools, width }
    }
}

const GAP: f32 = 2.;
/// A divider's width with its margins, and the "..." button's width.
const DIVIDER_W: f32 = 9.;

/// How the groups lay out in rows `available` px wide: how many groups each
/// row takes, in order. Each row takes as many as fit (a divider between
/// each); a group wider than the row still gets a row of its own. One row
/// when they all fit.
pub fn rows_for(widths: &[f32], available: f32) -> Vec<usize> {
    let mut rows: Vec<usize> = vec![];
    let (mut used, mut n) = (0f32, 0usize);
    for w in widths {
        let next = used + w + if n > 0 { DIVIDER_W } else { 0. };
        if n > 0 && next > available {
            rows.push(n);
            (used, n) = (*w, 1);
        } else {
            (used, n) = (next, n + 1);
        }
    }
    if n > 0 {
        rows.push(n);
    }
    rows
}

/// The rows `toolbar` lays the groups in: the first leaves `trailing_w` px
/// for what ends it.
fn lines(widths: &[f32], available: f32, trailing_w: f32) -> Vec<usize> {
    let first = rows_for(widths, available - trailing_w)
        .first()
        .copied()
        .unwrap_or(0);
    let mut lines = vec![first];
    lines.extend(rows_for(&widths[first.min(widths.len())..], available));
    lines
}

/// Where group `index` lands in `toolbar`: its row and its left edge in that
/// row, in px from the row's padding, so a menu can hang under it.
pub fn group_place(t: &Theme, width: f32, widths: &[f32], trailing_w: f32, index: usize) -> (usize, f32) {
    let pad = f32::from(t.space.md + t.space.sm);
    let mut at = 0;
    for (row, n) in lines(widths, width - pad, trailing_w).into_iter().enumerate() {
        if index < at + n {
            let x = widths[at..index].iter().map(|w| w + DIVIDER_W).sum();
            return (row, x);
        }
        at += n;
    }
    (0, 0.)
}

/// The tool row. `width` is the panel's width. Groups that don't fit go on
/// a second row (and a third) under it, in the same fixed bar above the
/// content: a tool is never hidden in a menu that covers the page it works
/// on. `trailing` (with its width) ends the first row: the file's place.
pub fn toolbar(
    t: &Theme,
    width: f32,
    groups: Vec<Group>,
    trailing: Option<(AnyElement, f32)>,
) -> gpui::Div {
    let pad = f32::from(t.space.md + t.space.sm);
    let trailing_w = trailing.as_ref().map_or(0., |(_, w)| *w);
    let widths: Vec<f32> = groups.iter().map(|g| g.width).collect();
    // The first row leaves the trailing part its room; later rows have all.
    let lines = lines(&widths, width - pad, trailing_w);
    let line = || {
        div()
            .flex_none()
            .h(t.size.panel_toolbar)
            .flex()
            .items_center()
            .gap(px(GAP))
            .pl(t.space.md)
            .pr(t.space.sm)
    };
    let mut groups = groups.into_iter();
    let mut trailing = trailing.map(|(e, _)| e);
    let mut bar = div()
        .flex_none()
        .flex()
        .flex_col()
        .bg(t.extra.panel)
        .border_b_1()
        .border_color(t.colors.border);
    for (r, n) in lines.into_iter().enumerate() {
        if r > 0 && n == 0 {
            continue;
        }
        let mut row = line();
        for (i, g) in groups.by_ref().take(n).enumerate() {
            if i > 0 {
                row = row.child(divider(t));
            }
            row = row.child(div().flex().items_center().gap(px(GAP)).children(g.tools));
        }
        if let Some(e) = trailing.take().filter(|_| r == 0) {
            row = row
                .child(div().flex_1().min_w(t.space.md))
                .child(div().flex_shrink(1.).min_w_0().child(e));
        }
        bar = bar.child(row);
    }
    bar
}

/// The status line: what is on the left (a position, a size) and what is on
/// the right (a zoom, a count), 12px in the muted ink.
#[allow(dead_code)] // the file view's status line (next step) is its first user
pub fn footer(t: &Theme, left: impl IntoElement, right: impl IntoElement) -> gpui::Div {
    div()
        .flex_none()
        .h(t.size.panel_footer)
        .flex()
        .items_center()
        .justify_between()
        .gap(t.space.md)
        .px(t.space.md)
        .bg(t.extra.panel)
        .border_t_1()
        .border_color(t.colors.border)
        .text_size(t.text.caption)
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.colors.text_muted)
        .child(left)
        .child(right)
}

/// The frame every dialog and sheet shares, set on `base` (a `theme::popover`
/// the caller has sized and given an id): a `panel_header` (44px) with the
/// title (and its icon) and a close button, the body padded with `space.xl`,
/// and an action row under it, the main action on the right and Cancel a
/// ghost button (`footer`, in order; empty for none).
pub fn window(
    t: &Theme,
    base: Stateful<gpui::Div>,
    id: &'static str,
    title_text: impl Into<SharedString>,
    leading_icon: Option<&'static str>,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    body: impl IntoElement,
    footer: Vec<AnyElement>,
) -> Stateful<gpui::Div> {
    let title_text: SharedString = title_text.into();
    // A screen reader hears it as a dialog, by its title.
    let base = base
        .role(gpui::accesskit::Role::Dialog)
        .aria_label(title_text.clone());
    let head = header(
        t,
        title(t, title_text),
        leading_icon
            .map(|p| {
                super::icon(p, t.size.icon, t.colors.primary).into_any_element()
            })
            .into_iter()
            .collect(),
        vec![close_button(
            SharedString::from(format!("{id}-close")),
            "Close",
            on_close,
        )],
    )
    .bg(t.colors.surface)
    .pl(t.space.xl)
    .pr(t.space.sm);
    base.flex()
        .flex_col()
        .child(head)
        .child(
            div()
                .id(SharedString::from(format!("{id}-body")))
                .flex_1()
                .min_h_0()
                .p(t.space.xl)
                .flex()
                .flex_col()
                .gap(t.space.md)
                .child(body)
                // Long bodies: a fade at the cut edge and a thumb say so.
                .cued(
                    Ground { color: t.colors.surface, radius: t.radius.card - t.size.hairline, border: px(0.) },
                    t,
                ),
        )
        .when(!footer.is_empty(), |d| {
            d.child(
                div()
                    .flex_none()
                    .flex()
                    .justify_end()
                    .gap(t.space.sm)
                    .px(t.space.xl)
                    .pb(t.space.xl)
                    .children(footer),
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_one_row_while_it_fits() {
        assert_eq!(rows_for(&[60., 60., 90.], 400.), vec![3]);
    }

    #[test]
    fn what_doesnt_fit_wraps_to_a_row_under_it_not_a_popover() {
        // 60 + 9 + 60 + 9 + 90 = 228 does not fit in 200: the last group
        // takes a second row; nothing is left out.
        assert_eq!(rows_for(&[60., 60., 90.], 200.), vec![2, 1]);
        assert_eq!(rows_for(&[60., 60., 90.], 120.), vec![1, 1, 1]);
        // Narrower than a group: it still gets its row.
        assert_eq!(rows_for(&[60., 60., 90.], 40.), vec![1, 1, 1]);
        assert_eq!(rows_for(&[], 40.), Vec::<usize>::new());
    }
}
