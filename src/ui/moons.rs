//! The status mark: a lit sphere and its moons, moving in 3D.
//!
//! - [`Orbit::Thinking`] (`thought`, the reasoning sky): one moon circles
//!   slowly on a tilted orbit, passing behind the sphere, which breathes.
//! - [`Orbit::Working`] (`working`, the blue of work under way): three moons
//!   orbit fast on three planes, like an atom.
//! - [`Orbit::Stopped`] (`text_subtle`): the moons sink into the sphere,
//!   which cools to grey, then it holds still.
//!
//! Each body is a disc painted back to front: a moon behind the sphere is
//! hidden by it, one in front passes over it, and nearer moons are larger
//! and brighter. The sphere is lit from the upper left by a smaller, paler
//! disc. The layout is a pure function of time ([`bodies`]), so it is
//! tested frame by frame. Reduced motion: a still pose in the state's
//! colour.

use std::f32::consts::TAU;
use std::time::Duration;

use gpui::{
    canvas, div, fill, point, prelude::*, px, size, Animation, AnimationExt, AnyElement, Bounds,
    ElementId, Hsla, Window,
};

use crate::theme::Theme;

/// What the mark says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orbit {
    Thinking,
    Working,
    Stopped,
}

impl Orbit {
    /// One lap of its motion, in ms.
    fn lap_ms(self) -> f32 {
        match self {
            Orbit::Thinking => 2600.,
            Orbit::Working => 1100.,
            // The moons sinking in, once.
            Orbit::Stopped => 700.,
        }
    }

    fn moons(self) -> usize {
        match self {
            Orbit::Thinking => 1,
            Orbit::Working | Orbit::Stopped => 3,
        }
    }
}

/// One disc to paint: its centre and radius in the mark's box (0..1), how
/// far back it sits (-1 near .. 1 far), its light (0..1) and opacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub z: f32,
    /// The sphere (lit) or a moon.
    pub sphere: bool,
    pub alpha: f32,
}

const SPHERE_R: f32 = 0.24;
const MOON_R: f32 = 0.1;
const ORBIT_R: f32 = 0.32;
/// How much nearer bodies grow, and farther ones shrink.
const DEPTH: f32 = 0.18;

fn rot_x([x, y, z]: [f32; 3], a: f32) -> [f32; 3] {
    let (s, c) = a.sin_cos();
    [x, y * c - z * s, y * s + z * c]
}

fn rot_z([x, y, z]: [f32; 3], a: f32) -> [f32; 3] {
    let (s, c) = a.sin_cos();
    [x * c - y * s, x * s + y * c, z]
}

fn ease_out(k: f32) -> f32 {
    1. - (1. - k.clamp(0., 1.)).powi(3)
}

/// The bodies of `orbit` at `ms` into its lap, back to front. For
/// `Stopped`, `ms` runs from the moment it stopped; past the lap it holds.
pub fn bodies(orbit: Orbit, ms: f32) -> Vec<Body> {
    let lap = orbit.lap_ms();
    let (k, sink) = match orbit {
        Orbit::Stopped => (0.18, ease_out(ms / lap)),
        _ => ((ms / lap).rem_euclid(1.), 0.),
    };
    let breathe = match orbit {
        Orbit::Thinking => 1. + 0.05 * (ms / lap * TAU * 2.).sin(),
        _ => 1.,
    };
    let n = orbit.moons();
    let mut out: Vec<Body> = (0..n)
        .map(|i| {
            let a = TAU * (k + i as f32 / n as f32);
            let r = ORBIT_R * (1. - sink);
            let p = [a.cos() * r, 0., a.sin() * r];
            // Each moon on its own plane: tilted toward you, turned about
            // the line of sight.
            let p = rot_z(rot_x(p, 1.05 + i as f32 * 1.05), 0.45 + i as f32 * 0.8);
            let z = p[2] / ORBIT_R;
            let grow = 1. - z * DEPTH;
            Body {
                x: 0.5 + p[0] * grow,
                y: 0.5 - p[1] * grow,
                r: MOON_R * grow * (1. - sink),
                z,
                sphere: false,
                alpha: if z > 0. { 0.6 } else { 1. } * (1. - sink),
            }
        })
        .filter(|b| b.r > 0.004)
        .collect();
    out.push(Body {
        x: 0.5,
        y: 0.5,
        r: SPHERE_R * breathe,
        z: 0.,
        sphere: true,
        alpha: 1.,
    });
    // Back to front: the far moons first, the sphere, then the near ones.
    out.sort_by(|a, b| b.z.total_cmp(&a.z));
    out
}

/// The state's colour in the theme.
fn colour(orbit: Orbit, t: &Theme) -> Hsla {
    match orbit {
        Orbit::Thinking => t.extra.thought,
        Orbit::Working => t.extra.working,
        Orbit::Stopped => t.colors.text_subtle,
    }
}

/// `base` toward white by `k`.
fn lighter(base: Hsla, k: f32) -> Hsla {
    Hsla {
        l: base.l + (1. - base.l) * k,
        s: base.s * (1. - k * 0.4),
        ..base
    }
}

fn disc(window: &mut Window, o: gpui::Point<gpui::Pixels>, side: f32, cx: f32, cy: f32, r: f32, c: Hsla) {
    let (x, y, r) = (cx * side, cy * side, r * side);
    window.paint_quad(
        fill(
            Bounds::new(point(o.x + px(x - r), o.y + px(y - r)), size(px(2. * r), px(2. * r))),
            c,
        )
        .corner_radii(px(r)),
    );
}

fn paint(bounds: Bounds<gpui::Pixels>, list: &[Body], base: Hsla, still: bool, window: &mut Window) {
    let side = f32::from(bounds.size.width.min(bounds.size.height));
    let o = bounds.origin;
    for b in list {
        if b.sphere {
            // The sphere: its body, then light from the upper left.
            let body = if still { base.opacity(0.85) } else { base };
            disc(window, o, side, b.x, b.y, b.r, body);
            disc(
                window,
                o,
                side,
                b.x - b.r * 0.22,
                b.y - b.r * 0.26,
                b.r * 0.58,
                lighter(base, 0.35).opacity(0.75),
            );
            disc(
                window,
                o,
                side,
                b.x - b.r * 0.36,
                b.y - b.r * 0.4,
                b.r * 0.22,
                lighter(base, 0.8).opacity(0.85),
            );
        } else {
            // A moon: brighter when near.
            let lit = lighter(base, if b.z < 0. { 0.3 } else { 0. });
            disc(window, o, side, b.x, b.y, b.r, lit.opacity(b.alpha));
        }
    }
}

fn frame(list: Vec<Body>, base: Hsla, still: bool, side: f32) -> impl IntoElement {
    canvas(|_, _, _| {}, move |bounds, _, window, _| paint(bounds, &list, base, still, window))
        .size(px(side))
}

/// The mark saying `orbit`, `side` px square, in the theme's colours; `id`
/// names its animation. A stopped mark sinks its moons in once, the first
/// time it is drawn, then holds still.
pub fn moons(t: &Theme, orbit: Orbit, side: f32, id: impl Into<ElementId>) -> AnyElement {
    let base = colour(orbit, t);
    let id: ElementId = id.into();
    let lap = orbit.lap_ms();
    let held = |ms: f32| {
        div()
            .size(px(side))
            .flex_none()
            .child(frame(bodies(orbit, ms), base, orbit == Orbit::Stopped, side))
            .into_any_element()
    };
    if super::motion::reduced_motion() {
        return held(if orbit == Orbit::Stopped { lap } else { lap * 0.15 });
    }
    if orbit == Orbit::Stopped {
        // Only a mark seen stopping sinks; one already stopped is still.
        let Some(at) = super::motion::first_seen(&format!("moons-{id}"), lap as u64) else {
            return held(lap);
        };
        let gone = at.elapsed().as_millis() as f32;
        let left = (super::motion::played(lap as u64) as f32 - gone).max(1.);
        return div()
            .size(px(side))
            .flex_none()
            .with_animation(
                id,
                Animation::new(Duration::from_millis(left as u64)),
                move |d, k| {
                    let ms = (gone + k * left) / super::motion::played(lap as u64).max(1) as f32 * lap;
                    d.child(frame(bodies(orbit, ms), base, true, side))
                },
            )
            .into_any_element();
    }
    let played = super::motion::played(lap as u64);
    div()
        .size(px(side))
        .flex_none()
        .with_animation(id, Animation::new(Duration::from_millis(played)).repeat(), move |d, k| {
            d.child(frame(bodies(orbit, k * lap), base, false, side))
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moons_of(b: &[Body]) -> Vec<Body> {
        b.iter().filter(|b| !b.sphere).copied().collect()
    }

    #[test]
    fn thinking_has_one_moon_and_working_three() {
        assert_eq!(moons_of(&bodies(Orbit::Thinking, 300.)).len(), 1);
        assert_eq!(moons_of(&bodies(Orbit::Working, 300.)).len(), 3);
    }

    #[test]
    fn everything_stays_inside_the_mark() {
        for orbit in [Orbit::Thinking, Orbit::Working, Orbit::Stopped] {
            for ms in (0..2600).step_by(37) {
                for b in bodies(orbit, ms as f32) {
                    assert!(b.x - b.r >= 0. && b.x + b.r <= 1., "{orbit:?} {ms} {b:?}");
                    assert!(b.y - b.r >= 0. && b.y + b.r <= 1., "{orbit:?} {ms} {b:?}");
                }
            }
        }
    }

    #[test]
    fn a_moon_passes_behind_the_sphere_and_in_front() {
        let zs: Vec<f32> = (0..26)
            .map(|i| moons_of(&bodies(Orbit::Thinking, i as f32 * 100.))[0].z)
            .collect();
        assert!(zs.iter().any(|z| *z > 0.3) && zs.iter().any(|z| *z < -0.3));
        // Painted back to front: a far moon before the sphere, a near one after.
        let b = bodies(Orbit::Working, 200.);
        let s = b.iter().position(|b| b.sphere).unwrap();
        assert!(b[..s].iter().all(|m| m.z >= 0.) && b[s + 1..].iter().all(|m| m.z <= 0.));
    }

    #[test]
    fn nearer_moons_are_bigger() {
        let b = moons_of(&bodies(Orbit::Working, 450.));
        let (near, far) = b.iter().fold((b[0], b[0]), |(n, f), m| {
            (if m.z < n.z { *m } else { n }, if m.z > f.z { *m } else { f })
        });
        assert!(near.r > far.r);
    }

    #[test]
    fn stopping_sinks_the_moons_then_holds() {
        assert_eq!(moons_of(&bodies(Orbit::Stopped, 0.)).len(), 3);
        assert!(moons_of(&bodies(Orbit::Stopped, 700.)).is_empty());
        assert_eq!(bodies(Orbit::Stopped, 700.), bodies(Orbit::Stopped, 5000.));
    }
}
