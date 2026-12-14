//! Things popping in while KodAct works: a step, a result card or a small
//! chip arriving with a gentle spring (a short rise, a fade, about 3% past
//! its place and back). Nothing glows or flashes; colour only says what a
//! result was (tests failed).
//!
//! The chips sit at the working line's right end: as each step finishes, a
//! word on what came of it ("Read theme.rs", "+42 −7 sheet_view.rs", "835
//! passed") pops up, stays a moment, and fades away.

use std::time::Instant;

use gpui::{div, prelude::*, px, AnimationExt as _, AnyElement, SharedString};

use crate::state::{Block, DiffKind, ToolCall, ToolKind, ToolStatus};
use crate::theme::Theme;

/// How far into its spring an arrival is, `gone_ms` after it began.
fn sprung(gone_ms: f32, t: &Theme) -> f32 {
    let ms = super::motion::played(t.motion.pop_ms).max(1) as f32;
    crate::theme::easing::spring(gone_ms / ms)
}

/// `el` arriving: from `pop_rise_px` below, faint, springing into place.
/// `at`: when it arrived; past its spring it is drawn as it is.
pub fn arrive(key: SharedString, at: Option<Instant>, el: AnyElement, t: &Theme) -> AnyElement {
    let Some(at) = at else { return el };
    let total = super::motion::played(t.motion.pop_ms).max(1);
    let gone = at.elapsed().as_millis() as u64;
    if gone >= total {
        return el;
    }
    let (gone_f, left) = (gone as f32, total - gone);
    let rise = t.motion.pop_rise_px;
    let t = t.clone();
    div()
        .relative()
        .child(el)
        .with_animation(
            key,
            gpui::Animation::new(std::time::Duration::from_millis(left)),
            move |d, k| {
                let e = sprung(gone_f + k * left as f32, &t);
                d.opacity(e.min(1.)).top(px(rise * (1. - e)))
            },
        )
        .into_any_element()
}

/// What a run of tests printed: how many passed and failed. Rust's
/// `test result: ok. 835 passed; 0 failed`, pytest's `12 passed, 1 failed`,
/// Jest's `Tests: 1 failed, 20 passed`, Go's `ok`/`FAIL` lines are not
/// counted.
pub fn test_summary(output: &str) -> Option<(u64, u64)> {
    let (mut passed, mut failed, mut any) = (0u64, 0u64, false);
    for line in output.lines() {
        let l = line.trim().to_ascii_lowercase();
        // Jest counts its suites too: only the tests count.
        if !(l.contains("passed") || l.contains("failed")) || l.starts_with("test suites:") {
            continue;
        }
        let words: Vec<&str> = l
            .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
            .filter(|w| !w.is_empty())
            .collect();
        for w in words.windows(2) {
            let Ok(n) = w[0].parse::<u64>() else { continue };
            if w[1].starts_with("passed") {
                passed += n;
                any = true;
            } else if w[1].starts_with("failed") {
                failed += n;
                any = true;
            }
        }
    }
    any.then_some((passed, failed))
}

/// The last part of a path.
fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// A long target cut at a word, to fit a chip.
fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string();
    }
    let cut: String = s.chars().take(n).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(a, _)| a).to_string();
    format!("{cut}…")
}

/// The chip a finished call gives: its words, and whether it went wrong.
/// None for calls with nothing short to say (an agent, a skipped call).
pub fn chip_of(call: &ToolCall) -> Option<(String, bool)> {
    let failed = call.status == ToolStatus::Failed;
    if !matches!(call.status, ToolStatus::Done | ToolStatus::Failed) {
        return None;
    }
    let target = call.target.as_ref();
    Some(match call.kind {
        ToolKind::Bash => match test_summary(&call.output) {
            Some((p, 0)) => (format!("{p} passed"), false),
            Some((p, f)) => (format!("{f} failed · {p} passed"), true),
            None if failed => ("Command failed".into(), true),
            None => (format!("Ran {}", clip(target, 22)), false),
        },
        _ if failed => return None,
        ToolKind::Read => (format!("Read {}", file_name(target)), false),
        ToolKind::Edit | ToolKind::Write => {
            let add = call.diff.iter().filter(|l| l.kind == DiffKind::Add).count();
            let del = call.diff.iter().filter(|l| l.kind == DiffKind::Del).count();
            let name = file_name(target);
            let words = match (add, del) {
                (0, 0) => format!("Wrote {name}"),
                (a, 0) => format!("+{a} {name}"),
                (0, d) => format!("−{d} {name}"),
                (a, d) => format!("+{a} −{d} {name}"),
            };
            (words, false)
        }
        ToolKind::Search => (format!("Searched {}", clip(target, 20)), false),
        ToolKind::Web => {
            let host = target
                .split("//")
                .nth(1)
                .unwrap_or(target)
                .split('/')
                .next()
                .unwrap_or(target);
            (format!("Read {host}"), false)
        }
        ToolKind::WebSearch => ("Searched the web".into(), false),
        ToolKind::Other => return None,
    })
}

/// The chips for the reply at work (`blocks`, the turn's last reply, message
/// `msg` of chat `chat`): the calls seen finishing lately, newest last, at
/// most `chip_max`. None when there are none.
pub fn chips(blocks: &[Block], chat: usize, msg: usize, t: &Theme) -> Option<AnyElement> {
    let life = t.motion.chip_life_ms;
    let mut live: Vec<(usize, Instant, String, bool)> = blocks
        .iter()
        .enumerate()
        .filter_map(|(b, blk)| match blk {
            Block::Tool(c) => Some((b, c)),
            _ => None,
        })
        .filter_map(|(b, c)| {
            // When the call was first seen finished: a quick one may never
            // be drawn running at all.
            let (words, bad) = chip_of(c)?;
            let at = super::motion::first_seen(&format!("chip-{chat}-{msg}-{b}"), life)?;
            Some((b, at, words, bad))
        })
        .collect();
    if live.is_empty() {
        return None;
    }
    live.sort_by_key(|c| c.1);
    let keep = live.len().saturating_sub(t.motion.chip_max);
    let total = super::motion::played(life).max(1) as f32;
    let pop = super::motion::played(t.motion.pop_ms).max(1) as f32;
    let row = live.into_iter().skip(keep).map(|(b, at, words, bad)| {
        let gone = at.elapsed().as_millis() as f32;
        let left = (total - gone).max(1.);
        let rise = t.motion.pop_rise_px;
        div()
            .flex_none()
            .px(t.space.sm)
            .py(px(1.))
            .rounded(t.radius.pill)
            .border_1()
            .border_color(t.colors.border)
            .bg(t.colors.surface)
            .text_size(t.text.caption)
            .font_family(t.font_mono.clone())
            .text_color(if bad { t.extra.danger } else { t.colors.text_muted })
            .whitespace_nowrap()
            .relative()
            .child(words)
            .with_animation(
                SharedString::from(format!("chip-{chat}-{msg}-{b}")),
                gpui::Animation::new(std::time::Duration::from_millis(left as u64)),
                move |d, k| {
                    let now = gone + k * left;
                    // In with the spring, out with a fade over the last pop.
                    let e = crate::theme::easing::spring(now / pop);
                    let out = ((total - now) / pop).clamp(0., 1.);
                    d.opacity(e.min(1.) * out).top(px(rise * (1. - e)))
                },
            )
    });
    Some(
        div()
            .flex()
            .items_center()
            .gap(t.space.xs)
            .children(row)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(kind: ToolKind, target: &str, status: ToolStatus, output: &str) -> ToolCall {
        ToolCall {
            kind,
            target: target.to_string().into(),
            note: None,
            status,
            output: output.to_string().into(),
            diff: vec![],
            open: false,
            full: false,
            review: Default::default(),
            images: vec![],
            took: None,
        }
    }

    #[test]
    fn test_runs_are_counted() {
        assert_eq!(
            test_summary("running 3\ntest result: ok. 835 passed; 0 failed; 21 ignored"),
            Some((835, 0))
        );
        assert_eq!(
            test_summary("test result: ok. 835 passed; 0 failed\ntest result: ok. 4 passed; 0 failed"),
            Some((839, 0))
        );
        assert_eq!(test_summary("===== 12 passed, 1 failed in 0.31s ====="), Some((12, 1)));
        assert_eq!(test_summary("Tests:       1 failed, 20 passed, 21 total"), Some((20, 1)));
        assert_eq!(test_summary("Compiling kodact v0.1\nFinished"), None);
    }

    #[test]
    fn each_finished_step_has_its_chip() {
        let done = ToolStatus::Done;
        assert_eq!(
            chip_of(&call(ToolKind::Read, "src/ui/theme.rs", done, "")),
            Some(("Read theme.rs".into(), false))
        );
        assert_eq!(
            chip_of(&call(ToolKind::Bash, "cargo test", done, "test result: ok. 9 passed; 0 failed")),
            Some(("9 passed".into(), false))
        );
        assert_eq!(
            chip_of(&call(ToolKind::Bash, "cargo test", ToolStatus::Failed, "test result: FAILED. 8 passed; 1 failed")),
            Some(("1 failed · 8 passed".into(), true))
        );
        assert_eq!(
            chip_of(&call(ToolKind::Web, "https://zed.dev/blog/x", done, "")),
            Some(("Read zed.dev".into(), false))
        );
        let mut edit = call(ToolKind::Edit, "src/ui/sheet_view.rs", done, "");
        edit.diff = vec![
            crate::state::DiffLine { kind: DiffKind::Add, text: "a".into() },
            crate::state::DiffLine { kind: DiffKind::Add, text: "b".into() },
            crate::state::DiffLine { kind: DiffKind::Del, text: "c".into() },
        ];
        assert_eq!(chip_of(&edit), Some(("+2 −1 sheet_view.rs".into(), false)));
        assert_eq!(chip_of(&call(ToolKind::Read, "x", ToolStatus::Running, "")), None);
        assert_eq!(chip_of(&call(ToolKind::Other, "Task", done, "")), None);
    }

    #[test]
    fn the_spring_overshoots_a_little_and_lands() {
        let peak = (0..=100).map(|i| crate::theme::easing::spring(i as f32 / 100.)).fold(0., f32::max);
        assert!(peak > 1.01 && peak < 1.05, "{peak}");
        assert!((crate::theme::easing::spring(1.) - 1.).abs() < 1e-6);
        assert_eq!(crate::theme::easing::spring(0.), 0.);
    }
}
