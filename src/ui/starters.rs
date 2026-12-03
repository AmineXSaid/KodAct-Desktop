//! Above the new-chat composer: quiet borderless starter rows, each filling
//! the composer with a prompt to send or edit, and an optional row to pick up
//! the most recent chat in this project. A plain chat (no folder) gets everyday
//! starters; a project's, starters about its code.

use gpui::{div, prelude::*, px, AnyElement, Entity, Hsla, SharedString};

use super::composer::Composer;
use super::icon;
use crate::state::AppState;
use crate::theme::Theme;

/// A starter: its icon, title, the line in its tooltip, and the prompt it writes.
pub struct Starter {
    pub icon: &'static str,
    pub title: &'static str,
    pub hint: &'static str,
    pub prompt: &'static str,
}

pub const STARTERS: [Starter; 4] = [
    Starter {
        icon: "icons/book-open.svg",
        title: "Explain this project",
        hint: "Entry points, modules, how they fit",
        prompt: "Read this project and explain how it is organised: the entry points, the main modules, and how they fit together. Keep it to one page.",
    },
    Starter {
        icon: "icons/bug.svg",
        title: "Find and fix a bug",
        hint: "Cause first, then a minimal fix",
        prompt: "Look for a real bug in this project. Explain its cause, then make the smallest fix and add a test that fails without it.",
    },
    Starter {
        icon: "icons/flask-conical.svg",
        title: "Write tests",
        hint: "For the least-tested code that matters",
        prompt: "Find the most important code in this project that has the fewest tests, and add focused unit tests for it. Run them.",
    },
    Starter {
        icon: "icons/lightbulb.svg",
        title: "Suggest improvements",
        hint: "Three refactors, smallest first",
        prompt: "Suggest the three most valuable refactors in this project, smallest first, with what each one changes. Then make the first one.",
    },
];

/// A plain chat's starters: no folder to read, so nothing about code you
/// have not shown it.
pub const CHAT_STARTERS: [Starter; 4] = [
    Starter {
        icon: "icons/graduation-cap.svg",
        title: "Teach me something",
        hint: "Step by step, checking as we go",
        // The teaching skill: it finds your level, teaches by example and checks
        // you can do it yourself, and stays on for the conversation.
        prompt: "/kodact:expert I want to learn how this works: ",
    },
    Starter {
        icon: "icons/pencil.svg",
        title: "Help me write",
        hint: "A draft in your voice, then edits",
        prompt: "Help me write something. Ask me who it is for and what it should do, then give me a first draft I can react to. It is: ",
    },
    Starter {
        icon: "icons/code-xml.svg",
        title: "Explain some code",
        hint: "Paste it, get it line by line",
        prompt: "Explain what this code does, line by line where it matters, and point out anything risky:\n\n",
    },
    Starter {
        icon: "icons/list-todo.svg",
        title: "Make a plan",
        hint: "From a goal to the first steps",
        prompt: "Help me turn a goal into a plan: the steps in order, what each needs, and what to do first today. The goal: ",
    },
];

/// Subtle semantic tint for each starter row's leading icon.
fn starter_tint(index: usize, t: &Theme) -> Hsla {
    match index {
        0 => t.code.function,
        1 => t.extra.accent,
        2 => t.extra.ember,
        _ => t.colors.text_muted,
    }
}

/// Quiet borderless starter rows left-aligned to the composer's measure, plus
/// an optional row to pick up the project's most recent chat.
pub fn render(
    t: &Theme,
    state: &Entity<AppState>,
    composer: &Entity<Composer>,
    cx: &gpui::App,
) -> AnyElement {
    let s = state.read(cx);
    let row = |i: usize, st: &Starter| {
        let composer = composer.clone();
        let (prompt, hint) = (st.prompt, st.hint);
        let item = super::motion::soft_surface(
            div()
                .id(("starter", i))
                .role(gpui::accesskit::Role::Button)
                .aria_label(st.title)
                .aria_description(hint)
                .flex()
                .items_center()
                .max_w_full()
                .gap(t.space.snug)
                .h(t.size.button_sm)
                .px(t.space.sm)
                .rounded(t.radius.button)
                .cursor_pointer()
                .text_size(t.text.body_sm)
                .text_color(t.colors.text_body),
            SharedString::from(format!("starter-row-{i}")),
            t.colors.hover,
            t.extra.press,
            t.radius.button,
            t,
        )
        .child(icon(st.icon, t.size.icon_sm, starter_tint(i, t)))
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(st.title),
        )
        .tooltip(move |window, cx| {
            gpui::component::tooltip::Tooltip::new(hint).build(window, cx)
        })
        .on_click(move |_, window, app| {
            composer.update(app, |c, cx| c.fill(prompt, window, cx))
        });

        div().w_full().flex().items_center().child(item)
    };

    // The most recent chat in this project, offered in the same borderless row style.
    let recent = s
        .chats
        .iter()
        .filter(|c| c.project == s.current_project && !c.messages.is_empty())
        .min_by_key(|c| c.minutes_ago);
    let starters = if s.in_folder() {
        &STARTERS[..]
    } else {
        &CHAT_STARTERS[..]
    };
    let shown = if recent.is_some() {
        &starters[..3]
    } else {
        starters
    };
    let mut list = div()
        .w_full()
        .max_w(t.size.composer_width)
        .px(t.space.xs)
        .flex()
        .flex_col()
        .items_start()
        .gap(px(2.));
    for (i, st) in shown.iter().enumerate() {
        list = list.child(super::motion::row_in_full(
            row(i, st),
            SharedString::from(format!("starter-in-{i}")),
            i + 1,
            t,
        ));
    }

    let resume = recent.map(|c| {
        let (state, id) = (state.clone(), c.id);
        let label: SharedString = format!("Pick up {}", c.title).into();
        let ago = format!("· {}", super::sidebar::ago(c.minutes_ago));
        let item = super::motion::soft_surface(
            div()
                .id("resume")
                .role(gpui::accesskit::Role::Button)
                .aria_label(label.clone())
                .flex()
                .items_center()
                .max_w_full()
                .gap(t.space.snug)
                .h(t.size.button_sm)
                .px(t.space.sm)
                .rounded(t.radius.button)
                .cursor_pointer()
                .text_size(t.text.body_sm)
                .text_color(t.colors.text_body),
            "starter-resume",
            t.colors.hover,
            t.extra.press,
            t.radius.button,
            t,
        )
        .child(icon(
            "icons/history.svg",
            t.size.icon_sm,
            t.colors.text_subtle,
        ))
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(label),
        )
        .child(
            div()
                .flex_none()
                .text_size(t.text.caption)
                .text_color(t.colors.text_subtle)
                .child(ago),
        )
        .on_click(move |_, _, app| state.update(app, |s, cx| s.open_chat(id, cx)));

        super::motion::row_in_full(
            div().w_full().flex().items_center().child(item),
            "starter-in-resume",
            shown.len() + 1,
            t,
        )
    });

    list.children(resume).into_any_element()
}
