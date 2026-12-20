//! The status mark: a small garnet ball inside two thin rings that turn in
//! 3D, with a bead riding each ring (a gyroscope).
//!
//! - [`Orbit::Working`] (work under way): both rings turn and both beads
//!   run, the garnet one on the outer ring, the grey one on the inner.
//! - [`Orbit::Thinking`] (reasoning): the same gyro, slower, with the
//!   garnet bead only.
//! - [`Orbit::Stopped`]: the rings and beads sink into the ball, which cools
//!   to grey, then it holds still.
//!
//! Depth is drawn, not faked with flat discs: each ring is cut into short
//! pieces and every piece, bead and the ball is painted back to front, so a
//! ring's far half passes behind the ball and its near half over it. Far
//! pieces are dimmer and smaller. The balls are shaded matte spheres lit
//! from the upper left, made at the window's own pixels (`ball_image`).
//! The layout is a pure function of time ([`pieces`]), so it is tested
//! frame by frame. Reduced motion: a still pose.

use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use gpui::{
    canvas, div, point, prelude::*, px, size, Animation, AnimationExt, AnyElement, Bounds, Corners,
    ElementId, Hsla, RenderImage, Window,
};
use lyon_tessellation::{LineCap, LineJoin, StrokeOptions};

use crate::theme::Theme;

/// What the mark says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orbit {
    Thinking,
    Working,
    Stopped,
}

impl Orbit {
    /// One full loop of its motion, in ms (the rings make one turn).
    fn lap_ms(self) -> f32 {
        match self {
            Orbit::Thinking => 7200.,
            Orbit::Working => 4800.,
            // The rings sinking in, once.
            Orbit::Stopped => 700.,
        }
    }
}

/// The ball's radius, in the mark's box (0..1).
const CORE_R: f32 = 0.15;
const BEAD_R: f32 = 0.08;
/// Below this many px the mark is too small for two rings: one ring, a
/// bigger ball and the grey bead, so it still reads as turning.
const COMPACT_PX: f32 = 18.;
const COMPACT_CORE_R: f32 = 0.19;
/// The outer and inner rings' radii.
const RING_R: [f32; 2] = [0.37, 0.27];
/// Pieces per ring.
const SEGS: usize = 48;
/// The camera's distance, in box units: nearer pieces grow, farther shrink.
const CAMERA: f32 = 4.;

/// What a piece is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// The ball in the middle.
    Core,
    /// A bead: on the outer ring (garnet) or the inner one (grey).
    Bead { outer: bool },
    /// A piece of ring from (x, y) to (x2, y2).
    Ring { x2: f32, y2: f32 },
}

/// One piece to paint: where it sits in the mark's box (0..1), its radius
/// (balls), how near it is (-1 far .. 1 near), how bright (0..1, far ones
/// dim) and how solid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub kind: Kind,
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub z: f32,
    pub light: f32,
    pub alpha: f32,
}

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

/// A point in 3D (z toward you) on the box: x, y and its growth.
fn project([x, y, z]: [f32; 3]) -> (f32, f32, f32) {
    let k = CAMERA / (CAMERA - z);
    (0.5 + x * k, 0.5 + y * k, k)
}

/// Far pieces dim: 1 near, `far` at the back.
fn light(zn: f32, far: f32) -> f32 {
    1. - (1. - far) * ((0.45 - zn) / 0.9).clamp(0., 1.)
}

/// The two rings' poses at `k` (0..1 of the loop): (tilt, spin).
fn ring_pose(i: usize, k: f32) -> (f32, f32) {
    let w = (TAU * k).sin();
    match i {
        // Seen from a little above: the near half is the lower half.
        0 => (-(0.42 + 0.22 * w), TAU * k + 0.3),
        _ => (-(0.95 - 0.25 * w), -TAU * k + 1.9),
    }
}

fn on_ring(i: usize, k: f32, angle: f32, r: f32) -> [f32; 3] {
    let (tilt, spin) = ring_pose(i, k);
    rot_z(rot_x([angle.cos() * r, 0., angle.sin() * r], tilt), spin)
}

/// Every piece of `orbit` at `ms` into its loop, back to front. For
/// `Stopped`, `ms` runs from the moment it stopped; past the lap it holds.
pub fn pieces(orbit: Orbit, ms: f32, compact: bool) -> Vec<Piece> {
    let lap = orbit.lap_ms();
    let (k, sink) = match orbit {
        Orbit::Stopped => (0.18, ease_out(ms / lap)),
        _ => ((ms / lap).rem_euclid(1.), 0.),
    };
    let keep = 1. - sink;
    let mut out = Vec::with_capacity(2 * SEGS + 3);
    if keep > 0.01 {
        let shown = if compact { 1 } else { RING_R.len() };
        for (i, &ring) in RING_R.iter().enumerate().take(shown) {
            let r = ring * (0.4 + 0.6 * keep);
            for j in 0..SEGS {
                let a0 = TAU * j as f32 / SEGS as f32;
                let a1 = TAU * (j + 1) as f32 / SEGS as f32;
                let (p0, p1) = (on_ring(i, k, a0, r), on_ring(i, k, a1, r));
                let z = (p0[2] + p1[2]) / 2. / r;
                let ((x0, y0, _), (x1, y1, _)) = (project(p0), project(p1));
                out.push(Piece {
                    kind: Kind::Ring { x2: x1, y2: y1 },
                    x: x0,
                    y: y0,
                    r: 0.,
                    z,
                    light: light(z, 0.3),
                    alpha: keep,
                });
            }
            // The beads: outer three laps a loop, inner two the other way.
            let showing = i == 0 || orbit != Orbit::Thinking;
            if showing {
                let turns = if i == 0 { 3. * k } else { -2. * k + 0.4 };
                // Small: the one bead is grey, apart from the ball's garnet.
                let outer = i == 0 && !compact;
                let p = on_ring(i, k, TAU * turns, r);
                let (x, y, g) = project(p);
                let z = p[2] / r;
                out.push(Piece {
                    kind: Kind::Bead { outer },
                    x,
                    y,
                    r: BEAD_R * g * keep,
                    // Just above its own ring's piece.
                    z: z + 0.01,
                    light: light(z, 0.5),
                    alpha: keep,
                });
            }
        }
    }
    out.push(Piece {
        kind: Kind::Core,
        x: 0.5,
        y: 0.5,
        r: if compact { COMPACT_CORE_R } else { CORE_R } * (1. + 0.25 * sink),
        z: 0.,
        light: 1.,
        alpha: 1.,
    });
    // Back to front: the far pieces first, the ball, then the near ones.
    out.sort_by(|a, b| a.z.total_cmp(&b.z));
    out
}

/// The ball's colour: the 3D pictures' garnet while working or thinking,
/// grey once stopped.
fn core_colour(orbit: Orbit, t: &Theme) -> Hsla {
    match orbit {
        Orbit::Stopped => t.colors.text_subtle,
        _ => t.extra.art_garnet,
    }
}

fn rgb_of(c: Hsla) -> [f32; 3] {
    let c = c.to_rgb();
    [c.r, c.g, c.b]
}

fn pack([r, g, b]: [f32; 3]) -> u32 {
    let q = |v: f32| (v.clamp(0., 1.) * 255. + 0.5) as u32;
    q(r) << 16 | q(g) << 8 | q(b)
}

/// A shaded ball, `d` device pixels across, in `base` lit from the upper
/// left the way the 3D pictures are: a soft fill keeps the far side in
/// colour, with a small gloss. Dimmed toward `ground` by `light` (1 = full). Straight-alpha
/// BGRA, as GPUI draws it. Made once per look and size.
pub fn ball_pixels(base: [f32; 3], ground: [f32; 3], light: f32, d: u32) -> Vec<u8> {
    let l = {
        let v = [-0.55f32, -0.65, 0.55];
        let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        [v[0] / n, v[1] / n, v[2] / n]
    };
    let h = {
        let v = [l[0], l[1], l[2] + 1.];
        let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        [v[0] / n, v[1] / n, v[2] / n]
    };
    // The pictures' soft studio light: never darker than 70% of the colour.
    const FILL: f32 = 0.1;
    let ramp = |t: f32, i: usize| {
        // The pictures' ray-marched light lands their middle tone on the
        // colour itself, a little deeper in shadow and lighter where lit.
        let (dark, mid, top) = (base[i] * 0.70, base[i], (base[i] * 1.18).min(1.));
        if t < 0.55 {
            dark + (mid - dark) * (t / 0.55)
        } else {
            mid + (top - mid) * ((t - 0.55) / 0.45)
        }
    };
    const SS: usize = 4;
    let n = d.max(1) as usize;
    let mut out = vec![0u8; n * n * 4];
    for py in 0..n {
        for px_ in 0..n {
            let (mut cov, mut acc) = (0f32, [0f32; 3]);
            for sy in 0..SS {
                for sx in 0..SS {
                    let fx = (px_ as f32 + (sx as f32 + 0.5) / SS as f32) / n as f32 * 2. - 1.;
                    let fy = (py as f32 + (sy as f32 + 0.5) / SS as f32) / n as f32 * 2. - 1.;
                    let d2 = fx * fx + fy * fy;
                    if d2 > 1. {
                        continue;
                    }
                    let nz = (1. - d2).sqrt();
                    let diff = FILL + (1. - FILL) * (fx * l[0] + fy * l[1] + nz * l[2]).max(0.).powf(0.9);
                    let spec = (fx * h[0] + fy * h[1] + nz * h[2]).max(0.).powi(60) * 0.55 * 0.9;
                    let rim = (1. - nz).powi(3) * (-(fx * l[0] + fy * l[1])).clamp(0., 1.) * 0.35;
                    for i in 0..3 {
                        let mut c = ramp(diff, i);
                        c += spec * (1. - c);
                        c += rim * base[i];
                        c = ground[i] + (c - ground[i]) * light;
                        acc[i] += c.clamp(0., 1.);
                    }
                    cov += 1.;
                }
            }
            let o = (py * n + px_) * 4;
            if cov > 0. {
                let a = cov / (SS * SS) as f32;
                let b = |v: f32| (v / cov * 255. + 0.5) as u8;
                out[o] = b(acc[2]);
                out[o + 1] = b(acc[1]);
                out[o + 2] = b(acc[0]);
                out[o + 3] = (a * 255. + 0.5) as u8;
            }
        }
    }
    out
}

/// The ball's picture, cached per colour, ground, dimming step and size.
fn ball_image(base: Hsla, ground: Hsla, light: f32, d: u32) -> Option<Arc<RenderImage>> {
    type Key = (u32, u32, u8, u32);
    static MADE: OnceLock<Mutex<HashMap<Key, Arc<RenderImage>>>> = OnceLock::new();
    let step = (light.clamp(0., 1.) * 12.).round() as u8;
    let (b, g) = (rgb_of(base), rgb_of(ground));
    let key = (pack(b), pack(g), step, d);
    let made = MADE.get_or_init(Default::default);
    if let Some(done) = made.lock().ok()?.get(&key) {
        return Some(done.clone());
    }
    let pixels = ball_pixels(b, g, f32::from(step) / 12., d);
    let buf = image::RgbaImage::from_raw(d, d, pixels)?;
    let done = Arc::new(RenderImage::new(vec![image::Frame::new(buf)]));
    made.lock().ok()?.insert(key, done.clone());
    Some(done)
}

struct Look {
    core: Hsla,
    garnet: Hsla,
    grey: Hsla,
    ground: Hsla,
    ring: Hsla,
}

fn paint(bounds: Bounds<gpui::Pixels>, list: &[Piece], look: &Look, window: &mut Window) {
    let side = f32::from(bounds.size.width.min(bounds.size.height));
    let sf = window.scale_factor();
    let snap = |v: f32| (v * sf).round() / sf;
    let (ox, oy) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    // Rings stay at least one device pixel wide, so they read when small.
    let width = (side * 0.04).max(1.0 / sf * 1.2).max(1.0);
    for p in list {
        match p.kind {
            Kind::Ring { x2, y2 } => {
                let near = (p.z + 1.) / 2.;
                let c = super::activity::blend(look.ground, look.ring, (0.18 + 0.5 * near) * p.alpha);
                let mut b = gpui::PathBuilder::stroke(px(width)).with_style(gpui::PathStyle::Stroke(
                    StrokeOptions::default()
                        .with_line_width(width)
                        .with_line_cap(LineCap::Round)
                        .with_line_join(LineJoin::Round),
                ));
                b.move_to(point(px(ox + p.x * side), px(oy + p.y * side)));
                b.line_to(point(px(ox + x2 * side), px(oy + y2 * side)));
                if let Ok(path) = b.build() {
                    window.paint_path(path, c);
                }
            }
            Kind::Core | Kind::Bead { .. } => {
                let base = match p.kind {
                    Kind::Core => look.core,
                    Kind::Bead { outer: true } => look.garnet,
                    _ => look.grey,
                };
                let d = (2. * p.r * side * sf).round().max(2.) as u32;
                let Some(image) = ball_image(base, look.ground, p.light, d) else { continue };
                let logical = d as f32 / sf;
                let x = snap(ox + p.x * side - logical / 2.);
                let y = snap(oy + p.y * side - logical / 2.);
                let at = Bounds::new(point(px(x), px(y)), size(px(logical), px(logical)));
                let _ = window.paint_image(at, at, Corners::default(), image, 0, false);
            }
        }
    }
}

fn frame(list: Vec<Piece>, look: Arc<Look>, side: f32) -> impl IntoElement {
    canvas(|_, _, _| {}, move |bounds, _, window, _| paint(bounds, &list, &look, window)).size(px(side))
}

/// The mark saying `orbit`, `side` px square, in the theme's colours; `id`
/// names its animation. A stopped mark sinks its rings in once, the first
/// time it is drawn, then holds still.
pub fn moons(t: &Theme, orbit: Orbit, side: f32, id: impl Into<ElementId>) -> AnyElement {
    let look = Arc::new(Look {
        core: core_colour(orbit, t),
        // A little lighter than the ball, so the bead stands apart from it.
        garnet: super::activity::blend(t.extra.art_garnet, gpui::white(), 0.12),
        grey: t.extra.art_grey,
        ground: t.colors.canvas,
        ring: t.extra.art_ring,
    });
    let id: ElementId = id.into();
    let lap = orbit.lap_ms();
    let compact = side < COMPACT_PX;
    let held = |ms: f32| {
        div()
            .size(px(side))
            .flex_none()
            .child(frame(pieces(orbit, ms, compact), look.clone(), side))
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
                    d.child(frame(pieces(orbit, ms, compact), look.clone(), side))
                },
            )
            .into_any_element();
    }
    let played = super::motion::played(lap as u64);
    div()
        .size(px(side))
        .flex_none()
        .with_animation(id, Animation::new(Duration::from_millis(played)).repeat(), move |d, k| {
            d.child(frame(pieces(orbit, k * lap, compact), look.clone(), side))
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beads(p: &[Piece]) -> Vec<Piece> {
        p.iter().filter(|p| matches!(p.kind, Kind::Bead { .. })).copied().collect()
    }

    fn rings(p: &[Piece]) -> Vec<Piece> {
        p.iter().filter(|p| matches!(p.kind, Kind::Ring { .. })).copied().collect()
    }

    #[test]
    fn working_has_two_beads_and_thinking_one() {
        assert_eq!(beads(&pieces(Orbit::Working, 300., false)).len(), 2);
        assert_eq!(beads(&pieces(Orbit::Thinking, 300., false)).len(), 1);
        assert_eq!(rings(&pieces(Orbit::Thinking, 300., false)).len(), 2 * SEGS);
    }

    #[test]
    fn a_small_mark_has_one_ring_and_a_grey_bead() {
        let p = pieces(Orbit::Working, 300., true);
        assert_eq!(rings(&p).len(), SEGS);
        assert_eq!(beads(&p), vec![beads(&p)[0]]);
        assert_eq!(beads(&p)[0].kind, Kind::Bead { outer: false });
    }

    #[test]
    fn everything_stays_inside_the_mark() {
        for orbit in [Orbit::Thinking, Orbit::Working, Orbit::Stopped] {
            for ms in (0..7200).step_by(41) {
                for compact in [false, true] {
                for p in pieces(orbit, ms as f32, compact) {
                    let m = 0.03; // half a ring's width at most
                    assert!(p.x - p.r >= -1e-4 && p.x + p.r <= 1. + 1e-4, "{orbit:?} {ms} {p:?}");
                    assert!(p.y - p.r >= -1e-4 && p.y + p.r <= 1. + 1e-4, "{orbit:?} {ms} {p:?}");
                    if let Kind::Ring { x2, y2 } = p.kind {
                        for v in [p.x, p.y, x2, y2] {
                            assert!(v >= m && v <= 1. - m, "{orbit:?} {ms} {p:?}");
                        }
                    }
                }
                }
            }
        }
    }

    #[test]
    fn rings_and_beads_pass_behind_the_ball_and_in_front() {
        let zs: Vec<f32> = (0..48).map(|i| beads(&pieces(Orbit::Working, i as f32 * 100., false))[0].z).collect();
        assert!(zs.iter().any(|z| *z > 0.3) && zs.iter().any(|z| *z < -0.3));
        // Painted back to front: far pieces before the ball, near ones after.
        let p = pieces(Orbit::Working, 900., false);
        let c = p.iter().position(|p| p.kind == Kind::Core).unwrap();
        assert!(p[..c].iter().all(|p| p.z <= 0.) && p[c + 1..].iter().all(|p| p.z >= 0.));
        assert!(c > 10 && c < p.len() - 10, "the ball sits between the rings' halves");
    }

    #[test]
    fn far_pieces_are_dimmer_and_smaller() {
        let mut near = None;
        let mut far = None;
        for i in 0..96 {
            let b = beads(&pieces(Orbit::Working, i as f32 * 50., false))
                .into_iter()
                .find(|b| b.kind == Kind::Bead { outer: true })
                .unwrap();
            if b.z > 0.8 {
                near = Some(b);
            }
            if b.z < -0.8 {
                far = Some(b);
            }
        }
        let (near, far) = (near.unwrap(), far.unwrap());
        assert!(near.r > far.r && near.light > far.light);
    }

    #[test]
    fn the_loop_joins_up() {
        let a = pieces(Orbit::Working, 0., false);
        let b = pieces(Orbit::Working, 4800., false);
        for (a, b) in beads(&a).iter().zip(beads(&b).iter()) {
            assert!((a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3);
        }
    }

    #[test]
    fn stopping_sinks_the_rings_then_holds() {
        assert_eq!(beads(&pieces(Orbit::Stopped, 0., false)).len(), 2);
        assert!(beads(&pieces(Orbit::Stopped, 700., false)).is_empty());
        assert!(rings(&pieces(Orbit::Stopped, 700., false)).is_empty());
        assert_eq!(pieces(Orbit::Stopped, 700., false), pieces(Orbit::Stopped, 5000., false));
    }

    #[test]
    fn a_ball_is_round_and_lit_from_the_upper_left() {
        let d = 20;
        let px = ball_pixels([0.77, 0.27, 0.45], [0., 0., 0.], 1., d);
        let at = |x: usize, y: usize| &px[(y * d as usize + x) * 4..][..4];
        assert_eq!(at(0, 0)[3], 0, "corners are clear");
        assert_eq!(at(10, 10)[3], 255, "the middle is solid");
        // BGRA: the red channel is the third.
        assert!(at(6, 6)[2] > at(14, 14)[2], "upper left is brighter than lower right");
    }

    #[test]
    fn the_far_side_keeps_its_colour_like_the_3d_pictures() {
        let d = 20;
        let base = [0.67, 0.2, 0.38];
        let px = ball_pixels(base, [0., 0., 0.], 1., d);
        // The darkest solid pixel is still well over half the colour's red,
        // as on the pictures, not the old near-black shadow.
        let darkest = (0..(d * d) as usize)
            .filter(|i| px[i * 4 + 3] == 255)
            .map(|i| px[i * 4 + 2])
            .min()
            .unwrap();
        assert!(f32::from(darkest) > base[0] * 255. * 0.5, "darkest red {darkest}");
    }

    #[test]
    fn the_dot_wears_the_3d_pictures_garnet() {
        for t in [Theme::dark(), Theme::light()] {
            for orbit in [Orbit::Working, Orbit::Thinking] {
                assert_eq!(core_colour(orbit, &t).to_rgb(), t.extra.art_garnet.to_rgb());
            }
        }
    }
}
