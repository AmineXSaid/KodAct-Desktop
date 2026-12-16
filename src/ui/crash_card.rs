//! The crash card: after KodAct closed unexpectedly, the next launch says so
//! once, in the bottom-right corner, and offers to report it (`report.rs`).
//! Report opens Report a problem with the crash attached; Dismiss (or ×)
//! puts it away. Either way it doesn't ask about that crash again.

use gpui::{div, prelude::*, px, AnyElement, App, Entity, FontWeight};

use super::button::Button;
use crate::state::AppState;
use crate::theme::Theme;

pub fn render(t: &Theme, state: &Entity<AppState>, cx: &App) -> Option<AnyElement> {
    let s = state.read(cx);
    let now = s.crash_card.then(|| s.last_crash.as_ref().map(|c| c.when())).flatten();
    // Put away, it drops and fades instead of vanishing.
    let (when, leaving) = super::motion::linger("crash-card", now, t.size.window_out_ms)?;
    let dismiss = {
        let st = state.clone();
        move |_: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut App| {
            st.update(cx, |s, cx| s.crash_answered(cx))
        }
    };
    let card = crate::theme::popover(t)
        .id("crash-card")
        .when(!leaving, |c| c.occlude())
        .w(px(360.))
        .p(t.space.lg)
        .flex()
        .flex_col()
        .gap(t.space.md)
        .child(
            div()
                .flex()
                .items_start()
                .gap(t.space.md)
                .child(super::update_card::mark(
                    "icons/triangle-alert.svg",
                    t.extra.warning,
                    t.extra.warning_tint,
                    t,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(t.text.body)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.colors.text_strong)
                                .child("KodAct closed unexpectedly"),
                        )
                        .child(
                            div()
                                .text_size(t.text.caption)
                                .text_color(t.colors.text_muted)
                                .child(format!("On {when}. Your chats are saved.")),
                        ),
                )
                .child(
                    Button::icon("crash-close", "icons/x.svg", "Close")
                        .compact()
                        .on_click(dismiss.clone()),
                ),
        )
        .child(
            div()
                .pl(t.size.control + t.space.md)
                .flex()
                .flex_col()
                .gap(t.space.md)
                .child(
                    div()
                        .text_size(t.text.body_sm)
                        .line_height(gpui::relative(1.5))
                        .text_color(t.colors.text)
                        .child(
                            "A report with what happened helps fix it. You see everything in it before it's sent.",
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(t.space.sm)
                        .child(
                            Button::secondary("crash-report", "Report")
                                .with_icon("icons/bug.svg")
                                .on_click(|_, window, cx| {
                                    window.dispatch_action(Box::new(super::ReportProblem), cx)
                                }),
                        )
                        .child(Button::ghost("crash-dismiss", "Dismiss").on_click(dismiss)),
                ),
        );
    Some(super::motion::notice(card, "crash-card-in", leaving, t))
}
