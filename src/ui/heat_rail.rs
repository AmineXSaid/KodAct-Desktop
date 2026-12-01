//! The heat rail: KodAct's signature down the left of a run's opened steps.
//! Each step is a dot on one hairline, in the status language the app
//! shares (the working line, the sidebar): ember while it works, rose while
//! it waits on you, ink once done, danger when it failed, warning when it
//! was stopped.
//!
//! Work is heat (MOTION.md). A running dot glows in a ring of its heat; the
//! moment its step lands it flashes hot and cools to ink over `cool_ms`,
//! once, and its label cools with it. While a run is live the line warms to
//! ember with a soft glow and a spark runs down it; when the run ends that
//! glow fades over `cool_ms` and the plain hairline is left. The glow and
//! the spark belong to the group, so one line carries them whatever the
//! steps' heights.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui::{
    div, linear_color_stop, linear_gradient, point, prelude::*, px, Animation, AnimationExt,
    AnyElement, BoxShadow, ElementId, Hsla, Pixels,
};

use crate::state::ToolStatus;
use crate::theme::Theme;

/// The gutter's width.
pub const WIDE: f32 = 14.;

/// A step's state on the rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Node {
    Working,
    /// Running, but held on a permission or a question for you.
    Waiting,
    Done,
    Failed,
    Stopped,
}

impl Node {
    pub fn of(status: ToolStatus) -> Node {
        match status {
            ToolStatus::Running => Node::Working,
            ToolStatus::Failed | ToolStatus::Declined => Node::Failed,
            ToolStatus::Interrupted => Node::Stopped,
            _ => Node::Done,
        }
    }

    /// The shared status colour.
    pub fn color(self, t: &Theme) -> Hsla {
        match self {
            Node::Working => t.heat(),
            Node::Waiting => t.extra.accent,
            Node::Done => t.colors.text_muted,
            Node::Failed => t.extra.danger,
            Node::Stopped => t.extra.warning,
        }
    }
}

thread_local! {
    /// What each step (and each group) looked like when last drawn, and
    /// when it landed: the one memory the cooling needs, so it plays once
    /// when a step turns done in view and never on a re-render, a scroll
    /// back, or a chat opened later. View state only; no I/O.
    static SEEN: RefCell<HashMap<String, (Node, Option<Instant>)>> = RefCell::new(HashMap::new());
}

/// Note `key` drawn as `node` now; while it is still cooling from landing
/// (working, then done), the moment it landed.
pub fn landed(key: &str, node: Node, t: &Theme) -> Option<Instant> {
    let cool = Duration::from_millis(super::motion::played(t.size.cool_ms));
    let now = Instant::now();
    SEEN.with(|seen| {
        let mut seen = seen.borrow_mut();
        let entry = seen.entry(key.to_string()).or_insert((node, None));
        if entry.0 == Node::Working && node == Node::Done {
            entry.1 = Some(now);
        } else if node != Node::Done {
            entry.1 = None;
        }
        entry.0 = node;
        entry.1.filter(|at| now.duration_since(*at) < cool)
    })
}

/// When `key` landed, while it is still cooling; reads the memory only (the
/// gutter is what notes each frame), for the step's label.
pub fn cooling_since(key: &str, t: &Theme) -> Option<Instant> {
    let cool = Duration::from_millis(super::motion::played(t.size.cool_ms));
    SEEN.with(|seen| {
        seen.borrow()
            .get(key)
            .and_then(|e| e.1)
            .filter(|at| at.elapsed() < cool)
    })
}

/// Where the cooling is at `k` (0..1 of `cool_ms`), as MOTION.md's table:
/// hot at 0, ember by 30%, ink at the end, each stretch on the out curve.
/// Returns (fill, ring px, glow px, scale) with the fill as a blend of the
/// three colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cool {
    /// 0 hot, 1 ember, 2 ink: where the fill sits between them.
    pub fill: f32,
    pub ring: f32,
    pub glow: f32,
    pub scale: f32,
}

pub fn cooling(k: f32) -> Cool {
    let ease = super::motion::ease_out;
    let k = k.clamp(0., 1.);
    if k < 0.3 {
        let u = ease(k / 0.3);
        Cool {
            fill: u,
            ring: 5. - 2. * u,
            glow: 14. - 6. * u,
            scale: 1.35 - 0.35 * u,
        }
    } else {
        let u = ease((k - 0.3) / 0.7);
        Cool {
            fill: 1. + u,
            ring: 3. * (1. - u),
            glow: 8. * (1. - u),
            scale: 1.,
        }
    }
}

fn ring(color: Hsla, spread: f32) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(spread),
        inset: false,
    }
}

fn glow(color: Hsla, blur: f32) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(blur),
        spread_radius: px(0.),
        inset: false,
    }
}

/// A step row's padding above its first line, so the rail starts where the
/// first dot sits.
const NODE_TOP: f32 = 3.;

/// The live run's line, laid over the group's steps (the box holding them,
/// `relative`, with `inset` px from its left edge to the gutter): a hairline
/// warming to ember from 65% down with a soft glow, and a short hot spark
/// that travels down it every 2.2s. When the run has just ended
/// (`ending`), the glow fades over `cool_ms` and no spark runs. Still under
/// reduced motion, and gone at once when the run ends.
pub fn live_line(
    inset: Pixels,
    ending: Option<Instant>,
    id: impl Into<ElementId>,
    t: &Theme,
) -> Option<AnyElement> {
    const SPARK_H: f32 = 22.;
    const BOX_W: f32 = 3.;
    let reduced = super::motion::reduced_motion();
    if ending.is_some() && reduced {
        return None;
    }
    let centre = NODE_TOP + f32::from(t.size.quiet_line) / 2.;
    let (heat, hot) = (t.heat(), t.heat_hot());
    let line = div()
        .absolute()
        .left(px(1.))
        .w(px(1.))
        .top_0()
        .bottom_0()
        .bg(linear_gradient(
            180.,
            linear_color_stop(heat.opacity(0.), 0.),
            linear_color_stop(heat, 0.65),
        ))
        .shadow(vec![BoxShadow {
            color: heat,
            offset: point(px(0.), px(0.)),
            blur_radius: px(8.),
            spread_radius: px(-1.),
            inset: false,
        }]);
    let id = id.into();
    let frame = div()
        .absolute()
        .left(inset + px((WIDE - 1.) / 2. - 1.))
        .w(px(BOX_W))
        .top(px(centre))
        .bottom(px(10.));
    if let Some(at) = ending {
        // The glow cools off the line, from where it had got to.
        let cool = super::motion::played(t.size.cool_ms);
        let gone = at.elapsed().as_millis() as u64;
        let left = cool.saturating_sub(gone).max(1);
        let from = 1. - gone as f32 / cool as f32;
        return Some(
            frame
                .child(line.with_animation(
                    ElementId::NamedChild(std::sync::Arc::new(id), "cool".into()),
                    Animation::new(Duration::from_millis(left)),
                    move |d, k| d.opacity(from * (1. - super::motion::ease_out(k))),
                ))
                .into_any_element(),
        );
    }
    let frame = frame.child(line);
    if reduced {
        return Some(frame.into_any_element());
    }
    // The spark rides a column split by two spacers whose growth is its
    // position, so it needs no knowledge of the group's height. Its fall
    // and fade are CSS's ease-in (.42,0,1,1), per keyframe as the mock has
    // them: down the whole rail, in by 20%, out by the foot.
    let ease_in = |k: f32| super::motion::bezier(0.42, 0., 1., 1., k);
    let spark = move |k: f32| {
        let fall = ease_in(k);
        let fade = if k < 0.2 { ease_in(k / 0.2) } else { 1. - ease_in((k - 0.2) / 0.8) };
        let mut above = div().flex_basis(px(0.));
        above.style().flex_grow = Some(fall.max(0.0001));
        let mut below = div().flex_basis(px(0.));
        below.style().flex_grow = Some((1. - fall).max(0.0001));
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .w(px(BOX_W))
            .flex()
            .flex_col()
            .child(above)
            .child(
                div()
                    .w_full()
                    .h(px(SPARK_H))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .rounded(px(2.))
                    .overflow_hidden()
                    .opacity(fade)
                    .child(div().flex_1().bg(linear_gradient(
                        180.,
                        linear_color_stop(hot.opacity(0.), 0.),
                        linear_color_stop(hot, 1.),
                    )))
                    .child(div().flex_1().bg(linear_gradient(
                        180.,
                        linear_color_stop(hot, 0.),
                        linear_color_stop(hot.opacity(0.), 1.),
                    ))),
            )
            .child(below)
    };
    let lap = Duration::from_millis(super::motion::played(2200));
    Some(
        frame
            .child(div().absolute().size_full().with_animation(
                id,
                Animation::new(lap).repeat(),
                move |d, k| d.child(spark(k)),
            ))
            .into_any_element(),
    )
}

/// The rail's gutter for one step: its dot, and the line through it (from
/// the dot up when it isn't the first, down when it isn't the last).
/// `landed` is when the step landed, while it cools (`landed()`); `key`
/// names its animation.
pub fn gutter(
    node: Node,
    first: bool,
    last: bool,
    hot: bool,
    landed: Option<Instant>,
    key: &str,
    t: &Theme,
) -> AnyElement {
    let dot_size = f32::from(t.size.rail_dot);
    // The dot sits on the step's first line, centred on its quiet line.
    let centre = NODE_TOP + f32::from(t.size.quiet_line) / 2.;
    let line = t.extra.border_strong;
    let x = (WIDE - 1.) / 2.;
    let stroke = || div().absolute().left(px(x)).w(px(1.)).bg(line);
    let place = move |d: gpui::Div, s: f32| {
        d.absolute()
            .top(px(centre - s / 2.))
            .left(px(WIDE / 2. - s / 2.))
            .size(px(s))
            .rounded_full()
    };
    let dot: AnyElement = match (node, landed) {
        (Node::Done, Some(at)) => {
            // Landed hot: cool to ink, from wherever the cooling has got to.
            let (hot_c, heat, ink, wash) = (t.heat_hot(), t.heat(), node.color(t), t.heat_wash());
            let cool = super::motion::played(t.size.cool_ms);
            let gone = (at.elapsed().as_millis() as u64).min(cool);
            let start = gone as f32 / cool as f32;
            let left = (cool - gone).max(1);
            div()
                .absolute()
                .size_full()
                .with_animation(
                    ElementId::Name(format!("cool-{key}").into()),
                    Animation::new(Duration::from_millis(left)),
                    move |d, k| {
                        let c = cooling(start + (1. - start) * k);
                        let fill = if c.fill <= 1. {
                            super::activity::blend(hot_c, heat, c.fill)
                        } else {
                            super::activity::blend(heat, ink, c.fill - 1.)
                        };
                        let fade = (c.ring / 3.).min(1.);
                        d.child(
                            place(div(), dot_size * c.scale)
                                .bg(fill)
                                .shadow(vec![
                                    ring(wash.opacity(wash.a * fade), c.ring),
                                    glow(heat.opacity((c.glow / 8.).min(1.)), c.glow),
                                ]),
                        )
                    },
                )
                .into_any_element()
        }
        (Node::Working, _) => place(div(), dot_size)
            .bg(node.color(t))
            .shadow(vec![ring(t.heat_wash(), 3.), glow(t.heat(), 10.)])
            .into_any_element(),
        (Node::Waiting, _) => place(div(), dot_size)
            .bg(node.color(t))
            .shadow(vec![ring(t.extra.accent_soft, 3.)])
            .into_any_element(),
        _ => place(div(), dot_size).bg(node.color(t)).into_any_element(),
    };
    div()
        .relative()
        .flex_none()
        .w(px(WIDE))
        .self_stretch()
        // A live run draws its line once, for the whole group (`live_line`).
        .when(!hot && !first, |d| d.child(stroke().top_0().h(px(centre))))
        .when(!hot && !last, |d| d.child(stroke().top(px(centre)).bottom_0()))
        .child(dot)
        .into_any_element()
}

/// A step's label ink while it cools: strong at the moment it lands, back
/// to the muted ink by the end (MOTION.md's label column).
pub fn label_ink(at: Instant, t: &Theme) -> (Hsla, Hsla, f32, u64) {
    let cool = super::motion::played(t.size.cool_ms);
    let gone = (at.elapsed().as_millis() as u64).min(cool);
    (
        t.colors.text_strong,
        t.colors.text_muted,
        gone as f32 / cool as f32,
        (cool - gone).max(1),
    )
}

#[cfg(test)]
mod tests {
    use super::{cooling, Node};
    use crate::state::ToolStatus;

    #[test]
    fn each_status_has_its_place_on_the_rail() {
        assert_eq!(Node::of(ToolStatus::Running), Node::Working);
        assert_eq!(Node::of(ToolStatus::Done), Node::Done);
        assert_eq!(Node::of(ToolStatus::Failed), Node::Failed);
        assert_eq!(Node::of(ToolStatus::Interrupted), Node::Stopped);
    }

    #[test]
    fn a_landing_step_cools_as_the_table_says() {
        let at = |k: f32| cooling(k);
        // 0%: hot, a 5px ring, a 14px glow, 1.35 big.
        assert_eq!(at(0.), super::Cool { fill: 0., ring: 5., glow: 14., scale: 1.35 });
        // 30%: ember, 3px ring, 8px glow, its own size.
        let thirty = at(0.3);
        assert!((thirty.fill - 1.).abs() < 1e-4 && (thirty.ring - 3.).abs() < 1e-3);
        assert!((thirty.glow - 8.).abs() < 1e-3 && (thirty.scale - 1.).abs() < 1e-4);
        // 100%: ink, nothing round it.
        let end = at(1.);
        assert!((end.fill - 2.).abs() < 1e-4 && end.ring.abs() < 1e-4 && end.glow.abs() < 1e-4);
        // It only ever cools.
        let mut last = at(0.);
        for i in 1..=50 {
            let c = at(i as f32 / 50.);
            assert!(c.fill >= last.fill && c.glow <= last.glow + 1e-4);
            last = c;
        }
    }

    #[test]
    fn a_step_cools_once_when_it_lands_and_not_when_first_seen_done() {
        let t = crate::theme::Theme::of(crate::theme::Look::Calm, true);
        assert!(super::landed("t-old", Node::Done, &t).is_none());
        assert!(super::landed("t-new", Node::Working, &t).is_none());
        assert!(super::landed("t-new", Node::Done, &t).is_some());
        // Drawn again in the same window: still cooling, from the same moment.
        assert!(super::landed("t-new", Node::Done, &t).is_some());
    }
}
