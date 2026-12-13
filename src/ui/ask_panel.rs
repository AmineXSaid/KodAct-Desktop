//! A question KodAct asks you (AskUserQuestion), answered where you write:
//! while the chat you're looking at waits on one, the composer opens on it.
//! Its steps when there are several, the question, then its options, each
//! with a number key; one click (or its number, the box empty) is the
//! answer, and the last one sends them all. With several allowed, the
//! options toggle and Submit sends. What you type in the box below is your
//! own answer instead; Esc, the box empty, skips. The chat itself keeps one
//! line where the question was asked (`question_card.rs`).

use gpui::{div, prelude::*, px, AnyElement, Entity, FontWeight, SharedString};

use super::button::Button;
use super::icon;
use crate::state::{AppState, Question, Verdict};
use crate::theme::{self, Theme};

use super::question_card::recommended;

/// The question waiting in the chat you're looking at: (chat, message,
/// block, the question shown, every question).
pub fn waiting(s: &AppState) -> Option<(usize, usize, usize, usize, Vec<Question>)> {
    if !(s.asking() && s.asking_question()) {
        return None;
    }
    let (chat, msg, block, step, _) = s.waiting_question()?;
    let qs = s.questions_at(chat, msg, block);
    let step = step.min(qs.len().checked_sub(1)?);
    Some((chat, msg, block, step, qs))
}

/// The keys' line under the options: what each key does now.
pub fn hint(options: usize, multi: bool) -> String {
    let keys = match options {
        0 => String::new(),
        1 => "1 to choose".to_string(),
        n if n <= 9 => format!("1–{n} to choose"),
        _ => "1–9 to choose".to_string(),
    };
    let rest = if multi { "Submit when done" } else { "type below for your own answer" };
    [keys.as_str(), rest, "Esc to skip"]
        .iter()
        .filter(|p| !p.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The panel at the top of the composer, while a question waits.
pub fn render(t: &Theme, state: &Entity<AppState>, cx: &gpui::App) -> Option<AnyElement> {
    let (chat, msg, b, step, qs) = waiting(state.read(cx))?;
    let q = qs.get(step)?.clone();
    let hover = t.colors.hover;
    let id = |name: &str| SharedString::from(format!("ask-{name}-{chat}-{msg}-{b}"));

    // Several questions: a step each, named by its header, ticked once answered.
    let steps = (qs.len() > 1).then(|| {
        div()
            .flex()
            .items_center()
            .gap(t.space.sm)
            .child(div().flex().flex_wrap().gap(t.space.xs).children(qs.iter().enumerate().map(
                |(i, question)| {
                    let st = state.clone();
                    let name = if question.header.is_empty() {
                        format!("Question {}", i + 1)
                    } else {
                        question.header.clone()
                    };
                    let chip = div()
                        .id(SharedString::from(format!("ask-step-{chat}-{msg}-{b}-{i}")))
                        .flex()
                        .items_center()
                        .gap(t.space.xs)
                        .h(px(22.))
                        .px(t.space.sm)
                        .rounded(t.radius.button)
                        .text_size(t.text.caption)
                        .cursor_pointer()
                        .child(if question.answered() && i != step {
                            icon("icons/check.svg", t.size.icon_xs, t.extra.success).into_any_element()
                        } else {
                            div().child(format!("{}", i + 1)).into_any_element()
                        })
                        .child(name)
                        .on_click(move |_, _, app| {
                            st.update(app, |s, cx| s.question_tab(chat, msg, b, i, cx))
                        });
                    if i == step {
                        theme::selected(t, chip.text_color(t.colors.text_strong)).into_any_element()
                    } else {
                        chip.text_color(t.colors.text_muted)
                            .hover(move |s| s.bg(hover))
                            .into_any_element()
                    }
                },
            )))
            .child(div().flex_1())
            .child(
                div()
                    .flex_none()
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_muted)
                    .child(format!("Question {} of {}", step + 1, qs.len())),
            )
    });

    // The options: a row each, its number key first.
    let rows = q.options.iter().enumerate().map(|(o, opt)| {
        let picked = q.picked.contains(&o);
        let (label, rec) = recommended(&opt.label);
        let st = state.clone();
        let key = div()
            .flex_none()
            .size(px(22.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(t.radius.small)
            .border_1()
            .border_color(if picked { t.extra.border_strong } else { t.colors.border })
            .bg(t.colors.surface)
            .font_family(t.font_mono.clone())
            .text_size(t.text.caption)
            .text_color(if picked { t.colors.text_strong } else { t.colors.text_muted })
            .child(if o < 9 { format!("{}", o + 1) } else { String::new() });
        let mark = q.multi.then(|| {
            icon(
                if picked { "icons/square-check.svg" } else { "icons/square.svg" },
                t.size.icon_sm,
                if picked { t.colors.text_strong } else { t.colors.text_subtle },
            )
        });
        let row = div()
            .id(SharedString::from(format!("ask-opt-{chat}-{msg}-{b}-{step}-{o}")))
            .role(if q.multi {
                gpui::accesskit::Role::CheckBox
            } else {
                gpui::accesskit::Role::RadioButton
            })
            .aria_label(SharedString::from(label.to_string()))
            .flex()
            .items_center()
            .gap(t.space.md)
            .min_h(px(44.))
            .px(t.space.sm)
            .py(t.space.xs)
            .rounded(t.radius.button)
            .cursor_pointer()
            .child(key)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.colors.text_strong)
                            .child(label.to_string()),
                    )
                    .when(!opt.description.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(t.text.body_sm)
                                .text_color(t.colors.text_muted)
                                .child(opt.description.clone()),
                        )
                    }),
            )
            .when(rec, |d| {
                d.child(
                    theme::pill(t, t.extra.inset, t.colors.text_muted, "Recommended")
                        .flex_none()
                        .text_size(t.text.caption),
                )
            })
            .children(mark)
            .on_click(move |_, _, app| st.update(app, |s, cx| s.choose(chat, msg, b, step, o, cx)));
        if picked {
            theme::selected(t, row).into_any_element()
        } else {
            row.hover(move |s| s.bg(hover)).into_any_element()
        }
    });

    let (skip, submit) = (state.clone(), state.clone());
    let quiet = t.colors.text;
    let next_open = qs.iter().enumerate().position(|(i, x)| i != step && !x.answered());
    let footer = div()
        .flex()
        .items_center()
        .gap(t.space.sm)
        .px(t.space.sm)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(t.text.caption)
                .text_color(t.colors.text_muted)
                .child(hint(q.options.len(), q.multi)),
        )
        .child(
            div()
                .id(id("skip"))
                .role(gpui::accesskit::Role::Button)
                .aria_label(SharedString::from("Skip: KodAct goes on with its own assumptions"))
                .px(t.space.sm)
                .py(px(3.))
                .rounded(t.radius.button)
                .text_size(t.text.body_sm)
                .text_color(t.colors.text_muted)
                .cursor_pointer()
                .hover(move |s| s.text_color(quiet).bg(hover))
                .child("Skip")
                .on_click(move |_, _, app| {
                    skip.update(app, |s, cx| s.answer(chat, msg, b, Verdict::Denied, cx))
                }),
        )
        // A list of several: Next, or Submit once it is the last one open.
        .when(q.multi, |d| {
            let label = if next_open.is_some() { "Next" } else { "Submit" };
            d.child(
                Button::accent(id("submit"), label)
                    .disabled(q.picked.is_empty())
                    .on_click(move |_, _, app| {
                        submit.update(app, |s, cx| match next_open {
                            Some(i) => s.question_tab(chat, msg, b, i, cx),
                            None => s.submit_answers(chat, msg, b, cx),
                        })
                    }),
            )
        });

    Some(
        div()
            .id(id("panel"))
            .flex()
            .flex_col()
            .gap(t.space.sm)
            .pt(t.space.md)
            .px(t.space.sm)
            .pb(t.space.sm)
            .border_b_1()
            .border_color(t.colors.border)
            .children(steps.map(|s| div().px(t.space.xs).child(s)))
            .child(
                div()
                    .px(t.space.sm)
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(t.text.body + px(1.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.colors.text_strong)
                            .child(q.text.clone()),
                    )
                    .when(q.multi, |d| {
                        d.child(
                            div()
                                .text_size(t.text.caption)
                                .text_color(t.colors.text_muted)
                                .child("Choose any that apply."),
                        )
                    }),
            )
            .child(div().flex().flex_col().children(rows))
            .child(footer)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hint_says_what_each_key_does() {
        assert_eq!(hint(2, false), "1–2 to choose · type below for your own answer · Esc to skip");
        assert_eq!(hint(1, false), "1 to choose · type below for your own answer · Esc to skip");
        assert_eq!(hint(12, true), "1–9 to choose · Submit when done · Esc to skip");
    }

    #[test]
    fn a_single_pick_completes_and_a_list_waits() {
        use crate::state::{answers_complete, pick, QOption};
        let opt = |l: &str| QOption { label: l.into(), description: String::new() };
        let one = Question { header: "Fonts".into(), text: "Embed?".into(), options: vec![opt("Embed"), opt("Substitute")], ..Default::default() };
        let many = Question { multi: true, ..one.clone() };
        let mut qs = vec![one.clone(), one.clone()];
        let mut step = 0;
        pick(&mut qs, &mut step, 0, 0);
        assert!(!answers_complete(&qs, 0));
        assert_eq!(step, 1);
        pick(&mut qs, &mut step, 1, 1);
        assert!(answers_complete(&qs, 1));
        let mut qs = vec![many];
        pick(&mut qs, &mut step, 0, 0);
        assert!(!answers_complete(&qs, 0));
    }
}
