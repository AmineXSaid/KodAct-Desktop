//! Settings: a window over the app (dimmed backdrop, Esc or a click outside
//! closes it) with General, Models and About.
//!
//! Models is where endpoints are set up, the way KodAct for VS Code's guided
//! "Add endpoint" flow does it, as one form instead of a row of prompts:
//! start from a preset (local runtimes found on this PC are marked), then
//! name, URL, protocol and key, then the model list loaded *with* that key
//! (embedding models dropped), then one real check of the pair before it is
//! saved and selected. The key goes to Windows Credential Manager; the
//! profile in endpoints.json only names it (`${secret:…}`).

use gpui::component::input::{Input, InputEvent, InputState};
use gpui::{
    div, prelude::*, px, relative, AnyElement, Context, Entity, FontWeight, Hsla, IntoElement,
    Render, SharedString, Subscription, Window,
};

use super::*;
use crate::endpoints::{Profile, Wire, PRESETS};
use crate::state::{AppState, SettingsTab};
use crate::theme::{self, ActiveTheme, Theme};
use crate::ui::scroll_cue::{Cue as _, Ground};

/// Where a form's check stands.
#[derive(Clone, PartialEq)]
enum Status {
    Idle,
    Working(SharedString),
    Ok(SharedString),
    /// The form's own sentence ("Pick or type a model.").
    Failed(SharedString),
    /// What the endpoint answered, in words (`error_words::endpoint_problem`).
    Problem(crate::error_words::Problem),
}

pub struct Settings {
    state: Entity<AppState>,
    name: Entity<InputState>,
    // The endpoint form; open while `form` is set.
    form: bool,
    /// Editing this profile (its name before the edit), else adding.
    editing: Option<String>,
    preset: Option<&'static str>,
    ep_name: Entity<InputState>,
    ep_url: Entity<InputState>,
    ep_key: Entity<InputState>,
    ep_model: Entity<InputState>,
    wire: Wire,
    /// A gateway: its model list goes in the model menu.
    catalog: bool,
    models: Vec<String>,
    /// What the list says about each model: its name and context window.
    infos: Vec<crate::endpoints::ModelInfo>,
    /// Narrows the endpoint's model list as you type (`endpoints::find_models`).
    model_search: Entity<InputState>,
    model_scroll: gpui::ScrollHandle,
    status: Status,
    /// The check failed: offer to save anyway.
    save_anyway: bool,
    detected: Vec<&'static str>,
    commands: Entity<super::slash_commands::SlashCommands>,
    focus: gpui::FocusHandle,
    was_open: bool,
    /// Closing: the window is fading out, and goes when that is done.
    closing: bool,
    agents: Entity<super::agents_editor::AgentsEditor>,
    skills: Entity<super::skills_editor::SkillsEditor>,
    hooks: Entity<super::hooks_editor::HooksEditor>,
    mcp: Entity<super::mcp_editor::McpEditor>,
    permissions: Entity<super::permissions_editor::PermissionsEditor>,
    sandbox: Entity<super::sandbox_editor::SandboxEditor>,
    compaction: Entity<super::compaction_editor::CompactionEditor>,
    env: Entity<super::env_editor::EnvEditor>,
    plugins: Entity<super::plugins_editor::PluginsEditor>,
    memory: Entity<super::memory_view::MemoryView>,
    profiles: Entity<super::profiles_editor::ProfilesEditor>,
    _subs: Vec<Subscription>,
}

/// The Settings window's corner radius.
const PANEL_RADIUS: gpui::Pixels = px(14.);

/// The sections, in groups, with each one's icon and name.
/// A nav group: its heading and its sections (tab, icon, name).
type Section = (
    &'static str,
    &'static [(SettingsTab, &'static str, &'static str)],
);

const SECTIONS: &[Section] = &[
    (
        "KodAct",
        &[
            (
                SettingsTab::General,
                "icons/sliders-horizontal.svg",
                "General",
            ),
            (SettingsTab::Models, "icons/model.svg", "Models"),
            (SettingsTab::Profiles, "icons/layers.svg", "Profiles"),
            (SettingsTab::Clis, "icons/terminal.svg", "Coding CLIs"),
        ],
    ),
    (
        "Engine",
        &[
            (
                SettingsTab::Commands,
                "icons/square-slash.svg",
                "Slash commands",
            ),
            (SettingsTab::Agents, "icons/boxes.svg", "Agents"),
            (SettingsTab::Skills, "icons/scroll-text.svg", "Skills"),
            (SettingsTab::Hooks, "icons/webhook.svg", "Hooks"),
            (SettingsTab::Mcp, "icons/plug.svg", "MCP servers"),
            (
                SettingsTab::Permissions,
                "icons/sliders-horizontal.svg",
                "Permissions",
            ),
        ],
    ),
    (
        "Workspace",
        &[
            (SettingsTab::Sandbox, "icons/box.svg", "Sandbox"),
            (SettingsTab::Compaction, "icons/layers.svg", "Compaction"),
            // Network waits on KodAct CLI (a proxy, extra certificates): listed
            // once a setting there would change something (`planned.rs`).
            (
                SettingsTab::Environments,
                "icons/server.svg",
                "Environments",
            ),
            (SettingsTab::Memory, "icons/notebook-pen.svg", "Memory and rules"),
            (SettingsTab::Plugins, "icons/puzzle.svg", "Plugins"),
        ],
    ),
    (
        "Help",
        &[
            (SettingsTab::Guide, "icons/book-open.svg", "Guide"),
            (SettingsTab::About, "icons/info.svg", "About"),
        ],
    ),
];

impl Settings {
    pub fn new(state: Entity<AppState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = |placeholder: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let name = input("Your name", window, cx);
        let ep_name = input("kgpt", window, cx);
        let ep_url = input("https://api.example.com/v1", window, cx);
        let ep_key = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Paste the key")
                .masked(true)
        });
        let ep_model = input("Type the model id, such as qwen3-coder:30b", window, cx);
        let model_search = input("Search by name or id, or type any id", window, cx);
        let subs = vec![
            // The name saves on Enter; its Save shows only while it differs.
            cx.observe(&name, |_, _, cx| cx.notify()),
            cx.subscribe(&name, |this, _, ev: &gpui::component::input::InputEvent, cx| {
                if matches!(ev, gpui::component::input::InputEvent::PressEnter { .. }) {
                    this.save_name(cx);
                }
            }),
            cx.observe_in(&state, window, |this, state, window, cx| {
                let (open, add) = (state.read(cx).settings_open, state.read(cx).settings_add);
                if add {
                    state.update(cx, |s, _| s.settings_add = false);
                    this.open_form(None, window, cx);
                }
                // Keys go to Settings while it's open (not to the composer
                // behind it), and back to the composer when it closes.
                if open != this.was_open {
                    this.was_open = open;
                    if open {
                        window.focus(&this.focus, cx);
                    } else {
                        window.dispatch_action(Box::new(FocusComposer), cx);
                    }
                }
                if open && this.name.read(cx).value().is_empty() {
                    let n = state.read(cx).user_name.clone().unwrap_or_default();
                    this.name
                        .update(cx, |i, cx| i.set_value(n.to_string(), window, cx));
                }
                cx.notify();
            }),
            cx.subscribe_in(&ep_url, window, |this, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.models.clear();
                    cx.notify();
                }
            }),
            // A key typed after "it lists models only with a key": that
            // message is out of date (Load models again uses the key).
            cx.subscribe_in(&ep_key, window, |this, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) && matches!(this.status, Status::Failed(_) | Status::Problem(_)) {
                    this.status = Status::Idle;
                    cx.notify();
                }
            }),
            cx.subscribe_in(&ep_model, window, |_, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            }),
            // Typing narrows the list (back to its top); Enter picks the best match.
            cx.subscribe_in(
                &model_search,
                window,
                |this, _, ev: &InputEvent, window, cx| match ev {
                    InputEvent::Change => {
                        this.model_scroll.set_offset(gpui::point(px(0.), px(0.)));
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } => {
                        let q = Self::val(&this.model_search, cx);
                        let best = crate::endpoints::find_models(&this.models, &q)
                            .first()
                            .map(|m| m.to_string());
                        if let Some(m) = best {
                            Self::set(&this.ep_model, &m, window, cx);
                            cx.notify();
                        }
                    }
                    _ => {}
                },
            ),
        ];
        let commands =
            cx.new(|cx| super::slash_commands::SlashCommands::new(state.clone(), window, cx));
        let agents =
            cx.new(|cx| super::agents_editor::AgentsEditor::new(state.clone(), window, cx));
        let skills =
            cx.new(|cx| super::skills_editor::SkillsEditor::new(state.clone(), window, cx));
        let hooks = cx.new(|cx| super::hooks_editor::HooksEditor::new(state.clone(), window, cx));
        let mcp = cx.new(|cx| super::mcp_editor::McpEditor::new(state.clone(), window, cx));
        let permissions = cx
            .new(|cx| super::permissions_editor::PermissionsEditor::new(state.clone(), window, cx));
        let sandbox =
            cx.new(|cx| super::sandbox_editor::SandboxEditor::new(state.clone(), window, cx));
        let compaction =
            cx.new(|cx| super::compaction_editor::CompactionEditor::new(state.clone(), window, cx));
        let env = cx.new(|cx| super::env_editor::EnvEditor::new(state.clone(), window, cx));
        let plugins =
            cx.new(|cx| super::plugins_editor::PluginsEditor::new(state.clone(), window, cx));
        let memory = cx.new(|cx| super::memory_view::MemoryView::new(state.clone(), window, cx));
        let profiles =
            cx.new(|cx| super::profiles_editor::ProfilesEditor::new(state.clone(), window, cx));
        Self {
            state,
            name,
            form: false,
            editing: None,
            preset: None,
            ep_name,
            ep_url,
            ep_key,
            ep_model,
            model_search,
            model_scroll: gpui::ScrollHandle::new(),
            wire: Wire::Openai,
            catalog: false,
            models: vec![],
            infos: vec![],
            status: Status::Idle,
            save_anyway: false,
            detected: vec![],
            commands,
            focus: cx.focus_handle(),
            was_open: false,
            closing: false,
            agents,
            skills,
            hooks,
            mcp,
            permissions,
            sandbox,
            compaction,
            env,
            plugins,
            memory,
            profiles,
            _subs: subs,
        }
    }

    /// Esc: back out of what's open inside Settings, newest first, else close it.
    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.state.read(cx).settings_tab;
        let closed_inner = match tab {
            SettingsTab::Commands => self.commands.update(cx, |e, cx| e.back(cx)),
            SettingsTab::Agents => self.agents.update(cx, |e, cx| e.back(cx)),
            SettingsTab::Skills => self.skills.update(cx, |e, cx| e.back(cx)),
            SettingsTab::Hooks => self.hooks.update(cx, |e, cx| e.back(cx)),
            SettingsTab::Mcp => self.mcp.update(cx, |e, cx| e.back(cx)),
            SettingsTab::Plugins if self.state.read(cx).plugins_market => {
                self.state.update(cx, |s, cx| {
                    s.plugins_market = false;
                    cx.notify();
                });
                true
            }
            SettingsTab::Models if self.form => {
                self.form = false;
                cx.notify();
                true
            }
            SettingsTab::Models if self.state.read(cx).diagnosis.is_some() => {
                self.state.update(cx, |s, cx| {
                    s.diagnosis = None;
                    cx.notify();
                });
                true
            }
            _ => false,
        };
        if closed_inner || self.form {
            self.form = false;
            // The text box that had focus may be gone with the form: keep
            // keys in Settings, so the next Esc closes it.
            window.focus(&self.focus, cx);
            cx.notify();
        } else {
            self.close(cx);
        }
    }

    /// The window sinks and fades out, then goes.
    fn close(&mut self, cx: &mut Context<Self>) {
        if self.closing {
            return;
        }
        self.closing = true;
        cx.notify();
        let ms = super::motion::played(cx.theme().size.window_out_ms);
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(ms))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.closing = false;
                this.state.update(cx, |s, cx| {
                    s.settings_open = false;
                    cx.notify();
                });
            });
        })
        .detach();
    }

    fn set(input: &Entity<InputState>, v: &str, window: &mut Window, cx: &mut Context<Self>) {
        input.update(cx, |i, cx| i.set_value(v.to_string(), window, cx));
    }

    fn val(input: &Entity<InputState>, cx: &Context<Self>) -> String {
        input.read(cx).value().trim().to_string()
    }

    /// Open the form: empty to add, or filled from a profile to edit it.
    fn open_form(&mut self, profile: Option<Profile>, window: &mut Window, cx: &mut Context<Self>) {
        self.form = true;
        self.models.clear();
        self.status = Status::Idle;
        self.save_anyway = false;
        self.preset = None;
        self.editing = profile.as_ref().map(|p| p.name.clone());
        let p = profile.unwrap_or_else(|| Profile {
            name: String::new(),
            base_url: String::new(),
            wire: Wire::Openai,
            model: String::new(),
            display_name: None,
            chat_path: None,
            headers: Default::default(),
            auth: Default::default(),
            capabilities: Default::default(),
        });
        self.wire = p.wire;
        self.catalog = p.capabilities.catalog;
        Self::set(&self.ep_name, &p.name, window, cx);
        Self::set(&self.ep_url, &p.base_url, window, cx);
        Self::set(&self.ep_model, &p.model, window, cx);
        Self::set(&self.ep_key, "", window, cx);
        self.ep_key.update(cx, |i, cx| {
            i.set_placeholder(
                if self.editing.is_some() {
                    "Leave empty to keep the saved key"
                } else {
                    "Paste the key"
                },
                window,
                cx,
            );
        });
        // Which local runtimes answer right now.
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_spawn(async { crate::endpoints::detect_local() })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.detected = found;
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn pick_preset(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = PRESETS.iter().find(|p| p.id == id) else {
            return;
        };
        self.preset = Some(id);
        self.wire = p.wire;
        self.catalog = p.catalog;
        self.models.clear();
        self.status = Status::Idle;
        Self::set(&self.ep_url, p.base_url, window, cx);
        if Self::val(&self.ep_name, cx).is_empty() || self.editing.is_none() {
            Self::set(&self.ep_name, p.id, window, cx);
        }
        // A local server names its own models: list them straight away.
        if !p.key {
            self.load_models(cx);
        }
        cx.notify();
    }

    /// The key typed, else (editing) the one saved.
    fn key(&self, cx: &Context<Self>) -> Option<String> {
        let typed = Self::val(&self.ep_key, cx);
        if !typed.is_empty() {
            return Some(typed);
        }
        let old = self.editing.as_ref()?;
        crate::secrets::get(&crate::secrets::key_for(old)).or_else(|| {
            let s = self.state.read(cx);
            let p = s
                .endpoints
                .as_ref()?
                .profiles
                .iter()
                .find(|p| &p.name == old)?;
            crate::health::token(&p.auth).ok().flatten()
        })
    }

    fn load_models(&mut self, cx: &mut Context<Self>) {
        let url = Self::val(&self.ep_url, cx);
        if let Err(e) = crate::endpoints::validate_url(&url) {
            self.status = Status::Failed(e.into());
            return cx.notify();
        }
        let (wire, key) = (self.wire, self.key(cx));
        self.status = Status::Working("Loading the models…".into());
        cx.spawn(async move |this, cx| {
            let listed = cx
                .background_spawn(async move {
                    crate::endpoints::list_catalog(&url, wire, key.as_deref(), &Default::default())
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                match listed {
                    Ok(m) if m.is_empty() => {
                        s.status = Status::Failed(
                            "The endpoint listed no chat models: type the model id.".into(),
                        )
                    }
                    Ok(m) => {
                        s.status = Status::Ok(
                            format!(
                                "{} {}. Pick one.",
                                m.len(),
                                if m.len() == 1 { "model" } else { "models" }
                            )
                            .into(),
                        );
                        s.models = m.iter().map(|m| m.id.clone()).collect();
                        s.infos = m;
                    }
                    Err(e) => {
                        s.status = Status::Problem(crate::error_words::endpoint_problem(
                            "Couldn't list the models",
                            &e,
                            "You can still type the model id.",
                        ))
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Check the pair with one real request, then save and select it.
    fn check_and_save(&mut self, skip_check: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (name, url, model) = (
            Self::val(&self.ep_name, cx),
            Self::val(&self.ep_url, cx),
            Self::val(&self.ep_model, cx),
        );
        let taken: Vec<String> = self
            .state
            .read(cx)
            .endpoints
            .as_ref()
            .map(|e| {
                e.profiles
                    .iter()
                    .map(|p| p.name.clone())
                    .filter(|n| Some(n) != self.editing.as_ref())
                    .collect()
            })
            .unwrap_or_default();
        let invalid = crate::endpoints::validate_name(&name, &taken)
            .err()
            .or_else(|| crate::endpoints::validate_url(&url).err())
            .or_else(|| {
                model
                    .is_empty()
                    .then(|| "Pick or type a model.".to_string())
            });
        if let Some(e) = invalid {
            self.status = Status::Failed(e.into());
            return cx.notify();
        }
        let key = self.key(cx);
        // A preset knows; else Anthropic's format wants one, unless the
        // server is on this machine (a local gateway such as OmniRoute).
        let needs_key = match PRESETS.iter().find(|p| Some(p.id) == self.preset) {
            Some(p) => p.key,
            None => self.wire != Wire::Openai && !crate::endpoints::is_loopback(&url),
        };
        if key.is_none() && needs_key {
            self.status = Status::Failed("This endpoint needs a key.".into());
            return cx.notify();
        }
        let old = self.editing.clone().and_then(|n| {
            self.state
                .read(cx)
                .endpoints
                .as_ref()
                .and_then(|e| e.profiles.iter().find(|p| p.name == n).cloned())
        });
        let secret = crate::secrets::key_for(&name);
        let profile = Profile {
            name: name.clone(),
            base_url: url,
            wire: self.wire,
            model,
            display_name: old
                .as_ref()
                .and_then(|p| p.display_name.clone())
                .filter(|_| {
                    old.as_ref()
                        .is_some_and(|o| o.model == Self::val(&self.ep_model, cx))
                }),
            chat_path: old.as_ref().and_then(|p| p.chat_path.clone()),
            headers: old.as_ref().map(|p| p.headers.clone()).unwrap_or_default(),
            auth: if key.is_some() {
                crate::endpoints::Auth::Bearer {
                    token: crate::secrets::reference(&secret),
                }
            } else {
                crate::endpoints::Auth::None
            },
            capabilities: match old.as_ref() {
                Some(o) => crate::endpoints::Capabilities {
                    catalog: self.catalog,
                    ..o.capabilities.clone()
                },
                // Gemini takes effort as its thinking level (KodAct CLI maps it).
                None => crate::endpoints::Capabilities {
                    catalog: self.catalog,
                    effort: self.wire == Wire::Gemini,
                    ..Default::default()
                },
            },
        };
        let replaces = self.editing.clone();
        self.status = Status::Working(if skip_check {
            "Saving…".into()
        } else {
            "Checking the model with one short request…".into()
        });
        self.save_anyway = false;
        let _ = window;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    // Each failure: what was being done, and what came back.
                    if let Some(k) = &key {
                        crate::secrets::set(&secret, k)
                            .map_err(|e| ("Couldn't keep the key", e.to_string()))?;
                    }
                    if !skip_check {
                        let h = crate::health::probe(&profile, std::time::Duration::from_secs(30))
                            .map_err(|e| ("The check didn't go through", e))?;
                        if !h.servable {
                            return Err((
                                "The model didn't answer the check",
                                h.detail.unwrap_or_default(),
                            ));
                        }
                    }
                    crate::endpoints::save_profile(&profile, replaces.as_deref())
                        .map_err(|e| ("Couldn't write endpoints.json", e.to_string()))?;
                    // A rename leaves the old name's key behind: drop it.
                    if let Some(old) = replaces.filter(|o| *o != profile.name) {
                        crate::secrets::delete(&crate::secrets::key_for(&old));
                    }
                    Ok(profile.name.clone())
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                match result {
                    Ok(name) => {
                        s.form = false;
                        s.status = Status::Idle;
                        s.state.update(cx, |st, cx| {
                            st.load_endpoints(true, cx);
                            st.show_toast(format!("{name} is saved and in use."), cx);
                        });
                    }
                    Err((doing, raw)) => {
                        s.status = Status::Problem(crate::error_words::endpoint_problem(
                            doing, &raw, "",
                        ));
                        s.save_anyway = !skip_check;
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn remove(&mut self, name: String, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let n = name.clone();
            let r = cx
                .background_spawn(async move {
                    crate::secrets::delete(&crate::secrets::key_for(&n));
                    crate::endpoints::remove_profile(&n)
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.state.update(cx, |st, cx| {
                    st.load_endpoints(false, cx);
                    st.show_toast(
                        if r.is_ok() {
                            format!("Removed {name}.")
                        } else {
                            format!("{name} could not be removed.")
                        },
                        cx,
                    );
                });
            });
        })
        .detach();
    }

    // ------------------------------------------------------------ pieces

    fn section(t: &Theme, title: &str, hint: Option<&str>) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .text_size(t.text.body_sm)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.colors.text_strong)
                    .child(title.to_string()),
            )
            .children(hint.map(|h| {
                div()
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_muted)
                    .line_height(relative(1.4))
                    .child(h.to_string())
            }))
    }

    /// A group of settings: a quiet heading over a white card whose rows
    /// are split by hairlines.
    fn card(t: &Theme, heading: &str, rows: Vec<AnyElement>) -> gpui::Div {
        let mut card = div()
            .flex()
            .flex_col()
            .bg(t.colors.surface)
            .border_1()
            .border_color(t.colors.border)
            .rounded(t.radius.card);
        for (i, row) in rows.into_iter().enumerate() {
            card = card.child(
                div()
                    .when(i > 0, |d| d.border_t_1().border_color(t.colors.border))
                    .child(row),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .px(px(2.))
                    .text_size(t.text.body_sm)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.colors.text_strong)
                    .child(heading.to_string()),
            )
            .child(card.shadow(t.elevation_grain()))
    }

    /// One setting: its name and hint, and its control beside them, or
    /// under them when `stacked`.
    fn row(
        t: &Theme,
        title: &str,
        hint: Option<&str>,
        control: AnyElement,
        stacked: bool,
    ) -> AnyElement {
        let label = Self::section(t, title, hint).flex_1().min_w_0();
        if stacked {
            div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .px(px(16.))
                .py(px(14.))
                .child(label)
                .child(control)
                .into_any_element()
        } else {
            div()
                .flex()
                .items_center()
                .gap(px(16.))
                .px(px(16.))
                .py(px(14.))
                .child(label)
                .child(div().flex_none().child(control))
                .into_any_element()
        }
    }

    fn field(t: &Theme, label: &str, input: &Entity<InputState>) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(
                div()
                    .text_size(t.text.caption)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.colors.text_muted)
                    .child(label.to_string()),
            )
            .child(Self::boxed(
                t,
                Input::new(input)
                    .appearance(false)
                    .text_size(t.text.body_sm)
                    .into_any_element(),
            ))
    }

    fn boxed(t: &Theme, child: AnyElement) -> gpui::Div {
        div()
            .h(t.size.field_h)
            .px(px(4.))
            .flex()
            .items_center()
            .rounded(t.radius.field)
            .bg(t.colors.surface)
            .border_1()
            .border_color(t.extra.border_strong)
            .child(div().flex_1().min_w_0().child(child))
    }

    fn chip(
        t: &Theme,
        id: impl Into<gpui::ElementId>,
        label: impl Into<SharedString>,
        on: bool,
    ) -> gpui::Stateful<gpui::Div> {
        let hover = t.colors.hover;
        let label: SharedString = label.into();
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(5.))
            .h(px(26.))
            .px(px(10.))
            .rounded(t.radius.compact)
            .border_1()
            .border_color(if on {
                t.colors.primary
            } else {
                t.colors.border
            })
            .bg(if on {
                t.colors.primary_tint
            } else {
                t.colors.surface
            })
            .text_size(t.text.caption)
            .text_color(if on { t.colors.primary } else { t.colors.text })
            .cursor_pointer()
            .when(!on, |d| d.hover(move |s| s.bg(hover)))
            .when(!label.is_empty(), |d| d.child(label))
    }

    fn save_name(&mut self, cx: &mut Context<Self>) {
        let n = self.name.read(cx).value().to_string();
        if n.trim().is_empty() {
            return;
        }
        self.state.update(cx, |s, cx| match s.set_user_name(&n, cx) {
            Ok(()) => s.show_toast("Saved your name.", cx),
            Err(e) => s.show_toast(e, cx),
        });
    }

    fn general(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let s = self.state.read(cx);
        let (dark, default_mode, bypass, browser) =
            (s.dark, s.default_mode, s.bypass_allowed, s.browser);
        let behaviour = s.behaviour.clone();
        let (libreoffice, office_installing) = (s.libreoffice, s.office_installing);
        let name_row = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div().w(px(260.)).child(Self::boxed(
                    t,
                    Input::new(&self.name)
                        .appearance(false)
                        .text_size(t.text.body_sm)
                        .into_any_element(),
                )),
            )
            .when(
                {
                    let typed = self.name.read(cx).value().trim().to_string();
                    !typed.is_empty() && Some(typed.as_str()) != s.user_name.as_deref().map(str::trim)
                },
                |d| {
                    d.child(
                        super::button::Button::secondary("save-name", "Save").on_click(
                            cx.listener(|this, _, _, cx| this.save_name(cx)),
                        ),
                    )
                },
            );
        let appearance = super::button::Segmented::new("appearance", "Appearance")
            .option("Light", !dark, move |_, window, cx| {
                if dark {
                    window.dispatch_action(Box::new(ToggleTheme), cx)
                }
            })
            .option("Dark", dark, move |_, window, cx| {
                if !dark {
                    window.dispatch_action(Box::new(ToggleTheme), cx)
                }
            });
        // One of a few: the segmented control, as Appearance above it.
        let mut modes = super::button::Segmented::new("default-mode", "New chats start in");
        for m in crate::modes::ModeId::offered(Some(default_mode)) {
            if m == crate::modes::ModeId::Bypass && (!bypass || crate::modes::bypass_blocked()) {
                continue;
            }
            let state = self.state.clone();
            modes = modes.option(m.label(), m == default_mode, move |_, _, cx| {
                state.update(cx, |s, cx| {
                    s.default_mode = m;
                    cx.notify();
                })
            });
        }
        let state = self.state.clone();
        let bypass_row = super::button::Switch::new("bypass", bypass, "Dangerous mode")
            .on_toggle(move |on, _, cx| {
                state.update(cx, |s, cx| {
                    // Turning it on asks first (the confirm window); off is at once.
                    if on {
                        s.confirm = Some(crate::state::Confirm::Bypass);
                        cx.notify();
                        return;
                    }
                    s.bypass_allowed = false;
                    if s.default_mode == crate::modes::ModeId::Bypass {
                        s.default_mode = crate::modes::ModeId::Manual;
                    }
                    cx.notify();
                })
            });
        let (notify_on, tray_on) = (s.notify_needs_you, s.close_to_tray);
        let state = self.state.clone();
        let notify_row = super::button::Switch::new("notify-needs-you", notify_on, "Notify me when a chat needs me")
            .on_toggle(move |on, _, cx| {
                state.update(cx, |s, cx| {
                    s.notify_needs_you = on;
                    s.save_window();
                    cx.notify();
                })
            });
        let state = self.state.clone();
        let animate_row = super::button::Switch::new("animate-text", s.animate_text, "Animate text")
            .on_toggle(move |on, _, cx| state.update(cx, |s, cx| s.set_animate_text(on, cx)));
        let state = self.state.clone();
        let tray_row = super::button::Switch::new("close-to-tray", tray_on, "Keep running in the tray")
            .on_toggle(move |on, _, cx| {
                state.update(cx, |s, cx| {
                    s.close_to_tray = on;
                    s.save_window();
                    cx.notify();
                })
            });
        let browser_row = super::button::Switch::new("browser", browser, "Web browser")
            .on_toggle(|_, window, cx| window.dispatch_action(Box::new(super::ToggleBrowser), cx));
        // Each group is one white card with hairline rows: the setting on
        // the left, its control on the right (or below, when it is a row of
        // choices), and the cards rise in one after another.
        // What the office-documents skill runs on (`doc_tools.rs`): found or
        // set up at launch; each row says where it stands and offers the
        // one thing left to do.
        let said = |text: &str, ok: bool| {
            div()
                .flex()
                .items_center()
                .gap(t.space.xs)
                .text_size(t.text.caption)
                .text_color(t.colors.text_muted)
                .when(ok, |d| {
                    d.child(icon("icons/check.svg", t.size.icon_sm, t.extra.success))
                })
                .child(text.to_string())
        };
        let doc_tools_row = {
            use crate::doc_tools::Python;
            let set_up = |label: &'static str| {
                super::button::Button::secondary("doc-tools-set-up", label).on_click(
                    |_, window, cx| {
                        window.dispatch_action(Box::new(super::SetUpDocumentTools), cx)
                    },
                )
            };
            let row = div().flex().items_center().gap(t.space.sm);
            match crate::doc_tools::python() {
                Python::Ready(_) => row.child(said("Ready", true)),
                Python::Installing => row.child(said("Setting up…", false)),
                Python::Unknown => row.child(said("Checking…", false)),
                Python::Missing(_) => row
                    .child(said("Not set up", false))
                    .child(set_up("Set up")),
                Python::NoPython => row
                    .child(said("Needs Python 3", false))
                    .child(set_up("Try again")),
            }
        };
        let office_row = {
            let row = div().flex().items_center().gap(t.space.sm);
            if libreoffice {
                row.child(said("Installed", true))
            } else if office_installing {
                row.child(said("Installing…", false))
            } else {
                row.child(said("Not installed", false)).child(
                    super::button::Button::secondary(
                        "libreoffice-install",
                        if cfg!(windows) { "Install" } else { "Get it" },
                    )
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(super::InstallLibreOffice), cx)
                    }),
                )
            }
        };
        // KodAct CLI's nudges and its reasoning carry-over: one switch each,
        // saved to settings.json; every chat picks a change up from its next
        // message (`AppState::set_behaviour`).
        let behaviour_row = |item: &crate::behaviour::Item| {
            let on = behaviour.iter().any(|(k, v)| *k == item.key && *v);
            let state = self.state.clone();
            let key = item.key;
            Self::row(
                t,
                item.title,
                Some(item.hint),
                super::button::Switch::new(SharedString::from(format!("behaviour-{key}")), on, item.title)
                    .on_toggle(move |on, _, cx| {
                        state.update(cx, |s, cx| s.set_behaviour(key, on, cx))
                    })
                    .into_any_element(),
                false,
            )
        };
        let nudge_rows: Vec<AnyElement> = crate::behaviour::NUDGES
            .iter()
            .map(&behaviour_row)
            .collect();
        let reasoning_rows = vec![behaviour_row(&crate::behaviour::CARRY)];
        let mut outside = vec![Self::row(
            t,
            "Notify me when a chat needs me",
            Some("When a chat asks for permission or a choice while KodAct isn't in front, a notification says so and the taskbar button flashes. Answer from its buttons, or click it to open the chat."),
            notify_row.into_any_element(),
            false,
        )];
        if cfg!(windows) {
            outside.push(Self::row(
                t,
                "Keep running in the tray",
                Some("Closing the window keeps KodAct and its chats running, in the tray by the clock. Quit from the tray's menu."),
                tray_row.into_any_element(),
                false,
            ));
        }
        // Updates (`update.rs`): the switch, then where it stands and the
        // one thing to do (Check now, or Restart when one is ready).
        let state = self.state.clone();
        let auto_row = super::button::Switch::new("auto-update", s.auto_update, "Check for updates")
            .on_toggle(move |on, _, cx| {
                state.update(cx, |s, cx| {
                    s.auto_update = on;
                    s.save_window();
                    if on {
                        s.check_for_update(false, cx);
                    }
                    cx.notify();
                })
            });
        let current = crate::update::CURRENT;
        let (where_, ready) = match &s.update {
            crate::update::Status::Checking => (format!("KodAct {current}. Checking…"), false),
            crate::update::Status::UpToDate => (format!("KodAct {current}, the newest."), false),
            crate::update::Status::Downloading(v) => (format!("KodAct {current}. Downloading {v}…"), false),
            crate::update::Status::Ready { release, .. } => (
                if release.notes.trim().is_empty() {
                    format!("KodAct {} is ready to install.", release.version)
                } else {
                    format!("KodAct {} is ready to install: {}", release.version, release.notes.trim())
                },
                true,
            ),
            crate::update::Status::Failed(e) => (format!("KodAct {current}. The last check didn't work: {e}."), false),
            crate::update::Status::Idle => (format!("KodAct {current}."), false),
            crate::update::Status::Applying => ("Installing the update as KodAct closes…".to_string(), false),
        };
        let now_button = if ready {
            super::button::Button::primary("update-now", "Restart to update")
                .with_icon("icons/refresh-cw.svg")
                .on_click(|_, window, cx| window.dispatch_action(Box::new(super::RestartToUpdate), cx))
        } else {
            super::button::Button::secondary("update-now", "Check now")
                .loading(matches!(
                    s.update,
                    crate::update::Status::Checking | crate::update::Status::Downloading(_)
                ))
                .on_click(|_, window, cx| window.dispatch_action(Box::new(super::CheckForUpdates), cx))
        };
        let updates = vec![
            Self::row(
                t,
                "Check for updates",
                Some("Every few hours KodAct looks for a new version on GitHub, downloads it in the background and checks it is KodAct's own. It installs when you restart or quit, never in the middle of your work."),
                auto_row.into_any_element(),
                false,
            ),
            Self::row(t, "Version", Some(&where_), now_button.into_any_element(), false),
        ];
        let groups: [(&str, Vec<AnyElement>); 8] = [
            (
                "You",
                vec![
                    Self::row(
                        t,
                        "Your name",
                        Some("What KodAct calls you on the new-chat screen."),
                        name_row.into_any_element(),
                        true,
                    ),
                    Self::row(
                        t,
                        "Appearance",
                        Some("Light or dark, for the whole app."),
                        appearance.into_any_element(),
                        false,
                    ),
                    Self::row(
                        t,
                        "Animate text",
                        Some("Replies, tool output and what you type write themselves in, softly. Off, text shows at once."),
                        animate_row.into_any_element(),
                        false,
                    ),
                ],
            ),
            (
                "Chats",
                vec![Self::row(
                    t,
                    "New chats start in",
                    Some("Unless a project or a KodAct settings file (permissions.defaultMode) names one. Shift+Tab changes the mode inside a chat."),
                    // As wide as its choices, as Appearance's.
                    div().flex().child(modes).into_any_element(),
                    true,
                )],
            ),
            ("While you're away", outside),
            ("Updates", updates),
            (
                "Safety",
                vec![
                    Self::row(
                        t,
                        "Dangerous mode",
                        Some("Offers KodAct CLI's bypassPermissions mode: it runs any tool without asking. Only for throwaway folders or a sandbox."),
                        bypass_row.into_any_element(),
                        false,
                    ),
                    Self::row(
                        t,
                        "Web browser",
                        Some("Lets KodAct's agents drive the browser in the side panel: open pages and tabs, click, type, read, run scripts, take screenshots. You watch it live. Each step asks first."),
                        browser_row.into_any_element(),
                        false,
                    ),
                ],
            ),
            (
                "Documents",
                vec![
                    Self::row(
                        t,
                        "Document tools",
                        Some("What KodAct edits Word, Excel, PowerPoint and PDF files with. Set up for you the first time KodAct starts."),
                        doc_tools_row.into_any_element(),
                        false,
                    ),
                    Self::row(
                        t,
                        "LibreOffice",
                        Some("Shows documents as they print, recalculates workbooks and exports to PDF. Without it, the panel shows a file's text."),
                        office_row.into_any_element(),
                        false,
                    ),
                ],
            ),
            ("Nudges: notes KodAct adds while it works", nudge_rows),
            ("Reasoning", reasoning_rows),
        ];
        let mut page = div()
            .flex()
            .flex_col()
            .gap(t.space.loose)
            .child(super::editor_kit::header(
                t,
                "General",
                "Who you are, how KodAct looks, and how new chats start.",
                None,
            ));
        for (i, (heading, rows)) in groups.into_iter().enumerate() {
            page = page.child(super::motion::row_in_full(
                Self::card(t, heading, rows),
                ("general-card-in", i),
                i,
                t,
            ));
        }
        page.into_any_element()
    }

    fn models_list(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let s = self.state.read(cx);
        let profiles = s
            .endpoints
            .as_ref()
            .map(|e| e.profiles.clone())
            .unwrap_or_default();
        let active = s.active_profile().map(|p| p.name.clone());
        let mut list = div().flex().flex_col().gap(px(8.));
        if profiles.is_empty() {
            list = list.child(super::editor_kit::empty(
                t,
                "No endpoints yet. Add one: a cloud API with its key, or a model server running on this PC.",
            ));
        }
        for p in profiles {
            let (check, syncing) = crate::health::pair_check(&p.model, s.health.get(&p.name));
            // The check, as a badge: how fast it answered (its tone the ping's),
            // or that it didn't, with why on a line of its own.
            let (badge_bg, badge_fg, badge, why): (Hsla, Hsla, String, Option<String>) =
                match &check {
                    crate::health::Check::Answered { ms, .. } => {
                        let (bg, fg) = match crate::health::ping_tone(*ms) {
                            crate::health::Tone::Fast => {
                                (t.extra.ping_fast_bg, t.extra.ping_fast_fg)
                            }
                            crate::health::Tone::Fair => {
                                (t.extra.ping_fair_bg, t.extra.ping_fair_fg)
                            }
                            crate::health::Tone::Slow => {
                                (t.extra.ping_slow_bg, t.extra.ping_slow_fg)
                            }
                        };
                        (
                            bg,
                            fg,
                            format!("Answered · {}", crate::health::ping_text(*ms)),
                            None,
                        )
                    }
                    crate::health::Check::Failed { detail }
                    | crate::health::Check::Unreachable { detail } => (
                        // Amber, as anything that wants a look: not an alarm.
                        t.extra.warning_tint,
                        t.extra.warning,
                        "Didn't answer".into(),
                        Some(detail.clone()),
                    ),
                    _ if syncing => (
                        t.colors.hover,
                        t.colors.text_muted,
                        "Checking…".into(),
                        None,
                    ),
                    _ => (
                        t.colors.hover,
                        t.colors.text_muted,
                        "Not checked".into(),
                        None,
                    ),
                };
            let in_use = active.as_deref() == Some(p.name.as_str());
            let (use_state, edit_p, rm_name) = (self.state.clone(), p.clone(), p.name.clone());
            let name = p.name.clone();
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .px(t.space.lg)
                    .py(px(12.))
                    .rounded(t.radius.card)
                    .border_1()
                    .border_color(if in_use {
                        t.colors.primary.opacity(0.5)
                    } else {
                        t.colors.border
                    })
                    .bg(t.colors.surface)
                    .shadow(t.elevation_grain())
                    // The protocol as a tile, so endpoints scan as a column.
                    .child(
                        div()
                            .flex_none()
                            .size(px(36.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(t.radius.card)
                            .bg(t.extra.sunk)
                            .border_1()
                            .border_color(t.colors.border)
                            .child(icon(
                                "icons/model.svg",
                                t.size.icon,
                                t.colors.text_muted,
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .text_size(t.text.body_sm)
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(t.colors.text_strong)
                                            .child(p.display().to_string()),
                                    )
                                    .when(in_use, |d| {
                                        d.child(theme::pill(
                                            t,
                                            t.colors.primary_tint,
                                            t.colors.primary,
                                            "In use",
                                        ))
                                    }),
                            )
                            .child(
                                div()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(t.text.caption)
                                    .text_color(t.colors.text_muted)
                                    .child(format!(
                                        "{} · {} · {}",
                                        p.name,
                                        crate::endpoints::host_of(&p.base_url),
                                        p.wire.label()
                                    )),
                            )
                            .children(why.map(|w| {
                                // The reason, as a sentence.
                                let mut c = w.chars();
                                let w: String = c
                                    .next()
                                    .map(|f| f.to_uppercase().chain(c).collect())
                                    .unwrap_or_default();
                                div()
                                    .pt(px(2.))
                                    .line_clamp(2)
                                    .text_size(t.text.caption)
                                    .text_color(t.colors.text_muted)
                                    .line_height(relative(1.4))
                                    .child(w)
                            })),
                    )
                    .child(theme::pill(t, badge_bg, badge_fg, badge).flex_none())
                    .when(!in_use, |d| {
                        d.child(
                            super::button::Button::secondary(
                                SharedString::from(format!("use-{name}")),
                                "Use",
                            )
                            .compact()
                            .on_click(move |_, _, cx| {
                                use_state.update(cx, |s, cx| s.select_profile(&name, cx))
                            }),
                        )
                    })
                    .child(
                        super::editor_kit::icon_button(
                            t,
                            SharedString::from(format!("edit-{}", p.name)),
                            "icons/pencil.svg",
                            "Edit this endpoint",
                            false,
                        )
                        .aria_label(SharedString::from(format!("{}: {}", "Edit this endpoint", p.name)))
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.open_form(Some(edit_p.clone()), window, cx)
                            },
                        )),
                    )
                    .child({
                        let (state, name) = (self.state.clone(), p.name.clone());
                        super::editor_kit::icon_button(
                            t,
                            SharedString::from(format!("diagnose-{}", p.name)),
                            "icons/stethoscope.svg",
                            "Diagnose: DNS, connection, TLS and the key, step by step",
                            false,
                        )
                        .aria_label(SharedString::from(format!("{}: {}", "Diagnose: DNS, connection, TLS and the key, step by step", p.name)))
                        .on_click(move |_, _, cx| state.update(cx, |s, cx| s.diagnose(&name, cx)))
                    })
                    .child(
                        div()
                            .id(SharedString::from(format!("rm-{}", p.name)))
                            .size(px(26.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(t.radius.button)
                            .cursor_pointer()
                            .map(crate::ui::button::press)
                            .hover({
                                let h = t.extra.danger_tint;
                                move |s| s.bg(h)
                            })
                            .child(icon("icons/trash.svg", t.size.icon_sm, t.colors.text_muted))
                            .tooltip(|window, cx| {
                                gpui::component::tooltip::Tooltip::new(
                                    "Remove this endpoint and its saved key",
                                )
                                .build(window, cx)
                            })
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.remove(rm_name.clone(), cx)),
                            ),
                    ),
            );
        }
        let state = self.state.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(super::editor_kit::header(
                t,
                "Models",
                "Each endpoint is a URL and the model it runs. KodAct checks each one with a tiny request; the one in use answers your chats.",
                Some(
                    super::button::Button::primary("add-endpoint", "Add endpoint")
                        .with_icon("icons/plus.svg")
                        .on_click(cx.listener(|this, _, window, cx| this.open_form(None, window, cx)))
                        .into_any_element(),
                ),
            ))
            .child(list)
            .child(
                div()
                    .flex()
                    .gap(px(14.))
                    .child(div().id("check-all").flex().items_center().gap(px(5.)).cursor_pointer().text_size(t.text.caption).text_color(t.colors.primary).child(icon("icons/refresh-cw.svg", t.size.icon_xs, t.colors.primary)).child("Check all again").on_click({
                        let state = state.clone();
                        move |_, _, cx| state.update(cx, |s, cx| s.sync_all(cx))
                    }))
                    .child(div().id("open-json").flex().items_center().gap(px(5.)).cursor_pointer().text_size(t.text.caption).text_color(t.colors.primary).child(icon("icons/file-text.svg", t.size.icon_xs, t.colors.primary)).child("Open endpoints.json").on_click({
                        let state = state.clone();
                        move |_, _, cx| state.update(cx, |s, cx| s.open_endpoints_file(cx))
                    }))
                    .child(div().id("guide").flex().items_center().gap(px(5.)).cursor_pointer().text_size(t.text.caption).text_color(t.colors.primary).child(icon("icons/route.svg", t.size.icon_xs, t.colors.primary)).child("Setup guide").on_click(move |_, _, cx| state.update(cx, |s, cx| {
                        s.settings_open = false;
                        s.show_endpoint_guide(cx);
                    }))),
            )
            .into_any_element()
    }

    fn models_form(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let mut presets = div().flex().flex_wrap().gap(px(6.));
        for p in PRESETS.iter() {
            let found = self.detected.contains(&p.id);
            let id = p.id;
            presets = presets.child(
                Self::chip(
                    t,
                    SharedString::from(format!("preset-{id}")),
                    p.label,
                    self.preset == Some(id),
                )
                .when(found, |d| {
                    d.child(
                        div()
                            .size(px(6.))
                            .rounded(t.radius.pill)
                            .bg(t.extra.success),
                    )
                })
                .on_click(cx.listener(move |this, _, window, cx| this.pick_preset(id, window, cx))),
            );
        }
        let found_note = (!self.detected.is_empty()).then(|| {
            let names: Vec<&str> = PRESETS
                .iter()
                .filter(|p| self.detected.contains(&p.id))
                .map(|p| p.label)
                .collect();
            format!("Running on this PC: {}.", names.join(", "))
        });
        let wire = self.wire;
        let wire_row =
            div()
                .flex()
                .gap(px(6.))
                .child(
                    Self::chip(t, "wire-openai", "OpenAI-compatible", wire == Wire::Openai)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.wire = Wire::Openai;
                            this.models.clear();
                            cx.notify();
                        })),
                )
                .child(
                    Self::chip(
                        t,
                        "wire-anthropic",
                        "Anthropic Messages",
                        wire == Wire::Anthropic,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.wire = Wire::Anthropic;
                        this.models.clear();
                        cx.notify();
                    })),
                )
                .child(
                    Self::chip(t, "wire-gemini", Wire::Gemini.label(), wire == Wire::Gemini)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.wire = Wire::Gemini;
                            this.models.clear();
                            cx.notify();
                        })),
                );
        let model_section = self.model_picker(t, cx);
        let status = match &self.status {
            Status::Idle => None,
            Status::Working(s) => Some((t.colors.text_muted, "icons/loader-circle.svg", s.clone())),
            Status::Ok(s) => Some((t.extra.success, "icons/circle-check.svg", s.clone())),
            Status::Failed(_) | Status::Problem(_) => None,
        };
        // A failure: the calm card, its words from the endpoint's answer.
        let problem = match &self.status {
            Status::Failed(s) => Some(crate::error_words::endpoint_problem("", s, "")),
            Status::Problem(p) => Some(p.clone()),
            _ => None,
        }
        .map(|p| {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (&p.headline, &p.todo, &p.detail).hash(&mut h);
            super::problem_card::render(
                &format!("form-status-{:x}", h.finish()),
                &p,
                vec![],
                true,
                t,
            )
        });
        let title = if self.editing.is_some() {
            "Edit endpoint"
        } else {
            "Add an endpoint"
        };
        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(super::editor_kit::back(t, "back", "Endpoints").on_click(cx.listener(|this, _, _, cx| {
                this.form = false;
                cx.notify();
            })))
            .child(super::editor_kit::header(t, title, "Start from a preset or fill it in. KodAct lists the models with your key, checks the one you pick with a short request, then saves it and uses it.", None))
            .child(div().flex().flex_col().gap(px(6.)).child(div().text_size(t.text.caption).font_weight(FontWeight::MEDIUM).text_color(t.colors.text_muted).child("Start from")).child(presets).children(found_note.map(|n| div().text_size(t.text.caption).text_color(t.extra.success).child(n))))
            .child(div().flex().gap(px(10.)).child(div().w(px(170.)).child(Self::field(t, "Name", &self.ep_name))).child(div().flex_1().min_w_0().child(Self::field(t, "Base URL", &self.ep_url))))
            .child(div().flex().flex_col().gap(px(6.)).child(div().text_size(t.text.caption).font_weight(FontWeight::MEDIUM).text_color(t.colors.text_muted).child("Protocol")).child(wire_row))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .child(super::button::Switch::new("ep-catalog", self.catalog, "List all its models in the model menu").on_toggle({
                        let this = cx.entity().downgrade();
                        move |on, _, cx| {
                            let _ = this.update(cx, |this, cx| {
                                this.catalog = on;
                                cx.notify();
                            });
                        }
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(div().text_size(t.text.body_sm).text_color(t.colors.text).child("A gateway: list all its models in the model menu"))
                            .child(div().text_size(t.text.caption).text_color(t.colors.text_muted).child("As Claude Code's /model lists a gateway's models. For OmniRoute, OpenRouter and the like.")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(Self::field(t, "API key", &self.ep_key))
                    .child(div().text_size(t.text.caption).text_color(t.colors.text_muted).child(if cfg!(windows) { "Kept in Windows Credential Manager, never in a file. Local servers need none." } else { "Kept in a private file in KodAct's config folder, never in endpoints.json. Local servers need none." })),
            )
            .child(model_section)
            .children(status.map(|(c, i, s)| Self::status_line(t, c, i, s)))
            .children(problem)
            .into_any_element()
    }

    /// The form's actions, pinned under the page so a long model list never
    /// hides them.
    fn form_actions(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let working = matches!(self.status, Status::Working(_));
        div()
            .flex()
            .justify_end()
            .gap(px(8.))
            .child(
                theme::text_button(t, "Cancel")
                    .id("cancel-form")
                    .role(gpui::accesskit::Role::Button)
                    .aria_label("Cancel")
                    .map(|d| crate::ui::button::reachable(d, t))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.form = false;
                        cx.notify();
                    })),
            )
            .when(self.save_anyway && !working, |d| {
                d.child(
                    theme::ghost_button(t, "Save anyway")
                        .id("save-anyway")
                        .role(gpui::accesskit::Role::Button)
                        .aria_label("Save anyway")
                        .map(|d| crate::ui::button::reachable(d, t))
                        .on_click(
                            cx.listener(|this, _, window, cx| {
                                this.check_and_save(true, window, cx)
                            }),
                        ),
                )
            })
            .child(
                super::button::Button::primary(
                    "check-save",
                    if working {
                        "Checking…"
                    } else {
                        "Check and save"
                    },
                )
                .loading(working)
                .on_click(
                    cx.listener(|this, _, window, cx| this.check_and_save(false, window, cx)),
                ),
            )
            .into_any_element()
    }

    /// A status under the form: its icon, then the message, wrapped inside
    /// the form however long it is (a gateway's error can be a paragraph
    /// with a URL in it), at most four lines; the whole of it in the tooltip.
    fn status_line(
        t: &Theme,
        color: gpui::Hsla,
        path: &'static str,
        text: SharedString,
    ) -> AnyElement {
        let tip = text.clone();
        div()
            .id("form-status")
            .w_full()
            .flex()
            .items_start()
            .gap(px(6.))
            .p(t.space.sm)
            .rounded(t.radius.field)
            .bg(color.opacity(0.08))
            .text_size(t.text.caption)
            .text_color(color)
            .line_height(relative(1.4))
            .child(
                div()
                    .flex_none()
                    .pt(px(1.))
                    .child(icon(path, t.size.icon_xs, color)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .line_clamp(6)
                    .child(text),
            )
            .tooltip(move |w, cx| gpui::component::tooltip::Tooltip::new(tip.clone()).build(w, cx))
            .into_any_element()
    }

    /// The model: the one picked, as a card (its name, id and window), then
    /// one field that searches the endpoint's list or takes any id typed,
    /// then the list, grouped by provider: each model's name, id, context
    /// window and whether it thinks. Before the list is loaded, the field
    /// takes the id and offers to load the list.
    fn model_picker(&self, t: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let picked = Self::val(&self.ep_model, cx);
        let query = Self::val(&self.model_search, cx);
        let loaded = !self.models.is_empty();
        let info = |id: &str| self.infos.iter().find(|m| m.id == id);
        let hover = t.colors.hover;
        let window_text = |c: u64| {
            if c >= 1_000_000 {
                format!("{}M", (c as f64 / 1_000_000.).round() as u64)
            } else {
                format!("{}K", (c as f64 / 1000.).round() as u64)
            }
        };
        let chip = |text: String, fg: gpui::Hsla| {
            div()
                .flex_none()
                .px(px(6.))
                .rounded(t.radius.small)
                .bg(fg.opacity(0.1))
                .text_size(t.text.caption)
                .text_color(fg)
                .child(text)
        };
        let loading = matches!(&self.status, Status::Working(s) if s.contains("models"));
        // What a test of this endpoint's models found, and one running.
        let url_key = crate::health::tests_key(&Self::val(&self.ep_url, cx));
        let (tests, running, show_failed) = {
            let s = self.state.read(cx);
            (
                s.model_tests.get(&url_key).cloned().unwrap_or_default(),
                s.tests_running.get(&url_key).copied(),
                s.show_failed_models,
            )
        };
        let verdict = |id: &str| tests.get(id);
        let working = self
            .models
            .iter()
            .filter(|m| verdict(m).is_some_and(|v| v.servable))
            .count();
        let failed_ids: Vec<&String> = self
            .models
            .iter()
            .filter(|m| verdict(m).is_some_and(|v| !v.servable))
            .collect();
        // The heading: "Model", how many the endpoint lists, and reload.
        let heading = div()
            .flex()
            .items_center()
            .gap(t.space.sm)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(t.text.caption)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.colors.text_muted)
                    .child("Model"),
            )
            .when(loaded, |d| {
                d.child(
                    div()
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_subtle)
                        .child(match running {
                            Some((done, total)) => format!("Testing {done} of {total}…"),
                            None if tests.is_empty() => format!("{} models", self.models.len()),
                            None => format!("{working} working / {} models", self.models.len()),
                        }),
                )
            })
            .child(
                super::button::Button::icon(
                    "load-models",
                    "icons/refresh-cw.svg",
                    if loaded {
                        "Load the list again"
                    } else {
                        "Load the endpoint's models"
                    },
                )
                .compact()
                .loading(loading)
                .on_click(cx.listener(|this, _, _, cx| this.load_models(cx))),
            );
        // The model picked: a card, or how to pick one.
        let picked_card = {
            let m = info(&picked);
            let empty = picked.is_empty();
            div()
                .flex()
                .items_center()
                .gap(t.space.sm)
                .min_h(px(44.))
                .px(t.space.md)
                .py(t.space.xs)
                .rounded(t.radius.field)
                .border_1()
                .border_color(if empty {
                    t.colors.border
                } else {
                    t.colors.primary.opacity(0.5)
                })
                .bg(if empty {
                    t.colors.canvas
                } else {
                    t.colors.primary_tint
                })
                .child(icon(
                    if empty {
                        "icons/model.svg"
                    } else {
                        "icons/circle-check.svg"
                    },
                    t.size.icon_sm,
                    if empty {
                        t.colors.text_subtle
                    } else {
                        t.colors.primary
                    },
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(t.text.body_sm)
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if empty {
                                    t.colors.text_muted
                                } else {
                                    t.colors.text_strong
                                })
                                .child(if empty {
                                    "No model picked yet".to_string()
                                } else {
                                    m.and_then(|m| m.name.clone())
                                        .unwrap_or_else(|| picked.clone())
                                }),
                        )
                        .child(
                            div()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(t.text.caption)
                                .text_color(t.colors.text_subtle)
                                .child(if empty {
                                    if loaded {
                                        "Pick one below, or type its id.".to_string()
                                    } else {
                                        "Type its id below, or load the list.".to_string()
                                    }
                                } else {
                                    picked.clone()
                                }),
                        ),
                )
                .children(
                    m.and_then(|m| m.context)
                        .map(|c| chip(window_text(c), t.colors.text_muted)),
                )
                .when(m.is_some_and(|m| m.reasoning), |d| {
                    d.child(chip("Thinks".into(), t.colors.primary))
                })
        };
        // Before the list: the field takes the id itself.
        if !loaded {
            return div()
                .flex()
                .flex_col()
                .gap(t.space.sm)
                .child(heading)
                .child(picked_card)
                .child(Self::boxed(
                    t,
                    Input::new(&self.ep_model)
                        .appearance(false)
                        .text_size(t.text.body_sm)
                        .into_any_element(),
                ))
                .into_any_element();
        }
        // The list, narrowed by the field, grouped by the provider before
        // the `/` ("cc", "kimi"); a typed id the list lacks can still be used.
        let found = crate::endpoints::find_models(&self.models, &query);
        const SHOWN: usize = 200;
        let typed = query.trim().to_string();
        let custom = !typed.is_empty() && !self.models.iter().any(|m| *m == typed);
        let searching = !typed.is_empty();
        // What a test tries: the models the search shows, all of them.
        let to_test: Vec<String> = found.iter().map(|m| m.to_string()).collect();
        let hidden = if show_failed {
            0
        } else {
            found.iter().filter(|m| failed_ids.contains(m)).count()
        };
        let found: Vec<&String> = found
            .into_iter()
            .filter(|m| show_failed || !failed_ids.contains(m) || **m == picked)
            .collect();
        let mut rows = div().flex().flex_col().p(px(4.));
        if custom {
            let id = typed.clone();
            rows = rows.child(
                div()
                    .id("model-custom")
                    .flex()
                    .items_center()
                    .gap(t.space.sm)
                    .h(px(36.))
                    .px(t.space.sm)
                    .rounded(t.radius.button)
                    .cursor_pointer()
                    .map(crate::ui::button::press)
                    .hover(move |st| st.bg(hover))
                    .text_size(t.text.body_sm)
                    .text_color(t.colors.text)
                    .child(icon(
                        "icons/pencil.svg",
                        t.size.icon_sm,
                        t.colors.text_muted,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(format!("Use “{id}” as the model id")),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        Self::set(&this.ep_model, &id, window, cx);
                        cx.notify();
                    })),
            );
        }
        let mut group = None::<String>;
        for (i, m) in found.iter().take(SHOWN).enumerate() {
            let id = m.to_string();
            let provider = id
                .split_once('/')
                .map(|(p, _)| p.to_string())
                .unwrap_or_default();
            // Provider headings while browsing; a search ranks across them.
            if !searching && group.as_deref() != Some(provider.as_str()) {
                rows = rows.child(
                    div()
                        .px(t.space.sm)
                        .pt(if i == 0 { px(4.) } else { t.space.sm })
                        .pb(px(2.))
                        .text_size(t.text.caption)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.colors.text_subtle)
                        .child(if provider.is_empty() {
                            "Models".to_string()
                        } else {
                            provider.clone()
                        }),
                );
                group = Some(provider);
            }
            let mi = info(&id);
            let on = picked == id;
            let name = mi.and_then(|m| m.name.clone());
            let pick = id.clone();
            let tested = verdict(&id);
            let why = tested
                .filter(|v| !v.servable)
                .map(|v| v.detail.clone().unwrap_or_else(|| "No reply".into()));
            let ping = tested.filter(|v| v.servable).map(|v| {
                let (bg, fg) = match crate::health::ping_tone(v.ms) {
                    crate::health::Tone::Fast => (t.extra.ping_fast_bg, t.extra.ping_fast_fg),
                    crate::health::Tone::Fair => (t.extra.ping_fair_bg, t.extra.ping_fair_fg),
                    crate::health::Tone::Slow => (t.extra.ping_slow_bg, t.extra.ping_slow_fg),
                };
                div()
                    .flex_none()
                    .px(px(6.))
                    .rounded(t.radius.small)
                    .bg(bg)
                    .text_size(t.text.caption)
                    .text_color(fg)
                    .child(crate::health::ping_text(v.ms))
            });
            rows = rows.child(
                div()
                    .id(SharedString::from(format!("m-{id}")))
                    .flex()
                    .items_center()
                    .gap(t.space.sm)
                    .min_h(px(36.))
                    .px(t.space.sm)
                    .py(px(3.))
                    .rounded(t.radius.button)
                    .cursor_pointer()
                    .map(crate::ui::button::press)
                    .when(on, |d| d.bg(t.colors.primary_tint))
                    .when(!on, |d| d.hover(move |st| st.bg(hover)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(t.text.body_sm)
                                    .text_color(if on {
                                        t.colors.text_strong
                                    } else {
                                        t.colors.text
                                    })
                                    .when(on, |d| d.font_weight(FontWeight::MEDIUM))
                                    .child(name.clone().unwrap_or_else(|| id.clone())),
                            )
                            .when(name.is_some(), |d| {
                                d.child(
                                    div()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_size(t.text.caption)
                                        .text_color(t.colors.text_subtle)
                                        .child(id.clone()),
                                )
                            })
                            // Failed its test: why, as the server said it.
                            .when_some(why, |d, why| {
                                d.child(
                                    div()
                                        .line_clamp(2)
                                        .text_size(t.text.caption)
                                        .text_color(t.colors.text_muted)
                                        .child(why),
                                )
                            }),
                    )
                    .children(ping)
                    .when(mi.is_some_and(|m| m.reasoning), |d| {
                        d.child(chip("Thinks".into(), t.colors.primary))
                    })
                    .children(
                        mi.and_then(|m| m.context)
                            .map(|c| chip(window_text(c), t.colors.text_muted)),
                    )
                    .child(div().flex_none().w(t.size.icon_sm).when(on, |d| {
                        d.child(icon("icons/check.svg", t.size.icon_sm, t.colors.primary))
                    }))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        Self::set(&this.ep_model, &pick, window, cx);
                        cx.notify();
                    })),
            );
        }
        if hidden > 0 && found.is_empty() {
            rows = rows.child(
                div()
                    .px(t.space.sm)
                    .py(t.space.sm)
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_muted)
                    .child("Every model that matches failed its test."),
            );
        }
        let more = found.len().saturating_sub(SHOWN);
        if more > 0 {
            rows = rows.child(
                div()
                    .px(t.space.sm)
                    .py(t.space.xs)
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_subtle)
                    .child(format!("{more} more: type to narrow")),
            );
        }
        if found.is_empty() && !custom && hidden == 0 {
            rows = rows.child(
                div()
                    .px(t.space.sm)
                    .py(t.space.sm)
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_muted)
                    .child("No model matches."),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(t.space.sm)
            .child(heading)
            .child(picked_card)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .rounded(t.radius.field)
                    .border_1()
                    .border_color(t.colors.border)
                    .bg(t.colors.surface)
                    .overflow_hidden()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(t.space.sm)
                            .h(px(36.))
                            .px(t.space.md)
                            .border_b_1()
                            .border_color(t.colors.border)
                            .bg(t.colors.canvas)
                            .child(icon(
                                "icons/search.svg",
                                t.size.icon_sm,
                                t.colors.text_subtle,
                            ))
                            .child(
                                div().flex_1().min_w_0().child(
                                    Input::new(&self.model_search)
                                        .appearance(false)
                                        .text_size(t.text.body_sm),
                                ),
                            ),
                    )
                    .child(self.test_bar(
                        t,
                        to_test,
                        failed_ids.len(),
                        running.is_some(),
                        show_failed,
                        cx,
                    ))
                    .child(
                        super::hold_scroll(
                            div().id("model-list").max_h(px(264.)),
                            &self.model_scroll,
                        )
                        .child(rows)
                        .cued_with(Ground::flat(t.colors.surface), t, &self.model_scroll),
                    ),
            )
            .into_any_element()
    }

    /// Under the search: test the models it shows, and show or hide the
    /// ones that failed.
    fn test_bar(
        &self,
        t: &Theme,
        ids: Vec<String>,
        failed: usize,
        running: bool,
        show_failed: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let count = ids.len();
        div()
            .flex()
            .items_center()
            .gap(t.space.sm)
            .px(t.space.md)
            .py(t.space.xs)
            .border_b_1()
            .border_color(t.colors.border)
            .child(
                super::button::Button::secondary(
                    "test-models",
                    if count == 1 { "Test 1 model".to_string() } else { format!("Test {count} models") },
                )
                .with_icon("icons/flask-conical.svg")
                .compact()
                .loading(running)
                .disabled(running || count == 0)
                .describe("Send each model the search shows one short request; the ones that fail are hidden")
                .on_click(cx.listener(move |this, _, _, cx| this.test_models(ids.clone(), cx))),
            )
            .child(div().flex_1())
            .when(failed > 0, |d| {
                let label = format!("Show {failed} that failed");
                let st = self.state.clone();
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(t.space.sm)
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_muted)
                        .child(label.clone())
                        .child(super::button::Switch::new("show-failed", show_failed, label).on_toggle(
                            move |_, _, cx| st.update(cx, |s, cx| s.toggle_failed_models(cx)),
                        )),
                )
            })
    }

    /// Test `ids` on the endpoint the form describes, with the key typed.
    fn test_models(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        let url = Self::val(&self.ep_url, cx);
        if let Err(e) = crate::endpoints::validate_url(&url) {
            self.status = Status::Failed(e.into());
            return cx.notify();
        }
        let headers = self
            .editing
            .as_ref()
            .and_then(|n| {
                let s = self.state.read(cx);
                let e = s.endpoints.as_ref()?;
                e.profiles
                    .iter()
                    .find(|p| &p.name == n)
                    .map(|p| (p.headers.clone(), p.chat_path.clone()))
            })
            .unwrap_or_default();
        let base = Profile {
            base_url: url,
            wire: self.wire,
            headers: headers.0,
            chat_path: headers.1,
            name: String::new(),
            model: String::new(),
            display_name: None,
            // The key goes with each try, as typed.
            auth: crate::endpoints::Auth::None,
            capabilities: Default::default(),
        };
        let key = self.key(cx);
        self.state
            .update(cx, |s, cx| s.test_models(base, key, ids, cx));
    }

    /// The engine: which KodAct CLI new chats run, its version, and the way
    /// to replace it with a newer `kodact.exe` without reinstalling the app.
    fn engine_card(
        &self,
        cli: Option<std::path::PathBuf>,
        info: Option<(std::path::PathBuf, Result<String, String>, bool)>,
        t: &Theme,
    ) -> AnyElement {
        let (version, mine) = match &info {
            Some((_, Ok(v), mine)) => (v.clone(), *mine),
            Some((_, Err(e), mine)) => (format!("doesn't answer: {e}"), *mine),
            None => ("…".to_string(), false),
        };
        let where_ = cli
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "KodAct CLI not found: put kodact.exe in the bin folder beside KodAct.exe, or replace it below".into());
        let (replace, reset) = (self.state.clone(), self.state.clone());
        div()
            .flex()
            .flex_col()
            .gap(t.space.sm)
            .p(t.space.md)
            .rounded(t.radius.card)
            .border_1()
            .border_color(t.colors.border)
            .bg(t.colors.surface)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(t.space.sm)
                    .child(
                        div()
                            .text_size(t.text.body_sm)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.colors.text_strong)
                            .child("Engine"),
                    )
                    .child(
                        div()
                            .px(t.space.sm)
                            .rounded(t.radius.pill)
                            .bg(t.colors.hover)
                            .text_size(t.text.caption)
                            .text_color(t.colors.text_muted)
                            .child(if mine { "Yours" } else { "Bundled" }),
                    ),
            )
            .child(
                div()
                    .text_size(t.text.caption)
                    .font_family(t.font_mono.clone())
                    .text_color(t.colors.text)
                    .child(version),
            )
            .child(
                div()
                    .text_size(t.text.caption)
                    .font_family(t.font_mono.clone())
                    .text_color(t.colors.text_muted)
                    .child(where_),
            )
            .child(
                div()
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_muted)
                    .child("A new KodAct CLI release? Pick its kodact.exe: new chats run it at once, no reinstall. Running chats keep theirs until they restart."),
            )
            .child(
                div()
                    .flex()
                    .gap(t.space.sm)
                    .child(
                        super::button::Button::ghost("engine-replace", "Replace engine…")
                            .compact()
                            .on_click(move |_, _, cx| replace.update(cx, |s, cx| s.replace_engine(cx))),
                    )
                    .when(mine, |d| {
                        d.child(
                            super::button::Button::ghost("engine-reset", "Use the bundled engine")
                                .compact()
                                .on_click(move |_, _, cx| reset.update(cx, |s, cx| s.reset_engine(cx))),
                        )
                    }),
            )
            .into_any_element()
    }

    fn about(
        &self,
        engine: Option<(std::path::PathBuf, Result<String, String>, bool)>,
        t: &Theme,
    ) -> AnyElement {
        let cli = crate::backend::find_cli();
        let row = |k: &str, v: String| {
            div()
                .flex()
                .gap(px(12.))
                .child(
                    div()
                        .w(px(130.))
                        .text_size(t.text.caption)
                        .text_color(t.colors.text_muted)
                        .child(k.to_string()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(t.text.caption)
                        .font_family(t.font_mono.clone())
                        .text_color(t.colors.text)
                        .child(v),
                )
        };
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            // The lockup: the wordmark, its version beneath.
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(t.space.sm)
                    .child(super::kodact_mark::wordmark(40., t))
                    .child(
                        div()
                            .text_size(t.text.caption)
                            .text_color(t.colors.text_muted)
                            .child(format!("Version {}", env!("CARGO_PKG_VERSION"))),
                    ),
            )
            // Something wrong: a filled-in GitHub issue, read before it's sent.
            .child(
                div().flex().child(
                    super::button::Button::secondary("about-report", "Report a problem")
                        .with_icon("icons/bug.svg")
                        .on_click(|_, window, cx| {
                            window.dispatch_action(Box::new(super::ReportProblem), cx)
                        }),
                ),
            )
            .child(self.engine_card(cli, engine, t))
            .child(row(
                "Config folder",
                crate::profile::dir()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default(),
            ))
            .child(row(
                "Endpoints",
                crate::endpoints::path()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default(),
            ))
            .into_any_element()
    }
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let (open, tab) = {
            let s = self.state.read(cx);
            (s.settings_open, s.settings_tab)
        };
        if !open {
            return div().into_any_element();
        }
        let hover = t.colors.hover;
        // The title row stays put; only the list of sections under it
        // scrolls, so the title is never left half cut at the top.
        let side = div()
            .w(t.size.settings_nav)
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            // GPUI clips children to a rectangle, not the panel's rounded
            // corners: the pane rounds its own, inside the panel's border.
            .rounded_tl(PANEL_RADIUS - t.size.hairline)
            .rounded_bl(PANEL_RADIUS - t.size.hairline)
            .bg(t.extra.pane)
            .border_r_1()
            .border_color(t.colors.border)
            // The window's title row, as every sheet's: `panel_header` tall,
            // the title 14 semibold.
            .child(
                div().flex_none().px(px(12.)).pt(px(12.)).child(
                    div()
                        .h(t.size.panel_header - px(12.))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .child(super::panel_chrome::title(&t, "Settings")),
                ),
            );
        let mut list = div()
            .id("settings-nav")
            .role(gpui::accesskit::Role::TabList)
            .aria_label("Settings sections")
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(2.))
            .px(px(12.))
            .pb(px(12.));
        for (group, items) in SECTIONS {
            list = list.child(
                div()
                    .px(px(10.))
                    .pt(px(10.))
                    .pb(px(2.))
                    .text_size(t.text.caption)
                    .text_color(t.colors.text_muted)
                    .child(*group),
            );
            for (this_tab, path, label) in items.iter().copied() {
                let on = tab == this_tab;
                let state = self.state.clone();
                list = list.child(
                    div()
                        .id(SharedString::from(format!("tab-{label}")))
                        .role(gpui::accesskit::Role::Tab)
                        .aria_label(label)
                        .aria_selected(on)
                        .map(|d| super::button::reachable(d, &t))
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(8.))
                        .h(t.size.row)
                        .px(px(10.))
                        .rounded(t.radius.button)
                        .cursor_pointer()
                        .map(crate::ui::button::press)
                        .text_size(t.text.body_sm)
                        .text_color(if on {
                            t.colors.text_strong
                        } else {
                            t.colors.text_muted
                        })
                        .when(on, |d| {
                            d.bg(t.extra.selected).font_weight(FontWeight::MEDIUM)
                        })
                        .when(!on, |d| d.hover(move |s| s.bg(hover)))
                        .child(icon(
                            path,
                            t.size.icon_sm,
                            if on {
                                t.colors.primary
                            } else {
                                t.colors.text_muted
                            },
                        ))
                        .child(label)
                        .on_click(move |_, _, cx| {
                            state.update(cx, |s, cx| s.settings_tab(this_tab, cx))
                        }),
                );
            }
        }
        // A short window cuts the list: its foot fades and a thumb shows.
        let side = side.child(list.cued(Ground::flat(t.extra.pane), &t));
        let body =
            match tab {
                SettingsTab::General => self.general(&t, cx),
                SettingsTab::Models if self.form => self.models_form(&t, cx),
                SettingsTab::Models if self.state.read(cx).diagnosis.is_some() => {
                    let d =
                        self.state.read(cx).diagnosis.as_ref().map(|d| {
                            super::diagnostics::render(&t, d, &self.state).into_any_element()
                        });
                    d.unwrap_or_else(|| div().into_any_element())
                }
                SettingsTab::Models => self.models_list(&t, cx),
                SettingsTab::Commands => self.commands.clone().into_any_element(),
                SettingsTab::Agents => self.agents.clone().into_any_element(),
                SettingsTab::Skills => self.skills.clone().into_any_element(),
                SettingsTab::Hooks => self.hooks.clone().into_any_element(),
                SettingsTab::Mcp => self.mcp.clone().into_any_element(),
                SettingsTab::Permissions => self.permissions.clone().into_any_element(),
                SettingsTab::Sandbox => self.sandbox.clone().into_any_element(),
                SettingsTab::Compaction => self.compaction.clone().into_any_element(),
                SettingsTab::Network => {
                    super::planned::render(&t, &super::planned::NETWORK).into_any_element()
                }
                SettingsTab::Environments => self.env.clone().into_any_element(),
                SettingsTab::Memory => self.memory.clone().into_any_element(),
                SettingsTab::Plugins => self.plugins.clone().into_any_element(),
                SettingsTab::Profiles => self.profiles.clone().into_any_element(),
                SettingsTab::Clis => {
                    super::clis_view::render(&t, &self.state, cx).into_any_element()
                }
                SettingsTab::Guide => super::guide::render(&t).into_any_element(),
                SettingsTab::About => {
                    let engine = self.state.read(cx).engine_info.clone();
                    if engine.is_none() {
                        let st = self.state.clone();
                        cx.defer(move |cx| st.update(cx, |s, cx| s.refresh_engine(cx)));
                    }
                    self.about(engine, &t)
                }
            };
        let actions = (tab == SettingsTab::Models && self.form).then(|| self.form_actions(&t, cx));
        let close = div().absolute().top(px(8.)).right(px(8.)).child(
            super::button::Button::icon("settings-close", "icons/x.svg", "Close settings (Esc)")
                .compact()
                .on_click(cx.listener(|this, _, _, cx| this.close(cx))),
        );
        let panel = div()
            .id("settings-panel")
            .role(gpui::accesskit::Role::Dialog)
            .aria_label("Settings")
            .occlude()
            .relative()
            .w(t.size.settings_width)
            .max_w(relative(0.92))
            .h(t.size.settings_height)
            .max_h(relative(0.88))
            .flex()
            .bg(t.colors.surface)
            .border_1()
            .border_color(t.colors.border)
            .rounded(PANEL_RADIUS)
            .shadow(t.elevation_popover())
            .overflow_hidden()
            .on_click(|_, _, cx| cx.stop_propagation())
            // The list scrolls: a fade at its foot says there is more.
            .child(
                div()
                    .relative()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .child(side)
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right(t.size.hairline)
                            .h(t.space.xl)
                            .rounded_bl(PANEL_RADIUS - t.size.hairline)
                            .bg(gpui::linear_gradient(
                                180.,
                                gpui::linear_color_stop(
                                    (if t.is_dark { t.extra.sunk } else { t.extra.pane }).opacity(0.),
                                    0.,
                                ),
                                gpui::linear_color_stop(
                                    if t.is_dark { t.extra.sunk } else { t.extra.pane },
                                    1.,
                                ),
                            )),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .bg(if t.is_dark { t.extra.pane } else { t.colors.canvas })
                    .rounded_tr(PANEL_RADIUS - t.size.hairline)
                    .rounded_br(PANEL_RADIUS - t.size.hairline)
                    .child(
                        div()
                            .id("settings-body")
                            .flex_1()
                            .min_h_0()
                            .pl(px(40.))
                            .pr(px(56.))
                            .pt(px(32.))
                            .pb(px(40.))
                            // A new section arrives: it fades in and rises into place
                            // while the frame and the nav stay where they are.
                            .child(super::motion::rise_in(
                                div().child(body),
                                SharedString::from(format!(
                                    "settings-page-{tab:?}-{}-{}",
                                    self.form,
                                    self.state.read(cx).diagnosis.is_some()
                                )),
                                6.,
                                &t,
                            ))
                            // More below the fold: the foot fades, a thumb shows.
                            .cued(
                                Ground {
                                    color: if t.is_dark { t.extra.pane } else { t.colors.canvas },
                                    radius: PANEL_RADIUS - t.size.hairline,
                                    border: px(0.),
                                },
                                &t,
                            ),
                    )
                    .children(actions.map(|a| {
                        div()
                            .flex_none()
                            .pl(px(40.))
                            .pr(px(56.))
                            .py(t.space.md)
                            .border_t_1()
                            .border_color(t.colors.border)
                            .child(a)
                    })),
            )
            .child(close);
        let scrim = div()
            .id("settings-scrim")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .track_focus(&self.focus)
            // Esc arrives as the workspace's StopReply while Settings has
            // focus, or as a key when one of its text boxes does.
            .on_action(cx.listener(|this, _: &StopReply, window, cx| {
                this.escape(window, cx);
                cx.stop_propagation();
            }))
            .on_key_down(cx.listener(|this, ev: &gpui::KeyDownEvent, window, cx| {
                if ev.keystroke.key == "escape" {
                    this.escape(window, cx);
                    cx.stop_propagation();
                }
            }))
            .on_mouse_down(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, cx| this.close(cx)),
            )
            .child({
                let panel =
                    panel.on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation());
                // The window rises and fades in as it opens; it sinks and
                // fades out as it closes, and the backdrop clears with it.
                super::motion::dialog(panel, "settings", self.closing, &t)
            });
        super::motion::backdrop(scrim, "settings-scrim", t.extra.scrim, self.closing, &t)
    }
}
