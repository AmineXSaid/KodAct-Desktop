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

/// The gap between tabs in the Lens.
const GAP: f32 = 2.;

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
    /// The digit of its shortcut (Ctrl+1 for Session); empty for a view
    /// with none.
    pub key: &'static str,
}

#[derive(IntoElement)]
pub struct Lens {
    items: Vec<Item>,
    open: usize,
    compact: bool,
    state: Entity<AppState>,
}

impl Lens {
    pub fn new(items: Vec<Item>, open: PanelTab, compact: bool, state: Entity<AppState>) -> Self {
        let open = items.iter().position(|i| i.which == open).unwrap_or(0);
        Self {
            items,
            open,
            compact,
            state,
        }
    }
}

thread_local! {
    /// The underline's last two places (from, to): the slide runs between them.
    static SLIDE: Cell<(usize, usize)> = const { Cell::new((usize::MAX, usize::MAX)) };
}

fn dot(color: Hsla, t: &Theme) -> gpui::Div {
    div().size(px(6.)).rounded(t.radius.pill).bg(color)
}

#[cfg(test)]
fn row_width(tabs: usize, open_w: f32, closed_w: f32) -> f32 {
    if tabs == 0 {
        return 0.;
    }
    open_w + (tabs - 1) as f32 * closed_w + (tabs as f32 + 1.) * GAP
}

fn lens_nav_target(i: usize, len: usize, key: &str) -> Option<usize> {
    if len == 0 {
        return None;
    }
    match key {
        "left" => Some(if i == 0 { len - 1 } else { i - 1 }),
        "right" => Some((i + 1) % len),
        "home" => Some(0),
        "end" => Some(len - 1),
        _ => None,
    }
}

impl RenderOnce for Lens {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let open = self.open;
        let compact = self.compact;
        let open_w = if compact {
            f32::from(t.size.lens_open_narrow)
        } else {
            f32::from(t.size.lens_open)
        };
        let closed_w = f32::from(t.size.lens_closed);
        let h = t.size.lens_h;
        let tab_icon = t.size.icon_sm;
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
        let x = |k: usize| GAP + k as f32 * (closed_w + GAP);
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
                .h(h)
                .w(px(open_w))
                .rounded(t.radius.button),
        )
        .with_animation(
            SharedString::from(format!("lens-{from}-{to}-{}", compact as u8)),
            Animation::new(Duration::from_millis(ms)).with_easing(gpui::ease_out_quint()),
            move |d, k| d.left(px(x0 + (x1 - x0) * k)),
        );
        let hover = t.colors.hover;
        let edge = t.colors.primary;
        let metas: Vec<(PanelTab, gpui::FocusHandle)> = self
            .items
            .iter()
            .map(|item| {
                let id = ElementId::Name(format!("lens-{:?}", item.which).into());
                let focus = window
                    .use_keyed_state(id, cx, |_, cx| cx.focus_handle())
                    .read(cx)
                    .clone();
                (item.which, focus)
            })
            .collect();
        let tabs = self.items.into_iter().enumerate().map(|(i, item)| {
            let on = i == open;
            let id = ElementId::Name(format!("lens-{:?}", item.which).into());
            let focus = metas[i].1.clone();
            let nav_metas = metas.clone();
            let (st, key_st, which) = (self.state.clone(), self.state.clone(), item.which);
            let tip: SharedString = if item.key.is_empty() {
                item.label.into()
            } else {
                format!("{}   {}", item.label, super::shortcut(item.key)).into()
            };
            let aria: SharedString = if item.live {
                format!("{}, working", item.label).into()
            } else {
                item.label.into()
            };
            div()
                .id(id)
                .role(gpui::accesskit::Role::Tab)
                .aria_label(aria)
                .relative()
                .flex_none()
                .h(h)
                .w(px(if on { open_w } else { closed_w }))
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
                        let pad = if compact { t.space.sm } else { t.space.sm + px(2.) };
                        let gap = if compact { t.space.xs + px(2.) } else { t.space.sm };
                        d.px(pad).child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .gap(gap)
                                .text_size(t.text.body_sm)
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.colors.text_strong)
                                // Chosen, its icon plays once.
                                .child(match tab_anim(item.which) {
                                    Some(a) => super::anim_icon::anim_icon(
                                        a,
                                        SharedString::from(format!("lens-anim-{:?}-{from}-{to}", item.which)),
                                        tab_icon,
                                        t.colors.text_strong,
                                        super::anim_icon::Play::Replay { n: 0, first: from != to },
                                    ),
                                    None => icon(item.icon, tab_icon, t.colors.text_strong)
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
                                        .when(!compact, |d| {
                                            d.children(item.meter.map(|f| {
                                                super::context_ring::ring(
                                                    px(12.),
                                                    px(2.),
                                                    f,
                                                    t.colors.border,
                                                    t.colors.primary,
                                                )
                                            }))
                                            .children(item.readout.clone())
                                        })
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
                                    tab_icon,
                                    ink,
                                    super::anim_icon::Play::Replay {
                                        n: super::anim_icon::hovers(&hkey),
                                        first: false,
                                    },
                                ),
                                None => icon(item.icon, tab_icon, ink).into_any_element(),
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
                .on_key_down(move |ev, window, cx| {
                    let k = ev.keystroke.key.as_str();
                    if let Some(next) = lens_nav_target(i, nav_metas.len(), k) {
                        window.focus(&nav_metas[next].1, cx);
                        key_st.update(cx, |s, cx| s.show_panel(nav_metas[next].0, cx));
                        cx.stop_propagation();
                    } else if matches!(k, "enter" | "space") {
                        key_st.update(cx, |s, cx| s.show_panel(which, cx));
                        cx.stop_propagation();
                    }
                })
        });
        div()
            .id("lens-tablist")
            .role(gpui::accesskit::Role::TabList)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Look, Theme};

    #[test]
    fn compact_lens_fits_minimum_panel_width() {
        for dark in [false, true] {
            let t = Theme::of(Look::Calm, dark);
            let header_chrome = f32::from(t.space.md + t.space.sm + t.space.xs + t.size.control) + 4.;
            let compact_w = row_width(
                5,
                f32::from(t.size.lens_open_narrow),
                f32::from(t.size.lens_closed),
            );
            assert!(
                compact_w + header_chrome <= 320.,
                "compact Lens overflows 320px: {}",
                compact_w + header_chrome
            );
            let normal_w = row_width(
                5,
                f32::from(t.size.lens_open),
                f32::from(t.size.lens_closed),
            );
            assert!(
                normal_w + header_chrome <= f32::from(t.size.session_panel),
                "normal Lens overflows session_panel: {}",
                normal_w + header_chrome
            );
        }
    }

    #[test]
    fn lens_arrow_navigation_wraps_and_jumps_ends() {
        assert_eq!(lens_nav_target(0, 5, "left"), Some(4));
        assert_eq!(lens_nav_target(4, 5, "right"), Some(0));
        assert_eq!(lens_nav_target(2, 5, "home"), Some(0));
        assert_eq!(lens_nav_target(2, 5, "end"), Some(4));
        assert_eq!(lens_nav_target(0, 0, "right"), None);
    }
}
