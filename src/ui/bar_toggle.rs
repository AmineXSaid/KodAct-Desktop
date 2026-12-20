//! The title bar's two bar toggles: the sidebar's at the left end, the side
//! panel's at the right. Each icon is a small picture of its bar, and moves
//! with it: the line between the bar and the page slides as the bar's width
//! does, the bar's band fills as it opens, and the chevron turns over (it
//! points the way a click moves the bar). All three read the bar's own curve
//! (`motion::bar_open_at`), started on the same frame as the bar, so the icon
//! lands when the bar does.
//!
//! Drawn as vectors on Lucide's 24-unit grid with its 2px stroke, round caps
//! and joins, like the static icons; the origin snapped to a whole device
//! pixel. Reduced motion: at rest at once.

use gpui::{div, prelude::*, px, AnimationExt as _, Bounds, Hsla, Pixels, SharedString, Window};
use lyon_tessellation::{LineCap, LineJoin, StrokeOptions};

use super::motion::{bar_ms, bar_open_at, BarMove, BarTimes};

/// Which window edge the bar sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
}

/// Where the line between bar and page sits (grid units from the bar's own
/// edge of the 24 grid): shut, a sliver like the sidebar's rail; open,
/// where Lucide's panel icons draw it.
const LINE_SHUT: f32 = 6.5;
const LINE_OPEN: f32 = 10.;
/// How strongly the open bar's band is filled (of the icon's ink).
const BAND: f32 = 0.22;

/// The icon's shapes `open` (0 shut .. 1 open) of the way, on the 24 grid,
/// for the left edge; the right edge mirrors them.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shape {
    /// The divider's x.
    line: f32,
    /// The chevron's tip x, and the x of its two ends.
    tip: f32,
    ends: f32,
    /// The band's fill, as a share of the ink.
    band: f32,
}

fn shape(open: f32) -> Shape {
    let open = open.clamp(0., 1.);
    let line = LINE_SHUT + (LINE_OPEN - LINE_SHUT) * open;
    // The chevron sits in the middle of the page side (inner edge 20).
    let mid = (line + 1. + 20.) / 2.;
    // Open it points at the bar (a click closes it); shut, away from it. It
    // turns over through a straight line at the halfway mark.
    let face = 2. * open - 1.;
    Shape {
        line,
        tip: mid - 1.5 * face,
        ends: mid + 1.5 * face,
        band: BAND * open,
    }
}

/// The toggle's icon at `size` in `color`: `open` says where the bar is
/// going, `mv` how it gets there. `key` names it between frames; a change of
/// `open` plays the move from its start, as the bar's own wrapper does.
pub fn icon(
    key: &str,
    edge: Edge,
    open: bool,
    mv: BarMove,
    size: Pixels,
    color: Hsla,
    t: &crate::theme::Theme,
) -> gpui::AnyElement {
    let times = BarTimes::of(t);
    let total = bar_ms(mv, open, times);
    let rest = if open { 1. } else { 0. };
    if total <= 0. {
        return glyph(edge, rest, size, color).into_any_element();
    }
    div()
        .size(size)
        .flex_none()
        .with_animation(
            SharedString::from(format!("{key}-{open}")),
            // Linear: the bar's curve is applied below, as the bar applies it.
            gpui::Animation::new(std::time::Duration::from_millis(total as u64)),
            move |d, k| {
                d.child(glyph(
                    edge,
                    bar_open_at(mv, open, k * total, times),
                    size,
                    color,
                ))
            },
        )
        .into_any_element()
}

fn glyph(edge: Edge, open: f32, size: Pixels, color: Hsla) -> impl IntoElement {
    let s = shape(open);
    gpui::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| paint(edge, s, bounds, color, window),
    )
    .size(size)
    .flex_none()
}

fn paint(edge: Edge, s: Shape, bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let size = f32::from(bounds.size.width.min(bounds.size.height));
    let scale = size / 24.;
    let sf = window.scale_factor();
    let snap = |v: Pixels| px((f32::from(v) * sf).round() / sf);
    let (ox, oy) = (snap(bounds.origin.x), snap(bounds.origin.y));
    let x_of = |x: f32| match edge {
        Edge::Left => x,
        Edge::Right => 24. - x,
    };
    let at = |x: f32, y: f32| gpui::point(ox + px(x_of(x) * scale), oy + px(y * scale));
    let u = |v: f32| px(v * scale);

    // The band: the bar's own side, faint, filling as it opens.
    if s.band > 0.001 {
        let (a, b) = (x_of(4.), x_of(s.line - 1.));
        let (x0, x1) = (a.min(b), a.max(b));
        if x1 > x0 {
            window.paint_quad(
                gpui::fill(
                    Bounds::new(
                        gpui::point(ox + u(x0), oy + u(4.)),
                        gpui::size(u(x1 - x0), u(16.)),
                    ),
                    color.opacity(color.a * s.band),
                )
                .corner_radii(u(1.)),
            );
        }
    }

    let stroke = || {
        gpui::PathBuilder::stroke(u(2.)).with_style(gpui::PathStyle::Stroke(
            StrokeOptions::default()
                .with_line_width(2. * scale)
                .with_line_cap(LineCap::Round)
                .with_line_join(LineJoin::Round),
        ))
    };
    // The frame: Lucide's rect, 18 wide with a 2 radius.
    let mut b = stroke();
    let k = 2. * 0.5523;
    b.move_to(at(5., 3.));
    b.line_to(at(19., 3.));
    b.cubic_bezier_to(at(21., 5.), at(19. + k, 3.), at(21., 5. - k));
    b.line_to(at(21., 19.));
    b.cubic_bezier_to(at(19., 21.), at(21., 19. + k), at(19. + k, 21.));
    b.line_to(at(5., 21.));
    b.cubic_bezier_to(at(3., 19.), at(5. - k, 21.), at(3., 19. + k));
    b.line_to(at(3., 5.));
    b.cubic_bezier_to(at(5., 3.), at(3., 5. - k), at(5. - k, 3.));
    b.close();
    // The divider, and the chevron.
    b.move_to(at(s.line, 3.));
    b.line_to(at(s.line, 21.));
    b.move_to(at(s.ends, 9.));
    b.line_to(at(s.tip, 12.));
    b.line_to(at(s.ends, 15.));
    if let Ok(p) = b.build() {
        window.paint_path(p, color);
    }
}

/// The toggle button for the bar on `edge`: raised while the bar is open,
/// like a selected row, its tip hidden then. The caller adds the click.
pub fn button(
    id: &'static str,
    edge: Edge,
    tip: SharedString,
    open: bool,
    mv: BarMove,
    t: &crate::theme::Theme,
) -> gpui::Stateful<gpui::Div> {
    let hover = t.colors.hover;
    let color = if open {
        t.colors.text_strong
    } else {
        t.colors.text_muted
    };
    let label = tip.clone();
    div()
        .id(id)
        .role(gpui::accesskit::Role::Button)
        .aria_label(label)
        .map(|d| super::button::reachable(d, t))
        .aria_expanded(open)
        .occlude()
        .when(!open, |d| {
            d.tooltip(move |window, cx| {
                gpui::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
            })
        })
        .size(t.size.control)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(t.radius.button)
        .cursor_pointer()
        .when(open, |d| crate::theme::selected(t, d))
        .when(!open, |d| d.hover(move |st| st.bg(hover)))
        .child(icon(id, edge, open, mv, t.size.icon, color, t))
}

#[cfg(test)]
mod tests {
    use super::{shape, LINE_OPEN, LINE_SHUT};

    #[test]
    fn the_line_and_band_follow_the_bar() {
        let (shut, open) = (shape(0.), shape(1.));
        assert_eq!((shut.line, open.line), (LINE_SHUT, LINE_OPEN));
        assert_eq!(shut.band, 0.);
        assert!(open.band > 0.);
        // In between, it is where the bar is.
        let half = shape(0.5);
        assert!((half.line - (LINE_SHUT + LINE_OPEN) / 2.).abs() < 1e-4);
    }

    #[test]
    fn the_chevron_points_the_way_a_click_moves_the_bar() {
        // Open: the tip is nearer the bar (left), so a click closes it.
        let open = shape(1.);
        assert!(open.tip < open.ends);
        // Shut: it points away, to open it.
        let shut = shape(0.);
        assert!(shut.tip > shut.ends);
        // Halfway it is a straight line, and it stays on the page side.
        let half = shape(0.5);
        assert!((half.tip - half.ends).abs() < 1e-4);
        for p in [0., 0.25, 0.5, 0.75, 1.] {
            let s = shape(p);
            assert!(s.tip.min(s.ends) > s.line + 1. && s.tip.max(s.ends) < 20.);
        }
    }
}
