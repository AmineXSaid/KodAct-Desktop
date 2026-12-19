//! A message sent with no model to answer it doesn't go: it stays in the
//! box, and this strip opens over it saying so, with the one step that
//! fixes it (pick a model, or set up an endpoint when there is none). It
//! goes once a model is chosen, or on its ×. In place of the red error
//! card that used to land under your message.

use gpui::{div, prelude::*, px, AnyElement, Entity, FontWeight, SharedString};

use super::button::Button;
use super::icon;
use crate::state::AppState;
use crate::theme::Theme;

/// What the strip says and offers: (headline, the rest, the button).
pub fn words(has_profiles: bool, loading: bool) -> (&'static str, &'static str, Option<&'static str>) {
    if loading {
        (
            "Your models are still loading",
            "Send again in a moment. Your message stays here.",
            None,
        )
    } else if has_profiles {
        (
            "Choose a model to send this",
            "Your message stays here until you do.",
            Some("Choose a model"),
        )
    } else {
        (
            "Set up a model to send this",
            "KodAct needs an endpoint to answer. Your message stays here.",
            Some("Set up an endpoint"),
        )
    }
}

/// The strip, while a send waits on a model; None otherwise.
pub fn render(t: &Theme, state: &Entity<AppState>, cx: &gpui::App) -> Option<AnyElement> {
    let s = state.read(cx);
    if !s.model_needed || !s.needs_model_to_send() {
        return None;
    }
    let loading = s.endpoints.is_none();
    let has_profiles = s.endpoints.as_ref().is_some_and(|e| !e.profiles.is_empty());
    let (headline, rest, action) = words(has_profiles, loading);
    let (fix, close) = (state.clone(), state.clone());
    Some(
        div()
            .id("model-needed")
            .role(gpui::accesskit::Role::Status)
            .aria_label(SharedString::from(format!("{headline}. {rest}")))
            .flex()
            .items_center()
            .gap(t.space.snug)
            .min_h(px(44.))
            .pl(t.space.md)
            .pr(t.space.sm)
            .py(t.space.xs)
            .border_b_1()
            .border_color(t.colors.border)
            .child(icon("icons/circle-alert.svg", t.size.icon_sm, t.extra.warning))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .text_size(t.text.body_sm)
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.colors.text_strong)
                            .child(headline),
                    )
                    .child(
                        div()
                            .text_size(t.text.caption)
                            .text_color(t.colors.text_muted)
                            .child(rest),
                    ),
            )
            .children(action.map(|label| {
                Button::secondary("model-needed-fix", label)
                    .compact()
                    .on_click(move |_, _, cx| {
                        fix.update(cx, |s, cx| s.fix_missing_model(cx));
                    })
            }))
            .child(
                Button::icon("model-needed-close", "icons/x.svg", "Dismiss")
                    .compact()
                    .on_click(move |_, _, cx| {
                        close.update(cx, |s, cx| {
                            s.model_needed = false;
                            cx.notify();
                        });
                    }),
            )
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::words;

    #[test]
    fn the_strip_offers_the_step_that_fits() {
        assert_eq!(words(true, false).2, Some("Choose a model"));
        assert_eq!(words(false, false).2, Some("Set up an endpoint"));
        assert_eq!(words(false, true).2, None);
    }
}
