//! KodAct's small 3D pictures: soft, lit shapes in the app's greys with one
//! touch of burgundy, rendered ahead of time as transparent pictures (a
//! dark and a light one each, at twice the size they are drawn) and
//! bundled with the app (`assets/images/art/`).
//!
//! - Documents, Projects, Design: the picture on each page's empty state
//!   (a stack of sheets, an open folder, a cube, a sphere and a cylinder).
//! - Plan, Agents, Files, Browser: the picture on each side panel tab's
//!   empty state (a clipboard with a task list, a burgundy hub with three
//!   agents, a file tree, a browser window).
//! - Sphere: the burgundy dot, as a glossy ball: the opening's dot and the
//!   welcome's dot after your name, so the hand-over shows no change.
//!
//! The empty pictures are rendered at three times the size they are drawn,
//! and each is drawn from a copy cut down to the window's own pixels
//! (`fitted`), because the GPU only blends the four nearest pixels when it
//! shrinks a picture: from a 2x picture on a 1.25x or 1.5x screen that skips
//! pixels and leaves jagged edges.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use gpui::{div, img, prelude::*, px, relative, AnyElement, Div, FontWeight, Img, RenderImage};

use crate::theme::Theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Art {
    Documents,
    Projects,
    Design,
    Plan,
    Agents,
    Files,
    Browser,
    Sphere,
}

impl Art {
    /// The pictures drawn on an empty page or tab, at `empty_art`.
    #[cfg(test)]
    pub const EMPTY: [Art; 7] =
        [Art::Documents, Art::Projects, Art::Design, Art::Plan, Art::Agents, Art::Files, Art::Browser];
}

impl Art {
    /// Its bundled picture for this mode (`assets.rs` serves `images/`).
    pub fn asset(self, dark: bool) -> &'static str {
        match (self, dark) {
            (Art::Documents, true) => "images/art/docs-dark.png",
            (Art::Documents, false) => "images/art/docs-light.png",
            (Art::Projects, true) => "images/art/projects-dark.png",
            (Art::Projects, false) => "images/art/projects-light.png",
            (Art::Design, true) => "images/art/design-dark.png",
            (Art::Design, false) => "images/art/design-light.png",
            (Art::Plan, true) => "images/art/plan-dark.png",
            (Art::Plan, false) => "images/art/plan-light.png",
            (Art::Agents, true) => "images/art/agents-dark.png",
            (Art::Agents, false) => "images/art/agents-light.png",
            (Art::Files, true) => "images/art/files-dark.png",
            (Art::Files, false) => "images/art/files-light.png",
            (Art::Browser, true) => "images/art/browser-dark.png",
            (Art::Browser, false) => "images/art/browser-light.png",
            (Art::Sphere, true) => "images/art/sphere-dark.png",
            (Art::Sphere, false) => "images/art/sphere-light.png",
        }
    }

    /// The picture, unsized: the caller gives it its size.
    pub fn image(self, t: &Theme) -> Img {
        img(self.asset(t.is_dark))
    }
}

#[cfg(test)]
/// How many times bigger than drawn the empty pictures are rendered.
pub const MASTER_SCALE: u32 = 3;

/// An empty page's or tab's picture: `empty_art` wide, 10:7, never a hit
/// target, drawn from a copy at the window's own pixels.
pub fn empty_picture(t: &Theme, art: Art) -> Img {
    let w = f32::from(t.size.empty_art);
    let h = (w * 0.7).round();
    let dark = t.is_dark;
    img(move |window: &mut gpui::Window, _: &mut gpui::App| {
        let s = window.scale_factor();
        let size = ((w * s).round().max(1.) as u32, (h * s).round().max(1.) as u32);
        fitted(art, dark, size).map(Ok)
    })
    .flex_none()
    .w(px(w))
    .h(px(h))
}

/// The picture cut down (or, past 3x, grown) to `size` device pixels, made
/// once for each size and kept.
/// How much higher than the middle an empty tab's picture and words sit:
/// the extra room left under them. The eye settles a little above a
/// panel's true middle, so dead centre reads as low.
pub fn lift(t: &Theme) -> gpui::Pixels {
    t.space.xxl * 3.
}

/// An empty tab: its picture, a title, a line or two and an optional
/// button, centred across the panel and a little above its middle.
pub fn empty_state(
    t: &Theme,
    art: Art,
    title: impl Into<gpui::SharedString>,
    body: impl Into<gpui::SharedString>,
    action: Option<AnyElement>,
) -> Div {
    div()
        .flex_1()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(t.space.sm)
        .px(t.space.xxl)
        .pt(t.space.xxl)
        .pb(lift(t))
        .text_center()
        .child(div().pb(t.space.xs).child(empty_picture(t, art)))
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.colors.text_strong)
                .child(title.into()),
        )
        .child(
            div()
                .max_w(px(320.))
                .text_size(t.text.body_sm)
                .line_height(relative(1.5))
                .text_color(t.colors.text_muted)
                .child(body.into()),
        )
        .children(action.map(|a| div().pt(t.space.sm).child(a)))
}

fn fitted(art: Art, dark: bool, size: (u32, u32)) -> Option<Arc<RenderImage>> {
    static MADE: OnceLock<Mutex<HashMap<(Art, bool, u32, u32), Arc<RenderImage>>>> = OnceLock::new();
    let made = MADE.get_or_init(Default::default);
    let key = (art, dark, size.0, size.1);
    if let Some(done) = made.lock().ok()?.get(&key) {
        return Some(done.clone());
    }
    use gpui::AssetSource as _;
    let bytes = crate::assets::Assets.load(art.asset(dark)).ok()??;
    let master = image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).ok()?.into_rgba8();
    let mut bgra = resize(&master, size);
    for px in bgra.pixels_mut() {
        px.0.swap(0, 2);
    }
    let done = Arc::new(RenderImage::new(vec![image::Frame::new(bgra)]));
    made.lock().ok()?.insert(key, done.clone());
    Some(done)
}

/// A sharp resize of a picture with see-through edges: Lanczos on the
/// colours weighted by their cover, so the edges keep their colour and
/// don't pick up the black of the empty pixels around them.
fn resize(rgba: &image::RgbaImage, (w, h): (u32, u32)) -> image::RgbaImage {
    if rgba.dimensions() == (w, h) {
        return rgba.clone();
    }
    let mut pre = image::Rgba32FImage::new(rgba.width(), rgba.height());
    for (d, s) in pre.pixels_mut().zip(rgba.pixels()) {
        let a = f32::from(s.0[3]) / 255.;
        let c = |i: usize| f32::from(s.0[i]) / 255. * a;
        *d = image::Rgba([c(0), c(1), c(2), a]);
    }
    let small = image::imageops::resize(&pre, w, h, image::imageops::FilterType::Lanczos3);
    let mut out = image::RgbaImage::new(w, h);
    for (d, s) in out.pixels_mut().zip(small.pixels()) {
        let a = s.0[3].clamp(0., 1.);
        let un = |v: f32| if a > 1e-4 { (v / a).clamp(0., 1.) } else { 0. };
        let b = |v: f32| (v * 255. + 0.5) as u8;
        *d = image::Rgba([b(un(s.0[0])), b(un(s.0[1])), b(un(s.0[2])), b(a)]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every picture, in both modes, is bundled and is a real picture.
    #[test]
    fn every_picture_is_bundled_in_both_modes() {
        use gpui::AssetSource as _;
        for art in Art::EMPTY.into_iter().chain([Art::Sphere]) {
            for dark in [true, false] {
                let path = art.asset(dark);
                let bytes = crate::assets::Assets.load(path).unwrap().unwrap_or_else(|| panic!("{path} is not bundled"));
                assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "{path} is not a PNG");
            }
        }
    }

    /// No two pictures share a file, so each page and tab gets its own.
    #[test]
    fn each_picture_has_its_own_file() {
        let mut seen = std::collections::HashSet::new();
        for art in Art::EMPTY.into_iter().chain([Art::Sphere]) {
            for dark in [true, false] {
                assert!(seen.insert(art.asset(dark)), "{} is used twice", art.asset(dark));
            }
        }
    }

    /// The empty pages' pictures keep 10:7 at three times the size they're
    /// drawn.
    #[test]
    fn empty_pictures_are_rendered_at_three_times_their_size() {
        use gpui::AssetSource as _;
        let t = Theme::of(crate::theme::Look::Calm, true);
        let w = f32::from(t.size.empty_art) as u32;
        for art in Art::EMPTY {
            for dark in [true, false] {
                let bytes = crate::assets::Assets.load(art.asset(dark)).unwrap().unwrap();
                let (pw, ph) = (
                    u32::from_be_bytes(bytes[16..20].try_into().unwrap()),
                    u32::from_be_bytes(bytes[20..24].try_into().unwrap()),
                );
                let k = MASTER_SCALE;
                assert_eq!((pw, ph), (w * k, (w as f32 * 0.7).round() as u32 * k), "{}", art.asset(dark));
            }
        }
    }

    /// Fitting a picture to a screen gives exactly its pixels, and keeps
    /// the colour at its soft edges: no dark rim from the empty pixels.
    #[test]
    fn fitting_keeps_size_and_edge_colour() {
        let mut m = image::RgbaImage::new(30, 21);
        for (x, _, p) in m.enumerate_pixels_mut() {
            *p = if x < 15 { image::Rgba([240, 240, 240, 255]) } else { image::Rgba([0, 0, 0, 0]) };
        }
        let out = resize(&m, (13, 9));
        assert_eq!(out.dimensions(), (13, 9));
        for p in out.pixels().filter(|p| p.0[3] > 8) {
            assert!(p.0[0] > 200, "edge went dark: {:?}", p.0);
        }
    }

    /// Each window scale gets its own copy, made once.
    #[test]
    fn a_fitted_copy_is_made_once_per_size() {
        let a = fitted(Art::Plan, true, (200, 140)).unwrap();
        let b = fitted(Art::Plan, true, (200, 140)).unwrap();
        let c = fitted(Art::Plan, true, (240, 168)).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        assert!(!Arc::ptr_eq(&a, &c));
    }
}
