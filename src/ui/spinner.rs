//! The turning arc on a live chat row: an open arc, three quarters of a
//! circle with round ends and no track, spinning once every 0.8 s. Waiting
//! on you, a solid dot that breathes. Reduced motion: the arc at rest.
//! Drawn as a vector path every frame, a 2px stroke as the icons.

use std::f32::consts::TAU;
use std::time::{Duration, Instant};

use gpui::{div, prelude::*, px, AnimationExt as _, AnyElement, Bounds, ElementId, Hsla, Pixels, Window};

thread_local! {
    /// One clock for every ring, so they turn together and keep turning
    /// smoothly however often the list is drawn again.
    static EPOCH: Instant = Instant::now();
}

fn clock() -> f32 {
    EPOCH.with(|e| e.elapsed().as_secs_f32())
}

/// The arc at `t` seconds: where it starts and how long it is (radians).
pub fn arc_at(t: f32) -> (f32, f32) {
    (t * TAU / 0.8, 270f32.to_radians())
}

fn paint_arc(bounds: Bounds<Pixels>, from: f32, len: f32, width: f32, color: Hsla, window: &mut Window) {
    let size = f32::from(bounds.size.width.min(bounds.size.height));
    let r = (size - width) / 2.;
    let c = (bounds.origin.x + px(size / 2.), bounds.origin.y + px(size / 2.));
    let steps = ((len / TAU) * 48.).ceil().max(2.) as usize;
    let mut b = gpui::PathBuilder::stroke(px(width)).with_style(gpui::PathStyle::Stroke(
        lyon_tessellation::StrokeOptions::default()
            .with_line_width(width)
            .with_line_cap(lyon_tessellation::LineCap::Round),
    ));
    for i in 0..=steps {
        let a = from + len * i as f32 / steps as f32;
        let p = gpui::point(c.0 + px(r * a.cos()), c.1 + px(r * a.sin()));
        if i == 0 { b.move_to(p) } else { b.line_to(p) }
    }
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn ring(size: f32, track: Hsla, arc: Option<(f32, f32)>, color: Hsla) -> impl IntoElement {
    gpui::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let w = 2.;
            if track.a > 0. {
                paint_arc(bounds, 0., TAU, w, track, window);
            }
            if let Some((from, len)) = arc {
                paint_arc(bounds, from, len, w, color, window);
            }
        },
    )
    .size(px(size))
    .flex_none()
}

/// The working ring, `size` square, turning in `color` on a faint track.
pub fn working(size: f32, color: Hsla, id: impl Into<ElementId>) -> AnyElement {
    let track = gpui::transparent_black();
    if super::motion::reduced_motion() {
        return ring(size, track, Some((-TAU / 4., 270f32.to_radians())), color).into_any_element();
    }
    div()
        .size(px(size))
        .flex_none()
        .with_animation(
            id,
            gpui::Animation::new(Duration::from_millis(800)).repeat(),
            move |d, _| d.child(ring(size, track, Some(arc_at(clock())), color)),
        )
        .into_any_element()
}

/// Waiting on you: a solid dot in `color`, a little smaller than the arc,
/// breathing in brightness.
pub fn waiting(size: f32, color: Hsla, id: impl Into<ElementId>) -> AnyElement {
    let dot = move |c: Hsla| {
        div()
            .size(px(size))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .child(div().size(px(size * 0.58)).rounded_full().bg(c))
    };
    if super::motion::reduced_motion() {
        return dot(color).into_any_element();
    }
    div()
        .size(px(size))
        .flex_none()
        .with_animation(
            id,
            gpui::Animation::new(Duration::from_secs(2)).repeat(),
            move |d, _| {
                let k = 0.6 + 0.4 * (1. + (clock() * TAU / 2.).cos()) / 2.;
                d.child(dot(color.opacity(k)))
            },
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::arc_at;
    use std::f32::consts::TAU;

    #[test]
    fn three_quarters_turning_once_every_0_8_s() {
        let (a, len) = arc_at(0.);
        let (b, _) = arc_at(0.8);
        assert!((len.to_degrees() - 270.).abs() < 1e-3);
        assert!(((b - a) - TAU).abs() < 1e-3);
    }
}
