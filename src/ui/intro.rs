//! The opening: about 1.6 s each time the app starts, over the chat's own
//! dark ground, then out of the way. KodAct's mark arrives in depth (its
//! `Arriving` mood: the dot, the slash and the angle fly in one after
//! another, white hot, and cool into place as the mark swings round to
//! rest), a burgundy bloom rising behind it with the heat; "KodAct" rises
//! under it; then the mark flies to its place in the title bar as the
//! curtain lifts on the app, already loaded underneath.
//!
//! Timeline (ms): 0-1135 the mark arrives (its 1700 ms lap at 1.5x);
//! 700-1050 the name rises; 1150-1600 the exit (the mark to the title bar,
//! ease in-out; the curtain and the name fade, ease in). Any key or click
//! skips it; reduced motion, or `KODACT_NO_INTRO`, never plays it. It never
//! waits on anything: the app loads beneath it from the first frame.

use std::time::{Duration, Instant};

use gpui::{div, prelude::*, px, AnimationExt as _, AnyElement, BoxShadow, Pixels, Size};

use super::activity3d::Mood;
use crate::theme::Theme;

/// The whole opening, start to gone.
pub const TOTAL_MS: u64 = 1600;
const SPEED: f32 = 1.5;
const EXIT_AT: f32 = 1150.;
const EXIT_MS: f32 = 450.;
const NAME_AT: f32 = 700.;
const NAME_MS: f32 = 350.;
/// The mark's size at the centre.
const HERO: f32 = 128.;

/// Whether the opening plays at all.
pub fn enabled() -> bool {
    !super::motion::reduced_motion() && std::env::var_os("KODACT_NO_INTRO").is_none()
}

fn clamp01(x: f32) -> f32 {
    x.clamp(0., 1.)
}

fn ease_out(x: f32) -> f32 {
    1. - (1. - clamp01(x)).powi(4)
}

fn ease_in(x: f32) -> f32 {
    clamp01(x).powi(3)
}

fn ease_in_out(x: f32) -> f32 {
    let x = clamp01(x);
    if x < 0.5 { 4. * x * x * x } else { 1. - (-2. * x + 2.).powi(3) / 2. }
}

/// Where everything stands `ms` into the opening.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The mark's centre and size (px), in the window.
    pub mark: (f32, f32, f32),
    /// How far into its `Arriving` lap the mark is (ms).
    pub arrive_ms: f32,
    /// The curtain's opacity (the dark ground over the app).
    pub curtain: f32,
    /// The name's opacity and how far below its place it still is (px).
    pub name: (f32, f32),
    /// The bloom behind the mark (0..1).
    pub bloom: f32,
}

/// The opening at `ms`, in a window `w`×`h` whose title bar is `bar` tall.
pub fn frame_at(ms: f32, w: f32, h: f32, bar: f32) -> Frame {
    let exit = ease_in_out((ms - EXIT_AT) / EXIT_MS);
    let (cx0, cy0) = (w / 2., h / 2. - 28.);
    // The title bar's mark: its box, a step in from the left, mid-bar.
    let (cx1, cy1, s1) = (12. + 8., bar / 2., 16.);
    let lerp = |a: f32, b: f32| a + (b - a) * exit;
    let rise = ease_out((ms - NAME_AT) / NAME_MS);
    let name_out = 1. - ease_in((ms - EXIT_AT) / (EXIT_MS * 0.5));
    // The bloom swells with the pieces' heat, then settles to a glow.
    let bloom = ease_out(ms / 420.) * (1. - 0.6 * ease_out((ms - 500.) / 600.)) * (1. - exit);
    Frame {
        mark: (lerp(cx0, cx1), lerp(cy0, cy1), lerp(HERO, s1)),
        arrive_ms: (ms * SPEED).min(Mood::Arriving.lap_ms()),
        curtain: 1. - ease_in((ms - EXIT_AT) / EXIT_MS),
        name: (rise * name_out, 8. * (1. - rise)),
        bloom,
    }
}

/// The opening, begun at `since`, over a window of `size`; `bar` is the
/// title bar's height.
pub fn render(t: &Theme, since: Instant, size: Size<Pixels>, bar: f32) -> AnyElement {
    let (w, h) = (f32::from(size.width), f32::from(size.height));
    let t2 = t.clone();
    let left = TOTAL_MS.saturating_sub(since.elapsed().as_millis() as u64).max(1);
    div()
        .id("intro")
        .absolute()
        .inset_0()
        .occlude()
        .with_animation(
            "intro-run",
            gpui::Animation::new(Duration::from_millis(left)),
            move |d, _| {
                let ms = since.elapsed().as_secs_f32() * 1000.;
                d.child(scene(&t2, frame_at(ms, w, h, bar)))
            },
        )
        .into_any_element()
}

fn scene(t: &Theme, f: Frame) -> impl IntoElement {
    let (cx, cy, s) = f.mark;
    let glow = t.extra.accent;
    div()
        .absolute()
        .inset_0()
        // The curtain: the chat's own ground, so the app seems to rise out of it.
        .child(div().absolute().inset_0().bg(t.extra.stage).opacity(f.curtain))
        // The bloom: a point of light behind the mark, its glow spread wide.
        .child(
            div()
                .absolute()
                .left(px(cx - 2.))
                .top(px(cy - 2.))
                .size(px(4.))
                .rounded_full()
                .shadow(vec![BoxShadow {
                    color: glow.opacity(0.6 * f.bloom),
                    offset: gpui::point(px(0.), px(0.)),
                    blur_radius: px(180.),
                    spread_radius: px(90.),
                    inset: false,
                }]),
        )
        .child(
            div()
                .absolute()
                .left(px(cx - s / 2.))
                .top(px(cy - s / 2.))
                .child(super::activity3d::posed(t, Mood::Arriving, f.arrive_ms, s)),
        )
        // The name, under the mark at the centre.
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(cy + HERO / 2. + 6. + f.name.1))
                .flex()
                .justify_center()
                .opacity(f.name.0)
                .child(super::kodact_mark::name(30., t)),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_begins_dark_and_ends_gone() {
        let a = frame_at(0., 1440., 880., 40.);
        assert_eq!(a.curtain, 1.);
        assert_eq!(a.name.0, 0.);
        let z = frame_at(TOTAL_MS as f32, 1440., 880., 40.);
        assert!(z.curtain < 1e-3 && z.name.0 < 1e-3 && z.bloom < 1e-3);
    }

    #[test]
    fn the_mark_lands_in_the_title_bar() {
        let z = frame_at(TOTAL_MS as f32, 1440., 880., 40.);
        assert_eq!(z.mark, (20., 20., 16.));
        // And has finished arriving long before it leaves.
        assert_eq!(frame_at(EXIT_AT, 1440., 880., 40.).arrive_ms, Mood::Arriving.lap_ms());
    }

    #[test]
    fn the_name_rises_before_the_exit() {
        let f = frame_at(1100., 1440., 880., 40.);
        assert!(f.name.0 > 0.99 && f.name.1 < 0.1);
    }
}
