//! What KodAct is doing right now, as the working line under a reply shows
//! it: the strike mark, then the step in words ("Reading src/main.rs",
//! "Running cargo test"), how long, and how much it has written.
//!
//! The mark is KodAct's own: a solid diamond, the ◆ of KodAct's mark cut as
//! a gem (an octahedron) and lit from the top left in three tones of the
//! heat. It is worked, not spun: on each 1.2s beat a blow lands and the facet
//! facing you flashes hot, then the gem eases an eighth of a turn and holds
//! for the next blow, as a smith turns the work between strikes. Two beats
//! make a quarter turn, which brings the gem back to where it began, so the
//! loop never jumps. Drawn as vector facets every frame, crisp at any scale.
//! One mark for every kind of work; the words say which. Waiting on you it
//! stands still in the accent; cooled, still in ink; reduced motion, still
//! at a three-quarter view.

use std::time::Duration;

use gpui::{div, prelude::*, px, Animation, AnimationExt, AnyElement, ElementId, Hsla};

/// The kinds of work the working line names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Waiting,
    Thinking,
    Reading,
    Editing,
    WritingCode,
    WritingDoc,
    Running,
    Searching,
    SearchingWeb,
    Fetching,
    Agent,
    Agents,
    Tool,
    Replying,
    AwaitingYou,
    Compacting,
}

/// Two beats: a blow, a turn; a blow, a turn (a quarter turn in all).
const LAP: Duration = Duration::from_millis(2400);
/// Within a beat (0..1): the blow lands by `HIT` and is gone by `LIFT`
/// (MOTION.md's 12% and 34%); the turn runs from `TURN.0` to `TURN.1`.
const HIT: f32 = 0.12;
const LIFT: f32 = 0.34;
const TURN: (f32, f32) = (0.5, 0.95);
/// The gem's equator against its half height, and how far it leans toward
/// you, showing its crown (radians).
const GIRDLE: f32 = 0.8;
const LEAN: f32 = -0.32;
/// Where the light comes from: top left, in front (screen y runs down).
const LIGHT: [f32; 3] = [-0.48, -0.62, 0.62];

use super::motion::ease_out as out;

/// How hard the blow has landed at `h` (0..1) of a beat: 0 at rest, 1 at
/// `HIT`, back to 0 by `LIFT`.
fn struck(h: f32) -> f32 {
    if h < HIT {
        out(h / HIT)
    } else if h < LIFT {
        1. - out((h - HIT) / (LIFT - HIT))
    } else {
        0.
    }
}

/// The gem's turn (radians) and the blow at `k` (0..1) of a lap.
fn pose(k: f32) -> (f32, f32) {
    let beats = k.clamp(0., 1.) * 2.;
    let beat = beats.floor().min(1.);
    let h = beats - beat;
    let turned = super::motion::ease_move((h - TURN.0) / (TURN.1 - TURN.0));
    let eighth = std::f32::consts::FRAC_PI_4;
    (eighth * (beat + turned), struck(h))
}

type V3 = [f32; 3];

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn unit(a: V3) -> V3 {
    let l = dot(a, a).sqrt().max(1e-6);
    [a[0] / l, a[1] / l, a[2] / l]
}

/// A facet you can see: its corners on the unit canvas (x, y in -1..1,
/// y down), how much light it takes (0..1), and how squarely it faces you.
#[derive(Clone, Copy, Debug)]
struct Facet {
    corners: [(f32, f32); 3],
    light: f32,
    facing: f32,
}

/// The gem turned `turn` radians, as the facets that face you, back to
/// front. Pure: the tests hold it.
fn facets(turn: f32) -> Vec<Facet> {
    let (sl, cl) = LEAN.sin_cos();
    let lean = |p: V3| [p[0], p[1] * cl - p[2] * sl, p[1] * sl + p[2] * cl];
    let top = lean([0., -1., 0.]);
    let bottom = lean([0., 1., 0.]);
    let girdle: Vec<V3> = (0..4)
        .map(|i| {
            let a = turn + i as f32 * std::f32::consts::FRAC_PI_2;
            lean([GIRDLE * a.cos(), 0., GIRDLE * a.sin()])
        })
        .collect();
    let light = unit(LIGHT);
    let mut out = Vec::with_capacity(4);
    for i in 0..4 {
        let (a, b) = (girdle[i], girdle[(i + 1) % 4]);
        for tri in [[top, a, b], [bottom, b, a]] {
            let mut n = unit(cross(sub(tri[1], tri[0]), sub(tri[2], tri[0])));
            // Outward, whichever way the corners wind.
            let mid = [(tri[0][0] + tri[1][0] + tri[2][0]) / 3., (tri[0][1] + tri[1][1] + tri[2][1]) / 3., (tri[0][2] + tri[1][2] + tri[2][2]) / 3.];
            if dot(n, mid) < 0. {
                n = [-n[0], -n[1], -n[2]];
            }
            if n[2] <= 0.02 {
                continue;
            }
            out.push(Facet {
                corners: [(tri[0][0], tri[0][1]), (tri[1][0], tri[1][1]), (tri[2][0], tri[2][1])],
                light: dot(n, light).max(0.),
                facing: n[2],
            });
        }
    }
    out.sort_by(|a, b| a.facing.total_cmp(&b.facing));
    out
}

/// The three tones a gem is lit in: its shadow side, its body, and the
/// heat its lit facets and a blow lean toward.
#[derive(Clone, Copy)]
pub struct Tones {
    deep: Hsla,
    body: Hsla,
    hot: Hsla,
}

impl Tones {
    /// `body` with its shadow taken toward the theme's darkest ink.
    fn of(t: &crate::theme::Theme, body: Hsla, hot: Hsla) -> Tones {
        let dark = if t.is_dark { t.extra.chrome } else { t.colors.text_strong };
        Tones { deep: mix(body, dark, 0.42), body, hot }
    }
}

fn shade(tones: Tones, f: &Facet, blow: f32, front: bool) -> Hsla {
    let lit = f.light;
    let base = if lit < 0.55 {
        mix(tones.deep, tones.body, lit / 0.55)
    } else {
        mix(tones.body, tones.hot, (lit - 0.55) / 0.45 * 0.45)
    };
    mix(base, tones.hot, blow * if front { 0.85 } else { 0.25 })
}

/// Paint the gem at `turn` with the blow `blow` into `bounds`.
fn paint(bounds: gpui::Bounds<gpui::Pixels>, tones: Tones, turn: f32, blow: f32, window: &mut gpui::Window) {
    let c = bounds.center();
    let half = f32::from(bounds.size.height.min(bounds.size.width)) / 2. - 0.5;
    // The blow sets the gem down a touch: squat, a hair wider.
    let (sx, sy) = (half * (1. + 0.05 * blow), half * (1. - 0.1 * blow));
    let list = facets(turn);
    let n = list.len();
    for (i, f) in list.iter().enumerate() {
        let pts: Vec<gpui::Point<gpui::Pixels>> = f
            .corners
            .iter()
            .map(|(x, y)| gpui::point(c.x + px(x * sx), c.y + px(y * sy)))
            .collect();
        let color = shade(tones, f, blow, i + 1 == n);
        let mut fill = gpui::PathBuilder::fill();
        fill.add_polygon(&pts, true);
        if let Ok(p) = fill.build() {
            window.paint_path(p, color);
        }
        // A hair of the same colour over each edge, so neighbours meet
        // without a seam of the ground between them.
        let mut edge = gpui::PathBuilder::stroke(px(0.35));
        edge.add_polygon(&pts, true);
        if let Ok(p) = edge.build() {
            window.paint_path(p, color);
        }
    }
}

/// The gem still, at `turn`, in `tones`, `size` px square.
fn still(tones: Tones, size: f32, turn: f32) -> AnyElement {
    gpui::canvas(|_, _, _| {}, move |b, _, w, _| paint(b, tones, turn, 0., w))
        .size(px(size))
        .flex_none()
        .into_any_element()
}

/// The resting view: a three-quarter turn, two facets of each half showing.
const REST: f32 = std::f32::consts::FRAC_PI_8;

/// `a` moved `k` (0..1) of the way to `b`.
pub fn blend(a: Hsla, b: Hsla, k: f32) -> Hsla {
    mix(a, b, k)
}

fn mix(a: Hsla, b: Hsla, k: f32) -> Hsla {
    let (a, b) = (a.to_rgb(), b.to_rgb());
    let l = |x: f32, y: f32| x + (y - x) * k;
    gpui::Rgba {
        r: l(a.r, b.r),
        g: l(a.g, b.g),
        b: l(a.b, b.b),
        a: l(a.a, b.a),
    }
    .into()
}

/// The mark in the theme's heat, `size` px square: the one mark for work
/// in progress (the working line, a chat in the sidebar, a task, an agent,
/// a running step).
pub fn heat(t: &crate::theme::Theme, size: f32, id: impl Into<ElementId>) -> AnyElement {
    strike(Tones::of(t, t.heat(), t.heat_hot()), size, id)
}

/// The mark cooled: the gem at rest in ink, for work that was under way
/// when the turn ended (it says where it stopped, not that it runs).
pub fn cooled(t: &crate::theme::Theme, size: f32) -> AnyElement {
    let ink = t.colors.text_muted;
    still(Tones::of(t, ink, t.colors.text_strong), size, REST)
}

/// The mark waiting on you: the gem still, in the accent.
#[allow(dead_code)] // taken up by the permission phase
pub fn waiting(t: &crate::theme::Theme, size: f32) -> AnyElement {
    still(Tones::of(t, t.extra.accent, t.colors.text_strong), size, REST)
}

/// The worked gem in `tones`, `size` px square; `id` names its animation.
fn strike(tones: Tones, size: f32, id: impl Into<ElementId>) -> AnyElement {
    if super::motion::reduced_motion() {
        return still(tones, size, REST);
    }
    let lap = Duration::from_millis(super::motion::played(LAP.as_millis() as u64));
    div()
        .size(px(size))
        .flex_none()
        .with_animation(id, Animation::new(lap).repeat(), move |d, k| {
            let (turn, blow) = pose(k);
            d.child(
                gpui::canvas(|_, _, _| {}, move |b, _, w, _| paint(b, tones, REST + turn, blow, w))
                    .size(px(size)),
            )
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{facets, pose, struck, HIT, LIFT, REST};
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn a_beat_strikes_then_settles() {
        assert_eq!(struck(0.), 0.);
        assert!((struck(HIT) - 1.).abs() < 1e-4);
        assert!(struck(LIFT) < 1e-4 && struck(0.9) == 0.);
    }

    #[test]
    fn a_lap_is_a_quarter_turn_so_the_loop_never_jumps() {
        let (start, _) = pose(0.);
        let (end, _) = pose(0.9999);
        assert!(start.abs() < 1e-4);
        assert!((end - FRAC_PI_2).abs() < 1e-3, "{end}");
        // The gem holds still while the blow lands.
        assert_eq!(pose(0.).0, pose(LIFT / 2.).0);
    }

    #[test]
    fn the_gem_shows_its_front_lit_from_the_top_left() {
        for i in 0..16 {
            let f = facets(REST + i as f32 * 0.1);
            assert!((2..=8).contains(&f.len()), "{} facets", f.len());
            for x in &f {
                for (cx, cy) in x.corners {
                    assert!(cx.is_finite() && cy.is_finite() && cx.abs() <= 1. && cy.abs() <= 1.);
                }
            }
            // Back to front: the last facet faces you most squarely.
            assert!(f.windows(2).all(|w| w[0].facing <= w[1].facing));
        }
        // At rest the crown's upper-left facet takes the most light.
        let rest = facets(REST);
        let lit = rest.iter().max_by(|a, b| a.light.total_cmp(&b.light)).unwrap();
        let cy = lit.corners.iter().map(|c| c.1).sum::<f32>() / 3.;
        assert!(cy < 0., "the lit facet is in the crown");
    }
}
