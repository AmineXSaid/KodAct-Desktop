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

/// The keys the tray names, as (key, what it does): the option numbers,
/// with several allowed Enter (to the next question, or to submit on the
/// `last` one open), then Esc. Your own answer is typed in the box below.
pub fn hint(options: usize, multi: bool, last: bool) -> Vec<(String, &'static str)> {
    let mut out = vec![];
    match options {
        0 => {}
        1 => out.push(("1".to_string(), if multi { "to pick" } else { "to choose" })),
        n => out.push((
            format!("1–{}", n.min(9)),
            if multi { "to pick" } else { "to choose" },
        )),
    }
    if multi {
        out.push((
            "Enter".to_string(),
            if last { "to submit" } else { "for the next" },
        ));
    }
    out.push(("Esc".to_string(), "to skip"));
    out
}

/// The question still open after `step`, if any: where Next goes. None
/// when `step` is the last one open, and Submit sends them all.
pub fn next_open(qs: &[Question], step: usize) -> Option<usize> {
    qs.iter().enumerate().position(|(i, x)| i != step && !x.answered())
}

/// Enter in the empty box, on a question where several answers are allowed
/// and at least one is picked: what Next (or Submit) does. True when it
/// went on.
pub fn enter(state: &Entity<AppState>, cx: &mut gpui::App) -> bool {
    let Some((chat, msg, b, step, qs)) = waiting(state.read(cx)) else {
        return false;
    };
    let Some(q) = qs.get(step) else { return false };
    if !q.multi || q.picked.is_empty() {
        return false;
    }
    let next = next_open(&qs, step);
    state.update(cx, |s, cx| match next {
        Some(i) => s.question_tab(chat, msg, b, i, cx),
        None => s.submit_answers(chat, msg, b, cx),
    });
    true
}

/// The panel at the top of the composer, while a question waits: the
/// same header and tray as a permission card (`ask_card.rs`), the question
/// as its loudest line, and an outlined row for each option.
pub fn render(t: &Theme, state: &Entity<AppState>, cx: &gpui::App) -> Option<AnyElement> {
    let (chat, msg, b, step, qs) = waiting(state.read(cx))?;
    let q = qs.get(step)?.clone();
    let hover = t.colors.hover;
    let id = |name: &str| SharedString::from(format!("ask-{name}-{chat}-{msg}-{b}"));

    // Several questions: a tab each, named by its header, ticked once
    // answered; the header line says which one this is.
    let steps = (qs.len() > 1).then(|| {
        div().flex().flex_wrap().gap(t.space.xs).px(t.space.lg).children(qs.iter().enumerate().map(
            |(i, question)| {
                let st = state.clone();
                let name = if question.header.is_empty() {
                    format!("Question {}", i + 1)
                } else {
                    question.header.clone()
                };
                let chip = div()
                    .id(SharedString::from(format!("ask-step-{chat}-{msg}-{b}-{i}")))
                    .role(gpui::accesskit::Role::Tab)
                    .aria_label(SharedString::from(name.clone()))
                    .flex()
                    .items_center()
                    .gap(t.space.xs)
                    .h(px(24.))
                    .px(t.space.sm)
                    .rounded(t.radius.button)
                    .text_size(t.text.caption)
                    .cursor_pointer()
                    .map(crate::ui::button::press)
                    .child(if question.answered() && i != step {
                        icon("icons/check.svg", t.size.icon_xs, t.extra.success).into_any_element()
                    } else {
                        div()
                            .font_features(Theme::tabular_nums())
                            .child(format!("{}", i + 1))
                            .into_any_element()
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
        ))
    });

    // The options: an outlined row each, its number key first, a check
    // once picked; the row lights on hover, so it reads as a button.
    let edge = t.colors.border;
    let strong = t.extra.border_strong;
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
            .border_color(if picked { strong } else { edge })
            .bg(t.colors.surface)
            .font_family(t.font_mono.clone())
            .text_size(t.text.caption)
            .text_color(if picked { t.colors.text_strong } else { t.colors.text_muted })
            .child(if o < 9 { format!("{}", o + 1) } else { String::new() });
        let mark = if q.multi {
            Some(icon(
                if picked { "icons/square-check.svg" } else { "icons/square.svg" },
                t.size.icon_sm,
                if picked { t.colors.text_strong } else { t.colors.text_subtle },
            ))
        } else {
            picked.then(|| icon("icons/check.svg", t.size.icon_sm, t.colors.text_strong))
        };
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
            .px(t.space.md)
            .py(t.space.sm)
            .rounded(t.radius.button)
            .border_1()
            .border_color(if picked { strong } else { edge })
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
            row.hover(move |s| s.bg(hover).border_color(strong)).into_any_element()
        }
    });

    // The tray: the keys as keycaps on the left; Back, Skip and (several
    // allowed) Next or Submit on the right.
    let (skip, submit, back) = (state.clone(), state.clone(), state.clone());
    let next_open = next_open(&qs, step);
    let keys = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(t.space.md)
        .gap_y(t.space.xs)
        .text_size(t.text.caption)
        .text_color(t.colors.text_muted)
        .children(hint(q.options.len(), q.multi, next_open.is_none()).into_iter().map(|(k, what)| {
            div().flex().items_center().gap(t.space.xs).child(super::kbd(t, k)).child(what)
        }))
        .when(!q.multi, |d| d.child("or type your own answer below"));
    let footer = super::ask_card::tray(t)
        .items_center()
        .child(keys)
        .when(step > 0, |d| {
            d.child(
                Button::ghost(id("back"), "Back")
                    .compact()
                    .on_click(move |_, _, app| {
                        back.update(app, |s, cx| s.question_tab(chat, msg, b, step - 1, cx))
                    }),
            )
        })
        .child(
            Button::ghost(id("skip"), "Skip")
                .compact()
                .describe("Skip: KodAct goes on with its own assumptions")
                .on_click(move |_, _, app| {
                    skip.update(app, |s, cx| s.answer(chat, msg, b, Verdict::Denied, cx))
                }),
        )
        // A list of several: Next, or Submit once it is the last one open.
        .when(q.multi, |d| {
            let label = if next_open.is_some() { "Next" } else { "Submit" };
            d.child(
                Button::accent(id("submit"), label)
                    .compact()
                    .disabled(q.picked.is_empty())
                    .on_click(move |_, _, app| {
                        submit.update(app, |s, cx| match next_open {
                            Some(i) => s.question_tab(chat, msg, b, i, cx),
                            None => s.submit_answers(chat, msg, b, cx),
                        })
                    }),
            )
        });

    // The same header as a permission card: where you are, how long it
    // has waited.
    let since = state.read(cx).chats.iter().find(|c| c.id == chat).and_then(|c| match c.messages.get(msg) {
        Some(crate::state::Message::Assistant { blocks }) => match blocks.get(b) {
            Some(crate::state::Block::Permission { info, .. }) => info.at,
            _ => None,
        },
        _ => None,
    });
    let verb = if qs.len() > 1 {
        format!("KodAct asks · question {} of {}", step + 1, qs.len())
    } else {
        "KodAct asks you".to_string()
    };
    let header = super::ask_card::header(
        t,
        icon("icons/hand.svg", t.size.icon_sm, t.extra.waits).into_any_element(),
        verb,
        None,
        since.map(|at| super::ask_card::waiting_clock(at, id("clock"), t)),
    );
    Some(
        div()
            .id(id("panel"))
            .flex()
            .flex_col()
            .border_b_1()
            .border_color(t.colors.border)
            .child(header)
            .children(steps)
            .child(
                div()
                    .px(t.space.lg)
                    .pt(t.space.md)
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(t.size.chat_text)
                            .line_height(px(22.))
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
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(t.space.xs)
                    .px(t.space.lg)
                    .pt(t.space.md)
                    .pb(t.space.md)
                    .children(rows),
            )
            .child(footer)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hint_says_what_each_key_does() {
        let words = |o, m, l| {
            hint(o, m, l)
                .into_iter()
                .map(|(k, w)| format!("{k} {w}"))
                .collect::<Vec<_>>()
        };
        assert_eq!(words(2, false, true), ["1–2 to choose", "Esc to skip"]);
        assert_eq!(words(1, false, false), ["1 to choose", "Esc to skip"]);
        assert_eq!(words(12, true, false), ["1–9 to pick", "Enter for the next", "Esc to skip"]);
        assert_eq!(words(3, true, true), ["1–3 to pick", "Enter to submit", "Esc to skip"]);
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
