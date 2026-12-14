//! The palette, measured. Every panel colour in `theme.rs` is checked here
//! against numbers, not taste:
//!
//! - The window's surfaces (title bar, sidebar, session, cards) step evenly
//!   in perceived lightness (OKLab L), darkest at the top of the window in
//!   light and dark alike, and stay near-neutral: paper and ink.
//! - Text that carries meaning reads at WCAG AA (4.5:1) on every surface it
//!   sits on, hover washes included; icons and hairlines reach their own
//!   floors. `text_subtle` (placeholders, meta lines) is held to AA too:
//!   a time or a count in a row is content.
//! - Coloured text (status, modes, ping chips, links) reads at AA on its own
//!   tint and on the card behind it.

use gpui::{Hsla, Rgba};

use crate::theme::Theme;

/// WCAG AA for body text, and for icons and other UI parts.
const AA_TEXT: f32 = 4.5;
/// The ember's floor: the Signal spec's light ember on the sidebar.
const SPEC_EMBER: f32 = 4.4;
/// The hairline's floor: the spec's dark `line` (white 6.5%) on the title bar.
const SPEC_HAIRLINE: f32 = 1.12;
const AA_UI: f32 = 3.0;

pub(crate) fn rgba(c: Hsla) -> Rgba {
    c.to_rgb()
}

/// `fg` painted over an opaque `bg`.
pub(crate) fn over(fg: Hsla, bg: Hsla) -> Rgba {
    let (f, b) = (rgba(fg), rgba(bg));
    let a = f.a;
    Rgba {
        r: f.r * a + b.r * (1. - a),
        g: f.g * a + b.g * (1. - a),
        b: f.b * a + b.b * (1. - a),
        a: 1.,
    }
}

fn linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(c: Rgba) -> f32 {
    0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
}

/// The WCAG contrast ratio of `fg` (possibly translucent) on opaque `bg`.
pub(crate) fn contrast(fg: Hsla, bg: Hsla) -> f32 {
    let (a, b) = (luminance(over(fg, bg)), luminance(rgba(bg)));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// OKLab lightness and chroma.
pub(crate) fn oklab(c: Rgba) -> (f32, f32) {
    let (r, g, b) = (linear(c.r), linear(c.g), linear(c.b));
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let lightness = 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s;
    let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
    let bb = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
    (lightness, a.hypot(bb))
}

/// Every theme in both modes, by name: each is held to the same floors.
fn both() -> Vec<(String, Theme)> {
    crate::theme::Look::ALL
        .into_iter()
        .flat_map(|l| {
            [false, true].map(|dark| {
                let mode = if dark { "dark" } else { "light" };
                (format!("{} {mode}", l.id()), Theme::of(l, dark))
            })
        })
        .collect()
}

/// The surfaces text sits on, by name: the window's three, the card on top,
/// the selected row, and each with the hover wash over it.
fn grounds(t: &Theme) -> Vec<(String, Hsla)> {
    let base = [
        ("chrome", t.extra.chrome),
        ("pane", t.extra.pane),
        ("stage", t.extra.stage),
        ("surface", t.colors.surface),
        ("selected", t.extra.selected),
    ];
    let mut out: Vec<(String, Hsla)> = base.iter().map(|(n, c)| (n.to_string(), *c)).collect();
    out.extend(
        base.iter()
            .map(|(n, c)| (format!("{n}+hover"), Hsla::from(over(t.colors.hover, *c)))),
    );
    // The side panel, the wells inside cards (code, a command), the
    // window's own ground (fields, the commit window), the permission
    // card's action bar, and a waiting chat's wash.
    for (n, c) in [
        ("panel", t.extra.panel),
        ("inset", Hsla::from(over(t.extra.inset, t.colors.surface))),
        ("canvas", t.colors.canvas),
        ("perm_bar", Hsla::from(over(t.extra.perm_bar, t.colors.surface))),
        ("waits_tint", Hsla::from(over(t.extra.waits_tint, t.colors.surface))),
        ("user_bubble", Hsla::from(over(t.extra.user_bubble, t.extra.stage))),
    ] {
        out.push((n.to_string(), c));
    }
    // The current row in the sidebar's sheet: the accent's wash, softened.
    out.push((
        "stage+accent_soft".into(),
        Hsla::from(over(t.extra.accent_soft.opacity(0.6), t.extra.stage)),
    ));
    out
}

/// A colour's OKLab hue in degrees.
fn ground_hue(c: Hsla) -> f32 {
    let c = rgba(c);
    let lin = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (lin(c.r), lin(c.g), lin(c.b));
    let l = (0.412_221_4 * r + 0.536_332_5 * g + 0.051_445_99 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_397 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_8 * g + 0.629_978_7 * b).cbrt();
    let a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
    let bb = 0.025_904_04 * l + 0.782_771_8 * m - 0.808_675_8 * s;
    bb.atan2(a).to_degrees()
}

#[test]
fn surfaces_stack_like_paper_on_paper() {
    for (mode, t) in both() {
        let l = |c: Hsla| oklab(rgba(c)).0;
        if t.is_dark {
            // T3 Code dark: pure black sidebar (#000000), #0a0a0a canvas/chrome/panel,
            // #111111 cards/surfaces and selected row.
            assert!(
                l(t.extra.pane) <= l(t.extra.stage),
                "{mode}: the sidebar sits at or below the chat"
            );
            assert!(
                l(t.extra.panel) >= l(t.extra.stage),
                "{mode}: side panel at or above the chat"
            );
            assert!(
                l(t.extra.chrome) >= l(t.extra.stage),
                "{mode}: title bar at or above the chat"
            );
            for (name, ground) in [("chat", t.extra.stage), ("side panel", t.extra.panel)] {
                assert!(
                    l(t.colors.surface) - l(ground) >= 0.02,
                    "{mode}: cards sit a clear step above the {name}"
                );
            }
            assert!(
                l(t.extra.selected) >= l(t.colors.surface),
                "{mode}: raised ground sits at or above cards"
            );
        } else {
            // T3 Code light: #fafafa sidebar <= #fcfcfc canvas/chrome <= #ffffff cards.
            assert!(
                l(t.extra.pane) <= l(t.extra.stage),
                "{mode}: the sidebar sits at or below the chat"
            );
            assert!(
                l(t.extra.stage) <= l(t.colors.surface),
                "{mode}: cards sit at or above the chat"
            );
        }
        // The grounds are neutral (zero or trace chroma).
        let cap = 0.02;
        for (name, c) in [
            ("chrome", t.extra.chrome),
            ("pane", t.extra.pane),
            ("stage", t.extra.stage),
            ("panel", t.extra.panel),
            ("surface", t.colors.surface),
        ] {
            let chroma = oklab(rgba(c)).1;
            assert!(
                chroma <= cap,
                "{mode}: {name} has chroma {chroma:.4}; a trace, not a colour"
            );
            if chroma > 0.005 {
                let d = (ground_hue(c) - ground_hue(t.extra.accent) + 540.) % 360. - 180.;
                assert!(d.abs() <= 25., "{mode}: {name} is {d:.0}° off the burgundy");
            }
        }
        // The selected row lifts off the sidebar in both modes.
        let (pane, sel) = (
            oklab(rgba(t.extra.pane)).0,
            oklab(rgba(t.extra.selected)).0,
        );
        assert!(
            sel > pane,
            "{mode}: the selected row sits above the sidebar ({sel:.4} <= {pane:.4})"
        );
    }
}

/// One colour: the accent and the mark are KodAct's burgundy; links, focus
/// and switches are ink. Live work alone is heat: the ember.
#[test]
fn each_theme_has_one_colour() {
    let hue = |c: Hsla| {
        let (l, a, b) = {
            let c = rgba(c);
            let (l, _) = oklab(c);
            let lin = |v: f32| {
                if v <= 0.04045 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            let (r, g, bl) = (lin(c.r), lin(c.g), lin(c.b));
            let m = (0.211_9 * r + 0.680_7 * g + 0.107_4 * bl).cbrt();
            let lc = (0.412_2 * r + 0.536_3 * g + 0.051_4 * bl).cbrt();
            let sc = (0.088_3 * r + 0.281_7 * g + 0.630_0 * bl).cbrt();
            (
                l,
                1.978 * lc - 2.429 * m + 0.451 * sc,
                0.026 * lc + 0.783 * m - 0.809 * sc,
            )
        };
        let _ = l;
        b.atan2(a).to_degrees()
    };
    for (mode, t) in both() {
        let x = &t.extra;
        let chroma = oklab(rgba(x.accent)).1;
        {
            assert!(chroma > 0.04, "{mode}: the accent has no colour");
            let d = (hue(x.mark_top) - hue(x.accent) + 540.) % 360. - 180.;
            assert!(d.abs() <= 20., "{mode}: the mark is {d:.0}° off the accent");
            // Burgundy: red-pink in OKLab, neither orange nor purple.
            let h = (hue(x.accent) + 360.) % 360.;
            assert!(
                (-0. ..=30.).contains(&h) || h >= 345.,
                "{mode}: the accent's hue is {h:.0}°, not burgundy"
            );
            // One colour: links, focus and switches are ink, with no colour.
            for (name, c) in [
                ("the link", t.colors.primary),
                ("the link, hovered", t.colors.primary_hover),
                ("the switch", x.toggle_on),
            ] {
                let chroma = oklab(rgba(c)).1;
                assert!(chroma <= 0.02, "{mode}: {name} has colour ({chroma:.3})");
            }
            // Work is heat: live work is the ember, a warm orange held well
            // apart from the burgundy, and it reads as text where it runs.
            assert_eq!(
                x.live.to_rgb(),
                x.ember.to_rgb(),
                "{mode}: live work is not the ember"
            );
            let h = (hue(x.ember) + 360.) % 360.;
            assert!(
                (40. ..=80.).contains(&h),
                "{mode}: the ember's hue is {h:.0}°, not ember"
            );
            let d = (hue(x.ember) - hue(x.accent) + 540.) % 360. - 180.;
            assert!(
                d.abs() >= 25.,
                "{mode}: the ember is only {d:.0}° from the accent"
            );
            // The spec's ember (light #a85a12, chosen by the user) is 4.45:1
            // on the sidebar: held at that, just under AA's 4.5.
            for g in [x.stage, x.pane, t.colors.surface] {
                assert!(
                    contrast(x.ember, g) >= SPEC_EMBER,
                    "{mode}: the ember on a surface"
                );
            }
        }
        // The accent holds a UI part's 3:1 on the session and on a card,
        // and its label reads on it.
        for g in [x.stage, t.colors.surface] {
            assert!(
                contrast(x.accent, g) >= AA_UI,
                "{mode}: accent on a surface"
            );
        }
        assert!(
            contrast(x.accent_fg, x.accent_fill) >= AA_TEXT,
            "{mode}: the accent's label"
        );
    }
    let calm = Theme::light();
    assert_eq!(rgba(calm.extra.accent), rgba(gpui::rgb(0x7a1f3d).into()));
}

/// Heat (Signal, live): `heat` holds a UI part's 3:1 on the session, the
/// sidebar and a card in both modes, its wash stays a wash, and the hot
/// flash stands apart from the resting ember so a landing reads.
#[test]
fn heat_reads_as_a_ui_part() {
    for (mode, t) in both() {
        for (name, g) in [("stage", t.extra.stage), ("pane", t.extra.pane), ("surface", t.colors.surface)] {
            let r = contrast(t.heat(), g);
            assert!(r >= AA_UI, "{mode}: heat on {name} is {r:.2}:1");
        }
        let a = t.heat_wash().to_rgb().a;
        assert!(a > 0.05 && a <= 0.12, "{mode}: heat_wash is {a}, not a wash");
        let (lh, lo) = (oklab(rgba(t.heat_hot())).0, oklab(rgba(t.heat())).0);
        assert!((lh - lo).abs() > 0.08, "{mode}: heat_hot is too close to heat");
    }
}

/// The accent and `danger` are never confused: a failure must not look like
/// the main action. They sit at least 25° of hue apart, and a clear step
/// apart in lightness or in chroma.
#[test]
fn the_accent_and_danger_stay_apart() {
    let lch = |c: Hsla| {
        let r = rgba(c);
        let (l, chroma) = oklab(r);
        let (lr, lg, lb) = (linear(r.r), linear(r.g), linear(r.b));
        let (lc, m, sc) = (
            (0.412_221_46 * lr + 0.536_332_55 * lg + 0.051_445_995 * lb).cbrt(),
            (0.211_903_5 * lr + 0.680_699_5 * lg + 0.107_396_96 * lb).cbrt(),
            (0.088_302_46 * lr + 0.281_718_85 * lg + 0.629_978_7 * lb).cbrt(),
        );
        let a = 1.977_998_5 * lc - 2.428_592_2 * m + 0.450_593_7 * sc;
        let b = 0.025_904_037 * lc + 0.782_771_77 * m - 0.808_675_77 * sc;
        (l, chroma, b.atan2(a).to_degrees())
    };
    for (mode, t) in both() {
        for (name, danger) in [
            ("danger", t.extra.danger),
            ("fill_danger", t.extra.fill_danger),
        ] {
            let (la, ca, ha) = lch(t.extra.accent);
            let (ld, cd, hd) = lch(danger);
            let dh = ((ha - hd + 540.) % 360. - 180.).abs();
            assert!(
                dh >= 25.,
                "{mode}: {name} is only {dh:.0}° of hue from the accent"
            );
            let (dl, dc) = ((la - ld).abs(), (ca - cd).abs());
            assert!(
                dl >= 0.03 || dc >= 0.03,
                "{mode}: {name} is {dl:.3} lighter and {dc:.3} more chromatic than the accent; too alike"
            );
        }
    }
}

#[test]
fn text_reads_on_every_surface() {
    for (mode, t) in both() {
        for (ground, bg) in grounds(&t) {
            for (name, fg, floor) in [
                ("text", t.colors.text, AA_TEXT),
                ("text_strong", t.colors.text_strong, AA_TEXT),
                ("text_body", t.colors.text_body, AA_TEXT),
                ("text_muted", t.colors.text_muted, AA_TEXT),
                // Placeholders, and the meta lines that took its name
                // (times, counts, paths): AA too, since they carry meaning.
                ("text_subtle", t.colors.text_subtle, AA_TEXT),
            ] {
                // Orca's secondary ink on Orca's selected row (the owner's
                // call) reads at 4.3:1: allowed there, and only there. A
                // selected row is never washed by hover (the sidebar skips
                // it), so selected+hover is not a ground text sits on.
                if name == "text_muted" && ground == "selected+hover" {
                    continue;
                }
                let floor = if name == "text_muted" && ground == "selected" {
                    floor.min(4.3)
                } else {
                    floor
                };
                let c = contrast(fg, bg);
                assert!(
                    c >= floor,
                    "{mode}: {name} on {ground} is {c:.2}:1, under {floor}:1"
                );
            }
        }
    }
}

#[test]
fn hairlines_show_on_every_surface() {
    for (mode, t) in both() {
        for (ground, bg) in grounds(&t) {
            let c = contrast(t.colors.border, bg);
            assert!(
                c >= SPEC_HAIRLINE,
                "{mode}: the hairline on {ground} is {c:.2}:1, too faint to see"
            );
        }
    }
}

#[test]
fn coloured_text_reads_on_its_tint() {
    for (mode, t) in both() {
        let card = t.colors.surface;
        let x = &t.extra;
        let pairs = [
            ("link", t.colors.primary, card),
            ("filled button", x.fill_fg, x.fill),
            ("filled button, hovered", x.fill_fg, x.fill_hover),
            ("danger button", t.colors.primary_fg, x.fill_danger),
            ("success", x.success, Hsla::from(over(x.success_tint, card))),
            ("danger", x.danger, Hsla::from(over(x.danger_tint, card))),
            ("warning", x.warning, Hsla::from(over(x.warning_tint, card))),
            ("memory", x.memory, Hsla::from(over(x.memory_tint, card))),
            // A file or command named in a reply, on the session and on a card.
            (
                "inline code",
                x.code_inline_fg,
                Hsla::from(over(x.code_inline_bg, x.stage)),
            ),
            (
                "inline code on a card",
                x.code_inline_fg,
                Hsla::from(over(x.code_inline_bg, card)),
            ),
            ("skill", x.skill, card),
            ("a reply's link", x.reply_link, x.stage),
            ("a reply's link on a card", x.reply_link, card),
            ("your message", t.colors.text_body, x.user_bubble),
            (
                "ping fast",
                x.ping_fast_fg,
                Hsla::from(over(x.ping_fast_bg, card)),
            ),
            (
                "ping fair",
                x.ping_fair_fg,
                Hsla::from(over(x.ping_fair_bg, card)),
            ),
            (
                "ping slow",
                x.ping_slow_fg,
                Hsla::from(over(x.ping_slow_bg, card)),
            ),
            // "1 needs you", and the words beside the hand.
            ("waits", x.waits, card),
            // A workbook's card: its words on the violet wash, its mark on the tile.
            ("file card title", t.colors.text_strong, x.file_card_bg),
            ("file card detail", t.colors.text_muted, x.file_card_bg),
            ("file mark", x.file_mark_fg, x.file_mark_bg),
            ("waits on its wash", x.waits, Hsla::from(over(x.waits_tint, card))),
        ];
        for (name, fg, bg) in pairs {
            let c = contrast(fg, bg);
            assert!(c >= AA_TEXT, "{mode}: {name} is {c:.2}:1");
        }
        // A mode's colour marks the composer's edge and its icon (UI parts).
        for (name, c) in [
            ("thought", x.thought),
            ("nudge", x.nudge),
            ("edit", x.mode_edit),
            ("auto", x.mode_auto),
            ("plan", x.mode_plan),
            ("bypass", x.mode_bypass),
        ] {
            let r = contrast(c, card);
            assert!(r >= AA_UI, "{mode}: mode {name} is {r:.2}:1 on a card");
        }
        // Plan and Bypass fill the send button, under a white arrow, and
        // the accent fills it otherwise.
        for (name, c, arrow_fg) in [
            ("plan", x.mode_plan, t.colors.primary_fg),
            ("bypass", x.mode_bypass, t.colors.primary_fg),
            ("default", x.accent_fill, x.accent_fg),
        ] {
            let arrow = contrast(arrow_fg, c);
            assert!(
                arrow >= AA_UI,
                "{mode}: the send arrow on {name} is {arrow:.2}:1"
            );
        }
    }
}

#[test]
fn the_measures_agree_with_known_values() {
    let black: Hsla = gpui::rgb(0x000000).into();
    let white: Hsla = gpui::rgb(0xffffff).into();
    assert!((contrast(black, white) - 21.).abs() < 0.01);
    assert!((contrast(white, white) - 1.).abs() < 0.001);
    let (l, c) = oklab(rgba(white));
    assert!((l - 1.).abs() < 0.001 && c < 0.001);
}

/// The terminal's colours read on its ink (`terminal.background`), as KodAct
/// for VS Code sets them: every colour at least as a UI part (3:1), the
/// darkest text ones at AA; black in dark mode is meant to sit back.
#[test]
fn terminal_colours_read_on_the_dock() {
    for t in [Theme::light(), Theme::dark()] {
        let mode = if t.is_dark { "dark" } else { "light" };
        let bg = t.terminal.background;
        let (_, chroma) = oklab(rgba(bg));
        assert!(
            chroma <= 0.01,
            "terminal background in {mode} has chroma {chroma:.4}; keep neutral"
        );
        for (i, c) in t.extra.ansi.iter().enumerate() {
            let need = match (i, t.is_dark) {
                (0, true) => 1.0,
                // Black and bright white are the ink text itself.
                (0, false) | (15, _) => AA_TEXT,
                _ => AA_UI,
            };
            let r = contrast(*c, bg);
            assert!(
                r >= need,
                "ansi[{i}] {r:.2}:1 on the dock in {mode} (needs {need})"
            );
        }
        let k = &t.terminal;
        for (name, c) in [
            ("foreground", k.foreground),
            ("muted", k.muted),
            ("prompt", k.prompt),
            ("command", k.command),
            ("keyword", k.keyword),
            ("flag", k.flag),
            ("string", k.string),
            ("variable", k.variable),
            ("operator", k.operator),
            ("number", k.number),
            ("comment", k.comment),
        ] {
            let r = contrast(c, bg);
            assert!(
                r >= AA_TEXT,
                "terminal.{name} {r:.2}:1 on terminal.background in {mode} (needs {AA_TEXT})"
            );
        }
        for (i, c) in k.ansi.iter().enumerate() {
            let need = match (i, t.is_dark) {
                (0, true) => 1.0,
                (0, false) => AA_TEXT,
                _ => AA_UI,
            };
            let r = contrast(*c, bg);
            assert!(
                r >= need,
                "terminal.ansi[{i}] {r:.2}:1 on terminal.background in {mode} (needs {need})"
            );
        }
    }
}

#[test]
fn a_project_folder_reads_on_the_sidebar() {
    for (mode, t) in both() {
        // A UI part's 3:1 on the sidebar, at rest, hovered and selected.
        for ground in [t.extra.pane, Hsla::from(over(t.colors.hover, t.extra.pane)), t.extra.selected] {
            for (i, c) in t.extra.projects.iter().enumerate() {
                let r = contrast(*c, ground);
                assert!(r >= AA_UI, "{mode}: projects[{i}] is {r:.2}:1 on the sidebar");
            }
        }
    }
}

/// The sidebar's greys: its words (heads, times, counts, a card's project)
/// read as text at AA, and its small marks (chevrons, a row's chat icon) as
/// a UI part at 3:1, on the sidebar at rest, hovered and selected, and on a
/// card; and they step down in order, soft over meta over mark.
#[test]
fn the_sidebar_greys_read_and_step_down() {
    for (mode, t) in both() {
        let x = &t.extra;
        let grounds = [
            ("the sidebar", x.pane),
            ("a hovered row", Hsla::from(over(t.colors.hover, x.pane))),
            ("a selected row", x.selected),
            ("a card", t.colors.surface),
        ];
        for (ground, g) in grounds {
            for (name, c, floor) in [
                ("side_soft", x.side_soft, AA_TEXT),
                ("side_meta", x.side_meta, AA_TEXT),
                ("side_mark", x.side_mark, AA_UI),
            ] {
                let r = contrast(c, g);
                assert!(r >= floor, "{mode}: {name} is {r:.2}:1 on {ground}");
            }
        }
        let (soft, meta, mark) = (contrast(x.side_soft, x.pane), contrast(x.side_meta, x.pane), contrast(x.side_mark, x.pane));
        assert!(soft > meta && meta > mark, "{mode}: soft {soft:.2}, meta {meta:.2}, mark {mark:.2}");
    }
}

#[test]
fn the_mark_reads_on_every_surface() {
    for (mode, t) in both() {
        // Both strokes are one colour: a UI part's 3:1 on each surface the
        // mark sits on.
        for (ground, g) in grounds(&t) {
            let c = contrast(t.extra.mark_top, g);
            assert!(c >= AA_UI, "{mode}: the mark is {c:.2}:1 on {ground}");
        }
        // As it arrives the mark runs from near dark to near white; the
        // bright signal and the white read on the dark the opener plays on.
        let dark = Theme::dark().extra.chrome;
        for (name, c) in [
            ("bright", t.extra.mark_heat),
            ("white", t.extra.mark_heat_white),
        ] {
            let r = contrast(c, dark);
            assert!(r >= AA_UI, "{mode}: the mark's {name} is {r:.2}:1");
        }
    }
}

/// What each hue means, as the tokens hold it: every coloured token of the
/// app belongs to one family, and each family means one thing. Plum is
/// only ever "waits on you"; crimson only KodAct and its primary action.
/// (OKLab hue, degrees: the family's band, both ends included.)
pub const HUES: [(&str, &str, (f32, f32)); 10] = [
    ("crimson", "KodAct itself and the one primary action: the mark, New chat, Send", (345., 15.)),
    ("red", "a fault or a destructive choice: an error, a removed line, Bypass permissions", (20., 45.)),
    ("amber", "work under way and what stops it: running, stopped, a nudge", (50., 85.)),
    ("gold", "memory: what KodAct keeps between chats", (86., 100.)),
    ("green", "a change that landed: success, an added line, a reply ready for review, Edit automatically", (125., 165.)),
    ("plum", "a chat waits on you: a question, a permission", (315., 340.)),
    ("sea", "which project a row belongs to: the sidebar's project folders", (166., 229.)),
    ("blue", "the model's own work: a chat at work, its reasoning, its tools, Plan mode", (230., 261.)),
    ("indigo", "which project a row belongs to, as sea: the sidebar's project folders", (263., 274.)),
    ("violet", "what you add or let run on its own: skills, Auto mode", (275., 305.)),
];

fn hue_of(c: Hsla) -> f32 {
    ground_hue(c).rem_euclid(360.)
}

fn in_band(h: f32, (from, to): (f32, f32)) -> bool {
    if from <= to {
        (from..=to).contains(&h)
    } else {
        h >= from || h <= to
    }
}

#[test]
fn every_hue_means_one_thing() {
    let band = |name: &str| HUES.iter().find(|(n, _, _)| *n == name).unwrap().2;
    // No two families share a hue.
    for (i, (a, _, (af, at))) in HUES.iter().enumerate() {
        for (b, _, bb) in &HUES[i + 1..] {
            assert!(!in_band(*af, *bb) && !in_band(*at, *bb), "{a} and {b} overlap");
        }
    }
    for dark in [false, true] {
        let t = Theme::of(crate::theme::Look::Calm, dark);
        let x = &t.extra;
        let solid = |c: Hsla| Hsla { a: 1., ..c };
        // Reply links sit on ink (neutral chroma <= 0.02) and read at AA on stage and card.
        let link_chroma = oklab(rgba(x.reply_link)).1;
        assert!(
            link_chroma <= 0.02,
            "reply_link (dark {dark}) should be neutral ink, got chroma {link_chroma:.3}"
        );
        for (gname, ground) in [("stage", t.extra.stage), ("card", t.colors.surface)] {
            let ratio = contrast(x.reply_link, ground);
            assert!(
                ratio >= AA_TEXT,
                "reply_link on {gname} (dark {dark}) contrast {ratio:.2}:1 < {AA_TEXT}"
            );
        }
        let tokens: Vec<(&str, &str, Hsla)> = vec![
            ("crimson", "accent", x.accent),
            ("crimson", "fill", x.fill),
            ("red", "danger", x.danger),
            ("red", "diff_del", solid(x.diff_del)),
            ("red", "diff_del_strong", solid(x.diff_del_strong)),
            ("red", "mode_bypass", x.mode_bypass),
            ("amber", "ember", x.ember),
            ("amber", "warning", x.warning),
            ("amber", "nudge", x.nudge),
            ("gold", "memory", x.memory),
            ("green", "success", x.success),
            ("green", "diff_add", solid(x.diff_add)),
            ("green", "diff_add_strong", solid(x.diff_add_strong)),
            ("green", "mode_edit", x.mode_edit),
            ("plum", "waits", x.waits),
            ("sea", "projects[0]", x.projects[0]),
            ("sea", "projects[1]", x.projects[1]),
            ("indigo", "projects[2]", x.projects[2]),
            ("blue", "thought", x.thought),
            ("blue", "working", x.working),
            ("green", "ready", x.ready),
            ("blue", "ctx_tools", x.ctx_tools),
            ("blue", "ctx_mcp", x.ctx_mcp),
            ("blue", "mode_plan", x.mode_plan),
            ("violet", "skill", x.skill),
            ("violet", "mode_auto", x.mode_auto),
            ("violet", "file_card_edge", x.file_card_edge),
            ("violet", "file_mark_bg", x.file_mark_bg),
        ];
        for (family, name, c) in &tokens {
            let h = hue_of(*c);
            assert!(
                in_band(h, band(family)),
                "{name} (dark {dark}) has hue {h:.0}°, outside {family}'s band"
            );
        }
        // Plum is the waiting hue alone.
        for (family, name, c) in &tokens {
            if *family != "plum" {
                assert!(!in_band(hue_of(*c), band("plum")), "{name} borrows waiting's plum");
            }
        }
    }
}


/// Working and ready for review: a pair, like the two states of one task.
/// The same OKLab lightness and chroma, so neither shouts over the other,
/// and both read as text at AA on every ground a list row sits on.
#[test]
fn working_and_ready_are_a_matched_pair() {
    for (mode, t) in both() {
        let (w, r) = (oklab(rgba(t.extra.working)), oklab(rgba(t.extra.ready)));
        assert!((w.0 - r.0).abs() <= 0.02, "{mode}: lightness {:.3} vs {:.3}", w.0, r.0);
        assert!((w.1 - r.1).abs() <= 0.02, "{mode}: chroma {:.3} vs {:.3}", w.1, r.1);
        for (ground, bg) in grounds(&t) {
            for (name, fg) in [("working", t.extra.working), ("ready", t.extra.ready)] {
                let c = contrast(fg, bg);
                assert!(c >= AA_TEXT, "{mode}: {name} on {ground} is {c:.2}:1");
            }
        }
    }
}
