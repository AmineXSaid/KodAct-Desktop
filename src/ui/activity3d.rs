//! KodAct's mark in depth: the `./<` strokes (dot, slash, angle) cut as
//! three solid pieces, each moving on its own in 3D. It replaces the
//! four-dot strike mark, so no state reads as a dot spinner.
//!
//! - [`Mood::Working`] (ember): the dot orbits the slash, passing in front
//!   (it heats toward white) and behind (hidden by the slash). The slash
//!   turns on its long axis; at the end of each orbit the angle pushes
//!   forward, the act. Two orbits per lap, while the whole mark sways.
//! - [`Mood::Waiting`] (the mark's colour): the pieces at rest; the mark
//!   sways slowly and the dot breathes toward you.
//! - [`Mood::Done`]: one full turn with a small overshoot, ember cooling to
//!   ink. Plays once.
//! - [`Mood::Arriving`]: the pieces fly in from depth one after another,
//!   land white-hot and cool to the mark's colours. Plays once.
//! - [`Mood::Rest`]: a fixed three-quarter pose that shows the thickness.
//!
//! No GPU work beyond `paint_path`: each piece is the mark's polygon,
//! extruded, turned by a 3×3 matrix, projected and painted back to front.
//! The pose is a pure function of time ([`pose`]), so it is tested frame
//! by frame. Reduced motion: the rest pose, in the state's colour.

use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;
use std::time::Duration;

use gpui::{
    canvas, div, point, prelude::*, px, Animation, AnimationExt, AnyElement, Bounds, ElementId,
    Hsla, PathBuilder, Pixels, Rgba, Window,
};

use crate::theme::Theme;

/// What the mark is saying.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Working,
    Waiting,
    // Ready for the end of a turn; not placed yet.
    #[cfg_attr(not(test), allow(dead_code))]
    Done,
    /// The pieces fly in and settle: the app's opening (`intro.rs`).
    Arriving,
    Rest,
}

impl Mood {
    /// One lap of a looping mood, or the length of a one-shot.
    pub fn lap_ms(self) -> f32 {
        match self {
            Mood::Working => 4000.,
            Mood::Waiting => 3200.,
            Mood::Done => 1300.,
            Mood::Arriving => 1700.,
            Mood::Rest => 0.,
        }
    }

    fn repeats(self) -> bool {
        matches!(self, Mood::Working | Mood::Waiting)
    }
}

// ---- Geometry: the mark's strokes, in the 260×252 canvas of `kodact_mark.rs`.

const VIEW_C: [f32; 2] = [130., 126.];
/// The pieces' thickness, in mark units.
const DEPTH: f32 = 30.;
/// The camera's distance, in mark units (perspective).
const FOCAL: f32 = 1100.;
/// How much of the box the mark fills.
const FILL: f32 = 0.74;
/// The three-quarter pose every mood starts from.
const YAW: f32 = -24. * PI / 180.;
const PITCH: f32 = 12. * PI / 180.;
const DOT_C: [f32; 2] = [35., 205.];
const DOT_R: f32 = 18.;
const DOT_SEGMENTS: usize = 20;
const SLASH: [[f32; 2]; 4] = [[68., 224.], [96., 232.], [148., 22.], [120., 14.]];
const ANGLE: [[f32; 2]; 6] = [
    [114., 130.],
    [223., 22.],
    [243., 42.],
    [154., 130.],
    [243., 218.],
    [223., 238.],
];
/// Each piece turns about its own pivot.
const PIVOTS: [[f32; 2]; 3] = [DOT_C, [108., 123.], [180., 130.]];
/// The slash's long axis, bottom to top.
const SLASH_AXIS: ([f32; 2], [f32; 2]) = ([82., 228.], [134., 18.]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Piece {
    Dot = 0,
    Slash = 1,
    Angle = 2,
}

const PIECES: [Piece; 3] = [Piece::Dot, Piece::Slash, Piece::Angle];

struct Face {
    verts: Vec<[f32; 3]>,
    normal: [f32; 3],
    front: bool,
}

fn centred(p: [f32; 2]) -> [f32; 2] {
    [p[0] - VIEW_C[0], p[1] - VIEW_C[1]]
}

fn inside(pt: [f32; 2], poly: &[[f32; 2]]) -> bool {
    let mut c = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a[1] > pt[1]) != (b[1] > pt[1])
            && pt[0] < (b[0] - a[0]) * (pt[1] - a[1]) / (b[1] - a[1]) + a[0]
        {
            c = !c;
        }
        j = i;
    }
    c
}

/// A polygon extruded `DEPTH` thick: front, back and one side per edge,
/// each with its outward normal.
fn extrude(poly: &[[f32; 2]]) -> Vec<Face> {
    let p: Vec<[f32; 2]> = poly.iter().copied().map(centred).collect();
    let h = DEPTH / 2.;
    let mut faces = vec![
        Face {
            verts: p.iter().map(|q| [q[0], q[1], h]).collect(),
            normal: [0., 0., 1.],
            front: true,
        },
        Face {
            verts: p.iter().map(|q| [q[0], q[1], -h]).collect(),
            normal: [0., 0., -1.],
            front: false,
        },
    ];
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        let (ex, ey) = (b[0] - a[0], b[1] - a[1]);
        let l = (ex * ex + ey * ey).sqrt();
        let (mut nx, mut ny) = (ey / l, -ex / l);
        let probe = [(a[0] + b[0]) / 2. + nx * 0.6, (a[1] + b[1]) / 2. + ny * 0.6];
        if inside(probe, &p) {
            (nx, ny) = (-nx, -ny);
        }
        faces.push(Face {
            verts: vec![
                [a[0], a[1], h],
                [b[0], b[1], h],
                [b[0], b[1], -h],
                [a[0], a[1], -h],
            ],
            normal: [nx, ny, 0.],
            front: false,
        });
    }
    faces
}

fn solids() -> &'static [Vec<Face>; 3] {
    static S: OnceLock<[Vec<Face>; 3]> = OnceLock::new();
    S.get_or_init(|| {
        let dot: Vec<[f32; 2]> = (0..DOT_SEGMENTS)
            .map(|i| {
                let a = i as f32 / DOT_SEGMENTS as f32 * TAU;
                [DOT_C[0] + DOT_R * a.cos(), DOT_C[1] + DOT_R * a.sin()]
            })
            .collect();
        [extrude(&dot), extrude(&SLASH), extrude(&ANGLE)]
    })
}

// ---- 3×3 matrices, row-major.

type M3 = [f32; 9];
const ID: M3 = [1., 0., 0., 0., 1., 0., 0., 0., 1.];

fn mul(a: &M3, b: &M3) -> M3 {
    let mut r = [0.; 9];
    for i in 0..3 {
        for j in 0..3 {
            r[i * 3 + j] = (0..3).map(|k| a[i * 3 + k] * b[k * 3 + j]).sum();
        }
    }
    r
}

fn apply(m: &M3, v: [f32; 3]) -> [f32; 3] {
    [
        m[0] * v[0] + m[1] * v[1] + m[2] * v[2],
        m[3] * v[0] + m[4] * v[1] + m[5] * v[2],
        m[6] * v[0] + m[7] * v[1] + m[8] * v[2],
    ]
}

fn rot_x(a: f32) -> M3 {
    let (s, c) = a.sin_cos();
    [1., 0., 0., 0., c, -s, 0., s, c]
}

fn rot_y(a: f32) -> M3 {
    let (s, c) = a.sin_cos();
    [c, 0., s, 0., 1., 0., -s, 0., c]
}

fn rot_axis(u: [f32; 3], a: f32) -> M3 {
    let (s, c) = a.sin_cos();
    let t = 1. - c;
    let [x, y, z] = u;
    [
        t * x * x + c,
        t * x * y - s * z,
        t * x * z + s * y,
        t * x * y + s * z,
        t * y * y + c,
        t * y * z - s * x,
        t * x * z - s * y,
        t * y * z + s * x,
        t * z * z + c,
    ]
}

fn slash_axis() -> [f32; 3] {
    let (a, b) = SLASH_AXIS;
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = (dx * dx + dy * dy).sqrt();
    [dx / l, dy / l, 0.]
}

// ---- Easing.

fn clamp01(x: f32) -> f32 {
    x.clamp(0., 1.)
}

fn in_out_sine(x: f32) -> f32 {
    -((PI * x).cos() - 1.) / 2.
}

fn out_cubic(x: f32) -> f32 {
    1. - (1. - x).powi(3)
}

/// Out, past the mark a little, and back.
fn out_back(x: f32) -> f32 {
    let c = 1.6;
    1. + (c + 1.) * (x - 1.).powi(3) + c * (x - 1.).powi(2)
}

/// A half-sine bump from `a` to `b`, 0 outside.
fn bump(p: f32, a: f32, b: f32) -> f32 {
    if p < a || p > b {
        0.
    } else {
        (PI * (p - a) / (b - a)).sin()
    }
}

// ---- Colour.

/// The colours a mood draws with, taken from the theme.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub mark: Hsla,
    pub ink: Hsla,
    pub ember: Hsla,
    pub hot: Hsla,
    pub dark: bool,
}

impl Palette {
    pub fn of(t: &Theme) -> Self {
        Palette {
            mark: t.extra.mark_top,
            ink: t.colors.text_strong,
            ember: t.extra.live,
            hot: t.extra.white_hot,
            dark: t.is_dark,
        }
    }
}

fn mix(a: Hsla, b: Hsla, k: f32) -> Hsla {
    super::activity::blend(a, b, k)
}

fn scaled(c: Hsla, k: f32) -> Hsla {
    let r = c.to_rgb();
    Rgba {
        r: r.r * k,
        g: r.g * k,
        b: r.b * k,
        a: r.a,
    }
    .into()
}

const WHITE: Hsla = Hsla {
    h: 0.,
    s: 0.,
    l: 1.,
    a: 1.,
};

/// Light from the top left, in front.
const LIGHT: [f32; 3] = [-0.4146, -0.5429, 0.7302];

// ---- Pose.

/// One piece's place: its turn about its pivot, its shift, its opacity, its
/// colour and how hot it glows (0..1, toward `Palette::hot`).
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub turn: M3,
    pub shift: [f32; 3],
    pub alpha: f32,
    pub color: Hsla,
    pub heat: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub yaw: f32,
    pub pitch: f32,
    pub pieces: [Place; 3],
}

fn still(color: Hsla) -> Place {
    Place {
        turn: ID,
        shift: [0.; 3],
        alpha: 1.,
        color,
        heat: 0.,
    }
}

fn rest_pose(dot: Hsla, slash: Hsla, angle: Hsla) -> Pose {
    Pose {
        yaw: YAW,
        pitch: PITCH,
        pieces: [still(dot), still(slash), still(angle)],
    }
}

/// The mark in `mood`, `ms` into its lap (a one-shot holds its end).
pub fn pose(mood: Mood, ms: f32, p: &Palette) -> Pose {
    match mood {
        Mood::Rest => rest_pose(p.mark, p.ink, p.mark),
        Mood::Working => working_pose(ms, p),
        Mood::Waiting => waiting_pose(ms, p),
        Mood::Done => done_pose(ms, p),
        Mood::Arriving => arriving_pose(ms, p),
    }
}

/// The pose reduced motion shows: at rest, in the mood's colour.
pub fn still_pose(mood: Mood, p: &Palette) -> Pose {
    match mood {
        Mood::Working => rest_pose(p.ember, p.ember, p.ember),
        Mood::Done => rest_pose(p.ink, p.ink, p.ink),
        _ => rest_pose(p.mark, p.ink, p.mark),
    }
}

fn working_pose(ms: f32, p: &Palette) -> Pose {
    let orbit = 2000.;
    let k = (ms.rem_euclid(orbit)) / orbit;
    let e = in_out_sine(k);
    let th = TAU * e;
    let (d, s) = (PIVOTS[0], PIVOTS[1]);
    let v = [d[0] - s[0], d[1] - s[1]];
    let r = (v[0] * v[0] + v[1] * v[1]).sqrt() * 0.78;
    let at = [s[0] + v[0] * th.cos(), s[1] + v[1] * th.cos(), r * th.sin()];
    let push = bump(k, 0.8, 1.);
    let lap = Mood::Working.lap_ms();
    Pose {
        yaw: YAW + 12f32.to_radians() * (TAU * ms / lap).sin(),
        pitch: PITCH,
        pieces: [
            Place {
                turn: ID,
                shift: [at[0] - d[0], at[1] - d[1], at[2]],
                alpha: 1.,
                color: p.ember,
                heat: th.sin().max(0.).powi(2) * 0.85,
            },
            Place {
                turn: rot_axis(slash_axis(), PI * e),
                ..still(p.ember)
            },
            Place {
                turn: rot_y(-14f32.to_radians() * push),
                shift: [16. * push, 0., 52. * push],
                heat: push * 0.6,
                ..still(p.ember)
            },
        ],
    }
}

fn waiting_pose(ms: f32, p: &Palette) -> Pose {
    let w = TAU * ms / Mood::Waiting.lap_ms();
    Pose {
        yaw: YAW + 22f32.to_radians() * w.sin(),
        pitch: PITCH + 5f32.to_radians() * (w + 1.).sin(),
        pieces: [
            Place {
                shift: [0., 0., 16. * (2. * w).sin()],
                ..still(p.mark)
            },
            still(p.ink),
            Place {
                shift: [0., 0., 8. * (2. * w + 1.2).sin()],
                ..still(p.mark)
            },
        ],
    }
}

fn done_pose(ms: f32, p: &Palette) -> Pose {
    let x = clamp01(ms / 950.);
    let cool = clamp01((ms - 250.) / 900.);
    let c = mix(p.ember, p.ink, cool);
    let warm = (1. - cool) * 0.3;
    Pose {
        yaw: YAW + TAU * out_back(x),
        pitch: PITCH + 8f32.to_radians() * bump(x, 0., 1.),
        pieces: [
            Place {
                heat: warm,
                ..still(c)
            },
            still(c),
            Place {
                shift: [0., 0., 30. * bump(x, 0.55, 1.)],
                heat: warm,
                ..still(c)
            },
        ],
    }
}

fn arriving_pose(ms: f32, p: &Palette) -> Pose {
    // From where, turned how, and how late each piece sets off.
    let from: [([f32; 3], f32); 3] = [
        ([-210., 60., 240.], 0.),
        ([0., -60., -480.], 170.),
        ([250., 10., 170.], 340.),
    ];
    let colors = [p.mark, p.ink, p.mark];
    let mut pieces = [still(p.mark); 3];
    for i in 0..3 {
        let (shift, delay) = from[i];
        let q = 1. - out_back(clamp01((ms - delay) / 950.));
        let turn = match PIECES[i] {
            Piece::Dot => ID,
            Piece::Slash => rot_axis(slash_axis(), 3. * PI * q),
            Piece::Angle => rot_y(-85f32.to_radians() * q),
        };
        pieces[i] = Place {
            turn,
            shift: shift.map(|v| v * q),
            alpha: clamp01((ms - delay) / 220.),
            color: colors[i],
            heat: 1. - clamp01((ms - delay - 700.) / 650.),
        };
    }
    Pose {
        yaw: YAW - 50f32.to_radians() * (1. - out_cubic(clamp01(ms / 1700.))),
        pitch: PITCH,
        pieces,
    }
}

// ---- Projection and painting.

/// A face ready to paint: its depth, its corners in pixels, its colour.
pub struct Flat {
    pub depth: f32,
    #[cfg_attr(not(test), allow(dead_code))]
    pub front: bool,
    pub points: Vec<(f32, f32)>,
    pub color: Hsla,
}

/// The visible faces of `pose` in a `w`×`h` box, back to front.
pub fn project(pose: &Pose, w: f32, h: f32, p: &Palette) -> Vec<Flat> {
    let g = mul(&rot_x(pose.pitch), &rot_y(pose.yaw));
    let scale = w.min(h) * FILL / 270.;
    let mut out = Vec::with_capacity(40);
    for (i, faces) in solids().iter().enumerate() {
        let pl = &pose.pieces[i];
        if pl.alpha <= 0. {
            continue;
        }
        let pc = centred(PIVOTS[i]);
        let m = mul(&g, &pl.turn);
        let base = mix(pl.color, p.hot, pl.heat);
        let lit = mix(base, WHITE, if p.dark { 0.18 } else { 0.12 });
        let shade = scaled(base, if p.dark { 0.5 } else { 0.58 });
        for f in faces {
            let vs: Vec<[f32; 3]> = f
                .verts
                .iter()
                .map(|v| {
                    let l = apply(&pl.turn, [v[0] - pc[0], v[1] - pc[1], v[2]]);
                    apply(
                        &g,
                        [
                            l[0] + pc[0] + pl.shift[0],
                            l[1] + pc[1] + pl.shift[1],
                            l[2] + pl.shift[2],
                        ],
                    )
                })
                .collect();
            let n = apply(&m, f.normal);
            let k = 1. / vs.len() as f32;
            let c = vs.iter().fold([0.; 3], |a, v| {
                [a[0] + v[0] * k, a[1] + v[1] * k, a[2] + v[2] * k]
            });
            // Facing away from the camera at (0, 0, FOCAL): hidden.
            if n[0] * -c[0] + n[1] * -c[1] + n[2] * (FOCAL - c[2]) <= 0. {
                continue;
            }
            let lam = (n[0] * LIGHT[0] + n[1] * LIGHT[1] + n[2] * LIGHT[2]).max(0.);
            let mut color = mix(shade, lit, lam.powf(0.85));
            color.a *= pl.alpha;
            out.push(Flat {
                depth: c[2] + if f.front { 0.5 } else { 0. },
                front: f.front,
                points: vs
                    .iter()
                    .map(|v| {
                        let q = FOCAL / (FOCAL - v[2]);
                        (w / 2. + v[0] * q * scale, h / 2. + v[1] * q * scale)
                    })
                    .collect(),
                color,
            });
        }
    }
    out.sort_by(|a, b| a.depth.total_cmp(&b.depth));
    out
}

fn paint(bounds: Bounds<Pixels>, pose: &Pose, p: &Palette, window: &mut Window) {
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let o = bounds.origin;
    for f in project(pose, w, h, p) {
        let pts: Vec<_> = f
            .points
            .iter()
            .map(|&(x, y)| point(o.x + px(x), o.y + px(y)))
            .collect();
        let mut b = PathBuilder::fill();
        b.add_polygon(&pts, true);
        if let Ok(path) = b.build() {
            window.paint_path(path, f.color);
        }
    }
}

fn frame(pose: Pose, p: Palette, size: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| paint(bounds, &pose, &p, window),
    )
    .size(px(size))
}

/// The mark in `mood`, `size` px square, in the theme's colours; `id` names
/// its animation.
pub fn mark3d(t: &Theme, mood: Mood, size: f32, id: impl Into<ElementId>) -> AnyElement {
    let p = Palette::of(t);
    if super::motion::reduced_motion() || mood == Mood::Rest {
        let pose = if mood == Mood::Rest {
            pose(mood, 0., &p)
        } else {
            still_pose(mood, &p)
        };
        return div()
            .size(px(size))
            .flex_none()
            .child(frame(pose, p, size))
            .into_any_element();
    }
    let lap = mood.lap_ms();
    let anim = Animation::new(Duration::from_millis(super::motion::played(lap as u64)));
    let anim = if mood.repeats() { anim.repeat() } else { anim };
    div()
        .size(px(size))
        .flex_none()
        .with_animation(id, anim, move |d, k| {
            d.child(frame(pose(mood, k * lap, &p), p, size))
        })
        .into_any_element()
}

/// The mark in `mood` held at `ms` into it, `size` px square: for a caller
/// that drives the clock itself (the opening, `intro.rs`).
pub fn posed(t: &Theme, mood: Mood, ms: f32, size: f32) -> AnyElement {
    let p = Palette::of(t);
    div()
        .size(px(size))
        .flex_none()
        .child(frame(pose(mood, ms, &p), p, size))
        .into_any_element()
}

/// Work in progress: the orbit, in ember.
pub fn working(t: &Theme, size: f32, id: impl Into<ElementId>) -> AnyElement {
    mark3d(t, Mood::Working, size, id)
}

/// Waiting for you: the slow sway, in the mark's colour.
pub fn waiting(t: &Theme, size: f32, id: impl Into<ElementId>) -> AnyElement {
    mark3d(t, Mood::Waiting, size, id)
}

/// Work that stopped when the turn ended: the rest pose in muted ink.
pub fn cooled(t: &Theme, size: f32) -> AnyElement {
    let mut p = Palette::of(t);
    p.ink = t.colors.text_muted;
    let pose = rest_pose(p.ink, p.ink, p.ink);
    div()
        .size(px(size))
        .flex_none()
        .child(frame(pose, p, size))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pal() -> Palette {
        let c = |l| Hsla {
            h: 0.1,
            s: 0.6,
            l,
            a: 1.,
        };
        Palette {
            mark: c(0.4),
            ink: c(0.1),
            ember: c(0.5),
            hot: c(0.95),
            dark: true,
        }
    }

    fn shift(p: &Pose, i: usize) -> [f32; 3] {
        p.pieces[i].shift
    }

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3)
    }

    #[test]
    fn every_solid_is_closed_and_faces_outward() {
        for (faces, sides) in solids().iter().zip([DOT_SEGMENTS, 4, 6]) {
            assert_eq!(faces.len(), sides + 2);
            for f in faces.iter().skip(2) {
                // A side's normal points away from its piece's middle.
                let c = f
                    .verts
                    .iter()
                    .fold([0.; 2], |a, v| [a[0] + v[0] / 4., a[1] + v[1] / 4.]);
                let probe = [c[0] + f.normal[0] * 0.6, c[1] + f.normal[1] * 0.6];
                let poly: Vec<[f32; 2]> = faces[0].verts.iter().map(|v| [v[0], v[1]]).collect();
                assert!(!inside(probe, &poly));
            }
        }
    }

    #[test]
    fn head_on_only_the_fronts_show() {
        let p = pal();
        let mut pose = pose(Mood::Rest, 0., &p);
        (pose.yaw, pose.pitch) = (0., 0.);
        // Perspective shows a sliver of the sides near the edges, never a back.
        let faces = project(&pose, 100., 100., &p);
        assert!(faces.len() >= 3);
        let fronts = faces.iter().filter(|f| f.front).count();
        assert_eq!(fronts, 3);
    }

    #[test]
    fn the_dot_orbits_back_to_where_it_rests() {
        let p = pal();
        assert!(near(shift(&pose(Mood::Working, 0., &p), 0), [0.; 3]));
        assert!(near(shift(&pose(Mood::Working, 2000., &p), 0), [0.; 3]));
        // Half way round it passes behind the slash.
        let quarter = pose(Mood::Working, 1250., &p);
        assert!(shift(&quarter, 0)[2] < 0.);
        // In front, it glows.
        assert!(pose(Mood::Working, 750., &p).pieces[0].heat > 0.5);
    }

    #[test]
    fn the_angle_pushes_only_as_an_orbit_ends() {
        let p = pal();
        assert_eq!(shift(&pose(Mood::Working, 1000., &p), 2)[2], 0.);
        assert!(shift(&pose(Mood::Working, 1800., &p), 2)[2] > 40.);
    }

    #[test]
    fn one_shots_end_at_rest() {
        let p = pal();
        for mood in [Mood::Arriving, Mood::Done] {
            let end = pose(mood, mood.lap_ms() + 400., &p);
            for i in 0..3 {
                assert!(near(shift(&end, i), [0.; 3]), "{mood:?} piece {i}");
                assert!(end.pieces[i].heat < 1e-3);
                assert_eq!(end.pieces[i].alpha, 1.);
            }
            assert!(
                (end.yaw - YAW)
                    .rem_euclid(TAU)
                    .min((YAW - end.yaw).rem_euclid(TAU))
                    < 1e-3
            );
        }
    }

    #[test]
    fn arriving_pieces_come_one_after_another() {
        let p = pal();
        let early = pose(Mood::Arriving, 100., &p);
        assert!(early.pieces[0].alpha > 0.);
        assert_eq!(early.pieces[1].alpha, 0.);
        assert_eq!(early.pieces[2].alpha, 0.);
    }

    #[test]
    fn nothing_comes_close_enough_to_blow_up() {
        let p = pal();
        for mood in [Mood::Working, Mood::Waiting, Mood::Done, Mood::Arriving] {
            for i in 0..=100 {
                let ms = mood.lap_ms() * i as f32 / 100.;
                for f in project(&pose(mood, ms, &p), 20., 20., &p) {
                    for (x, y) in f.points {
                        assert!(x.is_finite() && y.is_finite());
                        assert!(
                            (-40. ..60.).contains(&x) && (-40. ..60.).contains(&y),
                            "{mood:?} at {ms}"
                        );
                    }
                }
            }
        }
    }
}
