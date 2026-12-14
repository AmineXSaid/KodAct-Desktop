//! The opening: about 0.9 s each time the app starts. One burgundy dot (a
//! small lit sphere, `art.rs`),
//! the welcome's own, grows in on the dark ground where KodAct's mark
//! waits (the centre, when no mark does), holds a beat, then glides out to
//! the right and down onto its place after your name as
//! the ground fades away from the app, already loaded underneath. The
//! lead and your name rise into place under it, one after the other, and
//! the dot lands with a small settle. Then the real dot takes over, in the
//! same spot and size, and begins to pulse.
//!
//! Timeline (ms), on the opening tokens (`opening_*` in `theme.rs`):
//! 0-220 the dot grows in (a soft overshoot); 220-360 it holds; 360-780 it
//! glides (the move curve), shrinking to its place's size, while the ground
//! fades (360 ms, easing out) and the lead (from 420) and the name (50
//! later) rise 6 px and fade in, each over the slow 280; 780-900 it
//! settles. When nothing waits for the dot (the app opened on a chat), it
//! stays at the centre and fades with the ground. Any key or click skips
//! it; reduced motion, or `KODACT_NO_INTRO`, never plays it. It never
//! waits on anything: the app loads beneath it from the first frame.
//! `KODACT_INTRO_SLOW=n` plays it n times slower, to film it frame-exact.

use std::cell::Cell;
use std::time::{Duration, Instant};

use gpui::{div, prelude::*, px, AnimationExt as _, AnyElement, Pixels, Size};

use super::motion::{ease_move, ease_out};
use crate::theme::easing::bezier;
use crate::theme::Theme;

/// The dot grows in over this long (ms).
const GROW: f32 = 220.;
/// Its size at the centre, against the size of its place.
const HERO_SCALE: f32 = 1.7;
/// The glide's swing, as shares of the distance it covers: it first moves
/// out to the right, past the end of your name, then comes down onto its
/// place from above, so it never crosses the letters.
const OUT: f32 = 0.6;
const OVER: (f32, f32) = (0.25, 0.5);
/// How far the lead and the name rise into place (px).
pub const RISE: f32 = 6.;
/// The dot's size when no place waits for it.
const LONE: f32 = 12.;

/// How the welcome's own dot and words behave this launch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Welcome {
    /// No opening played: the dot drops in on its own, as the page opens.
    Own,
    /// The opening is playing, begun then: the dot is the opening's.
    Opening(Instant),
    /// The opening has handed over: everything already sits in place.
    Handed,
}

/// The opening's beats (ms), from the theme's tokens.
#[derive(Clone, Copy, Debug)]
struct Beats {
    total: f32,
    glide_at: f32,
    glide: f32,
    land_at: f32,
    fade: f32,
    text_at: f32,
    stagger: f32,
    rise: f32,
}

impl Beats {
    fn of(t: &Theme) -> Self {
        let z = &t.size;
        let (total, glide) = (z.opening_ms as f32, z.opening_flight_ms as f32);
        // The settle after landing takes a fast beat; the glide ends so
        // that everything is still at `total`.
        let land_at = total - z.pop_in_ms as f32;
        let glide_at = land_at - glide;
        Beats {
            total,
            glide_at,
            glide,
            land_at,
            fade: z.panel_in_ms as f32 + 80.,
            text_at: glide_at + 60.,
            stagger: z.opening_stagger_ms as f32,
            rise: z.panel_in_ms as f32,
        }
    }
}

/// The whole opening, start to gone, at the speed it plays (ms).
pub fn total_ms(t: &Theme) -> u64 {
    (t.size.opening_ms as f32 * slow()) as u64
}

/// Whether the opening plays at all.
pub fn enabled() -> bool {
    !super::motion::reduced_motion() && std::env::var_os("KODACT_NO_INTRO").is_none()
}

/// How many times slower than life it plays (`KODACT_INTRO_SLOW`), 1 unless set.
fn slow() -> f32 {
    std::env::var("KODACT_INTRO_SLOW").ok().and_then(|v| v.parse::<f32>().ok()).filter(|v| *v >= 1.).unwrap_or(1.)
}

/// How far into the opening begun at `since` we are, on its own clock (ms).
pub fn elapsed_ms(since: Instant) -> f32 {
    since.elapsed().as_secs_f32() * 1000. / slow()
}

fn clamp01(x: f32) -> f32 {
    x.clamp(0., 1.)
}

/// The grow-in: past its size by a touch, then back.
fn grow(k: f32) -> f32 {
    bezier(0.34, 1.4, 0.64, 1., clamp01(k))
}

thread_local! {
    /// Where the welcome's mark and dot sit in the window: each one's
    /// centre and size.
    static MARK: Cell<Option<(f32, f32, f32)>> = const { Cell::new(None) };
    static PLACE: Cell<Option<(f32, f32, f32)>> = const { Cell::new(None) };
    /// Where the dot starts from, as it last drew, and when.
    static START: Cell<Option<(Instant, f32, f32)>> = const { Cell::new(None) };
}

/// How quickly the dot's starting point follows the mark (ms): the page
/// settles as it loads, moving the mark, and the dot drifts with it
/// rather than jumping.
const FOLLOW_MS: f32 = 70.;

/// `at` moved toward `to` over `dt` ms, closing most of the gap in about
/// three times `FOLLOW_MS`.
fn follow(at: (f32, f32), to: (f32, f32), dt: f32) -> (f32, f32) {
    let k = 1. - (-dt.max(0.) / FOLLOW_MS).exp();
    (at.0 + (to.0 - at.0) * k, at.1 + (to.1 - at.1) * k)
}

/// A child that notes where its parent sits (absolute, the parent's full
/// size, painting nothing) in `spot`.
fn note(spot: &'static std::thread::LocalKey<Cell<Option<(f32, f32, f32)>>>) -> AnyElement {
    gpui::canvas(
        move |b, _, _| {
            let (x, y) = (f32::from(b.origin.x), f32::from(b.origin.y));
            let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
            spot.with(|p| p.set(Some((x + w / 2., y + h / 2., w.min(h)))));
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// A child for the welcome's dot slot, while the opening plays: the
/// opening's dot lands on it.
pub fn place() -> AnyElement {
    note(&PLACE)
}

/// A child for the welcome's mark, while the opening plays: the opening's
/// dot starts from it.
pub fn origin() -> AnyElement {
    note(&MARK)
}

/// How far the welcome's line `i` (0 the lead, 1 the name) has risen into
/// place, `ms` into the opening (0..1).
pub fn rise_at(t: &Theme, ms: f32, i: usize) -> f32 {
    let b = Beats::of(t);
    ease_out((ms - b.text_at - i as f32 * b.stagger) / b.rise)
}

/// Where everything stands `ms` into the opening.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The dot's centre and size (px), in the window.
    pub dot: (f32, f32, f32),
    /// The dot's opacity.
    pub alpha: f32,
    /// How bright its glow is: full at the centre, gone once it has left.
    pub glow: f32,
    /// The curtain's opacity (the dark ground over the app).
    pub curtain: f32,
}

/// The opening at `ms`, in a window `w`×`h`; `mark` is where the welcome's
/// mark sits and `place` where its dot does, if they are on screen.
pub fn frame_at(t: &Theme, ms: f32, w: f32, h: f32, mark: Option<(f32, f32, f32)>, place: Option<(f32, f32, f32)>) -> Frame {
    frame_of(Beats::of(t), ms, w, h, mark, place)
}

fn frame_of(b: Beats, ms: f32, w: f32, h: f32, mark: Option<(f32, f32, f32)>, place: Option<(f32, f32, f32)>) -> Frame {
    let (x0, y0) = mark.map_or((w / 2., h / 2.), |(x, y, _)| (x, y));
    let k = clamp01((ms - b.glide_at) / b.glide);
    let curtain = 1. - ease_out((ms - b.glide_at) / b.fade);
    let g = grow(ms / GROW);
    let Some((x2, y2, s2)) = place else {
        // Nothing waits for it: it stays, and leaves with the ground.
        return Frame { dot: (x0, y0, LONE * HERO_SCALE * g), alpha: curtain, glow: 1. - k, curtain };
    };
    let hero = s2 * HERO_SCALE;
    // The glide: out to the right, then up and over, down onto its place.
    let p = ease_move(k);
    let d = ((x2 - x0).powi(2) + (y2 - y0).powi(2)).sqrt();
    let (xa, ya) = (x2 + OUT * d, y0);
    let (xb, yb) = (x2 + OVER.0 * d, y2 - OVER.1 * d);
    let arc = |a: f32, b: f32, c: f32, e: f32| {
        let u = 1. - p;
        u * u * u * a + 3. * u * u * p * b + 3. * u * p * p * c + p * p * p * e
    };
    // It lands with a small swell that dies away, and ends at its place's size.
    let q = clamp01((ms - b.land_at) / (b.total - b.land_at));
    let swell = if q > 0. && q < 1. { 0.14 * (std::f32::consts::PI * q).sin() * (1. - q) } else { 0. };
    let size = (hero + (s2 - hero) * ease_out(k)) * g * (1. + swell);
    Frame { dot: (arc(x0, xa, xb, x2), arc(y0, ya, yb, y2), size), alpha: 1., glow: 1. - k, curtain }
}

/// The opening, begun at `since`, over a window of `size`.
pub fn render(t: &Theme, since: Instant, size: Size<Pixels>) -> AnyElement {
    let (w, h) = (f32::from(size.width), f32::from(size.height));
    let t2 = t.clone();
    let left = total_ms(t).saturating_sub(since.elapsed().as_millis() as u64).max(1);
    div()
        .id("intro")
        .absolute()
        .inset_0()
        .occlude()
        .with_animation("intro-run", gpui::Animation::new(Duration::from_millis(left)), move |d, _| {
            let ms = elapsed_ms(since);
            let (mark, place) = (MARK.with(|p| p.get()), PLACE.with(|p| p.get()));
            let to = mark.map_or((w / 2., h / 2.), |(x, y, _)| (x, y));
            let now = Instant::now();
            let (x, y) = START.with(|c| {
                let at = match c.get() {
                    Some((then, x, y)) => follow((x, y), to, (now - then).as_secs_f32() * 1000. / slow()),
                    None => to,
                };
                c.set(Some((now, at.0, at.1)));
                at
            });
            d.child(scene(&t2, frame_at(&t2, ms, w, h, Some((x, y, 0.)), place)))
        })
        .into_any_element()
}

fn scene(t: &Theme, f: Frame) -> impl IntoElement {
    let (cx, cy, s) = f.dot;
    let accent = t.extra.accent;
    div()
        .absolute()
        .inset_0()
        // The curtain: the session's own ground, so the app seems to rise out of it.
        .child(div().absolute().inset_0().bg(t.extra.stage).opacity(f.curtain))
        .child(
            div()
                .absolute()
                .left(px(cx - s / 2.))
                .top(px(cy - s / 2.))
                .size(px(s))
                .rounded_full()
                // The dot as a lit, glossy ball (`art.rs`): the welcome's own dot is the same picture.
                .child(super::art::Art::Sphere.image(t).size_full())
                .opacity(f.alpha)
                .shadow(vec![gpui::BoxShadow {
                    color: accent.opacity(0.22 * f.glow),
                    offset: gpui::point(px(0.), px(0.)),
                    blur_radius: px(s * 1.2 * f.glow),
                    spread_radius: px(s * 0.3 * f.glow),
                    inset: false,
                }]),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t() -> Theme {
        Theme::of(crate::theme::Look::Calm, true)
    }

    const PLACE_AT: Option<(f32, f32, f32)> = Some((900., 300., 12.));

    #[test]
    fn it_begins_dark_and_ends_gone() {
        let t = t();
        let a = frame_at(&t, 0., 1440., 880., None, PLACE_AT);
        assert_eq!(a.curtain, 1.);
        assert!(a.dot.2 < 1e-3);
        let z = frame_at(&t, t.size.opening_ms as f32, 1440., 880., None, PLACE_AT);
        assert!(z.curtain < 1e-3 && z.glow < 1e-3);
    }

    #[test]
    fn the_dot_grows_in_at_the_centre_and_holds() {
        let t = t();
        let b = Beats::of(&t);
        let held = frame_at(&t, b.glide_at, 1440., 880., None, PLACE_AT);
        assert_eq!((held.dot.0, held.dot.1), (720., 440.));
        assert!((held.dot.2 - 12. * HERO_SCALE).abs() < 1e-2 && held.curtain == 1.);
        // A touch past its size on the way in.
        assert!((60..GROW as i32).any(|ms| frame_at(&t, ms as f32, 1440., 880., None, PLACE_AT).dot.2 > 12. * HERO_SCALE));
    }

    #[test]
    fn the_dot_lands_on_its_place_and_settles() {
        let t = t();
        let b = Beats::of(&t);
        let z = frame_at(&t, b.total, 1440., 880., None, PLACE_AT);
        assert!((z.dot.0 - 900.).abs() < 1e-3 && (z.dot.1 - 300.).abs() < 1e-3 && (z.dot.2 - 12.).abs() < 1e-3);
        // From the mark above the lead, too, it stays clear of the name.
        for i in 0..=100 {
            let f = frame_at(&t, b.glide_at + b.glide * i as f32 / 100., 1440., 880., Some((800., 150., 55.)), PLACE_AT);
            let (x, y, s) = f.dot;
            assert!(x - s / 2. >= 890. || y + s / 2. <= 240. || y - s / 2. >= 300., "over the name at {i}: {:?}", f.dot);
        }
        assert_eq!(frame_at(&t, b.glide_at, 1440., 880., Some((800., 150., 55.)), PLACE_AT).dot.1, 150.);
        // It never crosses your name (60 px tall, ending a small gap before
        // the dot's place), and comes down onto its place from above.
        for i in 0..=100 {
            let f = frame_at(&t, b.glide_at + b.glide * i as f32 / 100., 1440., 880., None, PLACE_AT);
            let (x, y, s) = f.dot;
            let clear = x - s / 2. >= 890. || y + s / 2. <= 240. || y - s / 2. >= 300.;
            assert!(clear, "over the name at {i}: {:?}", f.dot);
        }
        let late = frame_at(&t, b.land_at - 40., 1440., 880., None, PLACE_AT);
        assert!(late.dot.1 < 300. && late.dot.0 > 900.);
        // A small swell on landing that dies away.
        assert!(frame_at(&t, b.land_at + 40., 1440., 880., None, PLACE_AT).dot.2 > 12.5);
    }

    #[test]
    fn the_start_drifts_after_the_mark_rather_than_jumping() {
        let a = follow((720., 440.), (720., 300.), 16.);
        assert!(a.1 < 440. && a.1 > 400.);
        let b = follow((720., 440.), (720., 300.), 300.);
        assert!((b.1 - 300.).abs() < 3.);
        assert_eq!(follow((1., 2.), (5., 6.), 0.), (1., 2.));
    }

    #[test]
    fn with_no_place_it_fades_where_it_is() {
        let t = t();
        let z = frame_at(&t, t.size.opening_ms as f32, 1440., 880., None, None);
        assert_eq!((z.dot.0, z.dot.1), (720., 440.));
        assert!(z.alpha < 1e-3);
    }

    #[test]
    fn the_lead_then_the_name_rise_before_the_dot_lands() {
        let t = t();
        let b = Beats::of(&t);
        assert_eq!(rise_at(&t, b.glide_at, 0), 0.);
        let early = b.text_at + 100.;
        assert!(rise_at(&t, early, 0) > rise_at(&t, early, 1) && rise_at(&t, early, 1) > 0.);
        assert!(rise_at(&t, b.land_at, 0) > 0.99 && rise_at(&t, b.land_at, 1) > 0.99);
    }
}
