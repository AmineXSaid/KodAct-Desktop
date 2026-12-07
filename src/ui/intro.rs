//! The opening: about 1.25 s each time the app starts, over the chat's own
//! dark ground, then out of the way. KodAct's mark arrives in depth (its
//! `Arriving` mood: the dot, the slash and the angle fly in one after
//! another, white hot, and cool into place); "KodAct" rises letter by
//! letter from behind a mask under it; a hairline of light passes beneath
//! the name; then the mark takes its seat: it lifts and glides along an arc
//! to its place in the title bar, lands with a small settle, and the
//! curtain falls away from the app, already loaded underneath.
//!
//! Timeline (ms), on the opening tokens (`opening_*` in `theme.rs`):
//! 0-800 the mark arrives; from 300 a letter rises every 35 ms, each over
//! the slow 280; 520-780 the light passes under the name; at 800 the name
//! fades and the mark flies (330, the move curve) as the curtain leaves
//! (the leave curve); 1130-1250 the mark settles. Any key or click skips
//! it; reduced motion, or `KODACT_NO_INTRO`, never plays it. It never
//! waits on anything: the app loads beneath it from the first frame.
//! `KODACT_INTRO_SLOW=n` plays it n times slower, to film it frame-exact.

use std::time::{Duration, Instant};

use gpui::{div, prelude::*, px, AnimationExt as _, AnyElement, Hsla, Pixels, Size};

use super::activity3d::Mood;
use super::motion::{ease_leave, ease_move, ease_out};
use crate::theme::Theme;

/// The mark's size at the centre.
const HERO: f32 = 128.;
/// The name: its type size, and its letters with the colour each takes.
const NAME_SIZE: f32 = 30.;
const NAME: [(&str, bool); 6] = [("K", false), ("o", false), ("d", false), ("A", true), ("c", true), ("t", true)];

/// The opening's beats (ms), from the theme's tokens.
#[derive(Clone, Copy, Debug)]
struct Beats {
    total: f32,
    arrive: f32,
    name_at: f32,
    stagger: f32,
    rise: f32,
    exit_at: f32,
    flight: f32,
    fade: f32,
}

impl Beats {
    fn of(t: &Theme) -> Self {
        let z = &t.size;
        let (total, flight) = (z.opening_ms as f32, z.opening_flight_ms as f32);
        // The settle after landing takes a fast beat; the exit starts so
        // that everything is gone at `total`.
        let settle = z.pop_in_ms as f32;
        let exit_at = total - flight - settle;
        Beats {
            total,
            arrive: exit_at,
            name_at: 300.,
            stagger: z.opening_stagger_ms as f32,
            rise: z.panel_in_ms as f32,
            exit_at,
            flight,
            fade: z.pop_in_ms as f32 + 40.,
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

fn clamp01(x: f32) -> f32 {
    x.clamp(0., 1.)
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
    /// Each letter of the name: how far it has risen into its mask (0..1).
    pub letters: [f32; 6],
    /// The name's opacity as it leaves.
    pub name: f32,
    /// The light under the name: its head and tail across the name's width (0..1).
    pub light: (f32, f32),
    /// The mark's centre height before it leaves: the name stays under it.
    pub hero_y: f32,
}

/// The opening at `ms`, in a window `w`×`h` whose title bar is `bar` tall.
pub fn frame_at(t: &Theme, ms: f32, w: f32, h: f32, bar: f32) -> Frame {
    frame_of(Beats::of(t), ms, w, h, bar)
}

fn frame_of(b: Beats, ms: f32, w: f32, h: f32, bar: f32) -> Frame {
    let (x0, y0) = (w / 2., h / 2. - 28.);
    // The title bar's mark: its box, a step in from the left, mid-bar.
    let (x2, y2, s2) = (12. + 8., bar / 2., 16.);
    // The flight: lifting first, then gliding left along an arc.
    let k = clamp01((ms - b.exit_at) / b.flight);
    let p = ease_move(k);
    let (x1, y1) = (x0 * 0.6 + x2 * 0.4, y2 + (y0 - y2) * 0.15);
    let arc = |a: f32, c: f32, e: f32| {
        let u = 1. - p;
        u * u * a + 2. * u * p * c + p * p * e
    };
    // It shrinks ahead of its travel, as if receding, then settles: a
    // small swell on landing that dies away.
    let q = clamp01((ms - b.exit_at - b.flight) / (b.total - b.exit_at - b.flight));
    let swell = if q > 0. && q < 1. { 0.22 * (std::f32::consts::PI * q).sin() * (1. - q) } else { 0. };
    let size = (HERO + (s2 - HERO) * ease_out(k)) * (1. + swell);
    let mut letters = [0.; 6];
    for (i, l) in letters.iter_mut().enumerate() {
        *l = ease_out((ms - b.name_at - i as f32 * b.stagger) / b.rise);
    }
    // The light passes left to right: the head leads, the tail follows.
    let light_at = b.name_at + 5. * b.stagger + 45.;
    let head = ease_out((ms - light_at) / 200.);
    let tail = ease_move((ms - light_at - 60.) / 200.);
    Frame {
        mark: (arc(x0, x1, x2), arc(y0, y1, y2), size),
        arrive_ms: (ms / b.arrive * Mood::Arriving.lap_ms()).min(Mood::Arriving.lap_ms()),
        curtain: 1. - ease_leave((ms - b.exit_at) / b.flight),
        letters,
        name: 1. - ease_leave((ms - b.exit_at) / b.fade),
        light: (head, tail),
        hero_y: y0,
    }
}

/// The opening, begun at `since`, over a window of `size`; `bar` is the
/// title bar's height.
pub fn render(t: &Theme, since: Instant, size: Size<Pixels>, bar: f32) -> AnyElement {
    let (w, h) = (f32::from(size.width), f32::from(size.height));
    let t2 = t.clone();
    let left = total_ms(t).saturating_sub(since.elapsed().as_millis() as u64).max(1);
    let slow = slow();
    div()
        .id("intro")
        .absolute()
        .inset_0()
        .occlude()
        .with_animation("intro-run", gpui::Animation::new(Duration::from_millis(left)), move |d, _| {
            let ms = since.elapsed().as_secs_f32() * 1000. / slow;
            d.child(scene(&t2, frame_at(&t2, ms, w, h, bar)))
        })
        .into_any_element()
}

fn scene(t: &Theme, f: Frame) -> impl IntoElement {
    let (cx, cy, s) = f.mark;
    let (y0, line) = (f.hero_y + HERO / 2. + 6., NAME_SIZE * 1.25);
    let letter = |(c, act): (&'static str, bool), k: f32| {
        let color: Hsla = if act { t.extra.mark_top } else { t.colors.text_strong };
        // Each letter rises into a mask its own height, from just below it.
        div().h(px(line)).overflow_hidden().child(
            div()
                .mt(px(line * (1. - k)))
                .font_family(t.font_sans.clone())
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_size(px(NAME_SIZE))
                .line_height(px(line))
                .text_color(color)
                .opacity(k)
                .child(c),
        )
    };
    let (head, tail) = f.light;
    div()
        .absolute()
        .inset_0()
        // The curtain: the chat's own ground, so the app seems to rise out of it.
        .child(div().absolute().inset_0().bg(t.extra.stage).opacity(f.curtain))
        .child(
            div()
                .absolute()
                .left(px(cx - s / 2.))
                .top(px(cy - s / 2.))
                .child(super::activity3d::posed(t, Mood::Arriving, f.arrive_ms, s)),
        )
        // The name under the mark at the centre, and the light beneath it.
        .child(
            div().absolute().left_0().right_0().top(px(y0)).flex().justify_center().opacity(f.name).child(
                div()
                    .relative()
                    .flex()
                    .children(NAME.iter().zip(f.letters).map(|(c, k)| letter(*c, k)))
                    .child(
                        div()
                            .absolute()
                            .bottom(px(-6.))
                            .left(gpui::relative(tail))
                            .w(gpui::relative((head - tail).max(0.)))
                            .h(t.size.hairline)
                            .bg(t.extra.accent)
                            .opacity(1. - tail),
                    ),
            ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t() -> Theme {
        Theme::of(crate::theme::Look::Calm, true)
    }

    #[test]
    fn it_begins_dark_and_ends_gone() {
        let t = t();
        let a = frame_at(&t, 0., 1440., 880., 40.);
        assert_eq!(a.curtain, 1.);
        assert_eq!(a.letters, [0.; 6]);
        let z = frame_at(&t, t.size.opening_ms as f32, 1440., 880., 40.);
        assert!(z.curtain < 1e-3 && z.name < 1e-3);
    }

    #[test]
    fn the_mark_lands_in_the_title_bar_and_settles() {
        let t = t();
        let z = frame_at(&t, t.size.opening_ms as f32, 1440., 880., 40.);
        let (x, y, s) = z.mark;
        assert!((x - 20.).abs() < 1e-3 && (y - 20.).abs() < 1e-3 && (s - 16.).abs() < 1e-3);
        // It swells a little on landing, then comes back to its size.
        let b = Beats::of(&t);
        let mid = frame_at(&t, b.exit_at + b.flight + 30., 1440., 880., 40.);
        assert!(mid.mark.2 > 16.5);
        // And has finished arriving before it leaves.
        assert_eq!(frame_at(&t, b.exit_at, 1440., 880., 40.).arrive_ms, Mood::Arriving.lap_ms());
    }

    #[test]
    fn the_letters_rise_one_after_another() {
        let t = t();
        let f = frame_at(&t, 400., 1440., 880., 40.);
        assert!(f.letters.windows(2).all(|p| p[0] >= p[1]) && f.letters[0] > f.letters[2] && f.letters[2] > 0.);
        let b = Beats::of(&t);
        let all = frame_at(&t, b.exit_at - 1., 1440., 880., 40.);
        assert!(all.letters.iter().all(|k| *k > 0.99) && all.name > 0.99);
        // The light has passed before the name leaves.
        assert!(all.light.1 > 0.99);
    }
}
