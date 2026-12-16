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

use gpui::{img, prelude::*, px, Img};

use crate::theme::Theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

/// An empty page's or tab's picture: `empty_art` wide, 10:7, never a hit
/// target.
pub fn empty_picture(t: &Theme, art: Art) -> Img {
    let w = f32::from(t.size.empty_art);
    art.image(t).flex_none().w(px(w)).h(px((w * 0.7).round()))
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

    /// The empty pages' pictures keep 10:7 at twice the size they're drawn.
    #[test]
    fn empty_pictures_are_drawn_at_half_their_pixels() {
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
                assert_eq!((pw, ph), (w * 2, (w as f32 * 0.7).round() as u32 * 2), "{}", art.asset(dark));
            }
        }
    }
}
