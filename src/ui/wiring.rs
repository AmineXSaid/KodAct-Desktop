//! What a chat used (Signal, live), as the Session column's "Used in this
//! chat" lists it: a scan list, not a diagram. One 30px row per source: its
//! kind (Model, Shell, Agent, Skill, MCP) in the quiet ink, its name, a
//! count or a state in the data face ("6 runs", "1 load", "done"), and when
//! it was last used ("now", "2m"). A source called right now warms (the
//! heat's wash, its count in heat) and cools over `cool_ms` once the call
//! ends; the rest rest.

use std::time::Duration;

use gpui::{div, prelude::*, px, AnimationExt as _, AnyElement, SharedString};

use crate::theme::Theme;

/// What a row stands for: its kind says so.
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
            Kind::Model => "Model",
            Kind::Mcp => "MCP",
            Kind::Skill => "Skill",
            Kind::Agent => "Agent",
            Kind::Shell => "Shell",
            Kind::More => "",
        }
    }

    /// The word a count takes ("6 runs", "1 load").
    fn unit(self, n: usize) -> String {
        let (one, many) = match self {
            Kind::Shell | Kind::Agent => ("run", "runs"),
            Kind::Skill => ("load", "loads"),
            _ => ("call", "calls"),
        };
        format!("{n} {}", if n == 1 { one } else { many })
    }
}

/// One thing the chat used.
pub struct Node {
    pub kind: Kind,
    pub name: SharedString,
    /// Calls to it so far.
    pub count: usize,
    /// In use right now.
    pub hot: bool,
    /// Its state in words, where a count says less ("done", "running").
    pub state: Option<SharedString>,
    /// When it was last used, where the app knows ("5m").
    pub when: Option<SharedString>,
    /// What its tooltip says (an MCP server's tools).
    pub tip: Option<SharedString>,
    /// A click: opens what it stands for (an agent's run).
    pub on_click: Option<Box<dyn Fn(&mut gpui::App) + 'static>>,
}

/// "now", "2m", "1h" since `at`.
pub fn ago(at: std::time::Instant) -> SharedString {
    let s = at.elapsed().as_secs();
    match s {
        0..=59 => "now".into(),
        60..=3599 => format!("{}m", s / 60).into(),
        _ => format!("{}h", s / 3600).into(),
    }
}

/// The list; `key` names the chat, for each row's cooling.
pub fn render(t: &Theme, nodes: Vec<Node>, key: &str) -> AnyElement {
    let rows = nodes.into_iter().enumerate().map(|(i, n)| {
        let row_key = format!("used-{key}-{:?}-{}", n.kind, n.name);
        let node = if n.hot { super::heat_rail::Node::Working } else { super::heat_rail::Node::Done };
        let cooling = super::heat_rail::landed(&row_key, node, t);
        let count = n.state.clone().unwrap_or_else(|| match n.kind {
            Kind::More | Kind::Model if n.count == 0 => SharedString::default(),
            k => k.unit(n.count).into(),
        });
        let when = if n.hot { Some("now".into()) } else { n.when.clone() };
        let hover = t.colors.hover;
        let (wash, heat) = (t.heat_wash(), t.heat());
        let clickable = n.on_click.is_some();
        let kind_label = n.kind.label();
        let row_name = n.name.clone();
        let row = div()
            .id(SharedString::from(format!("{row_key}-{i}")))
            .flex()
            .items_center()
            .gap(t.space.sm)
            .h(t.size.row)
            .px(px(6.))
            .rounded(t.size.radius_row)
            .text_size(t.size.text_small)
            .text_color(t.colors.text)
            .when(n.hot, |d| d.bg(wash))
            .when(!n.hot && clickable, |d| d.hover(move |s| s.bg(hover)))
            .when(clickable, |d| {
                let aria = if count.is_empty() {
                    SharedString::from(format!("{kind_label}: {row_name}"))
                } else {
                    SharedString::from(format!("{kind_label}: {row_name} ({count})"))
                };
                super::button::reachable(d, t)
                    .cursor_pointer()
                    .role(gpui::accesskit::Role::Button)
                    .aria_label(aria)
            })
            .child(
                div()
                    .w(t.size.bench_label)
                    .flex_none()
                    .text_size(t.size.text_meta)
                    .text_color(t.colors.text_muted)
                    .child(kind_label),
            )
            .child(div().flex_1().min_w_0().truncate().child(n.name.clone()))
            .child(
                div()
                    .flex_none()
                    .font_family(t.font_mono.clone())
                    .text_size(t.size.text_tiny)
                    .text_color(if n.hot { heat } else { t.colors.text_muted })
                    .child(count),
            )
            .child(
                div()
                    .w(px(28.))
                    .flex_none()
                    .flex()
                    .justify_end()
                    .font_family(t.font_mono.clone())
                    .text_size(t.size.text_tiny)
                    .text_color(t.colors.text_muted)
                    .children(when),
            )
            .when(clickable, |d| {
                d.child(super::icon(
                    "icons/chevron-right.svg",
                    t.size.icon_xs,
                    t.colors.text_muted,
                ))
            })
            .when_some(n.tip.clone(), |d, tip| {
                d.tooltip(move |w, cx| gpui::component::tooltip::Tooltip::new(tip.clone()).build(w, cx))
            })
            .when_some(n.on_click, |d, f| d.on_click(move |_, _, cx| f(cx)));
        // A node the chat has just taken up rises in under the others.
        let arrives = SharedString::from(format!("{row_key}-in"));
        // Just called: the wash cools off the row.
        let row = match cooling {
            Some(at) if !n.hot => {
                let cool = super::motion::played(t.size.cool_ms);
                let gone = (at.elapsed().as_millis() as u64).min(cool);
                let start = gone as f32 / cool.max(1) as f32;
                row.with_animation(
                    SharedString::from(format!("{row_key}-cool")),
                    gpui::Animation::new(Duration::from_millis((cool - gone).max(1))),
                    move |d, k| {
                        let e = super::motion::ease_out(start + (1. - start) * k);
                        d.bg(wash.opacity(wash.a * (1. - e)))
                    },
                )
                .into_any_element()
            }
            _ => row.into_any_element(),
        };
        super::motion::row_in_full(row, arrives, i, t)
    });
    div().flex().flex_col().children(rows).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::Kind;

    #[test]
    fn a_count_takes_its_kind_s_word() {
        assert_eq!(Kind::Shell.unit(6), "6 runs");
        assert_eq!(Kind::Skill.unit(1), "1 load");
        assert_eq!(Kind::Mcp.unit(0), "0 calls");
        assert_eq!(Kind::Model.unit(38), "38 calls");
    }
}
