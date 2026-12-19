//! The Session tab of the side panel (the Lens's first view), as Claude
//! Code's session column: what you'd want to read at a glance, in cards
//! that fold.
//!
//! - **Environment**: where the agent runs (this computer, or the remote
//!   host), the folder it works in, and its branch.
//! - **Context**: how full the window is, a bar in a colour per part, and
//!   each part in tokens and per cent (KodAct CLI's own count,
//!   `get_context_usage`); the tools, memory files and skills behind them.
//! - **Used in this chat**: what the chat is wired to (`wiring.rs`): the
//!   model, the shell, the skills it called, the MCP servers it used (their
//!   tools in the tooltip) and its sub-agents, each a click from its run in
//!   the Agents view; whatever is in use right now glows, a pulse on its wire.
//! - **Changes**: what the chat changed, file by file, with Create PR.
//!
//! Each card's header names it with an icon and, folded, says its gist at
//! its end (how full the context is, how many servers are up). A card with
//! nothing yet starts folded ("none yet") and opens itself once it has
//! something, unless you folded or opened it yourself.

use gpui::{div, prelude::*, px, relative, AnyElement, Entity, FontWeight, Hsla, SharedString};

use super::icon;
use crate::context::ContextUsage;
use crate::state::{AppState, Block, Message, ToolKind, ToolStatus};
use crate::theme::Theme;

/// A file the chat changed, with its first change in the transcript.
struct Changed {
    target: SharedString,
    name: SharedString,
    /// As the card lists it: the folder and the name ("ui/markdown.rs").
    label: SharedString,
    adds: usize,
    dels: usize,
    at: (usize, usize),
    /// Where it last changed, to order the card.
    last: (usize, usize),
}

/// Each file the chat edited or wrote, the one changed last first: the
/// change under way tops the card.
fn changes(messages: &[Message]) -> Vec<Changed> {
    let mut out: Vec<(SharedString, Changed)> = vec![];
    for (m, msg) in messages.iter().enumerate() {
        let Message::Assistant { blocks } = msg else {
            continue;
        };
        for (b, block) in blocks.iter().enumerate() {
            let Block::Tool(c) = block else { continue };
            if !matches!(c.kind, ToolKind::Edit | ToolKind::Write) || c.status != ToolStatus::Done {
                continue;
            }
            let adds = c
                .diff
                .iter()
                .filter(|l| l.kind == crate::state::DiffKind::Add)
                .count();
            let dels = c
                .diff
                .iter()
                .filter(|l| l.kind == crate::state::DiffKind::Del)
                .count();
            match out.iter_mut().find(|(t, _)| *t == c.target) {
                Some((_, f)) => {
                    f.adds += adds;
                    f.dels += dels;
                    f.last = (m, b);
                }
                None => {
                    let name = c
                        .target
                        .rsplit(['/', '\\'])
                        .next()
                        .unwrap_or(&c.target)
                        .to_string();
                    let parts: Vec<&str> = c.target.split(['/', '\\']).filter(|p| !p.is_empty()).collect();
                    let label = parts[parts.len().saturating_sub(2)..].join("/");
                    out.push((
                        c.target.clone(),
                        Changed {
                            target: c.target.clone(),
                            label: label.into(),
                            name: name.into(),
                            adds,
                            dels,
                            at: (m, b),
                            last: (m, b),
                        },
                    ));
                }
            }
        }
    }
    out.sort_by(|a, b| b.1.last.cmp(&a.1.last));
    out.into_iter().map(|(_, f)| f).collect()
}

/// What a chat used, from its transcript: skills by name, MCP servers with
/// the tools of theirs it called, and sub-agents (their task), each with
/// how many times.
#[derive(Default, Debug, PartialEq)]
struct Used {
    skills: Vec<(String, usize)>,
    mcp: Vec<(String, usize, Vec<String>)>,
    agents: Vec<(String, usize)>,
}

/// Count `name` in `list`, adding it on first sight (order of first use).
fn tally(list: &mut Vec<(String, usize)>, name: &str) {
    match list.iter_mut().find(|(n, _)| n == name) {
        Some((_, k)) => *k += 1,
        None => list.push((name.to_string(), 1)),
    }
}

/// An MCP server's name as a person reads it: KodAct's own without their
/// prefix (`kodact-browser` is "browser").
fn server_name(server: &str) -> String {
    server
        .strip_prefix("kodact-")
        .or_else(|| server.strip_prefix("forge-"))
        .unwrap_or(server)
        .to_string()
}

fn used(messages: &[Message]) -> Used {
    let mut u = Used::default();
    for msg in messages {
        let Message::Assistant { blocks } = msg else {
            continue;
        };
        for block in blocks {
            let Block::Tool(c) = block else { continue };
            if c.kind != ToolKind::Other {
                continue;
            }
            let target = c.target.as_ref();
            if let Some(skill) = target.strip_prefix("skill ") {
                tally(&mut u.skills, skill);
            } else if let Some(rest) = target.strip_prefix("mcp__") {
                let mut parts = rest.splitn(2, "__");
                let server = server_name(parts.next().unwrap_or(""));
                let tool = parts.next().unwrap_or("").replace('_', " ");
                match u.mcp.iter_mut().find(|(s, _, _)| *s == server) {
                    Some((_, k, tools)) => {
                        *k += 1;
                        if !tool.is_empty() && !tools.contains(&tool) {
                            tools.push(tool);
                        }
                    }
                    None => u
                        .mcp
                        .push((server, 1, if tool.is_empty() { vec![] } else { vec![tool] })),
                }
            } else if matches!(target, "Task" | "Agent") {
                let task = c.note.as_deref().unwrap_or("a sub-agent");
                tally(&mut u.agents, task);
            }
        }
    }
    u
}

/// The colour a part of the context takes in the bar and its legend.
fn part_colour(name: &str, t: &Theme) -> Hsla {
    // Calm, with one colour: the conversation (what you and KodAct wrote)
    // in the accent, every other part a step of grey, from the quiet system
    // prompt up to memory. The 1px gaps between the parts keep the steps
    // apart. The bar and the legend take the same colour.
    let grey = |k: f32| t.colors.text.opacity(k);
    match name {
        "Messages" => t.extra.accent,
        n if n.starts_with("System") => grey(0.30),
        n if n.starts_with("MCP") => grey(0.55),
        n if n.contains("tools") || n.starts_with("Tools") => grey(0.42),
        "Skills" => grey(0.68),
        n if n.starts_with("Memory") => grey(0.82),
        _ => grey(0.36),
    }
}

/// A section: its name and a chevron (a click folds it), then its body.
/// Sections sit on the panel itself, one hairline between them, with no
/// fill or frame of their own: the names carry the structure. A folded
/// section's name is quiet and brightens under the pointer; an open one's
/// body rises into place as it opens.
fn card(
    t: &Theme,
    state: &Entity<AppState>,
    (glyph, name): (&'static str, &'static str),
    gist: Option<String>,
    folded: bool,
    // The first section has no hairline above it.
    first: bool,
    // Something at the header's end that says the section in a glance (counts).
    trail: Option<AnyElement>,
    body: AnyElement,
) -> AnyElement {
    let strong = t.colors.text_strong;
    let st = state.clone();
    div()
        .flex()
        .flex_col()
        .when(!first, |d| d.border_t_1().border_color(t.colors.border))
        .child(
            div()
                .id(SharedString::from(format!("session-{name}")))
                .map(|d| super::button::reachable(d, t))
                .role(gpui::accesskit::Role::Button)
                .aria_label(SharedString::from(format!(
                    "{name} section, {}",
                    if folded { "collapsed" } else { "expanded" }
                )))
                .flex()
                .items_center()
                .gap(t.space.sm)
                .h(t.size.card_head)
                .cursor_pointer()
                .text_size(t.text.body_sm)
                .font_weight(FontWeight::MEDIUM)
                .text_color(if folded { t.colors.text_muted } else { strong })
                .hover(move |d| d.text_color(strong))
                .child(super::button::disclosure(
                    &format!("session-{name}"),
                    !folded,
                    t.size.chevron,
                    t.colors.text_subtle,
                    t,
                ))
                .child(icon(glyph, t.size.icon_sm, t.colors.text_subtle))
                .child(div().flex_none().whitespace_nowrap().child(name))
                // Folded, the section still says its gist at the end; open,
                // its body says it.
                .child(div().flex_1())
                // (Open, the Environment section's Runs on row says where
                // it runs, so its gist shows only folded.)
                .children(gist.filter(|_| gist_shows(name, folded)).map(|g| {
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .font_weight(FontWeight::NORMAL)
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_subtle)
                        .child(g)
                }))
                .children(trail)
                .on_click(move |_, _, cx| {
                    st.update(cx, |s, cx| s.set_session_card_folded(name, !folded, cx))
                }),
        )
        // It folds open and shut under its header, as every section does.
        .children(super::motion::fold(&format!("session-fold-{name}"), !folded, t, move || {
            Some(div().pb(t.space.md).child(body).into_any_element())
        }))
        .into_any_element()
}

/// Whether a card's header says its gist: folded always (the summary of
/// what it hides); open only where the body has no row that says the same.
fn gist_shows(name: &str, folded: bool) -> bool {
    folded || matches!(name, "Context" | "Used in this chat")
}

/// The Folder row of a chat with no folder.
const NO_FOLDER: &str = "None (plain chat)";

/// The Environment card's body, as a key-value grid: where the agent runs,
/// its folder and its branch. The first two open what they name (the remote
/// menu, moving the chat to another project).
fn environment(
    t: &Theme,
    state: &Entity<AppState>,
    s: &AppState,
    chat: usize,
    project: usize,
) -> AnyElement {
    let hover = t.colors.text_strong;
    let folder = s.project(project).filter(|p| !p.scratch);
    // A chat in its own worktree works there, on its own branch.
    let worktree = s.chat_worktree(chat).cloned();
    // A label and its value; a long value (a deep folder, a long branch)
    // runs onto more lines rather than hiding its middle, and the label
    // stays level with its first line.
    let line = |label: &'static str, value: gpui::AnyElement| {
        div()
            .flex()
            .items_start()
            .gap(t.space.snug)
            .child(
                div()
                    .w(t.size.kv_label)
                    .flex_none()
                    .min_h(t.size.control)
                    .flex()
                    .items_center()
                    .text_color(t.colors.text_subtle)
                    .child(label),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h(t.size.control)
                    .flex()
                    .items_center()
                    .gap(t.space.tight)
                    .text_color(t.colors.text_body)
                    .child(value),
            )
    };
    let text = |words: SharedString| {
        div()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .child(words)
            .into_any_element()
    };
    // A branch in mono like the folder, whole: a long one runs onto a
    // second line.
    let branch_text = |words: SharedString| {
        div()
            .min_w_0()
            .py(px(3.))
            .font_family(t.font_mono.clone())
            .text_size(t.text.caption)
            .child(words)
            .into_any_element()
    };
    let runs_on = s.chat_remote(chat).map_or("This computer".to_string(), |r| r.target.dotted());
    // The folder in full (what a click copies), and as the row shows it:
    // its end, which names the place, rather than its start.
    let (full, far): (Option<String>, bool) = match &worktree {
        Some(w) => match w.remote() {
            Some(r) => (Some(r.path), true),
            None => (Some(w.path.display().to_string()), false),
        },
        // A remote folder reads as its own path there.
        None => match folder.map(|p| (p, crate::remote::Remote::parse(&p.path))) {
            Some((_, Some(r))) => (Some(r.path), true),
            Some((p, None)) => (Some(p.path.display().to_string()), false),
            None => (None, false),
        },
    };
    let shown = match &full {
        Some(f) if far => f.clone(),
        Some(f) => super::paths::home_short(std::path::Path::new(f)),
        None => NO_FOLDER.to_string(),
    };
    let folder_tip: SharedString = match &full {
        Some(f) => f.clone().into(),
        None => "Move the chat to another project".into(),
    };
    // How far the branch is from its upstream, when the repository has been
    // read for this project (`git_status.rs`): "↑2 ↓1", nothing when level.
    let drift = s
        .repo
        .as_ref()
        .filter(|(id, _)| *id == project)
        .and_then(|(_, r)| r.as_ref().as_ref())
        .map(|r| {
            [(r.ahead, "↑"), (r.behind, "↓")]
                .iter()
                .filter(|(n, _)| *n > 0)
                .map(|(n, sign)| format!("{sign}{n}"))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|d| !d.is_empty());
    let st = state.clone();
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .text_size(t.text.body_sm)
        .child(line(
            "Runs on",
            {
                let bg_hover = t.colors.hover;
                div()
                    .id("session-remote")
                    .map(|d| super::button::reachable(d, t))
                    .role(gpui::accesskit::Role::Button)
                    .aria_label(SharedString::from(format!(
                        "Runs on {runs_on}, open remote connection"
                    )))
                    .min_w_0()
                    .px(t.space.xs)
                    .mx(-t.space.xs)
                    .rounded(t.radius.small)
                    .flex()
                    .items_center()
                    .gap(t.space.tight)
                    .cursor_pointer()
                    .hover(move |d| d.bg(bg_hover).text_color(hover))
                    .tooltip(|w, cx| {
                        let shortcut = super::shortcuts::keys("secondary-alt-o").join("+");
                        gpui::component::tooltip::Tooltip::new(format!(
                            "Remote connection ({shortcut})"
                        ))
                        .build(w, cx)
                    })
                    .child(div().min_w_0().flex_1().child(text(runs_on.into())))
                    .child(super::icon(
                        "icons/chevron-right.svg",
                        t.size.icon_xs,
                        t.colors.text_subtle,
                    ))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(crate::OpenRemoteMenu), cx)
                    })
                    .into_any_element()
            },
        ))
        .child(line(
            "Folder",
            div()
                .group("session-folder-row")
                .flex()
                .items_center()
                .gap(t.space.tight)
                .min_w_0()
                .child(
                    // A click moves the chat to another project, as it
                    // always has; the whole path is in the tooltip.
                    div()
                        .id("session-folder")
                        .map(|d| super::button::reachable(d, t))
                        .role(gpui::accesskit::Role::Button)
                        .aria_label("Move the chat to another project")
                        .min_w_0()
                        .cursor_pointer()
                        // One face per kind of value: a path in mono, words
                        // in the body's sans.
                        .when(full.is_some(), |d| {
                            d.font_family(t.font_mono.clone()).text_size(t.text.caption)
                        })
                        .hover(move |d| d.text_color(hover))
                        .tooltip(move |w, cx| {
                            gpui::component::tooltip::Tooltip::new(folder_tip.clone()).build(w, cx)
                        })
                        // Whole: a deep folder runs onto a second line.
                        .child(div().min_w_0().py(px(3.)).child(SharedString::from(shown)))
                        .on_click({
                            let st = st.clone();
                            move |ev, _, cx| move_chat(&st, chat, ev.position(), cx)
                        }),
                )
                // Copying the whole path is this small button, shown while
                // the line is hovered.
                .when_some(full.clone(), |d, full| {
                    let st = st.clone();
                    d.child(
                        div()
                            .flex_none()
                            .invisible()
                            .group_hover("session-folder-row", |d| d.visible())
                            .child(
                                super::button::Button::icon(
                                    "session-copy-folder",
                                    "icons/copy.svg",
                                    "Copy the folder's path",
                                )
                                .compact()
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                        full.clone(),
                                    ));
                                    st.update(cx, |s, cx| s.show_toast("Path copied", cx));
                                }),
                            ),
                    )
                })
                .into_any_element(),
        ))
        .when_some(worktree.clone(), |d, w| {
            d.child(line(
                "Branch",
                div()
                    .flex()
                    .items_center()
                    .gap(t.space.tight)
                    .min_w_0()
                    .child(icon("icons/git-branch.svg", t.size.icon_xs, t.colors.text_subtle))
                    .child(branch_text(w.branch.clone().into()))
                    .into_any_element(),
            ))
        })
        .when(worktree.is_none() && folder.is_some() && !s.branch.is_empty(), |d| {
            d.child(line(
                "Branch",
                div()
                    .flex()
                    .items_center()
                    .gap(t.space.tight)
                    .min_w_0()
                    .child(icon("icons/git-branch.svg", t.size.icon_xs, t.colors.text_subtle))
                    .child(branch_text(s.branch.clone()))
                    .children(drift.map(|d| {
                        div()
                            .flex_none()
                            .text_color(t.colors.text_subtle)
                            .child(d)
                    }))
                    .into_any_element(),
            ))
        })
        .into_any_element()
}

/// Opens the chat menu at `at` on its Move list.
fn move_chat(state: &Entity<AppState>, chat: usize, at: gpui::Point<gpui::Pixels>, cx: &mut gpui::App) {
    state.update(cx, |s, cx| {
        s.chat_menu_from(chat, at, cx);
        s.show_chat_sub(Some(crate::state::ChatSub::Move), cx);
    })
}

pub(super) const PR_PROMPT: &str = "Commit these changes on a new branch, push it, and open a pull request with gh: a clear title, and a summary of what changed and why.";

/// The most nodes the wiring draws before it sums up the rest.
const WIRED: usize = 8;

/// What the chat is wired to (`wiring.rs`): the model, the shell, each MCP
/// server and skill it called, and its sub-agents, each glowing while it is
/// in use; an agent's node opens its run in the Agents view.
fn used_card(
    t: &Theme,
    state: &Entity<AppState>,
    s: &AppState,
    c: &crate::state::Chat,
    u: &Used,
    runs: Option<&Vec<crate::state::AgentRun>>,
) -> AnyElement {
    use super::wiring::{Kind, Node};
    let runs = runs.filter(|r| !r.is_empty());
    // Heat only while it truly works: waiting on you, nothing runs.
    let busy = s.status(c) == crate::state::ChatStatus::Working;
    // What runs right now: the newest reply's calls still running.
    let running: Vec<&crate::state::ToolCall> = if busy {
        c.messages
            .iter()
            .rev()
            .find_map(|m| match m {
                Message::Assistant { blocks } => Some(blocks),
                _ => None,
            })
            .map(|blocks| {
                blocks
                    .iter()
                    .filter_map(|b| match b {
                        Block::Tool(call) if call.status == ToolStatus::Running => Some(call),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    } else {
        vec![]
    };
    let shell_runs = c
        .messages
        .iter()
        .filter_map(|m| match m {
            Message::Assistant { blocks } => Some(blocks),
            _ => None,
        })
        .flatten()
        .filter(|b| matches!(b, Block::Tool(call) if call.kind == ToolKind::Bash))
        .count();
    let mut nodes: Vec<Node> = vec![];
    if let Some(p) = s.active_profile() {
        nodes.push(Node {
            kind: Kind::Model,
            name: p.display().to_string().into(),
            count: 0,
            // The model works whenever the chat does.
            hot: busy,
            state: None,
            when: None,
            tip: None,
            on_click: None,
        });
    }
    if shell_runs > 0 {
        // Where its commands run: the remote's name, or this computer.
        let place = s.chat_remote(c.id).map(|r| match r.target {
            crate::remote::Target::Wsl(_) => "wsl",
            crate::remote::Target::Ssh(_) => "ssh",
            crate::remote::Target::Container { .. } => "container",
        });
        nodes.push(Node {
            kind: Kind::Shell,
            name: match &place {
                Some(p) => format!("bash · {p}").into(),
                None => "bash".into(),
            },
            count: shell_runs,
            hot: running.iter().any(|call| call.kind == ToolKind::Bash),
            state: None,
            when: None,
            tip: Some(
                format!("Runs on {}", place.unwrap_or_else(|| "this computer".into())).into(),
            ),
            on_click: None,
        });
    }
    for (server, n, tools) in &u.mcp {
        let hot = running.iter().any(|call| {
            call.target
                .strip_prefix("mcp__")
                .and_then(|rest| rest.split("__").next())
                .is_some_and(|raw| server_name(raw) == *server)
        });
        nodes.push(Node {
            kind: Kind::Mcp,
            name: server.clone().into(),
            count: *n,
            hot,
            state: None,
            when: None,
            tip: Some(if tools.is_empty() {
                SharedString::from(server.clone())
            } else {
                SharedString::from(format!("{server}: {}", tools.join(", ")))
            }),
            on_click: None,
        });
    }
    for (name, n) in &u.skills {
        let hot = running
            .iter()
            .any(|call| call.target.strip_prefix("skill ") == Some(name.as_str()));
        nodes.push(Node {
            kind: Kind::Skill,
            name: name.clone().into(),
            count: *n,
            hot,
            state: None,
            when: None,
            tip: None,
            on_click: None,
        });
    }
    match runs {
        Some(runs) => {
            for r in runs {
                let (st, id) = (state.clone(), r.id.clone());
                let words = if r.task.is_empty() {
                    r.kind.clone()
                } else {
                    r.task.clone()
                };
                let tip = format!("{words} · open its run in Agents");
                nodes.push(Node {
                    kind: Kind::Agent,
                    name: words.into(),
                    count: 0,
                    hot: r.ended.is_none(),
                    state: Some(if r.ended.is_none() { "running" } else { "done" }.into()),
                    when: Some(super::wiring::ago(r.ended.unwrap_or(r.started))),
                    tip: Some(tip.into()),
                    on_click: Some(Box::new(move |cx: &mut gpui::App| {
                        st.update(cx, |s, cx| s.select_agent(&id, cx))
                    })),
                });
            }
        }
        None => {
            for (task, n) in &u.agents {
                nodes.push(Node {
                    kind: Kind::Agent,
                    name: task.clone().into(),
                    count: *n,
                    hot: false,
                    state: None,
                    when: None,
                    tip: None,
                    on_click: None,
                });
            }
        }
    }
    if nodes.is_empty() {
        return div()
            .text_size(t.text.body_sm)
            .text_color(t.colors.text_muted)
            .child("Skills, MCP tools and sub-agents this chat calls show here.")
            .into_any_element();
    }
    // Past what fits, the rest summed up as one node (the hot ones kept).
    if nodes.len() > WIRED {
        nodes.sort_by_key(|n| !n.hot);
        let rest = nodes.split_off(WIRED - 1);
        nodes.push(Node {
            kind: Kind::More,
            name: format!("{} more", rest.len()).into(),
            count: 0,
            hot: false,
            state: None,
            when: None,
            tip: Some(
                rest.iter()
                    .map(|n| n.name.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
                    .into(),
            ),
            on_click: None,
        });
    }
    div()
        .pt(t.space.xs)
        .child(super::wiring::render(t, nodes, &c.id.to_string()))
        .into_any_element()
}

fn context(t: &Theme, u: &ContextUsage, chat: usize) -> AnyElement {
    use gpui::AnimationExt as _;
    let window = u.window.max(1);
    // The bar fills, and each count climbs, as the context grows: a glide
    // as long as the panel's own (`panel_in_ms`).
    let ms = t.size.panel_in_ms;
    let share = |n: u64| relative((n as f32 / window as f32).clamp(0.004, 1.));
    // The reserved headroom: drawn hollow, never filled like a part, because
    // it is room kept free, not room used.
    let reserved = t.colors.text_subtle;
    let hollow = |d: gpui::Div| d.border_1().border_color(reserved).bg(t.colors.surface);
    // The bar: each part in its colour from the left, the free space the
    // track, and the compaction buffer hollow at the window's far end.
    let parts: Vec<(Hsla, f32, f32)> = u
        .categories
        .iter()
        .filter(|(_, n)| *n > 0)
        .map(|(name, n)| {
            let to = (*n as f32 / window as f32).clamp(0.004, 1.);
            let from = super::motion::glide_from(&format!("ctx-share-{chat}-{name}"), to, ms);
            (part_colour(name, t), from, to)
        })
        .collect();
    let used = u.used();
    let fill = div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .gap(px(1.))
        .with_animation(
            SharedString::from(format!("ctx-bar-{chat}-{used}")),
            gpui::Animation::new(std::time::Duration::from_millis(super::motion::played(ms))),
            move |d, k| {
                let e = super::motion::ease_out(k);
                d.children(parts.iter().map(|(colour, from, to)| {
                    div().h_full().w(relative(from + (to - from) * e)).bg(*colour)
                }))
            },
        );
    let bar = div()
        .relative()
        .flex()
        .w_full()
        .h(px(6.))
        .rounded(t.radius.pill)
        .overflow_hidden()
        .bg(t.colors.border)
        .child(fill)
        .when(u.buffer() > 0, |d| {
            d.child(div().flex_1())
                .child(hollow(div().h_full().w(share(u.buffer())).rounded_r(t.radius.pill)))
        });
    // A row: the swatch, the name, the tokens (the value that matters) and
    // their share, dimmer.
    let row = |swatch: gpui::Div, name: String, n: u64, quiet: bool| {
        let key = format!("ctx-n-{chat}-{name}");
        div()
            .flex()
            .items_center()
            .gap(t.space.sm)
            .min_h(px(22.))
            .text_size(t.text.body_sm)
            .text_color(if quiet {
                t.colors.text_muted
            } else {
                t.colors.text
            })
            .child(swatch.flex_none().size(px(8.)).rounded(px(2.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(name),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(48.))
                    .flex()
                    .justify_end()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if quiet {
                        t.colors.text_muted
                    } else {
                        t.colors.text_strong
                    })
                    .child(super::motion::gliding(key.clone(), n as f32, ms, |v| {
                        crate::context::short(v.round() as u64)
                    })),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(36.))
                    .flex()
                    .justify_end()
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_subtle)
                    .child(super::motion::gliding(format!("{key}-pc"), n as f32, ms, move |v| {
                        crate::context::percent(v.round() as u64, window)
                    })),
            )
    };
    div()
        .flex()
        .flex_col()
        .gap(t.space.sm)
        .child(bar)
        .child(div().flex().flex_col().children(
            u.categories
                .iter()
                .map(|(name, n)| row(div().bg(part_colour(name, t)), name.clone(), *n, false)),
        ))
        // Kept apart from what is used: a hairline, then the buffer, hollow.
        .when(u.buffer() > 0, |d| {
            d.child(
                div()
                    .pt(t.space.xs)
                    .border_t_1()
                    .border_color(t.colors.border)
                    .child(row(
                        hollow(div()),
                        "Reserved for autocompact".into(),
                        u.buffer(),
                        true,
                    )),
            )
        })
        .into_any_element()
}

/// A changed file's mark in the Session panel: code, text, data, or a page.
fn quiet_kind(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map_or("", |(_, e)| e).to_ascii_lowercase();
    match ext.as_str() {
        "md" | "txt" | "rst" | "adoc" => "icons/file-text.svg",
        "json" | "toml" | "yaml" | "yml" | "lock" => "icons/file-json.svg",
        "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" => "icons/file-image.svg",
        "csv" | "xlsx" => "icons/file-spreadsheet.svg",
        "sh" | "bash" | "ps1" => "icons/file-terminal.svg",
        "" => "icons/file.svg",
        _ => "icons/file-code.svg",
    }
}

fn changed(
    t: &Theme,
    state: &Entity<AppState>,
    chat: usize,
    busy: bool,
    files: &[Changed],
    pr: bool,
) -> AnyElement {
    let hover = t.colors.hover;
    if files.is_empty() {
        return div()
            .text_size(t.text.body_sm)
            .text_color(t.colors.text_muted)
            .child("No files changed yet.")
            .into_any_element();
    }
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .children(files.iter().enumerate().map(|(i, f)| {
            let (st, (m, b)) = (state.clone(), f.at);
            let st_diff = state.clone();
            let target = f.target.clone();
            let diff_msg = f.last.0;
            let grp: SharedString = format!("session-file-row-{i}").into();
            // A file changed meanwhile rises in at the top, as the rest
            // make room.
            let id = SharedString::from(format!("session-file-in-{}", f.label));
            let row = div()
                .id(("session-file", i))
                .map(|d| super::button::reachable(d, t))
                .group(grp.clone())
                .flex()
                .items_center()
                .gap(t.space.sm)
                .min_h(px(24.))
                .px(px(2.))
                .rounded(t.radius.button)
                .cursor_pointer()
                .hover(move |d| d.bg(hover))
                .tooltip(|w, cx| {
                    gpui::component::tooltip::Tooltip::new("Jump to edit in chat").build(w, cx)
                })
                .text_size(t.text.body_sm)
                .text_color(t.colors.text)
                // A quiet Tabler mark for its kind, grey as the rest of
                // the panel: the names and counts carry the row.
                .child(super::icon(quiet_kind(&f.name), t.size.icon_sm, t.colors.text_muted))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(f.label.clone()),
                )
                .child(super::message::diff_counts(f.adds, f.dels, t))
                .when(f.adds > 0 || f.dels > 0, |d| {
                    d.child(
                        div()
                            .flex_none()
                            .invisible()
                            .group_hover(grp.clone(), |d| d.visible())
                            .child(
                                super::button::Button::icon(
                                    ("session-file-diff", i),
                                    "icons/panel-right.svg",
                                    "Open diff in side panel",
                                )
                                .compact()
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    st_diff.update(cx, |s, cx| {
                                        s.open_change(chat, diff_msg, &target, None, cx)
                                    });
                                }),
                            ),
                    )
                })
                // To where it changed, in the conversation.
                .on_click(move |_, _, cx| st.update(cx, |s, cx| s.jump_to_block(m, b, cx)));
            super::motion::row_in_full(row, id, i, t)
        }))
        // Create PR, across the card's foot, once the work is done.
        .when(pr, |d| {
            let st = state.clone();
            let mut pr_btn = super::button::Button::secondary("session-pr", "Create PR")
                .compact()
                .with_icon("icons/git-pull-request.svg")
                .animated(true)
                .disabled(busy)
                .on_click(move |_, _, cx| {
                    st.update(cx, |s, cx| {
                        s.confirm = Some(crate::state::Confirm::CreatePr { chat });
                        cx.notify();
                    })
                });
            if busy {
                pr_btn = pr_btn.describe("Wait for the reply to finish").tooltip(true);
            }
            d.child(div().pt(t.space.sm).child(pr_btn))
        })
        .into_any_element()
}

/// The Session tab's body for chat `chat`: its cards (the side panel's Lens
/// carries the title row).
pub fn body(t: &Theme, state: &Entity<AppState>, s: &AppState, chat: usize) -> AnyElement {
    let Some(c) = s.chats.iter().find(|c| c.id == chat) else {
        return div().into_any_element();
    };
    // A card with nothing to show but its empty-state sentence starts
    // folded and opens by itself once it has content, unless you chose.
    let folded = |name: &str, empty: bool| {
        s.session_folded.iter().any(|f| *f == name)
            || (empty && !s.session_opened.iter().any(|f| *f == name))
    };
    let files = changes(&c.messages);
    let in_folder = s.project(c.project).is_some_and(|p| !p.scratch);
    let usage = s.context_usage.get(&chat);
    let did = used(&c.messages);
    let runs = s.agents.get(&chat);
    let agents = runs
        .map(|r| r.len())
        .filter(|n| *n > 0)
        .unwrap_or(did.agents.len());
    let context_empty = usage.is_none();
    // What the wiring would show: the model, the shell, servers, skills, agents.
    let ran_shell = c.messages.iter().any(|m| match m {
        Message::Assistant { blocks } => blocks
            .iter()
            .any(|b| matches!(b, Block::Tool(call) if call.kind == ToolKind::Bash)),
        _ => false,
    });
    let used_empty = s.active_profile().is_none()
        && !ran_shell
        && did.mcp.is_empty()
        && did.skills.is_empty()
        && agents == 0;
    // What the wiring draws: the model, the shell, each server, skill and agent.
    let nodes = usize::from(s.active_profile().is_some())
        + usize::from(ran_shell)
        + did.mcp.len()
        + did.skills.len()
        + agents;
    let changes_empty = files.is_empty();
    let none_yet = |empty: bool, gist: Option<String>| {
        if empty {
            Some("none yet".to_string())
        } else {
            gist
        }
    };
    let cards = div()
        .flex()
        .flex_col()
        .child(card(
            t,
            state,
            ("icons/server-2.svg", "Environment"),
            Some(s.chat_remote(chat).map_or("This computer".to_string(), |r| r.target.short())),
            folded("Environment", false),
            true,
            None,
            environment(t, state, s, chat, c.project),
        ))
        .child(card(
            t,
            state,
            ("icons/context-ring.svg", "Context"),
            none_yet(
                context_empty,
                usage.map(|u| format!("{} / {}", crate::context::short(u.used()), crate::context::short(u.window))),
            ),
            folded("Context", context_empty),
            false,
            None,
            match usage {
                Some(u) => context(t, u, chat),
                None => div()
                    .text_size(t.text.body_sm)
                    .text_color(t.colors.text_muted)
                    .child("KodAct counts what fills the context once the chat has a reply.")
                    .into_any_element(),
            },
        ))
        .child(card(
            t,
            state,
            ("icons/layers.svg", "Used in this chat"),
            none_yet(used_empty, Some(nodes.to_string())),
            folded("Used in this chat", used_empty),
            false,
            None,
            div()
                .flex()
                .flex_col()
                .gap(t.space.sm)
                .children(spend_line(t, c))
                .child(used_card(t, state, s, c, &did, runs))
                .into_any_element(),
        ))
        .children(c.worktree.as_ref().map(|wt| {
            let pending = s.wt_status.get(&chat);
            card(
                t,
                state,
                ("icons/git-branch.svg", "Worktree"),
                pending.map(|p| worktree_gist(p)),
                folded("Worktree", false),
                false,
                None,
                worktree_card(t, state, wt, pending, s.wt_busy.get(&chat).copied(), chat),
            )
        }))
        .child(card(
            t,
            state,
            ("icons/file-pen.svg", "Changes"),
            // As the sidebar's row says it: "2 files", then +N −N.
            none_yet(
                changes_empty,
                Some(format!("{} file{}", files.len(), if files.len() == 1 { "" } else { "s" })),
            ),
            folded("Changes", changes_empty),
            false,
            (!files.is_empty()).then(|| {
                let (adds, dels) = files
                    .iter()
                    .fold((0, 0), |(a, d), f| (a + f.adds, d + f.dels));
                super::message::diff_counts(adds, dels, t).into_any_element()
            }),
            // A worktree chat finishes its work from the Worktree card.
            changed(t, state, chat, s.busy(), &files, in_folder && c.worktree.is_none()),
        ));
    div()
        .px(t.space.md)
        .pb(t.space.md)
        .child(cards)
        .into_any_element()
}

/// The step a worktree's card puts forward, filled: commit what changed,
/// then open a pull request; merging back stays a choice, never the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NextStep {
    Commit,
    OpenPr,
}

fn next_step(p: &crate::worktree::Pending) -> Option<NextStep> {
    if p.dirty > 0 {
        Some(NextStep::Commit)
    } else if p.ahead > 0 && p.unpushed != Some(0) {
        Some(NextStep::OpenPr)
    } else {
        None
    }
}

/// The Worktree card folded: what waits, in a few words.
fn worktree_gist(p: &crate::worktree::Pending) -> String {
    if p.dirty > 0 {
        format!("{} to commit", p.dirty)
    } else if p.ahead > 0 {
        format!("{} ahead", p.ahead)
    } else {
        "up to date".into()
    }
}

/// The Worktree card: the branch and its base, what it holds, and the
/// steps that finish the chat's work (commit, push, pull request, merge).
fn worktree_card(
    t: &Theme,
    state: &Entity<AppState>,
    wt: &crate::worktree::Worktree,
    pending: Option<&crate::worktree::Pending>,
    busy: Option<&'static str>,
    chat: usize,
) -> AnyElement {
    let p = pending.cloned().unwrap_or_default();
    let next = pending.and_then(next_step);
    let off = busy.is_some();
    let button = |id: &'static str, label: &'static str, glyph: &'static str, step: Option<NextStep>| {
        // The step put forward is filled and carries its icon; the rest stay
        // plain, so the four fit one line.
        if step.is_some() && step == next {
            super::button::Button::primary(id, label).compact().with_icon(glyph)
        } else {
            super::button::Button::secondary(id, label).compact()
        }
    };
    let act = |f: fn(&mut AppState, usize, &mut gpui::Context<AppState>)| {
        let st = state.clone();
        move |_: &gpui::ClickEvent, _: &mut gpui::Window, cx: &mut gpui::App| {
            st.update(cx, |s, cx| f(s, chat, cx))
        }
    };
    let line = match (busy, pending) {
        (Some(doing), _) => doing.to_string(),
        (None, Some(p)) => p.summary(&wt.base),
        (None, None) => "Reading what it holds…".into(),
    };
    div()
        .flex()
        .flex_col()
        .gap(t.space.sm)
        .child(
            div()
                .flex()
                .items_center()
                .gap(t.space.xs)
                .min_w_0()
                .text_size(t.text.caption)
                .child(icon("icons/git-branch.svg", t.size.icon_xs, t.colors.text_muted))
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .font_family(t.font_mono.clone())
                        .text_color(t.colors.text)
                        .child(wt.branch.clone()),
                )
                .child(div().flex_none().text_color(t.colors.text_muted).child("into"))
                .child(
                    div()
                        .flex_none()
                        .font_family(t.font_mono.clone())
                        .text_color(t.colors.text)
                        .child(wt.base.clone()),
                ),
        )
        .child(
            div()
                .text_size(t.text.body_sm)
                .text_color(t.colors.text_muted)
                .font_features(Theme::tabular_nums())
                .child(line),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(t.space.xs)
                .child(
                    button("wt-commit", "Commit…", "icons/git-commit-horizontal.svg", Some(NextStep::Commit))
                        .disabled(off || p.dirty == 0)
                        .loading(busy == Some("Committing…"))
                        .on_click(act(AppState::ask_commit_worktree)),
                )
                .child(
                    button("wt-push", "Push", "icons/arrow-up.svg", None)
                        .disabled(off || p.ahead == 0 || p.unpushed == Some(0))
                        .loading(busy == Some("Pushing…"))
                        .on_click(act(AppState::push_worktree)),
                )
                .child(
                    button("wt-pr", "Open PR", "icons/git-pull-request.svg", Some(NextStep::OpenPr))
                        .disabled(off || p.ahead == 0)
                        .loading(busy == Some("Opening a pull request…"))
                        .on_click(act(AppState::open_worktree_pr)),
                )
                .child(
                    button("wt-merge", "Merge…", "icons/git-merge.svg", None)
                        .disabled(off || p.ahead == 0 || p.dirty > 0)
                        .loading(busy == Some("Merging…"))
                        .on_click(act(AppState::ask_merge_worktree)),
                ),
        )
        .into_any_element()
}

/// What the chat has spent, quietly: tokens written over its turns, and
/// its cost when KodAct reported one ("~" when counted from the text).
fn spend_line(t: &Theme, c: &crate::state::Chat) -> Option<AnyElement> {
    let (written, estimated, cost) = c.spent();
    if written == 0 && cost.is_none() {
        return None;
    }
    let mut parts = vec![];
    if written > 0 {
        let tilde = if estimated { "~" } else { "" };
        parts.push(format!("{tilde}{} tokens written", crate::context::short(written)));
    }
    if let Some(c) = cost {
        parts.push(money(c));
    }
    Some(
        div()
            .flex()
            .items_center()
            .gap(t.space.sm)
            .px(t.space.xs)
            .text_size(t.text.caption)
            .text_color(t.colors.text_muted)
            .font_features(Theme::tabular_nums())
            .child("Spent")
            .child(div().text_color(t.colors.text).child(parts.join(" · ")))
            .into_any_element(),
    )
}

/// A cost as people read it: "$0.31", or "<$0.01" for less than a cent.
pub fn money(usd: f64) -> String {
    if usd < 0.005 {
        "<$0.01".into()
    } else {
        format!("${usd:.2}")
    }
}

/// How long the sheen takes to cross the live line's track.
const SHEEN_MS: u64 = 1600;
/// The sheen's length, as a share of the track.
const SHEEN: f32 = 0.28;

/// The live line atop every side panel tab while chat `chat` works: the
/// ember mark, the
/// step in words (as the chat's working line words it) and how long the
/// turn has run, over a hairline track an ember sheen sweeps along. While
/// the reply waits on you, or at rest, nothing.
pub fn live_line(t: &Theme, s: &AppState, chat: usize) -> Option<AnyElement> {
    use super::activity::Activity;
    use gpui::AnimationExt as _;
    let c = s.chats.iter().find(|c| c.id == chat)?;
    let status = s.status(c);
    if !matches!(
        status,
        crate::state::ChatStatus::Working | crate::state::ChatStatus::NeedsYou
    ) {
        return None;
    }
    let (activity, words) = super::chat_view::step_of(s, c)
        .unwrap_or((Activity::Waiting, "Working".into()));
    let waits = status == crate::state::ChatStatus::NeedsYou || activity == Activity::AwaitingYou;
    // Waiting on you is said by the card itself, the line under it and the
    // title bar's "need you": the panel adds nothing while nothing runs.
    if waits {
        return None;
    }
    let since = s
        .turn_started(c.id)
        .map(|at| super::chat_view::elapsed(at.elapsed().as_secs()));
    let mark = super::lead(
        super::activity::heat(
            t,
            f32::from(t.size.icon_sm),
            SharedString::from(format!("session-live-mark-{}", c.id)),
        ),
        t,
    );
    let line = div()
        .flex()
        .items_center()
        .gap(t.space.tight)
        .h(t.size.card_head)
        .text_size(t.text.body_sm)
        .child(mark)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.colors.text_strong)
                .child(words),
        )
        .children(since.map(|e| {
            div()
                .flex_none()
                .font_family(t.font_mono.clone())
                .text_size(t.text.caption)
                .text_color(t.colors.text_subtle)
                .child(e)
        }));
    // The track: a hairline, the ember sheen gliding along it while work
    // runs (still under reduced motion, where it rests as a short ember dash).
    let ember = t.extra.ember;
    let sheen = div()
        .absolute()
        .top_0()
        .h_full()
        .w(relative(SHEEN))
        .rounded(t.radius.pill)
        .bg(ember);
    let sheen = if super::motion::reduced_motion() {
        sheen.left_0().into_any_element()
    } else {
        sheen
            .with_animation(
                SharedString::from(format!("session-live-sheen-{}", c.id)),
                gpui::Animation::new(std::time::Duration::from_millis(super::motion::played(
                    SHEEN_MS,
                )))
                .repeat(),
                move |d, k| {
                    let at = super::motion::ease_move(k);
                    // In from the left edge and out past the right, fading
                    // at both ends so it never pops.
                    d.left(relative(-SHEEN + (1. + SHEEN) * at))
                        .opacity((at * (1. - at) * 4.).min(1.))
                },
            )
            .into_any_element()
    };
    let track = div()
        .relative()
        .w_full()
        .h(px(1.))
        .overflow_hidden()
        .bg(t.colors.border)
        .child(sheen);
    Some(super::motion::row_in_full(
        div().flex().flex_col().pb(t.space.sm).child(line).child(track),
        SharedString::from(format!("session-live-{}", c.id)),
        0,
        t,
    ))
}

#[cfg(test)]
mod worktree_card_tests {
    use super::*;
    use crate::worktree::Pending;

    #[test]
    fn the_card_puts_forward_commit_then_the_pull_request() {
        let p = |dirty, ahead, unpushed| Pending { dirty, ahead, unpushed };
        assert_eq!(next_step(&p(2, 1, None)), Some(NextStep::Commit));
        assert_eq!(next_step(&p(0, 1, None)), Some(NextStep::OpenPr));
        assert_eq!(next_step(&p(0, 1, Some(1))), Some(NextStep::OpenPr));
        assert_eq!(next_step(&p(0, 1, Some(0))), None);
        assert_eq!(next_step(&p(0, 0, None)), None);
        assert_eq!(worktree_gist(&p(3, 0, None)), "3 to commit");
        assert_eq!(worktree_gist(&p(0, 2, None)), "2 ahead");
        assert_eq!(worktree_gist(&p(0, 0, None)), "up to date");
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn where_a_chat_runs_is_said_once() {
        // Open, the Runs on row says it; the header would say it again.
        assert!(!super::gist_shows("Environment", false));
        assert!(super::gist_shows("Environment", true));
        // Every folded card keeps a summary.
        for name in ["Context", "Used in this chat", "Changes"] {
            assert!(super::gist_shows(name, true), "{name}");
        }
        assert_eq!(super::NO_FOLDER, "None (plain chat)");
    }

    #[test]
    fn every_part_of_the_context_has_its_own_swatch() {
        for dark in [false, true] {
            let t = crate::theme::Theme::of(crate::theme::Look::Calm, dark);
            let parts = [
                "System prompt",
                "Built-in tools",
                "MCP tools",
                "Skills",
                "Memory files",
                "Messages",
            ];
            let mut seen: Vec<gpui::Hsla> = Vec::new();
            for p in parts {
                let c = super::part_colour(p, &t);
                assert!(!seen.contains(&c), "{p} shares a swatch (dark {dark})");
                seen.push(c);
            }
            // One colour: the conversation in the accent, the rest grey.
            assert_eq!(super::part_colour("Messages", &t), t.extra.accent);
            for p in &parts[..5] {
                assert_eq!(super::part_colour(p, &t).s, t.colors.text.s, "{p} is a grey");
            }
        }
    }

    use super::*;
    use crate::state::ToolStatus;

    fn call(target: &str, note: Option<&str>) -> Block {
        let mut c = crate::backend::tool_call("x", &serde_json::json!({}));
        c.kind = ToolKind::Other;
        c.target = target.to_string().into();
        c.note = note.map(|n| n.to_string().into());
        c.status = ToolStatus::Done;
        Block::Tool(c)
    }

    #[test]
    fn what_a_chat_used_is_counted() {
        let msgs = vec![Message::Assistant {
            blocks: vec![
                call("skill code-review", None),
                call("mcp__github__create_issue", None),
                call("mcp__kodact-browser__click", None),
                call("skill code-review", None),
                call("mcp__github__list_issues", None),
                call("mcp__github__create_issue", None),
                call("Task", Some("Find the parser")),
                call("Bash", None),
            ],
        }];
        let u = used(&msgs);
        assert_eq!(u.skills, vec![("code-review".to_string(), 2)]);
        assert_eq!(
            u.mcp,
            vec![
                ("github".to_string(), 3, vec!["create issue".to_string(), "list issues".to_string()]),
                ("browser".to_string(), 1, vec!["click".to_string()]),
            ]
        );
        assert_eq!(u.agents, vec![("Find the parser".to_string(), 1)]);
    }
}
