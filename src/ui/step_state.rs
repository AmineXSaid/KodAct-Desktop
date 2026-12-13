//! Step activity state mapping, visual specs, shimmer math, and per-row/per-group
//! animation cache so streaming new steps never restarts settled animations.

use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::PI;
use std::time::{Duration, Instant};

use crate::state::ToolStatus;
use crate::theme::easing;

/// Normalized visual state for a single tool step in the step activity list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepVisual {
    Running,
    Done,
    Failed,
    Waiting,
}

/// Icon treatment derived from `StepVisual`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepIconSpec {
    /// 12px 1.5px-stroke spinner arc (900ms per turn).
    Spinner,
    /// 16px monochrome tool icon (`danger` tint on failure, muted otherwise; no checkmarks).
    ToolIcon { danger: bool },
    /// Hand indicator when blocked on a permission or question.
    HandWaiting,
}

/// Label text treatment derived from `StepVisual`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepLabelStyle {
    /// Primary sweep over muted text (`ease-in-out`, 1.6s).
    Shimmer,
    /// Settled main text.
    Primary,
}

/// Maps runtime tool status, waiting state, and whether the enclosing turn is
/// still live into the step row's calm visual state.
pub fn map_step_state(status: ToolStatus, waiting: bool, live: bool) -> StepVisual {
    if waiting {
        return StepVisual::Waiting;
    }
    match status {
        ToolStatus::Running if live => StepVisual::Running,
        ToolStatus::Failed | ToolStatus::Declined => StepVisual::Failed,
        ToolStatus::Done | ToolStatus::Interrupted | ToolStatus::Running => StepVisual::Done,
    }
}

/// Maps `StepVisual` to its icon treatment (no checkmarks, no green on done).
pub fn step_icon_spec(visual: StepVisual) -> StepIconSpec {
    match visual {
        StepVisual::Running => StepIconSpec::Spinner,
        StepVisual::Done => StepIconSpec::ToolIcon { danger: false },
        StepVisual::Failed => StepIconSpec::ToolIcon { danger: true },
        StepVisual::Waiting => StepIconSpec::HandWaiting,
    }
}

/// Maps `StepVisual` to its label style.
pub fn step_label_style(visual: StepVisual) -> StepLabelStyle {
    match visual {
        StepVisual::Running => StepLabelStyle::Shimmer,
        StepVisual::Done | StepVisual::Failed | StepVisual::Waiting => StepLabelStyle::Primary,
    }
}

/// Whether a failed one-line reason string should be surfaced alongside the step.
pub fn shows_failure_reason(visual: StepVisual) -> bool {
    visual == StepVisual::Failed
}

/// Computes per-row stagger delay in ms, staggering up to `cap` initial rows.
pub fn stagger_delay_ms(index: usize, stagger_ms: u64, cap: usize) -> u64 {
    if index < cap {
        (index as u64) * stagger_ms
    } else {
        0
    }
}

/// Content opacity during an expand/collapse animation: stays 0 until `fade_start`
/// (e.g. 60% of height motion), then fades linearly to 1.
pub fn expand_content_opacity(progress: f32, fade_start: f32) -> f32 {
    let p = progress.clamp(0.0, 1.0);
    let s = fade_start.clamp(0.0, 0.99);
    if p <= s {
        0.0
    } else {
        ((p - s) / (1.0 - s)).clamp(0.0, 1.0)
    }
}

/// Smooth soft-shimmer blend factor in `0.0..=1.0` at character fraction `frac` (`0..=1`)
/// for loop phase `phase` (`0..=1`). Uses `ease-in-out` travel across the label.
pub fn shimmer_mix(frac: f32, phase: f32) -> f32 {
    let eased = easing::ease_in_out(phase.clamp(0.0, 1.0));
    let center = -0.25 + 1.5 * eased;
    let half_width = 0.24;
    let dist = (frac.clamp(0.0, 1.0) - center).abs();
    if dist >= half_width {
        0.0
    } else {
        0.5 * (1.0 + (PI * dist / half_width).cos())
    }
}

/// State of a cached expand/collapse height transition.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExpandFrame {
    pub open: bool,
    pub animating: bool,
    pub progress: f32,
    pub remaining_ms: u64,
    pub from_height: f32,
    pub to_height: f32,
}

#[derive(Clone, Copy)]
struct DoneTransition {
    last: StepVisual,
    started: Option<Instant>,
    settled: bool,
}

#[derive(Clone, Copy)]
struct ExpandEntry {
    open: bool,
    changed_at: Option<Instant>,
    measured_h: Option<f32>,
}

#[derive(Clone, Copy)]
struct HoverEntry {
    hovered: bool,
    changed_at: Option<Instant>,
}

/// Cached per-row & per-group animation state so streaming updates never restart
/// finished entrance, crossfade, expand, or hover transitions.
#[derive(Default)]
pub struct StepAnimState {
    row_seen: HashMap<String, (Instant, bool)>,
    done_fade: HashMap<String, DoneTransition>,
    expand: HashMap<String, ExpandEntry>,
    hover: HashMap<String, HoverEntry>,
}

impl StepAnimState {
    pub fn row_appear_at(
        &mut self,
        key: &str,
        delay_ms: u64,
        duration_ms: u64,
        now: Instant,
    ) -> Option<Instant> {
        let total = Duration::from_millis(delay_ms.saturating_add(duration_ms));
        let entry = self.row_seen.entry(key.to_string()).or_insert((now, false));
        if entry.1 {
            return None;
        }
        if now.saturating_duration_since(entry.0) >= total {
            entry.1 = true;
            None
        } else {
            Some(entry.0)
        }
    }

    pub fn done_crossfade_at(
        &mut self,
        key: &str,
        visual: StepVisual,
        fade_ms: u64,
        now: Instant,
    ) -> Option<Instant> {
        let window = Duration::from_millis(fade_ms.max(1));
        let entry = self.done_fade.entry(key.to_string()).or_insert(DoneTransition {
            last: visual,
            started: None,
            settled: visual != StepVisual::Running,
        });
        match visual {
            StepVisual::Running => {
                entry.last = StepVisual::Running;
                entry.started = None;
                entry.settled = false;
                None
            }
            StepVisual::Done => {
                if entry.last == StepVisual::Running && !entry.settled {
                    entry.started = Some(now);
                }
                entry.last = StepVisual::Done;
                if let Some(at) = entry.started {
                    if now.saturating_duration_since(at) < window {
                        Some(at)
                    } else {
                        entry.started = None;
                        entry.settled = true;
                        None
                    }
                } else {
                    entry.settled = true;
                    None
                }
            }
            other => {
                entry.last = other;
                entry.started = None;
                entry.settled = true;
                None
            }
        }
    }

    pub fn set_measured_height(&mut self, key: &str, h: f32) {
        if h > 0.0 {
            let entry = self.expand.entry(key.to_string()).or_insert(ExpandEntry {
                open: true,
                changed_at: None,
                measured_h: None,
            });
            entry.measured_h = Some(h);
        }
    }

    pub fn group_expand_frame(
        &mut self,
        key: &str,
        open: bool,
        duration_ms: u64,
        now: Instant,
    ) -> ExpandFrame {
        let entry = self.expand.entry(key.to_string()).or_insert(ExpandEntry {
            open,
            changed_at: None,
            measured_h: None,
        });
        if entry.open != open {
            entry.open = open;
            entry.changed_at = if entry.measured_h.is_some() && duration_ms > 0 {
                Some(now)
            } else {
                None
            };
        }
        let target_h = entry.measured_h.unwrap_or(0.0);
        if let Some(at) = entry.changed_at {
            let dur = Duration::from_millis(duration_ms.max(1));
            let elapsed = now.saturating_duration_since(at);
            if elapsed < dur && target_h > 0.0 {
                let progress = elapsed.as_secs_f32() / dur.as_secs_f32();
                let remaining_ms = (dur - elapsed).as_millis().max(1) as u64;
                return ExpandFrame {
                    open,
                    animating: true,
                    progress,
                    remaining_ms,
                    from_height: if open { 0.0 } else { target_h },
                    to_height: if open { target_h } else { 0.0 },
                };
            }
            entry.changed_at = None;
        }
        ExpandFrame {
            open,
            animating: false,
            progress: if open { 1.0 } else { 0.0 },
            remaining_ms: 0,
            from_height: if open { target_h } else { 0.0 },
            to_height: if open { target_h } else { 0.0 },
        }
    }

    pub fn set_hovered(&mut self, key: &str, hovered: bool, now: Instant) -> bool {
        let entry = self.hover.entry(key.to_string()).or_insert(HoverEntry {
            hovered,
            changed_at: None,
        });
        if entry.hovered != hovered {
            entry.hovered = hovered;
            entry.changed_at = Some(now);
            true
        } else {
            false
        }
    }

    pub fn hover_state(&mut self, key: &str, duration_ms: u64, now: Instant) -> (bool, Option<(bool, Instant)>) {
        let entry = self.hover.entry(key.to_string()).or_insert(HoverEntry {
            hovered: false,
            changed_at: None,
        });
        let dur = Duration::from_millis(duration_ms.max(1));
        if let Some(at) = entry.changed_at {
            if now.saturating_duration_since(at) < dur {
                return (entry.hovered, Some((entry.hovered, at)));
            }
            entry.changed_at = None;
        }
        (entry.hovered, None)
    }
}

thread_local! {
    static CACHE: RefCell<StepAnimState> = RefCell::new(StepAnimState::default());
}

pub fn row_appear_at(key: &str, delay_ms: u64, duration_ms: u64) -> Option<Instant> {
    let now = Instant::now();
    CACHE.with(|c| c.borrow_mut().row_appear_at(key, delay_ms, duration_ms, now))
}

pub fn done_crossfade_at(key: &str, visual: StepVisual, fade_ms: u64) -> Option<Instant> {
    let now = Instant::now();
    CACHE.with(|c| c.borrow_mut().done_crossfade_at(key, visual, fade_ms, now))
}

pub fn set_measured_height(key: &str, h: f32) {
    CACHE.with(|c| c.borrow_mut().set_measured_height(key, h));
}

pub fn group_expand_frame(key: &str, open: bool, duration_ms: u64) -> ExpandFrame {
    let now = Instant::now();
    CACHE.with(|c| c.borrow_mut().group_expand_frame(key, open, duration_ms, now))
}

pub fn set_hovered(key: &str, hovered: bool) -> bool {
    let now = Instant::now();
    CACHE.with(|c| c.borrow_mut().set_hovered(key, hovered, now))
}

pub fn hover_state(key: &str, duration_ms: u64) -> (bool, Option<(bool, Instant)>) {
    let now = Instant::now();
    CACHE.with(|c| c.borrow_mut().hover_state(key, duration_ms, now))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_every_tool_status_and_waiting_to_calm_visual_state() {
        assert_eq!(map_step_state(ToolStatus::Running, false, true), StepVisual::Running);
        assert_eq!(map_step_state(ToolStatus::Running, true, true), StepVisual::Waiting);
        assert_eq!(map_step_state(ToolStatus::Running, false, false), StepVisual::Done);
        assert_eq!(map_step_state(ToolStatus::Done, false, true), StepVisual::Done);
        assert_eq!(map_step_state(ToolStatus::Done, false, false), StepVisual::Done);
        assert_eq!(map_step_state(ToolStatus::Done, true, true), StepVisual::Waiting);
        assert_eq!(map_step_state(ToolStatus::Failed, false, true), StepVisual::Failed);
        assert_eq!(map_step_state(ToolStatus::Declined, false, true), StepVisual::Failed);
        assert_eq!(map_step_state(ToolStatus::Interrupted, false, true), StepVisual::Done);
    }

    #[test]
    fn icon_and_label_styles_match_spec_with_no_checkmarks_or_green() {
        assert_eq!(step_icon_spec(StepVisual::Running), StepIconSpec::Spinner);
        assert_eq!(
            step_icon_spec(StepVisual::Done),
            StepIconSpec::ToolIcon { danger: false }
        );
        assert_eq!(
            step_icon_spec(StepVisual::Failed),
            StepIconSpec::ToolIcon { danger: true }
        );
        assert_eq!(step_icon_spec(StepVisual::Waiting), StepIconSpec::HandWaiting);

        assert_eq!(step_label_style(StepVisual::Running), StepLabelStyle::Shimmer);
        assert_eq!(step_label_style(StepVisual::Done), StepLabelStyle::Primary);
        assert!(!shows_failure_reason(StepVisual::Done));
        assert!(shows_failure_reason(StepVisual::Failed));
    }

    #[test]
    fn stagger_delay_caps_at_five_rows() {
        assert_eq!(stagger_delay_ms(0, 30, 5), 0);
        assert_eq!(stagger_delay_ms(1, 30, 5), 30);
        assert_eq!(stagger_delay_ms(4, 30, 5), 120);
        assert_eq!(stagger_delay_ms(5, 30, 5), 0);
        assert_eq!(stagger_delay_ms(12, 30, 5), 0);
    }

    #[test]
    fn expand_content_fades_in_starting_at_60_percent() {
        assert_eq!(expand_content_opacity(0.0, 0.6), 0.0);
        assert_eq!(expand_content_opacity(0.6, 0.6), 0.0);
        assert!((expand_content_opacity(0.8, 0.6) - 0.5).abs() < 1e-4);
        assert_eq!(expand_content_opacity(1.0, 0.6), 1.0);
    }

    #[test]
    fn shimmer_mix_moves_smoothly_in_unit_interval() {
        let early = shimmer_mix(0.1, 0.25);
        let late = shimmer_mix(0.9, 0.25);
        assert!(early > late);
        assert!((0.0..=1.0).contains(&early));
        assert!((0.0..=1.0).contains(&shimmer_mix(0.5, 0.5)));
    }

    #[test]
    fn cache_does_not_restart_finished_row_or_crossfade_animations() {
        let mut cache = StepAnimState::default();
        let t0 = Instant::now();

        assert_eq!(cache.row_appear_at("row-1", 30, 160, t0), Some(t0));
        // Finished after delay + duration (190ms)
        let after = t0 + Duration::from_millis(210);
        assert_eq!(cache.row_appear_at("row-1", 30, 160, after), None);
        // Never replays even if re-rendered later as new steps stream in
        assert_eq!(
            cache.row_appear_at("row-1", 30, 160, t0 + Duration::from_millis(120)),
            None
        );

        // Already-done row loaded directly never triggers Done crossfade
        assert_eq!(cache.done_crossfade_at("done-loaded", StepVisual::Done, 120, t0), None);

        // Running -> Done triggers 120ms crossfade once, then settles
        assert_eq!(cache.done_crossfade_at("step-2", StepVisual::Running, 120, t0), None);
        let t_done = t0 + Duration::from_millis(50);
        assert_eq!(cache.done_crossfade_at("step-2", StepVisual::Done, 120, t_done), Some(t_done));
        assert_eq!(
            cache.done_crossfade_at("step-2", StepVisual::Done, 120, t_done + Duration::from_millis(130)),
            None
        );
        // Streaming another step does not re-trigger the crossfade
        assert_eq!(
            cache.done_crossfade_at("step-2", StepVisual::Done, 120, t_done + Duration::from_millis(60)),
            None
        );
    }
}
