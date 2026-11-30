//! The heat rail: KodAct's signature down the left of a run's opened steps.
//! Each step is a node on one hairline, in the status language the app
//! shares (the working line, the endpoint badges): ember while it works,
//! ink once done, danger when it failed, warning when it was stopped.
//! While the run is live the line itself glows ember, as metal still hot
//! from the strike, and the working node breathes in a halo of its heat,
//! flashing white-hot at the top of each breath; when the run ends it
//! cools to a hairline. The glow and the white-hot spark that runs down it
//! belong to the group, not to a step, so one line carries them whatever
//! the steps' heights.

use gpui::{
    div, linear_color_stop, linear_gradient, prelude::*, px, Animation, AnimationExt, AnyElement,
    ElementId, Hsla, Pixels,
};

use crate::state::ToolStatus;
use crate::theme::Theme;

/// The gutter's width.
pub const WIDE: f32 = 14.;

/// A step's state on the rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Node {
    Working,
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
            Node::Working => t.extra.live,
            Node::Done => t.colors.text_muted,
            Node::Failed => t.extra.danger,
            Node::Stopped => t.extra.warning,
        }
    }
}

/// A step row's padding above its first line, so the rail starts where the
/// first node sits.
const NODE_TOP: f32 = 3.;

/// The live run's line, laid over the group's steps (the box holding them,
/// `relative`, with `inset` px from its left edge to the gutter): a hairline
/// warming to ember with a soft glow, and a short white-hot spark that
/// travels down it every 2.2s, easing in as it falls and fading at both
/// ends. Still lines under reduced motion.
pub fn live_line(inset: Pixels, id: impl Into<ElementId>, t: &Theme) -> AnyElement {
    const SPARK_H: f32 = 22.;
    const BOX_W: f32 = 3.;
    let centre = NODE_TOP + f32::from(t.size.quiet_line) / 2.;
    let ember = t.extra.live;
    let white = t.extra.white_hot;
    let line = div()
        .absolute()
        .left(px(1.))
        .w(px(1.))
        .top_0()
        .bottom_0()
        .bg(linear_gradient(
            180.,
            linear_color_stop(t.colors.border, 0.),
            linear_color_stop(ember, 0.7),
        ))
        .shadow(vec![gpui::BoxShadow {
            color: ember.opacity(0.5),
            offset: gpui::point(px(0.), px(0.)),
            blur_radius: px(8.),
            spread_radius: px(-1.),
            inset: false,
        }]);
    let frame = div()
        .absolute()
        .left(inset + px((WIDE - 1.) / 2. - 1.))
        .w(px(BOX_W))
        .top(px(centre))
        .bottom(px(10.))
        .child(line);
    if super::motion::reduced_motion() {
        return frame.into_any_element();
    }
    // The spark rides a column split by two spacers whose growth is its
    // position, so it needs no knowledge of the group's height.
    let spark = move |k: f32| {
        let fall = k * k;
        let fade = (k / 0.2).min(1.) * (1. - ((k - 0.8) / 0.2).clamp(0., 1.));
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
                    .child(div().flex_1().bg(linear_gradient(
                        180.,
                        linear_color_stop(white.opacity(0.), 0.),
                        linear_color_stop(white.opacity(fade), 1.),
                    )))
                    .child(div().flex_1().bg(linear_gradient(
                        180.,
                        linear_color_stop(white.opacity(fade), 0.),
                        linear_color_stop(white.opacity(0.), 1.),
                    ))),
            )
            .child(below)
    };
    frame
        .child(div().absolute().size_full().with_animation(
            id,
            Animation::new(std::time::Duration::from_millis(2200)).repeat(),
            move |d, k| d.child(spark(k)),
        ))
        .into_any_element()
}

/// The rail's gutter for one step: its node, and the line through it (from
/// the node up when it isn't the first, down when it isn't the last).
pub fn gutter(
    node: Node,
    first: bool,
    last: bool,
    hot: bool,
    id: impl Into<ElementId>,
    t: &Theme,
) -> AnyElement {
    const DOT: f32 = 8.;
    // The node sits on the step's first line, centred on its quiet line.
    let centre = NODE_TOP + f32::from(t.size.quiet_line) / 2.;
    let line = t.colors.border;
    let x = (WIDE - 1.) / 2.;
    let stroke = || div().absolute().left(px(x)).w(px(1.)).bg(line);
    let color = node.color(t);
    let white = t.extra.white_hot;
    // A working node sits in a halo of its own heat.
    const HALO: f32 = 14.;
    let halo = (node == Node::Working).then(|| {
        div()
            .absolute()
            .top(px(centre - HALO / 2.))
            .left(px((WIDE - HALO) / 2.))
            .size(px(HALO))
            .rounded_full()
            .bg(t.extra.ember_wash)
    });
    let dot = div()
        .absolute()
        .top(px(centre - DOT / 2.))
        .left(px((WIDE - DOT) / 2.))
        .size(px(DOT))
        .rounded_full()
        .bg(color)
        // A ring of the surface around it, so the line seems to pass behind.
        .border_1()
        .border_color(t.colors.surface);
    let dot: AnyElement = if node == Node::Working && !super::motion::reduced_motion() {
        dot.with_animation(
            id,
            Animation::new(std::time::Duration::from_millis(1200))
                .repeat()
                .with_easing(gpui::ease_in_out),
            move |d, k| {
                // Glows and settles, as an ember breathing; at the top of
                // the breath it flashes toward white heat.
                let peak = 1. - (2. * k - 1.).abs();
                let glow = 0.55 + 0.45 * peak;
                let hot = ((peak - 0.7) / 0.3).clamp(0., 1.) * 0.6;
                d.bg(super::activity::blend(color, white, hot).opacity(glow))
            },
        )
        .into_any_element()
    } else {
        dot.into_any_element()
    };
    div()
        .relative()
        .flex_none()
        .w(px(WIDE))
        .self_stretch()
        // A live run draws its line once, for the whole group (`live_line`).
        .when(!hot && !first, |d| d.child(stroke().top_0().h(px(centre))))
        .when(!hot && !last, |d| d.child(stroke().top(px(centre)).bottom_0()))
        .children(halo)
        .child(dot)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::Node;
    use crate::state::ToolStatus;

    #[test]
    fn each_status_has_its_place_on_the_rail() {
        assert_eq!(Node::of(ToolStatus::Running), Node::Working);
        assert_eq!(Node::of(ToolStatus::Done), Node::Done);
        assert_eq!(Node::of(ToolStatus::Failed), Node::Failed);
        assert_eq!(Node::of(ToolStatus::Interrupted), Node::Stopped);
    }
}
