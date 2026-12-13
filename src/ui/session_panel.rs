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
    // The conversation in body ink, the system prompt quiet, tools blue
    // (MCP's the deeper), and skills and memory in the hues that mean them
    // everywhere else. The bar and the legend take the same colour.
    match name {
        "Messages" => t.colors.text,
        n if n.starts_with("System") => t.colors.text_subtle,
        n if n.starts_with("MCP") => t.extra.ctx_mcp,
        n if n.contains("tools") || n.starts_with("Tools") => t.extra.ctx_tools,
        n if n.starts_with("Memory") => t.extra.memory,
        "Skills" => t.extra.skill,
        _ => t.colors.text_muted,
    }
}

/// A card: its name and a chevron (a click folds it), then its body.
fn card(
    t: &Theme,
    state: &Entity<AppState>,
    (glyph, name): (&'static str, &'static str),
    gist: Option<String>,
    folded: bool,
    // Something at the header's end that says the card in a glance (counts).
    trail: Option<AnyElement>,
    body: AnyElement,
) -> AnyElement {
    let hover = t.colors.hover;
    let st = state.clone();
    // The card: its fill and radius, with Signal's depth (light along the top
    // edge, a hairline ring) in place of a border; the header row and the
    // body carry the padding.
    let v = super::variant();
    let shell = if v == 3 {
        // One sheet holds every section: a hairline between them.
        div().border_t_1().border_color(t.colors.border)
    } else {
        div().bg(t.colors.surface).rounded(t.radius.card)
    };
    shell
        .when(v == 1 || v == 2, |d| d.shadow(t.elevation_grain()))
        .when(v == 0, |d| d.shadow(vec![t.top_light(), t.hairline_ring()]))
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(
            div()
                .id(SharedString::from(format!("session-{name}")))
                .flex()
                .items_center()
                .gap(t.space.sm)
                .h(t.size.card_head)
                .px(t.space.md)
                .cursor_pointer()
                .when(v == 2, |d| d.bg(t.extra.table_head))
                .when(v == 1 && !folded, |d| {
                    d.border_b_1().border_color(t.colors.border).mb(t.space.sm)
                })
                .when(v != 2, |d| d.rounded(t.radius.card))
                .when(v == 2, |d| d.mb(t.space.sm))
                .hover(move |d| d.bg(hover))
                .text_size(t.text.body_sm)
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.colors.text_strong)
                .child(super::button::disclosure(
                    !folded,
                    t.size.chevron,
                    t.colors.text_subtle,
                ))
                .child(icon(glyph, t.size.icon_sm, t.colors.text_muted))
                .child(div().flex_none().whitespace_nowrap().child(name))
                // Folded, the card still says its gist at the end; open,
                // its body says it.
                .child(div().flex_1())
                // (Open, the Environment card's Runs on row says where it
                // runs, so its gist shows only folded.)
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
        .when(!folded, |d| {
            d.child(div().px(t.space.md).pb(t.space.md).child(body))
        })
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
    let line = |label: &'static str, value: gpui::AnyElement| {
        div()
            .flex()
            .items_center()
            .gap(t.space.snug)
            .min_h(t.size.control)
            .child(
                div()
                    .w(t.size.kv_label)
                    .flex_none()
                    .text_color(t.colors.text_subtle)
                    .child(label),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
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
    let runs_on = s.chat_remote(chat).map_or("This computer".to_string(), |r| r.target.dotted());
    let folder_tip: SharedString = match folder {
        Some(p) => format!("{} · move the chat to another project", p.name).into(),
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
            div()
                .id("session-remote")
                .min_w_0()
                .cursor_pointer()
                .hover(move |d| d.text_color(hover))
                .tooltip(|w, cx| {
                    gpui::component::tooltip::Tooltip::new("Remote connection (Ctrl+Alt+O)")
                        .build(w, cx)
                })
                .child(text(runs_on.into()))
                .on_click(|_, window, cx| {
                    window.dispatch_action(Box::new(crate::OpenRemoteMenu), cx)
                })
                .into_any_element(),
        ))
        .child(line(
            "Folder",
            div()
                .id("session-move")
                .min_w_0()
                .cursor_pointer()
                // One face per kind of value: a path in mono, words in the
                // body's sans.
                .when(folder.is_some(), |d| {
                    d.font_family(t.font_mono.clone()).text_size(t.text.caption)
                })
                .hover(move |d| d.text_color(hover))
                .tooltip(move |w, cx| {
                    gpui::component::tooltip::Tooltip::new(folder_tip.clone()).build(w, cx)
                })
                .child(text(
                    match &worktree {
                        Some(w) => match w.remote() {
                            Some(r) => r.path,
                            None => home_short(&w.path),
                        },
                        None => folder.map_or(NO_FOLDER.to_string(), |p| {
                            // A remote folder reads as its own path there.
                            crate::remote::Remote::parse(&p.path)
                                .map_or_else(|| home_short(&p.path), |r| r.path)
                        }),
                    }
                    .into(),
                ))
                .on_click(move |ev, _, cx| {
                    let at = ev.position();
                    st.update(cx, |s, cx| {
                        s.chat_menu_from(chat, at, cx);
                        s.show_chat_sub(Some(crate::state::ChatSub::Move), cx);
                    })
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
                    .child(text(w.branch.clone().into()))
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
                    .child(text(s.branch.clone().into()))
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

/// A folder as the Environment card shows it: under your home as `~/…`.
fn home_short(path: &std::path::Path) -> String {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    match home.map(std::path::PathBuf::from) {
        Some(h) if path.starts_with(&h) && path != h => {
            let rest = path.strip_prefix(&h).unwrap_or(path);
            format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display())
        }
        _ => path.display().to_string(),
    }
}

/// The thinking budgets offered: the model's default, none, then a few
/// sizes (tokens).
pub const BUDGETS: [(Option<u32>, &str); 5] = [
    (None, "Auto"),
    (Some(0), "Off"),
    (Some(4_000), "4K"),
    (Some(16_000), "16K"),
    (Some(32_000), "32K"),
];

/// How long the model may think before it answers: KodAct CLI's
/// `set_max_thinking_tokens`, for every chat from its next request.
pub(super) fn thinking(t: &Theme, state: &Entity<AppState>, s: &AppState) -> AnyElement {
    let mut seg = super::button::Segmented::new("session-thinking", "Thinking budget");
    for (tokens, label) in BUDGETS {
        let st = state.clone();
        seg = seg.option(label, s.thinking_budget == tokens, move |_, _, cx| {
            st.update(cx, |s, cx| s.set_thinking_budget(tokens, cx))
        });
    }
    div()
        .flex()
        .flex_col()
        .gap(t.space.sm)
        .child(div().flex().child(seg))
        .child(
            div()
                .text_size(t.text.caption)
                .text_color(t.colors.text_muted)
                .child(match s.thinking_budget {
                    None => "The model thinks as long as it usually does.".to_string(),
                    Some(0) => "The model answers without thinking first.".to_string(),
                    Some(n) => format!(
                        "The model thinks for at most {} tokens a reply.",
                        n / 1000 * 1000
                    ),
                }),
        )
        .into_any_element()
}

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

fn context(t: &Theme, u: &ContextUsage) -> AnyElement {
    let window = u.window.max(1);
    let share = |n: u64| relative((n as f32 / window as f32).clamp(0.004, 1.));
    // The reserved headroom: drawn hollow, never filled like a part, because
    // it is room kept free, not room used.
    let reserved = t.colors.text_subtle;
    let hollow = |d: gpui::Div| d.border_1().border_color(reserved).bg(t.colors.surface);
    // The bar: each part in its colour from the left, the free space the
    // track, and the compaction buffer hollow at the window's far end.
    let bar = div()
        .flex()
        .w_full()
        .h(px(6.))
        .gap(px(1.))
        .rounded(t.radius.pill)
        .overflow_hidden()
        .bg(t.colors.border)
        .children(
            u.categories
                .iter()
                .filter(|(_, n)| *n > 0)
                .map(|(name, n)| div().h_full().w(share(*n)).bg(part_colour(name, t))),
        )
        .when(u.buffer() > 0, |d| {
            d.child(div().flex_1())
                .child(hollow(div().h_full().w(share(u.buffer())).rounded_r(t.radius.pill)))
        });
    // A row: the swatch, the name, the tokens (the value that matters) and
    // their share, dimmer.
    let row = |swatch: gpui::Div, name: String, n: u64, quiet: bool| {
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
                    .child(crate::context::short(n)),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(36.))
                    .flex()
                    .justify_end()
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_subtle)
                    .child(crate::context::percent(n, window)),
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

fn changed(t: &Theme, state: &Entity<AppState>, files: &[Changed], pr: bool) -> AnyElement {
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
            div()
                .id(("session-file", i))
                .flex()
                .items_center()
                .gap(t.space.sm)
                .min_h(px(24.))
                .px(px(2.))
                .rounded(t.radius.button)
                .cursor_pointer()
                .hover(move |d| d.bg(hover))
                .text_size(t.text.body_sm)
                .text_color(t.colors.text)
                // Its kind's badge (RS, MD), as the change card shows it.
                .child(super::changed_files::badge(&f.name, &f.name, t))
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
                // To where it changed, in the conversation.
                .on_click(move |_, _, cx| st.update(cx, |s, cx| s.jump_to_block(m, b, cx)))
        }))
        // Create PR, across the card's foot, once the work is done.
        .when(pr, |d| {
            let st = state.clone();
            d.child(
                div().pt(t.space.sm).child(
                    super::button::Button::secondary("session-pr", "Create PR")
                        .with_icon("icons/git-pull-request.svg")
                        .animated(true)
                        .on_click(move |_, _, cx| {
                            st.update(cx, |s, cx| {
                                s.send(
                                    "Commit these changes on a new branch, push it, and open a pull request \
                                     with gh: a clear title, and a summary of what changed and why."
                                        .into(),
                                    cx,
                                )
                            })
                        }),
                ),
            )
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
    let v = super::variant();
    let cards = div()
        .flex()
        .flex_col()
        .gap(if v == 3 { px(0.) } else { t.space.md })
        .child(card(
            t,
            state,
            ("icons/cpu.svg", "Environment"),
            Some(s.chat_remote(chat).map_or("This computer".to_string(), |r| r.target.short())),
            folded("Environment", false),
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
            None,
            match usage {
                Some(u) => context(t, u),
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
            None,
            used_card(t, state, s, c, &did, runs),
        ))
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
            (!files.is_empty()).then(|| {
                let (adds, dels) = files
                    .iter()
                    .fold((0, 0), |(a, d), f| (a + f.adds, d + f.dels));
                super::message::diff_counts(adds, dels, t).into_any_element()
            }),
            changed(t, state, &files, in_folder),
        ));
    div()
        .p(t.space.md)
        .child(if v == 3 {
            // TEMPORARY variant 3: one lifted sheet.
            crate::theme::card(t)
                .p(px(0.))
                .pt(px(0.))
                .overflow_hidden()
                .shadow(t.elevation_grain())
                .child(cards)
                .into_any_element()
        } else {
            cards.into_any_element()
        })
        .into_any_element()
}

/// The context's share of the window as the Lens shows it, the composer's
/// ring and its percent ("61%"), when KodAct CLI has counted it for the chat.
pub fn context_readout(s: &AppState, chat: usize) -> Option<(f32, String)> {
    let u = s.context_usage.get(&chat)?;
    Some((
        u.used() as f32 / u.window.max(1) as f32,
        crate::context::percent(u.used(), u.window),
    ))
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
            // Skills and memory keep the hues that mean them elsewhere.
            assert_eq!(super::part_colour("Skills", &t), t.extra.skill);
            assert_eq!(super::part_colour("Memory · KODACT.md", &t), t.extra.memory);
        }
    }

    #[test]
    fn a_folder_under_home_reads_from_the_tilde() {
        let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else {
            return;
        };
        let inside = home.join("src").join("kodact");
        let sep = std::path::MAIN_SEPARATOR;
        assert_eq!(super::home_short(&inside), format!("~{sep}src{sep}kodact"));
        assert_eq!(super::home_short(&home), home.display().to_string());
        let outside = std::path::Path::new("/opt/elsewhere");
        assert_eq!(super::home_short(outside), "/opt/elsewhere");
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
