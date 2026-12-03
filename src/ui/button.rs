//! KodAct's controls: one family of buttons (primary, secondary, ghost,
//! outlined, danger; icon-only or labelled; send and stop), the switch, the
//! segmented control and the selector trigger.
//!
//! Every control draws its colours, radii and sizes from the theme
//! (`theme.rs`), takes keyboard focus (Tab reaches it, Enter or Space presses
//! it, and a focus edge shows only for the keyboard), names itself to
//! assistive technology, and swallows clicks while disabled or loading.
//! Shapes are softly squared: 8px for buttons, 9px for outlined squares;
//! pills only for the switch.

use gpui::{
    accesskit, div, prelude::*, px, AnyElement, App, ClickEvent, ElementId, FocusHandle, Hsla,
    MouseButton, SharedString, Window,
};

use super::icon;
use crate::theme::{ActiveTheme, Theme};

type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;
type OnToggle = Box<dyn Fn(bool, &mut Window, &mut App) + 'static>;

/// How loud a button is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Variant {
    /// The one filled action on a surface: ink on paper (paper on charcoal).
    Primary,
    /// A bordered surface button: Cancel, Allow once, Save.
    Secondary,
    /// Quiet until hovered: toolbars, headers, menus.
    Ghost,
    /// A bordered square or chip on the surface: the composer's +.
    #[cfg_attr(not(test), allow(dead_code))]
    Outlined,
    /// A destructive confirm.
    Danger,
    /// The accent fill, kept for sending.
    Accent,
}

/// A button's height and padding.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Size {
    Compact,
    Regular,
}

/// The colours a variant paints at rest and hovered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    pub bg: Hsla,
    pub hover_bg: Hsla,
    pub fg: Hsla,
    pub border: Option<Hsla>,
}

impl Variant {
    /// A solid fill: it wears `Theme::button_face` and `elevation_button`.
    pub fn filled(self) -> bool {
        matches!(self, Variant::Primary | Variant::Danger | Variant::Accent)
    }

    /// A bordered surface button: it sits on `elevation_button` too.
    pub fn raised(self) -> bool {
        self == Variant::Secondary
    }

    pub fn paint(self, t: &Theme) -> Paint {
        let clear = t.colors.surface.opacity(0.);
        match self {
            Variant::Primary => Paint {
                bg: t.extra.fill,
                hover_bg: t.extra.fill_hover,
                fg: t.extra.fill_fg,
                border: None,
            },
            Variant::Secondary => Paint {
                bg: t.colors.surface,
                hover_bg: over(t.colors.hover, t.colors.surface),
                fg: t.colors.text,
                border: Some(t.extra.border_strong),
            },
            Variant::Ghost => Paint {
                bg: clear,
                hover_bg: t.colors.hover,
                fg: t.colors.text,
                border: None,
            },
            Variant::Outlined => Paint {
                bg: t.colors.surface,
                hover_bg: over(t.colors.hover, t.colors.surface),
                fg: t.colors.text,
                border: Some(t.extra.border_strong),
            },
            Variant::Danger => Paint {
                bg: t.extra.fill_danger,
                hover_bg: t.extra.fill_danger.opacity(0.9),
                fg: t.colors.primary_fg,
                border: None,
            },
            Variant::Accent => Paint {
                bg: t.extra.accent_fill,
                hover_bg: t.extra.accent_fill.opacity(0.9),
                fg: t.extra.accent_fg,
                border: None,
            },
        }
    }
}

/// A translucent wash over an opaque colour, as one colour: a hover over a
/// surface stays opaque, so nothing behind the button shows through.
fn over(wash: Hsla, base: Hsla) -> Hsla {
    let (w, b) = (wash.to_rgb(), base.to_rgb());
    let a = w.a;
    gpui::Rgba {
        r: w.r * a + b.r * (1. - a),
        g: w.g * a + b.g * (1. - a),
        b: w.b * a + b.b * (1. - a),
        a: b.a,
    }
    .into()
}

/// The focus handle a control keeps across frames, by its id.
fn focus_handle(id: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    // A tab stop: Tab and Shift Tab reach every button and row in turn.
    window
        .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle().tab_stop(true))
        .read(cx)
        .clone()
}

/// The keyboard focus edge every control shares: the accent's text shade.
fn focus_edge(t: &Theme) -> Hsla {
    t.colors.primary
}

/// A labelled button (an icon before or after the label is optional), or an
/// icon-only square when it has no label.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    variant: Variant,
    size: Size,
    label: Option<SharedString>,
    icon: Option<&'static str>,
    /// What the button is called to assistive technology and in its tooltip,
    /// when the label alone doesn't say (always, for an icon-only button).
    describe: Option<SharedString>,
    tooltip: bool,
    disabled: bool,
    loading: bool,
    selected: bool,
    /// A key that does the same, after the label in its own colour, quieter.
    hint: Option<SharedString>,
    /// Code after the label, in mono and quieter ("Always allow cargo bench *").
    note: Option<SharedString>,
    /// An icon-only button as an outlined square, not a pill (the composer's +).
    outlined: bool,
    on_click: Option<OnClick>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, variant: Variant) -> Self {
        Self {
            id: id.into(),
            variant,
            size: Size::Regular,
            label: None,
            icon: None,
            describe: None,
            tooltip: false,
            disabled: false,
            loading: false,
            selected: false,
            hint: None,
            note: None,
            outlined: false,
            on_click: None,
        }
    }

    /// Show the key that presses this button (`Enter`, `Esc`) after its label.
    pub fn note(mut self, code: impl Into<SharedString>) -> Self {
        self.note = Some(code.into());
        self
    }

    pub fn hint(mut self, key: impl Into<SharedString>) -> Self {
        self.hint = Some(key.into());
        self
    }

    pub fn primary(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, Variant::Primary).label(label)
    }

    pub fn secondary(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, Variant::Secondary).label(label)
    }

    pub fn ghost(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, Variant::Ghost).label(label)
    }

    pub fn danger(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, Variant::Danger).label(label)
    }

    /// The one decisive action, in the accent: Allow once, Send.
    pub fn accent(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self::new(id, Variant::Accent).label(label)
    }

    /// An icon-only button: transparent at rest, washed on hover, its name
    /// in a tooltip and to assistive technology.
    pub fn icon(
        id: impl Into<ElementId>,
        path: &'static str,
        describe: impl Into<SharedString>,
    ) -> Self {
        Self::new(id, Variant::Ghost)
            .with_icon(path)
            .describe(describe)
            .tooltip(true)
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn with_icon(mut self, path: &'static str) -> Self {
        self.icon = Some(path);
        self
    }

    pub fn describe(mut self, text: impl Into<SharedString>) -> Self {
        self.describe = Some(text.into());
        self
    }

    pub fn tooltip(mut self, on: bool) -> Self {
        self.tooltip = on;
        self
    }

    /// An icon-only button drawn as an outlined square (rounded like a
    /// button, a stronger hairline round it) instead of a pill.
    pub fn outlined(mut self) -> Self {
        self.outlined = true;
        self
    }

    pub fn compact(mut self) -> Self {
        self.size = Size::Compact;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Busy: a turning loader replaces the icon and clicks are swallowed, so
    /// an action can't be sent twice.
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Held open or chosen: a menu's trigger while its menu shows.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
}

fn focus_ring(edge: Hsla) -> Vec<gpui::BoxShadow> {
    vec![gpui::BoxShadow {
        color: edge,
        offset: gpui::point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(1.5),
        inset: false,
    }]
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let focus = focus_handle(&self.id, window, cx);
        let feel_id = ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "feel".into());
        let feel = window.use_keyed_state(feel_id, cx, |_, _| super::motion::Feel::default());
        let paint = self.variant.paint(&t);
        let icon_only = self.label.is_none();
        let inert = self.disabled || self.loading;
        let (hover_k, press_k) = if inert {
            (0., 0.)
        } else {
            feel.update(cx, |f, _| f.frame(&t, window))
        };
        let (h, pad, icon_size, text) = match (self.size, icon_only) {
            (Size::Compact, true) => (t.size.hit_sm, px(0.), t.size.icon_sm, t.text.caption),
            (Size::Regular, true) => (t.size.hit, px(0.), t.size.icon, t.text.body_sm),
            (Size::Compact, false) => (
                t.size.button_sm,
                t.space.snug,
                t.size.icon_sm,
                t.text.caption,
            ),
            (Size::Regular, false) => (t.size.button_h, px(14.), t.size.icon, t.text.body_sm),
        };
        // Everything you press has the control's corner, as the mock's
        // `.btn`; pills are for badges.
        let radius = match (icon_only, self.size) {
            (true, _) if self.outlined => t.radius.button,
            (true, _) => t.radius.control,
            (_, Size::Compact) => t.radius.compact,
            _ => t.radius.button,
        };
        let fg = if self.disabled {
            t.colors.text_subtle
        } else if self.variant == Variant::Ghost && icon_only && !self.selected {
            // An icon at rest is muted; it brightens smoothly with its wash on hover or press.
            Theme::blend(t.colors.text_muted, paint.fg, hover_k.max(press_k))
        } else {
            paint.fg
        };
        let eff_hover = if self.selected { 1. } else { hover_k };
        let hover_bg = paint.hover_bg;
        let plate_bg = if self.disabled
            && matches!(
                self.variant,
                Variant::Primary | Variant::Danger | Variant::Accent
            )
        {
            t.colors.hover
        } else if self.disabled {
            paint.bg
        } else if self.variant == Variant::Ghost {
            Theme::blend(
                Theme::blend(paint.bg, hover_bg, eff_hover),
                t.extra.press,
                press_k,
            )
        } else if self.variant.filled() {
            Theme::blend(paint.bg, hover_bg, eff_hover.max(press_k * 0.75))
        } else {
            Theme::blend(
                Theme::blend(paint.bg, hover_bg, eff_hover),
                over(t.extra.press, paint.bg),
                press_k,
            )
        };
        let border_col = if self.outlined && icon_only {
            t.extra.key_line
        } else {
            paint.border.unwrap_or(t.colors.surface.opacity(0.))
        };
        let lift = if self.disabled || self.selected {
            0.
        } else {
            1. - press_k
        };
        let ix = px((if icon_only { 0.9 } else { 1.1 }) * press_k);
        let iy = px(0.5 * press_k);
        let sink = px(0.45 * press_k);
        let plate = div()
            .absolute()
            .top(iy + sink)
            .bottom((iy - sink).max(px(0.)))
            .left(ix)
            .right(ix)
            .rounded(radius)
            .border_1()
            .border_color(border_col)
            .map(|d| {
                // What you press has a face and sits a hair off its surface;
                // pressed, its shadow and face sheen settle smoothly down.
                if self.disabled || self.selected {
                    d.bg(plate_bg)
                } else if self.variant.filled() {
                    d.bg(t.button_face_at(plate_bg, lift))
                        .shadow(t.elevation_button_at(lift))
                } else if self.variant.raised() {
                    d.bg(plate_bg).shadow(t.elevation_button_at(lift))
                } else {
                    d.bg(plate_bg)
                }
            });

        let lead: Option<AnyElement> = if self.loading {
            Some(spinner(icon_size, fg, self.id.clone()))
        } else {
            let s = 1. - 0.055 * press_k;
            self.icon.map(|p| {
                icon(p, icon_size, fg)
                    .with_transformation(gpui::Transformation::scale(gpui::size(s, s)))
                    .into_any_element()
            })
        };
        let describe = self.describe.clone().or_else(|| self.label.clone());
        let tooltip = self.tooltip.then(|| describe.clone()).flatten();
        let content = div()
            .relative()
            .top(sink)
            .min_w_0()
            .flex()
            .items_center()
            .justify_center()
            .gap(t.space.tight)
            .children(lead)
            .when_some(self.label, |d, l| {
                d.child(div().min_w_0().whitespace_nowrap().text_ellipsis().child(l))
            })
            .when_some(self.note.filter(|n| !n.is_empty()), |d, code| {
                d.child(
                    div()
                        .font_family(t.font_mono.clone())
                        .text_size(t.text.caption)
                        .opacity(0.7)
                        .child(code),
                )
            })
            // The key that presses it, a cap that takes the label's colour.
            .when_some(self.hint, |d, k| {
                d.child(
                    super::kbd(&t, k)
                        .ml(t.space.xs)
                        .bg(gpui::transparent_black())
                        .border_color(fg)
                        .text_color(fg)
                        .opacity(0.55),
                )
            });

        div()
            .id(self.id.clone())
            .role(accesskit::Role::Button)
            .when_some(describe, |d, l| d.aria_label(l))
            .track_focus(&focus)
            .tab_index(0)
            .tab_stop(!self.disabled)
            .relative()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .h(h)
            .when(icon_only, |d| d.w(h))
            .when(!icon_only, |d| d.px(pad))
            .rounded(radius)
            .text_size(text)
            .text_color(fg)
            // Labels on buttons are set in the heavier cut.
            .when(
                matches!(
                    self.variant,
                    Variant::Primary | Variant::Danger | Variant::Accent | Variant::Secondary
                ) || (self.variant == Variant::Ghost && self.size != Size::Compact),
                |d| d.font_weight(gpui::FontWeight::SEMIBOLD),
            )
            .focus_visible({
                let edge = focus_edge(&t);
                move |s| s.shadow(focus_ring(edge))
            })
            .when(!inert, |d| {
                let (f_hover, f_down, f_up, f_out) =
                    (feel.clone(), feel.clone(), feel.clone(), feel.clone());
                d.cursor_pointer()
                    .on_hover(move |on, _, cx| {
                        f_hover.update(cx, |s, cx| {
                            if s.set_hover(*on) {
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        // A press never moves the keyboard focus here (the composer keeps it).
                        window.prevent_default();
                        f_down.update(cx, |s, cx| {
                            s.press();
                            cx.notify();
                        });
                    })
                    .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                        f_up.update(cx, |s, cx| {
                            s.release();
                            cx.notify();
                        });
                    })
                    .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                        f_out.update(cx, |s, cx| {
                            s.release();
                            cx.notify();
                        });
                    })
            })
            .when(inert, |d| {
                d.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            })
            .when(self.disabled, |d| d.cursor_default().opacity(0.7))
            .child(plate)
            .child(content)
            .when_some(tooltip, |d, tip| {
                d.tooltip(move |window, cx| {
                    gpui::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
                })
            })
            .when_some(self.on_click.filter(|_| !inert), |d, f| {
                let f_tap = feel.clone();
                d.on_click(move |ev, window, cx| {
                    if matches!(ev, ClickEvent::Keyboard(_) | ClickEvent::Touch(_)) {
                        f_tap.update(cx, |s, cx| {
                            s.tap();
                            cx.notify();
                        });
                    }
                    f(ev, window, cx);
                })
            })
            .when(inert, |d| d.on_click(|_, _, cx| cx.stop_propagation()))
    }
}

/// The loader the busy button shows: Lucide's circle, turning.
fn spinner(size: gpui::Pixels, color: Hsla, id: ElementId) -> AnyElement {
    use gpui::{Animation, AnimationExt as _, Transformation};
    let svg = icon("icons/loader-circle.svg", size, color);
    if super::motion::reduced_motion() {
        return svg.into_any_element();
    }
    svg.with_animation(
        ElementId::NamedChild(std::sync::Arc::new(id), "spin".into()),
        Animation::new(std::time::Duration::from_millis(900)).repeat(),
        |s, k| s.with_transformation(Transformation::rotate(gpui::percentage(k))),
    )
    .into_any_element()
}

/// What the send button can do now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SendState {
    /// Nothing written: pale, and it does nothing.
    Empty,
    /// Something to send: the accent, solid.
    Ready,
    /// A reply streaming: Stop, an ink ring round a square.
    Busy,
}

#[derive(Default)]
struct SendAnim {
    feel: super::motion::Feel,
    ready: super::motion::Tween,
}

/// The composer's send / stop button, `hit_lg` square, with smooth Ready bloom
/// and cushioned press feedback.
#[derive(IntoElement)]
pub struct SendButton {
    id: ElementId,
    state: SendState,
    on_click: OnClick,
}

impl RenderOnce for SendButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let size = t.size.hit_lg;
        let radius = t.radius.control;
        let anim_id = ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "send-anim".into());
        let anim = window.use_keyed_state(anim_id, cx, |_, _| SendAnim::default());
        let active = self.state != SendState::Empty;
        let (hover_k, press_k, ready_k) = anim.update(cx, |a, _| {
            let (hk, pk) = if active {
                a.feel.frame(&t, window)
            } else {
                a.feel.set_hover(false);
                a.feel.release();
                (0., 0.)
            };
            let rk = a.ready.value_with(
                self.state == SendState::Ready,
                t.size.window_in_ms,
                t.size.pop_in_ms,
                super::motion::ease_out,
                super::motion::ease_out,
                window,
            );
            (hk, pk, rk)
        });
        let ix = px(1.0 * press_k);
        let iy = px(0.8 * press_k);
        let sink = px(0.4 * press_k);
        let base = div()
            .id(self.id)
            .role(accesskit::Role::Button)
            .relative()
            .size(size)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(radius);

        let wire_events = |d: gpui::Stateful<gpui::Div>| {
            let (a_h, a_d, a_u, a_o, a_tap) = (
                anim.clone(),
                anim.clone(),
                anim.clone(),
                anim.clone(),
                anim.clone(),
            );
            let on_click = self.on_click;
            d.cursor_pointer()
                .on_hover(move |on, _, cx| {
                    a_h.update(cx, |s, cx| {
                        if s.feel.set_hover(*on) {
                            cx.notify();
                        }
                    });
                })
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    window.prevent_default();
                    a_d.update(cx, |s, cx| {
                        s.feel.press();
                        cx.notify();
                    });
                })
                .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                    a_u.update(cx, |s, cx| {
                        s.feel.release();
                        cx.notify();
                    });
                })
                .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                    a_o.update(cx, |s, cx| {
                        s.feel.release();
                        cx.notify();
                    });
                })
                .on_click(move |ev, window, cx| {
                    if matches!(ev, ClickEvent::Keyboard(_) | ClickEvent::Touch(_)) {
                        a_tap.update(cx, |s, cx| {
                            s.feel.tap();
                            cx.notify();
                        });
                    }
                    on_click(ev, window, cx);
                })
        };

        match self.state {
            // Stop: a soft disc with the ink square, never louder than the
            // work it would stop.
            SendState::Busy => {
                let ink = t.colors.text;
                let fill = Theme::blend(
                    Theme::blend(ink.opacity(0.08), ink.opacity(0.14), hover_k),
                    ink.opacity(0.18),
                    press_k,
                );
                let sq = px(10. * (1. - 0.08 * press_k));
                wire_events(
                    base.aria_label("Stop the reply")
                        .child(
                            div()
                                .absolute()
                                .top(iy + sink)
                                .bottom((iy - sink).max(px(0.)))
                                .left(ix)
                                .right(ix)
                                .rounded(radius)
                                .bg(fill),
                        )
                        .child(
                            div()
                                .relative()
                                .top(sink)
                                .size(sq)
                                .rounded(px(2.))
                                .bg(ink),
                        )
                        .tooltip(|window, cx| {
                            gpui::component::tooltip::Tooltip::new("Stop (Esc)").build(window, cx)
                        }),
                )
            }
            SendState::Ready | SendState::Empty => {
                let p = Variant::Accent.paint(&t);
                let accent_bg = Theme::blend(p.bg, p.hover_bg, hover_k.max(press_k * 0.7));
                let cur_bg = Theme::blend(t.colors.hover, accent_bg, ready_k);
                let cur_fg = Theme::blend(t.colors.text_subtle, p.fg, ready_k);
                let lift = ready_k * (1. - press_k);
                let s = (0.94 + 0.06 * ready_k) * (1. - 0.07 * press_k);
                let plate = div()
                    .absolute()
                    .top(iy + sink)
                    .bottom((iy - sink).max(px(0.)))
                    .left(ix)
                    .right(ix)
                    .rounded(radius)
                    .map(|d| {
                        if ready_k > 0.02 {
                            d.bg(t.button_face_at(cur_bg, lift))
                                .shadow(t.elevation_button_at(lift))
                        } else {
                            d.bg(cur_bg)
                        }
                    });
                let arrow = div().relative().top(sink).child(
                    icon("icons/arrow-up.svg", t.size.icon, cur_fg)
                        .with_transformation(gpui::Transformation::scale(gpui::size(s, s))),
                );
                if self.state == SendState::Ready {
                    wire_events(base.aria_label("Send").child(plate).child(arrow))
                } else {
                    base.aria_label("Send (write something first)")
                        .child(plate)
                        .child(arrow)
                }
            }
        }
    }
}

/// The composer's send / stop button, `hit_lg` square.
pub fn send_button(
    id: impl Into<ElementId>,
    state: SendState,
    _t: &Theme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> SendButton {
    SendButton {
        id: id.into(),
        state,
        on_click: Box::new(on_click),
    }
}

#[derive(Default)]
struct SwitchAnim {
    feel: super::motion::Feel,
    pos: Option<super::motion::Tween>,
}

/// A switch: a pill track (the toggle blue when on) and a round thumb that
/// slides across when it changes, stretching softly under a press.
#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    on: bool,
    label: SharedString,
    on_toggle: Option<OnToggle>,
}

impl Switch {
    pub fn new(id: impl Into<ElementId>, on: bool, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            on,
            label: label.into(),
            on_toggle: None,
        }
    }

    /// Called with the new state when the switch is flipped.
    pub fn on_toggle(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Box::new(f));
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let focus = focus_handle(&self.id, window, cx);
        let anim_id = ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "sw-anim".into());
        let anim = window.use_keyed_state(anim_id, cx, |_, _| SwitchAnim::default());
        let on = self.on;
        let (_, press_k, on_k) = anim.update(cx, |a, _| {
            let (hk, pk) = a.feel.frame(&t, window);
            let tw = a.pos.get_or_insert_with(|| {
                let mut tw = super::motion::Tween::default();
                // Seed at the resting state on first sight so a freshly drawn
                // switch never slides in from the off side.
                let _ = tw.step_at(
                    on,
                    1,
                    1,
                    super::motion::ease_release,
                    super::motion::ease_release,
                    std::time::Instant::now() - std::time::Duration::from_secs(10),
                );
                tw
            });
            let ok = tw.value_with(
                on,
                t.size.window_in_ms,
                t.size.window_in_ms,
                super::motion::ease_release,
                super::motion::ease_release,
                window,
            );
            (hk, pk, ok)
        });
        let (w, h, thumb) = (t.size.switch_w, t.size.switch_h, t.size.switch_thumb);
        let inset = (h - thumb) / 2.;
        let stretch = 3.0 * press_k;
        let thumb_w = thumb + px(stretch);
        let travel = (f32::from(w - thumb - inset * 2.) - stretch).max(0.);
        let track = Theme::blend(t.extra.border_strong, t.extra.toggle_on, on_k);
        let knob = div()
            .absolute()
            .top(inset)
            .left(inset + px(travel * on_k))
            .w(thumb_w)
            .h(thumb)
            .rounded_full()
            .bg(t.colors.primary_fg);
        let toggle = self.on_toggle;
        let (a_d, a_u, a_o, a_tap) = (anim.clone(), anim.clone(), anim.clone(), anim);
        div()
            .id(self.id)
            .role(accesskit::Role::Switch)
            .aria_label(self.label)
            .aria_toggled(if on {
                accesskit::Toggled::True
            } else {
                accesskit::Toggled::False
            })
            .track_focus(&focus)
            .tab_index(0)
            .relative()
            .flex_none()
            .w(w)
            .h(h)
            .rounded(t.radius.pill)
            .bg(track)
            .border_1()
            .border_color(track)
            .focus_visible({
                let edge = focus_edge(&t);
                move |s| s.shadow(focus_ring(edge))
            })
            .cursor_pointer()
            .child(knob)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.prevent_default();
                a_d.update(cx, |s, cx| {
                    s.feel.press();
                    cx.notify();
                });
            })
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                a_u.update(cx, |s, cx| {
                    s.feel.release();
                    cx.notify();
                });
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                a_o.update(cx, |s, cx| {
                    s.feel.release();
                    cx.notify();
                });
            })
            .when_some(toggle, |d, f| {
                d.on_click(move |ev, window, cx| {
                    if matches!(ev, ClickEvent::Keyboard(_) | ClickEvent::Touch(_)) {
                        a_tap.update(cx, |s, cx| {
                            s.feel.tap();
                            cx.notify();
                        });
                    }
                    f(!on, window, cx);
                })
            })
    }
}

/// A row of mutually exclusive choices on a recessed track; the chosen one
/// is raised onto the surface.
#[derive(IntoElement)]
pub struct Segmented {
    id: ElementId,
    label: SharedString,
    options: Vec<(SharedString, bool, OnClick)>,
}

impl Segmented {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            options: Vec::new(),
        }
    }

    pub fn option(
        mut self,
        label: impl Into<SharedString>,
        selected: bool,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.options
            .push((label.into(), selected, Box::new(on_click)));
        self
    }
}

#[derive(Default)]
struct SegTrack {
    origin_x: f32,
    slots: Vec<(f32, f32)>,
    target: Option<usize>,
    from: (f32, f32),
    last: (f32, f32),
    started: Option<std::time::Instant>,
}

impl SegTrack {
    fn frame(
        &mut self,
        active: usize,
        ms: u64,
        window: &mut Window,
    ) -> Option<(f32, f32)> {
        let &(gx, gw) = self.slots.get(active).filter(|&&(_, w)| w > 0.5)?;
        if super::motion::reduced_motion() {
            self.target = Some(active);
            self.from = (gx, gw);
            self.last = (gx, gw);
            self.started = None;
            return Some((gx, gw));
        }
        match self.target {
            None => {
                self.target = Some(active);
                self.from = (gx, gw);
                self.last = (gx, gw);
                self.started = None;
            }
            Some(prev) if prev != active => {
                self.from = self.last;
                self.target = Some(active);
                self.started = Some(std::time::Instant::now());
            }
            _ => {}
        }
        let Some(started) = self.started else {
            self.last = (gx, gw);
            return Some((gx, gw));
        };
        let dur = super::motion::played(ms).max(1) as f32 / 1000.;
        let raw = (started.elapsed().as_secs_f32() / dur).clamp(0., 1.);
        let k = super::motion::ease_release(raw);
        let cur = (
            self.from.0 + (gx - self.from.0) * k,
            self.from.1 + (gw - self.from.1) * k,
        );
        self.last = cur;
        if raw >= 1. {
            self.started = None;
            self.from = (gx, gw);
            self.last = (gx, gw);
            Some((gx, gw))
        } else {
            window.request_animation_frame();
            Some(cur)
        }
    }
}

impl RenderOnce for Segmented {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let active = self.options.iter().position(|(_, s, _)| *s).unwrap_or(0);
        let track_id = ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "seg-track".into());
        let track = window.use_keyed_state(track_id, cx, |_, _| SegTrack::default());
        let n = self.options.len();
        let pill = track.update(cx, |tr, _| {
            if tr.slots.len() != n {
                tr.slots.resize(n, (0., 0.));
            }
            tr.frame(active, t.size.window_in_ms, window)
        });
        let has_pill = pill.is_some();
        let track_measure = {
            let tr = track.clone();
            gpui::canvas(
                move |bounds, _, cx| {
                    tr.update(cx, |s, _| {
                        s.origin_x = f32::from(bounds.origin.x);
                    });
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_0()
        };

        let mut row = div()
            .id(self.id.clone())
            .role(accesskit::Role::RadioGroup)
            .aria_label(self.label)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .p(px(3.))
            .gap(px(2.))
            .rounded(t.radius.pill)
            .bg(t.extra.sunk)
            .border_1()
            .border_color(t.colors.border)
            .child(track_measure)
            .when_some(pill, |d, (px_left, px_w)| {
                d.child(
                    div()
                        .absolute()
                        .top(px(3.))
                        .bottom(px(3.))
                        .left(px(px_left))
                        .w(px(px_w))
                        .rounded(t.radius.segment)
                        .bg(t.colors.surface)
                        .border_1()
                        .border_color(t.colors.border)
                        .shadow(t.elevation_button()),
                )
            });

        for (i, (label, selected, on_click)) in self.options.into_iter().enumerate() {
            let id = ElementId::NamedChild(
                std::sync::Arc::new(self.id.clone()),
                SharedString::from(format!("seg-{i}")),
            );
            let focus = focus_handle(&id, window, cx);
            let feel_id = ElementId::NamedChild(std::sync::Arc::new(id.clone()), "feel".into());
            let feel = window.use_keyed_state(feel_id, cx, |_, _| super::motion::Feel::default());
            let (hover_k, press_k) = feel.update(cx, |f, _| f.frame(&t, window));
            let (muted, text) = (t.colors.text_muted, t.colors.text);
            let fg = if selected {
                text
            } else {
                Theme::blend(muted, text, hover_k.max(press_k))
            };
            let tr_slot = track.clone();
            let slot_measure = gpui::canvas(
                move |bounds, _, cx| {
                    tr_slot.update(cx, |s, _| {
                        let rel = f32::from(bounds.origin.x) - s.origin_x;
                        let w = f32::from(bounds.size.width);
                        if let Some(slot) = s.slots.get_mut(i) {
                            *slot = (rel, w);
                        }
                    });
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_0();
            let (f_h, f_d, f_u, f_o) = (feel.clone(), feel.clone(), feel.clone(), feel.clone());

            row = row.child(
                div()
                    .id(id)
                    .role(accesskit::Role::RadioButton)
                    .aria_label(label.clone())
                    .aria_toggled(if selected {
                        accesskit::Toggled::True
                    } else {
                        accesskit::Toggled::False
                    })
                    .track_focus(&focus)
                    .tab_index(0)
                    .relative()
                    .h(px(24.))
                    .px(t.space.snug)
                    .flex()
                    .items_center()
                    .rounded(t.radius.segment)
                    .border_1()
                    .border_color(t.colors.surface.opacity(0.))
                    .text_size(t.text.caption)
                    .text_color(fg)
                    .map(|d| {
                        if selected {
                            let d = d.font_weight(gpui::FontWeight::MEDIUM);
                            if !has_pill {
                                d.bg(t.colors.surface)
                                    .border_color(t.colors.border)
                                    .shadow(t.elevation_button())
                            } else {
                                d
                            }
                        } else {
                            d.cursor_pointer()
                                .on_hover(move |on, _, cx| {
                                    f_h.update(cx, |s, cx| {
                                        if s.set_hover(*on) {
                                            cx.notify();
                                        }
                                    });
                                })
                                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                    window.prevent_default();
                                    f_d.update(cx, |s, cx| {
                                        s.press();
                                        cx.notify();
                                    });
                                })
                                .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                                    f_u.update(cx, |s, cx| {
                                        s.release();
                                        cx.notify();
                                    });
                                })
                                .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                                    f_o.update(cx, |s, cx| {
                                        s.release();
                                        cx.notify();
                                    });
                                })
                        }
                    })
                    .when(selected, |d| {
                        d.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    })
                    .focus_visible({
                        let edge = focus_edge(&t);
                        move |s| s.shadow(focus_ring(edge))
                    })
                    .child(slot_measure)
                    .child(div().relative().top(px(0.35 * press_k)).child(label))
                    .when(!selected, |d| d.on_click(on_click)),
            );
        }
        row
    }
}

/// A selector's trigger as a plain row the caller fills (an icon, a label,
/// a chevron) and clicks: a compact ghost control, washed smoothly on hover,
/// cushioned on press, and raised onto the surface while its menu is open.
/// The composer's project, mode and model use it.
pub fn selector(t: &Theme, id: impl Into<ElementId>, open: bool) -> gpui::Stateful<gpui::Div> {
    let id: ElementId = id.into();
    let key = SharedString::from(format!("selector-{id:?}"));
    let hover = t.colors.hover;
    let (raised, edge) = (t.colors.surface, t.colors.border);
    let base = div()
        .id(id)
        .role(accesskit::Role::ComboBox)
        .flex()
        .flex_none()
        .items_center()
        .gap(t.space.tight)
        .h(t.size.button_sm)
        .px(t.space.sm)
        .rounded(t.radius.compact)
        // A clear edge at rest, so opening it doesn't shift the label.
        .border_1()
        .border_color(t.colors.border.opacity(0.))
        .cursor_pointer()
        .text_size(t.text.caption)
        .text_color(t.colors.text)
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default());
    if open {
        base.bg(raised).border_color(edge)
    } else {
        super::motion::soft_surface(base, key, hover, t.extra.press, t.radius.compact, t)
    }
}

/// The chevron a selector ends with: down, or up while its menu (which
/// opens above) is showing.
pub fn chevron(t: &Theme, open: bool) -> gpui::Svg {
    icon(
        if open {
            "icons/chevron-up.svg"
        } else {
            "icons/chevron-down.svg"
        },
        t.size.icon_xs,
        t.colors.text_muted,
    )
}

/// A keyboard-accessible clickable / expandable row usable from pure `AnyElement`
/// builders (which don't receive `&mut Window`): obtains a keyed `FocusHandle`
/// in `RenderOnce::render`, exposes `Role::Button`, `aria_label`, optional
/// `aria_toggled`, `tab_index(0)`, a `focus_visible` border ring, cushioned
/// mouse click, and Enter/Space keyboard activation.
#[derive(IntoElement)]
pub struct KeyRow {
    id: ElementId,
    aria_label: SharedString,
    expanded: Option<bool>,
    radius: Option<gpui::Pixels>,
    full_w: bool,
    focus_now: bool,
    on_activate: Option<std::rc::Rc<dyn Fn(&mut Window, &mut App) + 'static>>,
    inner: AnyElement,
}

impl KeyRow {
    pub fn new(
        id: impl Into<ElementId>,
        aria_label: impl Into<SharedString>,
        inner: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            aria_label: aria_label.into(),
            expanded: None,
            radius: None,
            full_w: false,
            focus_now: false,
            on_activate: None,
            inner: inner.into_any_element(),
        }
    }

    pub fn expanded(mut self, open: bool) -> Self {
        self.expanded = Some(open);
        self
    }

    pub fn radius(mut self, r: gpui::Pixels) -> Self {
        self.radius = Some(r);
        self
    }

    pub fn w_full(mut self) -> Self {
        self.full_w = true;
        self
    }

    /// Take the keyboard focus on this render (a list that just opened).
    pub fn focus_now(mut self, now: bool) -> Self {
        self.focus_now = now;
        self
    }

    pub fn on_activate(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_activate = Some(std::rc::Rc::new(f));
        self
    }
}

impl RenderOnce for KeyRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.theme().clone();
        let radius = self.radius.unwrap_or(t.radius.compact);
        let base = div()
            .id(self.id.clone())
            .when(self.full_w, |d| d.w_full().min_w_0())
            .when(!self.full_w, |d| d.flex().flex_none())
            .rounded(radius);
        let Some(on_activate) = self.on_activate else {
            return base.child(self.inner).into_any_element();
        };
        let focus = focus_handle(&self.id, window, cx);
        if self.focus_now {
            window.focus(&focus, cx);
        }
        let feel_id = ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "feel".into());
        let feel = window.use_keyed_state(feel_id, cx, |_, _| super::motion::Feel::default());
        let (_, press_k) = feel.update(cx, |f, _| f.frame(&t, window));
        let on_click = on_activate.clone();
        let on_key = on_activate;
        let state_word = match self.expanded {
            Some(true) => "expanded",
            Some(false) => "collapsed",
            None => "",
        };
        let label: SharedString = if state_word.is_empty()
            || self.aria_label.contains("expanded")
            || self.aria_label.contains("collapsed")
        {
            self.aria_label
        } else {
            format!("{}, {state_word}", self.aria_label).into()
        };
        let (f_d, f_u, f_o, f_k) = (feel.clone(), feel.clone(), feel.clone(), feel);
        base.role(accesskit::Role::Button)
            .aria_label(label)
            .when_some(self.expanded, |d, open| {
                d.aria_toggled(if open {
                    accesskit::Toggled::True
                } else {
                    accesskit::Toggled::False
                })
            })
            .track_focus(&focus)
            .tab_index(0)
            .relative()
            .border_1()
            .border_color(t.colors.surface.opacity(0.))
            .focus_visible({
                let edge = focus_edge(&t);
                move |s| s.border_color(edge)
            })
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                f_d.update(cx, |s, cx| {
                    s.press();
                    cx.notify();
                });
            })
            .on_mouse_up(MouseButton::Left, move |_, _, cx| {
                f_u.update(cx, |s, cx| {
                    s.release();
                    cx.notify();
                });
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                f_o.update(cx, |s, cx| {
                    s.release();
                    cx.notify();
                });
            })
            .child(
                div()
                    .relative()
                    .top(px(0.35 * press_k))
                    .when(self.full_w, |d| d.w_full().min_w_0())
                    .child(self.inner),
            )
            .on_click(move |_, window, cx| on_click(window, cx))
            .on_key_down(move |ev, window, cx| {
                if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                    f_k.update(cx, |s, cx| {
                        s.tap();
                        cx.notify();
                    });
                    on_key(window, cx);
                    cx.stop_propagation();
                }
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette_check::contrast;

    /// Every variant's label reads on its own fill, at rest and hovered, in
    /// light and dark: AA for text.
    #[test]
    fn every_variant_reads_on_its_fill() {
        for t in crate::theme::Look::ALL
            .into_iter()
            .flat_map(|l| [Theme::of(l, false), Theme::of(l, true)])
        {
            for v in [
                Variant::Primary,
                Variant::Secondary,
                Variant::Ghost,
                Variant::Outlined,
                Variant::Danger,
            ] {
                let p = v.paint(&t);
                for bg in [p.bg, p.hover_bg] {
                    // A clear fill shows the surface it sits on.
                    let ground = if bg.a < 0.01 {
                        t.colors.surface
                    } else {
                        over(bg, t.colors.surface)
                    };
                    let c = contrast(p.fg, ground);
                    assert!(
                        c >= 4.5,
                        "{v:?} ({}): {c:.2}:1",
                        if t.is_dark { "dark" } else { "light" }
                    );
                }
            }
            // The send arrow is an icon on the accent: a UI part, 3:1.
            let a = Variant::Accent.paint(&t);
            assert!(contrast(a.fg, a.bg) >= 3.0);
            // A switch that is on stands off the card it sits on.
            assert!(contrast(t.extra.toggle_on, t.colors.surface) >= 3.0);
        }
    }

    /// Signal's shapes (mocks/futuristic/signal-theme.css): what you press
    /// is a rounded rectangle (8, as a row), what holds content is rounder
    /// (cards and fields 12, the composer 16; each a step above the one
    /// nested in it), and only badges are pills. Every theme keeps the
    /// order: what you press is at least as round as a row, and the
    /// composer at least as round as a card.
    #[test]
    fn rounded_to_press_rounder_cards_to_hold() {
        for dark in [false, true] {
            let r = Theme::of(crate::theme::Look::Calm, dark).radius;
            let z = Theme::of(crate::theme::Look::Calm, dark).size;
            for v in [r.compact, r.control, r.segment] {
                assert_eq!(f32::from(v), 8., "a control's corner");
            }
            assert!(f32::from(r.pill) >= 999., "badges stay pills");
            for (v, px) in [
                (r.button, 8.),
                (r.card, 12.),
                (r.field, 12.),
                (z.composer_radius, 16.),
            ] {
                assert_eq!(f32::from(v), px);
            }
        }
        for t in crate::theme::Look::ALL
            .into_iter()
            .flat_map(|l| [Theme::of(l, false), Theme::of(l, true)])
        {
            let (r, name) = (t.radius, t.look.name());
            assert!(r.compact >= r.button && r.control >= r.button, "{name}");
            assert!(t.size.composer_radius >= r.card, "{name}");
            assert!(f32::from(r.pill) >= 999., "{name}");
        }
    }
}
