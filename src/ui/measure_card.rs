//! The measurement card: a benchmark's result drawn as two bars, before and
//! after, on one scale, read from what the run itself printed (criterion's
//! `time: [low median high]` and `change: [… median% …]`), never guessed.
//! After is the median; before is the median the change was measured
//! against. When the chat's goal names a frame rate ("120 fps"), its budget
//! is a dashed line across both bars, labelled above them.
//!
//! The bars grow from the left (700ms, out), the second 120ms after the
//! first, once, as the card first shows.

use std::time::Duration;

use gpui::{div, prelude::*, px, relative, AnimationExt as _, AnyElement, FontWeight, SharedString};

use crate::theme::Theme;

/// One benchmark a run reported: its name, its median (ms), and the median
/// change against the saved baseline (−0.691 for −69.1%), when it says.
#[derive(Clone, Debug, PartialEq)]
pub struct Bench {
    pub name: String,
    pub median_ms: f32,
    pub change: Option<f32>,
}

impl Bench {
    /// The median before the change, from the change criterion measured.
    pub fn before_ms(&self) -> Option<f32> {
        self.change.filter(|c| *c > -1.).map(|c| self.median_ms / (1. + c))
    }
}

fn to_ms(v: f32, unit: &str) -> Option<f32> {
    Some(match unit {
        "ns" => v / 1e6,
        "µs" | "us" => v / 1e3,
        "ms" => v,
        "s" => v * 1e3,
        _ => return None,
    })
}

/// The benchmarks in a run's output, as criterion prints them.
pub fn parse(out: &str) -> Vec<Bench> {
    let mut found: Vec<Bench> = vec![];
    for line in out.lines() {
        let line = line.trim();
        if let Some(i) = line.find("time:") {
            let name = line[..i].trim().to_string();
            let inner = line[i + 5..].trim().trim_start_matches('[').trim_end_matches(']');
            let parts: Vec<&str> = inner.split_whitespace().collect();
            // low unit median unit high unit
            if parts.len() >= 4 {
                if let Some(ms) = parts[2].parse::<f32>().ok().and_then(|v| to_ms(v, parts[3])) {
                    found.push(Bench { name, median_ms: ms, change: None });
                }
            }
        } else if let Some(i) = line.find("change:") {
            let inner = line[i + 7..].trim();
            let inner = inner.split(']').next().unwrap_or("").trim_start_matches('[');
            let parts: Vec<&str> = inner.split_whitespace().collect();
            if let (Some(b), Some(mid)) = (found.last_mut(), parts.get(1)) {
                if let Ok(p) = mid.trim_end_matches('%').parse::<f32>() {
                    b.change = Some(p / 100.);
                }
            }
        }
    }
    found
}

/// A frame budget from a goal's words: "120 fps" is 8.3 ms.
pub fn budget(goal: &str) -> Option<(f32, u32)> {
    let words: Vec<&str> = goal.split_whitespace().collect();
    words.windows(2).find_map(|w| {
        let fps = w[0].parse::<u32>().ok().filter(|_| w[1].eq_ignore_ascii_case("fps"))?;
        (fps > 0).then(|| (1000. / fps as f32, fps))
    })
}

/// The scale's end: the next 10 ms (or 1 ms for small numbers) past `v`.
fn scale_end(v: f32) -> f32 {
    let step = if v > 10. { 10. } else { 1. };
    ((v / step).ceil() * step).max(step)
}

fn fmt_ms(v: f32) -> String {
    if v >= 100. { format!("{v:.0} ms") } else { format!("{v:.1} ms") }
}

/// The card for `bench`; `place` says where it ran, `budget` the goal's
/// frame budget, `key` names its animation.
pub fn render(
    bench: &Bench,
    place: &str,
    optimized: bool,
    budget: Option<(f32, u32)>,
    key: &str,
    t: &Theme,
) -> Option<AnyElement> {
    let before = bench.before_ms()?;
    let after = bench.median_ms;
    let end = scale_end(before.max(after).max(budget.map_or(0., |b| b.0)));
    let grow = super::motion::played(700);
    let fresh = super::motion::first_seen(&format!("bench-{key}"), grow + 120)
        .filter(|_| !super::motion::reduced_motion());
    let label_w = t.size.bench_label;
    let value_w = t.size.bench_value;
    // A row: its label, the plot (relative so lines and labels can sit at a
    // place on the scale), its value.
    let row = |label: AnyElement, plot: gpui::Div, value: AnyElement| {
        div()
            .flex()
            .items_center()
            .gap(t.space.sm)
            .child(div().w(label_w).flex_none().child(label))
            .child(plot.flex_1().relative())
            .child(div().w(value_w).flex_none().flex().justify_end().child(value))
    };
    let at = |v: f32| relative((v / end).clamp(0., 1.));
    let dashed = |frac: f32| {
        let color = t.colors.text_muted;
        gpui::canvas(
            |_, _, _| {},
            move |b, _, w, _| {
                let x = b.origin.x + b.size.width * frac;
                let mut p = gpui::PathBuilder::stroke(px(1.)).dash_array(&[px(3.), px(3.)]);
                p.move_to(gpui::point(x, b.origin.y));
                p.line_to(gpui::point(x, b.origin.y + b.size.height));
                if let Ok(path) = p.build() {
                    w.paint_path(path, color);
                }
            },
        )
        .absolute()
        .inset_0()
    };
    let bar = |i: usize, v: f32, color: gpui::Hsla| {
        let frac = (v / end).clamp(0., 1.);
        let b = div().h(px(10.)).rounded(px(2.)).bg(color);
        match fresh {
            Some(when) => {
                let delay = 120 * i as u64;
                let total = grow + delay;
                let gone = (when.elapsed().as_millis() as u64).min(total);
                let start = gone as f32 / total as f32;
                let (total_f, delay_f, grow_f) = (total as f32, delay as f32, grow as f32);
                b.with_animation(
                    SharedString::from(format!("bench-{key}-{i}")),
                    gpui::Animation::new(Duration::from_millis((total - gone).max(1))),
                    move |d, k| {
                        let ms = (start + (1. - start) * k) * total_f;
                        let e = super::motion::ease_out((ms - delay_f) / grow_f);
                        d.w(relative(frac * e))
                    },
                )
                .into_any_element()
            }
            None => b.w(relative(frac)).into_any_element(),
        }
    };
    let mono = |text: String, color: gpui::Hsla| {
        div()
            .font_family(t.font_mono.clone())
            .text_size(t.size.text_tiny)
            .text_color(color)
            .child(text)
            .into_any_element()
    };
    let words = |text: &'static str| {
        div()
            .text_size(t.size.text_small)
            .text_color(t.colors.text_muted)
            .child(text)
            .into_any_element()
    };
    let budget_frac = budget.map(|b| (b.0 / end).clamp(0., 1.));
    let lines = |d: gpui::Div| match budget_frac {
        Some(f) => d.child(dashed(f)),
        None => d,
    };
    let ticks: Vec<f32> = {
        let step = if end > 10. { 10. } else { end / 5. };
        let n = (end / step).round() as usize;
        (0..=n).map(|i| i as f32 * step).collect()
    };
    let card = div()
        .rounded(t.radius.card)
        .bg(t.colors.surface)
        .border_1()
        .border_color(t.colors.border)
        .shadow(vec![t.top_light()])
        .px(t.space.lg)
        .py(t.space.md)
        .flex()
        .flex_col()
        .gap(t.space.sm)
        .child(
            div()
                .flex()
                .items_center()
                .gap(t.space.sm)
                .child(
                    div()
                        .text_size(t.text.body_sm)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.colors.text_strong)
                        .child(bench.name.clone()),
                )
                .child(
                    div()
                        .text_size(t.size.text_small)
                        .text_color(t.colors.text_muted)
                        .child("median"),
                )
                .child(div().flex_1())
                .child(mono(
                    if optimized { format!("{place} · release") } else { place.to_string() },
                    t.colors.text_subtle,
                )),
        )
        // The budget's label, above the bars (never over the axis).
        .children(budget.map(|(ms, fps)| {
            row(
                div().into_any_element(),
                div().h(px(16.)).child(
                    div()
                        .absolute()
                        .left(at(ms))
                        .ml(px(-1.))
                        .top_0()
                        .whitespace_nowrap()
                        .child(mono(format!("{} · {fps} fps", fmt_ms(ms)), t.colors.text_muted)),
                ),
                div().into_any_element(),
            )
        }))
        .child(row(
            words("Before"),
            lines(div().h(px(22.)).flex().items_center()).child(bar(0, before, t.colors.text_subtle)),
            mono(fmt_ms(before), t.colors.text_muted),
        ))
        .child(row(
            words("After"),
            lines(div().h(px(22.)).flex().items_center()).child(bar(1, after, t.extra.success)),
            mono(fmt_ms(after), t.colors.text_strong),
        ))
        .child(row(
            div().into_any_element(),
            div().h(px(14.)).children(ticks.iter().map(|v| {
                div()
                    .absolute()
                    .left(at(*v))
                    .top_0()
                    .child(mono(format!("{v:.0}"), t.colors.text_subtle))
            })),
            mono("ms".into(), t.colors.text_subtle),
        ));
    Some(card.into_any_element())
}

#[cfg(test)]
mod tests {
    use super::{budget, parse, scale_end};

    const OUT: &str = "    Finished bench [optimized] target(s) in 38.1s
     Running benches/scroll.rs
scroll/200_blocks      time:   [8.21 ms 8.33 ms 8.47 ms]
                       change: [-69.8% -69.1% -68.3%] (p = 0.00 < 0.05)
                       Performance has improved.
scroll/40_blocks       time:   [2.02 ms 2.05 ms 2.09 ms]";

    #[test]
    fn it_reads_criterion_s_report() {
        let b = parse(OUT);
        assert_eq!(b.len(), 2);
        assert_eq!(b[0].name, "scroll/200_blocks");
        assert!((b[0].median_ms - 8.33).abs() < 1e-4);
        assert!((b[0].change.unwrap() + 0.691).abs() < 1e-4);
        // Before: the median the change was measured against.
        assert!((b[0].before_ms().unwrap() - 26.96).abs() < 0.05);
        assert_eq!(b[1].change, None);
        assert_eq!(b[1].before_ms(), None);
    }

    #[test]
    fn units_come_to_milliseconds() {
        let b = parse("x time: [900 µs 950 µs 1.0 ms]\ny time: [1.2 s 1.3 s 1.4 s]");
        assert!((b[0].median_ms - 0.95).abs() < 1e-4);
        assert!((b[1].median_ms - 1300.).abs() < 1e-2);
    }

    #[test]
    fn a_goal_s_frame_rate_is_its_budget() {
        let (ms, fps) = budget("200-block chat scrolls at 120 fps on Windows").unwrap();
        assert_eq!(fps, 120);
        assert!((ms - 8.333).abs() < 1e-2);
        assert_eq!(budget("tests pass"), None);
    }

    #[test]
    fn the_scale_ends_on_a_round_number_past_the_bars() {
        assert_eq!(scale_end(26.96), 30.);
        assert_eq!(scale_end(8.33), 9.);
    }
}
