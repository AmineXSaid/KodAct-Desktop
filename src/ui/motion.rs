//! Motion settings shared by the animated pieces.

/// Motion turned down: still frames instead. Windows' own setting decides
/// (Settings > Accessibility > Visual effects > Animation effects off), or
/// `KODACT_REDUCED_MOTION=1` (`0` forces motion on). Read once per run.
pub fn reduced_motion() -> bool {
    static REDUCED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *REDUCED.get_or_init(|| match std::env::var("KODACT_REDUCED_MOTION").as_deref() {
        Ok("1") => true,
        Ok("0") => false,
        _ => system_animations_off(),
    })
}

/// Windows' "Animation effects" switch, off.
#[cfg(windows)]
fn system_animations_off() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION,
    };
    let mut on: i32 = 1;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL to the pointer given.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            &mut on as *mut i32 as *mut core::ffi::c_void,
            0,
        )
    };
    ok != 0 && on == 0
}

#[cfg(not(windows))]
fn system_animations_off() -> bool {
    false
}

/// For looking at a transition frame by frame: `KODACT_SLOW_MOTION=8` plays
/// every one eight times slower.
fn slowed() -> f32 {
    std::env::var("KODACT_SLOW_MOTION")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|f| *f >= 1.)
        .unwrap_or(1.)
}

/// `ms` as played: 1ms under reduced motion, longer in slow motion.
pub fn played(ms: u64) -> u64 {
    if reduced_motion() {
        1
    } else {
        (ms as f32 * slowed()) as u64
    }
}

thread_local! {
    static CHANGED: std::cell::RefCell<std::collections::HashMap<String, (u64, Option<std::time::Instant>)>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// `key` drawn with `value` now: when the value last changed, while that is
/// under `ms` (as played) ago. The first sight of a key is no change, so a
/// transition plays when its state changes in view, never when it is first
/// drawn. View memory only.
pub fn changed_at(key: &str, value: u64, ms: u64) -> Option<std::time::Instant> {
    let window = std::time::Duration::from_millis(played(ms));
    let now = std::time::Instant::now();
    CHANGED.with(|m| {
        let mut m = m.borrow_mut();
        let e = m.entry(key.to_string()).or_insert((value, None));
        if e.0 != value {
            *e = (value, Some(now));
        }
        e.1.filter(|at| now.duration_since(*at) < window)
    })
}

thread_local! {
    static FIRST: std::cell::RefCell<std::collections::HashMap<String, std::time::Instant>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// When `key` was first drawn, while that is under `ms` (as played) ago:
/// an arrival plays once, not again when the element is drawn anew (a
/// scroll back, a chat reopened).
pub fn first_seen(key: &str, ms: u64) -> Option<std::time::Instant> {
    let window = std::time::Duration::from_millis(played(ms));
    FIRST.with(|m| {
        let at = *m.borrow_mut().entry(key.to_string()).or_insert_with(std::time::Instant::now);
        (at.elapsed() < window).then_some(at)
    })
}

thread_local! {
    static MEASURED: std::cell::RefCell<std::collections::HashMap<String, f32>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// A child that notes its parent's height under `key` as it lays out
/// (absolute, the parent's full size, painting nothing), so a fold can
/// start from the height the element last had (`measured`).
pub fn measure(key: String) -> gpui::AnyElement {
    use gpui::{prelude::*, Styled};
    gpui::canvas(
        move |bounds, _, _| {
            MEASURED.with(|m| m.borrow_mut().insert(key, f32::from(bounds.size.height)));
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The height `measure` last noted under `key`.
pub fn measured(key: &str) -> Option<f32> {
    MEASURED.with(|m| m.borrow().get(key).copied())
}

pub use crate::theme::easing::{ease_move, ease_out};

/// Returns `reduced_ms` when reduced motion is active, otherwise `normal_ms`
/// (scaled by slow-motion factor).
pub fn fade_only_ms(normal_ms: u64, reduced_ms: u64) -> u64 {
    played(if reduced_motion() { reduced_ms } else { normal_ms })
}

fn once(ms: u64) -> gpui::Animation {
    gpui::Animation::new(std::time::Duration::from_millis(played(ms)))
        .with_easing(gpui::ease_out_quint())
}

/// Menu arrival: soft quartic deceleration so fade and glide track together smoothly.
fn menu_once(ms: u64) -> gpui::Animation {
    gpui::Animation::new(std::time::Duration::from_millis(played(ms)))
        .with_easing(|k: f32| 1. - (1. - k).powi(4))
}

/// Leaving: slow at first, then gone (the reverse of `ease_out_quint`).
fn leave(ms: u64) -> gpui::Animation {
    gpui::Animation::new(std::time::Duration::from_millis(played(ms))).with_easing(|k: f32| k * k)
}

/// Menu exit: immediate, silky deceleration toward the anchor.
fn menu_leave(ms: u64) -> gpui::Animation {
    gpui::Animation::new(std::time::Duration::from_millis(played(ms)))
        .with_easing(|k: f32| 1. - (1. - k).powi(3))
}

/// A spring that runs a little past its rest and settles back.
fn spring(k: f32) -> f32 {
    let (c1, c3) = (1.4_f32, 2.4_f32);
    1. + c3 * (k - 1.).powi(3) + c1 * (k - 1.).powi(2)
}

/// What a window shows as it opens, rests and leaves. A window's flag goes
/// off the moment it closes, wherever that happens; `Presence` keeps what
/// it showed for the beat its exit takes, so the window can leave rather
/// than vanish. One per window, in the view that draws it.
pub struct Presence<K> {
    shown: Option<K>,
    left_at: Option<std::time::Instant>,
}

impl<K> Default for Presence<K> {
    fn default() -> Self {
        Self {
            shown: None,
            left_at: None,
        }
    }
}

impl<K: Clone> Presence<K> {
    /// What to draw: the open window's key (`false`), or the one just closed
    /// while it leaves for `out_ms` (`true`); None once it has gone.
    pub fn frame(
        &mut self,
        now: Option<K>,
        out_ms: u64,
        window: &mut gpui::Window,
    ) -> Option<(K, bool)> {
        if let Some(k) = now {
            self.shown = Some(k.clone());
            self.left_at = None;
            return Some((k, false));
        }
        if reduced_motion() {
            self.shown = None;
            self.left_at = None;
            return None;
        }
        let k = self.shown.clone()?;
        let left = *self.left_at.get_or_insert_with(std::time::Instant::now);
        if left.elapsed() >= std::time::Duration::from_millis(played(out_ms)) {
            self.shown = None;
            self.left_at = None;
            return None;
        }
        // Drawn again until it has gone, then once more without it.
        window.request_animation_frame();
        Some((k, true))
    }
}

/// Smooth bidirectional interpolation (`0.0` ↔ `1.0`) for a boolean state
/// (such as expanding a document pane into full-screen focus mode and
/// returning it to split view). Supports mid-flight reversal and respects
/// `KODACT_REDUCED_MOTION` and `KODACT_SLOW_MOTION`.
#[derive(Default)]
pub struct Tween {
    target: bool,
    from: f32,
    started: Option<std::time::Instant>,
    last_value: f32,
}

impl Tween {
    /// Current eased progress in `0.0..=1.0`, requesting another frame
    /// while the transition is still in flight.
    pub fn value(
        &mut self,
        target: bool,
        enter_ms: u64,
        exit_ms: u64,
        window: &mut gpui::Window,
    ) -> f32 {
        let goal = if target { 1.0 } else { 0.0 };
        if reduced_motion() {
            self.target = target;
            self.from = goal;
            self.started = None;
            self.last_value = goal;
            return goal;
        }
        if target != self.target {
            self.from = self.last_value;
            self.target = target;
            self.started = Some(std::time::Instant::now());
        }
        let Some(started) = self.started else {
            self.last_value = goal;
            return goal;
        };
        let dur_ms = played(if target { enter_ms } else { exit_ms }).max(1);
        let raw = (started.elapsed().as_secs_f32() / (dur_ms as f32 / 1000.0)).clamp(0.0, 1.0);
        // Entering: poised quintic ease-out; exiting: crisp quartic ease-out.
        let eased = if target {
            1.0 - (1.0 - raw).powi(5)
        } else {
            1.0 - (1.0 - raw).powi(4)
        };
        let val = self.from + (goal - self.from) * eased;
        self.last_value = val;
        if raw >= 1.0 {
            self.started = None;
            self.from = goal;
            self.last_value = goal;
            goal
        } else {
            window.request_animation_frame();
            val
        }
    }
}

/// A dialog (Settings, the shortcuts, the map, a confirmation): it rises
/// 14px into place as it fades in over its dimmed backdrop; leaving, it
/// sinks 6px and fades, slow at first. The steady, weighty one.
pub fn dialog<E: gpui::Styled + gpui::IntoElement + 'static>(
    el: E,
    id: &str,
    leaving: bool,
    t: &crate::theme::Theme,
) -> gpui::AnyElement {
    use gpui::{prelude::*, px, AnimationExt as _, SharedString};
    if reduced_motion() && !leaving {
        return el.into_any_element();
    }
    if leaving {
        el.with_animation(
            SharedString::from(format!("{id}-out")),
            leave(t.size.window_out_ms),
            |d, k| gone(d.opacity(1. - k), k).mt(px(6. * k)),
        )
        .into_any_element()
    } else {
        el.with_animation(
            SharedString::from(format!("{id}-in")),
            once(t.size.window_in_ms),
            |d, k| d.opacity(k).mt(px(14. * (1. - k))),
        )
        .into_any_element()
    }
}

/// The backdrop under a dialog, dimming as it opens and clearing as it
/// leaves, in step with it.
pub fn backdrop<E: gpui::Styled + gpui::IntoElement + 'static>(
    el: E,
    id: &str,
    color: gpui::Hsla,
    leaving: bool,
    t: &crate::theme::Theme,
) -> gpui::AnyElement {
    use gpui::{prelude::*, AnimationExt as _, SharedString};
    if reduced_motion() && !leaving {
        return el.bg(color).into_any_element();
    }
    let (anim, key) = if leaving {
        (leave(t.size.window_out_ms), format!("{id}-out"))
    } else {
        (once(t.size.window_in_ms), format!("{id}-in"))
    };
    el.with_animation(SharedString::from(key), anim, move |d, k| {
        let k = if leaving { 1. - k } else { k };
        d.bg(gpui::Hsla {
            a: color.a * k,
            ..color
        })
    })
    .into_any_element()
}

/// The command palette: it drops 10px from above as it fades in, as a
/// spotlight does; leaving, it lifts back up and fades, smoothly.
pub fn spotlight<E: gpui::Styled + gpui::IntoElement + 'static>(
    el: E,
    id: &str,
    leaving: bool,
    t: &crate::theme::Theme,
) -> gpui::AnyElement {
    use gpui::{prelude::*, px, AnimationExt as _, SharedString};
    if reduced_motion() && !leaving {
        return el.into_any_element();
    }
    if leaving {
        el.with_animation(
            SharedString::from(format!("{id}-out")),
            menu_leave(t.size.menu_out_ms),
            |d, k| d.opacity((1. - k).powf(1.25)).mt(px(-8. * k)),
        )
        .into_any_element()
    } else {
        el.with_animation(
            SharedString::from(format!("{id}-in")),
            menu_once(t.size.pop_in_ms + 60),
            |d, k| d.opacity(k.powf(0.8)).mt(px(-10. * (1. - k))),
        )
        .into_any_element()
    }
}

/// A menu at its anchor (the title bar's, the sidebar's, a chat's): it
/// glides 8–10px smoothly out from its anchor while fading in without clipping
/// shadows; leaving, it settles 8px back toward its anchor while fading cleanly.
/// `up`: it opens upward (anchored by its foot, so bottom margin moves it).
pub fn unfold<E: gpui::Styled + gpui::IntoElement + 'static>(
    el: E,
    id: &str,
    up: bool,
    leaving: bool,
    t: &crate::theme::Theme,
) -> gpui::AnyElement {
    use gpui::{prelude::*, px, AnimationExt as _, SharedString};
    if reduced_motion() && !leaving {
        return if up { el.mb(px(8.)) } else { el }
            .into_any_element();
    }
    if leaving {
        el.with_animation(
            SharedString::from(format!("{id}-out")),
            menu_leave(t.size.menu_out_ms),
            move |d, k| {
                let d = gone(d.opacity((1. - k).powf(1.25)), k);
                if up {
                    d.mb(px(8. * (1. - k)))
                } else {
                    d.mt(px(-8. * k))
                }
            },
        )
        .into_any_element()
    } else {
        el.with_animation(
            SharedString::from(format!("{id}-in")),
            menu_once(t.size.pop_in_ms + 60),
            move |d, k| {
                let d = d.opacity(k.powf(0.8));
                if up {
                    d.mb(px(8. * k))
                } else {
                    d.mt(px(-10. * (1. - k)))
                }
            },
        )
        .into_any_element()
    }
}

/// A question that needs an answer (delete, revert, a password): it opens
/// by drawing its edge in `accent` (`edge_draw`), and leaves as a dialog
/// does, sinking away.
pub fn alert(
    body: gpui::Stateful<gpui::Div>,
    id: &str,
    accent: gpui::Hsla,
    leaving: bool,
    t: &crate::theme::Theme,
) -> gpui::AnyElement {
    if leaving {
        dialog(body, id, true, t)
    } else {
        edge_draw(body, format!("{id}-in"), accent, 0., t)
    }
}

/// A leaving element at the end of its way out: hidden, so it neither
/// paints nor takes a click while it waits to be dropped.
fn gone<E: gpui::Styled>(d: E, k: f32) -> E {
    if k >= 1. {
        d.invisible()
    } else {
        d
    }
}

/// Keeps something that just closed on screen while it leaves. `now` is
/// what is open (`None` when shut); the answer is what to draw and whether
/// it is leaving: the last open value is held for `out_ms` after it shuts,
/// so its menu, bar or card can play its way out instead of vanishing.
/// Needs no window: the leaving animation itself asks for the frames.
pub fn linger<K: Clone + 'static>(key: &str, now: Option<K>, out_ms: u64) -> Option<(K, bool)> {
    use std::any::Any;
    thread_local! {
        static HELD: std::cell::RefCell<std::collections::HashMap<String, (Box<dyn Any>, Option<std::time::Instant>)>> =
            std::cell::RefCell::new(std::collections::HashMap::new());
    }
    HELD.with(|held| {
        let mut held = held.borrow_mut();
        if let Some(v) = now {
            held.insert(key.to_string(), (Box::new(v.clone()), None));
            return Some((v, false));
        }
        if reduced_motion() {
            held.remove(key);
            return None;
        }
        let (v, since) = held.get_mut(key)?;
        let since = *since.get_or_insert_with(std::time::Instant::now);
        let kept = v.downcast_ref::<K>().cloned();
        match kept {
            Some(v) if lingers(since.elapsed(), played(out_ms)) => Some((v, true)),
            _ => {
                held.remove(key);
                None
            }
        }
    })
}

/// Whether something that shut `elapsed` ago is still on its way out.
pub fn lingers(elapsed: std::time::Duration, out_ms: u64) -> bool {
    elapsed < std::time::Duration::from_millis(out_ms)
}

/// A menu that hangs below what opened it (the terminal's shell list, a
/// right-click menu): it glides cleanly down into place and fades softly out
/// toward its anchor.
pub fn drop_menu(
    body: gpui::Stateful<gpui::Div>,
    id: &str,
    leaving: bool,
    t: &crate::theme::Theme,
) -> gpui::AnyElement {
    unfold(body, id, false, leaving, t)
}

/// A menu over the composer (the model, the mode, the design chips, the +):
/// it glides 10px upward into place with quartic easing on open and settles back
/// 8px toward its trigger on close. `lift` is its bottom margin at rest.
pub fn composer_menu(
    body: gpui::Stateful<gpui::Div>,
    id: &str,
    lift: f32,
    leaving: bool,
    t: &crate::theme::Theme,
) -> gpui::AnyElement {
    use gpui::{prelude::*, px, AnimationExt as _, SharedString};
    if reduced_motion() && !leaving {
        return body.mb(px(lift)).into_any_element();
    }
    if leaving {
        body.with_animation(
            SharedString::from(format!("{id}-out")),
            menu_leave(t.size.menu_out_ms),
            move |d, k| gone(d.opacity((1. - k).powf(1.25)), k).mb(px(lift - 8. * k)),
        )
        .into_any_element()
    } else {
        body.with_animation(
            SharedString::from(format!("{id}-in")),
            menu_once(t.size.pop_in_ms + 60),
            move |d, k| d.opacity(k.powf(0.8)).mb(px(lift - 10. * (1. - k))),
        )
        .into_any_element()
    }
}

/// A notice at the foot of the window: it springs up 18px, running a hair
/// past its rest; leaving, it drops 10px and fades. The lively one.
pub fn notice<E: gpui::Styled + gpui::IntoElement + 'static>(
    el: E,
    id: &str,
    leaving: bool,
    t: &crate::theme::Theme,
) -> gpui::AnyElement {
    use gpui::{prelude::*, px, AnimationExt as _, SharedString};
    if leaving {
        el.with_animation(
            SharedString::from(format!("{id}-out")),
            leave(t.size.window_out_ms),
            |d, k| gone(d.opacity(1. - k), k).mb(px(-10. * k)),
        )
        .into_any_element()
    } else {
        let anim =
            gpui::Animation::new(std::time::Duration::from_millis(played(t.size.toast_in_ms)));
        el.with_animation(SharedString::from(format!("{id}-in")), anim, |d, k| {
            d.opacity((k * 2.5).min(1.)).mb(px(-18. * (1. - spring(k))))
        })
        .into_any_element()
    }
}

/// How long a panel takes to close: its content fades first (fast, 120),
/// then its width closes (base, 200). The presences that keep a panel on
/// screen while it leaves wait this long.
pub fn close_ms(t: &crate::theme::Theme) -> u64 {
    t.size.pop_in_ms + t.size.panel_out_ms
}

/// Where a closing panel is at `elapsed` of `close_ms` (both as played):
/// the content's opacity, then the share of its width that is left. The
/// content is gone before the width starts to close.
fn close_at(elapsed: f32, fade_ms: f32, width_ms: f32) -> (f32, f32) {
    let fade = (elapsed / fade_ms.max(1.)).clamp(0., 1.);
    let shut = ((elapsed - fade_ms) / width_ms.max(1.)).clamp(0., 1.);
    (1. - fade, 1. - gpui::ease_in_out(shut))
}

/// Where an opening panel is at `elapsed` (as played): the share of its
/// width, over `width_ms`, and its content's progress, which starts `lag_ms`
/// after the width and runs `rise_ms`.
fn open_at(elapsed: f32, width_ms: f32, lag_ms: f32, rise_ms: f32) -> (f32, f32) {
    let width = (elapsed / width_ms.max(1.)).clamp(0., 1.);
    let rise = ((elapsed - lag_ms) / rise_ms.max(1.)).clamp(0., 1.);
    (gpui::ease_out_quint()(width), gpui::ease_out_quint()(rise))
}

/// The content starts this long after the width (fast, shorter than a hover).
const OPEN_LAG_MS: u64 = 40;
/// And rises this far as it fades in.
const OPEN_RISE_PX: f32 = 8.;

/// How a bar (the sidebar, the side panel) moves as it opens or closes. The
/// bar and its toggle's icon in the title bar both read their place from
/// [`bar_open_at`], so the icon moves in step with the bar it opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BarMove {
    /// One eased move over `panel_in_ms`: the sidebar between its rail and
    /// its width (both ways), the side panel opening below the chat.
    Ease,
    /// The side panel beside the chat: `slide_in` as it opens, `slide_out`
    /// (content fades, then the width closes) as it closes.
    #[default]
    Slide,
    /// No motion: it is at rest at once (full screen, below the chat as it
    /// closes, reduced motion).
    Still,
}

/// The theme's durations a bar's move is made of (ms, as set).
#[derive(Clone, Copy, Debug)]
pub struct BarTimes {
    panel_in: u64,
    pop_in: u64,
    panel_out: u64,
    window_in: u64,
}

impl BarTimes {
    pub fn of(t: &crate::theme::Theme) -> Self {
        Self {
            panel_in: t.size.panel_in_ms,
            pop_in: t.size.pop_in_ms,
            panel_out: t.size.panel_out_ms,
            window_in: t.size.window_in_ms,
        }
    }
}

/// How long a bar's move takes, as played (ms).
pub fn bar_ms(m: BarMove, opening: bool, t: BarTimes) -> f32 {
    if reduced_motion() {
        return 0.;
    }
    match m {
        BarMove::Still => 0.,
        BarMove::Ease => played(t.panel_in) as f32,
        BarMove::Slide if opening => (played(OPEN_LAG_MS) as f32
            + played(t.window_in) as f32)
            .max(played(t.panel_in) as f32),
        BarMove::Slide => played(t.pop_in) as f32 + played(t.panel_out) as f32,
    }
}

/// How open a bar is (0 shut, 1 open) `elapsed` ms (as played) into its
/// move. The one curve each bar's width and its toggle's icon both follow.
pub fn bar_open_at(m: BarMove, opening: bool, elapsed: f32, t: BarTimes) -> f32 {
    let rest = if opening { 1. } else { 0. };
    if reduced_motion() {
        return rest;
    }
    match m {
        BarMove::Still => rest,
        BarMove::Ease => {
            let k = gpui::ease_out_quint()((elapsed / bar_ms(m, opening, t).max(1.)).clamp(0., 1.));
            if opening {
                k
            } else {
                1. - k
            }
        }
        BarMove::Slide if opening => {
            open_at(
                elapsed,
                played(t.panel_in) as f32,
                played(OPEN_LAG_MS) as f32,
                played(t.window_in) as f32,
            )
            .0
        }
        BarMove::Slide => {
            close_at(
                elapsed,
                played(t.pop_in) as f32,
                played(t.panel_out) as f32,
            )
            .1
        }
    }
}

/// The reverse of `slide_in`: the side panel's content fades first (fast),
/// then its width closes (base) and the chat eases wider.
pub fn slide_out(
    pane: gpui::AnyElement,
    width: f32,
    id: &str,
    t: &crate::theme::Theme,
) -> gpui::AnyElement {
    use gpui::{div, prelude::*, px, AnimationExt as _, SharedString};
    let (fade_ms, width_ms) = (
        played(t.size.pop_in_ms) as f32,
        played(t.size.panel_out_ms) as f32,
    );
    let total = bar_ms(BarMove::Slide, false, BarTimes::of(t)).max(fade_ms + width_ms);
    let bar_t = BarTimes::of(t);
    // Linear: each phase eases itself.
    let anim = |name: &str| {
        (
            SharedString::from(format!("{id}-{name}")),
            gpui::Animation::new(std::time::Duration::from_millis(total as u64)),
        )
    };
    let (wid, wanim) = anim("out");
    let (cid, canim) = anim("out-content");
    div()
        .relative()
        .flex_none()
        .h_full()
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .w(px(width))
                .flex()
                .child(pane)
                .with_animation(cid, canim, move |d, k| {
                    d.opacity(close_at(k * total, fade_ms, width_ms).0)
                }),
        )
        .with_animation(wid, wanim, move |d, k| {
            d.w(px(width * bar_open_at(BarMove::Slide, false, k * total, bar_t)))
        })
        .into_any_element()
}

/// The side panel sliding in from the right edge as it opens: its width grows
/// from nothing to `width` (slow, 280) while the chat beside it eases
/// narrower; its content rises 8px and fades in, starting 40ms after the
/// width. Below the chat (a narrow window) it is left as it is
/// (`split_in` plays that one).
pub fn slide_in(
    pane: gpui::AnyElement,
    width: f32,
    below: bool,
    t: &crate::theme::Theme,
) -> gpui::AnyElement {
    use gpui::{div, prelude::*, px, AnimationExt as _};
    if below || reduced_motion() {
        // Below the chat (or under reduced motion) the pane stays at its
        // resting size immediately.
        return pane;
    }
    let (width_ms, lag_ms) = (
        played(t.size.panel_in_ms) as f32,
        played(OPEN_LAG_MS) as f32,
    );
    let rise_ms = played(t.size.window_in_ms) as f32;
    let total = bar_ms(BarMove::Slide, true, BarTimes::of(t)).max(1.);
    let bar_t = BarTimes::of(t);
    let timed = move || gpui::Animation::new(std::time::Duration::from_millis(total as u64));
    // The panel keeps its full width inside, pinned to the wrapper's left
    // edge, so it moves in with that edge rather than being uncovered.
    div()
        .relative()
        .flex_none()
        .h_full()
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .w(px(width))
                .flex()
                .child(pane)
                .with_animation("side-panel-in-content", timed(), move |d, k| {
                    let (_, rise) = open_at(k * total, width_ms, lag_ms, rise_ms);
                    d.opacity(rise).mt(px(OPEN_RISE_PX * (1. - rise)))
                }),
        )
        .with_animation("side-panel-in", timed(), move |d, k| {
            d.w(px(width * bar_open_at(BarMove::Slide, true, k * total, bar_t)))
        })
        .into_any_element()
}

/// The panel moving beside the chat to below it: it keeps the share of the
/// height it ends with (`share` of the stage), and its content slides up from
/// the foot of that share as it fades in, over `panel_in_ms`.
pub fn split_in(pane: gpui::AnyElement, share: f32, t: &crate::theme::Theme) -> gpui::AnyElement {
    use gpui::{div, prelude::*, relative, AnimationExt as _};
    let wrap = div()
        .relative()
        .flex_none()
        .w_full()
        .h(relative(share))
        .overflow_hidden();
    let inner = div()
        .absolute()
        .left_0()
        .w_full()
        .h_full()
        .flex()
        .child(pane);
    if reduced_motion() {
        return wrap.child(inner.top_0()).into_any_element();
    }
    let total = bar_ms(BarMove::Ease, true, BarTimes::of(t)).max(1.);
    let bar_t = BarTimes::of(t);
    wrap.child(inner.with_animation(
        "side-panel-split",
        gpui::Animation::new(std::time::Duration::from_millis(total as u64)),
        move |d, k| {
            let k = bar_open_at(BarMove::Ease, true, k * total, bar_t);
            d.top(relative(1. - k)).opacity((k * 2.).min(1.))
        },
    ))
    .into_any_element()
}

/// How far the incoming view of a push travels, in px.
const PUSH_PX: f32 = 24.;

/// A detail view pushed over its list (a file opened from the Files tab) and
/// pulled back. `Push` keeps what the detail was, so it can leave as the list
/// returns, for `ms`.
pub struct Push<K> {
    /// The detail the last frame showed.
    shown: Option<K>,
    /// When the detail last came or went, and which way.
    moved: Option<(std::time::Instant, bool)>,
    /// The detail that last went, kept while it leaves.
    left: Option<K>,
}

impl<K> Default for Push<K> {
    fn default() -> Self {
        Self {
            shown: None,
            moved: None,
            left: None,
        }
    }
}

/// What a push draws.
#[derive(Debug, PartialEq)]
pub enum PushFrame<K> {
    /// The list, at rest.
    List,
    /// The detail, at rest.
    Detail,
    /// The detail arriving over the list; progress `0..1`, eased.
    Forward(f32),
    /// The detail (kept) leaving, the list returning; progress `0..1`, eased.
    Back(K, f32),
}

impl<K: Clone + PartialEq> Push<K> {
    /// The frame for `detail` (Some while a detail is open over the list),
    /// `elapsed` after `now` began it; `ms` is as played.
    fn step(&mut self, detail: Option<K>, now: std::time::Instant, ms: u64) -> PushFrame<K> {
        let was = self.shown.is_some();
        if detail.is_some() != was {
            self.moved = Some((now, detail.is_some()));
            if was {
                self.left = self.shown.clone();
            }
        }
        self.shown = detail.clone();
        if reduced_motion() {
            self.moved = None;
        }
        let at = self.moved.and_then(|(from, forward)| {
            let raw = now.duration_since(from).as_secs_f32() / (ms.max(1) as f32 / 1000.);
            (raw < 1.).then_some((raw, forward))
        });
        let Some((raw, forward)) = at else {
            self.moved = None;
            return if detail.is_some() {
                PushFrame::Detail
            } else {
                PushFrame::List
            };
        };
        let k = gpui::ease_out_quint()(raw);
        match (forward, self.left.clone()) {
            (true, _) => PushFrame::Forward(k),
            (false, Some(old)) => PushFrame::Back(old, k),
            (false, None) => PushFrame::List,
        }
    }

    /// `step`, asking for another frame while the push is in flight.
    pub fn frame(&mut self, detail: Option<K>, ms: u64, window: &mut gpui::Window) -> PushFrame<K> {
        let f = self.step(detail, std::time::Instant::now(), played(ms));
        if matches!(f, PushFrame::Forward(_) | PushFrame::Back(..)) {
            window.request_animation_frame();
        }
        f
    }
}

/// A push's two layers, at progress `k`: the list under (dimmed as the
/// detail covers it, `forward`; brought back as it leaves) and the detail
/// over it (24px in from the right while it fades in; going back, out to
/// the right as it fades). Both fill the same box.
pub fn push(
    list: gpui::AnyElement,
    detail: gpui::AnyElement,
    width: f32,
    forward: bool,
    k: f32,
) -> gpui::AnyElement {
    use gpui::{div, prelude::*, px};
    let (list_a, detail_a, dx) = if forward {
        (1. - 0.6 * k, k, PUSH_PX * (1. - k))
    } else {
        (0.4 + 0.6 * k, 1. - k, PUSH_PX * k)
    };
    div()
        .relative()
        .flex_none()
        .w(px(width))
        .h_full()
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .opacity(list_a)
                .child(list),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .size_full()
                .left(px(dx))
                .flex()
                .opacity(detail_a)
                .child(detail),
        )
        .into_any_element()
}

/// A panel tab arriving: it fades in while it shifts 6px in the direction
/// of its tab (from the right for a tab further along, from the left for
/// one before). Keyed by `id`, so each switch plays it.
pub fn tab_in<E: gpui::Styled + gpui::IntoElement + 'static>(
    el: E,
    id: impl Into<gpui::ElementId>,
    from_right: bool,
    t: &crate::theme::Theme,
) -> gpui::AnyElement {
    use gpui::{prelude::*, px, AnimationExt as _};
    if reduced_motion() {
        return el.into_any_element();
    }
    let sign = if from_right { 1. } else { -1. };
    el.with_animation(id, once(t.size.pop_in_ms), move |d, k| {
        d.opacity(k).relative().left(px(6. * sign * (1. - k)))
    })
    .into_any_element()
}

/// A list opening row by row: row `index` starts a beat after the one above
/// it and rises into place over `pop_in_ms`. Rows past the eighth share its
/// beat, so a long list never keeps you waiting.
pub fn stagger(t: &crate::theme::Theme, index: usize) -> gpui::Animation {
    if reduced_motion() {
        return once(1);
    }
    let rise = t.size.pop_in_ms as f32;
    let delay = (t.size.stagger_ms * index.min(8) as u64) as f32;
    let total = rise + delay;
    let ease = gpui::ease_out_quint();
    gpui::Animation::new(std::time::Duration::from_millis(total as u64))
        .with_easing(move |k| ease(((k * total - delay) / rise).clamp(0., 1.)))
}

/// A staggered row: fades in from a few pixels lower, a beat after the row
/// above it. `id` names the opening, so a new page of rows plays it again.
pub fn row_in(
    row: impl gpui::IntoElement + 'static,
    id: impl Into<gpui::ElementId>,
    index: usize,
    t: &crate::theme::Theme,
) -> gpui::AnyElement {
    use gpui::{div, prelude::*, px, AnimationExt as _};
    let box_el = div().flex_none().child(row);
    if reduced_motion() {
        return box_el.into_any_element();
    }
    box_el
        .with_animation(id, stagger(t, index), |d, k| {
            d.opacity(k).mt(px(4. * (1. - k))).mb(px(-4. * (1. - k)))
        })
        .into_any_element()
}

/// `row_in` for a row that fills its parent's width (a card in a grid).
pub fn row_in_full(
    row: impl gpui::IntoElement + 'static,
    id: impl Into<gpui::ElementId>,
    index: usize,
    t: &crate::theme::Theme,
) -> gpui::AnyElement {
    use gpui::{div, prelude::*, px, AnimationExt as _};
    let box_el = div().w_full().child(row);
    if reduced_motion() {
        return box_el.into_any_element();
    }
    box_el
        .with_animation(id, stagger(t, index), |d, k| {
            d.opacity(k).mt(px(4. * (1. - k))).mb(px(-4. * (1. - k)))
        })
        .into_any_element()
}

/// A window drawing itself as it opens: a jewel bar runs down its left edge
/// while the window rises a few pixels into place and fades in, then the bar
/// fades away, leaving the window as it rests. The caller positions `body`
/// and makes it `relative`; `lift` is its bottom margin at rest, for one
/// that opens upward from what anchors it.
pub fn edge_draw(
    body: gpui::Stateful<gpui::Div>,
    id: impl Into<gpui::ElementId>,
    accent: gpui::Hsla,
    lift: f32,
    t: &crate::theme::Theme,
) -> gpui::AnyElement {
    use gpui::{div, prelude::*, px, relative, AnimationExt as _};
    let inset = f32::from(t.radius.card);
    let line = t.radius.line;
    let bar = f32::from(t.size.edge_bar);
    let draw_ms = t.size.edge_draw_ms as f32;
    let ms = t.size.pop_in_ms + t.size.edge_draw_ms;
    // Linear time: the bar and the fade keep their own pace inside it.
    let anim = if reduced_motion() {
        gpui::Animation::new(std::time::Duration::from_millis(1))
    } else {
        gpui::Animation::new(std::time::Duration::from_millis(ms))
    };
    let split = draw_ms / ms as f32;
    let ease = gpui::ease_out_quint();
    body.with_animation(id, anim, move |d, k| {
        let draw = ease((k / split).min(1.));
        let rise = ease((k / (1. - split)).min(1.));
        let fade = ((k - split) / (1. - split)).clamp(0., 1.);
        d.opacity(rise)
            .mb(px(lift - 3. * (1. - rise)))
            .when(k < 1., |d| {
                d.child(
                    div()
                        .absolute()
                        .left_0()
                        .top(px(inset))
                        .bottom(px(inset))
                        .w(px(bar))
                        .child(
                            div()
                                .w_full()
                                .h(relative(draw))
                                .rounded(line)
                                .bg(accent.opacity(1. - fade)),
                        ),
                )
            })
    })
    .into_any_element()
}

/// A window or a page arriving: it fades in while it rises `rise` pixels into
/// place. Keyed by `id`, so a new page (another Settings section) plays it
/// again while the old one is simply gone: the content swaps, the frame stays.
pub fn rise_in<E: gpui::Styled + gpui::IntoElement + 'static>(
    el: E,
    id: impl Into<gpui::ElementId>,
    rise: f32,
    t: &crate::theme::Theme,
) -> gpui::AnyElement {
    use gpui::{prelude::*, px, AnimationExt as _};
    if reduced_motion() {
        return el.into_any_element();
    }
    el.with_animation(id, once(t.size.pop_in_ms), move |d, k| {
        d.opacity(k).mt(px(rise * (1. - k)))
    })
    .into_any_element()
}

/// A floating bar or badge (the browser's hints, a card at a pin): it rises
/// `rise` pixels into place as it fades in, as `rise_in`; leaving, it sinks
/// half of that back and fades, slow at first.
pub fn float<E: gpui::Styled + gpui::IntoElement + 'static>(
    el: E,
    id: &str,
    rise: f32,
    leaving: bool,
    t: &crate::theme::Theme,
) -> gpui::AnyElement {
    use gpui::{prelude::*, px, AnimationExt as _, SharedString};
    if leaving {
        el.with_animation(
            SharedString::from(format!("{id}-out")),
            leave(t.size.menu_out_ms),
            move |d, k| d.opacity(1. - k).mt(px(rise * 0.5 * k)),
        )
        .into_any_element()
    } else {
        rise_in(el, SharedString::from(format!("{id}-in")), rise, t)
    }
}

/// A section under a chevron folding open or shut, or a strip that comes
/// and goes (a question over the composer, the queue): its height eases
/// from nothing to what it last measured while its content fades in, a
/// beat behind (`step_expand_ms`, `step_expand`); shutting, the reverse.
/// Keyed by `key`. Seen open before it has ever been measured (its first
/// open), it fades in as it rises 4px instead. `body` draws what is inside,
/// only while it shows; None (its data already gone) leaves the space to
/// ease shut, empty. Returns None once it is shut. Under reduced motion it
/// simply shows or not.
pub fn fold(
    key: &str,
    open: bool,
    t: &crate::theme::Theme,
    body: impl FnOnce() -> Option<gpui::AnyElement>,
) -> Option<gpui::AnyElement> {
    use gpui::{div, prelude::*, px, AnimationExt as _, SharedString};
    if reduced_motion() {
        return if open { body() } else { None };
    }
    let ms = played(t.motion.step_expand_ms);
    let frame = super::step_state::group_expand_frame(key, open, ms);
    let just_opened = changed_at(&format!("{key}-open"), open as u64, t.motion.step_expand_ms).is_some();
    if !(frame.open || frame.animating) {
        return None;
    }
    let inner = match body() {
        Some(content) => {
            let k = key.to_string();
            div()
                .flex_none()
                .relative()
                .child(
                    gpui::canvas(
                        move |b, _, _| {
                            super::step_state::set_measured_height(&k, f32::from(b.size.height))
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
                .child(content)
        }
        None => div(),
    };
    let fade_start = t.motion.step_expand_fade_start;
    if frame.animating {
        let left = frame.remaining_ms.max(1);
        let (from_h, to_h) = (frame.from_height, frame.to_height);
        let opening = to_h > from_h;
        // Where it is comes from the clock, not the animation's own start:
        // a frame drawn again mid-fold carries on rather than restart.
        let began = std::time::Instant::now()
            - std::time::Duration::from_secs_f32(frame.progress * ms.max(1) as f32 / 1000.);
        let total = ms.max(1) as f32 / 1000.;
        return Some(
            div()
                .overflow_hidden()
                .child(inner)
                .with_animation(
                    SharedString::from(format!("{key}-fold-{open}")),
                    gpui::Animation::new(std::time::Duration::from_millis(left)),
                    move |d, _| {
                        let p = began.elapsed().as_secs_f32() / total;
                        let (h, alpha) = fold_at(p, from_h, to_h, opening, fade_start);
                        d.h(px(h)).opacity(alpha)
                    },
                )
                .into_any_element(),
        );
    }
    // Opened before it was ever measured: no height to grow to yet, so it
    // fades in as it rises. Drawn open from the start, it is simply there.
    if open && just_opened {
        return Some(rise_in(inner, SharedString::from(format!("{key}-rise")), 4., t));
    }
    Some(inner.into_any_element())
}

/// A fold at progress `p` (0 to 1) of its change: its height, and its
/// content's opacity (which waits for `fade_start` of the way opening and
/// is gone by `1 - fade_start` shutting).
pub fn fold_at(p: f32, from_h: f32, to_h: f32, opening: bool, fade_start: f32) -> (f32, f32) {
    let e = crate::theme::easing::step_expand(p.clamp(0., 1.));
    let h = (from_h + (to_h - from_h) * e).max(0.);
    let alpha = if opening {
        super::step_state::expand_content_opacity(e, fade_start)
    } else {
        super::step_state::expand_content_opacity(1. - e, fade_start)
    };
    (h, alpha)
}

/// Content that changes its own height in place (Show more lines, Show
/// less, a list growing to all its rows): while `value` has just changed,
/// its box eases from the height it had to the height it has now, over
/// `step_expand_ms`, clipping what is past the edge, rather than jump.
/// `value` names the state (which toggles are on); a change in it starts
/// the glide. Its first sight is no change. Keyed by `key`.
pub fn grow(key: &str, value: u64, el: gpui::AnyElement, t: &crate::theme::Theme) -> gpui::AnyElement {
    use gpui::{div, prelude::*, px, AnimationExt as _, SharedString};
    let inner_key = format!("{key}-grow");
    let inner = div().flex_none().relative().child(measure(inner_key.clone())).child(el);
    if reduced_motion() {
        return inner.into_any_element();
    }
    let ms = played(t.motion.step_expand_ms).max(1);
    let Some(at) = changed_at(&format!("{key}-grow-v"), value, t.motion.step_expand_ms) else {
        return inner.into_any_element();
    };
    // The height it had: noted when the change was first seen, before the
    // new content lays out.
    let from = GROW_FROM.with(|m| {
        let mut m = m.borrow_mut();
        match m.get(&inner_key) {
            Some((when, h)) if *when == at => *h,
            _ => {
                let h = measured(&inner_key).unwrap_or(0.);
                m.insert(inner_key.clone(), (at, h));
                h
            }
        }
    });
    let total = ms as f32 / 1000.;
    div()
        .overflow_hidden()
        .child(inner)
        .with_animation(
            SharedString::from(format!("{key}-grow-{value}")),
            gpui::Animation::new(std::time::Duration::from_millis(ms)),
            move |d, _| {
                let p = (at.elapsed().as_secs_f32() / total).min(1.);
                if p >= 1. || from <= 0. {
                    return d;
                }
                let to = measured(&inner_key).unwrap_or(from);
                d.h(px(grow_at(p, from, to)))
            },
        )
        .into_any_element()
}

thread_local! {
    static GROW_FROM: std::cell::RefCell<std::collections::HashMap<String, (std::time::Instant, f32)>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// A growing box's height at progress `p` (0 to 1) from `from` to `to`.
pub fn grow_at(p: f32, from: f32, to: f32) -> f32 {
    from + (to - from) * crate::theme::easing::step_expand(p.clamp(0., 1.))
}

/// A screen arriving on the session's sheet (Projects, Documents, Design,
/// Rules, back to the chat): it fades in while it rises 10px, over
/// `panel_in_ms`, as a chat's transcript does. Keyed by the screen, so each
/// switch plays it; the sheet under it stays.
pub fn screen_in(el: gpui::Div, screen: usize, t: &crate::theme::Theme) -> gpui::AnyElement {
    use gpui::{prelude::*, px, AnimationExt as _};
    if reduced_motion() {
        return el.into_any_element();
    }
    el.with_animation(("screen-in", screen), once(t.size.panel_in_ms), |d, k| {
        d.opacity(k).mt(px(10. * (1. - k)))
    })
    .into_any_element()
}

/// The pace of a card changing size (the side question card growing or
/// folding): `panel_in_ms`, fast then settling.
pub fn resize(t: &crate::theme::Theme) -> gpui::Animation {
    once(t.size.panel_in_ms)
}

/// The sidebar opening out of its rail, or folding back into it: the width
/// eases from `from` to `to` while what's inside keeps its own width, pinned
/// to the left, so it slides out with the edge rather than being squeezed.
/// Keyed by `id`: each open (or close) plays it again.
pub fn sidebar_slide(
    pane: gpui::AnyElement,
    from: gpui::Pixels,
    to: gpui::Pixels,
    id: &'static str,
    t: &crate::theme::Theme,
) -> gpui::AnyElement {
    use gpui::{div, prelude::*, AnimationExt as _};
    if reduced_motion() {
        return div()
            .flex_none()
            .h_full()
            .w(to)
            .flex()
            .child(pane)
            .into_any_element();
    }
    let full = if from > to { from } else { to };
    let opening = to > from;
    let total = bar_ms(BarMove::Ease, opening, BarTimes::of(t)).max(1.);
    let bar_t = BarTimes::of(t);
    div()
        .relative()
        .flex_none()
        .h_full()
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .w(full)
                .flex()
                .child(pane),
        )
        .with_animation(
            id,
            gpui::Animation::new(std::time::Duration::from_millis(total as u64)),
            move |d, k| {
                // Eased as the sidebar toggle's icon is (`bar_open_at`).
                let k = bar_open_at(BarMove::Ease, true, k * total, bar_t);
                let d = d.w(from + (to - from) * k);
                if opening {
                    d.opacity((0.4 + k).min(1.))
                } else {
                    d
                }
            },
        )
        .into_any_element()
}

/// A row's hover wash easing in under its content, where `.hover()` would
/// snap. Make it the row's first child; the row is `relative`.
pub fn hover_wash(
    id: impl Into<gpui::ElementId>,
    color: gpui::Hsla,
    t: &crate::theme::Theme,
) -> gpui::AnyElement {
    use gpui::{div, prelude::*, AnimationExt as _};
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .left_0()
        .right_0()
        .rounded(t.radius.button)
        .bg(color)
        .with_animation(id, once(t.motion_ms), |d, k| d.opacity(k))
        .into_any_element()
}

thread_local! {
    /// Each gliding value's last start, end and when it set off (`glide_from`).
    static GLIDES: std::cell::RefCell<std::collections::HashMap<String, (f32, f32, std::time::Instant)>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Where a value drawn under `key` glides from as it moves to `to` over
/// `ms`: what it showed when `to` changed (mid-glide, where it had got
/// to), so a bar grows and a count climbs rather than jump. Its first sight
/// is no change: it starts at `to`. View memory only.
pub fn glide_from(key: &str, to: f32, ms: u64) -> f32 {
    let now = std::time::Instant::now();
    GLIDES.with(|m| {
        let mut m = m.borrow_mut();
        let e = m.entry(key.to_string()).or_insert((to, to, now));
        if e.1 != to {
            let k = (now.duration_since(e.2).as_secs_f32() * 1000.
                / played(ms).max(1) as f32)
                .min(1.);
            let at = e.0 + (e.1 - e.0) * ease_out(k);
            *e = (at, to, now);
        } else if now.duration_since(e.2).as_millis() as u64 >= played(ms) {
            // Arrived: drawn anew (the panel reopened), it rests at `to`.
            e.0 = to;
        }
        e.0
    })
}

/// A value that glides from where it was to `to` as it changes, drawn by
/// `show` at each step (a count climbing, a share filling).
pub fn gliding(
    key: String,
    to: f32,
    ms: u64,
    show: impl Fn(f32) -> String + 'static,
) -> gpui::AnyElement {
    use gpui::{div, prelude::*, AnimationExt as _};
    let from = glide_from(&key, to, ms);
    if from == to {
        return div().child(show(to)).into_any_element();
    }
    div()
        .with_animation(
            gpui::SharedString::from(format!("{key}-{to}")),
            gpui::Animation::new(std::time::Duration::from_millis(played(ms))),
            move |d, k| d.child(show(from + (to - from) * ease_out(k))),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn times() -> BarTimes {
        BarTimes::of(&crate::theme::Theme::dark())
    }

    #[test]
    fn a_bar_and_its_toggle_share_one_curve() {
        if reduced_motion() {
            return;
        }
        let t = times();
        for m in [BarMove::Ease, BarMove::Slide] {
            for opening in [true, false] {
                let ms = bar_ms(m, opening, t);
                assert!(ms > 0.);
                let (from, to) = if opening { (0., 1.) } else { (1., 0.) };
                assert!((bar_open_at(m, opening, 0., t) - from).abs() < 1e-3, "{m:?} {opening}");
                assert!((bar_open_at(m, opening, ms, t) - to).abs() < 1e-3, "{m:?} {opening}");
                // Never back the wrong way along the move.
                let mut last = from;
                for i in 1..=40 {
                    let v = bar_open_at(m, opening, ms * i as f32 / 40., t);
                    assert!(if opening { v >= last - 1e-5 } else { v <= last + 1e-5 });
                    last = v;
                }
            }
        }
        // Still: at rest at once.
        assert_eq!(bar_ms(BarMove::Still, true, t), 0.);
        assert_eq!(bar_open_at(BarMove::Still, false, 0., t), 0.);
    }

    #[test]
    fn a_closing_side_panel_holds_its_width_while_its_content_fades() {
        if reduced_motion() {
            return;
        }
        let t = times();
        let fade = played(t.pop_in) as f32;
        assert_eq!(bar_open_at(BarMove::Slide, false, fade * 0.9, t), 1.);
        assert!(bar_open_at(BarMove::Slide, false, fade + 20., t) < 1.);
        // The sidebar takes its theme's slow beat; the panel's open matches
        // the width it grows over.
        assert_eq!(bar_ms(BarMove::Ease, true, t), played(t.panel_in) as f32);
        assert!(bar_ms(BarMove::Slide, true, t) >= played(t.panel_in) as f32);
    }

    #[test]
    fn a_fold_eases_between_heights_and_fades_its_content() {
        let fade = 0.6;
        // Opening: from nothing to its full height, content arriving late.
        assert_eq!(fold_at(0., 0., 120., true, fade), (0., 0.));
        let (h, a) = fold_at(1., 0., 120., true, fade);
        assert!((h - 120.).abs() < 0.01 && (a - 1.).abs() < 0.01);
        let (mid, _) = fold_at(0.5, 0., 120., true, fade);
        assert!(mid > 60. && mid < 120., "eases out: {mid}");
        // Closing: back to nothing, the content gone before the box is.
        let (h, a) = fold_at(1., 120., 0., false, fade);
        assert!(h.abs() < 0.01 && a.abs() < 0.01);
        assert!(fold_at(0.9, 120., 0., false, fade).1 < 0.5);
        // Never a negative height, and out-of-range time is clamped.
        assert!(fold_at(2., 120., 0., false, fade).0 >= 0.);
    }

    #[test]
    fn show_more_glides_from_the_old_height_to_the_new() {
        assert_eq!(grow_at(0., 80., 200.), 80.);
        assert!((grow_at(1., 80., 200.) - 200.).abs() < 0.01);
        let mid = grow_at(0.5, 200., 80.);
        assert!(mid < 200. && mid > 80.);
    }

    #[test]
    fn something_that_shuts_lingers_only_while_it_leaves() {
        assert!(lingers(Duration::from_millis(50), 140));
        assert!(!lingers(Duration::from_millis(140), 140));
        let key = "test-linger-menu";
        // Open: drawn as it is, not leaving.
        assert_eq!(linger(key, Some(3u8), 10_000), Some((3, false)));
        // Shut: the last open value stays on screen, leaving.
        assert_eq!(linger(key, None::<u8>, 10_000), Some((3, true)));
        assert_eq!(linger(key, None::<u8>, 10_000), Some((3, true)));
        // Opened again before it was gone: back, not leaving.
        assert_eq!(linger(key, Some(4u8), 10_000), Some((4, false)));
        // With no time to leave, it is dropped at once and stays dropped.
        assert_eq!(linger(key, None::<u8>, 0), None);
        assert_eq!(linger(key, None::<u8>, 10_000), None);
        // Never shown: nothing to keep.
        assert_eq!(linger("test-linger-never", None::<u8>, 10_000), None);
    }

    #[test]
    fn a_value_glides_from_where_it_was() {
        // First sight: no change, it rests where it is.
        assert_eq!(glide_from("test-glide", 10., 200), 10.);
        assert_eq!(glide_from("test-glide", 10., 200), 10.);
        // It changes: it sets off from the old value.
        assert_eq!(glide_from("test-glide", 30., 200), 10.);
        // Changed again at once, it sets off from about where it had got to.
        let from = glide_from("test-glide", 50., 200);
        assert!((10. ..30.).contains(&from), "{from}");
        // Arrived, drawn anew, it rests at the new value.
        std::thread::sleep(std::time::Duration::from_millis(220));
        assert_eq!(glide_from("test-glide", 50., 200), 50.);
    }

    #[test]
    fn a_closing_panel_fades_before_its_width_closes() {
        // 120ms of fade, then 200ms of width.
        let (op, w) = close_at(0., 120., 200.);
        assert_eq!((op, w), (1., 1.));
        let (op, w) = close_at(120., 120., 200.);
        assert_eq!(op, 0.);
        assert_eq!(w, 1.);
        let (op, w) = close_at(60., 120., 200.);
        assert!(op > 0. && op < 1. && w == 1.);
        let (op, w) = close_at(220., 120., 200.);
        assert_eq!(op, 0.);
        assert!(w > 0. && w < 1.);
        assert_eq!(close_at(320., 120., 200.), (0., 0.));
    }

    #[test]
    fn an_opening_panel_lands_open_with_its_content_a_beat_behind() {
        let (w, r) = open_at(0., 280., 40., 200.);
        assert_eq!((w, r), (0., 0.));
        // 30ms in: the width has started, the content has not.
        let (w, r) = open_at(30., 280., 40., 200.);
        assert!(w > 0. && r == 0.);
        let (w, r) = open_at(240., 280., 40., 200.);
        assert!(w > 0.9 && r == 1.);
        assert_eq!(open_at(280., 280., 40., 200.), (1., 1.));
    }

    #[test]
    fn a_push_runs_forward_and_back_and_lands_at_rest() {
        let mut p: Push<&str> = Push::default();
        let t0 = Instant::now();
        let ms = 200;
        // At rest on the list.
        assert_eq!(p.step(None, t0, ms), PushFrame::List);
        // A file opens: it arrives, then rests.
        let f = p.step(Some("a.md"), t0, ms);
        assert!(matches!(f, PushFrame::Forward(k) if k < 0.01));
        let f = p.step(Some("a.md"), t0 + Duration::from_millis(100), ms);
        assert!(matches!(f, PushFrame::Forward(k) if k > 0. && k < 1.));
        assert_eq!(
            p.step(Some("a.md"), t0 + Duration::from_millis(250), ms),
            PushFrame::Detail
        );
        // Back: the file leaves as the list returns, then the list rests.
        let t1 = t0 + Duration::from_millis(300);
        let f = p.step(None, t1, ms);
        assert!(matches!(f, PushFrame::Back("a.md", k) if k < 0.01));
        let f = p.step(None, t1 + Duration::from_millis(100), ms);
        assert!(matches!(f, PushFrame::Back("a.md", k) if k > 0. && k < 1.));
        assert_eq!(
            p.step(None, t1 + Duration::from_millis(250), ms),
            PushFrame::List
        );
        // Another file over the open one is no push.
        let mut p: Push<&str> = Push::default();
        p.step(Some("a"), t0, ms);
        assert_eq!(
            p.step(Some("a"), t0 + Duration::from_millis(500), ms),
            PushFrame::Detail
        );
        assert_eq!(
            p.step(Some("b"), t0 + Duration::from_millis(600), ms),
            PushFrame::Detail
        );
    }
}

/// Add `row` to a menu's `list`, rising into place a beat after the row
/// above it (`row_in_full`): a menu's rows arrive one by one, fast, each
/// time it opens. `n` counts the rows added so far; `id` names the menu.
pub fn cascade(
    list: gpui::Div,
    n: &mut usize,
    id: &str,
    t: &crate::theme::Theme,
    row: impl gpui::IntoElement + 'static,
) -> gpui::Div {
    use gpui::prelude::*;
    let i = *n;
    *n += 1;
    list.child(row_in_full(
        row,
        gpui::ElementId::NamedInteger(id.to_string().into(), i as u64),
        i,
        t,
    ))
}

#[cfg(test)]
mod curve_tests {
    use super::ease_move;

    #[test]
    fn ease_move_is_symmetric_with_pinned_ends() {
        assert!(ease_move(0.) < 1e-6 && (ease_move(1.) - 1.).abs() < 1e-6);
        assert!((ease_move(0.5) - 0.5).abs() < 1e-6);
        for i in 0..=20 {
            let k = i as f32 / 20.;
            assert!((ease_move(k) + ease_move(1. - k) - 1.).abs() < 1e-5);
        }
        // Slow out of the gate, like (.65,0,.35,1).
        assert!(ease_move(0.1) < 0.01);
        for i in 0..=10 {
            let k = i as f32 / 10.;
            assert!((crate::theme::easing::bezier(0.65, 0., 0.35, 1., k) - ease_move(k)).abs() < 0.03);
        }
    }

    #[test]
    fn a_linear_bezier_is_the_identity() {
        for i in 0..=20 {
            let k = i as f32 / 20.;
            assert!((crate::theme::easing::bezier(0., 0., 1., 1., k) - k).abs() < 1e-4);
        }
    }
}
