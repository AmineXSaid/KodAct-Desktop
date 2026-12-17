//! The cue that a scroll box holds more than it shows. A box that runs past
//! its edge fades out there, into its own ground, so the cut-off row reads as
//! "there's more"; a thin thumb stays on at its right edge while anything is
//! out of view, and shows how much. A box that fits shows neither.
//!
//! Every scroll box in the app takes it the same way: build the box as
//! before (an id, its rows), then end the chain with
//! `.cued(Ground::..., &t)`, which also makes it scroll. It must come
//! last: the cue is the box's final child, so it paints over the rows.
//! `.cued_with(.., handle)` is for a box whose view keeps its own
//! `ScrollHandle` (to scroll a row into view).
//!
//! The fades are painted in the same frame the box is laid out, from the
//! box's own scroll position, so they never lag a scroll by a frame; their
//! strength follows how far is left to go, so they ease out at either end.

use std::sync::Arc;

use gpui::component::scroll::{Scrollbar, ScrollbarMode};
use gpui::{
    canvas, div, fill, linear_color_stop, linear_gradient, point, prelude::*, px, size, Bounds,
    Corners, Div, ElementId, Hsla, Pixels, ScrollHandle, Stateful,
};

use crate::theme::Theme;

/// What a scroll box is drawn on, and so what its edges fade into, with its
/// corners and border so the fades stay inside its outline.
#[derive(Clone, Copy)]
pub struct Ground {
    pub color: Hsla,
    pub radius: Pixels,
    pub border: Pixels,
}

impl Ground {
    /// A box flush in the surface around it: no corners, no border.
    pub fn flat(color: Hsla) -> Self {
        Self { color, radius: px(0.), border: px(0.) }
    }

    /// A popover, menu or dialog (`theme::popover`): the surface colour, card
    /// corners, a hairline border.
    pub fn popover(t: &Theme) -> Self {
        Self {
            color: t.colors.surface,
            radius: t.radius.card,
            border: t.size.hairline,
        }
    }

    /// Any other rounded box with a hairline border.
    pub fn card(color: Hsla, radius: Pixels, t: &Theme) -> Self {
        Self { color, radius, border: t.size.hairline }
    }
}

/// Give a scroll box the cue. See the module's notes.
pub trait Cue: Sized {
    /// The cue, on a box whose view keeps no handle of its own: one is kept
    /// for it across frames, under its id.
    fn cued(self, ground: Ground, t: &Theme) -> Self;
    /// The cue, on a box whose view keeps `handle`.
    fn cued_with(self, ground: Ground, t: &Theme, handle: &ScrollHandle) -> Self;
}

impl Cue for Stateful<Div> {
    fn cued(mut self, ground: Ground, t: &Theme) -> Self {
        let id = self.interactivity().element_id.clone();
        let handle = keyed_handle(id);
        self.cued_with(ground, t, &handle)
    }

    fn cued_with(mut self, ground: Ground, t: &Theme, handle: &ScrollHandle) -> Self {
        let id = self.interactivity().element_id.clone();
        self.overflow_y_scroll()
            .track_scroll(handle)
            .child(layer(handle, ground, t, id))
    }
}

/// How much of a fade to show when `left` is still out of view past an
/// edge: none at the end, full once a fade's height or more is left.
pub fn strength(left: Pixels, fade: Pixels) -> f32 {
    if fade <= px(0.) {
        return 0.;
    }
    (f32::from(left) / f32::from(fade)).clamp(0., 1.)
}

/// The two fades' strengths (top, bottom) for a box scrolled to `offset`
/// (GPUI's: zero at the top, negative going down) with `max` to go in all.
pub fn edges(offset: Pixels, max: Pixels, fade: Pixels) -> (f32, f32) {
    if max <= px(0.5) {
        return (0., 0.);
    }
    let above = (-offset).max(px(0.));
    let below = (max + offset).max(px(0.));
    (strength(above, fade), strength(below, fade))
}

fn named(id: Option<ElementId>, name: &'static str) -> ElementId {
    match id {
        Some(id) => ElementId::NamedChild(Arc::new(id), name.into()),
        None => ElementId::Name(name.into()),
    }
}

/// The box's handle when its view keeps none, kept under the box's id so its
/// scroll position carries over from one frame to the next. Kept here, not
/// in the window's element state, so a box drawn by a plain function (with
/// no window to hand) takes the cue the same way; GPUI draws on one thread.
/// Two boxes on screen at once must not share an id, as GPUI asks anyway.
fn keyed_handle(id: Option<ElementId>) -> ScrollHandle {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::time::{Duration, Instant};
    thread_local! {
        static KEPT: RefCell<HashMap<ElementId, (ScrollHandle, Instant)>> = RefCell::new(HashMap::new());
    }
    let key = named(id, "scroll-cue");
    KEPT.with(|kept| {
        let mut kept = kept.borrow_mut();
        let now = Instant::now();
        // Boxes not drawn for a while (a closed menu, a page left) let go
        // of their place, so the store stays small.
        if kept.len() > 256 {
            kept.retain(|_, (_, seen)| now.duration_since(*seen) < Duration::from_secs(600));
        }
        let entry = kept.entry(key).or_insert_with(|| (ScrollHandle::new(), now));
        entry.1 = now;
        entry.0.clone()
    })
}

/// The thumb: thin, quiet, always on while there is more to see (the app's
/// default thumb shows only while scrolling, so at rest it told nothing).
fn thumb(handle: &ScrollHandle, id: ElementId, t: &Theme) -> Scrollbar {
    let (w, rest, hover) = (
        t.size.scroll_thumb,
        t.colors.text_subtle.opacity(0.45),
        t.colors.text_muted.opacity(0.85),
    );
    let wide = w + px(2.);
    let inset = px(3.);
    // Its viewport is the box's, read from the handle, so it stays put while
    // the rows it sits among scroll.
    Scrollbar::vertical(handle)
        .id(id)
        .mode(ScrollbarMode::Always)
        .styles(move |s| {
            s.track(|st| st.bg(gpui::transparent_black()))
                .track_hover(|st| st.bg(gpui::transparent_black()))
                .track_active(|st| st.bg(gpui::transparent_black()))
                .thumb(move |st| st.bg(rest).width(w).inset(inset).radius(w / 2.))
                .thumb_hover(move |st| st.bg(hover).width(wide).inset(inset).radius(wide / 2.))
                .thumb_active(move |st| st.bg(hover).width(wide).inset(inset).radius(wide / 2.))
        })
}

/// The cue's layer: the fades and the thumb, as the box's last child. It
/// takes no room (absolute, no size), so it never adds to what scrolls; both
/// parts place themselves by the box's own bounds.
fn layer(handle: &ScrollHandle, ground: Ground, t: &Theme, id: Option<ElementId>) -> Div {
    let fade = t.size.scroll_fade;
    let h = handle.clone();
    let fades = canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            let b = h.bounds();
            let (top, bottom) = edges(h.offset().y, h.max_offset().y, fade);
            let inset = ground.border;
            let w = b.size.width - inset * 2.;
            let tall = fade.min(b.size.height / 3.);
            if w <= px(0.) || tall <= px(0.) || (top <= 0. && bottom <= 0.) {
                return;
            }
            let r = (ground.radius - inset).max(px(0.));
            let c = ground.color;
            if top > 0. {
                let area = Bounds::new(point(b.origin.x + inset, b.origin.y + inset), size(w, tall));
                window.paint_quad(
                    fill(
                        area,
                        linear_gradient(
                            180.,
                            linear_color_stop(c.opacity(top), 0.),
                            linear_color_stop(c.opacity(0.), 1.),
                        ),
                    )
                    .corner_radii(Corners { top_left: r, top_right: r, ..Default::default() }),
                );
            }
            if bottom > 0. {
                let area = Bounds::new(
                    point(b.origin.x + inset, b.origin.y + b.size.height - inset - tall),
                    size(w, tall),
                );
                window.paint_quad(
                    fill(
                        area,
                        linear_gradient(
                            180.,
                            linear_color_stop(c.opacity(0.), 0.),
                            linear_color_stop(c.opacity(bottom), 1.),
                        ),
                    )
                    .corner_radii(Corners { bottom_left: r, bottom_right: r, ..Default::default() }),
                );
            }
        },
    )
    .size_0();
    // Out of the flow and at its static place, where the rows start: pinned
    // to the box's corner instead, it would sit above the box's padding and
    // add that padding to what the box holds, so a box that fits would
    // scroll by it.
    div()
        .absolute()
        .size_0()
        .child(fades)
        .child(thumb(handle, named(id, "scroll-thumb"), t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_that_fits_shows_no_cue() {
        assert_eq!(edges(px(0.), px(0.), px(28.)), (0., 0.));
    }

    #[test]
    fn at_the_top_only_the_foot_fades() {
        assert_eq!(edges(px(0.), px(200.), px(28.)), (0., 1.));
    }

    #[test]
    fn at_the_end_only_the_head_fades() {
        assert_eq!(edges(px(-200.), px(200.), px(28.)), (1., 0.));
    }

    #[test]
    fn in_the_middle_both_fade() {
        assert_eq!(edges(px(-100.), px(200.), px(28.)), (1., 1.));
    }

    #[test]
    fn the_fade_eases_out_near_an_end() {
        let (_, bottom) = edges(px(-186.), px(200.), px(28.));
        assert!((bottom - 0.5).abs() < 1e-4);
    }
}
