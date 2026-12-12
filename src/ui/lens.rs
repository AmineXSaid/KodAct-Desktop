//! The side panel's view switcher, "Lens": Session, Plan, Agents, Files and
//! Browser as tabs in the panel's title row. The open view is wider, with its icon,
//! its name and one readout ("2/6"); the others are icons. Every tab, open
//! or not, is named in its tooltip with its shortcut. A dot marks agents at work wherever you are.
//! A raised pill, the sidebar's selected ground, slides to the open tab. Every
//! icon is one size, quiet grey until hovered or chosen.

use std::cell::Cell;
use std::time::Duration;

use gpui::{
    div, prelude::*, px, Animation, AnimationExt, App, ElementId, Entity, FontWeight, Hsla,
    SharedString, Window,
};

use super::icon;
use crate::state::{AppState, PanelTab};
use crate::theme::{ActiveTheme, Theme};

/// The open view's tab and a closed view's square, and the gap.
const OPEN_W: f32 = 140.;
const CLOSED_W: f32 = 32.;
const GAP: f32 = 2.;
/// Every tab's icon, open or not: one size, so the row reads as one set.
const TAB_ICON: gpui::Pixels = px(15.);
const H: f32 = 28.;

pub struct Item {
    pub which: PanelTab,
    pub label: &'static str,
    pub icon: &'static str,
    /// Its one figure ("2/4", "3"), shown while it is open.
    pub readout: Option<String>,
    /// A share of a whole (the context used), drawn as the composer's ring
    /// before the readout, so the fill reads the same everywhere.
    pub meter: Option<f32>,
    /// Work going on in it now (agents running): a live dot.
    pub live: bool,
    /// The digit of its shortcut (Ctrl+1 for the Plan); empty for a view
    /// with none.
    pub key: &'static str,
}

#[derive(IntoElement)]
pub struct Lens {
    items: Vec<Item>,
    open: usize,
    state: Entity<AppState>,
}

impl Lens {
    pub fn new(items: Vec<Item>, open: PanelTab, state: Entity<AppState>) -> Self {
        let open = items.iter().position(|i| i.which == open).unwrap_or(0);
        Self { items, open, state }
    }
}

thread_local! {
    /// The underline's last two places (from, to): the slide runs between them.
    static SLIDE: Cell<(usize, usize)> = const { Cell::new((usize::MAX, usize::MAX)) };
}

fn dot(color: Hsla, t: &Theme) -> gpui::Div {
    div().size(px(6.)).rounded(t.radius.pill).bg(color)
}

impl RenderOnce for Lens {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let open = self.open;
        let (from, to) = SLIDE.with(|s| {
            let (a, b) = s.get();
            let next = if b == open {
                (a, b)
            } else {
                (if b == usize::MAX { open } else { b }, open)
            };
            s.set(next);
            next
        });
        let x = |k: usize| GAP + k as f32 * (CLOSED_W + GAP);
        let (x0, x1) = (x(from), x(to));
        let ms = if super::motion::reduced_motion() {
            1
        } else {
            t.size.pop_in_ms.max(180)
        };
        // The open tab's ground, raised like a selected row: it slides from
        // the last open view to this one (on the first frame it rests, so it
        // never arrives from nowhere).
        let underline = crate::theme::selected(
            &t,
            div()
                .absolute()
                .top(px(0.))
                .h(px(H))
                .w(px(OPEN_W))
                .rounded(t.radius.button),
        )
        .with_animation(
                SharedString::from(format!("lens-{from}-{to}")),
                Animation::new(Duration::from_millis(ms)).with_easing(gpui::ease_out_quint()),
            move |d, k| d.left(px(x0 + (x1 - x0) * k)),
        );
        let hover = t.colors.hover;
        let edge = t.colors.primary;
        let tabs = self.items.into_iter().enumerate().map(|(i, item)| {
            let on = i == open;
            let id = ElementId::Name(format!("lens-{:?}", item.which).into());
            let focus = window
                .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone();
            let (st, key_st, which) = (self.state.clone(), self.state.clone(), item.which);
            let tip: SharedString = if item.key.is_empty() {
                item.label.into()
            } else {
                format!("{}   {}", item.label, super::shortcut(item.key)).into()
            };
            div()
                .id(id)
                .relative()
                .flex_none()
                .h(px(H))
                .w(px(if on { OPEN_W } else { CLOSED_W }))
                .flex()
                .items_center()
                .rounded(t.radius.button)
                .border_1()
                .border_color(gpui::transparent_black())
                .track_focus(&focus)
                .tab_index(0)
                .focus_visible(move |s| s.border_color(edge))
                .cursor_pointer()
                .map(|d| {
                    if on {
                        // The name and readout fade in as the underline arrives.
                        d.px(t.space.sm + px(2.)).child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .gap(t.space.sm)
                                .text_size(t.text.body_sm)
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.colors.text_strong)
                                // Chosen, its icon plays once.
                                .child(match tab_anim(item.which) {
                                    Some(a) => super::anim_icon::anim_icon(
                                        a,
                                        SharedString::from(format!("lens-anim-{:?}-{from}-{to}", item.which)),
                                        TAB_ICON,
                                        t.colors.text_strong,
                                        super::anim_icon::Play::Replay { n: 0, first: from != to },
                                    ),
                                    None => icon(item.icon, TAB_ICON, t.colors.text_strong)
                                        .into_any_element(),
                                })
                                .child(item.label)
                                .child(
                                    div()
                                        .ml_auto()
                                        .flex()
                                        .items_center()
                                        .gap(t.space.xs + px(2.))
                                        .text_size(t.text.caption)
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(t.colors.text_muted)
                                        .children(item.meter.map(|f| {
                                            super::context_ring::ring(
                                                px(12.),
                                                px(2.),
                                                f,
                                                t.colors.border,
                                                t.colors.primary,
                                            )
                                        }))
                                        .children(item.readout.clone())
                                        .when(item.live, |d| d.child(dot(t.extra.live, &t))),
                                )
                                .with_animation(
                                    SharedString::from(format!("lens-label-{from}-{to}")),
                                    Animation::new(Duration::from_millis(ms))
                                        .with_easing(gpui::ease_out_quint()),
                                    |d, k| d.opacity(0.35 + 0.65 * k),
                                ),
                        )
                    } else {
                        let hkey = format!("lens-hover-{:?}", item.which);
                        // Grey at rest; full ink while the pointer is on it.
                        let ink = if super::anim_icon::hovered(&hkey) {
                            t.colors.text_strong
                        } else {
                            t.colors.text_muted
                        };
                        d.justify_center()
                            .hover(move |s| s.bg(hover))
                            .on_hover(super::anim_icon::track(hkey.clone()))
                            // Hovered, its icon plays once.
                            .child(match tab_anim(item.which) {
                                Some(a) => super::anim_icon::anim_icon(
                                    a,
                                    SharedString::from(hkey.clone()),
                                    TAB_ICON,
                                    ink,
                                    super::anim_icon::Play::Replay {
                                        n: super::anim_icon::hovers(&hkey),
                                        first: false,
                                    },
                                ),
                                None => icon(item.icon, TAB_ICON, ink).into_any_element(),
                            })
                            .when(item.live, |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .top(px(5.))
                                        .right(px(6.))
                                        .child(dot(t.extra.live, &t)),
                                )
                            })
                    }
                })
                // Every tab, open or not, names itself and its shortcut.
                .tooltip(move |w, cx| {
                    gpui::component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
                })
                .on_click(move |_, _, cx| st.update(cx, |s, cx| s.show_panel(which, cx)))
                .on_key_down(move |ev, _, cx| {
                    if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                        key_st.update(cx, |s, cx| s.show_panel(which, cx));
                        cx.stop_propagation();
                    }
                })
        });
        div()
            .relative()
            .h_full()
            .flex()
            .items_center()
            .gap(px(GAP))
            .px(px(GAP))
            .child(underline)
            .children(tabs)
    }
}

/// Each tab's animated icon (LOTTIE_PLAYER.md): Session the stacked layers,
/// Plan the list, Files the page, Browser the globe. Agents keeps its static
/// icon (no animation for it).
fn tab_anim(which: crate::state::PanelTab) -> Option<&'static str> {
    use crate::state::PanelTab::*;
    match which {
        Session => Some("layers"),
        Plan => Some("list"),
        Files => Some("file"),
        Browser => Some("globe"),
        _ => None,
    }
}
