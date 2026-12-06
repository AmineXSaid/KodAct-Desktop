//! The ring a live chat row turns: a faint track and an arc on it, in the
//! heat while a reply works; the arc both spins (one turn a second) and
//! breathes in length (40° to 270° and back), so it never looks stuck.
//! Waiting on you, the ring stands still and whole in the accent, its
//! brightness breathing slowly. Reduced motion: the arc at rest, the ring
//! steady. Drawn as a vector path every frame, a 2px stroke as the icons.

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
    let breath = (1. - (t * TAU / 1.6).cos()) / 2.; // 0..1, every 1.6 s
    let len = (40. + 230. * breath).to_radians();
    // The head runs ahead a little as the arc grows, as a drawn stroke.
    let start = t * TAU + breath * 0.6;
    (start, len)
}

fn paint_arc(bounds: Bounds<Pixels>, from: f32, len: f32, width: f32, color: Hsla, window: &mut Window) {
    let size = f32::from(bounds.size.width.min(bounds.size.height));
    let r = (size - width) / 2.;
    let c = (bounds.origin.x + px(size / 2.), bounds.origin.y + px(size / 2.));
    let steps = ((len / TAU) * 48.).ceil().max(2.) as usize;
    let mut b = gpui::PathBuilder::stroke(px(width));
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
            paint_arc(bounds, 0., TAU, w, track, window);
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
    let track = color.opacity(0.18);
    if super::motion::reduced_motion() {
        return ring(size, track, Some((-TAU / 4., 270f32.to_radians())), color).into_any_element();
    }
    div()
        .size(px(size))
        .flex_none()
        .with_animation(
            id,
            gpui::Animation::new(Duration::from_secs(1)).repeat(),
            move |d, _| d.child(ring(size, track, Some(arc_at(clock())), color)),
        )
        .into_any_element()
}

/// The waiting ring: whole and still in `color`, breathing in brightness.
pub fn waiting(size: f32, color: Hsla, id: impl Into<ElementId>) -> AnyElement {
    if super::motion::reduced_motion() {
        return ring(size, color, None, color).into_any_element();
    }
    div()
        .size(px(size))
        .flex_none()
        .with_animation(
            id,
            gpui::Animation::new(Duration::from_secs(2)).repeat(),
            move |d, _| {
                let k = 0.55 + 0.45 * (1. - (clock() * TAU / 2.).cos()) / 2.;
                d.child(ring(size, color.opacity(k), None, color))
            },
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::arc_at;

    #[test]
    fn the_arc_breathes_between_its_shortest_and_longest() {
        let lens: Vec<f32> = (0..160).map(|i| arc_at(i as f32 / 100.).1.to_degrees()).collect();
        let (lo, hi) = lens.iter().fold((f32::MAX, 0f32), |(l, h), v| (l.min(*v), h.max(*v)));
        assert!((lo - 40.).abs() < 1. && (hi - 270.).abs() < 1., "{lo}..{hi}");
    }

    #[test]
    fn it_turns_once_a_second() {
        let (a, _) = arc_at(0.);
        let (b, _) = arc_at(1.6);
        // After a whole breath (1.6 turns), the head has gone 1.6 turns on.
        assert!(((b - a) - 1.6 * std::f32::consts::TAU).abs() < 1e-3);
    }
}
