//! A small Lottie player for exactly what the animated icons use
//! (`assets/anim/`, useAnimations, MIT; see `docs/signal-live/LOTTIE_PLAYER.md`):
//! shape layers of groups, paths (static or morphing), strokes and fills,
//! trim paths, group and layer transforms (position with spatial tangents,
//! rotation, scale, opacity), parenting, bezier and hold keyframes. Merge
//! paths are a no-op (the icons are only stroked). Anything else (masks,
//! mattes, effects, expressions, precomps, images, text) is rejected.
//!
//! Pure: no GPUI types. `sample(frame)` gives each drawn shape as cubic
//! segments in the 32-unit canvas, after every transform and trim; the
//! element (`anim_icon.rs`) draws them as vectors each frame.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use serde_json::Value;

type P2 = [f32; 2];

/// A cubic segment: start, two controls, end.
pub type Cubic = [P2; 4];

/// One shape as drawn at a frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    /// Its subpaths, each a run of cubics.
    pub paths: Vec<(Vec<Cubic>, bool)>,
    pub filled: bool,
    /// The stroke's width in canvas units, after the transforms' scale.
    pub width: f32,
    pub opacity: f32,
}

// ---- Properties -----------------------------------------------------------

#[derive(Clone, Debug)]
struct Key<T> {
    t: f32,
    s: T,
    e: Option<T>,
    /// Easing: the out tangent of this key and the in tangent of the next.
    o: P2,
    i: P2,
    hold: bool,
    /// Spatial tangents (position only): out of this key, into the next.
    to: Option<Vec<f32>>,
    ti: Option<Vec<f32>>,
}

#[derive(Clone, Debug)]
enum Value2<T> {
    Static(T),
    Keyed(Vec<Key<T>>),
}

#[derive(Clone, Debug, Default, PartialEq)]
struct PathData {
    v: Vec<P2>,
    i: Vec<P2>,
    o: Vec<P2>,
    closed: bool,
}

fn nums(v: &Value) -> Vec<f32> {
    match v {
        Value::Number(n) => vec![n.as_f64().unwrap_or(0.) as f32],
        Value::Array(a) => a.iter().flat_map(nums).collect(),
        _ => vec![],
    }
}

fn first(v: &Value) -> f32 {
    nums(v).first().copied().unwrap_or(0.)
}

fn pts(v: &Value) -> Vec<P2> {
    v.as_array()
        .map(|a| a.iter().map(|p| {
            let n = nums(p);
            [n.first().copied().unwrap_or(0.), n.get(1).copied().unwrap_or(0.)]
        }).collect())
        .unwrap_or_default()
}

fn path_data(v: &Value) -> PathData {
    // A path value comes bare or as a one-element list.
    let v = if let Some(a) = v.as_array() { a.first().unwrap_or(v) } else { v };
    PathData {
        v: pts(&v["v"]),
        i: pts(&v["i"]),
        o: pts(&v["o"]),
        closed: v["c"].as_bool().unwrap_or(false),
    }
}

fn ease(v: &Value) -> P2 {
    [first(&v["x"]), first(&v["y"])]
}

fn keyed<T>(v: &Value, conv: &dyn Fn(&Value) -> T) -> Value2<T> {
    let k = &v["k"];
    let animated = v["a"].as_i64() == Some(1)
        || k.as_array().is_some_and(|a| a.first().is_some_and(|f| f.get("t").is_some()));
    if !animated {
        return Value2::Static(conv(k));
    }
    let keys = k
        .as_array()
        .into_iter()
        .flatten()
        .map(|kf| Key {
            t: first(&kf["t"]),
            s: conv(&kf["s"]),
            e: kf.get("e").map(|e| conv(e)),
            o: if kf.get("o").is_some() { ease(&kf["o"]) } else { [0., 0.] },
            i: if kf.get("i").is_some() { ease(&kf["i"]) } else { [1., 1.] },
            hold: kf["h"].as_i64() == Some(1),
            to: kf.get("to").map(nums),
            ti: kf.get("ti").map(nums),
        })
        .collect();
    Value2::Keyed(keys)
}

fn prop(v: &Value, default: &[f32]) -> Value2<Vec<f32>> {
    if v.is_null() {
        return Value2::Static(default.to_vec());
    }
    keyed(v, &nums)
}

/// CSS-style cubic-bezier time easing: Newton (5 steps), bisection if flat.
pub fn bezier(o: P2, i: P2, x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    let (x1, y1, x2, y2) = (o[0], o[1], i[0], i[1]);
    let at = |a: f32, b: f32, t: f32| {
        let u = 1. - t;
        3. * u * u * t * a + 3. * u * t * t * b + t * t * t
    };
    let slope = |a: f32, b: f32, t: f32| {
        let u = 1. - t;
        3. * u * u * a + 6. * u * t * (b - a) + 3. * t * t * (1. - b)
    };
    let mut t = x;
    for _ in 0..5 {
        let d = slope(x1, x2, t);
        if d.abs() < 1e-6 {
            break;
        }
        t = (t - (at(x1, x2, t) - x) / d).clamp(0., 1.);
    }
    if (at(x1, x2, t) - x).abs() > 1e-4 {
        let (mut lo, mut hi) = (0_f32, 1_f32);
        for _ in 0..30 {
            t = (lo + hi) / 2.;
            if at(x1, x2, t) < x {
                lo = t;
            } else {
                hi = t;
            }
        }
    }
    at(y1, y2, t)
}

/// Where `keys` stand at `frame`: the two keys around it and the eased
/// progress between them (0 before, 1 after).
fn span<T>(keys: &[Key<T>], frame: f32) -> (usize, usize, f32) {
    if keys.len() < 2 || frame <= keys[0].t {
        return (0, 0, 0.);
    }
    for j in 0..keys.len() - 1 {
        let (a, b) = (&keys[j], &keys[j + 1]);
        if frame < b.t {
            if a.hold || b.t <= a.t {
                return (j, j, 0.);
            }
            let p = (frame - a.t) / (b.t - a.t);
            return (j, j + 1, bezier(a.o, a.i, p));
        }
    }
    let l = keys.len() - 1;
    (l, l, 0.)
}

fn lerp(a: &[f32], b: &[f32], k: f32) -> Vec<f32> {
    a.iter().zip(b.iter().chain(std::iter::repeat(&0.))).map(|(x, y)| x + (y - x) * k).collect()
}

impl Value2<Vec<f32>> {
    fn at(&self, frame: f32) -> Vec<f32> {
        match self {
            Value2::Static(v) => v.clone(),
            Value2::Keyed(keys) => {
                let (a, b, k) = span(keys, frame);
                let from = &keys[a].s;
                if a == b {
                    // Held, or past the last key (its `s`, or the one before's `e`).
                    return if a + 1 == keys.len() && from.is_empty() && a > 0 {
                        keys[a - 1].e.clone().unwrap_or_else(|| keys[a - 1].s.clone())
                    } else {
                        from.clone()
                    };
                }
                let to = keys[a].e.as_ref().filter(|e| !e.is_empty()).unwrap_or(&keys[b].s);
                // A position with spatial tangents moves on a cubic.
                if let (Some(o), Some(i)) = (&keys[a].to, &keys[a].ti) {
                    if o.iter().chain(i.iter()).any(|v| v.abs() > 1e-6) && from.len() >= 2 {
                        let c1 = lerp(from, &[0.; 3], 0.).iter().zip(o).map(|(p, t)| p + t).collect::<Vec<_>>();
                        let c2 = to.iter().zip(i).map(|(p, t)| p + t).collect::<Vec<_>>();
                        let u = 1. - k;
                        return (0..from.len().min(to.len()))
                            .map(|d| {
                                u * u * u * from[d]
                                    + 3. * u * u * k * c1.get(d).copied().unwrap_or(from[d])
                                    + 3. * u * k * k * c2.get(d).copied().unwrap_or(to[d])
                                    + k * k * k * to[d]
                            })
                            .collect();
                    }
                }
                lerp(from, to, k)
            }
        }
    }
}

impl Value2<PathData> {
    fn at(&self, frame: f32) -> PathData {
        match self {
            Value2::Static(p) => p.clone(),
            Value2::Keyed(keys) => {
                let (a, b, k) = span(keys, frame);
                let from = &keys[a].s;
                if a == b {
                    return if from.v.is_empty() && a > 0 {
                        keys[a - 1].e.clone().unwrap_or_else(|| keys[a - 1].s.clone())
                    } else {
                        from.clone()
                    };
                }
                let to = keys[a].e.as_ref().filter(|e| !e.v.is_empty()).unwrap_or(&keys[b].s);
                let mix = |x: &[P2], y: &[P2]| {
                    x.iter()
                        .zip(y)
                        .map(|(p, q)| [p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k])
                        .collect()
                };
                PathData { v: mix(&from.v, &to.v), i: mix(&from.i, &to.i), o: mix(&from.o, &to.o), closed: from.closed }
            }
        }
    }
}

// ---- The scene ------------------------------------------------------------

#[derive(Clone, Debug)]
struct Transform {
    p: Value2<Vec<f32>>,
    a: Value2<Vec<f32>>,
    s: Value2<Vec<f32>>,
    r: Value2<Vec<f32>>,
    o: Value2<Vec<f32>>,
}

impl Transform {
    fn of(v: &Value) -> Transform {
        Transform {
            p: prop(&v["p"], &[0., 0.]),
            a: prop(&v["a"], &[0., 0.]),
            s: prop(&v["s"], &[100., 100.]),
            r: prop(&v["r"], &[0.]),
            o: prop(&v["o"], &[100.]),
        }
    }

    /// translate(p) · rotate(r) · scale(s/100) · translate(−a), and opacity.
    fn at(&self, frame: f32) -> (Affine, f32) {
        let p = self.p.at(frame);
        let a = self.a.at(frame);
        let s = self.s.at(frame);
        let r = self.r.at(frame).first().copied().unwrap_or(0.).to_radians();
        let o = self.o.at(frame).first().copied().unwrap_or(100.) / 100.;
        let g = |v: &[f32], i: usize, d: f32| v.get(i).copied().unwrap_or(d);
        let m = Affine::translate(g(&p, 0, 0.), g(&p, 1, 0.))
            .then(&Affine::rotate(r))
            .then(&Affine::scale(g(&s, 0, 100.) / 100., g(&s, 1, 100.) / 100.))
            .then(&Affine::translate(-g(&a, 0, 0.), -g(&a, 1, 0.)));
        (m, o)
    }
}

#[derive(Clone, Debug)]
enum Item {
    Path(Value2<PathData>),
    Group(Vec<Item>, Transform),
    Stroke { w: Value2<Vec<f32>>, o: Value2<Vec<f32>> },
    Fill { o: Value2<Vec<f32>> },
    Trim { s: Value2<Vec<f32>>, e: Value2<Vec<f32>>, o: Value2<Vec<f32>> },
    Other,
}

fn items(list: &Value) -> Vec<Item> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|it| match it["ty"].as_str()? {
            "sh" => Some(Item::Path(keyed(&it["ks"], &path_data))),
            "gr" => {
                let inner = &it["it"];
                let tr = inner
                    .as_array()
                    .and_then(|a| a.iter().find(|x| x["ty"] == "tr"))
                    .map(Transform::of)
                    .unwrap_or_else(|| Transform::of(&Value::Null));
                Some(Item::Group(items(inner), tr))
            }
            "st" => Some(Item::Stroke { w: prop(&it["w"], &[2.]), o: prop(&it["o"], &[100.]) }),
            "fl" => Some(Item::Fill { o: prop(&it["o"], &[100.]) }),
            "tm" => Some(Item::Trim {
                s: prop(&it["s"], &[0.]),
                e: prop(&it["e"], &[100.]),
                o: prop(&it["o"], &[0.]),
            }),
            "tr" => None,
            _ => Some(Item::Other),
        })
        .collect()
}

#[derive(Clone, Debug)]
struct Layer {
    ind: i64,
    parent: Option<i64>,
    ip: f32,
    op: f32,
    ks: Transform,
    shapes: Vec<Item>,
}

/// An animation: its canvas, frames and layers.
#[derive(Clone, Debug)]
pub struct Anim {
    /// The canvas (32×32 for every icon; the tests hold it).
    #[cfg_attr(not(test), allow(dead_code))]
    pub w: f32,
    #[cfg_attr(not(test), allow(dead_code))]
    pub h: f32,
    pub ip: f32,
    pub op: f32,
    pub fr: f32,
    layers: Vec<Layer>,
}

/// What a file uses that this player doesn't play.
pub fn rejected(v: &Value) -> Vec<String> {
    let mut out = vec![];
    if v["assets"].as_array().is_some_and(|a| !a.is_empty()) {
        out.push("assets".into());
    }
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(m) => {
                for (k, x) in m {
                    match k.as_str() {
                        "masksProperties" | "ef" | "tt" | "td" | "refId" => out.push(k.clone()),
                        "x" if x.is_string() => out.push("expression".into()),
                        "ty" if x.as_i64().is_some_and(|t| t != 4) => out.push(format!("layer type {x}")),
                        _ => {}
                    }
                    walk(x, out);
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            _ => {}
        }
    }
    walk(&v["layers"], &mut out);
    out
}

impl Anim {
    pub fn parse(bytes: &[u8]) -> Option<Anim> {
        let v: Value = serde_json::from_slice(bytes).ok()?;
        debug_assert!(rejected(&v).is_empty(), "an animation uses {:?}", rejected(&v));
        let layers = v["layers"]
            .as_array()?
            .iter()
            .filter(|l| l["ty"].as_i64() == Some(4))
            .map(|l| Layer {
                ind: l["ind"].as_i64().unwrap_or(0),
                parent: l["parent"].as_i64(),
                ip: first(&l["ip"]),
                op: first(&l["op"]),
                ks: Transform::of(&l["ks"]),
                shapes: items(&l["shapes"]),
            })
            .collect();
        Some(Anim {
            w: first(&v["w"]),
            h: first(&v["h"]),
            ip: first(&v["ip"]),
            op: first(&v["op"]),
            fr: first(&v["fr"]).max(1.),
            layers,
        })
    }

    /// How long one play takes, in seconds.
    pub fn duration(&self) -> f32 {
        ((self.op - 1. - self.ip) / self.fr).max(0.)
    }

    /// Every drawn shape at `frame`, in canvas units, bottom layer first.
    pub fn sample(&self, frame: f32) -> Vec<Stroke> {
        let mut out = vec![];
        // Layers paint bottom up: the last in the list first.
        for layer in self.layers.iter().rev() {
            if frame < layer.ip || frame >= layer.op {
                continue;
            }
            let (mut m, o) = layer.ks.at(frame);
            // Parents' transforms (not their opacity), the nearest last.
            let mut parent = layer.parent;
            let mut guard = 0;
            while let Some(pi) = parent {
                let Some(p) = self.layers.iter().find(|l| l.ind == pi) else { break };
                m = p.ks.at(frame).0.then(&m);
                parent = p.parent;
                guard += 1;
                if guard > 8 {
                    break;
                }
            }
            draw(&layer.shapes, &m, o, frame, &mut out);
        }
        out
    }
}

/// The group `list` drawn with `m` and opacity `o`: its paths (and its
/// groups', for its own styles), trimmed by the trims after them, stroked
/// or filled by the styles after them.
fn draw(list: &[Item], m: &Affine, o: f32, frame: f32, out: &mut Vec<Stroke>) -> Vec<(Vec<Cubic>, bool)> {
    let mut paths: Vec<(Vec<Cubic>, bool)> = vec![];
    for item in list {
        match item {
            Item::Path(p) => {
                let d = p.at(frame);
                paths.push((cubics(&d, m), d.closed));
            }
            Item::Group(inner, tr) => {
                let (gm, go) = tr.at(frame);
                let mine = draw(inner, &m.then(&gm), o * go, frame, out);
                paths.extend(mine);
            }
            Item::Trim { s, e, o: off } => {
                let (s, e, off) = (
                    s.at(frame).first().copied().unwrap_or(0.),
                    e.at(frame).first().copied().unwrap_or(100.),
                    off.at(frame).first().copied().unwrap_or(0.),
                );
                paths = paths
                    .into_iter()
                    .filter_map(|(c, closed)| {
                        let t = trim(&c, s, e, off);
                        (!t.is_empty()).then(|| (t, closed && (e - s).abs() >= 100.))
                    })
                    .collect();
            }
            Item::Stroke { w, o: so } => {
                let width = w.at(frame).first().copied().unwrap_or(2.) * m.length_scale();
                let op = o * so.at(frame).first().copied().unwrap_or(100.) / 100.;
                if !paths.is_empty() && op > 0. {
                    out.push(Stroke { paths: paths.clone(), filled: false, width, opacity: op });
                }
            }
            Item::Fill { o: fo } => {
                let op = o * fo.at(frame).first().copied().unwrap_or(100.) / 100.;
                if !paths.is_empty() && op > 0. {
                    out.push(Stroke { paths: paths.clone(), filled: true, width: 0., opacity: op });
                }
            }
            Item::Other => {}
        }
    }
    paths
}

// ---- Geometry -------------------------------------------------------------

/// A 2D affine map: x' = a x + c y + e, y' = b x + d y + f.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine([f32; 6]);

impl Affine {
    fn translate(x: f32, y: f32) -> Affine {
        Affine([1., 0., 0., 1., x, y])
    }
    fn rotate(r: f32) -> Affine {
        let (s, c) = r.sin_cos();
        Affine([c, s, -s, c, 0., 0.])
    }
    fn scale(x: f32, y: f32) -> Affine {
        Affine([x, 0., 0., y, 0., 0.])
    }
    /// self · other: `other` applied first.
    fn then(&self, o: &Affine) -> Affine {
        let [a, b, c, d, e, f] = self.0;
        let [a2, b2, c2, d2, e2, f2] = o.0;
        Affine([
            a * a2 + c * b2,
            b * a2 + d * b2,
            a * c2 + c * d2,
            b * c2 + d * d2,
            a * e2 + c * f2 + e,
            b * e2 + d * f2 + f,
        ])
    }
    fn apply(&self, p: P2) -> P2 {
        let [a, b, c, d, e, f] = self.0;
        [a * p[0] + c * p[1] + e, b * p[0] + d * p[1] + f]
    }
    /// How much it scales lengths, on average.
    fn length_scale(&self) -> f32 {
        let [a, b, c, d, ..] = self.0;
        (a * d - b * c).abs().sqrt()
    }
}

fn cubics(p: &PathData, m: &Affine) -> Vec<Cubic> {
    let n = p.v.len();
    let segs = if p.closed { n } else { n.saturating_sub(1) };
    let at = |v: &Vec<P2>, k: usize| v.get(k).copied().unwrap_or([0., 0.]);
    (0..segs)
        .map(|k| {
            let j = (k + 1) % n;
            let (a, b) = (p.v[k], p.v[j]);
            let (o, i) = (at(&p.o, k), at(&p.i, j));
            [
                m.apply(a),
                m.apply([a[0] + o[0], a[1] + o[1]]),
                m.apply([b[0] + i[0], b[1] + i[1]]),
                m.apply(b),
            ]
        })
        .collect()
}

fn point(c: &Cubic, t: f32) -> P2 {
    let u = 1. - t;
    let w = [u * u * u, 3. * u * u * t, 3. * u * t * t, t * t * t];
    [
        c.iter().zip(w).map(|(p, w)| p[0] * w).sum(),
        c.iter().zip(w).map(|(p, w)| p[1] * w).sum(),
    ]
}

/// A cubic's length, flattened into 16 pieces.
fn length(c: &Cubic) -> f32 {
    let mut l = 0.;
    let mut prev = c[0];
    for k in 1..=16 {
        let p = point(c, k as f32 / 16.);
        l += ((p[0] - prev[0]).powi(2) + (p[1] - prev[1]).powi(2)).sqrt();
        prev = p;
    }
    l
}

/// The part of `c` from `t0` to `t1` (de Casteljau).
fn part(c: &Cubic, t0: f32, t1: f32) -> Cubic {
    let split = |c: &Cubic, t: f32| -> (Cubic, Cubic) {
        let l = |a: P2, b: P2| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let (p01, p12, p23) = (l(c[0], c[1]), l(c[1], c[2]), l(c[2], c[3]));
        let (p012, p123) = (l(p01, p12), l(p12, p23));
        let p = l(p012, p123);
        ([c[0], p01, p012, p], [p, p123, p23, c[3]])
    };
    let (_, right) = split(c, t0);
    if t1 >= 1. {
        return right;
    }
    let t = if t0 >= 1. { 0. } else { (t1 - t0) / (1. - t0) };
    split(&right, t).0
}

/// The path kept between `s`% and `e`% of its length (offset `off`°).
pub fn trim(path: &[Cubic], s: f32, e: f32, off: f32) -> Vec<Cubic> {
    let (mut s, mut e) = (s.clamp(0., 100.) / 100., e.clamp(0., 100.) / 100.);
    if s > e {
        std::mem::swap(&mut s, &mut e);
    }
    let shift = off / 360.;
    if (e - s) >= 1. - 1e-6 {
        return path.to_vec();
    }
    if (e - s) <= 1e-6 {
        return vec![];
    }
    // An offset turns the window round the path; one that wraps past the
    // end is two pieces. With none, 0..1 stays as it is (1 is the end).
    let (s, e) = if shift.abs() > 1e-6 {
        ((s + shift).rem_euclid(1.), (e + shift).rem_euclid(1.))
    } else {
        (s, e)
    };
    if e < s {
        let mut a = trim(path, s * 100., 100., 0.);
        a.extend(trim(path, 0., e * 100., 0.));
        return a;
    }
    let lens: Vec<f32> = path.iter().map(length).collect();
    let total: f32 = lens.iter().sum::<f32>().max(1e-6);
    let (from, to) = (s * total, e * total);
    let mut out = vec![];
    let mut at = 0.;
    for (c, l) in path.iter().zip(&lens) {
        let (a, b) = (at, at + l);
        at = b;
        if b <= from || a >= to || *l <= 1e-6 {
            continue;
        }
        let t0 = ((from - a) / l).clamp(0., 1.);
        let t1 = ((to - a) / l).clamp(0., 1.);
        out.push(part(c, t0, t1));
    }
    out
}

// ---- The icons ------------------------------------------------------------

/// The animation named `name` (`assets/anim/<name>.json`), parsed once.
pub fn get(name: &str) -> Option<Arc<Anim>> {
    static CACHE: OnceLock<HashMap<&'static str, Arc<Anim>>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            crate::assets::ANIMS
                .iter()
                .filter_map(|(n, bytes)| Some((*n, Arc::new(Anim::parse(bytes)?))))
                .collect()
        })
        .get(name)
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(strokes: &[Stroke]) -> [f32; 4] {
        let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for s in strokes {
            for (path, _) in &s.paths {
                for c in path {
                    for k in 0..=8 {
                        let p = point(c, k as f32 / 8.);
                        b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
                    }
                }
            }
        }
        b
    }

    #[test]
    fn every_icon_parses_and_uses_nothing_it_cannot_play() {
        assert_eq!(crate::assets::ANIMS.len(), 25);
        for (name, bytes) in crate::assets::ANIMS {
            let v: Value = serde_json::from_slice(bytes).unwrap();
            assert!(rejected(&v).is_empty(), "{name}: {:?}", rejected(&v));
            let a = Anim::parse(bytes).unwrap_or_else(|| panic!("{name} parses"));
            assert_eq!((a.w, a.h), (32., 32.), "{name}");
            assert!(get(name).is_some());
        }
    }

    #[test]
    fn first_and_last_frames_are_finite() {
        for (name, _) in crate::assets::ANIMS {
            let a = get(name).unwrap();
            for frame in [a.ip, a.op - 1., (a.ip + a.op) / 2.] {
                for s in a.sample(frame) {
                    assert!(s.width.is_finite() && s.opacity.is_finite(), "{name}");
                    for (path, _) in &s.paths {
                        for c in path {
                            assert!(c.iter().all(|p| p[0].is_finite() && p[1].is_finite()), "{name} at {frame}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_linear_key_eases_linearly() {
        for i in 0..=20 {
            let x = i as f32 / 20.;
            assert!((bezier([0., 0.], [1., 1.], x) - x).abs() < 1e-4);
        }
    }

    #[test]
    fn trim_keeps_all_or_nothing_at_its_ends() {
        let line: Vec<Cubic> = vec![[[0., 0.], [1., 0.], [2., 0.], [3., 0.]], [[3., 0.], [4., 0.], [5., 0.], [6., 0.]]];
        assert_eq!(trim(&line, 0., 100., 0.), line);
        assert!(trim(&line, 50., 50., 0.).is_empty());
        // Half: it ends at the middle.
        let half = trim(&line, 0., 50., 0.);
        let end = half.last().unwrap()[3];
        assert!((end[0] - 3.).abs() < 0.05, "{end:?}");
    }

    #[test]
    fn the_settings_gear_sits_on_lucides_grid() {
        // The app's static gear (`icons/settings.svg`, today's Lucide) spans
        // about (1.9, 1.8)–(22.1, 22.2) of the 24 grid: 5.9..26.1 in the 32
        // canvas. useAnimations drew an older Lucide gear, a little wider
        // (5..27): the same centre, each edge within a unit.
        let a = get("settings").unwrap();
        let b = bounds(&a.sample(a.ip));
        let centre = [(b[0] + b[2]) / 2., (b[1] + b[3]) / 2.];
        assert!((centre[0] - 16.).abs() < 0.1 && (centre[1] - 16.).abs() < 0.1, "{b:?}");
        for (got, want) in b.iter().zip([5.9, 5.8, 26.1, 26.2]) {
            assert!((got - want).abs() < 1., "{b:?}");
        }
    }

    #[test]
    fn the_check_draws_in_over_its_frames() {
        // Golden: frame 0 nothing (trimmed to nothing), half drawn by frame
        // 10, the whole check by 44, ending on the static check's corner.
        let a = get("check").unwrap();
        assert!(a.sample(0.).is_empty() || a.sample(0.).iter().all(|s| s.opacity == 0. || s.paths.is_empty()));
        let mid = bounds(&a.sample(10.));
        let end = bounds(&a.sample(44.));
        assert!(mid[2] - mid[0] < end[2] - end[0] + 1e-3);
        for (got, want) in end.iter().zip([8.0, 10.0, 24.0, 21.0]) {
            assert!((got - want).abs() < 0.6, "{end:?}");
        }
    }
}
