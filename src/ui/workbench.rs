//! The side panel's own tabs, shown when no file is open in it: the chat's
//! **Plan** (the plan it proposed and its task list), its **Files** (every
//! Markdown file, workbook, PDF, Word file, deck and diagram it made, each
//! opening in the file view, `doc_pane.rs`) and the **Browser** (a live
//! browser, `browser_view.rs`).
//!
//! The plan and files are read from the chat's blocks, so a chat reloaded
//! from disk shows them again.

use gpui::{div, prelude::*, px, relative, AnyElement, Entity, FontWeight, SharedString};

use super::icon;
use super::markdown::{self, CopyContext, Look};
use crate::state::{AppState, Block, FileRef, Message, PanelTab, ToolStatus};
use crate::theme::Theme;

/// Every plan KodAct proposed in the chat, oldest first: each revision after
/// your feedback is a version of its own.
pub fn plans(messages: &[Message]) -> Vec<String> {
    tools(messages)
        .filter(|t| t.target == "ExitPlanMode")
        .map(|t| {
            t.diff
                .iter()
                .map(|l| l.text.as_ref())
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect()
}

/// A file name for a plan: its title in lowercase words joined by dashes.
fn file_stem(title: &str) -> String {
    let words: Vec<String> = title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    if words.is_empty() {
        "plan".into()
    } else {
        words.join("-")
    }
}

/// A plan's name: its first heading, else "Plan".
fn plan_title(md: &str) -> String {
    md.lines()
        .map(str::trim)
        .find(|l| l.starts_with('#'))
        .map(|l| l.trim_start_matches('#').trim().to_string())
        .filter(|l| !l.is_empty())
        .unwrap_or_else(|| "Plan".into())
}

/// The chat's latest task list: (status, text), read as the transcript's
/// card reads it (`todo_card::TodoList`).
pub fn todos(messages: &[Message]) -> Vec<(ToolStatus, String)> {
    use super::todo_card::{TodoList, TodoState};
    TodoList::latest(messages)
        .items
        .into_iter()
        .map(|t| {
            let status = match t.state {
                TodoState::Done => ToolStatus::Done,
                TodoState::Active => ToolStatus::Running,
                TodoState::Pending => ToolStatus::Declined,
            };
            (status, t.text)
        })
        .collect()
}

/// Every file the chat made, newest first, each name once.
pub fn files(messages: &[Message]) -> Vec<FileRef> {
    let mut out: Vec<FileRef> = vec![];
    for m in messages.iter().rev() {
        if let Message::Assistant { blocks } = m {
            for b in blocks.iter().rev() {
                if let Block::File(f) = b {
                    if !out.iter().any(|o| o.name == f.name) {
                        out.push(f.clone());
                    }
                }
            }
        }
    }
    out
}

/// KodAct is driving the browser: a browser tool runs in the chat now.
/// Whether KodAct is driving the browser right now: the chat is working
/// (`working`, a reply in progress) and a browser tool of this turn, after
/// your last message, is still running. A browser call an earlier turn left
/// marked running (stopped, the app closed, a reply that ended without its
/// result) never counts.
pub fn agent_browsing(messages: &[Message], working: bool) -> bool {
    working
        && tools(current_turn(messages)).any(|t| {
            t.status == ToolStatus::Running && t.target.starts_with(crate::browser::TOOL_PREFIX)
        })
}

/// The messages since your last one: the turn in progress, or the last.
pub fn current_turn(messages: &[Message]) -> &[Message] {
    let start = messages
        .iter()
        .rposition(|m| matches!(m, Message::User { .. }))
        .map_or(0, |i| i + 1);
    &messages[start..]
}

fn tools(messages: &[Message]) -> impl Iterator<Item = &crate::state::ToolCall> {
    messages
        .iter()
        .flat_map(|m| match m {
            Message::Assistant { blocks } => blocks.as_slice(),
            _ => &[],
        })
        .filter_map(|b| match b {
            Block::Tool(t) => Some(t),
            _ => None,
        })
}

fn icon_button(
    t: &Theme,
    id: &'static str,
    path: &'static str,
    tip: &'static str,
) -> gpui::Stateful<gpui::Div> {
    let hover = t.colors.hover;
    super::button::reachable(div().id(id), t)
        .role(gpui::accesskit::Role::Button)
        .aria_label(tip)
        .flex_none()
        .size(t.size.control)
        .flex()
        .items_center()
        .justify_center()
        .rounded(t.radius.button)
        .cursor_pointer()
        .hover(move |st| st.bg(hover))
        .child(icon(path, t.size.icon, t.colors.text_muted))
        .tooltip(move |window, cx| gpui::component::tooltip::Tooltip::new(tip).build(window, cx))
}

/// A quiet note in the middle of an empty tab, with an optional action.
fn empty(t: &Theme, title: &str, body: &str, action: Option<AnyElement>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(t.space.sm)
        .px(t.space.xxl)
        .pt(t.space.xxl)
        .text_center()
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.colors.text_strong)
                .child(title.to_string()),
        )
        .child(
            div()
                .max_w(px(320.))
                .text_size(t.text.body_sm)
                .line_height(relative(1.5))
                .text_color(t.colors.text_muted)
                .child(body.to_string()),
        )
        .children(action.map(|a| div().pt(t.space.sm).child(a)))
        .into_any_element()
}

fn pending_plan_approval(messages: &[Message]) -> Option<(usize, usize)> {
    messages.iter().enumerate().rev().find_map(|(m_ix, msg)| {
        let Message::Assistant { blocks } = msg else {
            return None;
        };
        blocks.iter().enumerate().rev().find_map(|(b_ix, b)| match b {
            Block::Permission {
                title,
                verdict: crate::state::Verdict::Pending,
                ..
            } if title.as_ref() == crate::backend::PLAN_ASK_TITLE => Some((m_ix, b_ix)),
            _ => None,
        })
    })
}

/// The Plan tab's task list, as calm as the Session tab: "Tasks" (collapsible)
/// and how many are done, over a hairline that fills as tasks finish (gliding
/// to its new share), then each task with the reply's card's mark.
fn tasks(
    t: &Theme,
    state: &Entity<AppState>,
    todos: &[(ToolStatus, String)],
    hot: bool,
    folded: bool,
) -> AnyElement {
    use gpui::AnimationExt as _;
    let n = todos.len();
    let done = todos.iter().filter(|(s, _)| *s == ToolStatus::Done).count();
    let ms = t.size.panel_in_ms;
    let share = done_share(done, n);
    let from = super::motion::glide_from("plan-tasks-done", share, ms);
    let fill = div()
        .absolute()
        .top_0()
        .left_0()
        .h_full()
        .rounded(t.radius.pill)
        .bg(t.colors.text_muted);
    let fill = if from == share {
        fill.w(relative(share)).into_any_element()
    } else {
        fill.with_animation(
            SharedString::from(format!("plan-tasks-bar-{done}-{n}")),
            gpui::Animation::new(std::time::Duration::from_millis(super::motion::played(ms))),
            move |d, k| d.w(relative(from + (share - from) * super::motion::ease_out(k))),
        )
        .into_any_element()
    };
    let st = state.clone();
    let hover = t.colors.hover;
    let head = super::button::reachable(div().id("plan-tasks-toggle"), t)
        .role(gpui::accesskit::Role::Button)
        .aria_label(SharedString::from(format!(
            "Tasks, {done} of {n}, {}",
            if folded { "collapsed" } else { "expanded" }
        )))
        .flex()
        .items_center()
        .gap(t.space.tight)
        .px(px(4.))
        .mx(px(-4.))
        .py(px(2.))
        .rounded(t.radius.button)
        .cursor_pointer()
        .hover(move |d| d.bg(hover))
        .text_size(t.text.body_sm)
        .child(super::button::disclosure(
            !folded,
            t.size.chevron,
            t.colors.text_subtle,
        ))
        .child(icon("icons/list-todo.svg", t.size.icon_sm, t.colors.text_subtle))
        .child(
            div()
                .flex_1()
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.colors.text_strong)
                .child("Tasks"),
        )
        .child(
            div()
                .flex_none()
                .font_family(t.font_mono.clone())
                .text_size(t.text.caption)
                .text_color(t.colors.text_subtle)
                .child(format!("{done} of {n}")),
        )
        .on_click(move |_, _, cx| {
            st.update(cx, |s, cx| s.toggle_ui("plan:tasks-folded".into(), None, cx))
        });
    let track = div()
        .relative()
        .w_full()
        .h(px(2.))
        .rounded(t.radius.pill)
        .overflow_hidden()
        .bg(t.colors.border)
        .child(fill);
    let rows = todos.iter().enumerate().map(|(i, (status, text))| {
        let row = div()
            .flex()
            .items_start()
            .gap(t.space.sm)
            // The reply's card's marks, so the two read alike.
            .child(div().pt(px(2.)).child(super::todo_card::mark(
                match status {
                    ToolStatus::Done => super::todo_card::TodoState::Done,
                    ToolStatus::Running => super::todo_card::TodoState::Active,
                    _ => super::todo_card::TodoState::Pending,
                },
                hot,
                format!("todo-{i}").into(),
                t,
            )))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(t.text.body_sm)
                    .line_height(relative(1.45))
                    .text_color(match status {
                        ToolStatus::Done => t.colors.text_muted,
                        ToolStatus::Running if hot => t.colors.text_strong,
                        _ => t.colors.text,
                    })
                    .child(text.clone()),
            );
        super::motion::row_in_full(row, SharedString::from(format!("plan-task-in-{i}")), i, t)
    });
    div()
        .flex()
        .flex_col()
        .gap(t.space.sm)
        .child(head)
        .child(track)
        .when(!folded, |d| {
            d.child(div().flex().flex_col().gap(t.space.sm).pt(t.space.xs).children(rows))
        })
        .into_any_element()
}

/// The share of tasks done, for the Plan tab's hairline.
fn done_share(done: usize, n: usize) -> f32 {
    if n == 0 {
        0.
    } else {
        done.min(n) as f32 / n as f32
    }
}

pub struct View<'a> {
    pub tab: PanelTab,
    pub messages: &'a [Message],
    /// The chat is working: a reply is in progress.
    pub working: bool,
    /// The Browser tab's live view (`browser_view.rs`).
    pub browser: gpui::AnyView,
    /// The Files tab's consolidated tree view (`explorer.rs`).
    pub explorer: gpui::AnyView,
    /// The chat's sub-agents, open prompt disclosures, and focused agent.
    pub agents: &'a [crate::state::AgentRun],
    pub agents_open: &'a std::collections::HashSet<String>,
    pub ui_toggles: &'a std::collections::HashSet<String>,
    pub selected_agent: Option<String>,
    /// True when the Agents/Browser inspector expands across the session column.
    pub full: bool,
    pub copied: Option<SharedString>,
    pub width: f32,
    pub below: bool,
    pub scale: f32,
    /// The plan version shown (None: the latest), and Preview or Source.
    pub plan_version: Option<usize>,
    pub source: bool,
    /// The Agents tab's pill strip: its scroll, and the pill last shown.
    pub agent_strip: &'a gpui::ScrollHandle,
    pub agent_strip_at: &'a std::cell::Cell<Option<usize>>,
    pub agent_jumper_focus: &'a std::cell::Cell<Option<usize>>,
    /// The Session tab's cards, built while it shows, and its Lens readout
    /// (the context's share, once counted).
    pub session: Option<AnyElement>,
    pub session_readout: Option<(f32, String)>,
    /// The live line while the chat works (`session_panel::live_line`),
    /// pinned under the header on every tab.
    pub live: Option<AnyElement>,
}

/// The bar over a plan: wraps cleanly into 2 rows below 380px so Preview/Markdown,
/// version arrows, Copy and Download never squeeze out the title.
fn plan_bar(
    t: &Theme,
    state: &Entity<AppState>,
    md: &str,
    at: usize,
    total: usize,
    source: bool,
    copied: bool,
    width: f32,
) -> AnyElement {
    let title = plan_title(md);
    let step = |id: &'static str, path: &'static str, tip: &'static str, to: Option<usize>| {
        let state = state.clone();
        let on = to.is_some();
        icon_button(t, id, path, tip)
            .when(!on, |d| d.tab_stop(false).opacity(0.35).cursor_default())
            .on_click(move |_, _, cx| {
                if let Some(to) = to {
                    state.update(cx, |s, cx| s.show_plan_version(to, total, cx));
                }
            })
    };
    let (to_preview, to_source, copier, saver) =
        (state.clone(), state.clone(), state.clone(), state.clone());
    let (text, file) = (
        md.to_string(),
        FileRef {
            name: format!("{}.md", file_stem(&title)).into(),
            path: None,
            content: md.to_string().into(),
            bytes: None,
        },
    );
    let title_block = div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(t.space.sm)
        .child(
            div()
                .flex_none()
                .size(t.size.control)
                .rounded(t.radius.button)
                .bg(t.colors.primary_tint)
                .flex()
                .items_center()
                .justify_center()
                .child(icon(
                    "icons/scroll-text.svg",
                    t.size.icon_sm,
                    t.colors.primary,
                )),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.colors.text_strong)
                        .child(title),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_muted)
                        .child(if total > 1 {
                            format!("Plan · v{} of {total}", at + 1)
                        } else {
                            "Plan · Markdown".to_string()
                        }),
                ),
        );
    let actions = div()
        .flex_none()
        .flex()
        .items_center()
        .gap(t.space.xs)
        .when(total > 1, |d| {
            d.child(step(
                "plan-older",
                "icons/chevron-left.svg",
                "Earlier version",
                at.checked_sub(1),
            ))
            .child(step(
                "plan-newer",
                "icons/chevron-right.svg",
                "Later version",
                (at + 1 < total).then_some(at + 1),
            ))
        })
        .child(
            super::button::Segmented::new("plan-views", "View")
                .option("Preview", !source, move |_, _, cx| {
                    to_preview.update(cx, |s, cx| s.set_source_view(false, cx))
                })
                .option("Markdown", source, move |_, _, cx| {
                    to_source.update(cx, |s, cx| s.set_source_view(true, cx))
                }),
        )
        .child(
            icon_button(
                t,
                "plan-copy",
                if copied {
                    "icons/check.svg"
                } else {
                    "icons/copy.svg"
                },
                "Copy the plan",
            )
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.clone()));
                copier.update(cx, |s, cx| s.mark_copied(PLAN_COPY.into(), cx));
            }),
        )
        .child(
            icon_button(t, "plan-download", "icons/download.svg", "Download")
                .on_click(move |_, _, cx| saver.update(cx, |s, cx| s.download(&file, cx))),
        );
    let base = div()
        .flex_none()
        .px(t.space.lg)
        .py(t.space.sm)
        .border_b_1()
        .border_color(t.colors.border)
        .bg(t.colors.surface);
    if width < 380. {
        base.flex()
            .flex_col()
            .gap(t.space.xs)
            .child(div().flex().items_center().child(title_block))
            .child(div().flex().items_center().justify_end().child(actions))
            .into_any_element()
    } else {
        base.flex()
            .items_center()
            .gap(t.space.sm)
            .child(title_block)
            .child(actions)
            .into_any_element()
    }
}

thread_local! {
    /// The tab the panel showed last, for the direction a switch arrives from.
    static LAST_TAB: std::cell::Cell<(i32, i32)> = const { std::cell::Cell::new((0, 0)) };
}

const PLAN_COPY: &str = "panel-plan-copy";

pub fn render(v: View, state: Entity<AppState>, t: &Theme) -> AnyElement {
    let files = files(v.messages);
    let all_plans = plans(v.messages);
    let plan_at = v
        .plan_version
        .filter(|i| *i < all_plans.len())
        .unwrap_or(all_plans.len().saturating_sub(1));
    let plan = all_plans.get(plan_at).cloned();
    let todos = todos(v.messages);
    let pending_approval = pending_plan_approval(v.messages);
    // Heat only while the chat works: a task left in progress cools.
    let hot = v.working;
    let (closer, fuller) = (state.clone(), state.clone());
    // Work going on shows in the live line under the header, on every tab,
    // so the header carries no chip of its own.
    let mut trailing: Vec<AnyElement> = Vec::new();
    let can_full = matches!(v.tab, PanelTab::Agents | PanelTab::Browser);
    trailing.push(super::panel_chrome::window_controls(
        "panel",
        can_full.then_some(v.full),
        move |_, _, cx| fuller.update(cx, |s, cx| s.toggle_panel_full(cx)),
        move |_, _, cx| closer.update(cx, |s, cx| s.close_panel(cx)),
    ));
    let header = super::panel_chrome::header(
        t,
        {
            // Each view's one figure: tasks done, agents finished, files made.
            let done = todos.iter().filter(|(s, _)| *s == ToolStatus::Done).count();
            let running = v.agents.iter().filter(|r| r.ended.is_none()).count();
            let of = |a: usize, b: usize| (b > 0).then(|| format!("{a}/{b}"));
            let item = |which, label, icon, readout, live, key| super::lens::Item {
                which,
                label,
                icon,
                readout,
                meter: None,
                live,
                key,
            };
            let plan_live =
                v.working && todos.iter().any(|(s, _)| *s == ToolStatus::Running);
            let browser_live = agent_browsing(v.messages, v.working);
            super::lens::Lens::new(
                vec![
                    super::lens::Item {
                        meter: v.session_readout.as_ref().map(|(f, _)| *f),
                        ..item(
                            PanelTab::Session,
                            "Session",
                            "icons/rows-3.svg",
                            v.session_readout.as_ref().map(|(_, p)| p.clone()),
                            false,
                            "1",
                        )
                    },
                    item(
                        PanelTab::Plan,
                        "Plan",
                        "icons/square-check.svg",
                        of(done, todos.len()),
                        plan_live,
                        "2",
                    ),
                    item(
                        PanelTab::Agents,
                        "Agents",
                        "icons/network.svg",
                        of(v.agents.len() - running, v.agents.len()),
                        running > 0,
                        "3",
                    ),
                    item(
                        PanelTab::Files,
                        "Files",
                        "icons/file.svg",
                        (!files.is_empty()).then(|| files.len().to_string()),
                        false,
                        "4",
                    ),
                    item(
                        PanelTab::Browser,
                        "Browser",
                        "icons/globe.svg",
                        None,
                        browser_live,
                        "5",
                    ),
                ],
                v.tab,
                v.width < 360.,
                state.clone(),
            )
        },
        vec![],
        trailing,
    );

    let pad = |d: gpui::Div| {
        d.flex()
            .flex_col()
            .gap(t.space.lg)
            .px(t.space.xl)
            .pt(t.space.xl)
            .pb(t.space.xxl * 2.)
    };
    // Every tab sits on the panel's one background, as the header does.
    let ground = t.extra.panel;
    let body: AnyElement = match v.tab {
        PanelTab::Session => v.session.unwrap_or_else(|| div().into_any_element()),
        PanelTab::Plan if plan.is_none() && todos.is_empty() => {
            let planner = state.clone();
            empty(
                t,
                "No plan yet",
                "Plans and task lists show here. Switch to Plan mode and ask for something to start.",
                Some(
                    crate::theme::ghost_button(t, "Switch to Plan")
                        .id("plan-empty-switch")
                        .role(gpui::accesskit::Role::Button)
                        .aria_label("Switch to Plan")
                        .map(|d| crate::ui::button::reachable(d, t))
                        .on_click(move |_, window, cx| {
                            planner.update(cx, |s, cx| {
                                s.set_mode(crate::modes::ModeId::Plan, cx);
                                s.show_toast("Switched to Plan mode.", cx);
                            });
                            window.dispatch_action(Box::new(super::FocusComposer), cx);
                        })
                        .into_any_element(),
                ),
            )
        }
        PanelTab::Plan => {
            let tasks_folded = v.ui_toggles.contains("plan:tasks-folded");
            pad(div())
                .when_some(pending_approval, |d, (msg_ix, blk_ix)| {
                    let st = state.clone();
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(t.space.sm)
                            .px(t.space.md)
                            .py(t.space.sm)
                            .rounded(t.radius.button)
                            .bg(t.colors.surface)
                            .border_1()
                            .border_color(t.colors.border)
                            .child(
                                div()
                                    .text_size(t.text.caption)
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(t.colors.text_strong)
                                    .child("Waiting for your approval"),
                            )
                            .child(
                                super::button::Button::secondary(
                                    "plan-jump-approval",
                                    "Jump to approval",
                                )
                                .compact()
                                .with_icon("icons/arrow-down.svg")
                                .on_click(move |_, _, cx| {
                                    st.update(cx, |s, cx| s.jump_to_block(msg_ix, blk_ix, cx));
                                }),
                            ),
                    )
                })
                .when(!todos.is_empty(), |d| {
                    d.child(tasks(t, &state, &todos, hot, tasks_folded))
                })
                .when(!todos.is_empty() && plan.is_some(), |d| {
                    d.child(div().h(px(1.)).w_full().bg(t.colors.border))
                })
                .children(plan.as_ref().filter(|_| v.source).map(|md| {
                    super::source_view::render("plan-source", md, "markdown", t)
                }))
                .children(plan.as_ref().filter(|_| !v.source).map(|md| {
                    div()
                        .flex()
                        .flex_col()
                        .gap(t.space.sm)
                        .when(plan_at + 1 < all_plans.len(), |d| {
                            d.child(
                                div()
                                    .text_size(t.text.caption)
                                    .text_color(t.extra.warning)
                                    .child(format!(
                                        "An earlier version. KodAct's latest plan is version {}.",
                                        all_plans.len()
                                    )),
                            )
                        })
                        .child(markdown::render_as(
                            md,
                            t,
                            &CopyContext {
                                streaming: false,
                                state: state.clone(),
                                key: "panel-plan".into(),
                                copied: v.copied.clone(),
                                scale: v.scale,
                                sources: Default::default(),
                                zooms: Default::default(),
                            },
                            Look::Document,
                        ))
                }))
                .into_any_element()
        }
        PanelTab::Agents => super::agents_view::render(
            super::agents_view::View {
                runs: v.agents,
                selected: v.selected_agent.as_deref(),
                full: v.full,
                copied: v.copied.clone(),
                scale: v.scale,
                strip: v.agent_strip,
                strip_at: v.agent_strip_at,
                jumper_focus: v.agent_jumper_focus,
            },
            state.clone(),
            v.agents_open,
            v.ui_toggles,
            t,
        ),
        // The consolidated explorer: toolbar, filter, and tree (`explorer.rs`).
        PanelTab::Files => div()
            .size_full()
            .child(v.explorer.clone())
            .into_any_element(),
        PanelTab::Browser => div().size_full().child(v.browser.clone()).into_any_element(),
    };

    // The tab arrives from the side its place in the row is on: from the
    // right for a tab further along, from the left for one before it.
    let from_right = {
        let at = |tab: PanelTab| match tab {
            PanelTab::Session => 0,
            PanelTab::Plan => 1,
            PanelTab::Agents => 2,
            PanelTab::Files => 3,
            PanelTab::Browser => 4,
        };
        // (the tab before, the tab now): the pair only moves on a switch, so
        // the direction holds for the whole of its animation.
        LAST_TAB.with(|l| {
            let (prev, now) = l.get();
            if now == at(v.tab) {
                now >= prev
            } else {
                l.set((now, at(v.tab)));
                at(v.tab) >= now
            }
        })
    };
    let fills = matches!(v.tab, PanelTab::Browser | PanelTab::Agents | PanelTab::Files);
    let full_panel = v.full && can_full;
    div()
        .when(full_panel, |d| d.flex_1().min_w_0().w_full().h_full())
        .when(!full_panel, |d| {
            d.flex_none()
                .when(!v.below, |d| d.w(px(v.width)).h_full().border_l_1())
                .when(v.below, |d| d.w_full().h_full().border_t_1())
        })
        .flex()
        .flex_col()
        .bg(t.extra.panel)
        .border_color(t.colors.border)
        .child(header)
        .children(plan.as_ref().filter(|_| v.tab == PanelTab::Plan).map(|md| {
            plan_bar(
                t,
                &state,
                md,
                plan_at,
                all_plans.len(),
                v.source,
                v.copied.as_deref() == Some(PLAN_COPY),
                v.width,
            )
        }))
        .children(v.live.map(|line| {
            div()
                .flex_none()
                .px(t.space.md)
                .bg(ground)
                .child(line)
        }))
        .child(
            div()
                .id("panel-body")
                .flex_1()
                .min_h_0()
                .bg(ground)
                // The browser and the Agents inspector manage their own internal scroll
                // and pinned chrome; the other views scroll here.
                .map(|d| {
                    if fills {
                        d.flex().flex_col()
                    } else {
                        d.overflow_y_scroll()
                    }
                })
                // Each non-Agents view arrives as the capsule lands on it; the Agents
                // inspector skips the opacity fade so Split <-> Full toggles never flash.
                .child(if v.tab == PanelTab::Agents {
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .child(body)
                        .into_any_element()
                } else {
                    super::motion::tab_in(
                        div()
                            .when(fills, |d| d.flex_1().min_h_0().flex().flex_col())
                            .child(body),
                        SharedString::from(format!("panel-view-{:?}", v.tab)),
                        from_right,
                        t,
                    )
                }),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_task_hairline_fills_with_tasks_done() {
        assert_eq!(done_share(0, 0), 0.);
        assert_eq!(done_share(0, 4), 0.);
        assert_eq!(done_share(1, 4), 0.25);
        assert_eq!(done_share(4, 4), 1.);
        assert_eq!(done_share(5, 4), 1.);
    }
    use serde_json::json;

    fn reply(calls: &[(&str, serde_json::Value)]) -> Vec<Message> {
        vec![Message::Assistant {
            blocks: calls
                .iter()
                .map(|(n, i)| Block::Tool(crate::backend::tool_call(n, i)))
                .collect(),
        }]
    }

    #[test]
    fn the_plan_and_tasks_come_from_their_tool_calls() {
        let m = reply(&[
            (
                "ExitPlanMode",
                json!({"plan": "# Plan\n\n1. Read\n2. Write"}),
            ),
            (
                "TodoWrite",
                json!({"todos": [
                    {"content": "Read", "status": "completed"},
                    {"content": "Write", "status": "in_progress"},
                    {"content": "Test", "status": "pending"}
                ]}),
            ),
        ]);
        assert_eq!(plans(&m).pop().unwrap(), "# Plan\n\n1. Read\n2. Write");
        let t = todos(&m);
        assert_eq!(t.len(), 3);
        assert_eq!(t[0], (ToolStatus::Done, "Read".into()));
        assert_eq!(t[1].0, ToolStatus::Running);
        assert_eq!(t[2], (ToolStatus::Declined, "Test".into()));
    }

    #[test]
    fn forge_is_browsing_while_a_browser_tool_runs() {
        let mut m = reply(&[(
            "mcp__kodact-browser__navigate",
            json!({"url": "https://a.example"}),
        )]);
        assert!(agent_browsing(&m, true));
        // The same call, its turn over without a result: not browsing.
        assert!(!agent_browsing(&m, false));
        if let Message::Assistant { blocks } = &mut m[0] {
            if let Block::Tool(t) = &mut blocks[0] {
                t.status = ToolStatus::Done;
            }
        }
        assert!(!agent_browsing(&m, true));
    }

    #[test]
    fn a_browser_call_from_an_earlier_turn_is_not_browsing() {
        // An earlier turn's call left running, then you asked something new
        // and KodAct is working on that without the browser.
        let mut m = reply(&[(
            "mcp__kodact-browser__navigate",
            json!({"url": "https://a.example"}),
        )]);
        m.push(Message::user(
            "now something else".into(),
            std::time::SystemTime::now(),
        ));
        assert!(!agent_browsing(&m, true));
    }

    #[test]
    fn files_are_listed_newest_first_once_each() {
        let f = |n: &str, c: &str| {
            Block::File(FileRef {
                name: n.to_string().into(),
                path: None,
                content: c.to_string().into(),
                bytes: None,
            })
        };
        let m = vec![
            Message::Assistant {
                blocks: vec![f("plan.md", "v1"), f("data.xlsx", "")],
            },
            Message::Assistant {
                blocks: vec![f("plan.md", "v2")],
            },
        ];
        let l = files(&m);
        assert_eq!(l.len(), 2);
        assert_eq!(
            (l[0].name.as_ref(), l[0].content.as_ref()),
            ("plan.md", "v2")
        );
    }
}
