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
use crate::context::{short, ContextUsage};
use crate::state::{AppState, Block, Message, ToolKind, ToolStatus};
use crate::theme::Theme;

/// A file the chat changed, with its first change in the transcript.
struct Changed {
    name: SharedString,
    adds: usize,
    dels: usize,
    at: (usize, usize),
}

/// Each file the chat edited or wrote, in the order it first changed.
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
                }
                None => {
                    let name = c
                        .target
                        .rsplit(['/', '\\'])
                        .next()
                        .unwrap_or(&c.target)
                        .to_string();
                    out.push((
                        c.target.clone(),
                        Changed {
                            name: name.into(),
                            adds,
                            dels,
                            at: (m, b),
                        },
                    ));
                }
            }
        }
    }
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
    match name {
        "Messages" => t.colors.sky,
        "System prompt" => t.colors.marigold,
        "Built-in tools" => t.extra.success,
        "MCP tools" => t.extra.accent,
        "Skills" => t.extra.skill,
        "Memory files" => t.extra.memory,
        _ => t.colors.text_muted,
    }
}

fn pct(n: u64, of: u64) -> String {
    if of == 0 {
        return "-".into();
    }
    format!("{:.1}%", n as f64 * 100. / of as f64)
}

/// A card: its name and a chevron (a click folds it), then its body.
fn card(
    t: &Theme,
    state: &Entity<AppState>,
    (glyph, name): (&'static str, &'static str),
    gist: Option<String>,
    folded: bool,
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
                .child(icon(glyph, t.size.icon_sm, t.colors.text_muted))
                .child(div().flex_none().whitespace_nowrap().child(name))
                // Folded, the card still says its gist at the end; open,
                // its body says it.
                .child(div().flex_1())
                // (The Environment card says where it runs open or folded.)
                .children(gist.filter(|_| folded || name == "Environment").map(|g| {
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
                .child(icon(
                    if folded {
                        "icons/chevron-right.svg"
                    } else {
                        "icons/chevron-down.svg"
                    },
                    t.size.icon_xs,
                    t.colors.text_subtle,
                ))
                .on_click(move |_, _, cx| {
                    st.update(cx, |s, cx| s.set_session_card_folded(name, !folded, cx))
                }),
        )
        .when(!folded, |d| {
            d.child(div().px(t.space.md).pb(t.space.md).child(body))
        })
        .into_any_element()
}

/// A row: an icon in a fixed slot, the words, and something at its end.
fn row(
    t: &Theme,
    glyph: &'static str,
    words: impl Into<SharedString>,
    end: Option<AnyElement>,
) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(t.space.sm)
        .min_h(t.size.menu_row)
        .text_size(t.text.body_sm)
        .text_color(t.colors.text)
        .child(icon(glyph, t.size.icon_sm, t.colors.text_muted))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(words.into()),
        )
        .children(end)
}

/// A small icon button at a row's end.
fn end_button(
    t: &Theme,
    id: impl Into<gpui::ElementId>,
    glyph: &'static str,
    tip: &'static str,
) -> gpui::Stateful<gpui::Div> {
    let hover = t.colors.hover;
    div()
        .id(id)
        .p(px(3.))
        .rounded(t.radius.small)
        .cursor_pointer()
        .hover(move |d| d.bg(hover))
        .tooltip(move |w, cx| gpui::component::tooltip::Tooltip::new(tip).build(w, cx))
        .child(icon(glyph, t.size.icon_sm, t.colors.text_muted))
}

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
    let runs_on = s.chat_remote(chat).map_or("This computer".to_string(), |r| r.target.label());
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
                .font_family(t.font_mono.clone())
                .text_size(t.text.caption)
                .hover(move |d| d.text_color(hover))
                .tooltip(move |w, cx| {
                    gpui::component::tooltip::Tooltip::new(folder_tip.clone()).build(w, cx)
                })
                .child(text(folder.map_or("No folder: a plain chat".to_string(), |p| {
                    // A remote folder reads as its own path there.
                    crate::remote::Remote::parse(&p.path)
                        .map_or_else(|| home_short(&p.path), |r| r.path)
                })
                .into()))
                .on_click(move |ev, _, cx| {
                    let at = ev.position();
                    st.update(cx, |s, cx| {
                        s.chat_menu_from(chat, at, cx);
                        s.show_chat_sub(Some(crate::state::ChatSub::Move), cx);
                    })
                })
                .into_any_element(),
        ))
        .when(folder.is_some() && !s.branch.is_empty(), |d| {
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
fn thinking(t: &Theme, state: &Entity<AppState>, s: &AppState) -> AnyElement {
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
            tip: None,
            on_click: None,
        });
    }
    if shell_runs > 0 {
        // Where its commands run: the remote's name, or this computer.
        let place = s.chat_remote(c.id).map(|r| r.target.label());
        nodes.push(Node {
            kind: Kind::Shell,
            name: match &place {
                Some(p) => format!("bash · {p}").into(),
                None => "bash".into(),
            },
            count: shell_runs,
            hot: running.iter().any(|call| call.kind == ToolKind::Bash),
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
        .child(super::wiring::render(t, nodes, busy, &c.id.to_string()))
        .into_any_element()
}

/// The gist of what a chat used: "2 skills · 1 server · 3 agents".
fn used_gist(u: &Used, agents: usize) -> Option<String> {
    let part = |n: usize, one: &str, many: &str| match n {
        0 => None,
        1 => Some(format!("1 {one}")),
        n => Some(format!("{n} {many}")),
    };
    let parts: Vec<String> = [
        part(u.skills.len(), "skill", "skills"),
        part(u.mcp.len(), "server", "servers"),
        part(agents, "agent", "agents"),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// The chat's MCP servers, as its KodAct CLI reports them: each one's
/// state and tools, and a restart for one that failed.
fn mcp(
    t: &Theme,
    state: &Entity<AppState>,
    servers: Option<&Vec<crate::backend::McpServer>>,
) -> AnyElement {
    let Some(servers) = servers.filter(|s| !s.is_empty()) else {
        return div()
            .text_size(t.text.body_sm)
            .text_color(t.colors.text_muted)
            .child(match servers {
                Some(_) => "No MCP servers in this chat. Add one in Settings → MCP servers.",
                None => "KodAct reports its MCP servers once the chat is running.",
            })
            .into_any_element();
    };
    let mut list = div().flex().flex_col();
    for (i, srv) in servers.iter().enumerate() {
        let (glyph, words) = match srv.status.as_str() {
            "connected" => (
                "icons/circle-check.svg",
                format!(
                    "{}: {} tool{}",
                    srv.name,
                    srv.tools,
                    if srv.tools == 1 { "" } else { "s" }
                ),
            ),
            "failed" => (
                "icons/circle-x.svg",
                format!(
                    "{}: failed{}",
                    srv.name,
                    srv.error
                        .as_deref()
                        .map(|e| format!(", {e}"))
                        .unwrap_or_default()
                ),
            ),
            "disabled" => ("icons/circle-slash.svg", format!("{}: off", srv.name)),
            _ => ("icons/clock.svg", format!("{}: starting", srv.name)),
        };
        let restart = (srv.status != "connected").then(|| {
            let (st, name) = (state.clone(), srv.name.clone());
            end_button(
                t,
                SharedString::from(format!("session-mcp-restart-{i}")),
                "icons/refresh-cw.svg",
                "Start it again",
            )
            .on_click(move |_, _, cx| {
                let name = name.clone();
                st.update(cx, |s, cx| s.mcp_reconnect(name, cx))
            })
            .into_any_element()
        });
        list = list.child(row(t, glyph, words, restart));
    }
    list.into_any_element()
}

fn context(t: &Theme, state: &Entity<AppState>, s: &AppState, u: &ContextUsage) -> AnyElement {
    let window = u.window.max(1);
    let used = u.used();
    let hover = t.colors.hover;
    // The bar: each part in its colour, the compaction buffer quieter, the
    // free space the track itself.
    let mut parts: Vec<(Hsla, u64)> = u
        .categories
        .iter()
        .filter(|(_, n)| *n > 0)
        .map(|(name, n)| (part_colour(name, t), *n))
        .collect();
    if u.buffer() > 0 {
        parts.push((t.colors.text_subtle.opacity(0.45), u.buffer()));
    }
    let bar = div()
        .flex()
        .w_full()
        .h(px(6.))
        .gap(px(1.))
        .rounded(t.radius.pill)
        .overflow_hidden()
        .bg(t.colors.border)
        .children(parts.iter().map(|(c, n)| {
            div()
                .h_full()
                .w(relative((*n as f32 / window as f32).clamp(0.004, 1.)))
                .bg(*c)
        }));
    let legend = |swatch: Hsla, name: String, n: u64, quiet: bool| {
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
            .child(div().flex_none().size(px(8.)).rounded(px(2.)).bg(swatch))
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
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_muted)
                    .child(short(n)),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(44.))
                    .flex()
                    .justify_end()
                    .text_size(t.text.caption)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if quiet {
                        t.colors.text_muted
                    } else {
                        t.colors.text
                    })
                    .child(pct(n, window)),
            )
    };
    // The lists behind the parts, each opened by a click.
    let list = |key: &'static str, label: &'static str, rows: &[(String, u64)]| {
        let open = s.session_folded.contains(&key);
        let st = state.clone();
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .id(SharedString::from(format!("session-list-{key}")))
                    .flex()
                    .items_center()
                    .gap(t.space.xs)
                    .min_h(px(22.))
                    .px(px(2.))
                    .rounded(t.radius.button)
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .text_size(t.text.body_sm)
                    .text_color(t.colors.text_muted)
                    .child(icon(
                        if open {
                            "icons/chevron-down.svg"
                        } else {
                            "icons/chevron-right.svg"
                        },
                        t.size.icon_xs,
                        t.colors.text_subtle,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(label),
                    )
                    .child(
                        div()
                            .text_size(t.text.caption)
                            .child(rows.len().to_string()),
                    )
                    .on_click(move |_, _, cx| st.update(cx, |s, cx| s.fold_session_card(key, cx))),
            )
            .when(open, |d| {
                d.children(rows.iter().map(|(name, n)| {
                    div()
                        .flex()
                        .items_center()
                        .gap(t.space.sm)
                        .min_h(px(20.))
                        .pl(t.space.lg)
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_muted)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .font_family(t.font_mono.clone())
                                .child(name.clone()),
                        )
                        .child(short(*n))
                }))
            })
    };
    div()
        .flex()
        .flex_col()
        .gap(t.space.sm)
        .child(
            div()
                .flex()
                .items_baseline()
                .justify_between()
                .child(
                    div()
                        .text_size(t.text.body_sm)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.colors.text_strong)
                        .child(format!("{} used", pct(used, window).replace(".0%", "%"))),
                )
                .child(
                    div()
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_muted)
                        .child(format!("{} / {}", short(used), short(u.window))),
                ),
        )
        .child(bar)
        .child(
            div()
                .flex()
                .flex_col()
                .children(
                    u.categories
                        .iter()
                        .map(|(name, n)| legend(part_colour(name, t), name.clone(), *n, false)),
                )
                .when(u.buffer() > 0, |d| {
                    d.child(legend(
                        t.colors.text_subtle.opacity(0.45),
                        "Autocompact buffer".into(),
                        u.buffer(),
                        true,
                    ))
                })
                .child(legend(t.colors.border, "Free space".into(), u.free(), true)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .pt(t.space.xs)
                .border_t_1()
                .border_color(t.colors.border)
                .when(!u.tools.is_empty(), |d| {
                    d.child(list("list:tools", "Tools", &u.tools))
                })
                .when(!u.memory_files.is_empty(), |d| {
                    d.child(list("list:memory", "Memory files", &u.memory_files))
                })
                .when(!u.skills.is_empty(), |d| {
                    d.child(list("list:skills", "Skills", &u.skills))
                }),
        )
        .into_any_element()
}

fn changed(t: &Theme, state: &Entity<AppState>, files: &[Changed], pr: bool) -> AnyElement {
    let hover = t.colors.hover;
    let (adds, dels) = files
        .iter()
        .fold((0, 0), |(a, d), f| (a + f.adds, d + f.dels));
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
        .child(
            div()
                .flex()
                .items_center()
                .gap(t.space.sm)
                .min_h(t.size.menu_row)
                .child(icon("icons/file-code.svg", t.size.icon_sm, t.colors.text_muted))
                .child(super::message::diff_counts(adds, dels, t))
                .child(div().flex_1())
                .when(pr, |d| {
                    let st = state.clone();
                    d.child(
                        super::button::Button::secondary("session-pr", "Create PR")
                            .compact()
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
                    )
                }),
        )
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
                // The file's own icon, as the VS Code extension shows it.
                .child(
                    gpui::img(super::file_icon::asset(&f.name, false, &f.name))
                        .flex_none()
                        .size(t.size.icon),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(f.name.clone()),
                )
                .child(super::message::diff_counts(f.adds, f.dels, t))
                // To where it changed, in the conversation.
                .on_click(move |_, _, cx| st.update(cx, |s, cx| s.jump_to_block(m, b, cx)))
        }))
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
    let servers = s.mcp_servers.get(&chat);
    let mcp_empty = servers.map_or(true, |v| v.is_empty());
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
    let changes_empty = files.is_empty();
    let none_yet = |empty: bool, gist: Option<String>| {
        if empty {
            Some("none yet".to_string())
        } else {
            gist
        }
    };
    let servers_gist = servers.filter(|v| !v.is_empty()).map(|v| {
        let up = v.iter().filter(|m| m.status == "connected").count();
        if up == v.len() {
            format!("{up} up")
        } else {
            format!("{up} of {} up", v.len())
        }
    });
    let thinking_gist = BUDGETS
        .iter()
        .find(|(b, _)| *b == s.thinking_budget)
        .map(|(_, l)| l.to_string());
    let v = super::variant();
    let cards = div()
        .flex()
        .flex_col()
        .gap(if v == 3 { px(0.) } else { t.space.md })
        .child(card(
            t,
            state,
            ("icons/cpu.svg", "Environment"),
            Some(
                s.chat_remote(chat)
                    .map_or("This computer".to_string(), |r| r.target.label()),
            ),
            folded("Environment", false),
            environment(t, state, s, chat, c.project),
        ))
        .child(card(
            t,
            state,
            ("icons/gauge.svg", "Context"),
            none_yet(
                context_empty,
                usage.map(|u| format!("{} used", pct(u.used(), u.window))),
            ),
            folded("Context", context_empty),
            match usage {
                Some(u) => context(t, state, s, u),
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
            ("icons/lightbulb.svg", "Thinking"),
            thinking_gist,
            folded("Thinking", false),
            thinking(t, state, s),
        ))
        .child(card(
            t,
            state,
            ("icons/server.svg", "MCP servers"),
            none_yet(mcp_empty, servers_gist),
            folded("MCP servers", mcp_empty),
            mcp(t, state, servers),
        ))
        .child(card(
            t,
            state,
            ("icons/layers.svg", "Used in this chat"),
            none_yet(used_empty, used_gist(&did, agents)),
            folded("Used in this chat", used_empty),
            used_card(t, state, s, c, &did, runs),
        ))
        .child(card(
            t,
            state,
            ("icons/file-pen.svg", "Changes"),
            none_yet(
                changes_empty,
                (!files.is_empty()).then(|| {
                    format!("{} file{}", files.len(), if files.len() == 1 { "" } else { "s" })
                }),
            ),
            folded("Changes", changes_empty),
            changed(t, state, &files, in_folder && !s.busy()),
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

/// The context's share of the window as the Lens shows it ("61%"), when
/// KodAct CLI has counted it for the chat.
pub fn context_readout(s: &AppState, chat: usize) -> Option<String> {
    let u = s.context_usage.get(&chat)?;
    Some(pct(u.used(), u.window).replace(".0%", "%"))
}

#[cfg(test)]
mod tests {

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
        assert_eq!(used_gist(&u, 1).as_deref(), Some("1 skill · 2 servers · 1 agent"));
        assert_eq!(used_gist(&Used::default(), 0), None);
    }
}
