//! The permission modes KodAct CLI offers, as a section of the composer's
//! setup menu (`setup_chip.rs`): a "Mode" header with the Shift+Tab hint,
//! then one row per mode: icon, KodAct CLI's name and its few-word rule, and
//! a check on the current one. Picking Dangerous the first time shows its
//! warning before it is allowed; managed settings can turn it off.

use gpui::{div, prelude::*, px, App, Entity, FontWeight, Hsla, IntoElement, SharedString};

use super::icon;
use crate::modes::ModeId;
use crate::state::AppState;
use crate::theme::Theme;

/// A mode's tint (Manual has none), as the extension tints its footer,
/// focus ring and send button.
pub fn tint(t: &Theme, mode: ModeId) -> Option<Hsla> {
    match mode {
        ModeId::Manual | ModeId::DontAsk => None,
        ModeId::AcceptEdits => Some(t.extra.mode_edit),
        ModeId::Auto => Some(t.extra.mode_auto),
        ModeId::Plan => Some(t.extra.mode_plan),
        ModeId::Bypass => Some(t.extra.mode_bypass),
    }
}

/// `⇧`, `tab`: a key in the header hint.
fn key(t: &Theme, text: &'static str) -> impl IntoElement {
    div()
        .px(px(4.))
        .py(px(1.))
        .border_1()
        .border_color(t.colors.border)
        .rounded(t.radius.small)
        .child(text)
}

/// A compact button for the warning's two answers: both the same height
/// and text, the filled one in `fill`, the other a quiet text button.
fn small_button(
    t: &Theme,
    id: &'static str,
    label: &'static str,
    fill: Option<Hsla>,
) -> gpui::Stateful<gpui::Div> {
    let hover = t.colors.hover;
    div()
        .id(id)
        .h(px(28.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(t.radius.button)
        .text_size(t.text.caption)
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .map(crate::ui::button::press)
        .map(|d| match fill {
            Some(c) => d
                .bg(c)
                .text_color(t.colors.primary_fg)
                .hover(|st| st.opacity(0.9)),
            None => d.text_color(t.colors.text).hover(move |st| st.bg(hover)),
        })
        .child(label)
}

/// The modes as a section of the composer's setup menu (`setup_chip`): a
/// "Mode" header with the Shift+Tab hint, one row per mode (icon, name over
/// its description, a check on the current one), and Bypass's warning when
/// it is asked for the first time.
pub fn section(t: &Theme, state: &Entity<AppState>, cx: &App) -> gpui::Div {
    let s = state.read(cx);
    let (current, allowed, warning) = (s.mode, s.bypass_allowed, s.bypass_warning);
    let blocked = crate::modes::bypass_blocked();
    let active_bg = t.colors.hover;
    let mut rows = div().flex().flex_col().gap(px(2.));
    // One by one as the menu opens (`motion::cascade`).
    let mut n = 0;
    for mode in ModeId::offered(Some(current)) {
        let picked = mode == current;
        let st = state.clone();
        let row_fg = tint(t, mode).unwrap_or(t.colors.text);
        let off = mode == ModeId::Bypass && blocked;
        rows = super::motion::cascade(rows, &mut n, "mode-in", t, 
            div()
                .id(SharedString::from(format!("mode-{}", mode.label())))
                .mx(px(4.))
                .px(px(8.))
                .py(px(5.))
                .flex()
                .items_center()
                .gap(px(10.))
                .rounded(t.radius.button)
                .when(!off, |d| d.cursor_pointer().map(crate::ui::button::press))
                .when(off, |d| d.opacity(0.45))
                .when(picked, |d| crate::theme::selected(t, d))
                .when(!picked && !off, |d| d.hover(move |d| d.bg(active_bg)))
                .child(icon(mode.icon(), t.size.icon, row_fg))
                // One line each, so the setup menu fits above its chip; what
                // a mode does is its tooltip.
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_color(t.colors.text_strong)
                        .font_weight(if picked { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                        .child(mode.label()),
                )
                // KodAct CLI's few words for the mode, as its status line shows them.
                .child(
                    div()
                        .flex_none()
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_subtle)
                        .child(mode.rule()),
                )
                .tooltip(move |window, cx| {
                    gpui::component::tooltip::Tooltip::new(match mode {
                        ModeId::Bypass if blocked => "Turned off by your organization's managed settings (disableBypassPermissionsMode).",
                        ModeId::Bypass if !allowed => "Asks you first. Runs all tools, file edits, and shell commands without asking for confirmation.",
                        m => m.description(),
                    })
                    .build(window, cx)
                })
                .child(div().w(px(14.)).flex_none().when(picked, |d| d.child(icon("icons/check.svg", t.size.icon_sm, t.colors.text))))
                .when(!off, |d| d.on_click(move |_, _, cx| st.update(cx, |s, cx| s.set_mode(mode, cx)))),
        );
    }

    let warning_card = warning.then(|| {
        let (allow, cancel) = (state.clone(), state.clone());
        let danger = t.extra.mode_bypass;
        div()
            .mx(px(8.))
            .mt(px(6.))
            .p(px(10.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .rounded(t.radius.button)
            .bg(t.extra.danger_tint)
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(8.))
                    .child(icon("icons/triangle-alert.svg", t.size.icon_sm, danger))
                    .child(div().flex_1().min_w_0().text_size(t.text.caption).text_color(t.colors.text).child(
                        "Dangerous mode lets KodAct run any command and edit any file without asking, including commands that delete files or reach the network. Your deny rules still hold. Use it only in a sandbox or a throwaway copy.",
                    )),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(6.))
                    .child(small_button(t, "bypass-cancel", "Cancel", None).on_click(move |_, _, cx| {
                        cancel.update(cx, |s, cx| {
                            s.bypass_warning = false;
                            cx.notify();
                        })
                    }))
                    .child(small_button(t, "bypass-allow", "Allow Dangerous", Some(t.extra.fill_danger)).on_click(move |_, _, cx| allow.update(cx, |s, cx| s.allow_bypass(cx)))),
            )
    });

    div()
        .flex()
        .flex_col()
    .child(
        div()
            .px(px(12.))
            .py(px(4.))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_subtle)
                    .child("Mode"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .text_size(t.text.caption - px(1.))
                    .text_color(t.colors.text_subtle)
                    .opacity(0.8)
                    .child(key(t, "⇧"))
                    .child("+")
                    .child(key(t, "tab"))
                    .child("to switch"),
            ),
    )
        .child(rows)
        .children(warning_card)
}
