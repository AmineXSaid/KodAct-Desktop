//! The left sidebar, a sheet on the window's cream like the session beside
//! it: the project (opening the switcher), New chat, search, the chats
//! grouped by date (Pinned first), and you with settings at the bottom.
//! Collapses with Ctrl/⌘B.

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
        let hover = t.colors.hover;
        let loading = s.loading;
        // Under your name: how many endpoints there are ("3 endpoints").
        // Whether the one in use is local or remote is the status bar's to
        // say, beside its round trip: one place for each fact.
        let runs_on: SharedString = {
            let n = s.endpoints.as_ref().map_or(0, |e| e.profiles.len());
            format!("{n} endpoint{}", if n == 1 { "" } else { "s" }).into()
        };

        let mut list = div()
            .id("chat-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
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
        // The list in parts, as Orca's: what you pinned; then each project
        // with its chats under it (the one you're in first, then the most
        // recently busy); then plain chats. In each, what waits on you
        // first, then what works, then the newest; the head carries the
        // part's live state, and folds it.
        let pinned_projects: Vec<_> = s
            .projects
            .iter()
            .filter(|p| p.pinned && q.is_empty())
            .collect();
        let narrowed = !s.all_chats || s.show_archived;
        let mut any = false;
        let mut place = 0usize;
        let live_rank = |c: &&crate::state::Chat| match s.status(c) {
            ChatStatus::NeedsYou => 0u8,
            ChatStatus::Working => 1,
            _ => 2,
        };
        let visible: Vec<&crate::state::Chat> = s.chats.iter().filter(shown).collect();
        let mut groups: Vec<(String, Option<usize>, Vec<&crate::state::Chat>)> = vec![];
        let pinned_rows: Vec<_> = visible.iter().copied().filter(|c| c.pinned).collect();
        if !pinned_rows.is_empty() || !pinned_projects.is_empty() {
            groups.push(("pinned".into(), None, pinned_rows));
        }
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
        for p in projects {
            let rows = visible
                .iter()
                .copied()
                .filter(|c| !c.pinned && c.project == p.id)
                .collect();
            groups.push((format!("project-{}", p.id), Some(p.id), rows));
        }
        let plain: Vec<_> = visible
            .iter()
            .copied()
            .filter(|c| !c.pinned && s.project(c.project).is_none_or(|p| p.scratch))
            .collect();
        if !plain.is_empty() {
            groups.push(("plain".into(), None, plain));
        }
        let captions = part_captions(groups.iter().map(|g| g.1.is_some()));
        for ((gkey, project, mut rows), caption) in groups.into_iter().zip(captions) {
            let in_pinned = gkey == "pinned";
            if let Some(label) = caption {
                let first_row = !any;
                any = true;
                let proj_folded = q.is_empty() && self.folded.contains("projects");
                list = list.child(
                    div()
                        .id("group-projects")
                        .map(|d| super::button::reachable(d, &t))
                        .role(gpui::accesskit::Role::Button)
                        .aria_label(label)
                        .aria_expanded(!proj_folded)
                        .group("group-head")
                        .flex()
                        .items_center()
                        .gap(t.space.sm)
                        .h(t.size.row)
                        .mt(if first_row { t.space.xs } else { t.space.md })
                        .px(t.space.sm)
                        .rounded(t.radius.button)
                        .cursor_pointer()
                        .hover(move |st| st.bg(hover))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if !this.folded.remove("projects") {
                                this.folded.insert("projects".into());
                            }
                            cx.notify();
                        }))
                        .child(super::button::disclosure(
                            !proj_folded,
                            t.size.chevron,
                            t.colors.text_subtle,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(t.text.body_sm)
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.colors.text)
                                .child(label),
                        )
                        .when(first_row, |d| {
                            d.children(filter.take().map(|f| {
                                div()
                                    .id("group-filter")
                                    .on_click(|_, _, cx| cx.stop_propagation())
                                    .when(!narrowed, |d| {
                                        d.invisible().group_hover("group-head", |st| st.visible())
                                    })
                                    .child(f)
                            }))
                        }),
                );
            }
            if project.is_some() && q.is_empty() && self.folded.contains("projects") {
                continue;
            }
            if in_pinned {
                rows.sort_by_key(live_rank);
            } else {
                rows.sort_by_key(|c| (live_rank(c), std::cmp::Reverse(c.updated)));
            }
            let projects_here = if in_pinned {
                pinned_projects.as_slice()
            } else {
                &[]
            };
            let first = !any;
            any = true;
            let folded = if project.is_some() {
                q.is_empty()
            } else {
                q.is_empty() && self.folded.contains(&gkey)
            };
            let waiting = rows.iter().filter(|c| s.status(c) == ChatStatus::NeedsYou).count();
            let working = rows.iter().filter(|c| s.status(c) == ChatStatus::Working).count();
            let name: SharedString = match project {
                Some(id) => s.project(id).map(|p| p.name.clone()).unwrap_or_default(),
                None if in_pinned => "Pinned".into(),
                None => "Recents".into(),
            };
            let active_project = project.is_some_and(|id| s.screen == Screen::Project(id));
            let where_ = project.and_then(|id| s.project(id)).map(|p| {
                let remote = crate::remote::Remote::parse(&p.path);
                let tip: SharedString = match &remote {
                    Some(r) => format!("{} · {}", r.target.label(), r.path).into(),
                    None => super::paths::home_short(&p.path).into(),
                };
                (remote.map(|r| (r.target.icon(), r.target.kind())), tip)
            });
            let lead = group_lead(
                &t,
                project.map(|_| name.as_ref()),
                where_.as_ref().and_then(|(at, _)| at.map(|(glyph, _)| glyph)),
            );
            // A remote project's machine, in a word beside its name, so two
            // projects of one name tell apart at a glance.
            let machine = where_.as_ref().and_then(|(at, _)| at.map(|(_, kind)| kind));
            let place_tip = where_.map(|(_, tip)| tip);
            let gk = gkey.clone();
            let state_proj = self.state.clone();
            list = list.child(
                div()
                    .id(SharedString::from(format!("group-{gkey}")))
                    .map(|d| super::button::reachable(d, &t))
                    .role(gpui::accesskit::Role::Button)
                    .aria_label(SharedString::from(format!(
                        "{name}, {} {}{}",
                        rows.len(),
                        if rows.len() == 1 { "chat" } else { "chats" },
                        if waiting > 0 { format!(", {waiting} need you") } else { String::new() }
                    )))
                    .when(project.is_none(), |d| d.aria_expanded(!folded))
                    .when(active_project, |d| d.aria_selected(true))
                    .group("group-head")
                    .flex()
                    .items_center()
                    .gap(t.space.sm)
                    .h(t.size.row)
                    .mt(if first || caption.is_some() { t.space.xs } else { t.space.md })
                    .px(t.space.sm)
                    .rounded(t.radius.button)
                    .cursor_pointer()
                    .when(active_project, |d| crate::theme::selected(&t, d))
                    .when(!active_project, |d| d.hover(move |st| st.bg(hover)))
                    .when_some(place_tip, |d, tip| {
                        d.tooltip(move |w, cx| {
                            gpui::component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
                        })
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(pid) = project {
                            state_proj.update(cx, |s, cx| s.show_project(pid, cx));
                        } else {
                            if !this.folded.remove(&gk) {
                                this.folded.insert(gk.clone());
                            }
                            cx.notify();
                        }
                    }))
                    .when(project.is_none(), |d| {
                        d.child(super::button::disclosure(
                            !folded,
                            t.size.chevron,
                            t.colors.text_subtle,
                        ))
                    })
                    .children(lead)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(t.space.xs)
                            .child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(t.text.body_sm)
                                    .font_weight(if project.is_some() && !active_project {
                                        FontWeight::MEDIUM
                                    } else {
                                        FontWeight::SEMIBOLD
                                    })
                                    .text_color(if project.is_some() && !active_project {
                                        t.colors.text_muted
                                    } else {
                                        t.colors.text
                                    })
                                    .child(name),
                            )
                            .children(machine.map(|kind| {
                                div()
                                    .flex_none()
                                    .text_size(t.text.caption)
                                    .text_color(t.colors.text_subtle)
                                    .child(kind)
                            })),
                    )
                    .when(first, |d| {
                        d.children(filter.take().map(|f| {
                            div()
                                .id("group-filter")
                                .on_click(|_, _, cx| cx.stop_propagation())
                                .when(!narrowed, |d| {
                                    d.invisible().group_hover("group-head", |st| st.visible())
                                })
                                .child(f)
                        }))
                    })
                    // Its live state, where its rows don't show it (a
                    // project, whose chats open on its page, or a folded
                    // part): the hand when something in it waits on you,
                    // the arc and how many while work runs.
                    .when(waiting > 0 && (project.is_some() || folded), |d| {
                        d.child(icon("icons/hand.svg", t.size.icon_xs, t.extra.waits))
                    })
                    .when(working > 0 && (project.is_some() || folded), |d| {
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .child(super::spinner::working(
                                    12.,
                                    t.extra.working,
                                    SharedString::from(format!("group-arc-{gkey}")),
                                ))
                                .child(
                                    div()
                                        .font_family(t.font_mono.clone())
                                        .text_size(t.size.text_tiny)
                                        .text_color(t.colors.text_muted)
                                        .child(format!("{working}")),
                                ),
                        )
                    }),
            );
            if folded {
                continue;
            }
            let nested = project.is_some();
            for p in projects_here {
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
                        .px(t.space.md)
                        .rounded(t.radius.button)
                        .cursor_pointer()
                        .text_color(if active {
                            t.colors.text_strong
                        } else {
                            t.colors.text_muted
                        })
                        .when(active, |d| crate::theme::selected(&t, d))
                        .when(!active, |d| d.hover(move |st| st.bg(hover)))
                        .child(
                            div()
                                .w(t.size.icon_sm)
                                .flex_none()
                                .flex()
                                .justify_center()
                                .child(icon(
                                    "icons/folder-open.svg",
                                    t.size.icon_xs,
                                    t.colors.text_muted,
                                )),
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
            for (local, c) in rows.into_iter().enumerate() {
                let id = c.id;
                // Risen to the top of its group since last time: it rises
                // into place there.
                let was = self.places.insert(id, place);
                place += 1;
                if local == 0 && was.is_some_and(|w| w > place - 1) {
                    *self.bumps.entry(id).or_default() += 1;
                }
                let bump = self.bumps.get(&id).copied().unwrap_or(0);
                let selected = s.screen == Screen::Chat && s.current == Some(id);
                let pinned = c.pinned;
                let state = self.state.clone();
                let state_pin = self.state.clone();
                let status = s.status(c);
                let remote = s.chat_remote(id).map(|r| r.target.icon());
                let branch: Option<SharedString> =
                    c.worktree.as_ref().map(|w| w.branch.clone().into());
                let unread = status == ChatStatus::Unread;
                let editing = s.renaming == Some(id);
                let menu_open = s.chat_menu == Some(id);
                let folder: Option<SharedString> = s
                    .project(c.project)
                    .filter(|p| !p.scratch && in_pinned)
                    .map(|p| p.name.clone());
                let (state_menu, state_right) = (self.state.clone(), self.state.clone());
                let sub = second_line(s, c, status, &t);
                let said = format!(
                    "{}{}{}",
                    c.title,
                    match status {
                        ChatStatus::Working => ", working",
                        ChatStatus::NeedsYou => ", needs you",
                        ChatStatus::Error => ", ended on an error",
                        ChatStatus::Unread => ", new reply",
                        ChatStatus::Idle => "",
                    },
                    if pinned { ", pinned" } else { "" }
                );
                let row = div()
                    .id(("chat", id))
                    .map(|d| super::button::reachable(d, &t))
                    .role(gpui::accesskit::Role::Button)
                    .aria_label(SharedString::from(said))
                    .aria_selected(selected)
                    .group("row")
                    .flex()
                    .items_center()
                    .gap(t.space.sm)
                    .map(|d| if sub.is_some() { d.min_h(t.size.chat_row).py(t.space.xs) } else { d.h(t.size.chat_row) })
                    .px(t.space.md)
                    .when(nested, |d| d.ml(t.space.md))
                    .text_size(t.text.body)
                    .rounded(t.radius.card)
                    .cursor_pointer()
                    .text_color(if selected {
                        t.colors.text_strong
                    } else {
                        t.colors.text_body
                    })
                    .relative()
                    // The open chat: a soft fill, no coloured edge.
                    // Open, a card: the raised ground and an edge you can see.
                    .when(selected, |d| {
                        crate::theme::selected(&t, d)
                            .border_1()
                            .border_color(t.extra.border_strong)
                    })
                    .when(!selected && row_hover == Some(id), |d| {
                        d.child(super::motion::hover_wash(("chat-wash", id), hover, &t))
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
                                    .child(
                                        Input::new(&self.rename)
                                            .appearance(false)
                                            .text_size(t.text.body_sm),
                                    ),
                            )
                        } else {
                            // First, its state (Signal): the strike mark while
                            // it works, a breathing dot when it needs you, a
                            // faint ring at rest, so a glance down the list
                            // reads what is live.
                            d.child(if pinned && status == ChatStatus::Idle {
                                // A pinned chat at rest: the pin where the ring would be.
                                div()
                                    .w(t.size.icon_sm)
                                    .flex_none()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(icon("icons/pin.svg", t.size.icon_xs, t.colors.text_subtle))
                                    .into_any_element()
                            } else {
                                status_mark(status, id, &t)
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .when(unread, |d| {
                                                d.font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(t.colors.text_strong)
                                            })
                                            // At rest for a week: a step back.
                                            .when(
                                                !selected
                                                    && status == ChatStatus::Idle
                                                    && steps_back(minutes_since(c.updated)),
                                                |d| d.text_color(t.colors.text_muted),
                                            )
                                            .child(c.title.clone()),
                                    )
                                    // What it does now, what it waits on, or
                                    // what it left behind.
                                    .children(sub),
                            )
                            // At rest, a chat that works in a project shows a
                            // quiet folder (its project in the tooltip), so the
                            // one list still tells plain chats from project ones.
                            .when_some(
                                folder.filter(|_| {
                                    remote.is_none() && branch.is_none() && status == ChatStatus::Idle
                                }),
                                |d, name| {
                                    d.child(
                                        div()
                                            .id(("chat-folder", id))
                                            .flex_none()
                                            .group_hover("row", |st| st.invisible())
                                            .when(menu_open, |d| d.invisible())
                                            .tooltip(move |w, cx| {
                                                gpui::component::tooltip::Tooltip::new(format!(
                                                    "In project {name}"
                                                ))
                                                .build(w, cx)
                                            })
                                            .child(icon(
                                                "icons/folder.svg",
                                                t.size.icon_xs,
                                                t.colors.text_subtle,
                                            )),
                                    )
                                },
                            )
                            // A chat in a worktree of its own shows a branch,
                            // named in the tooltip.
                            .when_some(
                                branch.filter(|_| remote.is_none() && status == ChatStatus::Idle),
                                |d, branch| {
                                    d.child(
                                        div()
                                            .id(("chat-worktree", id))
                                            .flex_none()
                                            .group_hover("row", |st| st.invisible())
                                            .when(menu_open, |d| d.invisible())
                                            .tooltip(move |w, cx| {
                                                gpui::component::tooltip::Tooltip::new(format!(
                                                    "In its own worktree, on {branch}"
                                                ))
                                                .build(w, cx)
                                            })
                                            .child(icon(
                                                "icons/git-branch.svg",
                                                t.size.icon_xs,
                                                t.colors.text_subtle,
                                            )),
                                    )
                                },
                            )
                            // How long ago it last moved ("now", "2m", "9h",
                            // "3d"), quiet at the row's end; hover shows the
                            // actions there.
                            .when(!matches!(status, ChatStatus::Working | ChatStatus::NeedsYou), |d| d.child(
                                div()
                                    .flex_none()
                                    .group_hover("row", |st| st.invisible())
                                    .when(menu_open, |d| d.invisible())
                                    .font_family(t.font_mono.clone())
                                    .text_size(t.size.key_text)
                                    // While it waits on you, who it waits on:
                                    // "you" for a permission, "asks" for a
                                    // question, in the accent.
                                    .map(|d| match crate::state::waiting_for(c) {
                                        Some(asks) => d
                                            .text_color(t.extra.waits)
                                            .child(if asks { "asks" } else { "you" }),
                                        None => d
                                            .text_color(t.colors.text_subtle)
                                            .child(ago(minutes_since(c.updated))),
                                    }),
                            ))
                            // At rest, a chat on another machine shows where,
                            // as Claude Code marks a cloud session.
                            .when_some(remote.filter(|_| status == ChatStatus::Idle), |d, glyph| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .group_hover("row", |st| st.invisible())
                                        .when(menu_open, |d| d.invisible())
                                        .child(icon(glyph, t.size.icon_sm, t.colors.text_subtle)),
                                )
                            })
                            .child(
                                // On hover: pin, and the chat's menu.
                                div()
                                    .flex()
                                    .flex_none()
                                    .gap(px(2.))
                                    .absolute()
                                    .right(t.space.xs)
                                    .invisible()
                                    .group_hover("row", |st| st.visible())
                                    .when(menu_open, |d| d.visible())
                                    .child(
                                        div()
                                            .id(("pin", id))
                                            .map(|d| super::button::reachable(d, &t))
                                            .role(gpui::accesskit::Role::Button)
                                            .aria_label(if pinned { "Unpin" } else { "Pin" })
                                            .p(px(3.))
                                            .rounded(t.radius.small)
                                            .hover(move |st| st.bg(hover))
                                            .child(icon(
                                                "icons/pin.svg",
                                                t.size.icon_sm,
                                                if pinned {
                                                    t.colors.primary
                                                } else {
                                                    t.colors.text_subtle
                                                },
                                            ))
                                            .on_click(move |_, _, cx| {
                                                cx.stop_propagation();
                                                state_pin.update(cx, |s, cx| s.toggle_pin(id, cx));
                                            }),
                                    )
                                    .child(
                                        div()
                                            .id(("chat-more", id))
                                            .map(|d| super::button::reachable(d, &t))
                                            .role(gpui::accesskit::Role::Button)
                                            .aria_label("More for this chat")
                                            .p(px(3.))
                                            .rounded(t.radius.small)
                                            .hover(move |st| st.bg(hover))
                                            .when(menu_open, |d| d.bg(hover))
                                            .child(icon(
                                                "icons/ellipsis.svg",
                                                t.size.icon_sm,
                                                t.colors.text_muted,
                                            ))
                                            .on_click(move |ev, _, cx| {
                                                cx.stop_propagation();
                                                let at = ev.position();
                                                state_menu.update(cx, |s, cx| {
                                                    s.chat_menu_from(id, at, cx)
                                                });
                                            }),
                                    ),
                            )
                        }
                    })
                    .relative()
                    .on_mouse_down(gpui::MouseButton::Right, move |ev, _, cx| {
                        cx.stop_propagation();
                        let at = ev.position;
                        state_right.update(cx, |s, cx| {
                            s.chat_menu_at = at;
                            s.open_chat_menu(Some(id), cx)
                        });
                    })
                    .on_click(move |_, _, cx| state.update(cx, |s, cx| s.open_chat(id, cx)));
                list = list.child(if bump > 0 {
                    super::motion::row_in(
                        row,
                        SharedString::from(format!("chat-pop-{id}-{bump}")),
                        0,
                        &t,
                    )
                } else {
                    row.into_any_element()
                });
                list = list.children(agent_rows(s, c, status, &t));
            }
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
                .gap(t.space.sm)
                .h(t.size.row)
                .px(t.space.sm)
                .rounded(t.radius.button)
                .cursor_pointer()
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
                        .w(t.size.icon_lg)
                        .flex_none()
                        .flex()
                        .justify_center()
                        .child({
                            // Documents' page plays once per hover; Projects'
                            // folder opens while hovered (LOTTIE_PLAYER.md).
                            use super::anim_icon::{anim_icon, hovered, hovers, Play};
                            let color = if on { t.colors.text_strong } else { t.colors.text_muted };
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
                // Its key in its tooltip, not on the row.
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
                    .gap(px(2.))
                    .px(t.space.sm)
                    .pt(t.space.xs)
                    .pb(t.space.sm)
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
                            .gap(t.space.sm)
                            .h(t.size.row + px(2.))
                            .px(t.space.sm)
                            .mb(t.space.xs)
                            .rounded(t.radius.button)
                            .cursor_pointer()
                            .text_size(t.text.body)
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.colors.text_strong)
                            .hover(move |st| st.bg(hover))
                            .child(
                                div()
                                    .w(t.size.icon_lg)
                                    .flex_none()
                                    .flex()
                                    .justify_center()
                                    .child(
                                        div()
                                            .size(t.size.icon_lg)
                                            .rounded(t.radius.small + px(2.))
                                            .bg(t.button_face(t.extra.accent_fill))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(icon(
                                                "icons/plus.svg",
                                                t.size.icon_xs,
                                                t.extra.accent_fg,
                                            )),
                                    ),
                            )
                            .child(div().flex_1().min_w_0().child("New chat"))
                            // Its key in its tooltip, not on the row.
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
                            .child(list)
                            .with_animation(
                                "chats-in",
                                Animation::new(Duration::from_millis(t.motion_ms)),
                                |d, delta| d.opacity(delta),
                            ),
                    )
                }
            })
            // You, on one line at the foot: your picture and your name
            // (the model shows under the composer, not here); it opens
            // your menu. Settings on the right.
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(t.space.xs)
                    .p(t.space.sm)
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
                            .h(t.size.row + px(2.))
                            .px(t.space.sm)
                            .rounded(t.radius.button)
                            .cursor_pointer()
                            .hover(move |st| st.bg(hover))
                            .when(account_open, |d| d.bg(hover))
                            // Your initials on a raised disc, as the mock's `.av`:
                            // 26px, a line2 ring inside it, 600 10.5 in t2.
                            .child({
                                let initials: String = name
                                    .chars()
                                    .filter(|c| c.is_alphanumeric())
                                    .take(2)
                                    .flat_map(char::to_uppercase)
                                    .collect();
                                div()
                                    .flex_none()
                                    .size(px(26.))
                                    .rounded_full()
                                    .bg(t.extra.selected)
                                    .border_1()
                                    .border_color(t.extra.key_line)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(t.size.key_text)
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.colors.text_body)
                                    .child(initials)
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .text_size(t.text.body_sm)
                                    .child(
                                        div()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(t.colors.text_body)
                                            .child(name),
                                    )
                                    // How many endpoints there are.
                                    .child(
                                        div()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .text_size(t.text.caption)
                                            .text_color(t.colors.text_subtle)
                                            .child(runs_on),
                                    ),
                            )
                            .on_click(move |ev, _, cx| {
                                let at = super::click_down(ev);
                                account.update(cx, |s, cx| {
                                    s.toggle_title_menu(TitleMenu::Account, at, cx)
                                })
                            }),
                    )
                    .child(
                        div()
                            .id("sidebar-settings")
                            .map(|d| super::button::reachable(d, &t))
                            .role(gpui::accesskit::Role::Button)
                            .aria_label("Settings")
                            .size(t.size.control)
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(t.radius.button)
                            .cursor_pointer()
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
                                t.size.icon,
                                t.colors.text_muted,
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
        // "Working", in its blue, then the step.
        ChatStatus::Working => super::chat_view::step_of(c, s.mode).map(|(_, words)| {
            div()
                .flex()
                .items_center()
                .gap(t.space.xs)
                .min_w_0()
                .child(said_as(t, "Working", t.extra.working))
                .child(line(t.colors.text_muted).child(words))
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

/// Where a caption goes above the list's parts: "Projects" over the first
/// project part, so the projects read as one section beside Pinned and
/// Chats, which name themselves.
fn part_captions(is_project: impl Iterator<Item = bool>) -> Vec<Option<&'static str>> {
    let mut seen = false;
    is_project
        .map(|p| {
            let first = p && !seen;
            seen |= p;
            first.then_some("Projects")
        })
        .collect()
}

/// A project's lead mark in the list: its initials on a small tile, or its
/// machine's glyph when it lives on another machine (so two projects of the
/// same name, one here and one over SSH, read apart). Pinned and Recents
/// have none: their chevron and name sit where a row's title does.
fn group_lead(
    t: &crate::theme::Theme,
    project: Option<&str>,
    remote: Option<&'static str>,
) -> Option<gpui::AnyElement> {
    let slot = div()
        .size(px(18.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center();
    Some(match project {
        Some(_) if remote.is_some() => slot
            .rounded(t.radius.small)
            .bg(t.extra.selected)
            .border_1()
            .border_color(t.extra.border_strong)
            .children(remote.map(|glyph| icon(glyph, t.size.icon_xs, t.colors.text_muted)))
            .into_any_element(),
        Some(name) => {
            let letters: String = name
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty())
                .take(2)
                .filter_map(|w| w.chars().next())
                .flat_map(char::to_uppercase)
                .collect();
            slot.rounded(t.radius.small)
                .bg(t.extra.selected)
                .border_1()
                .border_color(t.extra.border_strong)
                .text_size(px(9.))
                .font_weight(FontWeight::BOLD)
                .text_color(t.colors.text_muted)
                .child(letters)
                .into_any_element()
        }
        None => return None,
    })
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
    fn the_projects_have_a_header_like_chats() {
        // Pinned, two projects, then plain chats.
        let got = super::part_captions([false, true, true, false].into_iter());
        assert_eq!(got, vec![None, Some("Projects"), None, None]);
        assert_eq!(super::part_captions([false, false].into_iter()), vec![None, None]);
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
