//! Design tokens for GPUI in the "calmly smooth" system (after the Anchor
//! style reference), in KodAct's colours: warm paper surfaces stacked like
//! paper on paper (ink at night), one ink, burgundy for the decisive
//! action (links and switches are ink), Anthropic Sans
//! throughout, rounded cards against pill buttons, and shadows thin as grain.
//! Pure UI: colors, type, spacing, radius, elevation, motion + a few styled primitives.
//! Written against GPUI's current API; field/method names may need small tweaks per GPUI version.

use gpui::{
    div, hsla, point, prelude::*, px, rgb, App, BoxShadow, Div, FontWeight, Global, Hsla, Pixels,
    SharedString,
};

// ---------- Tokens ----------

#[derive(Clone, Copy)]
pub struct Colors {
    pub canvas: Hsla,  // page / window background (warm paper)
    pub surface: Hsla, // cards, panels, popovers
    #[allow(dead_code)] // in the palette; the sidebar now uses `ExtraColors::pane`
    pub sidebar: Hsla, // app-specific: sidebar sits between canvas and surface
    pub text: Hsla,    // ink 95%
    pub text_strong: Hsla, // ink 100% (headings)
    pub text_body: Hsla, // graphite: body text
    pub text_muted: Hsla, // ink 60%
    pub text_subtle: Hsla, // placeholders and meta lines: AA on every ground
    pub border: Hsla,  // hairline, ink 8%
    pub hover: Hsla,   // row / ghost hover wash
    pub primary: Hsla, // the single filled-action color
    pub primary_hover: Hsla,
    pub primary_fg: Hsla,
    pub primary_tint: Hsla, // ghost CTA bg, selection wash
    pub marigold: Hsla,
    pub coral: Hsla,
    pub sky: Hsla,
    #[allow(dead_code)] // in the palette; nothing uses it right now
    pub midnight: Hsla,
    /// The hero highlight pill behind one word of a headline (peach).
    #[allow(dead_code)] // in the palette; the greeting no longer marks a word
    pub peach: Hsla,
}

#[derive(Clone, Copy)]
pub struct TypeScale {
    pub caption: Pixels,    // 12: whole pixels render crisp
    pub body_sm: Pixels,    // 13 – default UI text in a desktop app
    pub body: Pixels,       // 14 – the composer's text
    pub subheading: Pixels, // 18
    pub heading_sm: Pixels, // 20
}

#[derive(Clone, Copy)]
pub struct Space {
    pub xs: Pixels,    // 4
    pub tight: Pixels, // 6: an icon and its label
    pub sm: Pixels,    // 8
    pub snug: Pixels,  // 10: inside compact controls
    pub md: Pixels,    // 12
    pub lg: Pixels,    // 16
    pub loose: Pixels, // 20
    pub xl: Pixels,    // 24
    pub xxl: Pixels,   // 32
    pub xxxl: Pixels,  // 40: around the home screen's heading
}

#[derive(Clone, Copy)]
pub struct Radius {
    pub line: Pixels,    // 1: a line's ends, rounded just slightly
    pub small: Pixels,   // 4: key caps, tiny marks
    pub segment: Pixels, // pill: the selected segment inside a segmented control
    pub compact: Pixels, // pill: compact buttons and chips
    pub button: Pixels,  // 4: rows and the squarer buttons
    pub control: Pixels, // pill: outlined icon buttons, the send button
    pub card: Pixels,    // 4: cards, tool rows, menus
    pub field: Pixels,   // 4: large input surfaces
    pub pill: Pixels,    // 9999: buttons, badges, avatars
}

/// KodAct's look: Calmly smooth, its surfaces and one colour light and
/// dark (`tint`), and its form: corners, density, depth (`form`). One look
/// for now; every face is Anthropic Sans (`fonts.rs`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Look {
    /// Warm paper and ink, burgundy for the action.
    #[default]
    Calm,
}

impl Look {
    #[cfg(test)]
    pub const ALL: [Look; 1] = [Look::Calm];

    /// How it is saved (`window.json`).
    pub fn id(self) -> &'static str {
        "calm"
    }

    /// A saved theme: whatever was saved, it is Calmly smooth now.
    pub fn from_id(_id: &str) -> Option<Look> {
        Some(Look::Calm)
    }

    #[cfg(test)]
    pub fn name(self) -> &'static str {
        "Calmly smooth"
    }

    /// Everything but colour: corners, density, depth.
    fn form(self) -> Form {
        Form {
            display_weight: FontWeight::SEMIBOLD,
            // (button, card, field, composer, pressed): Signal's controls are
            // rounded rectangles (8), cards/fields/composer 12.
            corners: (8., 12., 12., 12., 8.),
            row: 30.,
            titlebar: 40.,
            // A reply as the mock sets it: 15 on 23 (`.p`).
            chat: (15., 23.),
            heading: (32., 36.),
            motion_ms: 200,
        }
    }

    /// Its surfaces and colour in one mode.
    fn tint(self, dark: bool) -> Tint {
        let t = |canvas,
                 stage,
                 card,
                 sunk,
                 accent,
                 accent_fg,
                 accent_soft,
                 link,
                 link_hover,
                 mark_top| Tint {
            chrome: canvas,
            panel: canvas,
            canvas,
            stage,
            card,
            sunk,
            accent,
            accent_fg,
            accent_soft,
            link,
            link_hover,
            mark_top,
        };
        // KodAct burgundy: neutral greys and one accent.
        // Burgundy (`#7a1f3d` on paper; garnet `#c44673` on ink) is reserved strictly
        // for the brand mark and the single primary action. Links, focus,
        // selection and active switches are ink (`#18181b` / `#f5f5f5`).
        if dark {
            t(
                // T3 Code desktop dark: true black (#000000) canvas/sidebar/chrome/panel,
                // #111111 cards/surfaces, with KodAct burgundy accent and #f5f5f5 ink.
                0x000000, 0x000000, 0x111111, 0x000000, 0xc44673, 0xf5f5f5, 0x3a1a24, 0xf5f5f5,
                0xffffff, 0xc44673,
            )
            .with_chrome(0x000000)
            .with_panel(0x000000)
        } else {
            t(
                // T3 Code desktop light: #fafafa sidebar, #fcfcfc canvas/chrome/panel,
                // #ffffff cards/surfaces, with KodAct burgundy accent.
                0xfafafa, 0xfcfcfc, 0xffffff, 0xf4f4f5, 0x7a1f3d, 0xffffff, 0xf3dde3, 0x1a1816,
                0x4a4541, 0x7a1f3d,
            )
            .with_chrome(0xfcfcfc)
            .with_panel(0xfcfcfc)
        }
    }
}

/// The look's form.
#[derive(Clone, Copy)]
struct Form {
    display_weight: FontWeight,
    corners: (f32, f32, f32, f32, f32),
    row: f32,
    titlebar: f32,
    /// Chat text and its line, in pixels.
    chat: (f32, f32),
    /// The greeting and the home screen's heading.
    heading: (f32, f32),
    motion_ms: u64,
}

impl Tint {
    /// The title bar's own ground, where it is not the sidebar's.
    fn with_chrome(mut self, chrome: u32) -> Self {
        self.chrome = chrome;
        self
    }

    /// The side panel's own ground, where it is not the sidebar's.
    fn with_panel(mut self, panel: u32) -> Self {
        self.panel = panel;
        self
    }
}

/// One mode of a theme, as hex: the canvas (title bar and sidebar), the
/// session, cards, a recessed well; the accent fill, its label, its pale
/// form; links and their hover; the mark's top.
#[derive(Clone, Copy)]
struct Tint {
    /// The title bar; the sidebar is `canvas`.
    chrome: u32,
    /// The side panel.
    panel: u32,
    canvas: u32,
    stage: u32,
    card: u32,
    sunk: u32,
    accent: u32,
    accent_fg: u32,
    accent_soft: u32,
    link: u32,
    link_hover: u32,
    mark_top: u32,
}

#[derive(Clone)]
pub struct Theme {
    pub is_dark: bool,
    /// Which theme this is (Settings > Theme).
    pub look: Look,
    pub colors: Colors,
    pub text: TypeScale,
    pub space: Space,
    pub radius: Radius,
    pub font_sans: SharedString, // Inter: every word the app sets (`fonts.rs`)
    pub motion_ms: u64,          // 200ms ease for hovers/transitions
    // KodAct additions (see the section at the end of the tokens).
    pub font_mono: SharedString, // JetBrains Mono: code, paths, commands, counts, keys
    pub font_code_inline: SharedString, // a name in prose: JetBrains Mono
    pub font_display: SharedString, // large lines (the greeting, headings): Inter
    pub display_weight: FontWeight, // 600: headings are set in the heavier of the two cuts
    pub font_reading: SharedString, // a reply's prose: the interface face
    pub extra: ExtraColors,
    pub terminal: TerminalColors,
    pub code: CodeColors,
    pub size: Sizes,
    pub motion: MotionTokens,
}

impl Global for Theme {}

fn ink(alpha: f32) -> Hsla {
    hsla(0., 0., 0., alpha)
}

impl Theme {
    fn base(is_dark: bool, colors: Colors) -> Self {
        Self {
            is_dark,
            look: Look::Calm,
            colors,
            text: TypeScale {
                caption: px(12.),
                body_sm: px(13.),
                body: px(14.),
                subheading: px(18.),
                heading_sm: px(20.),
            },
            space: Space {
                xs: px(4.),
                tight: px(6.),
                sm: px(8.),
                snug: px(10.),
                md: px(12.),
                lg: px(16.),
                loose: px(20.),
                xl: px(24.),
                xxl: px(32.),
                xxxl: px(40.),
            },
            radius: Radius {
                line: px(1.),
                small: px(4.),
                // Buttons, chips and icon buttons are pills; cards, rows,
                // menus, fields, and composer share 12px/8px corners.
                segment: px(9999.),
                compact: px(9999.),
                button: px(4.),
                control: px(9999.),
                card: px(4.),
                field: px(4.),
                pill: px(9999.),
            },
            font_sans: crate::fonts::TEXT.into(),
            motion_ms: 200,
            font_mono: crate::fonts::MONO.into(),
            font_code_inline: crate::fonts::MONO.into(),
            font_display: crate::fonts::DISPLAY.into(),
            display_weight: FontWeight::SEMIBOLD,
            font_reading: crate::fonts::TEXT.into(),
            extra: ExtraColors::for_mode(is_dark),
            terminal: TerminalColors::for_mode(is_dark),
            code: CodeColors::for_mode(is_dark),
            size: Sizes::default(),
            motion: MotionTokens::default(),
        }
    }

    /// A project's own colour (one of `extra.projects`, by its id), so the
    /// same project keeps its colour wherever the sidebar shows it.
    pub fn project_hue(&self, id: usize) -> Hsla {
        self.extra.projects[id % self.extra.projects.len()]
    }

    /// A theme in one mode: the system's neutrals and type, its surfaces and colour.
    pub fn of(look: Look, dark: bool) -> Self {
        let mut t = if dark { Self::dark() } else { Self::light() };
        t.apply(look);
        t
    }

    fn apply(&mut self, look: Look) {
        let k = look.tint(self.is_dark);
        let c = |v: u32| -> Hsla { rgb(v).into() };
        self.look = look;
        (self.extra.chrome, self.extra.pane, self.colors.sidebar) =
            (c(k.chrome), c(k.canvas), c(k.canvas));
        (self.extra.stage, self.colors.canvas) = (c(k.stage), c(k.stage));
        self.extra.selected = c(if self.is_dark { 0x1d1d1d } else { 0xffffff });
        self.colors.surface = c(k.card);
        // The side panel: flat black at night (same ground as the chat),
        // the sidebar's by day.
        self.extra.panel = c(k.panel);
        self.extra.sunk = c(k.sunk);
        self.extra.accent = c(k.accent);
        self.extra.accent_fg = c(k.accent_fg);
        // The needs-you wash: by night a see-through garnet,
        // rgba(196,70,115,.14); by day a solid #f3dde3.
        self.extra.accent_soft = if self.is_dark {
            exact(196, 70, 115, 0.14)
        } else {
            c(k.accent_soft)
        };
        self.extra.toggle_on = c(k.link);
        // Work is heat (Signal): what runs right now glows ember; done work
        // cools to ink. Agents carry no colour of their own.
        (self.extra.live, self.extra.agent) = (self.extra.ember, None);
        self.extra.mark_top = c(k.mark_top);
        self.extra.page_ink = c(look.tint(false).accent);
        self.colors.primary = c(k.link);
        self.colors.primary_hover = c(k.link_hover);
        self.colors.primary_tint = c(k.link).opacity(if self.is_dark { 0.14 } else { 0.10 });

        let f = look.form();
        self.display_weight = f.display_weight;
        let (button, card, field, composer, pressed) = f.corners;
        let r = &mut self.radius;
        (r.button, r.card, r.field) = (px(button), px(card), px(field));
        (r.segment, r.compact, r.control) = (px(pressed), px(pressed), px(pressed));
        let z = &mut self.size;
        z.composer_radius = px(composer);
        (z.row, z.titlebar) = (px(f.row), px(f.titlebar));
        // A reply at the look's size and leading (Signal: 15 on 23, in Inter).
        let (size, line) = f.chat;
        z.chat_text = px(size);
        z.line_height_chat = line / size;
        (z.greeting, z.home_heading) = (px(f.heading.0), px(f.heading.1));
        self.motion_ms = f.motion_ms;
    }

    pub fn light() -> Self {
        Self::base(
            false,
            Colors {
                // T3 Code light: #fcfcfc canvas (zinc-25), #ffffff surface, #fafafa sidebar (zinc-50).
                canvas: rgb(0xfcfcfc).into(),
                surface: rgb(0xffffff).into(),
                sidebar: rgb(0xfafafa).into(),
                // T3 Code light text: #18181b primary (zinc-900), #71717b muted (zinc-500), darkened to #6a6a73 for AA under washes.
                text: rgb(0x18181b).into(),
                text_strong: rgb(0x18181b).into(),
                text_body: rgb(0x18181b).into(),
                text_muted: rgb(0x696972).into(),
                text_subtle: rgb(0x6a6a73).into(),
                border: ink(0.075),
                hover: ink(0.035),
                // Links, focus and selected text: ink, underlined for links.
                primary: rgb(0x1a1816).into(),
                primary_hover: rgb(0x4a4541).into(),
                primary_fg: rgb(0xffffff).into(),
                primary_tint: Hsla::from(rgb(0x1a1816)).opacity(0.08),
                marigold: rgb(0xffb110).into(),
                coral: rgb(0xc84b55).into(),
                sky: rgb(0x62aef0).into(),
                midnight: rgb(0x02093a).into(),
                peach: rgb(0xd0e6e7).into(),
            },
        )
    }

    /// T3 Code desktop dark: true black (#000000) canvas/sidebar, #111111 surface,
    /// #f5f5f5 text (neutral-100), #a1a1a1 muted (neutral-400).
    pub fn dark() -> Self {
        Self::base(
            true,
            Colors {
                canvas: rgb(0x000000).into(),
                surface: rgb(0x111111).into(),
                sidebar: rgb(0x000000).into(),
                // T3 Code dark text: #f5f5f5 primary (neutral-100), #a1a1a1 muted (neutral-400).
                text: rgb(0xf5f5f5).into(),
                text_strong: rgb(0xf5f5f5).into(),
                text_body: rgb(0xf5f5f5).into(),
                text_muted: rgb(0xa1a1a1).into(),
                text_subtle: rgb(0xa1a1a1).into(),
                // The mock's 8% (spec `line`).
                border: hsla(0., 0., 1., 0.08),
                hover: hsla(0., 0., 1., 0.035),
                primary: rgb(0xf5f5f5).into(),
                primary_hover: rgb(0xffffff).into(),
                primary_fg: rgb(0x0a0b0d).into(),
                primary_tint: Hsla::from(rgb(0xf5f5f5)).opacity(0.12),
                marigold: rgb(0xffb110).into(),
                coral: rgb(0xd8646d).into(),
                sky: rgb(0x62aef0).into(),
                midnight: rgb(0x02093a).into(),
                peach: rgb(0x2f4749).into(),
            },
        )
    }

    /// Popovers, menus, command palette. Content cards use borders, not shadows.
    pub fn elevation_popover(&self) -> Vec<BoxShadow> {
        // The mock's `--lift`: a hairline under it and a long soft fall.
        let d = self.is_dark;
        vec![
            BoxShadow {
                color: ink(if d { 0.4 } else { 0.04 }),
                offset: point(px(0.), px(1.)),
                blur_radius: px(0.),
                spread_radius: px(0.),
                inset: false,
            },
            BoxShadow {
                color: ink(if d { 0.7 } else { 0.25 }),
                offset: point(px(0.), px(8.)),
                blur_radius: px(24.),
                spread_radius: px(if d { -12. } else { -14. }),
                inset: false,
            },
            self.top_light(),
        ]
    }

    /// What lifts a button you press off its surface: one hairline of
    /// shadow under it and a breath of blur below that, as a key sits on a
    /// board. Pressed, it has none (the button goes down).
    pub fn elevation_button(&self) -> Vec<BoxShadow> {
        let d = self.is_dark;
        [(1., 1., 0.10, 0.45), (2., 4., 0.06, 0.25)]
            .into_iter()
            .map(|(y, blur, light, dark)| BoxShadow {
                color: ink(if d { dark } else { light }),
                offset: point(px(0.), px(y)),
                blur_radius: px(blur),
                spread_radius: px(0.),
                inset: false,
            })
            .collect()
    }

    /// A filled button's face: its fill, a shade lighter along the top and a
    /// shade deeper at the foot, so it reads as a pressable thing rather
    /// than a flat patch. Never enough to see as a gradient.
    pub fn button_face(&self, fill: Hsla) -> gpui::Background {
        let shade = |by: f32| Hsla {
            l: (fill.l + by).clamp(0., 1.),
            ..fill
        };
        gpui::linear_gradient(
            180.,
            gpui::linear_color_stop(shade(0.045), 0.),
            gpui::linear_color_stop(shade(-0.03), 1.),
        )
    }

    /// The backdrops of the welcome page's artifact cards: quiet `#111111` surface
    /// at night (with `artifact_accent` for a small subtle detail) and pastel by day.
    pub fn artifact_wells(&self) -> [Hsla; 6] {
        if self.is_dark {
            return [self.colors.surface; 6];
        }
        let hues = [
            self.extra.accent,
            self.code.keyword,
            self.code.function,
            self.code.type_,
            self.code.number,
            self.colors.marigold,
        ];
        hues.map(|c| hsla(c.h, 0.55, 0.84, 1.))
    }

    /// A subtle accent stripe/pip color for an artifact card's file `name`.
    pub fn artifact_accent(&self, name: &str) -> Hsla {
        let hues = [
            self.extra.accent,
            self.code.keyword,
            self.code.function,
            self.code.type_,
            self.code.number,
            self.colors.marigold,
        ];
        let n = name.bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32);
        let c = hues[n as usize % hues.len()];
        if self.is_dark {
            hsla(c.h, 0.32, 0.48, 0.45)
        } else {
            hsla(c.h, 0.45, 0.42, 0.40)
        }
    }

    /// The backdrop for the card of the file `name`: the same one each time.
    pub fn artifact_well(&self, name: &str) -> Hsla {
        let n = name.bytes().fold(5381u32, |h, b| h.wrapping_mul(33) ^ b as u32);
        let wells = self.artifact_wells();
        wells[n as usize % wells.len()]
    }

    /// OpenType tabular numerals so right-aligned durations and +/- counts stay vertically aligned.
    pub fn tabular_nums() -> gpui::FontFeatures {
        gpui::FontFeatures(std::sync::Arc::new(vec![("tnum".to_string(), 1)]))
    }

    /// What lifts a card off its ground (Signal's depth): a 1px highlight
    /// along its top, as light catching an edge, and one hairline of shadow
    /// under it (the first part of the mock's `--lift`).
    pub fn elevation_grain(&self) -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: ink(if self.is_dark { 0.4 } else { 0.04 }),
                offset: point(px(0.), px(1.)),
                blur_radius: px(0.),
                spread_radius: px(0.),
                inset: false,
            },
            self.top_light(),
        ]
    }

    /// What lifts a card that waits on your answer (a permission, a
    /// question): the grain, and a soft halo in the unified "needs you" plum.
    pub fn waiting_lift(&self) -> Vec<BoxShadow> {
        let mut lift = self.elevation_grain();
        lift.push(BoxShadow {
            color: self.extra.waits_tint,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(4.),
            inset: false,
        });
        lift
    }

    /// The edge of a card that waits on your answer (unified plum).
    pub fn waiting_edge(&self) -> Hsla {
        self.extra.waits.opacity(0.45)
    }

    #[allow(dead_code)] // spec token, taken up by the component steps
    /// The composer's drop (spec section 1, "Other shadows").
    pub fn composer_shadow(&self) -> BoxShadow {
        let (spread, a) = if self.is_dark { (-18., 0.7) } else { (-22., 0.25) };
        BoxShadow {
            color: ink(a),
            offset: point(px(0.), px(16.)),
            blur_radius: px(40.),
            spread_radius: px(spread),
            inset: false,
        }
    }

    #[allow(dead_code)] // spec token, taken up by the component steps
    /// The command palette's drop: 0 30 80 -20 black 80%.
    pub fn palette_shadow(&self) -> BoxShadow {
        BoxShadow {
            color: ink(0.8),
            offset: point(px(0.), px(30.)),
            blur_radius: px(80.),
            spread_radius: px(-20.),
            inset: false,
        }
    }

    #[allow(dead_code)] // spec token, taken up by the component steps
    /// The primary (burgundy) button: a white 15% light inside its top edge
    /// and 0 1 2 black 30% under it.
    pub fn primary_button_shadow(&self) -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: gpui::hsla(0., 0., 1., 0.15),
                offset: point(px(0.), px(1.)),
                blur_radius: px(0.),
                spread_radius: px(0.),
                inset: true,
            },
            BoxShadow {
                color: ink(0.3),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
                inset: false,
            },
        ]
    }

    #[allow(dead_code)] // spec token, taken up by the component steps
    /// A glow of the heat: `blur` and `spread` round it, in ember at `alpha`
    /// (a live step node 0 0 10, the rail 0 0 8 -1, a lit wire node 0 0 16 -2
    /// at .55, the lit hub 0 0 22 -4, a strike dot's flash 0 0 6).
    pub fn ember_glow(&self, blur: f32, spread: f32, alpha: f32) -> BoxShadow {
        BoxShadow {
            color: self.extra.ember.opacity(alpha),
            offset: point(px(0.), px(0.)),
            blur_radius: px(blur),
            spread_radius: px(spread),
            inset: false,
        }
    }

    // Heat (Signal, live): the names TOKENS.md and MOTION.md use, kept as
    // views onto the ember tokens so there is one source for each colour.
    /// Work in progress, and only that: a live dot, the live rail, the
    /// strike mark, the ribbon's live ticks.
    #[allow(dead_code)] // taken up by the Signal, live phases
    pub fn heat(&self) -> Hsla {
        self.extra.ember
    }
    /// The ring round a live dot; the warm row in "Used in this chat".
    #[allow(dead_code)] // taken up by the Signal, live phases
    pub fn heat_wash(&self) -> Hsla {
        self.extra.ember_wash
    }
    /// The instant a step lands and the strike's blow; never a resting colour.
    #[allow(dead_code)] // taken up by the Signal, live phases
    pub fn heat_hot(&self) -> Hsla {
        self.extra.white_hot
    }

    /// A hairline drawn round a raised surface as a shadow, so it takes no
    /// layout and sits under its corners.
    pub fn hairline_ring(&self) -> BoxShadow {
        BoxShadow {
            color: self.colors.border,
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.),
            inset: false,
        }
    }

    /// The 1px highlight along a raised surface's top edge: light catching
    /// it. Faint white at night; on white paper by day it is the paper.
    pub fn top_light(&self) -> BoxShadow {
        BoxShadow {
            color: hsla(0., 0., 1., if self.is_dark { 0.045 } else { 0.9 }),
            offset: point(px(0.), px(1.)),
            blur_radius: px(0.),
            spread_radius: px(0.),
            inset: true,
        }
    }
}

// ---------- KodAct additions ----------

/// A colour given as the spec writes it, rgba() in 0–255 and an alpha, kept
/// exact (an HSL literal drifts a unit when it comes back).
fn exact(r: u8, g: u8, b: u8, a: f32) -> Hsla {
    gpui::Rgba {
        r: r as f32 / 255.,
        g: g as f32 / 255.,
        b: b as f32 / 255.,
        a,
    }
    .into()
}

// Tokens the app shell needs that DESIGN.md implies but the base set above
// does not name: status, diffs, the code well, the hero highlight, and the
// app's fixed sizes. Components read these, never literals.

// Each coloured token below belongs to one hue family, and each family
// means one thing (`palette_check::HUES`, checked by test): crimson KodAct
// and its primary action, red a fault, amber work under way, gold memory,
// green a change that landed, plum waiting on you, blue the model's own
// work, violet skills, Auto mode and the workbook cards. Anything else is ink.
#[derive(Clone, Copy)]
pub struct ExtraColors {
    pub inset: Hsla,   // a quiet well inside a card: code blocks, terminal output
    pub success: Hsla, // text/icon on success
    pub success_tint: Hsla,
    pub danger: Hsla,
    pub danger_tint: Hsla,
    pub warning: Hsla, // "needs you"
    pub warning_tint: Hsla,
    pub diff_add: Hsla, // added line background
    pub diff_del: Hsla, // removed line background
    pub diff_add_strong: Hsla, // the words that came, inside an added line
    pub diff_del_strong: Hsla, // the words that went, inside a removed line
    pub scrim: Hsla,    // behind the command palette
    pub selected: Hsla, // selected row: a white sticky note on the sidebar
    // The window's three surfaces, a clear step apart so each area reads as
    // its own: the title bar darkest, then the sidebar, then the session.
    // Cards and the composer sit on top in `surface`.
    pub chrome: Hsla, // the title bar
    pub pane: Hsla,   // the sidebar
    pub stage: Hsla,  // the session: the chat, the welcome, Rules, Projects
    pub panel: Hsla,  // every right-side surface: `pane` at night, `surface` by day
    // Filled buttons. Light uses `primary` as is; in dark, white text on
    // `primary` reads at only 3.3:1, so the fill is the same blue, deeper,
    // and links keep `primary` (`palette_check.rs` holds both to 4.5:1).
    pub fill: Hsla,
    pub fill_hover: Hsla,
    pub fill_danger: Hsla, // a destructive confirm ("Allow bypass")
    pub fill_fg: Hsla,     // text and icons on `fill` (ink in light, paper in dark)
    // The accent: KodAct's burgundy (`#7a1f3d` on paper, garnet `#c44673` on
    // ink), kept for the few places it earns: the send button, the mark.
    pub accent: Hsla,
    pub accent_soft: Hsla, // the send button with nothing to send; a soft wash
    pub accent_fg: Hsla,   // the label on `accent_fill`: white in both modes
    pub accent_fill: Hsla, // the burgundy as a fill (Send, Save): deeper at night
    // KodAct's mark (`ui/kodact_mark.rs`): its dot and angle, in the accent's hue.
    pub mark_top: Hsla,
    // The 3D look: one garnet for the working dot's ball (`ui/moons.rs`),
    // the welcome sphere and every picture from `scripts/render-art`, with
    // the pictures' greys for the dot's bead and its rings.
    pub art_garnet: Hsla,
    pub art_grey: Hsla,
    pub art_ring: Hsla,
    // Marks drawn on a design page (`ui/design_marks.rs`): the page is
    // usually light whatever the app's mode, so the ink is the look's
    // light-mode link in both modes, over a thin halo for dark pages.
    pub page_ink: Hsla,
    pub page_halo: Hsla,
    // The mark as it arrives (onboarding, a push), a signal settling: near
    // white, then bright garnet, then a deep burgundy, then near dark, before
    // the mark takes its own colour. Never a resting
    // colour; the same in both modes.
    pub mark_heat_white: Hsla,
    pub mark_heat: Hsla,
    pub mark_heat_ember: Hsla,
    pub mark_heat_iron: Hsla,
    pub border_strong: Hsla, // outlined buttons, switch tracks at rest, fields
    pub sunk: Hsla,          // a recessed track: segmented controls, the composer's tray
    pub toggle_on: Hsla,     // a switch that is on
    // What is running right now (a tool's spinner, the working line's
    // mark, an agent at work): the accent, except where a theme gives
    // live activity its own colour (Premium: the link's blue).
    pub live: Hsla,
    // Heat (Signal): work in progress is ember, and only that; a blow
    // landing flashes toward `white_hot`; `ember_wash` is the halo round a
    // working node. Finished work cools to ink. `live` is the ember.
    pub ember: Hsla,
    pub ember_wash: Hsla,
    // A chat's state in a list (sidebar, Board), a matched pair: the same
    // OKLCh lightness and chroma, blue while it works, green once its reply
    // is ready for you to review.
    pub working: Hsla,
    pub ready: Hsla,
    pub white_hot: Hsla,
    // A key cap's border (the mock's `--line2`): a step stronger than a hairline.
    pub key_line: Hsla,
    // Sub-agents' own mark (their kind in the Agents panel): the theme's
    // spread of colours, except where a theme gives agents one (Premium:
    // quiet grey, no colour of their own).
    pub agent: Option<Hsla>,
    // Memory and rules: the reference's ochre.
    pub memory: Hsla,
    pub memory_tint: Hsla,
    // Inline code in prose (a file, a command): the body's own ink on a
    // neutral pill with a hairline edge (`ui/markdown.rs`). No hue: blue is
    // for links, and a name is set apart by its face and its pill alone.
    pub code_inline_fg: Hsla,
    pub code_inline_bg: Hsla,
    pub code_inline_edge: Hsla,
    // How strong a coloured wash is (a callout's ground, a nudge's ring): a
    // colour at this opacity. Light enough at night that only the callout's
    // bar carries its hue, and Important and Note sit at one weight.
    #[allow(dead_code)]
    pub wash: f32,
    // A table's header row: a pale blue by day; a neutral step at night,
    // where a blue band over black read as a bar floating over lines.
    pub table_head: Hsla,
    // The composer: a white card by day; at night a step above the cards,
    // so the screen's one place to write is its clearest surface. Its edge
    // brightens while you type in it.
    pub composer_bg: Hsla,
    pub composer_edge: Hsla,
    pub composer_edge_focus: Hsla,
    // A link in a reply: KodAct's burgundy as ink (the interface's own links
    // stay ink, `colors.primary`), with a faint underline of its own hue.
    pub reply_link: Hsla,
    // Your message's bubble: the raised graphite ground (white by day), no tint.
    pub user_bubble: Hsla,
    // The icon of a folded row, by kind: reasoning (sky), a nudge
    // (marigold). A failure uses `danger`. UI parts: 3:1 on the session.
    pub thought: Hsla,
    pub nudge: Hsla,
    // What waits on you (the hand: a question, a permission): plum, the
    // burgundy's quiet cousin, a hue nothing else uses, so "your turn" sits
    // with the palette yet never reads as the brand, as work under way
    // (amber) or as a fault (red). `waits_tint` is its wash.
    pub waits: Hsla,
    pub waits_tint: Hsla,
    // Which project a row belongs to: the sidebar's project folders, each
    // project one of these by its id, so two projects read apart at a
    // glance: teal, sky and indigo, from the two bands no state uses (sea
    // and indigo), so a folder's colour never reads as running, done or
    // waiting. UI parts: 3:1 on the sidebar.
    pub projects: [Hsla; 3],
    // The sidebar's three greys, as its mock: `side_soft` for its heads and
    // the chats under a project; `side_meta` for times, counts, a branch and
    // a card's project (text: AA on the sidebar, its hover and a card);
    // `side_mark` for its small marks (a row's chat icon, a pin, a chevron:
    // 3:1, a UI part's floor), a step quieter than the words.
    pub side_soft: Hsla,
    pub side_meta: Hsla,
    pub side_mark: Hsla,
    // Permission modes, as KodAct for VS Code tints them (forge-tokens.css).
    pub mode_edit: Hsla,   // Accept edits
    pub mode_auto: Hsla,   // Auto
    pub mode_plan: Hsla,   // Plan
    pub mode_bypass: Hsla, // Dangerous
    // A skill named in the composer (`/code-review`): bold, in its own colour.
    pub skill: Hsla,
    // A workbook KodAct made, as a card in its reply: a soft violet wash and
    // edge, its mark white on a violet tile (as Claude's desktop app shows the
    // files it makes).
    pub file_card_bg: Hsla,
    pub file_card_edge: Hsla,
    pub file_mark_bg: Hsla,
    pub file_mark_fg: Hsla,
    /// Signal spec additions (section 1), both themes.
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub press: Hsla,            // a pressed row or the palette's selected item
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub line3: Hsla,            // a control's hover edge, the stop button's ring
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub perm_bar: Hsla,         // the permission card's action bar (card mixed into sunk)
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub ping_start: Hsla,       // a needs-you dot's ring as it starts to grow
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub composer_running: Hsla, // the composer's ring while work runs
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub on_fill: Hsla,          // text and icons on the burgundy fill
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub close_hover: Hsla,      // the window's close button under the pointer
    // Neutral callout surface & muted left border (replacing crimson Important).
    pub callout_bg: Hsla,
    pub callout_border: Hsla,
    // Paper surface & dimming scrim for bright previews/thumbnails in dark mode.
    pub preview_paper: Hsla,
    pub preview_scrim: Hsla,
    // Drag handles, specular highlight & annotation tokens centralized from views.
    pub handle_fill: Hsla,
    pub mark_white: Hsla,
    pub annot_white: Hsla,
    pub annot_ink: Hsla,
    // A model's ping chip: answered fast, fair, slow (never red).
    pub ping_fast_bg: Hsla,
    pub ping_fast_fg: Hsla,
    pub ping_fair_bg: Hsla,
    pub ping_fair_fg: Hsla,
    pub ping_slow_bg: Hsla,
    pub ping_slow_fg: Hsla,
    // The terminal dock's 16 colours: black, red, green, yellow, blue,
    // magenta, cyan, white, then the bright eight. KodAct for VS Code's
    // (forge-tokens.css, Pajamas stops), on its terminal ink
    // (`terminal.background`); "white" is a grey in light so it never vanishes.
    // One divergence: light's yellows sit a stop darker (orange-600/500), as
    // orange-400 reads at only 2.8:1 on the light ink; bright cyan is blue-500
    // for the same reason.
    pub ansi: [Hsla; 16],
}

impl ExtraColors {
    fn for_mode(is_dark: bool) -> Self {
        if is_dark {
            Self {
                inset: hsla(0., 0., 1., 0.04),
                success: rgb(0x9fd39a).into(),
                success_tint: rgb(0x1b2c22).into(),
                danger: rgb(0xff8a7a).into(),
                danger_tint: hsla(5. / 360., 1., 0.74, 0.12),
                warning: rgb(0xffc85a).into(),
                warning_tint: hsla(40. / 360., 1., 0.53, 0.18),
                diff_add: exact(159, 211, 154, 0.09),
                diff_del: exact(240, 146, 138, 0.09),
                diff_add_strong: exact(159, 211, 154, 0.26),
                diff_del_strong: exact(240, 146, 138, 0.26),
                scrim: ink(0.60),
                selected: rgb(0x1d1d1d).into(),
                chrome: rgb(0x000000).into(),
                pane: rgb(0x000000).into(),
                stage: rgb(0x000000).into(),
                panel: rgb(0x000000).into(),
                // The filled action is garnet: a deep burgundy that sits
                // on the black, lifted a step under the pointer.
                fill: rgb(0x861f43).into(),
                fill_hover: rgb(0x94234a).into(),
                // Brick, lifted for the night, under the dark label.
                fill_danger: rgb(0xff8a7a).into(),
                fill_fg: rgb(0xf5f5f5).into(),
                accent: rgb(0xc44673).into(),
                accent_soft: exact(196, 70, 115, 0.14),
                accent_fg: rgb(0xf5f5f5).into(),
                accent_fill: rgb(0x861f43).into(),
                mark_top: rgb(0xc44673).into(),
                art_garnet: rgb(0xab3262).into(),
                art_grey: rgb(0x9a9aa0).into(),
                art_ring: rgb(0xc8c8cc).into(),
                page_ink: rgb(0x7a1f3d).into(),
                page_halo: rgb(0xffffff).into(),
                mark_heat_white: rgb(0xfff6f8).into(),
                mark_heat: rgb(0xc44673).into(),
                mark_heat_ember: rgb(0x7a1f3d).into(),
                mark_heat_iron: rgb(0x2a0d17).into(),
                border_strong: rgb(0x2a2a2a).into(),
                sunk: rgb(0x000000).into(),
                toggle_on: rgb(0xf5f5f5).into(),
                live: rgb(0xb0b0b0).into(),
                ember: rgb(0xe9a35c).into(),
                working: rgb(0x67b0f9).into(),
                ready: rgb(0x6dc17b).into(),
                ember_wash: exact(233, 163, 92, 0.10),
                white_hot: rgb(0xfff7ef).into(),
                key_line: hsla(0., 0., 1., 0.11),
                agent: None,
                memory: rgb(0xe5c77a).into(),
                memory_tint: rgb(0x332b19).into(),
                code_inline_fg: rgb(0xf5f5f5).into(),
                // A white lift, so the pill rises off the session, a card
                // or a callout alike and takes none of their colour.
                code_inline_bg: exact(255, 255, 255, 0.06),
                code_inline_edge: exact(255, 255, 255, 0.10),
                wash: 0.09,
                table_head: rgb(0x1d1d1d).into(),
                composer_bg: rgb(0x171717).into(),
                composer_edge: hsla(0., 0., 1., 0.12),
                composer_edge_focus: hsla(0., 0., 1., 0.26),
                reply_link: rgb(0xf5f5f5).into(),
                user_bubble: rgb(0x1d1d1d).into(),
                thought: rgb(0x7cc0f5).into(),
                nudge: rgb(0xffc85a).into(),
                waits: rgb(0xcf9bd0).into(),
                waits_tint: Hsla::from(rgb(0xcf9bd0)).opacity(0.14),
                projects: [
                    rgb(0x4cc2ad).into(),
                    rgb(0x62bfd9).into(),
                    rgb(0x758ef2).into(),
                ],
                side_soft: rgb(0xa1a1a8).into(),
                side_meta: rgb(0x8b8b92).into(),
                side_mark: rgb(0x6b6b72).into(),
                mode_edit: rgb(0x2da160).into(),
                mode_auto: rgb(0xa08cf2).into(),
                mode_plan: rgb(0x428fdc).into(),
                mode_bypass: rgb(0xec5941).into(),
                skill: rgb(0xb4a2ff).into(),
                file_card_bg: rgb(0x1a1527).into(),
                file_card_edge: rgb(0x3a2f63).into(),
                file_mark_bg: rgb(0x6d52d9).into(),
                file_mark_fg: rgb(0xffffff).into(),
                press: exact(255, 255, 255, 0.06),
                line3: exact(255, 255, 255, 0.18),
                perm_bar: rgb(0x000000).into(),
                ping_start: exact(92, 208, 192, 0.55),
                composer_running: exact(237, 179, 120, 0.421),
                on_fill: rgb(0xf5f5f5).into(),
                close_hover: rgb(0xc42b1c).into(),
                callout_bg: rgb(0x111111).into(),
                callout_border: rgb(0x2a2a2a).into(),
                preview_paper: rgb(0x1d1d1d).into(),
                preview_scrim: hsla(0., 0., 0., 0.5),
                handle_fill: rgb(0xf5f5f5).into(),
                mark_white: rgb(0xffffff).into(),
                annot_white: rgb(0xffffff).into(),
                annot_ink: rgb(0x1e1c1a).into(),
                ping_fast_bg: hsla(148. / 360., 0.78, 0.29, 0.22),
                ping_fast_fg: rgb(0x91d4a8).into(),
                ping_fair_bg: hsla(30. / 360., 0.04, 0.92, 0.1),
                ping_fair_fg: rgb(0xdcdbd9).into(),
                ping_slow_bg: hsla(34. / 360., 1., 0.34, 0.22),
                ping_slow_fg: rgb(0xe9be74).into(),
                ansi: [
                    rgb(0x595959).into(),
                    rgb(0xe87d6d).into(),
                    rgb(0xa8e052).into(),
                    rgb(0xe5b96e).into(),
                    rgb(0x8ab0d6).into(),
                    rgb(0xe0889f).into(),
                    rgb(0x7ec2be).into(),
                    rgb(0xd4d4d4).into(),
                    rgb(0x8c8c8c).into(),
                    rgb(0xf29687).into(),
                    rgb(0xbaed6b).into(),
                    rgb(0xedc987).into(),
                    rgb(0xa3c4e5).into(),
                    rgb(0xeb9eb2).into(),
                    rgb(0x9ad3cf).into(),
                    rgb(0xf5f5f5).into(),
                ],
            }
        } else {
            Self {
                inset: ink(0.03),
                success: rgb(0x2f6b2b).into(),
                success_tint: rgb(0xe3ebe3).into(),
                danger: rgb(0xb82a1a).into(),
                danger_tint: hsla(4. / 360., 0.71, 0.4, 0.1),
                warning: rgb(0x8a5600).into(),
                warning_tint: hsla(40. / 360., 1., 0.53, 0.2),
                diff_add: exact(47, 107, 43, 0.09),
                diff_del: exact(168, 50, 42, 0.09),
                diff_add_strong: exact(47, 107, 43, 0.22),
                diff_del_strong: exact(168, 50, 42, 0.22),
                scrim: ink(0.38), // the dialog stands clear of the chat
                selected: rgb(0xffffff).into(),
                chrome: rgb(0xfcfcfc).into(),
                pane: rgb(0xfafafa).into(),
                stage: rgb(0xfcfcfc).into(),
                panel: rgb(0xfcfcfc).into(),
                // The filled action is the burgundy pill.
                fill: rgb(0x7a1f3d).into(),
                fill_hover: rgb(0x641830).into(),
                fill_danger: rgb(0xb82a1a).into(),
                fill_fg: rgb(0xffffff).into(),
                // Burgundy, deep enough to read on paper: the one colour.
                accent: rgb(0x7a1f3d).into(),
                accent_soft: rgb(0xf3dde3).into(),
                accent_fg: rgb(0xffffff).into(),
                accent_fill: rgb(0x7a1f3d).into(),
                mark_top: rgb(0x7a1f3d).into(),
                art_garnet: rgb(0x822042).into(),
                art_grey: rgb(0x8f8a8c).into(),
                art_ring: rgb(0x18181b).into(),
                page_ink: rgb(0x7a1f3d).into(),
                page_halo: rgb(0xffffff).into(),
                mark_heat_white: rgb(0xfff6f8).into(),
                mark_heat: rgb(0xc44673).into(),
                mark_heat_ember: rgb(0x7a1f3d).into(),
                mark_heat_iron: rgb(0x2a0d17).into(),
                border_strong: rgb(0xd4d4d8).into(),
                sunk: rgb(0xf4f4f5).into(),
                toggle_on: rgb(0x1a1816).into(),
                live: rgb(0x616161).into(),
                ember: rgb(0xa85a12).into(),
                working: rgb(0x1666aa).into(),
                ready: rgb(0x1d7635).into(),
                ember_wash: exact(168, 90, 18, 0.09),
                // By day a blow lands a bright orange (Signal, live: TOKENS.md's
                // light heat_hot): white would vanish on paper.
                white_hot: rgb(0xf08a1c).into(),
                key_line: hsla(0., 0., 0., 0.12),
                agent: None,
                // Day memory leans to olive-gold, clear of the warning amber.
                memory: rgb(0x6f5b1c).into(),
                memory_tint: rgb(0xf6ecd2).into(),
                code_inline_fg: rgb(0x18181b).into(),
                code_inline_bg: exact(0, 0, 0, 0.045),
                code_inline_edge: exact(0, 0, 0, 0.08),
                wash: 0.09,
                table_head: Hsla::from(rgb(0x2a7fc9)).opacity(0.10),
                composer_bg: rgb(0xffffff).into(),
                composer_edge: ink(0.12),
                composer_edge_focus: ink(0.30),
                reply_link: rgb(0x18181b).into(),
                user_bubble: rgb(0xececee).into(),
                thought: rgb(0x2f7cc0).into(),
                nudge: rgb(0x9a6400).into(),
                waits: rgb(0x7a3d78).into(),
                waits_tint: Hsla::from(rgb(0x7a3d78)).opacity(0.10),
                projects: [
                    rgb(0x0e7d6e).into(),
                    rgb(0x0a7590).into(),
                    rgb(0x4562cc).into(),
                ],
                side_soft: rgb(0x52525b).into(),
                side_meta: rgb(0x6a6a73).into(),
                side_mark: rgb(0x86868e).into(),
                mode_edit: rgb(0x108548).into(),
                mode_auto: rgb(0x6247c7).into(),
                mode_plan: rgb(0x1f75cb).into(),
                mode_bypass: rgb(0xa32c12).into(),
                skill: rgb(0x5a44c0).into(),
                file_card_bg: rgb(0xf6f3ff).into(),
                file_card_edge: rgb(0xddd3fb).into(),
                file_mark_bg: rgb(0x6a4fd0).into(),
                file_mark_fg: rgb(0xffffff).into(),
                press: exact(0, 0, 0, 0.06),
                line3: exact(0, 0, 0, 0.20),
                perm_bar: rgb(0xfcfcfc).into(),
                ping_start: exact(11, 117, 105, 0.55),
                composer_running: exact(137, 74, 15, 0.428),
                on_fill: rgb(0xffffff).into(),
                close_hover: rgb(0xc42b1c).into(),
                callout_bg: rgb(0xffffff).into(),
                callout_border: rgb(0xd4d4d8).into(),
                preview_paper: rgb(0xffffff).into(),
                preview_scrim: hsla(0., 0., 0., 0.),
                handle_fill: rgb(0xffffff).into(),
                mark_white: rgb(0xffffff).into(),
                annot_white: rgb(0xffffff).into(),
                annot_ink: rgb(0x1e1c1a).into(),
                ping_fast_bg: rgb(0xc3e6cd).into(),
                ping_fast_fg: rgb(0x306440).into(),
                ping_fair_bg: rgb(0xdcdbd9).into(),
                ping_fair_fg: rgb(0x4d4b4e).into(),
                ping_slow_bg: rgb(0xf5d9a8).into(),
                ping_slow_fg: rgb(0x894b16).into(),
                ansi: [
                    rgb(0x262626).into(),
                    rgb(0xa82e22).into(),
                    rgb(0x46750c).into(),
                    rgb(0x85510e).into(),
                    rgb(0x285680).into(),
                    rgb(0x7a1f3d).into(),
                    rgb(0x1e6668).into(),
                    rgb(0x636363).into(),
                    rgb(0x575757).into(),
                    rgb(0xbf3626).into(),
                    rgb(0x3d6909).into(),
                    rgb(0x945615).into(),
                    rgb(0x23649e).into(),
                    rgb(0x8f2447).into(),
                    rgb(0x1b7375).into(),
                    rgb(0x171717).into(),
                ],
            }
        }
    }
}

/// The shell tool's terminal block: a warm recessed surface integrated into
/// KodAct's paper-and-ink hierarchy, with calm editorial syntax colours.
#[derive(Clone, Copy)]
pub struct TerminalColors {
    pub background: Hsla,
    pub foreground: Hsla,
    pub muted: Hsla,
    pub divider: Hsla,
    pub prompt: Hsla, // the `$`, and the running cursor
    pub command: Hsla,
    pub keyword: Hsla,
    pub flag: Hsla,
    pub string: Hsla,
    pub variable: Hsla,
    pub operator: Hsla,
    pub number: Hsla,
    pub comment: Hsla,
    /// Output colours, by ANSI number: black, red, green, yellow, blue,
    /// magenta, cyan, white.
    pub ansi: [Hsla; 8],
}

impl TerminalColors {
    fn for_mode(is_dark: bool) -> Self {
        if is_dark {
            Self {
                background: rgb(0x0c0c0d).into(),
                foreground: rgb(0xebebeb).into(),
                muted: rgb(0x999999).into(),
                divider: hsla(0., 0., 1., 0.09),
                prompt: rgb(0xa8e052).into(),
                command: rgb(0xffffff).into(),
                keyword: rgb(0xe0889f).into(),
                flag: rgb(0xc7c7c7).into(),
                string: rgb(0xb4e866).into(),
                variable: rgb(0xe5b96e).into(),
                operator: rgb(0xa3a3a3).into(),
                number: rgb(0xe09f7d).into(),
                comment: rgb(0x8f8f8f).into(),
                ansi: [
                    0x595959, 0xe87d6d, 0xa8e052, 0xe5b96e, 0x8ab0d6, 0xe0889f, 0x7ec2be, 0xd4d4d4,
                ]
                .map(|c| rgb(c).into()),
            }
        } else {
            Self {
                background: rgb(0xf2f2f2).into(),
                foreground: rgb(0x262626).into(),
                muted: rgb(0x636363).into(),
                divider: hsla(0., 0., 0., 0.09),
                prompt: rgb(0x46750c).into(),
                command: rgb(0x171717).into(),
                keyword: rgb(0x7a1f3d).into(),
                flag: rgb(0x454545).into(),
                string: rgb(0x46750c).into(),
                variable: rgb(0x85510e).into(),
                operator: rgb(0x636363).into(),
                number: rgb(0x944222).into(),
                comment: rgb(0x6b6b6b).into(),
                ansi: [
                    0x262626, 0xa82e22, 0x46750c, 0x85510e, 0x285680, 0x7a1f3d, 0x1e6668, 0x636363,
                ]
                .map(|c| rgb(c).into()),
            }
        }
    }
}

/// Code colours, by token kind (`highlight.rs`): KodAct's code palette, the
/// terminal's stops plus a blue for functions and a green for types.
#[derive(Clone, Copy)]
pub struct CodeColors {
    pub keyword: Hsla,
    pub string: Hsla,
    pub number: Hsla,
    pub comment: Hsla,
    pub function: Hsla,
    pub type_: Hsla,
    pub variable: Hsla,
    pub operator: Hsla,
    pub meta: Hsla,
    pub added: Hsla,
    pub removed: Hsla,
}

impl CodeColors {
    fn for_mode(is_dark: bool) -> Self {
        let c = |x: u32| -> Hsla { rgb(x).into() };
        if is_dark {
            Self {
                keyword: c(0xac93e6),
                string: c(0xe9be74),
                number: c(0xd99530),
                comment: c(0x8a8888),
                function: c(0x63a6e9),
                // Lime, the CLI's green, where Pajamas has green.
                type_: c(0xc6ff3d),
                variable: c(0xcbbbf2),
                operator: c(0xf6806d),
                meta: c(0x8a8888),
                added: c(0x9fd39a),
                removed: c(0xf0928a),
            }
        } else {
            Self {
                keyword: c(0x6a4fb4),
                string: c(0x995715),
                number: c(0xab6100),
                comment: c(0x747273),
                function: c(0x2f68b4),
                // The CLI's lime on paper: a deep olive that holds contrast.
                type_: c(0x4a7200),
                variable: c(0x7b58cf),
                operator: c(0xc02f12),
                meta: c(0x747273),
                added: c(0x2f6b2b),
                removed: c(0xa8322a),
            }
        }
    }
}

/// The app's fixed dimensions.
#[derive(Clone, Copy)]
pub struct Sizes {
    pub titlebar: Pixels,      // 40
    pub sidebar: Pixels,       // 299, and the hairline after it makes 300: room for names and branches
    pub column: Pixels,        // 680: the reading column, and the composer under it
    pub thinking_max: Pixels,  // 240: an opened thought's tallest; longer ones scroll
    pub row: Pixels,           // 30: sidebar rows, menu items
    pub menu_row: Pixels,      // 26: a row in a session menu, as Claude Code's
    pub menu_width: Pixels,    // 200: a session menu's width
    pub session_panel: Pixels, // 420: the side panel's width on its own tabs (a file open in it takes more)
    pub card_head: Pixels,     // 38: a Session card's header row
    pub quiet_line: Pixels,    // 26: a quiet line in a reply: a call, a thought, a run of work
    pub thumb_w: Pixels,       // 32: a picture a call returned, at its step row's right end
    pub thumb_h: Pixels,       // 20: the same, cropped to fill
    pub empty_art: Pixels,     // 160: an empty page's 3D picture, 10:7 (`ui/art.rs`)
    pub tool_image: Pixels,    // 360: that picture's widest, in the call's opened body
    pub control: Pixels,       // 26: pills, small buttons
    // Icons: one scale, 12 / 14 / 16 / 20, and Lucide's own 2px stroke.
    pub icon_xs: Pixels,            // 12: inside captions and chips
    pub icon_sm: Pixels,            // 14
    pub icon: Pixels,               // 16
    pub icon_lg: Pixels,            // 20: the composer's +
    pub composer_max: Pixels,       // the composer's tallest input
    pub composer_radius: Pixels,    // 16: the composer box's corners
    pub composer_line: Pixels,      // 46: the text area in the composer, at its least
    pub composer_width: Pixels,     // 640: the composer's widest on the home page; its chips and the starters fit one row
    pub palette: Pixels,            // command palette width
    pub hairline: Pixels,           // 1
    pub line_height_chat: f32,      // 23px lines at 15px: whole pixels, crisp
    pub chat_text: Pixels,          // 15: replies and your messages
    pub greeting: Pixels,           // 32: the new-chat greeting, Anthropic Sans Display 600
    pub statusbar: Pixels,          // 26: the status bar at the foot of the window
    #[allow(dead_code)] // in the design tokens; previously used in the Agents summary header
    pub figure: Pixels, // 28: one figure that leads a view (agents finished)
    // Motion uses three durations only: fast 120 (leaving, small things
    // arriving), base 200 (most arrivals, hovers), slow 280 (the side panel).
    pub panel_in_ms: u64,           // 280 slow: the side panel sliding in
    pub pop_in_ms: u64,             // 120 fast: a menu rising into place
    pub stagger_ms: u64,            // 18: each row of an opening list starting after the one above
    pub edge_draw_ms: u64,          // 120 fast: a window's jewel edge drawing down as it opens
    pub window_in_ms: u64,          // 200 base: a dialog rising into place over its dimmed backdrop
    pub window_out_ms: u64,         // 120 fast: a dialog sinking away
    pub menu_out_ms: u64,           // 140: a menu or the palette fading back toward its anchor
    pub panel_out_ms: u64,          // 200 base: a side panel sliding back out
    pub toast_in_ms: u64,           // 200 base: a notice springing up from the foot
    // Signal, live: two durations outside the three (decision D4).
    #[allow(dead_code)] // taken up by the Signal, live phases
    pub tap_ms: u64,                // 100: press feedback (a button scales to 0.97)
    #[allow(dead_code)] // taken up by the Signal, live phases
    pub cool_ms: u64,               // 900: the cooling, a step landing hot and cooling to ink
    // The opening (`ui/intro.rs`), the one moment allowed to be a show.
    pub opening_ms: u64,            // 900: the whole opening, start to gone
    pub opening_stagger_ms: u64,    // 50: the name rising after the lead
    pub opening_flight_ms: u64,     // 420: the dot's glide to its place after your name
    #[allow(dead_code)] // taken up by the Signal, live phases
    pub ribbon: Pixels,             // 18: the turn map's hit width
    #[allow(dead_code)] // taken up by the Signal, live phases
    pub inbox_width: Pixels,        // 400: the Needs you popover
    #[allow(dead_code)] // taken up by the Signal, live phases
    pub bench_label: Pixels,        // 52: the measurement chart's label column
    #[allow(dead_code)] // taken up by the Signal, live phases
    pub bench_value: Pixels,        // 64: the measurement chart's value column
    pub edge_bar: Pixels,           // 3: that jewel edge's width
    pub remote_menu: Pixels,        // 288: the remote quick pick's width
    pub terminal_text: Pixels,      // 13: the terminal dock's monospace
    pub terminal_min: Pixels,       // 280: the terminal dock's narrowest
    pub chat_min: Pixels,           // 400: the chat's narrowest beside the panel and the dock
    pub doc_text: Pixels,           // 15: a document in the side panel
    pub doc_title: Pixels,          // 28: its title, in the display serif
    pub line_height_doc: f32,       // 1.65: a document's leading
    pub doc_pane: Pixels,           // 460: the side panel's narrowest
    pub doc_measure: Pixels,        // 680: a document's widest line
    pub rules_list: Pixels,         // 340: the Rules screen's file list
    pub project_rail: Pixels,       // 340: a project page's right rail (its brief, instructions…)
    pub editor: Pixels,             // 420: a file editor's height
    pub composer_clearance: Pixels, // 150: toasts sit above the composer, its chips included
    pub notice_w: Pixels,           // 520: a saved-file notice's widest; its path truncates
    pub attach_thumb: Pixels,       // 28: an attachment chip's picture or icon
    pub attach_chip: Pixels,        // 220: an attachment chip's widest
    pub design_menu: Pixels,      // 340: the composer's design menu's width
    pub design_menu_list: Pixels, // 400: its list's tallest, room for every kind of work
    pub attach_tile: Pixels, // 108: a pasted text's or picture's square tile, as Claude's box shows them
    pub popover_list: Pixels, // 300: the tallest an autocomplete or context list grows
    pub completion_width: Pixels, // 460: the / and @ lists, opened at the caret
    pub settings_nav: Pixels, // 216: the Settings window's section list
    pub settings_width: Pixels, // 960: the Settings window, as wide as the screen allows
    pub settings_height: Pixels, // 760: and as tall: every section in the list at once
    pub settings_measure: Pixels, // 680: a Settings page's reading width
    pub field_h: Pixels,     // 34: a text field in a form
    pub prompt_box: Pixels,  // 180: a prompt or instructions box in a Settings editor
    pub viewport_margin: Pixels, // 12: the gap a menu or dialog keeps from the window's edge; past it, it scrolls
    // Controls (`ui/button.rs`): hit areas and the switch's parts.
    pub hit_sm: Pixels,    // 28: an icon button in a dense row (a reply's actions)
    pub hit: Pixels,       // 34: an icon button's square
    pub hit_lg: Pixels,    // 30: the composer's send / stop
    pub button_h: Pixels,  // 30: a labelled button's height
    pub button_sm: Pixels, // 28: a compact labelled button
    pub switch_w: Pixels,  // 36
    pub switch_h: Pixels,  // 20
    pub switch_thumb: Pixels, // 14
    pub rail: Pixels,      // 52: the collapsed sidebar
    pub compact_window: Pixels, // 960: at or under it the sidebar folds to its rail and the Session panel steps aside
    pub edge_fade: Pixels, // 40: the transcript fading out where the composer meets it
    pub scroll_fade: Pixels, // 28: a scroll box's edge fading out where more sits past it (`ui/scroll_cue.rs`)
    pub scroll_thumb: Pixels, // 4: that box's always-on thumb, a thin pill
    pub home_heading: Pixels, // 36: the home screen's heading, Anthropic Sans Display 600
    pub mark_home: Pixels, // 44: the mark above the home screen's greeting
    pub home_name: Pixels, // 56: your name under the home screen's greeting, ended by the burgundy dot
    // The right side's shared chrome (`ui/panel_chrome.rs`). Type: a panel's
    // title 14 semibold, toolbar labels 12 medium, body 13.
    pub title_commands: Pixels, // 272: the title bar's commands field
    pub key_text: Pixels,       // 10.5: a key cap's label
    // Signal spec additions (sections 1 and 2): radii and type, exact.
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub radius_row: Pixels,     // 7: rows, nav items, icon buttons, title chips
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub radius_well: Pixels,    // 9: diff and terminal blocks, the send button
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub radius_bubble: Pixels,  // 14: your message, the palette
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub radius_tag: Pixels,     // 5: inline code, tags, the queued badge
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub text_micro: Pixels,     // 10: kind labels in the wiring
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub text_tiny: Pixels,      // 11: group heads, readouts, mono meta
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub text_small: Pixels,     // 12.5: card bodies, chips, the goal, inline code
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub text_meta: Pixels,      // 11.5: status bar, hints, mono sizes and counts
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub text_ui_plus: Pixels,   // 13.5: the todo list
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub text_lead: Pixels,      // 14: the permission's message
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub code_text: Pixels,      // 12: diffs and terminal output
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub code_line: Pixels,      // 20: a diff's line height
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub term_line: Pixels,      // 19: terminal output's line height
    #[allow(dead_code)] // spec token, taken up by the component steps
    pub arrive_rise: Pixels,    // 4: how far a step rises as it arrives
    pub kv_label: Pixels,       // 62: a key-value grid's label column (the Session card)
    pub diff_gutter: Pixels,    // 34: one line-number column beside a change's rows
    pub panel_header: Pixels,  // 44: every right-side panel's title row
    pub panel_toolbar: Pixels, // 36: the file view's second row
    pub panel_footer: Pixels,  // 32: the file view's status line
    pub tool_btn: Pixels,      // 28: a toolbar button
    #[allow(dead_code)] // in the design tokens; the file view's thumbnails use it
    pub thumb_rail: Pixels, // 112: the thumbnail rail
    // Calm UI pass additions: step activity, consistent leading chevrons,
    // model selector floor, inline code chip padding, Jump-to-latest clearance.
    pub step_indent: Pixels,        // 20: child step rows indentation
    pub step_icon: Pixels,          // 16: aligned step icon column
    pub step_spinner: f32,          // 12: active step spinner arc diameter
    pub step_spinner_stroke: f32,   // 1.5: active step spinner arc stroke
    pub chevron: Pixels,            // 14: uniform leading disclosure chevron
    pub model_name_narrow: Pixels,  // 96: model name cap when side panel is open
    pub model_name_max: Pixels,     // 220: model name cap in full-width composer
    pub code_chip_reach: f32,       // 3.5: horizontal reach of inline code chip paint
    pub code_chip_inset: f32,       // 0.0: extra vertical inset fraction on top of rows()
    pub code_chip_icon_shift: Pixels, // 0.5: left shift for file icon inside chip reach
    pub jump_clearance: Pixels,     // 64: bottom clearance above composer for Jump-to-latest
    // The sidebar, as its mock: New chat's row, a nav row, a chat under its
    // project, the air over a part's head, a row's lead mark, a head's
    // chevron, and the leading of its small text (Inter's normal, ~1.2).
    pub side_new_row: Pixels,    // 34
    pub side_nav_row: Pixels,    // 32
    pub side_nested_row: Pixels, // 28
    pub side_head_above: Pixels, // 14
    pub side_mark: Pixels,       // 13
    pub side_chevron: Pixels,    // 12
    pub side_gear: Pixels,       // 14: Settings at the sidebar's foot
    pub side_branch: Pixels,     // 120: the most a project row's branch takes
    pub side_leading: f32,       // 1.2
    pub lens_open: Pixels,          // 136: the side panel's open view pill
    pub lens_open_narrow: Pixels,   // 104: the open view pill when the panel is tight
    pub lens_closed: Pixels,        // 30: a closed view tab in the Lens
    pub lens_h: Pixels,             // 28: the Lens tab row's height
    pub tree_row: Pixels,           // 22: a file explorer tree row's height, as VS Code's
}

impl Default for Sizes {
    fn default() -> Self {
        Self {
            titlebar: px(40.),
            sidebar: px(299.),
            column: px(680.),
            thinking_max: px(240.),
            row: px(30.),
            menu_row: px(26.),
            menu_width: px(200.),
            session_panel: px(420.),
            card_head: px(38.),
            quiet_line: px(26.),
            thumb_w: px(32.),
            thumb_h: px(20.),
            empty_art: px(160.),
            tool_image: px(360.),
            control: px(26.),
            icon_xs: px(12.),
            icon_sm: px(14.),
            icon: px(16.),
            icon_lg: px(20.),
            composer_max: px(240.),
            composer_radius: px(4.),
            composer_width: px(640.),
            composer_line: px(46.),
            palette: px(560.),
            hairline: px(1.),
            line_height_chat: 23. / 15.,
            chat_text: px(15.),
            greeting: px(32.),
            statusbar: px(26.),
            figure: px(28.),
            panel_in_ms: 280,
            pop_in_ms: 120,
            stagger_ms: 18,
            edge_draw_ms: 120,
            window_in_ms: 200,
            window_out_ms: 120,
            menu_out_ms: 140,
            panel_out_ms: 200,
            toast_in_ms: 200,
            tap_ms: 100,
            cool_ms: 900,
            opening_ms: 900,
            opening_stagger_ms: 50,
            opening_flight_ms: 420,
            ribbon: px(18.),
            inbox_width: px(400.),
            bench_label: px(52.),
            bench_value: px(64.),
            edge_bar: px(3.),
            remote_menu: px(288.),
            terminal_text: px(13.),
            terminal_min: px(280.),
            doc_text: px(15.),
            doc_title: px(28.),
            line_height_doc: 1.65,
            doc_pane: px(460.),
            chat_min: px(400.),
            doc_measure: px(680.),
            rules_list: px(340.),
            project_rail: px(340.),
            editor: px(420.),
            composer_clearance: px(150.),
            notice_w: px(520.),
            attach_thumb: px(28.),
            attach_chip: px(220.),
            design_menu: px(340.),
            design_menu_list: px(400.),
            attach_tile: px(108.),
            popover_list: px(300.),
            completion_width: px(460.),
            settings_nav: px(216.),
            settings_width: px(960.),
            settings_height: px(760.),
            settings_measure: px(680.),
            field_h: px(34.),
            prompt_box: px(180.),
            viewport_margin: px(12.),
            hit_sm: px(28.),
            hit: px(34.),
            hit_lg: px(30.),
            button_h: px(30.),
            button_sm: px(28.),
            switch_w: px(36.),
            switch_h: px(20.),
            switch_thumb: px(14.),
            rail: px(52.),
            compact_window: px(960.),
            edge_fade: px(40.),
            scroll_fade: px(28.),
            scroll_thumb: px(4.),
            home_heading: px(36.),
            mark_home: px(44.),
            home_name: px(56.),
            title_commands: px(272.),
            key_text: px(10.5),
            radius_row: px(7.),
            radius_well: px(9.),
            radius_bubble: px(14.),
            radius_tag: px(5.),
            text_micro: px(10.),
            text_tiny: px(11.),
            text_small: px(12.5),
            text_meta: px(11.5),
            text_ui_plus: px(13.5),
            text_lead: px(14.),
            code_text: px(12.),
            code_line: px(20.),
            term_line: px(19.),
            arrive_rise: px(4.),
            kv_label: px(62.),
            diff_gutter: px(34.),
            panel_header: px(44.),
            panel_toolbar: px(36.),
            panel_footer: px(32.),
            tool_btn: px(28.),
            thumb_rail: px(112.),
            step_indent: px(20.),
            step_icon: px(16.),
            step_spinner: 12.,
            step_spinner_stroke: 1.5,
            chevron: px(14.),
            model_name_narrow: px(96.),
            model_name_max: px(220.),
            code_chip_reach: 3.5,
            code_chip_inset: 0.0,
            code_chip_icon_shift: px(0.5),
            jump_clearance: px(64.),
            side_new_row: px(34.),
            side_nav_row: px(32.),
            side_nested_row: px(28.),
            side_head_above: px(14.),
            side_mark: px(13.),
            side_chevron: px(12.),
            side_gear: px(14.),
            side_branch: px(120.),
            side_leading: 1.2,
            lens_open: px(136.),
            lens_open_narrow: px(104.),
            lens_closed: px(30.),
            lens_h: px(28.),
            tree_row: px(22.),
        }
    }
}

/// Centralized animation durations and motion parameters so no inline `ms`
/// literals appear in UI views.
#[derive(Clone, Copy)]
pub struct MotionTokens {
    // Step activity view timings
    pub step_spinner_ms: u64,
    pub step_shimmer_ms: u64,
    pub step_done_fade_ms: u64,
    pub step_row_stagger_ms: u64,
    pub step_row_stagger_cap: usize,
    pub step_expand_ms: u64,
    pub step_chevron_ms: u64,
    pub step_expand_fade_start: f32,
    pub step_hover_ms: u64,
    pub reduced_fade_ms: u64,
    // Shared view timings
    pub flash_ms: u64,
    pub pulse_ms: u64,
    pub spin_ms: u64,
    pub doc_pulse_ms: u64,
    pub skeleton_ms: u64,
    pub cursor_blink_ms: u64,
    pub browser_pulse_ms: u64,
    pub onboard_pulse_ms: u64,
    pub onboard_swap_ms: u64,
    pub onboard_loop_ms: u64,
    pub double_click_ms: u64,
    // Text that writes itself in (`ui/reveal.rs`)
    /// A new character's fade from `reveal_start_opacity` to whole.
    pub reveal_fade_ms: u64,
    pub reveal_start_opacity: f32,
    /// The slowest a reply writes in, in characters a second.
    pub reveal_cps: f32,
    /// The furthest the shown text may lag what has arrived.
    pub reveal_lag_ms: u64,
    /// Your sent message rising into place.
    pub reveal_send_ms: u64,
    // Things popping in while KodAct works (`ui/pop.rs`)
    /// A step, a result card or a chip arriving with a gentle spring.
    pub pop_ms: u64,
    /// How far it rises as it arrives.
    pub pop_rise_px: f32,
    /// How long a chip on the working line stays, arrival and leaving included.
    pub chip_life_ms: u64,
    /// The most chips on the working line at once.
    pub chip_max: usize,
    /// The working line's words changing: the old rise away, the new rise in.
    pub swap_ms: u64,
}

impl MotionTokens {
    pub const DEFAULT_SPIN_MS: u64 = 900;
    pub const ONBOARD_SLIDE_MS: u64 = 520;
    pub const ONBOARD_STRIKE_MS: u64 = 700;
    pub const SAVE_DEBOUNCE_MS: u64 = 500;
}

impl Default for MotionTokens {
    fn default() -> Self {
        Self {
            step_spinner_ms: 900,
            step_shimmer_ms: 1600,
            step_done_fade_ms: 120,
            step_row_stagger_ms: 30,
            step_row_stagger_cap: 5,
            step_expand_ms: 180,
            step_chevron_ms: 140,
            step_expand_fade_start: 0.6,
            step_hover_ms: 80,
            reduced_fade_ms: 100,
            flash_ms: 1600,
            pulse_ms: 1000,
            spin_ms: Self::DEFAULT_SPIN_MS,
            doc_pulse_ms: 1200,
            skeleton_ms: 1500,
            cursor_blink_ms: 1000,
            browser_pulse_ms: 1100,
            onboard_pulse_ms: 2400,
            onboard_swap_ms: 260,
            onboard_loop_ms: 4200,
            double_click_ms: 700,
            reveal_fade_ms: 180,
            reveal_start_opacity: 0.35,
            reveal_cps: 90.,
            reveal_lag_ms: 300,
            reveal_send_ms: 220,
            pop_ms: 280,
            pop_rise_px: 6.,
            chip_life_ms: 2600,
            chip_max: 2,
            swap_ms: 200,
        }
    }
}

pub fn init(cx: &mut App) {
    cx.set_global(Theme::light());
}

pub trait ActiveTheme {
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        self.global::<Theme>()
    }
}

// ---------- Primitives (styled Divs you compose into components) ----------

/// Root window container: canvas, sans font, default UI text.
pub fn app_root(t: &Theme) -> Div {
    div()
        .size_full()
        .bg(t.colors.canvas)
        .text_color(t.colors.text)
        .font_family(t.font_sans.clone())
        // As the mock's body: Inter's straight-sided figures and single-storey
        // forms (cv11, ss01), and tabular numbers so counts and times line up.
        .font_features(gpui::FontFeatures(std::sync::Arc::new(vec![
            ("cv11".into(), 1),
            ("ss01".into(), 1),
            ("tnum".into(), 1),
        ])))
        .text_size(t.text.body_sm)
}

/// White card on canvas: hairline border, 12px radius, no shadow.
/// A selected row (a chat, a section, a project).
pub fn selected<E: Styled>(t: &Theme, e: E) -> E {
    // Raised a step (Signal): the selected ground, light along its top edge
    // and a hairline round it, as a card lifts. Neutral: the accent stays
    // for the action.
    e.font_weight(FontWeight::MEDIUM)
        .bg(t.extra.selected)
        .shadow(vec![t.top_light(), t.hairline_ring()])
}

pub fn card(t: &Theme) -> Div {
    div()
        .bg(t.colors.surface)
        .border_1()
        .border_color(t.colors.border)
        .rounded(t.radius.card)
        .p(t.space.xl)
}

/// A labelled button as a plain `Div`, for callers that add their own id and
/// click: the same paint and shape as `ui::button::Button`, so there is one
/// button system. Prefer `Button` for new code (it also takes keyboard focus).
fn styled_button(t: &Theme, variant: crate::ui::button::Variant, label: SharedString) -> Div {
    let p = variant.paint(t);
    let hover = p.hover_bg;
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(t.space.tight)
        .h(t.size.button_h)
        .px(px(16.))
        .rounded(t.radius.pill)
        .border_1()
        .border_color(p.border.unwrap_or(t.colors.surface.opacity(0.)))
        .text_color(p.fg)
        .text_size(t.text.body_sm)
        .when(
            matches!(
                variant,
                crate::ui::button::Variant::Primary | crate::ui::button::Variant::Danger
            ),
            |d| d.font_weight(FontWeight::SEMIBOLD),
        )
        .whitespace_nowrap()
        .cursor_pointer()
        .map(|d| {
            // The same face and lift as `ui::button::Button`.
            if variant.filled() {
                let face = t.button_face(hover);
                d.bg(t.button_face(p.bg))
                    .shadow(t.elevation_button())
                    .hover(move |s| s.bg(face))
            } else if variant.raised() {
                d.bg(p.bg)
                    .shadow(t.elevation_button())
                    .hover(move |s| s.bg(hover))
            } else {
                d.bg(p.bg).hover(move |s| s.bg(hover))
            }
        })
        .child(label)
}

/// The one filled action per surface: the ink pill.
pub fn primary_button(t: &Theme, label: impl Into<SharedString>) -> Div {
    styled_button(t, crate::ui::button::Variant::Primary, label.into())
}

/// A destructive confirm (Delete): the danger fill, a shade deeper on hover.
pub fn danger_button(t: &Theme, label: impl Into<SharedString>) -> Div {
    styled_button(t, crate::ui::button::Variant::Danger, label.into())
}

/// Secondary action: a bordered surface button (Allow once, Save, Cancel).
pub fn ghost_button(t: &Theme, label: impl Into<SharedString>) -> Div {
    styled_button(t, crate::ui::button::Variant::Secondary, label.into())
}

/// Tertiary action: no fill until hover.
pub fn text_button(t: &Theme, label: impl Into<SharedString>) -> Div {
    styled_button(t, crate::ui::button::Variant::Ghost, label.into())
        .text_color(t.colors.text_muted)
}

/// A section's small label ("Recent runs", "Knowledge"): sentence case,
/// muted, the medium cut. Never uppercase, and never above a heading.
pub fn section_label(t: &Theme, text: &str) -> Div {
    div()
        .text_size(t.text.caption)
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.colors.text_muted)
        .child(text.to_string())
}

/// Status / tag pill.
pub fn pill(t: &Theme, bg: Hsla, fg: Hsla, label: impl Into<SharedString>) -> Div {
    div()
        .px(t.space.sm)
        .py(px(2.))
        .rounded(t.radius.pill)
        .bg(bg)
        .text_color(fg)
        .text_size(t.text.caption)
        .font_weight(FontWeight::MEDIUM)
        .child(label.into())
}

/// A divider: a hairline with slightly rounded ends, inset from its
/// container's sides so the ends show. Every straight line uses
/// `radius.line`; borders around a box are the only square lines.
pub fn rule(t: &Theme) -> Div {
    div()
        .flex_none()
        .h(t.size.hairline)
        .mx(t.space.sm)
        .rounded(t.radius.line)
        .bg(t.colors.border)
}

/// The upright divider between controls in a row.
pub fn vrule(t: &Theme) -> Div {
    div()
        .flex_none()
        .w(t.size.hairline)
        .rounded(t.radius.line)
        .bg(t.colors.border)
}

/// The tallest a menu or dialog may grow when its top sits `top` below the
/// window's top: the window's height less that and a margin. Past it, the
/// surface scrolls (`fit_window`).
pub fn fit_height(window: &gpui::Window, t: &Theme, top: Pixels) -> Pixels {
    (window.viewport_size().height - top - t.size.viewport_margin).max(t.size.row * 3.)
}

/// Cap a menu or dialog at the window's height (from `top` down) and let it
/// scroll past that, so a short window never cuts it off. A fixed cap
/// (`cap`) still applies when the window is taller.
pub fn fit_window(
    el: gpui::Stateful<Div>,
    window: &gpui::Window,
    t: &Theme,
    top: Pixels,
    cap: Option<Pixels>,
) -> gpui::Stateful<Div> {
    let fit = fit_height(window, t, top);
    el.max_h(cap.map_or(fit, |c| c.min(fit)))
        .overflow_y_scroll()
}

/// Floating surface: menus, command palette, model picker.
pub fn popover(t: &Theme) -> Div {
    div()
        .bg(t.colors.surface)
        .border_1()
        .border_color(t.colors.border)
        .rounded(t.radius.card)
        .p(t.space.xs)
        .shadow(t.elevation_popover())
}

/// One row of a menu or a popover list: `menu_row` tall, rounded like every
/// row (`radius.button`), quiet until hovered; a chosen item sits on the
/// neutral wash (`selected`), with an ink check set by the caller.
pub fn menu_row(
    t: &Theme,
    id: impl Into<gpui::ElementId>,
    selected_item: bool,
) -> gpui::Stateful<Div> {
    let hover = t.colors.hover;
    let row = div()
        .id(id)
        .flex()
        .items_center()
        .gap(t.space.md)
        .h(t.size.menu_row)
        .px(t.space.snug)
        .rounded(t.radius.button)
        .cursor_pointer()
        .map(crate::ui::button::press)
        .whitespace_nowrap()
        .text_size(t.text.body_sm)
        .text_color(t.colors.text);
    if selected_item {
        selected(t, row)
    } else {
        row.hover(move |d| d.bg(hover))
    }
}

/// Centralized easing curves so views never hardcode cubic-bezier parameters.
pub mod easing {
    /// A CSS `cubic-bezier(x1, y1, x2, y2)` at normalized time `k` (`0..=1`).
    pub fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, k: f32) -> f32 {
        let k = k.clamp(0., 1.);
        let at = |a: f32, b: f32, t: f32| {
            let u = 1. - t;
            3. * u * u * t * a + 3. * u * t * t * b + t * t * t
        };
        let slope = |a: f32, b: f32, t: f32| {
            let u = 1. - t;
            3. * u * u * a + 6. * u * t * (b - a) + 3. * t * t * (1. - b)
        };
        let mut t = k;
        for _ in 0..5 {
            let d = slope(x1, x2, t);
            if d.abs() < 1e-6 {
                break;
            }
            t = (t - (at(x1, x2, t) - k) / d).clamp(0., 1.);
        }
        if (at(x1, x2, t) - k).abs() > 1e-4 {
            let (mut lo, mut hi) = (0_f32, 1_f32);
            for _ in 0..30 {
                t = (lo + hi) / 2.;
                if at(x1, x2, t) < k {
                    lo = t;
                } else {
                    hi = t;
                }
            }
        }
        at(y1, y2, t)
    }

    /// A gentle spring: out past whole by about 3%, then back (ease-out-back).
    pub fn spring(k: f32) -> f32 {
        let k = k.clamp(0., 1.);
        let c1 = 1.0;
        let c3 = c1 + 1.;
        1. + c3 * (k - 1.).powi(3) + c1 * (k - 1.).powi(2)
    }

    /// Out quintic deceleration (`ease_out`).
    pub fn ease_out(k: f32) -> f32 {
        1. - (1. - k.clamp(0., 1.)).powi(5)
    }

    /// Cubic in-out for panel slides and folds.
    pub fn ease_move(k: f32) -> f32 {
        let k = k.clamp(0., 1.);
        if k < 0.5 {
            4. * k * k * k
        } else {
            1. - (-2. * k + 2.).powi(3) / 2.
        }
    }

    /// Standard CSS `ease-in-out` (`cubic-bezier(0.42, 0, 0.58, 1)`).
    pub fn ease_in_out(k: f32) -> f32 {
        bezier(0.42, 0.0, 0.58, 1.0, k)
    }

    /// Step group expand/collapse deceleration (`cubic-bezier(0.2, 0, 0, 1)`).
    pub fn step_expand(k: f32) -> f32 {
        bezier(0.2, 0.0, 0.0, 1.0, k)
    }
}

#[cfg(test)]
mod look_tests {
    use super::*;

    #[test]
    fn any_saved_theme_reads_as_the_one_look() {
        // Themes saved before there was one look come back as it.
        for id in ["calm", "terracotta", "premium", "ink", "neon"] {
            assert_eq!(Look::from_id(id), Some(Look::Calm));
        }
        assert_eq!(Look::default(), Look::Calm);
        // Calm laid over the base changes nothing: one source of its values.
        for dark in [false, true] {
            let (a, b) = (
                Theme::of(Look::Calm, dark),
                if dark { Theme::dark() } else { Theme::light() },
            );
            for (x, y) in [
                (a.extra.stage, b.extra.stage),
                (a.extra.accent, b.extra.accent),
                (a.colors.primary, b.colors.primary),
                (a.extra.mark_top, b.extra.mark_top),
                (a.extra.page_ink, b.extra.page_ink),
                (a.colors.surface, b.colors.surface),
            ] {
                assert_eq!(x.to_rgb(), y.to_rgb());
            }
        }
    }
}

#[cfg(test)]
mod signal_spec {
    //! The Signal spec's section 1 and 2 values (DESIGN spec v2), held
    //! exactly, in both themes. Where the app departs from the spec, the
    //! departure is named in `departs_from_the_spec_only_where_reported`.
    use super::*;

    fn rgba8(c: Hsla) -> (u8, u8, u8, u16) {
        let r = c.to_rgb();
        let b = |v: f32| (v * 255.).round() as u8;
        (b(r.r), b(r.g), b(r.b), (r.a * 1000.).round() as u16)
    }
    fn solid(c: Hsla) -> u32 {
        let (r, g, b, _) = rgba8(c);
        ((r as u32) << 16) | ((g as u32) << 8) | b as u32
    }
    fn alpha(c: Hsla) -> f32 {
        (c.to_rgb().a * 1000.).round() / 1000.
    }

    #[test]
    fn surfaces_inks_and_signal_are_the_specs() {
        for (dark, want) in [
            (true, [0x000000, 0x000000, 0x000000, 0x111111, 0x1d1d1d, 0x000000, 0xf5f5f5, 0xf5f5f5, 0xa1a1a1, 0xa1a1a1, 0xc44673, 0x861f43, 0xfff7ef, 0x9fd39a, 0xff8a7a]),
            (false, [0xfcfcfc, 0xfafafa, 0xfcfcfc, 0xffffff, 0xffffff, 0xf4f4f5, 0x18181b, 0x18181b, 0x696972, 0x6a6a73, 0x7a1f3d, 0x7a1f3d, 0xf08a1c, 0x2f6b2b, 0xb82a1a]),
        ] {
            let t = Theme::of(Look::Calm, dark);
            let (c, e) = (&t.colors, &t.extra);
            let got = [e.chrome, e.pane, e.stage, c.surface, e.selected, e.sunk, c.text_strong, c.text, c.text_muted, c.text_subtle, e.accent, e.accent_fill, e.white_hot, e.success, e.danger];
            for (i, (g, w)) in got.iter().zip(want).enumerate() {
                assert_eq!(solid(*g), w, "token {i}, dark {dark}");
            }
            assert_eq!(solid(t.code.removed), if dark { 0xf0928a } else { 0xa8322a });
        }
    }

    #[test]
    fn washes_lines_and_derived_colours_are_the_specs() {
        for dark in [true, false] {
            let t = Theme::of(Look::Calm, dark);
            let (c, e) = (&t.colors, &t.extra);
            assert_eq!(alpha(c.hover), 0.035);
            assert_eq!(alpha(e.press), 0.06);
            assert_eq!(alpha(e.key_line), if dark { 0.11 } else { 0.12 });
            assert_eq!(alpha(e.line3), if dark { 0.18 } else { 0.2 });
            assert_eq!(alpha(t.top_light().color), if dark { 0.045 } else { 0.9 });
            assert_eq!(rgba8(e.ember_wash), if dark { (233, 163, 92, 100) } else { (168, 90, 18, 90) });
            assert_eq!(rgba8(e.diff_add), if dark { (159, 211, 154, 90) } else { (47, 107, 43, 90) });
            assert_eq!(rgba8(e.diff_del), if dark { (240, 146, 138, 90) } else { (168, 50, 42, 90) });
            assert_eq!(e.code_inline_fg, t.colors.text_body, "inline code takes the body's ink");
            assert_eq!(e.code_inline_bg.s, 0., "inline code's pill is neutral");
            assert_eq!(solid(e.perm_bar), if dark { 0x000000 } else { 0xfcfcfc });
            assert_eq!(rgba8(t.waiting_edge()), if dark { (207, 155, 208, 450) } else { (122, 61, 120, 450) });
            assert_eq!(rgba8(e.composer_running), if dark { (237, 179, 120, 421) } else { (137, 74, 15, 428) });
            assert_eq!(solid(e.callout_bg), if dark { 0x111111 } else { 0xffffff });
            assert_eq!(solid(e.reply_link), if dark { 0xf5f5f5 } else { 0x18181b });
            assert_eq!((solid(e.close_hover), solid(e.on_fill)), (0xc42b1c, if dark { 0xf5f5f5 } else { 0xffffff }));
        }
    }

    #[test]
    fn radii_type_and_motion_are_the_specs() {
        let t = Theme::of(Look::Calm, true);
        let (r, z, m) = (&t.radius, &t.size, &t.motion);
        let f = |p: Pixels| f32::from(p);
        assert_eq!([f(r.card), f(z.composer_radius), f(z.radius_bubble), f(z.radius_well), f(r.button), f(z.radius_row), f(z.radius_tag), f(r.small)], [12., 12., 14., 9., 8., 7., 5., 4.]);
        assert!(f(r.pill) >= 999.);
        assert_eq!([f(t.text.body_sm), f(z.chat_text), f(z.text_small), f(z.code_text), f(z.text_meta), f(z.key_text), f(z.text_tiny), f(z.text_micro), f(z.text_ui_plus), f(z.text_lead)], [13., 15., 12.5, 12., 11.5, 10.5, 11., 10., 13.5, 14.]);
        assert_eq!(f(z.chat_text) * z.line_height_chat, 23.);
        assert_eq!([f(z.code_line), f(z.term_line), f(z.arrive_rise)], [20., 19., 4.]);
        assert_eq!((z.pop_in_ms, t.motion_ms, z.panel_in_ms), (120, 200, 280));
        // Signal, live: press feedback and the cooling (D4).
        assert_eq!((z.tap_ms, z.cool_ms), (100, 900));
        assert_eq!((z.opening_ms, z.opening_stagger_ms, z.opening_flight_ms), (900, 50, 420));
        assert_eq!([f(z.ribbon), f(z.inbox_width), f(z.bench_label), f(z.bench_value)], [18., 400., 52., 64.]);
        assert_eq!(
            [
                f(z.step_indent),
                f(z.step_icon),
                z.step_spinner,
                z.step_spinner_stroke,
                f(z.chevron),
                f(z.jump_clearance),
            ],
            [20., 16., 12., 1.5, 14., 64.]
        );
        assert_eq!(
            (
                m.step_spinner_ms,
                m.step_shimmer_ms,
                m.step_done_fade_ms,
                m.step_row_stagger_ms,
                m.step_row_stagger_cap,
                m.step_expand_ms,
                m.step_chevron_ms,
                m.step_hover_ms,
                m.reduced_fade_ms,
            ),
            (900, 1600, 120, 30, 5, 180, 140, 80, 100)
        );
    }

    #[test]
    fn the_users_three_spec_choices_hold() {
        // The three values once held off the spec by palette_check's floors:
        // the user chose the spec's (the floors now allow them).
        let d = Theme::of(Look::Calm, true);
        let l = Theme::of(Look::Calm, false);
        assert_eq!(alpha(d.colors.border), 0.08);
        assert_eq!(alpha(l.colors.border), 0.075);
        assert_eq!(solid(l.extra.ember), 0xa85a12);
        assert_eq!(solid(d.extra.ember), 0xe9a35c);
        assert_eq!(rgba8(d.extra.accent_soft), (196, 70, 115, 140));
        assert_eq!(solid(l.extra.accent_soft), 0xf3dde3);
    }
}
