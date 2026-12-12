//! The turning arc on a live chat row: an open arc, three quarters of a
//! circle with round ends and no track, spinning smoothly per `MotionTokens`.
//! Reduced motion: the arc at rest. Drawn as a vector path every frame.

use std::f32::consts::TAU;
use std::time::{Duration, Instant};

use gpui::{div, prelude::*, px, AnimationExt as _, AnyElement, Bounds, ElementId, Hsla, Pixels, Window};

use crate::theme::{MotionTokens, Theme};

thread_local! {
    /// One clock for every ring, so they turn together and keep turning
    /// smoothly however often the list is drawn again.
    static EPOCH: Instant = Instant::now();
}

fn clock() -> f32 {
    EPOCH.with(|e| e.elapsed().as_secs_f32())
}

/// The arc at `t` seconds for a given `period_secs` per revolution.
pub fn arc_at_period(t: f32, period_secs: f32) -> (f32, f32) {
    let period = period_secs.max(0.1);
    (t * TAU / period, 270f32.to_radians())
}

/// The arc at `t` seconds using `MotionTokens::DEFAULT_SPIN_MS`.
pub fn arc_at(t: f32) -> (f32, f32) {
    arc_at_period(t, MotionTokens::DEFAULT_SPIN_MS as f32 / 1000.)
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

fn ring(size: f32, stroke: f32, track: Hsla, arc: Option<(f32, f32)>, color: Hsla) -> impl IntoElement {
    gpui::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            if track.a > 0. {
                paint_arc(bounds, 0., TAU, stroke, track, window);
            }
            if let Some((from, len)) = arc {
                paint_arc(bounds, from, len, stroke, color, window);
            }
        },
    )
    .size(px(size))
    .flex_none()
}

/// Current spinning frame of the 12px step spinner arc for smooth crossfade out.
pub fn step_spinner_frame(t: &Theme) -> AnyElement {
    let size = t.size.step_spinner;
    let stroke = t.size.step_spinner_stroke;
    let period_s = (t.motion.step_spinner_ms as f32 / 1000.).max(0.1);
    let color = t.colors.text_muted;
    let track = gpui::transparent_black();
    let arc = if super::motion::reduced_motion() {
        (-TAU / 4., 270f32.to_radians())
    } else {
        arc_at_period(clock(), period_s)
    };
    ring(size, stroke, track, Some(arc), color).into_any_element()
}

/// Step activity spinner: 12px arc, 1.5px stroke, muted text (#a1a1a1), 900ms per turn.
pub fn step_spinner(t: &Theme, id: impl Into<ElementId>) -> AnyElement {
    let size = t.size.step_spinner;
    let stroke = t.size.step_spinner_stroke;
    let period_ms = t.motion.step_spinner_ms;
    let period_s = period_ms as f32 / 1000.;
    let color = t.colors.text_muted;
    let track = gpui::transparent_black();
    if super::motion::reduced_motion() {
        return ring(size, stroke, track, Some((-TAU / 4., 270f32.to_radians())), color).into_any_element();
    }
    div()
        .size(px(size))
        .flex_none()
        .with_animation(
            id,
            gpui::Animation::new(Duration::from_millis(period_ms)).repeat(),
            move |d, _| d.child(ring(size, stroke, track, Some(arc_at_period(clock(), period_s)), color)),
        )
        .into_any_element()
}

/// The working ring, `size` square, turning in `color` on a faint track.
pub fn working(size: f32, color: Hsla, id: impl Into<ElementId>) -> AnyElement {
    let track = gpui::transparent_black();
    let period_ms = MotionTokens::DEFAULT_SPIN_MS;
    if super::motion::reduced_motion() {
        return ring(size, 2., track, Some((-TAU / 4., 270f32.to_radians())), color).into_any_element();
    }
    div()
        .size(px(size))
        .flex_none()
        .with_animation(
            id,
            gpui::Animation::new(Duration::from_millis(period_ms)).repeat(),
            move |d, _| d.child(ring(size, 2., track, Some(arc_at(clock())), color)),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{arc_at, arc_at_period};
    use std::f32::consts::TAU;

    #[test]
    fn three_quarters_turning_once_per_900ms_period() {
        let (a, len) = arc_at(0.);
        let (b, _) = arc_at(0.9);
        assert!((len.to_degrees() - 270.).abs() < 1e-3);
        assert!(((b - a) - TAU).abs() < 1e-3);

        let (c, _) = arc_at_period(0.45, 0.9);
        assert!(((c - a) - TAU / 2.).abs() < 1e-3);
    }
}
