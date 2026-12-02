//! An animated icon (`lottie.rs`), drawn like the static Lucide icons: the
//! icon's 24-unit grid on the element's size, a 2px stroke at that size
//! with round caps and joins, in the text colour it is given. Vector paths
//! drawn every frame at the window's scale factor, never a cached bitmap;
//! the element's origin snapped to a whole device pixel, as the others.
//!
//! How it plays (MOTION.md, "Animated icons"):
//! - [`Play::Hold`]: forward while `on` (hovered, focused, a toggle that is
//!   on), backward when it turns off, from wherever it had got to.
//! - [`Play::Replay`]: once from the start each time `n` changes (a hover,
//!   a click, a card arriving); `first` plays it on first sight too.
//!
//! It asks for frames only while it moves. Reduced motion: the resting
//! frame (the start; the end for an icon that is on, or after a one-shot).
//! The host passes its hover state down: the icon never takes the mouse.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{div, prelude::*, px, AnimationExt as _, AnyElement, Bounds, Hsla, Pixels, SharedString, Window};
use lyon_tessellation::{LineCap, LineJoin, StrokeOptions};

use super::lottie::Anim;

/// How an icon plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Play {
    Hold { on: bool },
    Replay { n: u64, first: bool },
}

#[derive(Clone, Copy, Debug)]
struct Run {
    /// Hold: the target; Replay: the counter.
    want: u64,
    since: Instant,
    /// Where it was (0..1) when it set off.
    from: f32,
}

thread_local! {
    static RUNS: RefCell<HashMap<String, Run>> = RefCell::new(HashMap::new());
    static HOVER: RefCell<std::collections::HashSet<String>> = RefCell::new(Default::default());
    static ENTERS: RefCell<HashMap<String, u64>> = RefCell::new(HashMap::new());
}

/// How many times the host has been hovered: a hover-replay icon plays on
/// each new one.
pub fn hovers(key: &str) -> u64 {
    ENTERS.with(|e| e.borrow().get(key).copied().unwrap_or(0))
}

/// The host is hovered (as `track` last heard).
pub fn hovered(key: &str) -> bool {
    HOVER.with(|h| h.borrow().contains(key))
}

/// The host's `on_hover`: notes it and draws the window again, so the icon
/// under it plays.
pub fn track(key: impl Into<String>) -> impl Fn(&bool, &mut Window, &mut gpui::App) + 'static {
    let key = key.into();
    move |on, window, _| {
        HOVER.with(|h| {
            let mut h = h.borrow_mut();
            if *on {
                if h.insert(key.clone()) {
                    ENTERS.with(|e| *e.borrow_mut().entry(key.clone()).or_insert(0) += 1);
                }
            } else {
                h.remove(&key);
            }
        });
        window.refresh();
    }
}

/// Forget an icon's run, so it plays afresh the next time it shows (an
/// inbox opened again, a pill shown again).
pub fn forget(key: &str) {
    RUNS.with(|m| {
        m.borrow_mut().remove(key);
    });
}

/// Where a run stands at `now` (0..1), and whether it still moves.
fn progress(play: Play, run: &Run, dur: f32, now: Instant) -> (f32, bool) {
    let t = if dur <= 0. { 1. } else { now.duration_since(run.since).as_secs_f32() / dur };
    match play {
        Play::Hold { on } => {
            let to = if on { 1. } else { 0. };
            let p = if on { (run.from + t).min(1.) } else { (run.from - t).max(0.) };
            (p, (p - to).abs() > 1e-4)
        }
        Play::Replay { .. } => (t.min(1.), t < 1.),
    }
}

/// The frame an icon rests on: its first, unless that draws nothing (a
/// check that draws itself in), then its last.
fn rest(a: &Anim, done: bool) -> f32 {
    if done || a.sample(a.ip).is_empty() {
        a.op - 1.
    } else {
        a.ip
    }
}

/// The animation that stands for a static Lucide icon's path, when the
/// table in LOTTIE_PLAYER.md gives it one ("icons/layers.svg" is "layers").
pub fn for_icon(path: &str) -> Option<&'static str> {
    let name = path.rsplit('/').next()?.strip_suffix(".svg")?;
    let anim = match name {
        "layers" | "layers-2" => "layers",
        "list" | "list-checks" | "list-todo" => "list",
        "file" | "file-text" => "file",
        "globe" => "globe",
        "folder" => "folder",
        "terminal" | "square-terminal" => "terminal",
        "share" | "share-2" => "share",
        "settings" => "settings",
        "trash" | "trash-2" => "trash",
        "git-pull-request" => "pull-request",
        "sun" => "sun",
        "moon" => "moon",
        "tag" => "tag",
        "maximize" | "maximize-2" => "maximize",
        "panel-right" | "panel-left" => "sidebar",
        _ => return None,
    };
    super::lottie::get(anim).is_some().then_some(anim)
}

/// The icon `name` (`assets/anim/<name>.json`) at `size` in `color`; `key`
/// keeps its place between frames (one per icon on screen).
pub fn anim_icon(name: &str, key: impl Into<SharedString>, size: Pixels, color: Hsla, play: Play) -> AnyElement {
    let key: SharedString = key.into();
    let Some(anim) = super::lottie::get(name) else {
        return div().size(size).flex_none().into_any_element();
    };
    let dur = super::motion::played((anim.duration() * 1000.) as u64) as f32 / 1000.;
    let now = Instant::now();
    let want = match play {
        Play::Hold { on } => on as u64,
        Play::Replay { n, .. } => n,
    };
    // Note the run: a change of target sets off from where it was.
    let (p, moving) = RUNS.with(|m| {
        let mut m = m.borrow_mut();
        let run = match m.get(key.as_ref()).copied() {
            None => {
                let first_play = matches!(play, Play::Replay { first: true, .. });
                let r = Run {
                    want,
                    since: if first_play { now } else { now - Duration::from_secs(3600) },
                    from: if matches!(play, Play::Hold { on: true }) { 1. } else { 0. },
                };
                m.insert(key.to_string(), r);
                r
            }
            Some(r) if r.want != want => {
                let (at, _) = progress(match play {
                    Play::Hold { .. } => Play::Hold { on: r.want == 1 },
                    p => p,
                }, &r, dur, now);
                let r2 = Run {
                    want,
                    since: now,
                    from: match play {
                        Play::Hold { .. } => at,
                        Play::Replay { .. } => 0.,
                    },
                };
                m.insert(key.to_string(), r2);
                r2
            }
            Some(r) => r,
        };
        progress(play, &run, dur, now)
    });
    let reduced = super::motion::reduced_motion();
    let frame_of = {
        let a = anim.clone();
        move |p: f32, moving: bool| -> f32 {
            match play {
                Play::Hold { .. } if !moving && p < 0.5 => rest(&a, false),
                Play::Hold { .. } => a.ip + p * (a.op - 1. - a.ip),
                Play::Replay { .. } if !moving => rest(&a, true).min(a.op - 1.),
                Play::Replay { .. } => a.ip + p * (a.op - 1. - a.ip),
            }
        }
    };
    if reduced || !moving {
        let f = if reduced {
            match play {
                Play::Hold { on: true } => anim.op - 1.,
                Play::Replay { .. } => anim.op - 1.,
                _ => rest(&anim, false),
            }
        } else {
            frame_of(p, false)
        };
        return canvas_at(anim, f, size, color).into_any_element();
    }
    // Moving: ask for frames until it lands, each worked out from the clock.
    let left = match play {
        Play::Hold { on } => dur * if on { 1. - p } else { p },
        Play::Replay { .. } => dur * (1. - p),
    };
    let run = RUNS.with(|m| m.borrow().get(key.as_ref()).copied());
    let a = anim.clone();
    div()
        .size(size)
        .flex_none()
        .with_animation(
            SharedString::from(format!("{key}-{want}")),
            gpui::Animation::new(Duration::from_secs_f32(left.max(0.001))),
            move |d, _| {
                let (p, moving) = run.map_or((1., false), |r| progress(play, &r, dur, Instant::now()));
                d.child(canvas_at(a.clone(), frame_of(p, moving), size, color))
            },
        )
        .into_any_element()
}

fn canvas_at(anim: Arc<Anim>, frame: f32, size: Pixels, color: Hsla) -> impl IntoElement {
    gpui::canvas(
        |_, _, _| {},
        move |bounds, _, window, _| paint(&anim, frame, bounds, color, window),
    )
    .size(size)
    .flex_none()
}

fn paint(anim: &Anim, frame: f32, bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    // The 24-unit grid on the element, the 32 canvas 4 units round it.
    let size = f32::from(bounds.size.width.min(bounds.size.height));
    let scale = size / 24.;
    let sf = window.scale_factor();
    let snap = |v: Pixels| px((f32::from(v) * sf).round() / sf);
    let (ox, oy) = (snap(bounds.origin.x), snap(bounds.origin.y));
    let at = |p: [f32; 2]| gpui::point(ox + px((p[0] - 4.) * scale), oy + px((p[1] - 4.) * scale));
    for s in anim.sample(frame) {
        let mut b = if s.filled {
            gpui::PathBuilder::fill()
        } else {
            gpui::PathBuilder::stroke(px(s.width * scale)).with_style(gpui::PathStyle::Stroke(
                StrokeOptions::default()
                    .with_line_width(s.width * scale)
                    .with_line_cap(LineCap::Round)
                    .with_line_join(LineJoin::Round),
            ))
        };
        for (path, closed) in &s.paths {
            let Some(first) = path.first() else { continue };
            b.move_to(at(first[0]));
            for c in path {
                b.cubic_bezier_to(at(c[3]), at(c[1]), at(c[2]));
            }
            if *closed {
                b.close();
            }
        }
        if let Ok(p) = b.build() {
            window.paint_path(p, color.opacity(color.a * s.opacity));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{progress, Play, Run};
    use std::time::{Duration, Instant};

    #[test]
    fn a_hold_turns_back_from_where_it_got_to() {
        let now = Instant::now();
        let run = Run { want: 1, since: now - Duration::from_millis(250), from: 0. };
        let (p, moving) = progress(Play::Hold { on: true }, &run, 1., now);
        assert!((p - 0.25).abs() < 0.02 && moving);
        // Off at a quarter: back down from there.
        let back = Run { want: 0, since: now, from: p };
        let (q, _) = progress(Play::Hold { on: false }, &back, 1., now + Duration::from_millis(100));
        assert!((q - 0.15).abs() < 0.02);
    }

    #[test]
    fn a_replay_runs_once_then_rests() {
        let now = Instant::now();
        let run = Run { want: 3, since: now - Duration::from_secs(2), from: 0. };
        assert_eq!(progress(Play::Replay { n: 3, first: false }, &run, 1., now), (1., false));
    }
}
