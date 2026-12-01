//! What a chat is wired to (Signal), as the Session column's "Used in this
//! chat" draws it: the chat as a hub on the left, and on the right one node
//! per thing it used (the model, each MCP server, each skill, each
//! sub-agent, the shell), each on a wire from the hub. A thing in use right
//! now glows ember, and a pulse runs along its wire into the hub, white-hot
//! at its head; everything else rests on a hairline. Reduced motion keeps
//! the glow and drops the pulse.

use std::time::Duration;

use gpui::{
    canvas, div, point, prelude::*, px, Animation, AnimationExt, AnyElement, Bounds, FontWeight,
    Hsla, PathBuilder, Pixels, Point, SharedString, Window,
};

use crate::theme::Theme;

/// What a node stands for: its small label says so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Model,
    Mcp,
    Skill,
    Agent,
    Shell,
    /// The rest, past what fits.
    More,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Kind::Model => "model",
            Kind::Mcp => "mcp",
            Kind::Skill => "skill",
            Kind::Agent => "agent",
            Kind::Shell => "shell",
            Kind::More => "and",
        }
    }
}

/// One thing the chat used.
pub struct Node {
    pub kind: Kind,
    pub name: SharedString,
    /// Calls to it so far (shown past one).
    pub count: usize,
    /// In use right now.
    pub hot: bool,
    /// What its tooltip says (an MCP server's tools).
    pub tip: Option<SharedString>,
    /// A click: opens what it stands for (an agent's run).
    pub on_click: Option<Box<dyn Fn(&mut gpui::App) + 'static>>,
}

/// The hub's width, and where the node column starts.
const HUB_W: f32 = 96.;
const HUB_H: f32 = 34.;
const GAP: f32 = 14.;
/// One node's row, and the space between rows.
const ROW: f32 = 26.;
const STEP: f32 = 32.;
/// How long a pulse takes to run in along its wire.
const PULSE: Duration = Duration::from_millis(1100);

/// The diagram for `nodes`; `hub_hot` while the chat works.
pub fn render(t: &Theme, nodes: Vec<Node>, hub_hot: bool, key: &str) -> AnyElement {
    let n = nodes.len().max(1);
    let height = (STEP * n as f32 - (STEP - ROW)).max(HUB_H);
    let hub_y = height / 2.;
    // The wire to each node: from the hub's right edge to the node's left.
    let ends: Vec<(Point<f32>, bool)> = nodes
        .iter()
        .enumerate()
        .map(|(i, node)| {
            // A lone node sits level with the hub.
            let y = if n == 1 { hub_y } else { i as f32 * STEP + ROW / 2. };
            (point(HUB_W + GAP, y), node.hot)
        })
        .collect();
    let (line, ember, white) = (t.colors.border, t.extra.live, t.extra.white_hot);
    let wires = {
        let ends = ends.clone();
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                for (end, _) in &ends {
                    stroke(bounds, &curve(point(HUB_W, hub_y), *end), 0., 1., px(1.), line, window);
                }
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    };
    // The pulses, one animation for all the hot wires.
    let hot: Vec<Point<f32>> = ends.iter().filter(|e| e.1).map(|e| e.0).collect();
    let pulses = (!hot.is_empty() && !super::motion::reduced_motion()).then(|| {
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .with_animation(
                SharedString::from(format!("wiring-pulse-{key}")),
                Animation::new(PULSE).repeat().with_easing(gpui::ease_in_out),
                move |d, k| {
                    let hot = hot.clone();
                    d.child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                for end in &hot {
                                    // In from the node to the hub: a tail of
                                    // ember, its head white-hot.
                                    let c = curve(*end, point(HUB_W, hub_y));
                                    let head = k * 1.25;
                                    stroke(bounds, &c, head - 0.35, head, px(1.6), ember, window);
                                    stroke(bounds, &c, head - 0.08, head, px(2.), white, window);
                                }
                            },
                        )
                        .size_full(),
                    )
                },
            )
    });

    let hub = div()
        .absolute()
        .left_0()
        .top(px(hub_y - HUB_H / 2.))
        .w(px(HUB_W))
        .h(px(HUB_H))
        .flex()
        .items_center()
        .justify_center()
        .gap(t.space.xs + px(2.))
        .rounded(t.radius.card)
        .bg(t.extra.selected)
        .shadow(halo(t, hub_hot, vec![t.top_light(), t.hairline_ring()]))
        .text_size(t.text.caption)
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.colors.text_strong)
        .when(hub_hot, |d| {
            d.child(super::activity::heat(
                t,
                f32::from(t.size.icon_xs),
                SharedString::from(format!("wiring-hub-{key}")),
            ))
        })
        .child("This chat");

    let column = div()
        .absolute()
        .top(px(if n == 1 { hub_y - ROW / 2. } else { 0. }))
        .left(px(HUB_W + GAP))
        .right_0()
        .flex()
        .flex_col()
        .gap(px(STEP - ROW))
        .children(nodes.into_iter().enumerate().map(|(i, node)| pill(t, node, key, i)));

    div()
        .relative()
        .w_full()
        .h(px(height))
        .child(wires)
        .children(pulses)
        .child(hub)
        .child(column)
        .into_any_element()
}

/// A node: its kind in small letters, its name, and its count.
fn pill(t: &Theme, node: Node, key: &str, i: usize) -> AnyElement {
    let hover = t.extra.selected;
    let clickable = node.on_click.is_some();
    // Every node says its whole name on hover, whatever the room.
    let tip = node.tip.clone().unwrap_or_else(|| node.name.clone());
    let el = div()
        .id(SharedString::from(format!("wiring-{key}-{i}")))
        .flex()
        .items_center()
        .gap(t.space.xs + px(2.))
        .h(px(ROW))
        .max_w_full()
        .w_auto()
        .self_start()
        .pl(t.space.sm)
        .pr(t.space.snug)
        .rounded(t.radius.button)
        .bg(t.colors.surface)
        .shadow(halo(t, node.hot, vec![t.top_light(), t.hairline_ring()]))
        .text_size(t.text.caption)
        .text_color(if node.hot {
            t.colors.text_strong
        } else {
            t.colors.text
        })
        .child(
            div()
                .flex_none()
                .font_family(t.font_mono.clone())
                .text_size(px(10.))
                .text_color(t.colors.text_subtle)
                .child(node.kind.label().to_uppercase()),
        )
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(node.name.clone()),
        )
        .when(node.count > 1, |d| {
            d.child(
                div()
                    .flex_none()
                    .text_color(t.colors.text_subtle)
                    .child(format!("×{}", node.count)),
            )
        })
        .tooltip(move |w, cx| gpui::component::tooltip::Tooltip::new(tip.clone()).build(w, cx));
    match node.on_click {
        Some(go) if clickable => el
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .on_click(move |_, _, cx| go(cx))
            .into_any_element(),
        _ => el.into_any_element(),
    }
}

/// A node's ring: its hairline, and while it is in use a glow of the heat
/// round it.
fn halo(t: &Theme, hot: bool, mut base: Vec<gpui::BoxShadow>) -> Vec<gpui::BoxShadow> {
    if hot {
        base.push(gpui::BoxShadow {
            color: t.extra.live.opacity(0.6),
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: false,
        });
        base.push(gpui::BoxShadow {
            color: t.extra.ember_wash,
            offset: point(px(0.), px(0.)),
            blur_radius: px(10.),
            spread_radius: px(2.),
            inset: false,
        });
    }
    base
}

/// The wire from `a` to `b`: leaves `a` level, arrives at `b` level.
fn curve(a: Point<f32>, b: Point<f32>) -> [Point<f32>; 4] {
    let mx = (a.x + b.x) / 2.;
    [a, point(mx, a.y), point(mx, b.y), b]
}

fn at(c: &[Point<f32>; 4], s: f32) -> Point<f32> {
    let u = 1. - s;
    let (w0, w1, w2, w3) = (u * u * u, 3. * u * u * s, 3. * u * s * s, s * s * s);
    point(
        w0 * c[0].x + w1 * c[1].x + w2 * c[2].x + w3 * c[3].x,
        w0 * c[0].y + w1 * c[1].y + w2 * c[2].y + w3 * c[3].y,
    )
}

/// Paint the part of curve `c` from `from` to `to` (0..1 along it).
fn stroke(
    bounds: Bounds<Pixels>,
    c: &[Point<f32>; 4],
    from: f32,
    to: f32,
    width: Pixels,
    color: Hsla,
    window: &mut Window,
) {
    let (from, to) = (from.clamp(0., 1.), to.clamp(0., 1.));
    if to - from < 0.005 {
        return;
    }
    const STEPS: usize = 24;
    let o = bounds.origin;
    let p = |s: f32| {
        let q = at(c, s);
        point(o.x + px(q.x), o.y + px(q.y))
    };
    let mut path = PathBuilder::stroke(width);
    path.move_to(p(from));
    for i in 1..=STEPS {
        path.line_to(p(from + (to - from) * i as f32 / STEPS as f32));
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

#[cfg(test)]
mod tests {
    use super::{at, curve};
    use gpui::point;

    #[test]
    fn a_wire_runs_from_end_to_end() {
        let c = curve(point(0., 10.), point(100., 50.));
        let (a, b) = (at(&c, 0.), at(&c, 1.));
        assert!((a.x - 0.).abs() < 1e-4 && (a.y - 10.).abs() < 1e-4);
        assert!((b.x - 100.).abs() < 1e-4 && (b.y - 50.).abs() < 1e-4);
        // Halfway it has crossed to the middle.
        let m = at(&c, 0.5);
        assert!((m.x - 50.).abs() < 1e-3 && (m.y - 30.).abs() < 1e-3);
    }
}
