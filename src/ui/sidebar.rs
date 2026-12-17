//! The left sidebar, part of the window beside the session: New chat and
//! the top rows, then the chats as an inbox (Pinned; Projects, each
//! unfolding its chats in place; Active, as cards; Recents), and you with
//! settings at the bottom. Collapses with Ctrl/⌘B.

use gpui::component::input::{Input, InputEvent, InputState};
use std::time::Duration;

use gpui::{
    div, prelude::*, px, Animation, AnimationExt, Context, Entity, FontWeight, IntoElement, Render,
    SharedString, Subscription, Window,
};

use super::*;
use crate::state::{AppState, ChatStatus, Screen, TitleMenu};
use crate::theme;
use crate::theme::ActiveTheme;
use crate::ui::scroll_cue::{Cue as _, Ground};

pub struct Sidebar {
    state: Entity<AppState>,
    search: Entity<InputState>,
    /// The title being edited (F2, or Rename in a chat's menu).
    rename: Entity<InputState>,
    renaming: Option<usize>,
    /// The chat row under the pointer: its wash eases in (`motion::hover_wash`).
    row_hover: Option<usize>,
    /// Parts of the list folded at their head, and long parts opened past
    /// their first five ("project-3", "pinned", "plain").
    folded: std::collections::HashSet<String>,
    /// The filter menu, kept while it leaves.
    filter_presence: super::motion::Presence<()>,
    /// Each chat row's place last time, and how often it moved up: a chat
    /// that rises to the top of its group rises into its new place.
    places: std::collections::HashMap<usize, usize>,
    bumps: std::collections::HashMap<usize, u32>,
    _subs: Vec<Subscription>,
}



impl Sidebar {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search chats"));
        let rename = cx.new(|cx| InputState::new(window, cx).placeholder("Chat title"));
        let subs = vec![
            cx.observe_in(&state, window, |this, state, window, cx| {
                // Renaming starts: the title goes in the box, and the box takes the keyboard.
                let (now, search) = (state.read(cx).renaming, state.read(cx).search.clone());
                if now != this.renaming {
                    this.renaming = now;
                    if let Some(title) = now
                        .and_then(|id| state.read(cx).chats.iter().find(|c| c.id == id))
                        .map(|c| c.title.to_string())
                    {
                        this.rename.update(cx, |i, cx| {
                            i.set_value(title, window, cx);
                            i.focus(window, cx);
                        });
                    }
                }
                // The search box follows the state (a rename can clear it).
                if this.search.read(cx).value() != search {
                    this.search
                        .update(cx, |i, cx| i.set_value(search.to_string(), window, cx));
                }
                cx.notify();
            }),
            cx.subscribe_in(
                &rename,
                window,
                |this, input, ev: &InputEvent, window, cx| {
                    let Some(id) = this.renaming else { return };
                    match ev {
                        InputEvent::PressEnter { .. } | InputEvent::Blur => {
                            let title = input.read(cx).value().to_string();
                            this.state.update(cx, |s, cx| s.rename_chat(id, &title, cx));
                            if matches!(ev, InputEvent::PressEnter { .. }) {
                                window.dispatch_action(Box::new(FocusComposer), cx);
                            }
                        }
                        _ => {}
                    }
                },
            ),
            cx.subscribe(&search, |this, input, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    let q = input.read(cx).value();
                    this.state.update(cx, |s, cx| {
                        s.search = q;
                        cx.notify();
                    });
                }
            }),
        ];
        Self {
            state,
            search,
            rename,
            renaming: None,
            row_hover: None,
            folded: Default::default(),
            filter_presence: Default::default(),
            places: Default::default(),
            bumps: Default::default(),
            _subs: subs,
        }
    }
}

impl Sidebar {
    /// Which chats the list shows: this project's, or every project's.
    fn filter(
        &self,
        t: &crate::theme::Theme,
        // The menu: Some(leaving) while it shows or leaves.
        shown: Option<bool>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let s = self.state.read(cx);
        let (open, all, name, archived) = (
            s.filter_open,
            s.all_chats,
            s.project.clone(),
            s.show_archived,
        );
        let hover = t.colors.hover;
        let option = |id: &'static str,
                      label: SharedString,
                      on: bool,
                      value: bool,
                      state: Entity<AppState>| {
            div()
                .id(id)
                .map(|d| super::button::reachable(d, t))
                .flex()
                .items_center()
                .gap(t.space.sm)
                .px(t.space.md)
                .py(t.space.sm)
                .rounded(t.radius.button)
                .cursor_pointer()
                .map(crate::ui::button::press)
                .font_weight(FontWeight::NORMAL)
                .text_size(t.text.body_sm)
                .text_color(t.colors.text)
                .hover(move |st| st.bg(hover))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(label),
                )
                .child(div().w(t.size.icon).when(on, |d| {
                    d.child(icon("icons/check.svg", t.size.icon_sm, t.colors.primary))
                }))
                .on_click(move |_, _, cx| {
                    state.update(cx, |s, cx| {
                        s.all_chats = value;
                        s.filter_open = false;
                        cx.notify();
                    })
                })
        };
        let menu = theme::popover(t)
            .absolute()
            .top(t.size.icon + t.space.xs)
            .right_0()
            .w(px(220.))
            .child(
                div()
                    .px(t.space.md)
                    .pt(t.space.xs)
                    .pb(t.space.xs)
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_muted)
                    .child("Show chats from"),
            )
            .child(option(
                "filter-all",
                "All chats".into(),
                all,
                true,
                self.state.clone(),
            ))
            .child(option(
                "filter-this",
                format!("Only {name}").into(),
                !all,
                false,
                self.state.clone(),
            ))
            .child(theme::rule(t).my(t.space.xs))
            // Archived chats (a chat menu's Archive) wait here.
            .child({
                let st = self.state.clone();
                div()
                    .id("filter-archived")
                    .map(|d| super::button::reachable(d, t))
                    .flex()
                    .items_center()
                    .gap(t.space.sm)
                    .px(t.space.md)
                    .py(t.space.sm)
                    .rounded(t.radius.button)
                    .cursor_pointer()
                    .map(crate::ui::button::press)
                    .text_size(t.text.body_sm)
                    .text_color(t.colors.text)
                    .hover(move |d| d.bg(hover))
                    .child(div().flex_1().min_w_0().child("Archived chats"))
                    .child(div().w(t.size.icon).when(archived, |d| {
                        d.child(icon("icons/check.svg", t.size.icon_sm, t.colors.primary))
                    }))
                    .on_click(move |_, _, cx| {
                        st.update(cx, |s, cx| {
                            s.show_archived = !s.show_archived;
                            s.filter_open = false;
                            cx.notify();
                        })
                    })
            });
        let (toggle, close) = (self.state.clone(), self.state.clone());
        div()
            .relative()
            .when(open, |d| {
                d.on_mouse_down_out(move |_, _, cx| {
                    if close.read(cx).filter_open {
                        close.update(cx, |s, cx| {
                            s.filter_open = false;
                            cx.notify();
                        });
                    }
                })
            })
            .child(
                div()
                    .id("chat-filter")
                    .map(|d| super::button::reachable(d, t))
                    .p(px(3.))
                    .rounded(t.radius.small)
                    .cursor_pointer()
                    .map(crate::ui::button::press)
                    .hover(move |st| st.bg(hover))
                    .when(open, |d| d.bg(hover))
                    // All projects is the default; only a narrowed list is marked.
                    .child(icon(
                        "icons/sliders-horizontal.svg",
                        t.size.icon_sm,
                        if !all || archived {
                            t.colors.primary
                        } else {
                            t.colors.text_subtle
                        },
                    ))
                    .on_click(move |_, _, cx| {
                        toggle.update(cx, |s, cx| {
                            s.filter_open = !s.filter_open;
                            cx.notify();
                        })
                    }),
            )
            .children(shown.map(|leaving| {
                gpui::deferred(super::motion::unfold(
                    menu,
                    "chat-filter",
                    false,
                    leaving,
                    t,
                ))
                .with_priority(1)
            }))
    }
}

/// How a chat row is drawn, by the part of the list it sits in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RowKind {
    /// Pinned: one quiet line, the pin, its title and how long ago.
    Pinned,
    /// Active: a card, its state and what it does now, with its project.
    Card,
    /// Recents: one quiet line, the chat icon, its title and how long ago.
    Recent,
    /// Under an unfolded project: as Recents, set in on the project's hairline.
    Nested,
}

impl Sidebar {
    /// A part's head (Pinned, Projects, Active, Recents): its chevron, its
    /// name and how many, folding it; the filter rides the first.
    #[allow(clippy::too_many_arguments)]
    fn part_head(
        &self,
        t: &crate::theme::Theme,
        key: &'static str,
        label: SharedString,
        count: Option<usize>,
        folded: bool,
        filter: Option<gpui::AnyElement>,
        narrowed: bool,
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        let said = match count {
            Some(n) => format!("{label}, {n}"),
            None => label.to_string(),
        };
        div()
            .id(SharedString::from(format!("group-{key}")))
            .map(|d| super::button::reachable(d, t))
            .role(gpui::accesskit::Role::Button)
            .aria_label(SharedString::from(said))
            .aria_expanded(!folded)
            .group("group-head")
            .flex()
            .items_center()
            .gap(t.space.tight)
            // As the mock: air over it, the label close over its rows.
            .pt(t.size.side_head_above)
            .pb(t.space.xs)
            .px(t.space.sm)
            .line_height(gpui::relative(t.size.side_leading))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.folded.remove(key) {
                    this.folded.insert(key.into());
                }
                cx.notify();
            }))
            .child(super::button::disclosure(
                &format!("side-head-{key}"),
                !folded,
                t.size.side_chevron,
                t.extra.side_mark,
                t,
            ))
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(t.text.caption)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.extra.side_soft)
                    .group_hover("group-head", |st| st.text_color(t.colors.text))
                    .child(label),
            )
            .child(div().flex_1())
            .children(filter.map(|f| {
                div()
                    .id("group-filter")
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .when(!narrowed, |d| d.invisible().group_hover("group-head", |st| st.visible()))
                    .child(f)
            }))
            // How many, at the head's end.
            .children(count.map(|n| {
                div()
                    .flex_none()
                    .text_size(t.size.text_tiny)
                    .text_color(t.extra.side_meta)
                    .child(format!("{n}"))
            }))
            .into_any_element()
    }

    /// A project's row: the chevron that unfolds its chats in place, its
    /// folder in its own colour (open while unfolded), its name, opening its
    /// page, and, folded, its live state.
    fn project_head(
        &self,
        s: &AppState,
        p: &crate::state::Project,
        rows: &[&crate::state::Chat],
        open: bool,
        t: &crate::theme::Theme,
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        let hover = t.colors.hover;
        let pid = p.id;
        let waiting = rows.iter().filter(|c| s.status(c) == ChatStatus::NeedsYou).count();
        let working = rows.iter().filter(|c| s.status(c) == ChatStatus::Working).count();
        let active_project = s.screen == Screen::Project(pid);
        let remote = crate::remote::Remote::parse(&p.path);
        // Where it lives, and its branch, in its tooltip.
        let place = match &remote {
            Some(r) => format!("{} · {}", r.target.label(), r.path),
            None => super::paths::home_short(&p.path),
        };
        let tip: SharedString = if p.branch.is_empty() {
            place.into()
        } else {
            format!("{place} · on {}", p.branch).into()
        };
        // A remote project's machine, in a word beside its name, so two
        // projects of one name tell apart at a glance.
        let machine = remote.map(|r| r.target.kind());
        let state = self.state.clone();
        let key = format!("project-{pid}");
        div()
            .id(("project-row", pid))
            .map(|d| super::button::reachable(d, t))
            .role(gpui::accesskit::Role::Button)
            .aria_label(SharedString::from(format!(
                "{}, {} {}{}",
                p.name,
                rows.len(),
                if rows.len() == 1 { "chat" } else { "chats" },
                if waiting > 0 { format!(", {waiting} need you") } else { String::new() }
            )))
            .aria_expanded(open)
            .when(active_project, |d| d.aria_selected(true))
            .group("project-row")
            .flex()
            .items_center()
            .gap(t.space.tight)
            .h(t.size.row)
            .pl(t.space.xs)
            .pr(t.space.sm)
            .rounded(t.size.radius_row)
            .cursor_pointer()
            .when(active_project, |d| crate::theme::selected(t, d))
            .when(!active_project, |d| d.hover(move |st| st.bg(hover)))
            .tooltip(move |w, cx| gpui::component::tooltip::Tooltip::new(tip.clone()).build(w, cx))
            .on_click(move |_, _, cx| state.update(cx, |s, cx| s.show_project(pid, cx)))
            // The chevron: unfolds the chats here, not the page.
            .child(
                div()
                    .id(("project-unfold", pid))
                    .map(|d| super::button::reachable(d, t))
                    .role(gpui::accesskit::Role::Button)
                    .aria_label(if open { "Fold its chats" } else { "Show its chats" })
                    .aria_expanded(open)
                    .size(t.size.side_chevron)
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(t.radius.small)
                    .hover(move |st| st.bg(hover))
                    .child(super::button::disclosure(
                        &format!("side-project-{}", p.id),
                        open,
                        t.size.side_chevron,
                        t.extra.side_mark,
                        t,
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        if !this.folded.remove(&key) {
                            this.folded.insert(key.clone());
                        }
                        cx.notify();
                    })),
            )
            .child(project_folder(t.project_hue(pid), open, t.size.icon))
            .child(
                // Its name at its own width, taking any room left; the
                // branch after it gives way first.
                div()
                    .flex_auto()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(t.space.tight)
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(t.size.text_ui_plus)
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if active_project { t.colors.text_strong } else { t.colors.text })
                            .child(p.name.clone()),
                    )
                    .children(machine.map(|kind| {
                        div()
                            .flex_none()
                            .text_size(t.text.caption)
                            .text_color(t.extra.side_meta)
                            .child(kind)
                    })),
            )
            // Its live state, open or folded: a soft pulsing dot when
            // something in it waits on you, the arc while work runs.
            .when(waiting > 0, |d| d.child(your_turn_dot(("project-waits", pid), t)))
            .when(working > 0, |d| {
                d.child(super::spinner::working(
                    11.,
                    t.extra.working,
                    SharedString::from(format!("project-arc-{pid}")),
                ))
            })
            // Its branch, quiet at the row's end.
            .when(!p.branch.is_empty(), |d| {
                // Its branch gives way first: a long one ends in an
                // ellipsis before the project's name does.
                d.child(
                    div()
                        // Shrinks many times faster than the name.
                        .flex_shrink(8.)
                        .min_w_0()
                        .max_w(t.size.side_branch)
                        .flex()
                        .items_center()
                        .gap(px(3.))
                        .text_size(t.size.text_tiny)
                        .text_color(t.extra.side_meta)
                        .child(icon("icons/git-branch.svg", t.size.text_tiny, t.extra.side_mark))
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(p.branch.clone()),
                        ),
                )
            })
            .into_any_element()
    }

    /// One chat in the list, and under a live card the agents its reply
    /// started. `place` counts rows down the whole list: a chat that rose
    /// to the top of its part rises into its new place.
    #[allow(clippy::too_many_arguments)]
    fn chat_row(
        &mut self,
        s: &AppState,
        c: &crate::state::Chat,
        kind: RowKind,
        place: &mut usize,
        row_hover: Option<usize>,
        t: &crate::theme::Theme,
        cx: &Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let hover = t.colors.hover;
        let id = c.id;
        // A chat under its project shows again in Active or Recents: only
        // that place counts, or the two would bump each other every frame.
        let bump = if kind == RowKind::Nested {
            0
        } else {
            let was = self.places.insert(id, *place);
            let here = *place;
            *place += 1;
            if was.is_some_and(|w| w > here) {
                *self.bumps.entry(id).or_default() += 1;
            }
            self.bumps.get(&id).copied().unwrap_or(0)
        };
        let selected = s.screen == Screen::Chat && s.current == Some(id);
        let pinned = c.pinned;
        let state = self.state.clone();
        let state_pin = self.state.clone();
        let status = s.status(c);
        let unread = status == ChatStatus::Unread;
        let editing = s.renaming == Some(id);
        let menu_open = s.chat_menu == Some(id);
        let card = kind == RowKind::Card;
        let nested = kind == RowKind::Nested;
        // On a card, its project at the end: a grey folder, its name, and
        // where it runs when that's another machine.
        let tag = s
            .project(c.project)
            .filter(|p| card && !p.scratch)
            .map(|p| (p.name.clone(), crate::remote::Remote::parse(&p.path).map(|r| r.target.kind())));
        let other_cli = (card && c.agent != crate::agents::AgentKind::Kodact)
            .then(|| c.agent.label());
        let (state_menu, state_right) = (self.state.clone(), self.state.clone());
        let said = format!(
            "{}{}{}{}",
            c.title,
            if c.agent != crate::agents::AgentKind::Kodact {
                format!(", on {}", c.agent.label())
            } else {
                String::new()
            },
            match status {
                ChatStatus::Working => ", working",
                ChatStatus::NeedsYou => ", needs you",
                ChatStatus::Error => ", ended on an error",
                ChatStatus::Unread => ", new reply",
                ChatStatus::Idle => "",
            },
            if pinned { ", pinned" } else { "" }
        );
        // How long ago it last moved ("now", "2m", "9h", "3d"), quiet at the
        // row's end; hover shows the actions there. Waiting on you, on a
        // line row, "Your turn" in its place.
        let when = div()
            .flex_none()
            .group_hover("row", |st| st.invisible())
            .when(menu_open, |d| d.invisible())
            .text_size(t.size.text_tiny)
            .map(|d| match (status, crate::state::waiting_for(c)) {
                (ChatStatus::NeedsYou, _) if !card => d
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.extra.waits)
                    .child("Your turn"),
                (ChatStatus::Working, _) if !card => d,
                (_, Some(asks)) if !card => d
                    .text_color(t.extra.waits)
                    .child(if asks { "asks" } else { "you" }),
                _ => d.text_color(t.extra.side_meta).child(ago(minutes_since(c.updated))),
            });
        // A line row's lead: the chat icon (in the waiting colour while it
        // waits on you), the pin on a pinned chat at rest, the arc while it
        // works.
        let lead = {
            let mark = t.size.side_mark;
            let inner = match status {
                ChatStatus::Working => super::spinner::working(11., t.extra.working, ("chat-working", id)),
                ChatStatus::Error => icon("icons/triangle-alert.svg", t.size.icon_xs, t.extra.danger).into_any_element(),
                ChatStatus::NeedsYou => icon("icons/chat.svg", mark, t.extra.waits).into_any_element(),
                _ if pinned => icon("icons/pin.svg", mark, t.extra.side_mark).into_any_element(),
                _ => icon("icons/chat.svg", mark, t.extra.side_mark).into_any_element(),
            };
            div().w(mark).flex_none().flex().items_center().justify_center().child(inner)
        };
        let title = div()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .when(unread, |d| d.font_weight(FontWeight::SEMIBOLD).text_color(t.colors.text_strong))
            // At rest for a week: a step back.
            .when(
                !selected && status == ChatStatus::Idle && steps_back(minutes_since(c.updated)),
                |d| d.text_color(t.colors.text_muted),
            )
            .child(c.title.clone());
        let row = div()
            .id(("chat", id))
            .map(|d| super::button::reachable(d, t))
            .role(gpui::accesskit::Role::Button)
            .aria_label(SharedString::from(said))
            .aria_selected(selected)
            .group("row")
            .relative()
            .cursor_pointer()
            .map(crate::ui::button::press)
            .map(|d| {
                if card {
                    // A card (the mock's): its title and time, then what it
                    // does now and its project, on the raised ground; while
                    // it works, the selected ground and no edge; waiting on
                    // you, a stripe down its leading edge.
                    let live = status == ChatStatus::Working;
                    d.flex()
                        .flex_col()
                        // 6 between cards: the row's wrapper is a block,
                        // so a card's top and bottom margins meet as one.
                        .mt(px(2.))
                        .mb(t.space.tight)
                        .pt(px(9.))
                        .px(t.space.snug)
                        .pb(t.space.sm)
                        .rounded(t.size.radius_well)
                        .line_height(gpui::relative(t.size.side_leading))
                        .border_1()
                        .when(!selected, |d| {
                            d.bg(if live { t.extra.selected } else { t.colors.surface })
                                .border_color(if live { gpui::transparent_black() } else { t.colors.border })
                        })
                        .when(status == ChatStatus::NeedsYou, |d| {
                            d.shadow(vec![gpui::BoxShadow {
                                color: t.extra.waits,
                                offset: gpui::point(px(2.), px(0.)),
                                blur_radius: px(0.),
                                spread_radius: px(0.),
                                inset: true,
                            }])
                        })
                } else {
                    // A line: its lead, its title, its time.
                    d.flex()
                        .items_center()
                        .gap(t.space.sm)
                        .h(if nested { t.size.side_nested_row } else { t.size.row })
                        .pl(if nested { t.space.md } else { t.space.sm })
                        .pr(t.space.sm)
                        .rounded(t.size.radius_row)
                        .text_size(if nested { t.text.body_sm } else { t.size.text_ui_plus })
                }
            })
            .text_color(if selected {
                t.colors.text_strong
            } else if nested {
                t.extra.side_soft
            } else {
                t.colors.text_body
            })
            // Open: the selected ground and an edge you can see.
            .when(selected, |d| {
                crate::theme::selected(t, d)
                    .border_1()
                    .border_color(t.extra.border_strong)
            })
            .when(!selected && row_hover == Some(id), |d| {
                d.child(super::motion::hover_wash(("chat-wash", id), hover, t))
            })
            .on_hover(cx.listener(move |this, on: &bool, _, cx| {
                let next = match (*on, this.row_hover) {
                    (true, _) => Some(id),
                    (false, Some(r)) if r == id => None,
                    (false, other) => other,
                };
                if next != this.row_hover {
                    this.row_hover = next;
                    cx.notify();
                }
            }))
            .map(|d| {
                if editing {
                    // The title, editable: Enter or a click away keeps it, Esc puts it back.
                    let cancel = self.state.clone();
                    d.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .capture_key_down(move |ev: &gpui::KeyDownEvent, window, cx| {
                                if ev.keystroke.key == "escape" {
                                    cx.stop_propagation();
                                    cancel.update(cx, |s, cx| s.cancel_rename(cx));
                                    window.dispatch_action(Box::new(FocusComposer), cx);
                                }
                            })
                            .child(Input::new(&self.rename).appearance(false).text_size(t.text.body_sm)),
                    )
                } else if card {
                    d.child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(t.space.sm)
                            .child(
                                title
                                    .flex_1()
                                    .text_size(t.size.text_ui_plus)
                                    .font_weight(FontWeight::MEDIUM),
                            )
                            .child(when),
                    )
                    .child(
                        div()
                            .mt(px(5.))
                            .flex()
                            .items_center()
                            .gap(t.space.tight)
                            .min_w_0()
                            .child(
                                div()
                                    .flex_auto()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .children(card_state(s, c, status, t)),
                            )
                            .children(tag.map(|(name, machine)| {
                                div()
                                    .flex_shrink(1.)
                                    .min_w(t.size.icon_xs)
                                    .overflow_hidden()
                                    .flex()
                                    .items_center()
                                    .gap(t.space.xs)
                                    .text_size(t.size.text_tiny)
                                    .text_color(t.extra.side_meta)
                                    .child(icon("icons/project-folder.svg", t.size.text_tiny, t.extra.side_mark))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .child(name)
                                            .children(machine.map(|m| {
                                                div().ml(t.space.xs).opacity(0.8).child(m)
                                            })),
                                    )
                            }))
                            // A chat on another coding CLI says which.
                            .children(other_cli.map(|a| {
                                div()
                                    .flex_none()
                                    .whitespace_nowrap()
                                    .text_size(t.size.text_tiny)
                                    .text_color(t.extra.side_meta)
                                    .child(a)
                            })),
                    )
                } else {
                    d.child(lead).child(title.flex_1()).child(when)
                }
            })
            .when(!editing, |d| {
                d.child(
                    // On hover: pin, and the chat's menu.
                    div()
                        .flex()
                        .flex_none()
                        .gap(px(2.))
                        .absolute()
                        .right(t.space.xs)
                        .when(card, |d| d.top(t.space.xs))
                        .invisible()
                        .group_hover("row", |st| st.visible())
                        .when(menu_open, |d| d.visible())
                        .child(
                            div()
                                .id(("pin", id))
                                .map(|d| super::button::reachable(d, t))
                                .role(gpui::accesskit::Role::Button)
                                .aria_label(if pinned { "Unpin" } else { "Pin" })
                                .p(px(3.))
                                .rounded(t.radius.small)
                                .hover(move |st| st.bg(hover))
                                .child(icon(
                                    "icons/pin.svg",
                                    t.size.icon_sm,
                                    if pinned { t.colors.primary } else { t.colors.text_subtle },
                                ))
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    state_pin.update(cx, |s, cx| s.toggle_pin(id, cx));
                                }),
                        )
                        .child(
                            div()
                                .id(("chat-more", id))
                                .map(|d| super::button::reachable(d, t))
                                .role(gpui::accesskit::Role::Button)
                                .aria_label("More for this chat")
                                .p(px(3.))
                                .rounded(t.radius.small)
                                .hover(move |st| st.bg(hover))
                                .when(menu_open, |d| d.bg(hover))
                                .child(icon("icons/ellipsis.svg", t.size.icon_sm, t.colors.text_muted))
                                .on_click(move |ev, _, cx| {
                                    cx.stop_propagation();
                                    let at = ev.position();
                                    state_menu.update(cx, |s, cx| s.chat_menu_from(id, at, cx));
                                }),
                        ),
                )
            })
            .on_mouse_down(gpui::MouseButton::Right, move |ev, _, cx| {
                cx.stop_propagation();
                let at = ev.position;
                state_right.update(cx, |s, cx| {
                    s.chat_menu_at = at;
                    s.open_chat_menu(Some(id), cx)
                });
            })
            .on_click(move |_, _, cx| state.update(cx, |s, cx| s.open_chat(id, cx)));
        let mut out = vec![if bump > 0 {
            super::motion::row_in(row, SharedString::from(format!("chat-pop-{id}-{bump}")), 0, t)
        } else {
            row.into_any_element()
        }];
        if card {
            out.extend(agent_rows(s, c, status, t));
        }
        out
    }
}

/// How many endpoints answer, at any count: a dot in the status bar's
/// health colours (all answer, some don't, none do) and the count in words,
/// "7 live" or "5 of 7 live".
fn live_count(t: &crate::theme::Theme, live: usize, total: usize) -> gpui::Div {
    let dot = if total == 0 {
        t.colors.text_subtle
    } else if live == total {
        t.extra.success
    } else if live == 0 {
        t.extra.danger
    } else {
        t.extra.warning
    };
    let words = match (live, total) {
        (_, 0) => "no endpoints".to_string(),
        (0, _) => "none live".to_string(),
        (l, n) if l == n => format!("{l} live"),
        (l, n) => format!("{l} of {n} live"),
    };
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(t.space.tight)
        .child(div().size(px(6.)).rounded_full().bg(dot))
        .child(
            div()
                .text_size(t.size.text_tiny)
                .text_color(t.extra.side_meta)
                .child(words),
        )
}

/// Waiting on you: a small dot in the waiting colour with a soft ring,
/// breathing slowly unless motion is reduced.
fn your_turn_dot(id: impl Into<gpui::ElementId>, t: &crate::theme::Theme) -> gpui::AnyElement {
    // The ring is its own round wash, set around the dot without taking
    // room, so the words beside it sit where they would without it.
    let dot = div()
        .flex_none()
        .relative()
        .size(px(6.))
        .child(
            div()
                .absolute()
                .top(px(-3.))
                .left(px(-3.))
                .size(px(12.))
                .rounded_full()
                .bg(t.extra.waits_tint),
        )
        .child(div().absolute().size(px(6.)).rounded_full().bg(t.extra.waits));
    if super::motion::reduced_motion() {
        return dot.into_any_element();
    }
    dot.with_animation(
        id,
        Animation::new(Duration::from_millis(1600)).repeat(),
        |d, k| {
            // Down and back up across the period.
            let f = 1. - (k * 2. - 1.).abs();
            d.opacity(1. - 0.65 * f)
        },
    )
    .into_any_element()
}

/// A card's second line: what the chat does now. Waiting on you: the dot
/// and "Your turn". Working: the arc and the step, shimmering. A reply you
/// haven't read: a check, "Review" and the lines it changed. An error: its
/// first line.
fn card_state(
    s: &crate::state::AppState,
    c: &crate::state::Chat,
    status: ChatStatus,
    t: &crate::theme::Theme,
) -> Option<gpui::AnyElement> {
    use crate::state::{Block, Message};
    let row = || div().flex().items_center().gap(t.space.tight).min_w_0().text_size(t.text.caption);
    match status {
        ChatStatus::NeedsYou => Some(
            row()
                .child(your_turn_dot(("card-waits", c.id), t))
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.extra.waits)
                        .child("Your turn"),
                )
                .into_any_element(),
        ),
        ChatStatus::Working => {
            let words = super::chat_view::step_of(s, c)
                .map(|(_, w)| w)
                .unwrap_or_else(|| "Working".into());
            Some(
                row()
                    .child(super::spinner::working(12., t.extra.working, ("card-arc", c.id)))
                    .child(super::message::shimmer_sized(
                        ("card-step", c.id),
                        words,
                        false,
                        false,
                        Some(t.text.caption),
                        t,
                    ))
                    .into_any_element(),
            )
        }
        ChatStatus::Unread => {
            let blocks: &[Block] = c
                .messages
                .iter()
                .rev()
                .find_map(|m| match m {
                    Message::Assistant { blocks } => Some(blocks.as_slice()),
                    _ => None,
                })
                .unwrap_or(&[]);
            let files = super::changed_files::changed(blocks);
            let (adds, dels) = files.iter().fold((0, 0), |(a, d), f| (a + f.adds, d + f.dels));
            Some(
                row()
                    .child(icon("icons/check.svg", px(12.), t.extra.ready))
                    .child(div().text_color(t.extra.side_soft).child("Review"))
                    .when(!files.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(t.size.text_meta)
                                .text_color(t.extra.side_meta)
                                .child(format!("+{adds} \u{2212}{dels}")),
                        )
                    })
                    .into_any_element(),
            )
        }
        ChatStatus::Error => match c.messages.last() {
            Some(Message::Notice { text, .. }) => Some(
                row()
                    .text_color(t.extra.danger)
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(text.lines().next().unwrap_or_default().to_string()),
                    )
                    .into_any_element(),
            ),
            _ => None,
        },
        ChatStatus::Idle => None,
    }
}

/// A project's folder (Tabler), in the project's own colour: a soft tint
/// of that colour inside and its outline over it, open while its chats show.
fn project_folder(
    color: gpui::Hsla,
    open: bool,
    size: gpui::Pixels,
) -> gpui::AnyElement {
    let (fill, line) = if open {
        ("icons/project-folder-open-fill.svg", "icons/project-folder-open.svg")
    } else {
        ("icons/project-folder-fill.svg", "icons/project-folder.svg")
    };
    div()
        .size(size)
        .flex_none()
        .relative()
        .child(icon(fill, size, color.opacity(0.28)).absolute().top_0().left_0())
        .child(icon(line, size, color).absolute().top_0().left_0())
        .into_any_element()
}

/// Whether a chat goes to Active (a card) rather than Recents: it runs,
/// waits on you, ended on an error, or has a reply you haven't read.
fn is_active(status: ChatStatus) -> bool {
    !matches!(status, ChatStatus::Idle)
}

/// Whether a project's chats show under it: the project you're in starts
/// unfolded and the others folded; its chevron turns that around.
fn project_open(is_current: bool, turned: bool) -> bool {
    is_current != turned
}

impl Render for Sidebar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let row_hover = self.row_hover;
        let t = cx.theme().clone();
        let filter_now = self.state.read(cx).filter_open.then_some(());
        let shown = self
            .filter_presence
            .frame(filter_now, t.size.menu_out_ms, window)
            .map(|f| f.1);
        let mut filter = Some(self.filter(&t, shown, cx).into_any_element());
        let s = self.state.read(cx);
        let q = s.search.to_lowercase();
        let name: SharedString = s.user_name.clone().unwrap_or_else(|| "Welcome".into());
        let avatar = s.avatar.clone();
        let hover = t.colors.hover;
        let loading = s.loading;
        // At the foot, beside your name: how many endpoints answer, as a
        // health dot and "N live". Which one is in use is the status
        // bar's to say: one place for each fact.
        let (live, total) = s.endpoints.as_ref().map_or((0, 0), |e| {
            let live = e
                .profiles
                .iter()
                .filter(|p| {
                    matches!(
                        crate::health::pair_check(&p.model, s.health.get(&p.name)).0,
                        crate::health::Check::Answered { .. }
                    )
                })
                .count();
            (live, e.profiles.len())
        });

        let mut list = div()
            .id("chat-list")
            .flex_1()
            .min_h_0()
            .px(t.space.sm)
            .pb(t.space.md);
        // Chats of this project (or of every project, by the filter).
        let shown = |c: &&crate::state::Chat| {
            // One list: plain chats and every project's, newest first; the
            // filter can narrow it to the project you're in.
            let kind = s.all_chats || c.project == s.current_project;
            kind && (q.is_empty() || c.title.to_lowercase().contains(&q))
                // Archived chats only when the filter asks for them.
                && c.archived == s.show_archived
        };
        // The list as an inbox (Orca, T3 Code): what you pinned; your
        // projects, each unfolding its chats in place; then Active, every
        // chat that runs, waits on you or has news, as a card; then
        // Recents, the rest, one quiet line each, newest first. A search
        // looks through Active and Recents alone, where every chat is.
        let pinned_projects: Vec<_> = s
            .projects
            .iter()
            .filter(|p| p.pinned && q.is_empty())
            .collect();
        let narrowed = !s.all_chats || s.show_archived;
        let searching = !q.is_empty();
        let mut any = false;
        let mut place = 0usize;
        let live_rank = |c: &&crate::state::Chat| match s.status(c) {
            ChatStatus::NeedsYou => 0u8,
            ChatStatus::Working => 1,
            _ => 2,
        };
        let visible: Vec<&crate::state::Chat> = s.chats.iter().filter(shown).collect();

        // Pinned: the projects and chats you keep at hand.
        let mut pinned_rows: Vec<_> = visible.iter().copied().filter(|c| c.pinned).collect();
        if !pinned_rows.is_empty() || !pinned_projects.is_empty() {
            let folded = !searching && self.folded.contains("pinned");
            let first = !any;
            any = true;
            list = list.child(self.part_head(
                &t,
                "pinned",
                "Pinned".into(),
                None,
                folded,
                if first { filter.take() } else { None },
                narrowed,
                cx,
            ));
            let sec_body = super::motion::fold("side-sec-pinned", !folded, &t, || {
                let mut list = div().flex().flex_col().w_full();
                for p in &pinned_projects {
                    let (state, id) = (self.state.clone(), p.id);
                    let active = s.screen == Screen::Project(p.id);
                    list = list.child(
                        div()
                            .id(("pinned-project", p.id))
                            .map(|d| super::button::reachable(d, &t))
                            .role(gpui::accesskit::Role::Button)
                            .aria_label(SharedString::from(format!("Project {}", p.name)))
                            .aria_selected(active)
                            .flex()
                            .items_center()
                            .gap(t.space.sm)
                            .h(t.size.row)
                            .px(t.space.sm)
                            .rounded(t.size.radius_row)
                            .cursor_pointer()
                            .map(crate::ui::button::press)
                            .text_size(t.size.text_ui_plus)
                            .text_color(if active {
                                t.colors.text_strong
                            } else {
                                t.colors.text_body
                            })
                            .when(active, |d| crate::theme::selected(&t, d))
                            .when(!active, |d| d.hover(move |st| st.bg(hover)))
                            .child(
                                div()
                                    .w(t.size.side_mark)
                                    .flex_none()
                                    .flex()
                                    .justify_center()
                                    .child(project_folder(t.project_hue(p.id), false, t.size.side_mark)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(p.name.clone()),
                            )
                            .on_click(move |_, _, cx| state.update(cx, |s, cx| s.show_project(id, cx))),
                    );
                }
                pinned_rows.sort_by_key(live_rank);
                for c in pinned_rows {
                    list = list.children(self.chat_row(s, c, RowKind::Pinned, &mut place, row_hover, &t, cx));
                }
                Some(list.into_any_element())
            });
            list = list.children(sec_body);
        }

        // Projects: each with its folder in its own colour; the chevron
        // unfolds its chats in place, the name opens its page. The one
        // you're in starts unfolded.
        let newest = |pid: usize| {
            visible
                .iter()
                .filter(|c| c.project == pid)
                .map(|c| c.updated)
                .max()
        };
        let mut projects: Vec<&crate::state::Project> = s
            .projects
            .iter()
            .filter(|p| !p.scratch && visible.iter().any(|c| !c.pinned && c.project == p.id))
            .collect();
        projects.sort_by_key(|p| (p.id != s.current_project, std::cmp::Reverse(newest(p.id))));
        if !searching && !projects.is_empty() {
            let folded = self.folded.contains("projects");
            let first = !any;
            any = true;
            list = list.child(self.part_head(
                &t,
                "projects",
                "Projects".into(),
                None,
                folded,
                if first { filter.take() } else { None },
                narrowed,
                cx,
            ));
            let sec_body = super::motion::fold("side-sec-projects", !folded, &t, || {
                let mut list = div().flex().flex_col().w_full();
                for p in projects {
                    let mut rows: Vec<_> = visible
                        .iter()
                        .copied()
                        .filter(|c| !c.pinned && c.project == p.id)
                        .collect();
                    rows.sort_by_key(|c| (live_rank(c), std::cmp::Reverse(c.updated)));
                    let open = project_open(
                        p.id == s.current_project,
                        self.folded.contains(&format!("project-{}", p.id)),
                    );
                    list = list.child(self.project_head(s, p, &rows, open, &t, cx));
                    let chats_key = format!("side-project-chats-{}", p.id);
                    let sec_body = super::motion::fold(&chats_key, open, &t, || {
                        let mut list = div().flex().flex_col().w_full();
                        // Its chats, set in under the folder on a hairline;
                        // an id of its own, as the same chats show in Recents.
                        let mut nest = div()
                            .id(("project-chats", p.id))
                            .flex()
                            .flex_col()
                            .ml(t.space.md)
                            .border_l_1()
                            .border_color(t.colors.border);
                        for c in rows {
                            nest = nest.children(self.chat_row(s, c, RowKind::Nested, &mut place, row_hover, &t, cx));
                        }
                        // Last on the hairline: the way to the project's page.
                        let (state, pid) = (self.state.clone(), p.id);
                        let page_ink = t.extra.side_meta;
                        let page_hover = t.colors.text;
                        nest = nest.child(
                            div()
                                .id(("project-page-link", pid))
                                .map(|d| super::button::reachable(d, &t))
                                .role(gpui::accesskit::Role::Button)
                                .aria_label(SharedString::from(format!("Open the page of {}", p.name)))
                                .pl(t.space.xxl)
                                .pt(px(2.))
                                .pb(px(5.))
                                .mb(t.space.xs)
                                .cursor_pointer()
                                .map(crate::ui::button::press)
                                .line_height(gpui::relative(t.size.side_leading))
                                .text_size(t.size.text_meta)
                                .text_color(page_ink)
                                .hover(move |st| st.text_color(page_hover))
                                .child("Open project page")
                                .on_click(move |_, _, cx| {
                                    state.update(cx, |s, cx| s.show_project(pid, cx))
                                }),
                        );
                        list = list.child(nest);
                        Some(list.into_any_element())
                    });
                    list = list.children(sec_body);
                }
                Some(list.into_any_element())
            });
            list = list.children(sec_body);
        }

        // Active: every chat that runs, waits on you, failed or has a reply
        // you haven't read, wherever it lives, as a card; what waits on
        // you first.
        let mut active: Vec<_> = visible
            .iter()
            .copied()
            .filter(|c| !c.pinned && is_active(s.status(c)))
            .collect();
        active.sort_by_key(|c| (live_rank(c), std::cmp::Reverse(c.updated)));
        if !active.is_empty() {
            let folded = !searching && self.folded.contains("active");
            let first = !any;
            any = true;
            list = list.child(self.part_head(
                &t,
                "active",
                "Active".into(),
                Some(active.len()),
                folded,
                if first { filter.take() } else { None },
                narrowed,
                cx,
            ));
            let sec_body = super::motion::fold("side-sec-active", !folded, &t, || {
                let mut list = div().flex().flex_col().w_full();
                for c in active {
                    list = list.children(self.chat_row(s, c, RowKind::Card, &mut place, row_hover, &t, cx));
                }
                Some(list.into_any_element())
            });
            list = list.children(sec_body);
        }

        // Recents: every other chat, newest first, one quiet line each.
        let mut recents: Vec<_> = visible
            .iter()
            .copied()
            .filter(|c| !c.pinned && !is_active(s.status(c)))
            .collect();
        recents.sort_by_key(|c| std::cmp::Reverse(c.updated));
        if !recents.is_empty() {
            let folded = !searching && self.folded.contains("plain");
            let first = !any;
            any = true;
            list = list.child(self.part_head(
                &t,
                "plain",
                "Recents".into(),
                Some(recents.len()),
                folded,
                if first { filter.take() } else { None },
                narrowed,
                cx,
            ));
            let sec_body = super::motion::fold("side-sec-plain", !folded, &t, || {
                let mut list = div().flex().flex_col().w_full();
                for c in recents {
                    list = list.children(self.chat_row(s, c, RowKind::Recent, &mut place, row_hover, &t, cx));
                }
                Some(list.into_any_element())
            });
            list = list.children(sec_body);
        }
        if !any {
            // Headed like the groups that replace it, then what to do.
            let put_away = s
                .chats
                .iter()
                .any(|c| c.archived && (s.all_chats || c.project == s.current_project));
            let (title, hint): (&str, SharedString) = if !q.is_empty() {
                ("No chat matches", "Try fewer or other words.".into())
            } else if s.show_archived {
                (
                    "No archived chats",
                    "Archive a chat from its menu, or press A while the menu is open.".into(),
                )
            } else if put_away {
                (
                    "Every chat here is archived",
                    "The filter beside Chats shows them again.".into(),
                )
            } else {
                (
                    "No chats yet",
                    format!(
                        "Ask anything in the box, or press {} for a new chat.",
                        shortcut("N")
                    )
                    .into(),
                )
            };
            list = list
                .child(
                    div()
                        .flex()
                        .items_center()
                        .px(t.space.md)
                        .pt(t.space.lg)
                        .pb(t.space.xs)
                        .text_size(t.text.caption)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.colors.text_muted)
                        .child(div().flex_1().min_w_0().child(if s.show_archived {
                            "Archived"
                        } else {
                            "Chats"
                        }))
                        // The filter rides the first header; here, this one.
                        .children(filter.take()),
                )
                .child(
                    div()
                        .mx(t.space.sm)
                        .mt(t.space.sm)
                        .p(t.space.md)
                        .flex()
                        .gap(t.space.sm)
                        .rounded(t.radius.button)
                        .border_1()
                        .border_dashed()
                        .border_color(t.colors.border)
                        .child(icon(
                            "icons/message-square.svg",
                            t.size.icon,
                            t.colors.text_muted,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(t.space.xs)
                                .child(
                                    div()
                                        .text_size(t.text.body_sm)
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(t.colors.text)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .text_size(t.text.caption)
                                        .text_color(t.colors.text_muted)
                                        .child(hint),
                                ),
                        ),
                );
        }

        // A row of the nav: its icon in a fixed slot, its name, its key on hover.
        let nav = |key: &'static str,
                   path: &'static str,
                   label: &'static str,
                   on: bool,
                   keys: Option<SharedString>| {
            div()
                .id(SharedString::from(format!("nav-{key}")))
                .map(|d| super::button::reachable(d, &t))
                .role(gpui::accesskit::Role::Button)
                .aria_label(label)
                .aria_selected(on)
                .on_hover(super::anim_icon::track(format!("nav-{key}")))
                .group("nav")
                .flex()
                .items_center()
                .gap(t.space.snug)
                .h(t.size.side_nav_row)
                .px(t.space.sm)
                .rounded(t.radius.button)
                .cursor_pointer()
                .map(crate::ui::button::press)
                .text_size(t.text.body)
                .text_color(if on {
                    t.colors.text_strong
                } else {
                    t.colors.text_body
                })
                .when(on, |d| crate::theme::selected(&t, d))
                .when(!on, |d| d.hover(move |st| st.bg(hover)))
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .justify_center()
                        .child({
                            // Documents' page plays once per hover; Projects'
                            // folder opens while hovered (LOTTIE_PLAYER.md).
                            use super::anim_icon::{anim_icon, hovered, hovers, Play};
                            let color = if on { t.colors.text_strong } else { t.extra.side_soft };
                            let hk = format!("nav-{key}");
                            match path {
                                "icons/file-text.svg" => anim_icon(
                                    "file",
                                    hk.clone(),
                                    t.size.icon,
                                    color,
                                    Play::Replay { n: hovers(&hk), first: false },
                                ),
                                "icons/folder-open.svg" => anim_icon(
                                    "folder",
                                    hk.clone(),
                                    t.size.icon,
                                    color,
                                    Play::Hold { on: hovered(&hk) },
                                ),
                                _ => icon(path, t.size.icon, color).into_any_element(),
                            }
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(label),
                )
                // Search shows its key at the row's end, as New chat; the
                // others keep theirs in the tooltip.
                .when_some(keys.clone().filter(|_| key == "search"), |d, k| {
                    d.child(super::key_hint(&t, k))
                })
                .when_some(keys, |d, k| {
                    let tip: SharedString = format!("{label} ({k})").into();
                    d.tooltip(move |w, cx| gpui::component::tooltip::Tooltip::new(tip.clone()).build(w, cx))
                })
        };
        let account_open = s.title_menu.is_some_and(|(m, _)| m == TitleMenu::Account);
        let account = self.state.clone();

        let sheet = div()
            .size_full()
            .flex()
            .flex_col()
            // Part of the window, not a card on it: the window's own
            // colour, flush to its edges; the chat is the raised sheet.
            .overflow_hidden()
            // KodAct's name is in the window's top row; the sidebar opens
            // with Chat | Code, across its width, then search.
            .child(
                div()
                    .flex()
                    .flex_col()
                    .px(t.space.sm)
                    .pt(t.space.snug)
                    // New: the first thing to reach for (Signal): a plain row
                    // led by a small burgundy tile with its plus, its key shown.
                    .child(
                        div()
                            .id("new-chat")
                            .group("nav")
                            .map(|d| super::button::reachable(d, &t))
                            .role(gpui::accesskit::Role::Button)
                            .aria_label("New chat")
                            .flex()
                            .items_center()
                            .gap(t.space.snug)
                            .h(t.size.side_new_row)
                            .px(t.space.sm)
                            .rounded(t.radius.button)
                            .cursor_pointer()
                            .map(crate::ui::button::press)
                            .text_size(t.text.body)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.colors.text_strong)
                            .hover(move |st| st.bg(hover))
                            .child(
                                div()
                                    .flex_none()
                                    .size(t.size.icon_lg)
                                    .rounded(t.radius.small + px(2.))
                                    .bg(t.extra.accent_fill)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icon("icons/plus.svg", t.size.side_mark, t.extra.accent_fg)),
                            )
                            .child(div().flex_1().min_w_0().child("New chat"))
                            // Its key at the row's end, and in its tooltip.
                            .child(super::key_hint(&t, shortcut("N")))
                            .tooltip(|w, cx| {
                                gpui::component::tooltip::Tooltip::new(format!("New chat ({})", shortcut("N")))
                                    .build(w, cx)
                            })
                            .on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(NewChat), cx)
                            }),
                    )
                    .children(TopNav::ALL.map(|row| {
                        nav(
                            row.key(),
                            row.icon(),
                            row.label(),
                            row.open(&s.screen),
                            row.keys().map(shortcut),
                        )
                        .on_click(move |_, window, cx| window.dispatch_action(row.action(), cx))
                    })),
            )
            .map(|d| {
                if loading {
                    d.child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .child(super::skeleton::chat_list(&t)),
                    )
                } else {
                    d.child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            // More chats than fit: the foot fades, a thumb shows.
                            .child(list.cued(Ground::flat(t.extra.pane), &t))
                            .with_animation(
                                "chats-in",
                                Animation::new(Duration::from_millis(t.motion_ms)),
                                |d, delta| d.opacity(delta),
                            ),
                    )
                }
            })
            // You, on one line at the foot: your picture and your name
            // (the model shows under the composer, not here); it opens your
            // menu. Then how many endpoints answer, and Settings.
            .child(
                div()
                    .flex_none()
                    .mx(t.space.sm)
                    .flex()
                    .items_center()
                    .gap(t.space.sm)
                    .pt(t.space.snug)
                    .px(t.space.tight)
                    .pb(t.space.sm)
                    .border_t_1()
                    .border_color(t.colors.border)
                    .child(
                        div()
                            .id("sidebar-account")
                            .map(|d| super::button::reachable(d, &t))
                            .role(gpui::accesskit::Role::Button)
                            .aria_label("Your account")
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(t.space.sm)
                            .rounded(t.size.radius_row)
                            .cursor_pointer()
                            .map(crate::ui::button::press)
                            .hover(move |st| st.opacity(0.85))
                            .when(account_open, |d| d.opacity(0.85))
                            // Your picture, as you chose it on first run (or
                            // the one given you), on a small disc.
                            .child(
                                div()
                                    .flex_none()
                                    .size(px(24.))
                                    .rounded_full()
                                    .overflow_hidden()
                                    .bg(t.extra.selected)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(super::avatar_image(&avatar, 24., window)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(t.size.text_small)
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(t.colors.text_body)
                                    .child(name),
                            )
                            .on_click(move |ev, _, cx| {
                                let at = super::click_down(ev);
                                account.update(cx, |s, cx| {
                                    s.toggle_title_menu(TitleMenu::Account, at, cx)
                                })
                            }),
                    )
                    .child(live_count(&t, live, total))
                    .child(
                        div()
                            .id("sidebar-settings")
                            .map(|d| super::button::reachable(d, &t))
                            .role(gpui::accesskit::Role::Button)
                            .aria_label("Settings")
                            .size(t.size.side_gear)
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(t.radius.button)
                            .cursor_pointer()
                            .map(crate::ui::button::press)
                            .hover(move |st| st.bg(hover))
                            .tooltip(|w, cx| {
                                gpui::component::tooltip::Tooltip::new("Settings (Ctrl+,)")
                                    .build(w, cx)
                            })
                            // The gear turns while hovered, back when left.
                            .on_hover(super::anim_icon::track("sidebar-settings"))
                            .child(super::anim_icon::anim_icon(
                                "settings",
                                "sidebar-settings",
                                t.size.side_gear,
                                t.extra.side_mark,
                                super::anim_icon::Play::Hold {
                                    on: super::anim_icon::hovered("sidebar-settings"),
                                },
                            ))
                            .on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(OpenSettings), cx)
                            }),
                    ),
            );
        div().w(t.size.sidebar).flex_none().h_full().child(sheet)
    }
}

/// The sidebar collapsed (Ctrl+B): a narrow rail of the same actions as
/// icon buttons, each named in its tooltip, so nothing goes out of reach.
/// A click anywhere on it opens the sidebar again: on its bare strip that
/// alone, on a button along with what the button does.
pub fn rail(
    t: &crate::theme::Theme,
    screen: Screen,
    state: &Entity<AppState>,
) -> impl IntoElement {
    let open = state.clone();
    use super::button::Button;
    let nav = |id: &'static str, path: &'static str, tip: String, on: bool| {
        Button::icon(id, path, tip).selected(on)
    };
    let dispatch = |a: Box<dyn gpui::Action>| {
        move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut gpui::App| {
            window.dispatch_action(a.boxed_clone(), cx)
        }
    };
    div()
        .id("sidebar-rail")
        .on_click(move |_, _, cx| {
            open.update(cx, |s, cx| {
                // Open in a full window and in a compact one alike.
                s.compact_sidebar = true;
                s.set_sidebar_open(true, cx);
            })
        })
        .w(t.size.rail)
        .flex_none()
        .h_full()
        .flex()
        .flex_col()
        .items_center()
        .gap(t.space.xs)
        .py(t.space.sm)
        .bg(t.extra.pane)
        .child(
            div()
                .id("rail-new-chat")
                .map(|d| super::button::reachable(d, t))
                .role(gpui::accesskit::Role::Button)
                .aria_label("New chat")
                .size(t.size.hit)
                .flex()
                .items_center()
                .justify_center()
                .rounded(t.radius.button)
                .cursor_pointer()
                .map(crate::ui::button::press)
                .hover({
                    let h = t.colors.hover;
                    move |st| st.bg(h)
                })
                .child(
                    div()
                        .size(px(22.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(t.extra.accent_fill)
                        .child(icon("icons/plus.svg", t.size.icon_sm, t.extra.accent_fg)),
                )
                .tooltip(|window, cx| {
                    gpui::component::tooltip::Tooltip::new(format!("New chat ({})", shortcut("N")))
                        .build(window, cx)
                })
                .on_click(dispatch(Box::new(NewChat))),
        )
        // The same rows as the open sidebar, in its order, with its words
        // and keys: closing it hides the labels, nothing else.
        .children(TopNav::ALL.map(|row| {
            let tip = match row.keys() {
                Some(k) => format!("{} ({})", row.label(), shortcut(k)),
                None => row.label().to_string(),
            };
            nav(row.rail_key(), row.icon(), tip, row.open(&screen))
                .on_click(move |_, window, cx| window.dispatch_action(row.action(), cx))
        }))
        .child(div().flex_1())
        .child(
            nav(
                "rail-settings",
                "icons/settings.svg",
                format!("Settings ({})", shortcut(",")),
                false,
            )
            .on_click(dispatch(Box::new(OpenSettings))),
        )
}

/// A chat's status, in a fixed slot at its row's end: the mark in depth
/// orbiting while it works, swaying in the mark's colour when it needs you, a
/// warning when it ended on an error, the link colour's dot when a reply is
/// unread, a faint ring at rest.
/// A chat row's second line, when there is something to say: the step it
/// is on, what it waits on you for (plum, `waits`), how it failed (danger), or,
/// finished while you were away, the files it changed.
pub(super) fn second_line(
    s: &crate::state::AppState,
    c: &crate::state::Chat,
    status: ChatStatus,
    t: &crate::theme::Theme,
) -> Option<gpui::AnyElement> {
    use crate::state::{Block, Message};
    let line = |color: gpui::Hsla| {
        div()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .text_size(t.text.caption)
            .text_color(color)
    };
    match status {
        // The step, and how long the reply has run, counting.
        ChatStatus::Working => super::chat_view::step_of(s, c).map(|(_, words)| {
            div()
                .flex()
                .items_center()
                .gap(t.space.xs)
                .min_w_0()
                // "Working", in its blue, then the step.
                .child(said_as(t, "Working", t.extra.working))
                // The step shimmers while it runs, as in the chat.
                .child(super::message::shimmer_sized(
                    ("step-shimmer", c.id),
                    words,
                    false,
                    false,
                    Some(t.text.caption),
                    t,
                ))
                .children(s.turn_started(c.id).map(|since| ticking(t, since, c.id)))
                .into_any_element()
        }),
        ChatStatus::NeedsYou => super::chat_view::waiting_on(c).map(|w| {
            let mut w = w;
            if let Some(first) = w.get(..1) {
                w = first.to_uppercase() + &w[1..];
            }
            line(t.extra.waits).child(w).into_any_element()
        }),
        ChatStatus::Error => match c.messages.last() {
            Some(Message::Notice { text, .. }) => Some(
                line(t.extra.danger)
                    .child(text.lines().next().unwrap_or_default().to_string())
                    .into_any_element(),
            ),
            _ => None,
        },
        ChatStatus::Unread | ChatStatus::Idle => {
            // A reply you haven't seen: "Ready for review", in its green.
            let ready = (status == ChatStatus::Unread)
                .then(|| said_as(t, "Ready for review", t.extra.ready));
            let blocks: &[Block] = c.messages.iter().rev().find_map(|m| match m {
                Message::Assistant { blocks } => Some(blocks.as_slice()),
                _ => None,
            })?;
            let files = super::changed_files::changed(blocks);
            if files.is_empty() {
                // No files: how the last reply began, in a plain line (no
                // backticks or `**`), cut at a word.
                let said = blocks.iter().find_map(|b| match b {
                    Block::Text(text) => crate::preview_text::first_line(text, 120),
                    _ => None,
                })?;
                return Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(t.space.xs)
                        .min_w_0()
                        .children(ready)
                        .child(line(t.colors.text_subtle).child(said))
                        .into_any_element(),
                );
            }
            let (adds, dels) = files.iter().fold((0, 0), |(a, d), f| (a + f.adds, d + f.dels));
            Some(
                div()
                    .flex()
                    .items_center()
                    .gap(t.space.xs)
                    .min_w_0()
                    .children(ready)
                    .child(
                div()
                    .flex()
                    .gap(t.space.xs)
                    .font_family(t.font_mono.clone())
                    .text_size(t.size.key_text)
                    .text_color(t.colors.text_subtle)
                    .child(format!("{} file{}", files.len(), if files.len() == 1 { "" } else { "s" }))
                    .child(div().text_color(t.extra.success).child(format!("+{adds}")))
                    .child(div().text_color(t.extra.danger).child(format!("\u{2212}{dels}"))),
                    )
                    .into_any_element(),
            )
        }
    }
}

/// A turn's running time ("1m 12s"), in mono, counted afresh each second.
pub(super) fn ticking(t: &crate::theme::Theme, since: std::time::Instant, id: usize) -> gpui::AnyElement {
    let say = |since: std::time::Instant| {
        let secs = since.elapsed().as_secs();
        if secs < 60 { format!("{secs}s") } else { format!("{}m {}s", secs / 60, secs % 60) }
    };
    div()
        .flex_none()
        .font_family(t.font_mono.clone())
        .text_size(t.size.key_text)
        .text_color(t.colors.text_subtle)
        .with_animation(
            ("turn-clock", id),
            Animation::new(Duration::from_secs(1)).repeat(),
            move |d, _| d.child(say(since)),
        )
        .into_any_element()
}

/// Under a live chat, the agents its reply started: each with the arc while
/// it runs, a check when done, a cross if it failed, and what it was given.
fn agent_rows(
    s: &crate::state::AppState,
    c: &crate::state::Chat,
    status: ChatStatus,
    t: &crate::theme::Theme,
) -> Vec<gpui::AnyElement> {
    use crate::state::{Block, Message, ToolStatus};
    if !matches!(status, ChatStatus::Working | ChatStatus::NeedsYou) {
        return vec![];
    }
    let _ = s;
    let Some(Message::Assistant { blocks }) = c.messages.last() else {
        return vec![];
    };
    blocks
        .iter()
        .enumerate()
        .filter_map(|(i, b)| match b {
            Block::Tool(call) if crate::state::is_agent_tool(&call.target) => Some((i, call)),
            _ => None,
        })
        .map(|(i, call)| {
            let mark: gpui::AnyElement = match call.status {
                ToolStatus::Running => super::spinner::working(
                    10.,
                    t.extra.working,
                    SharedString::from(format!("agent-arc-{}-{i}", c.id)),
                ),
                ToolStatus::Done => icon("icons/circle-check.svg", t.size.icon_xs, t.extra.ready)
                    .into_any_element(),
                _ => icon("icons/circle-x.svg", t.size.icon_xs, t.colors.text_subtle)
                    .into_any_element(),
            };
            let what = call
                .note
                .clone()
                .unwrap_or_else(|| "An agent".into());
            div()
                .flex()
                .items_center()
                .gap(t.space.sm)
                .h(px(24.))
                .ml(t.space.xl)
                .px(t.space.md)
                .child(div().w(t.size.icon_sm).flex_none().flex().justify_center().child(mark))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_muted)
                        .child(what),
                )
                .children(call.took.map(|d| {
                    let secs = d.as_secs();
                    div()
                        .flex_none()
                        .font_family(t.font_mono.clone())
                        .text_size(t.size.key_text)
                        .text_color(t.colors.text_subtle)
                        .child(if secs < 60 { format!("{secs}s") } else { format!("{}m {}s", secs / 60, secs % 60) })
                }))
                .into_any_element()
        })
        .collect()
}

/// A chat's state as a word in its colour, then a dot: "Working · ".
fn said_as(t: &crate::theme::Theme, word: &'static str, color: gpui::Hsla) -> gpui::Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(t.space.xs)
        .text_size(t.text.caption)
        .child(div().font_weight(gpui::FontWeight::MEDIUM).text_color(color).child(word))
        .child(div().text_color(t.colors.text_subtle).child("\u{00b7}"))
}

pub fn status_mark(status: ChatStatus, id: usize, t: &crate::theme::Theme) -> gpui::AnyElement {
    let inner: gpui::AnyElement = match status {
        // A ring that turns while it works; the hand in the accent while it
        // waits on you, the same hand the chat and the notification show.
        ChatStatus::Working => super::spinner::working(12., t.extra.working, ("chat-working", id)),
        ChatStatus::NeedsYou => {
            icon("icons/hand.svg", t.size.icon_sm, t.extra.waits).into_any_element()
        }
        ChatStatus::Error => {
            icon("icons/triangle-alert.svg", t.size.icon_xs, t.extra.danger).into_any_element()
        }
        // Done while you were away: a green check, ready for review.
        ChatStatus::Unread => {
            icon("icons/circle-check.svg", t.size.icon_xs, t.extra.ready).into_any_element()
        }
        // At rest: nothing. A mark here always means something.
        ChatStatus::Idle => div().into_any_element(),
    };
    div()
        .w(t.size.icon_sm)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .child(inner)
        .into_any_element()
}

pub fn ago(minutes: u32) -> String {
    match minutes {
        0 => "now".into(),
        1..=59 => format!("{minutes}m"),
        60..=1439 => format!("{}h", minutes / 60),
        _ => format!("{}d", minutes / 1440),
    }
}

/// Whole minutes since `t` (0 for a time to come).
/// Whether a chat at rest this many minutes steps back in the list. A week,
/// not a day: yesterday's chats are still the ones you go back to.
fn steps_back(minutes: u32) -> bool {
    minutes >= 7 * 1440
}

pub(super) fn minutes_since(t: std::time::SystemTime) -> u32 {
    std::time::SystemTime::now()
        .duration_since(t)
        .map(|d| (d.as_secs() / 60).min(u32::MAX as u64) as u32)
        .unwrap_or(0)
}

/// The rows under New chat at the sidebar's top, in order. One list, so the
/// full sidebar and its tests agree on where each row goes and what it opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TopNav {
    Search,
    Documents,
    Projects,
    Board,
    Design,
}

impl TopNav {
    const ALL: [TopNav; 5] =
        [TopNav::Search, TopNav::Documents, TopNav::Projects, TopNav::Board, TopNav::Design];

    /// The row's id in the icon rail.
    fn rail_key(self) -> &'static str {
        match self {
            TopNav::Search => "rail-search",
            TopNav::Documents => "rail-documents",
            TopNav::Projects => "rail-projects",
            TopNav::Board => "rail-board",
            TopNav::Design => "rail-design",
        }
    }

    fn key(self) -> &'static str {
        match self {
            TopNav::Search => "search",
            TopNav::Documents => "documents",
            TopNav::Projects => "projects",
            TopNav::Board => "board",
            TopNav::Design => "design",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            TopNav::Search => "icons/search.svg",
            TopNav::Documents => "icons/file-text.svg",
            TopNav::Projects => "icons/folder-open.svg",
            TopNav::Board => "icons/square-kanban.svg",
            TopNav::Design => "icons/pencil-ruler.svg",
        }
    }

    fn label(self) -> &'static str {
        match self {
            TopNav::Search => "Search chats",
            TopNav::Documents => "Documents",
            TopNav::Projects => "Projects",
            TopNav::Board => "Board",
            TopNav::Design => "Design",
        }
    }

    /// The key shown in the row's tooltip, as `shortcut` takes it.
    fn keys(self) -> Option<&'static str> {
        match self {
            TopNav::Search => Some("Shift F"),
            TopNav::Projects => Some("Shift P"),
            TopNav::Board => Some("Shift B"),
            TopNav::Design => Some("Shift D"),
            TopNav::Documents => None,
        }
    }

    /// Whether the row reads as the screen in view.
    fn open(self, screen: &Screen) -> bool {
        match self {
            TopNav::Search => false,
            TopNav::Documents => *screen == Screen::Documents,
            TopNav::Projects => matches!(screen, Screen::Projects | Screen::Project(_)),
            TopNav::Board => *screen == Screen::Board,
            TopNav::Design => *screen == Screen::Design,
        }
    }

    fn action(self) -> Box<dyn gpui::Action> {
        match self {
            TopNav::Search => Box::new(crate::SearchChats),
            TopNav::Documents => Box::new(OpenDocuments),
            TopNav::Projects => Box::new(OpenProjects),
            TopNav::Board => Box::new(ShowBoard),
            TopNav::Design => Box::new(OpenDesign),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_a_chat_at_rest_a_week_steps_back() {
        assert!(!super::steps_back(1440));
        assert!(!super::steps_back(6 * 1440));
        assert!(super::steps_back(7 * 1440));
    }

    #[test]
    fn a_chat_with_news_is_a_card_and_one_at_rest_a_recent() {
        use crate::state::ChatStatus;
        for live in [ChatStatus::Working, ChatStatus::NeedsYou, ChatStatus::Error, ChatStatus::Unread] {
            assert!(super::is_active(live), "{live:?} goes to Active");
        }
        assert!(!super::is_active(ChatStatus::Idle));
    }

    #[test]
    fn the_project_youre_in_starts_unfolded_and_its_chevron_turns_it() {
        assert!(super::project_open(true, false));
        assert!(!super::project_open(true, true));
        assert!(!super::project_open(false, false));
        assert!(super::project_open(false, true));
    }

    #[test]
    fn design_sits_under_projects_and_opens_the_gallery() {
        use super::TopNav;
        use crate::state::Screen;
        let labels: Vec<_> = TopNav::ALL.iter().map(|r| r.label()).collect();
        assert_eq!(labels, ["Search chats", "Documents", "Projects", "Board", "Design"]);
        let design = TopNav::Design;
        assert_eq!(design.icon(), "icons/pencil-ruler.svg");
        assert_eq!(design.keys(), Some("Shift D"));
        assert!(design.action().partial_eq(&super::OpenDesign));
        assert!(design.open(&Screen::Design));
        assert!(!design.open(&Screen::Documents));
        assert!(!TopNav::Projects.open(&Screen::Design));
    }

    #[test]
    fn the_icon_rail_has_the_open_sidebars_rows() {
        use super::TopNav;
        // One list draws both, so they can't drift apart; each row's key is
        // a real binding.
        let keys: Vec<_> = TopNav::ALL.iter().map(|r| r.keys()).collect();
        assert_eq!(keys, [Some("Shift F"), None, Some("Shift P"), Some("Shift B"), Some("Shift D")]);
        let ids: Vec<_> = TopNav::ALL.iter().map(|r| r.rail_key()).collect();
        assert_eq!(ids, ["rail-search", "rail-documents", "rail-projects", "rail-board", "rail-design"]);
    }
}
