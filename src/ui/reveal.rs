//! Text that writes itself in, calmly: one clock shared by everything that
//! streams (a reply, its thinking, a tool's output) and the composer.
//!
//! Each piece of text has a key. The clock keeps how much of it is shown and
//! when each new piece appeared, and paces what is shown so it moves evenly
//! however the text arrives: at least `reveal_cps` characters a second, and
//! never more than `reveal_lag_ms` behind. A new piece starts at
//! `reveal_start_opacity` and settles to whole over `reveal_fade_ms`
//! (ease_out_quint). Nothing moves, grows or changes colour.
//!
//! Fades are measured in shown characters, not source bytes: a reply is
//! Markdown, and the characters it shows are counted as they are drawn
//! (`markdown::with_fades`), then noted back here (`measured`).
//!
//! View memory only, kept per thread like `motion::changed_at`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::theme::MotionTokens;

/// "Animate text" in Settings > Appearance: off, text shows at once.
static ENABLED: AtomicBool = AtomicBool::new(true);

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Whether text animates now: the setting on, and motion not turned down.
pub fn animating() -> bool {
    enabled() && !super::motion::reduced_motion()
}

/// A stretch of shown characters, `from..to`, drawn at `alpha` of its ink.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fade {
    pub from: usize,
    pub to: usize,
    pub alpha: f32,
}

/// How much of a text to draw: its first `upto` bytes, with `fades` laid on
/// the newest of what that shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub upto: usize,
    pub fades: Vec<Fade>,
}

impl Shown {
    pub fn whole(src: &str) -> Self {
        Self { upto: src.len(), fades: vec![] }
    }
}

/// A reply still arriving, first seen with no more than this many characters,
/// writes in from its start; anything longer was already there (a chat
/// opened mid-reply) and shows at once.
const FRESH_CHARS: usize = 200;

/// Where a stop may fall: after a whole word nearby, or only at a line's
/// end (a tool's output writes in a line at a time).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Words,
    Lines,
}

/// The furthest a stop may move on to finish a word.
const WORD_REACH: usize = 6;

/// A key not drawn for this long no longer keeps frames coming.
const UNSEEN: Duration = Duration::from_millis(300);

/// A key not drawn for this long is forgotten.
const FORGET: Duration = Duration::from_secs(120);

#[derive(Clone, Debug)]
struct Clock {
    /// Bytes of the source shown.
    shown: usize,
    /// The source's length when last drawn.
    len: usize,
    /// Characters owed from the pace, carried to the next frame.
    carry: f32,
    last: Instant,
    seen: Instant,
    /// Shown characters when last drawn (`measured`).
    vis: usize,
    /// Where each new piece began, in shown characters, and when.
    steps: Vec<(usize, Instant)>,
    /// The source's length each time it grew, and when: what is due when.
    arrivals: Vec<(usize, Instant)>,
}

thread_local! {
    static CLOCKS: RefCell<HashMap<String, Clock>> = RefCell::new(HashMap::new());
}

/// `ease_out_quint`, as gpui's.
fn ease(k: f32) -> f32 {
    1. - (1. - k.clamp(0., 1.)).powi(5)
}

/// The opacity of a piece `age` old.
pub fn opacity(age: Duration, m: &MotionTokens) -> f32 {
    let fade = super::motion::played(m.reveal_fade_ms).max(1) as f32;
    let k = age.as_secs_f32() * 1000. / fade;
    m.reveal_start_opacity + (1. - m.reveal_start_opacity) * ease(k)
}

/// The byte where `chars` characters after `from` end in `src`, moved on to
/// the end of the word when that is within `WORD_REACH` characters.
fn stop_at(src: &str, from: usize, chars: usize, unit: Unit) -> usize {
    let rest = &src[from..];
    let mut it = rest.char_indices();
    let end = match it.nth(chars) {
        Some((i, _)) => from + i,
        None => return src.len(),
    };
    if unit == Unit::Lines {
        // On to the end of the line it is in (just past its newline).
        if src[..end].ends_with('\n') {
            return end;
        }
        return src[end..].find('\n').map_or(src.len(), |i| end + i + 1);
    }
    // Already between words, or a word ends within reach: stop there.
    let tail = &src[end..];
    if tail.starts_with(char::is_whitespace) || src[..end].ends_with(char::is_whitespace) {
        return end;
    }
    for (n, (i, c)) in tail.char_indices().enumerate() {
        if n > WORD_REACH {
            break;
        }
        if c.is_whitespace() {
            return end + i;
        }
    }
    end
}

/// The rate to show at, in characters a second: at least `cps`, and quick
/// enough that every piece is shown within `lag` of arriving. `due` holds,
/// per piece still to show, its characters (counted from what is shown) and
/// the seconds left before it is late.
fn rate(due: &[(usize, f32)], dt: f32, m: &MotionTokens) -> f32 {
    let slow = super::motion::played(1000).max(1) as f32 / 1000.;
    due.iter()
        .map(|(chars, left)| *chars as f32 / left.max(dt).max(1e-3))
        .fold(m.reveal_cps / slow, f32::max)
}

impl Clock {
    fn new(src: &str, streaming: bool, now: Instant) -> Self {
        let fresh = streaming && src.chars().count() <= FRESH_CHARS;
        Self {
            shown: if fresh { 0 } else { src.len() },
            len: src.len(),
            carry: 0.,
            last: now,
            seen: now,
            vis: 0,
            steps: vec![],
            arrivals: if fresh && !src.is_empty() { vec![(src.len(), now)] } else { vec![] },
        }
    }

    fn step(&mut self, src: &str, now: Instant, m: &MotionTokens, unit: Unit) -> Shown {
        // Settled text draws no frames, so the time since it was last drawn
        // is idle: new text starts from now. A slow frame counts for at most
        // a few.
        let idle = self.shown >= self.len;
        let dt = if idle {
            0.
        } else {
            now.saturating_duration_since(self.last).as_secs_f32().min(0.05)
        };
        self.last = now;
        self.seen = now;
        // The text was replaced by a shorter one: keep what still stands.
        if self.shown > src.len() || !src.is_char_boundary(self.shown) {
            let mut s = self.shown.min(src.len());
            while !src.is_char_boundary(s) {
                s -= 1;
            }
            self.shown = s;
            self.arrivals.retain(|(len, _)| *len <= src.len());
        }
        if src.len() > self.len {
            self.arrivals.push((src.len(), now));
        }
        self.len = src.len();
        if self.shown < src.len() {
            let lag = super::motion::played(m.reveal_lag_ms) as f32 / 1000.;
            let (mut from, mut chars) = (self.shown, 0);
            let due: Vec<(usize, f32)> = self
                .arrivals
                .iter()
                .filter(|(len, _)| *len > self.shown && *len <= src.len())
                .map(|(len, at)| {
                    chars += src[from..*len].chars().count();
                    from = *len;
                    (chars, lag - now.saturating_duration_since(*at).as_secs_f32())
                })
                .collect();
            let owed = rate(&due, dt, m) * dt + self.carry;
            let whole = owed.floor().max(0.) as usize;
            if whole >= 1 {
                let to = stop_at(src, self.shown, whole, unit);
                let moved = src[self.shown..to].chars().count();
                self.carry = (owed - moved as f32).max(-(WORD_REACH as f32));
                self.shown = to;
                self.steps.push((self.vis, now));
            } else {
                self.carry = owed;
            }
            let shown = self.shown;
            self.arrivals.retain(|(len, _)| *len > shown);
        } else {
            self.carry = 0.;
            self.arrivals.clear();
        }
        let fade = Duration::from_millis(super::motion::played(m.reveal_fade_ms));
        // Older pieces are whole: only the youngest steps still fade. The
        // first of them keeps its start, so the stretch before it is whole.
        self.steps.retain(|(_, at)| now.saturating_duration_since(*at) < fade);
        let fades = self
            .steps
            .iter()
            .enumerate()
            .map(|(i, (from, at))| Fade {
                from: *from,
                to: self.steps.get(i + 1).map(|s| s.0).unwrap_or(usize::MAX),
                alpha: opacity(now.saturating_duration_since(*at), m),
            })
            .filter(|f| f.to > f.from)
            .collect();
        Shown { upto: self.shown, fades }
    }

    fn live(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.seen) < UNSEEN
            && (self.shown < self.len || !self.steps.is_empty())
    }
}

/// `src` under `key`, drawn now: how much of it to show and what still
/// fades. `streaming`: the text is still arriving. Text first seen when not
/// streaming, or seen long already, shows at once; a text that stops
/// arriving with some still to show writes in to its end.
pub fn step(key: &str, src: &str, streaming: bool, m: &MotionTokens) -> Shown {
    step_at(key, src, streaming, m, Instant::now(), Unit::Words)
}

/// `step` for a tool's output: it writes in a line at a time, each line
/// fading in. `running`: the tool still runs (its output, empty so far,
/// will write in when it comes).
pub fn step_lines(key: &str, src: &str, running: bool, m: &MotionTokens) -> Shown {
    step_at(key, src, running, m, Instant::now(), Unit::Lines)
}

fn step_at(
    key: &str,
    src: &str,
    streaming: bool,
    m: &MotionTokens,
    now: Instant,
    unit: Unit,
) -> Shown {
    if !animating() {
        return Shown::whole(src);
    }
    CLOCKS.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 64 {
            c.retain(|_, k| now.saturating_duration_since(k.seen) < FORGET);
        }
        c.entry(key.to_string())
            .or_insert_with(|| Clock::new(src, streaming, now))
            .step(src, now, m, unit)
    })
}

/// How many characters the text under `key` showed as drawn: where the next
/// piece will begin.
pub fn measured(key: &str, vis: usize) {
    CLOCKS.with(|c| {
        if let Some(k) = c.borrow_mut().get_mut(key) {
            k.vis = vis;
        }
    });
}

/// Something drawn lately, under a key that `mine` claims, is still writing
/// in or fading: its view draws another frame.
pub fn live_where(mine: impl Fn(&str) -> bool) -> bool {
    let now = Instant::now();
    CLOCKS.with(|c| c.borrow().iter().any(|(key, k)| mine(key) && k.live(now)))
}

/// The keys of the agents panel (`agents_view`) and the command window.
pub fn panel_key(key: &str) -> bool {
    key.starts_with("agent-") || key == COMMAND_KEY
}

/// The command window's output.
pub const COMMAND_KEY: &str = "cmd-modal";

/// What was typed into a box, fading in: each insert (a key, a paste, a
/// suggestion put in) is one stretch that settles over `reveal_fade_ms`,
/// with no pacing. Deleting fades nothing; the caret and selection are the
/// box's own.
#[derive(Default)]
pub struct Typed {
    text: String,
    /// Byte ranges of the text as it stands, never overlapping, and when
    /// each arrived.
    spans: Vec<(std::ops::Range<usize>, Instant)>,
}

/// Where `new` differs from `old`: the bytes before the change, and where
/// the change ends in `old` and in `new` (on character boundaries).
pub fn insert_diff(old: &str, new: &str) -> (usize, usize, usize) {
    let prefix = old
        .char_indices()
        .zip(new.chars())
        .find(|((_, a), b)| a != b)
        .map_or(old.len().min(new.len()), |((i, _), _)| i);
    // The common end, not reaching back into the common start.
    let room = old.len().min(new.len()) - prefix;
    let suffix = old[prefix..]
        .chars()
        .rev()
        .zip(new[prefix..].chars().rev())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .scan(0, |sum, n| {
            *sum += n;
            Some(*sum)
        })
        .take_while(|sum| *sum <= room)
        .last()
        .unwrap_or(0);
    (prefix, old.len() - suffix, new.len() - suffix)
}

impl Typed {
    /// The box's text is now `new`: what was inserted starts fading. True
    /// when something new fades.
    pub fn changed(&mut self, new: &str) -> bool {
        self.changed_at(new, Instant::now())
    }

    fn changed_at(&mut self, new: &str, now: Instant) -> bool {
        if new == self.text {
            return false;
        }
        let (at, old_end, new_end) = insert_diff(&self.text, new);
        let shift = |b: usize| b + new_end - old_end;
        // What stood around the change keeps its fade, moved with the text.
        let mut spans = vec![];
        for (r, t) in std::mem::take(&mut self.spans) {
            if r.start < at {
                spans.push((r.start..r.end.min(at), t));
            }
            if r.end > old_end {
                spans.push((shift(r.start.max(old_end))..shift(r.end), t));
            }
        }
        let fresh = animating() && new_end > at;
        if fresh {
            spans.push((at..new_end, now));
        }
        spans.retain(|(r, _)| r.start < r.end);
        spans.sort_by_key(|(r, _)| r.start);
        self.spans = spans;
        self.text = new.to_string();
        fresh
    }

    /// The stretches still fading, with their opacity now; the settled ones
    /// are dropped.
    pub fn fades(&mut self, m: &MotionTokens) -> Vec<(std::ops::Range<usize>, f32)> {
        self.fades_at(Instant::now(), m)
    }

    fn fades_at(&mut self, now: Instant, m: &MotionTokens) -> Vec<(std::ops::Range<usize>, f32)> {
        let fade = Duration::from_millis(super::motion::played(m.reveal_fade_ms));
        self.spans.retain(|(_, at)| now.saturating_duration_since(*at) < fade);
        self.spans
            .iter()
            .map(|(r, at)| (r.clone(), opacity(now.saturating_duration_since(*at), m)))
            .collect()
    }

    pub fn live(&self) -> bool {
        !self.spans.is_empty()
    }
}

/// A message sent this long ago or less rises into place when drawn.
const JUST_SENT: Duration = Duration::from_millis(1500);

/// Your message as you send it: it rises 4px and fades in over
/// `reveal_send_ms`, whole. Only a message just sent, and only the first
/// time it is drawn: an old chat, or one scrolled back to, never replays.
pub fn sent_rise(
    row: gpui::AnyElement,
    id: gpui::SharedString,
    sent: std::time::SystemTime,
    t: &crate::theme::Theme,
) -> gpui::AnyElement {
    use gpui::{div, prelude::*, px, AnimationExt as _};
    let ms = super::motion::played(t.motion.reveal_send_ms);
    let fresh = sent.elapsed().is_ok_and(|age| age < JUST_SENT);
    let rising = fresh && animating() && super::motion::first_seen(&id, ms).is_some();
    let box_el = div().w_full().child(row);
    if !rising {
        return box_el.into_any_element();
    }
    box_el
        .with_animation(
            id,
            gpui::Animation::new(Duration::from_millis(ms)).with_easing(gpui::ease_out_quint()),
            |d, k| d.opacity(k).mt(px(4. * (1. - k))).mb(px(-4. * (1. - k))),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens() -> MotionTokens {
        MotionTokens::default()
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn the_shown_text_never_lags_more_than_the_bound() {
        let m = tokens();
        let t0 = Instant::now();
        let src = "x".repeat(3000);
        let mut c = Clock::new("", true, t0);
        // A big burst arrives at once: it is all shown within the lag
        // (and a frame), whatever its size.
        let mut now = t0;
        for _ in 0..((m.reveal_lag_ms / 16) + 2) {
            now += ms(16);
            c.step(&src, now, &m, Unit::Words);
        }
        assert_eq!(c.shown, src.len());
        // Text that arrives slowly still shows at `reveal_cps` a second or
        // quicker: never stalled until the lag forces it.
        let src = "y".repeat(400);
        let mut c = Clock::new("", true, t0);
        c.step(&src, t0, &m, Unit::Words);
        let s = c.step(&src, t0 + ms(16), &m, Unit::Words);
        assert!(s.upto >= (m.reveal_cps * 0.016) as usize, "{}", s.upto);
    }

    #[test]
    fn stops_fall_on_characters_and_whole_words() {
        let src = "Hello wörld 🙂 and the rest";
        // Never inside a character.
        for n in 0..src.chars().count() {
            let s = stop_at(src, 0, n, Unit::Words);
            assert!(src.is_char_boundary(s));
        }
        // "Hel" moves on to the end of "Hello", two characters away.
        assert_eq!(&src[..stop_at(src, 0, 3, Unit::Words)], "Hello");
        // "Hello w" moves on to "Hello wörld", past the ö.
        assert_eq!(&src[..stop_at(src, 0, 7, Unit::Words)], "Hello wörld");
        // The emoji is whole.
        let at = stop_at(src, 0, 13, Unit::Words);
        assert_eq!(&src[..at], "Hello wörld 🙂");
        // A word longer than the reach stops where the pace says.
        let long = "abcdefghijklmnopqrstuvwxyz end";
        assert_eq!(stop_at(long, 0, 3, Unit::Words), 3);
        // Output stops only at a line's end, however long the line.
        let out = "first line\nsecond, longer line\nlast";
        assert_eq!(&out[..stop_at(out, 0, 2, Unit::Lines)], "first line\n");
        assert_eq!(&out[..stop_at(out, 11, 1, Unit::Lines)], "first line\nsecond, longer line\n");
        assert_eq!(stop_at(out, 31, 1, Unit::Lines), out.len());
    }

    #[test]
    fn a_new_piece_settles_to_whole_and_never_dims() {
        let m = tokens();
        let mut last = 0.;
        for a in (0..=m.reveal_fade_ms + 40).step_by(10) {
            let o = opacity(ms(a), &m);
            assert!(o >= last);
            last = o;
        }
        assert!((opacity(ms(0), &m) - m.reveal_start_opacity).abs() < 1e-6);
        assert!((last - 1.).abs() < 1e-6);
    }

    #[test]
    fn text_there_at_first_sight_shows_at_once() {
        let m = tokens();
        let t0 = Instant::now();
        // An old reply, or one opened mid-stream and long already.
        let mut c = Clock::new("done long ago", false, t0);
        assert_eq!(c.step("done long ago", t0, &m, Unit::Words), Shown::whole("done long ago"));
        let long = "word ".repeat(100);
        let mut c = Clock::new(&long, true, t0);
        assert_eq!(c.step(&long, t0, &m, Unit::Words).upto, long.len());
        assert!(!c.live(t0));
        // The first words of a new reply write in.
        let mut c = Clock::new("Sure, ", true, t0);
        assert_eq!(c.shown, 0);
        assert!(c.step("Sure, ", t0, &m, Unit::Words).upto < "Sure, ".len());
        assert!(c.live(t0));
    }

    #[test]
    fn a_settled_or_unseen_text_asks_for_no_frames() {
        let m = tokens();
        let t0 = Instant::now();
        let src = "Sure, here it is.";
        let mut c = Clock::new(src, true, t0);
        let mut now = t0;
        while c.step(src, now, &m, Unit::Words).upto < src.len() {
            now += ms(16);
        }
        assert!(c.live(now), "its last words still fade");
        now += ms(m.reveal_fade_ms + 20);
        c.step(src, now, &m, Unit::Words);
        assert!(!c.live(now), "written in and settled");
        // Still writing in, but scrolled out of sight.
        let mut c = Clock::new(src, true, t0);
        c.step(src, t0, &m, Unit::Words);
        assert!(!c.live(t0 + UNSEEN + ms(1)));
    }

    #[test]
    fn reduced_motion_or_the_setting_off_shows_text_at_once() {
        let m = tokens();
        set_enabled(false);
        let s = step_at("off", "Sure, here", true, &m, Instant::now(), Unit::Words);
        set_enabled(true);
        assert_eq!(s, Shown::whole("Sure, here"));
    }

    #[test]
    fn a_reply_that_ends_early_still_writes_in_fully() {
        let m = tokens();
        let t0 = Instant::now();
        let src = "The whole answer arrived in one go, then the turn ended.";
        let mut c = Clock::new("", true, t0);
        let mut now = t0;
        // No longer streaming: nothing new arrives, the rest still shows.
        for _ in 0..40 {
            now += ms(16);
            c.step(src, now, &m, Unit::Words);
        }
        assert_eq!(c.shown, src.len());
        // And once the last piece has faded, it is settled.
        now += ms(m.reveal_fade_ms + 1);
        let s = c.step(src, now, &m, Unit::Words);
        assert!(s.fades.is_empty());
        assert!(!c.live(now));
    }

    #[test]
    fn each_piece_fades_from_where_the_last_ended() {
        let m = tokens();
        let t0 = Instant::now();
        let src = "one two three four five six seven";
        let mut c = Clock::new("", true, t0);
        c.step(src, t0, &m, Unit::Words);
        c.step(src, t0 + ms(40), &m, Unit::Words);
        c.vis = src[..c.shown].chars().count();
        let first = c.vis;
        let s = c.step(src, t0 + ms(80), &m, Unit::Words);
        // Two pieces: the older brighter, the newer starting where it ended.
        assert_eq!(s.fades.len(), 2);
        assert_eq!(s.fades[0].to, first);
        assert_eq!(s.fades[1].from, first);
        assert!(s.fades[0].alpha > s.fades[1].alpha);
    }

    #[test]
    fn an_insert_is_found_between_what_stayed() {
        // Typed at the end, in the middle, pasted over a selection.
        assert_eq!(insert_diff("Hello", "Hello!"), (5, 5, 6));
        assert_eq!(insert_diff("Hello wörld", "Hello big wörld"), (6, 6, 10));
        assert_eq!(insert_diff("one two", "one 2"), (4, 7, 5));
        // A repeated letter: the change is not counted twice.
        assert_eq!(insert_diff("aa", "aaa"), (2, 2, 3));
        // Deleting inserts nothing.
        let (at, _, end) = insert_diff("Hello", "Hell");
        assert_eq!(at, end);
        // Emoji stay whole.
        let (at, _, end) = insert_diff("hi ", "hi 🙂");
        assert_eq!(&"hi 🙂"[at..end], "🙂");
    }

    #[test]
    fn typed_stretches_never_overlap_and_follow_the_text() {
        let m = tokens();
        let t0 = Instant::now();
        let mut typed = Typed::default();
        assert!(typed.changed_at("Hello", t0));
        assert!(typed.changed_at("Hello world", t0 + ms(30)));
        // Typed in the middle: the stretch after it moves along.
        assert!(typed.changed_at("Hello big world", t0 + ms(60)));
        let fades = typed.fades_at(t0 + ms(60), &m);
        let text = "Hello big world";
        for w in fades.windows(2) {
            assert!(w[0].0.end <= w[1].0.start, "{fades:?}");
        }
        let pieces: Vec<&str> = fades.iter().map(|(r, _)| &text[r.clone()]).collect();
        assert_eq!(pieces, vec!["Hello", " ", "big ", "world"]);
        // The newest is the faintest.
        assert!(fades[2].1 < fades[0].1);
        // Deleting adds no fade, and all settle.
        assert!(!typed.changed_at("Hello world", t0 + ms(70)));
        assert!(typed.fades_at(t0 + ms(400), &m).is_empty());
        assert!(!typed.live());
    }
}
