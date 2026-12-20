//! The window's root view: title bar, sidebar, the conversation (or the
//! welcome screen), the composer, the command palette and the toast. Every
//! app-level action is handled here.

use gpui::component::TitleBar;
use std::time::Duration;
use gpui::{
    div, prelude::*, px, Animation, AnimationExt, ClipboardItem, Context, Entity, FocusHandle, FontWeight,
    IntoElement, Render, SharedString, Window,
};

use super::chat_view::ChatView;
use super::command_palette::CommandPalette;
use super::composer::Composer;
use super::confirm::ConfirmWindow;
use super::find_bar::FindBar;
use super::onboarding::Onboarding;
use super::projects::ProjectsView;
use super::rules_view::RulesView;
use super::settings::Settings;
use super::side_chat::SideChat;
use super::sidebar::Sidebar;
use super::*;
use crate::state::{AppState, PanelTab, Screen, TitleMenu};
use crate::theme::{self, ActiveTheme};
use crate::ui::scroll_cue::{Cue as _, Ground};

pub struct Workspace {
    /// The opening (`intro.rs`), while it plays: when it began. It is
    /// armed when the workspace is made and starts on the first frame
    /// drawn, so a slow start never eats its beginning.
    intro: Option<std::time::Instant>,
    intro_armed: bool,
    /// Whether the opening played this launch: once it has handed over,
    /// the welcome's dot already sits in place and doesn't drop in again.
    opened: bool,
    /// Whether the palette showed last frame: closed from outside (another
    /// layer opened over it), it still gives the keyboard back.
    palette_was_open: bool,
    /// What had the keyboard, out of view, at the last frame's check: a
    /// box focused as it opens (the palette's) is drawn a frame later, so
    /// the keyboard is taken back only once it is still out of view.
    stray: Option<(gpui::FocusHandle, u64)>,
    /// Frames drawn, so a check knows whether one has passed since the last.
    frames: u64,
    /// The asks already told to the system (`notify.rs`).
    asks: crate::notify::Watch,
    state: Entity<AppState>,
    sidebar: Entity<Sidebar>,
    chat: Entity<ChatView>,
    composer: Entity<Composer>,
    palette: Entity<CommandPalette>,
    /// The remote quick pick, above the status bar's remote indicator.
    remote_picker: Entity<super::remote_menu::RemotePicker>,
    /// The terminal dock on the right; its shells outlive hiding it.
    terminal: Entity<super::terminal_dock::TerminalDock>,
    onboarding: Entity<Onboarding>,
    rules: Entity<RulesView>,
    design_home: Entity<super::design_home::DesignHome>,
    pet: Entity<super::pet::PetView>,
    projects: Entity<ProjectsView>,
    side: Entity<SideChat>,
    settings: Entity<Settings>,
    find: Entity<FindBar>,
    browser: Entity<super::browser_view::BrowserView>,
    confirm: Entity<ConfirmWindow>,
    report: Entity<super::report::ReportWindow>,
    announcer: Entity<super::announcer::Announcer>,
    attachment_editor: Entity<super::attachment_editor::AttachmentEditor>,
    /// SSH's password and passphrase prompts.
    askpass: Entity<super::askpass::AskpassDialog>,
    commit_sheet: Entity<super::commit_sheet::CommitSheet>,
    /// Comments on the file in the side panel (`doc_comments.rs`).
    doc_comments: Entity<super::doc_comments::DocComments>,
    /// Find in the file in the side panel (`doc_find.rs`).
    doc_find: Entity<super::doc_find::DocFind>,
    /// The file view's page field (`page_field.rs`).
    page_field: Entity<super::page_field::PageField>,
    /// The file view's text editor (`text_editor.rs`).
    text_editor: Entity<super::text_editor::TextEditor>,
    /// A Word file's or deck's words as fields (`office_editor.rs`).
    office_editor: Entity<super::office_editor::OfficeEditor>,
    /// A Markdown file as a page to type on (`md_page.rs`).
    md_page: Entity<super::md_page::MdPage>,
    /// The title menu's name field, and the file it was filled for.
    md_rename: Entity<gpui::component::input::InputState>,
    md_rename_for: Option<SharedString>,
    /// Interactive spreadsheet editor bar (`sheet_view.rs`).
    sheet_editor: Entity<super::sheet_view::SheetEditor>,
    /// The consolidated Files explorer tab (`explorer.rs`).
    explorer: Entity<super::explorer::ExplorerView>,
    /// The windows drawn here, kept for the beat each takes to leave.
    presence: Presences,
    /// The file the side panel last showed, for its slide out after it closes.
    last_side_doc: Option<crate::state::FileRef>,
    focus: FocusHandle,
    /// When a bare character was last typed: a permission's one-key answer
    /// right after one is a letter of a word, and does nothing.
    typed_at: Option<std::time::Instant>,
    /// The inbox was open last frame: it takes the keyboard as it opens.
    inbox_was_open: bool,
}

impl Workspace {
    /// Switch to `look` (the command palette's "Theme: …"), keeping light
    /// or dark, and keep it for the next launch.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let state = cx.new(|cx| {
            let mut s = AppState::new();
            s.load(cx);
            s.prepare_doc_tools(cx);
            s.start_routines(cx);
            s
        });
        cx.observe(&state, |_, state, cx| {
            // Each change of place goes on back and forward's list.
            state.update(cx, |s, _| s.track_place());
            cx.notify()
        })
        .detach();
        // The theme and mode you left it in.
        {
            let s = state.read(cx);
            let (look, dark) = (s.look, s.dark);
            set_theme(look, dark, cx);
        }
        let sidebar = cx.new(|cx| Sidebar::new(state.clone(), window, cx));
        let chat = cx.new(|cx| ChatView::new(state.clone(), cx));
        let composer = cx.new(|cx| Composer::new(state.clone(), window, cx));
        let palette = cx.new(|cx| CommandPalette::new(state.clone(), window, cx));
        // The palette draws its field in the title bar, which this view renders.
        cx.observe(&palette, |_, _, cx| cx.notify()).detach();
        let remote_picker =
            cx.new(|cx| super::remote_menu::RemotePicker::new(state.clone(), window, cx));
        let terminal =
            cx.new(|cx| super::terminal_dock::TerminalDock::new(state.clone(), window, cx));
        let onboarding = cx.new(|cx| Onboarding::new(state.clone(), window, cx));
        let rules = cx.new(|cx| RulesView::new(state.clone(), window, cx));
        let design_home =
            cx.new(|cx| super::design_home::DesignHome::new(state.clone(), window, cx));
        let pet = cx.new(|cx| super::pet::PetView::new(state.clone(), cx));
        let projects = cx.new(|cx| ProjectsView::new(state.clone(), composer.clone(), window, cx));
        let side = cx.new(|cx| SideChat::new(state.clone(), window, cx));
        let settings = cx.new(|cx| Settings::new(state.clone(), window, cx));
        let find = cx.new(|cx| FindBar::new(state.clone(), window, cx));
        let browser = cx.new(|cx| super::browser_view::BrowserView::new(state.clone(), window, cx));
        let confirm = cx.new(|cx| ConfirmWindow::new(state.clone(), window, cx));
        let report = cx.new(|cx| super::report::ReportWindow::new(state.clone(), window, cx));
        let announcer = cx.new(|cx| super::announcer::Announcer::new(state.clone(), cx));
        let attachment_editor =
            cx.new(|cx| super::attachment_editor::AttachmentEditor::new(state.clone(), window, cx));
        let askpass = cx.new(|cx| super::askpass::AskpassDialog::new(state.clone(), window, cx));
        let commit_sheet =
            cx.new(|cx| super::commit_sheet::CommitSheet::new(state.clone(), window, cx));
        let doc_comments =
            cx.new(|cx| super::doc_comments::DocComments::new(state.clone(), window, cx));
        let doc_find = cx.new(|cx| super::doc_find::DocFind::new(state.clone(), window, cx));
        let page_field = cx.new(|cx| super::page_field::PageField::new(state.clone(), window, cx));
        let text_editor =
            cx.new(|cx| super::text_editor::TextEditor::new(state.clone(), window, cx));
        let office_editor =
            cx.new(|cx| super::office_editor::OfficeEditor::new(state.clone(), window, cx));
        let md_page = cx.new(|cx| super::md_page::MdPage::new(state.clone(), window, cx));
        let md_rename =
            cx.new(|cx| gpui::component::input::InputState::new(window, cx).placeholder("Name"));
        {
            let st = state.clone();
            cx.subscribe(&md_rename, move |_, input, ev: &gpui::component::input::InputEvent, cx| {
                if matches!(ev, gpui::component::input::InputEvent::PressEnter { .. }) {
                    let name = input.read(cx).value().to_string();
                    st.update(cx, |s, cx| s.rename_doc(name, cx));
                }
            })
            .detach();
        }
        let sheet_editor =
            cx.new(|cx| super::sheet_view::SheetEditor::new(state.clone(), window, cx));
        let explorer = cx.new(|cx| super::explorer::ExplorerView::new(state.clone(), window, cx));
        let first_run = state.read(cx).onboarding;
        let mut ws = Self {
            state,
            sidebar,
            chat,
            composer,
            palette,
            remote_picker,
            terminal,
            onboarding,
            rules,
            design_home,
            pet,
            projects,
            side,
            settings,
            find,
            browser,
            confirm,
            report,
            announcer,
            attachment_editor,
            askpass,
            commit_sheet,
            doc_comments,
            doc_find,
            page_field,
            text_editor,
            office_editor,
            md_page,
            md_rename,
            md_rename_for: None,
            sheet_editor,
            explorer,
            presence: Presences::default(),
            last_side_doc: None,
            focus: cx.focus_handle(),
            typed_at: None,
            inbox_was_open: false,
            // Not over the first run's own welcome, which has its landing.
            intro: None,
            intro_armed: !first_run && super::intro::enabled(),
            opened: false,
            palette_was_open: false,
            stray: None,
            frames: 0,
            asks: Default::default(),
        };
        ws.watch_outside(window, cx);
        if first_run {
            ws.onboarding.update(cx, |o, cx| o.open(window, cx));
        } else {
            ws.composer.update(cx, |c, cx| c.focus(window, cx));
        }
        // The dock was left open: it comes back with a shell in it, and the
        // keyboard stays with the composer.
        if !first_run && ws.state.read(cx).terminal_open {
            ws.terminal.update(cx, |d, cx| d.open(None, window, cx));
            ws.composer.update(cx, |c, cx| c.focus(window, cx));
        }
        ws
    }

    /// Outside the window: a system notification when a chat needs you and
    /// KodAct isn't in front (`notify.rs`), and the tray (`tray.rs`).
    fn watch_outside(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.clone();
        // Each ask told once, only while you are elsewhere; taken back once
        // it is answered. The tray's tooltip counts the chats waiting.
        cx.observe_in(&state, window, |w, state, window, cx| {
            let s = state.read(cx);
            let (asks, on) = (s.waiting_asks(), s.notify_needs_you);
            let chats: std::collections::HashSet<usize> = asks.iter().map(|a| a.chat).collect();
            crate::tray::set_tip(crate::notify::tray_tip(chats.len()));
            let change = w.asks.look(&asks);
            for k in change.gone {
                cx.dismiss_system_notification(&crate::notify::tag(k));
            }
            let away = !window.is_window_active() || crate::tray::hidden();
            if on && away && !change.new.is_empty() {
                for a in &change.new {
                    cx.show_system_notification(crate::notify::notification(a));
                }
                if !crate::tray::hidden() {
                    window.request_attention();
                }
            }
        })
        .detach();
        // A new KodAct, looked for now and then (`update.rs`); one that is
        // ready when you quit installs then, whichever way you quit.
        state.update(cx, |s, cx| s.watch_updates(cx));
        state.update(cx, |s, cx| s.look_for_crash(cx));
        cx.on_app_quit(|w: &mut Self, cx| {
            w.state.update(cx, |s, _| s.install_on_quit());
            async {}
        })
        .detach();
        // A notification clicked: KodAct in front, on the chat that asked.
        let handle = window.window_handle();
        let st = state.clone();
        cx.on_system_notification_response(move |r, cx| {
            let key = crate::notify::parse_tag(&r.tag);
            let st = st.clone();
            // A button: answer in place, KodAct stays where it is. Only the
            // very ask the notification was for, and only while it waits:
            // a stale toast never answers a newer ask.
            let answer = r.action_id.as_deref().and_then(crate::notify::parse_action);
            if let (Some(k), Some(answer)) = (key, answer) {
                let answered = st.update(cx, |s, cx| {
                    let waiting = s.waiting_asks();
                    let Some(at) = waiting.iter().position(|a| crate::notify::key(a) == k) else {
                        return false;
                    };
                    s.answer_ask(waiting[at].clone(), at, answer, cx);
                    true
                });
                if answered {
                    return;
                }
            }
            // The body, or an ask already gone: bring KodAct forward on it.
            let _ = handle.update(cx, move |_, window, cx| {
                crate::tray::show(window);
                window.activate_window();
                if let Some((chat, _, _)) = key {
                    st.update(cx, |s, cx| s.open_chat(chat, cx));
                }
            });
        });
        let Some(events) = crate::tray::start() else {
            return;
        };
        cx.spawn_in(window, async move |_, cx| {
            while let Ok(e) = events.recv().await {
                let _ = cx.update(|window, cx| match e {
                    crate::tray::Event::Show => {
                        crate::tray::show(window);
                        window.activate_window();
                    }
                    crate::tray::Event::Quit => {
                        crate::tray::remove();
                        cx.quit();
                    }
                });
            }
        })
        .detach();
        // Closing hides the window in the tray, chats still working; the
        // first time, a notification says where it went.
        let told = std::cell::Cell::new(false);
        window.on_window_should_close(cx, move |window, cx| {
            if !state.read(cx).close_to_tray || !crate::tray::hide(window) {
                crate::tray::remove();
                return true;
            }
            if !told.replace(true) {
                cx.show_system_notification(gpui::SystemNotification {
                    tag: "kodact-tray".into(),
                    title: "KodAct is still running".into(),
                    body: "Your chats keep working. Click KodAct in the tray to come back, or quit from its menu.".into(),
                    actions: vec![],
                });
            }
            false
        });
    }

    fn focus_composer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.composer.update(cx, |c, cx| c.focus(window, cx));
    }

    /// The keyboard may sit on something this frame doesn't draw (the
    /// composer, on Documents or Projects; a menu that closed). Keys and
    /// clicks then find no one to act on them, so the sidebar and every
    /// shortcut go dead: hand the keyboard to the window itself instead.
    /// The window is the whole tree, so anything drawn is inside it.
    ///
    /// After a frame, something focused that frame may not be drawn until
    /// the next (the palette's box as it opens), so it gets one frame
    /// before the keyboard is taken back. A press takes it back at once.
    fn keep_keys_in_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.take_stray_keys(false, window, cx);
    }

    fn take_stray_keys(&mut self, at_once: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.focus.contains_focused(window, cx) {
            self.stray = None;
            return;
        }
        let now = window.focused(cx);
        if !at_once {
            if let Some(h) = now {
                // Seen out of view in this same frame: wait for one drawn
                // after it, which is asked for here.
                let seen = self.stray.as_ref().filter(|(s, _)| *s == h).map(|(_, f)| *f);
                if waits_a_frame(seen, self.frames) {
                    if seen.is_none() {
                        self.stray = Some((h, self.frames));
                    }
                    cx.on_next_frame(window, |this, window, cx| this.keep_keys_in_view(window, cx));
                    cx.notify();
                    return;
                }
            }
        }
        self.stray = None;
        window.focus(&self.focus, cx);
    }

    /// The composer is on screen and nothing sits over it: a chat (or the
    /// welcome screen), with no settings, palette, chat menu or first-run
    /// sheet open.
    fn composer_takes_keys(&self, cx: &App) -> bool {
        let s = self.state.read(cx);
        s.screen == Screen::Chat
            && !s.onboarding
            && !s.settings_open
            && !s.palette_open
            && s.chat_menu.is_none()
    }

    /// Ctrl+`: show the dock (starting a shell when it has none) and give
    /// it the keyboard, or hide it and hand the keyboard back.
    /// A key came within 700ms of another typed one: a word is being typed.
    fn typing(&self) -> bool {
        self.typed_at.is_some_and(|t| {
            t.elapsed()
                < std::time::Duration::from_millis(
                    crate::theme::MotionTokens::default().double_click_ms,
                )
        })
    }

    fn toggle_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.state.read(cx).terminal_open;
        self.state.update(cx, |s, cx| {
            s.terminal_open = !open;
            s.save_window();
            cx.notify();
        });
        if open {
            self.focus_composer(window, cx);
        } else {
            self.terminal.update(cx, |d, cx| {
                if d.has_tabs() {
                    d.focus(window, cx);
                } else {
                    d.open(None, window, cx);
                }
            });
        }
    }

    /// Ctrl+Shift+`: a new terminal tab, showing the dock.
    fn new_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |s, cx| {
            s.terminal_open = true;
            s.save_window();
            cx.notify();
        });
        self.terminal.update(cx, |d, cx| d.open(None, window, cx));
    }

    /// The width the dock asks for: its share of the window, held between
    /// its narrowest and three fifths.
    fn dock_want(&self, window: &Window, cx: &Context<Self>) -> f32 {
        let t = cx.theme();
        let vw = f32::from(window.viewport_size().width);
        (vw * self.state.read(cx).terminal_share)
            .min(vw * 0.6)
            .max(f32::from(t.size.terminal_min))
    }

    /// The dock beside the session, `width` wide, with a grip on its left edge.
    fn dock(&self, width: f32, leaving: bool, cx: &mut Context<Self>) -> gpui::AnyElement {
        let t = cx.theme().clone();
        let grip = self.state.clone();
        let line = t.colors.primary;
        let pane = div()
            .relative()
            .size_full()
            .flex()
            .border_l_1()
            .border_color(t.colors.border)
            .child(self.terminal.clone())
            .child(
                div()
                    .id("terminal-grip")
                    .absolute()
                    .left(px(-3.))
                    .top_0()
                    .bottom_0()
                    .w(px(6.))
                    .cursor(gpui::CursorStyle::ResizeLeftRight)
                    .hover(move |st| st.bg(line.opacity(0.35)))
                    .on_mouse_down(gpui::MouseButton::Left, move |_, _, cx| {
                        grip.update(cx, |s, cx| {
                            s.terminal_resizing = true;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }),
            )
            .into_any_element();
        match leaving {
            true => super::motion::slide_out(pane, width, "terminal-dock", &t),
            false => super::motion::slide_in(pane, width, false, &t),
        }
    }

    /// The open chat's name, centred in the title bar (Signal); a click
    /// opens its menu under it.
    fn chat_header(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let t = cx.theme().clone();
        let s = self.state.read(cx);
        let c = (s.screen == Screen::Chat)
            .then(|| s.current.and_then(|id| s.chats.iter().find(|c| c.id == id)))
            .flatten()
            .filter(|c| !c.messages.is_empty())?;
        let (id, hover) = (c.id, t.colors.hover);
        let menu_open = s.chat_menu == Some(id);
        let state = self.state.clone();
        let title = div()
            .id("chat-title")
            .map(|d| super::button::reachable(d, &t))
            .role(gpui::accesskit::Role::Button)
            .aria_label(SharedString::from(format!("Chat: {}", c.title)))
            // Occludes the title bar's drag area (on Windows a click there
            // would start a window move).
            .occlude()
            .flex()
            .items_center()
            .gap(t.space.xs)
            .min_w_0()
            .h(t.size.control)
            .max_w(t.size.column * 0.45)
            .pl(t.space.sm)
            .pr(t.space.xs)
            .rounded(t.radius.button)
            .cursor_pointer()
            .text_size(t.text.body)
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.colors.text_strong)
            .hover(move |st| st.bg(hover))
            .when(menu_open, |d| d.bg(hover))
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(c.title.clone()),
            )
            .child(super::button::selector_mark(t.size.icon_sm,
                t.colors.text_muted,
            ))
            .on_click(move |ev, _, cx| {
                cx.stop_propagation();
                // Under the title, its left edge.
                let at = gpui::point(
                    ev.position().x - t.space.lg,
                    ev.position().y + t.size.control / 2. + t.space.xs,
                );
                state.update(cx, |s, cx| s.chat_menu_from(id, at, cx));
            });
        Some(title.into_any_element())
    }

    /// The window while the first run's name and avatar steps show: the
    /// bare bar and the steps, with only Quit listening. The app's actions
    /// have no handler here, so their shortcuts do nothing until you're in.
    fn first_run_root(&self, window: &Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let t = cx.theme().clone();
        let bar = self.title_bar(BarFrames::default(), window, cx);
        theme::app_root(&t)
            .id("workspace")
            .key_context("Workspace")
            .track_focus(&self.focus)
            .relative()
            .flex()
            .flex_col()
            .on_action(cx.listener(|_, _: &Quit, _, cx| cx.quit()))
            .child(bar)
            .child(self.onboarding.clone())
            .child(self.announcer.clone())
            .into_any_element()
    }

    fn session_fits_width(
        viewport_w: f32,
        side_w: f32,
        terminal_open: bool,
        compact: bool,
        t: &Theme,
    ) -> bool {
        let beside = viewport_w - side_w;
        let dock = if terminal_open {
            f32::from(t.size.terminal_min)
        } else {
            0.
        };
        !compact && beside - f32::from(t.size.session_panel) - dock >= f32::from(t.size.chat_min)
    }

    fn open_session_tab(&self, window: &Window, cx: &mut Context<Self>) {
        let t = cx.theme().clone();
        let viewport_w = f32::from(window.viewport_size().width);
        let compact = is_compact(window, &t);
        self.state.update(cx, |s, cx| {
            let (_, side_w) = sidebar_room(s, compact, &t);
            if Self::session_fits_width(viewport_w, side_w, s.terminal_open, compact, &t) {
                s.show_panel(PanelTab::Session, cx);
            } else if s.terminal_open
                && Self::session_fits_width(viewport_w, side_w, false, compact, &t)
            {
                s.terminal_open = false;
                s.save_window();
                s.show_panel(PanelTab::Session, cx);
                s.show_toast("Closed terminal to make room for the side panel.", cx);
            } else {
                s.show_toast("Widen the window to show the Session panel.", cx);
            }
        });
    }

    fn title_bar(
        &self,
        frames: BarFrames,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let t = cx.theme().clone();
        // The first run's steps own the window: the bar keeps only the
        // window's own buttons, on the page's ground with no line under it,
        // so the step looks the same windowed, maximized and full screen.
        if bar_kind(self.state.read(cx).onboarding) == BarKind::Bare {
            return TitleBar::new()
                .h(t.size.titlebar)
                .bg(t.extra.stage)
                .border_color(t.extra.stage)
                .into_any_element();
        }
        // Deferred so it paints above the page under the title bar.
        let switcher = frames.switcher.map(|leaving| {
            gpui::deferred(super::motion::unfold(
                div().child(project_switcher(
                    &self.state,
                    window,
                    cx,
                    t.size.control + t.space.xs,
                )),
                "project-switcher",
                false,
                leaving,
                &t,
            ))
            .with_priority(1)
        });
        let s = self.state.read(cx);
        let compact = is_compact(window, &t);
        let (sidebar_open, side_w) = sidebar_room(s, compact, &t);
        let session_fits = Self::session_fits_width(
            f32::from(window.viewport_size().width),
            side_w,
            s.terminal_open,
            compact,
            &t,
        );
        let hover = t.colors.hover;
        let ink = t.colors.text_strong;
        let side = s
            .doc
            .is_none()
            .then_some(s.panel)
            .flatten()
            .filter(|p| *p != PanelTab::Session || (s.current.is_some() && session_fits));
        let menu = s.title_menu.map(|(m, _)| m);
        let share_on = menu == Some(TitleMenu::Share);
        let panel_on = s.doc.is_some() || side.is_some();
        // A pane's button shows it is open: raised, in full ink.
        let toggle = |id: &'static str, path: &'static str, tip: &'static str, on: bool| {
            div()
                .id(id)
                .role(gpui::accesskit::Role::Button)
                .aria_label(tip)
                .map(|d| super::button::reachable(d, &t))
                .aria_expanded(on)
                .occlude()
                // No tooltip over its own open menu or pane.
                .when(!on, |d| {
                    d.tooltip(move |window, cx| {
                        gpui::component::tooltip::Tooltip::new(tip).build(window, cx)
                    })
                })
                .size(t.size.control)
                .flex()
                .items_center()
                .justify_center()
                .rounded(t.radius.button)
                .cursor_pointer()
                // Open, it is raised like a selected row: neutral, so the
                // burgundy stays for the brand and the main action.
                .when(on, |d| crate::theme::selected(&t, d))
                .when(!on, |d| d.hover(move |st| st.bg(hover)))
                .on_hover(super::anim_icon::track(id))
                // Its animated icon plays while hovered. (The bar toggles
                // draw their own, in step with their bars: `bar_toggle`.)
                .child({
                    use super::anim_icon::{anim_icon, for_icon, hovered, Play};
                    let color = if on { ink } else { t.colors.text_muted };
                    match for_icon(path) {
                        Some(a) => anim_icon(
                            a,
                            id,
                            t.size.icon,
                            color,
                            Play::Hold { on: hovered(id) },
                        ),
                        None => icon(path, t.size.icon, color).into_any_element(),
                    }
                })
        };
        let chat = (s.screen == Screen::Chat)
            .then(|| s.current.and_then(|id| s.chats.iter().find(|c| c.id == id)))
            .flatten()
            .filter(|c| !c.messages.is_empty());
        let chat_open = chat.is_some();
        // Everything you can do, a field to type in (Signal): the one way to
        // the command palette from the bar, its key shown.
        // The field gives way first: with the bar tight it keeps its icon
        // and key and drops its words, before the title is cut.
        let tight = compact
            || f32::from(window.viewport_size().width)
                < f32::from(t.size.title_commands) + side_w.max(40.) + 520.;
        let commands = div()
            .id("title-commands")
            .map(|d| super::button::reachable(d, &t))
            .role(gpui::accesskit::Role::Button)
            .aria_label("Search commands, chats and models")
            .occlude()
            .flex()
            .flex_none()
            .items_center()
            .gap(t.space.sm)
            .h(t.size.control)
            .when(!tight, |d| d.w(t.size.title_commands))
            .pl(t.space.sm)
            .pr(t.space.xs)
            .rounded(t.radius.button)
            .bg(t.colors.surface)
            .border_1()
            .border_color(t.colors.border)
            .shadow(vec![t.top_light()])
            .cursor_pointer()
            .text_size(t.text.body_sm)
            .text_color(t.colors.text_subtle)
            .hover(move |st| st.border_color(t.extra.border_strong))
            .child(icon("icons/search.svg", t.size.icon_sm, t.colors.text_subtle))
            .when(!tight, |d| {
                d.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child("Commands, chats, models"),
                )
            })
            .on_click(|_, window, cx| window.dispatch_action(Box::new(ToggleCommandPalette), cx));
        // The bar is three equal regions while there is room (so the title
        // sits in the window's middle); the controls' groups never give up
        // their own width, and the title's region takes what is left,
        // truncating the name rather than running under a control.
        let centred = self.chat_header(cx);
        let s = self.state.read(cx);
        TitleBar::new().h(t.size.titlebar).bg(t.extra.chrome).child(
            div()
                .relative()
                .flex()
                .items_center()
                .gap(t.space.xs)
                .w_full()
                .max_w(window.viewport_size().width)
                .min_w_0()
                .h_full()
                .pr(t.space.sm)
                .child(
                    // The sidebar's toggle, mirroring the side panel's at the
                    // other end, then the brand and the project, as the mock's
                    // title bar sets them: the mark, the name, then the folder
                    // you are in. Back and forward have no button here:
                    // Alt+Left/Right still work, and each is in the palette.
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .gap(t.space.xs)
                        .child(
                            super::bar_toggle::button(
                                "toggle-sidebar",
                                super::bar_toggle::Edge::Left,
                                format!("Sidebar ({})", shortcut("B")).into(),
                                sidebar_open,
                                super::motion::BarMove::Ease,
                                &t,
                            )
                            .on_click(cx.listener(|_, _, window, cx| {
                                window.dispatch_action(Box::new(ToggleSidebar), cx)
                            })),
                        )
                        .child(
                            div()
                                .flex_none()
                                .flex()
                                .items_center()
                                .gap(t.space.tight)
                                .mr(t.space.tight)
                                .child(super::kodact_mark::mark(f32::from(t.size.icon)))
                                .child(super::kodact_mark::name(f32::from(t.text.body), &t)),
                        )
                        // A plain chat has no folder to show.
                        .when(s.in_folder(), |d| {
                            d.child(
                                div()
                                    .relative()
                                    .when(s.switcher_open, |d| {
                                        d.on_mouse_down_out(cx.listener(|this, _, _, cx| {
                                            if this.state.read(cx).switcher_open {
                                                this.state.update(cx, |s, cx| {
                                                    s.switcher_open = false;
                                                    cx.notify();
                                                });
                                            }
                                        }))
                                    })
                                    .child(
                                        div()
                                            .id("project")
                                            .map(|d| super::button::reachable(d, &t))
                                            .role(gpui::accesskit::Role::ComboBox)
                                            .aria_label(SharedString::from(format!("Project: {}", s.project)))
                                            .aria_expanded(s.switcher_open)
                                            .occlude()
                                            .flex()
                                            .items_center()
                                            .gap(t.space.tight)
                                            .px(t.space.sm)
                                            .h(t.size.control)
                                            .rounded(t.radius.button)
                                            .cursor_pointer()
                                            .text_color(t.colors.text_muted)
                                            .hover(move |st| st.bg(hover))
                                            .when(s.switcher_open, |d| d.bg(hover))
                                            .child(icon(
                                                "icons/folder.svg",
                                                t.size.icon_sm,
                                                t.colors.text_muted,
                                            ))
                                            .child(
                                                div()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(t.colors.text_strong)
                                                    .child(s.project.clone()),
                                            )
                                            .child(super::button::selector_mark(t.size.icon_xs, t.colors.text_subtle))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.state.update(cx, |s, cx| {
                                                    if !s.switcher_open {
                                                        s.open_overlay(
                                                            crate::overlay::Overlay::Switcher,
                                                        );
                                                    }
                                                    s.switcher_open = !s.switcher_open;
                                                    cx.notify();
                                                })
                                            })),
                                    )
                                    .children(switcher),
                            )
                        }),
                )
                .children(centred.filter(|_| !compact).map(|title| {
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .justify_center()
                        .px(t.space.xs)
                        .child(title)
                }))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(t.space.xs)
                .children(super::approvals::render(
                    &t,
                    &self.state,
                    window,
                    frames.approvals,
                    cx,
                ))
                .child(commands)
                // Share, then the one side-panel toggle: the Lens's own tabs
                // choose what it shows (Session, Plan, Agents, Files, Browser).
                .when(chat_open, |d| {
                    d.child(
                        toggle("share-chat", "icons/share.svg", "Share", share_on).on_click(
                            cx.listener(|this, ev: &gpui::ClickEvent, _, cx| {
                                let at = super::click_down(ev);
                                this.state.update(cx, |s, cx| {
                                    s.toggle_title_menu(TitleMenu::Share, at, cx)
                                })
                            }),
                        ),
                    )
                })
                // Its icon moves in step with the panel (`bar_toggle`).
                .child(
                    super::bar_toggle::button(
                        "toggle-side-panel",
                        super::bar_toggle::Edge::Right,
                        format!("Side panel ({})", shortcut("Shift E")).into(),
                        panel_on,
                        if panel_on { frames.panel_moves.0 } else { frames.panel_moves.1 },
                        &t,
                    )
                    .on_click(cx.listener(|_, _, window, cx| {
                        window.dispatch_action(Box::new(TogglePanel), cx)
                    })),
                ),
                ),
        )
        .into_any_element()
    }

    /// A new chat: the greeting in the display serif beside KodAct's mark, a
    /// quiet line under it, the composer and the starters, on a plain
    /// ground.
    fn welcome(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        // Their first pages as they print, for the tiles.
        let unthumbed: Vec<crate::state::FileRef> = {
            let s = self.state.read(cx);
            crate::ui::documents::all(s)
                .into_iter()
                .take(3)
                .map(|d| d.file)
                .filter(|f| {
                    f.bytes
                        .as_ref()
                        .is_some_and(|b| !s.card_thumbs.contains_key(&crate::office_render::key(b)))
                })
                .collect()
        };
        if !unthumbed.is_empty() {
            let st = self.state.clone();
            cx.defer(move |cx| st.update(cx, |s, cx| s.want_thumbs(unthumbed, cx)));
        }
        let s = self.state.read(cx);
        let name = s.user_name.clone().unwrap_or_default();
        let name = name.trim();
        let (lead, name) =
            crate::greeting::parts(name, crate::greeting::hour_now(), s.greeting_seed);
        let welcome = match self.intro {
            Some(since) => super::intro::Welcome::Opening(since),
            None if self.opened => super::intro::Welcome::Handed,
            None => super::intro::Welcome::Own,
        };
        // Three cards a row; two when a panel narrows the column, so each
        // stays readable.
        let per_row = if self.composer.read(cx).narrow { 2 } else { 3 };
        let recent: Vec<_> = crate::ui::documents::all(s)
            .into_iter()
            .take(per_row)
            .collect();
        let recent_section = (!recent.is_empty()).then(|| {
            let scale = window.scale_factor();
            // Each as it opens: its first page as it prints, the picture,
            // or the text's first lines (`file_card::tile`).
            let cards: Vec<gpui::AnyElement> = recent
                .into_iter()
                .enumerate()
                .map(|(i, crate::ui::documents::Doc { file: f, chat, .. })| {
                    let thumb = f
                        .bytes
                        .as_ref()
                        .and_then(|b| s.card_thumbs.get(&crate::office_render::key(b)).cloned())
                        .flatten();
                    let when = s
                        .chats
                        .iter()
                        .find(|c| c.id == chat)
                        .map(|c| super::file_card::when_label(c.updated))
                        .unwrap_or_default();
                    super::file_card::artifact(
                        super::file_card::Tile {
                            file: f,
                            key: format!("welcome-{i}"),
                            thumb,
                        },
                        when,
                        self.state.clone(),
                        scale,
                        &t,
                    )
                })
                .collect();

            let view_all = self.state.clone();
            let text_hover = t.colors.text;
            div()
                .w_full()
                .max_w(t.size.composer_width)
                .pt(t.space.xs)
                .flex()
                .flex_col()
                .gap(t.space.sm)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(t.text.caption)
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.colors.text_muted)
                                .child("Recent artifacts"),
                        )
                        .child(
                            div()
                                .id("welcome-view-artifacts")
                                .map(|d| super::button::reachable(d, &t))
                                .text_size(t.text.caption)
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.colors.text_muted)
                                .cursor_pointer()
                                .hover(move |st| st.text_color(text_hover).underline())
                                .child("View all")
                                .on_click(move |_, _, cx| {
                                    view_all.update(cx, |s, cx| {
                                        s.screen = Screen::Documents;
                                        cx.notify();
                                    });
                                }),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_stretch()
                        .gap(t.space.sm)
                        .children(cards),
                )
        });

        div().flex_1().min_h_0().relative().flex().flex_col().child(
            // `my_auto()` centers when tall and scrolls smoothly without clipping when short.
            div()
                .id("welcome")
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .my_auto()
                        .w_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .px(t.space.xl)
                        .py(t.space.xxl)
                        .child(
                            div()
                                .w_full()
                                .max_w(t.size.composer_width + t.space.lg)
                                .relative()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(t.space.lg + px(4.))
                                // The page rises in piece by piece as it opens.
                                .child(super::motion::row_in_full(
                                    div()
                                        .w_full()
                                        .max_w(t.size.composer_width)
                                        .flex()
                                        .flex_col()
                                        .items_center()
                                        .gap(t.space.xs + px(2.))
                                        .child(welcome_hero(
                                            &lead,
                                            &name,
                                            // Smaller only when a panel or document
                                            // really narrows the column: a panel kept
                                            // aside in a compact window doesn't.
                                            per_row == 2,
                                            welcome,
                                            &t,
                                        )),
                                    "welcome-greeting",
                                    0,
                                    &t,
                                ))
                                .child(self.composer.clone())
                                .child(super::starters::render(&t, &self.state, &self.composer, cx))
                                .children(recent_section),
                        ),
                )
                .cued(Ground::flat(t.extra.stage), &t),
        )
    }

    /// The chat an action from the palette or a key acts on: the one showing.
    fn current_chat(&self, cx: &Context<Self>) -> Option<usize> {
        let s = self.state.read(cx);
        s.chat().map(|c| c.id).filter(|_| s.screen == Screen::Chat)
    }

    /// The title bar's project switcher: every project, then All projects
    /// and Open folder….
    fn toast(
        &self,
        frame: Frame<SharedString>,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let t = cx.theme().clone();
        let (text, leaving) = frame?;
        let id = format!("toast-{}", text);
        let file = self.state.read(cx).toast_file.clone();
        let body = match file {
            // A saved file: a card to open it, or find it.
            Some(path) => super::download_toast::card(&t, &self.state, &path).into_any_element(),
            None => theme::popover(&t)
                .px(t.space.lg)
                .py(t.space.sm)
                .flex()
                .items_center()
                .gap(t.space.sm)
                .child(icon("icons/info.svg", t.size.icon_sm, t.colors.text_muted))
                .child(text)
                .into_any_element(),
        };
        Some(
            div()
                .absolute()
                .bottom(t.size.composer_clearance)
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(super::motion::notice(div().child(body), &id, leaving, &t)),
        )
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Selectable paragraphs take their reading order afresh each frame,
        // here at the root: the side panel's page (laid out in this render)
        // and the chat's (laid out after it) both take part.
        super::select::begin_frame();
        let t = cx.theme().clone();
        // Whatever took the keyboard last (the composer on a screen that
        // was left, a menu or popover that closed) may no longer be drawn.
        // Keys and clicks then found no one to act on them, so once this
        // frame is drawn, check that the keyboard is still somewhere on it.
        self.frames += 1;
        cx.on_next_frame(window, |this, window, cx| this.keep_keys_in_view(window, cx));
        // The first run's steps own the window: none of the app's layers or
        // shortcuts (the palette, Settings, the shortcuts sheet, the project
        // map…) can open over them and take the name field's keyboard.
        if bar_kind(self.state.read(cx).onboarding) == BarKind::Bare {
            return self.first_run_root(window, cx);
        }
        // A zoom just changed the pages' scale: once laid out, the reader's
        // place goes back to the top of the view.
        if self.state.read(cx).doc_zoom_anchor.is_some() {
            let st = self.state.clone();
            cx.on_next_frame(window, move |_, _, cx| st.update(cx, |s, cx| s.keep_doc_place(cx)));
        }
        // Pages in view, zoomed past their first drawing, drawn sharper.
        if self.state.read(cx).doc.is_some() {
            let st = self.state.clone();
            cx.on_next_frame(window, move |_, window, cx| {
                let scale = window.scale_factor();
                st.update(cx, |s, cx| s.sharpen_doc(scale, cx))
            });
        }
        if std::mem::take(&mut self.intro_armed) {
            self.intro = Some(std::time::Instant::now());
            self.opened = true;
            let total = super::intro::total_ms(&t);
            // Gone when it ends: the curtain must not keep the mouse.
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(total))
                    .await;
                let _ = this.update(cx, |w, cx| {
                    w.intro = None;
                    cx.notify();
                });
            })
            .detach();
        }
        // Each window that just closed leaves over a beat of its own.
        let (palette_now, shortcuts_now, command_modal_now, map_now, title_now, chat_now, toast_now) = {
            let s = self.state.read(cx);
            (
                s.palette_open.then_some(()),
                s.shortcuts_open.then_some(()),
                s.command_modal.clone(),
                s.map_open.then_some(()),
                s.title_menu,
                s.chat_menu,
                s.toast.clone(),
            )
        };
        let p = &mut self.presence;
        let palette_f = p.palette.frame(palette_now, t.size.menu_out_ms, window);
        // Another layer opening closed the palette (`overlay.rs`): its box
        // still has the keyboard, so hand it back as Esc would.
        if self.palette_was_open
            && palette_now.is_none()
            && self.palette.read(cx).has_focus(window, cx)
        {
            cx.on_next_frame(window, |this, window, cx| {
                this.palette.update(cx, |p, cx| p.dismiss(window, cx));
            });
        }
        self.palette_was_open = palette_now.is_some();
        let shortcuts_f = p
            .shortcuts
            .frame(shortcuts_now, t.size.window_out_ms, window);
        let command_modal_f = p
            .command_modal
            .frame(command_modal_now, t.size.window_out_ms, window);
        let map_f = p.map.frame(map_now, t.size.window_out_ms, window);
        let title_f = p.title.frame(title_now, t.size.menu_out_ms, window);
        let chat_f = p.chat.frame(chat_now, t.size.menu_out_ms, window);
        let toast_f = p.toast.frame(toast_now, t.size.window_out_ms, window);
        let mut bar = {
            let s = self.state.read(cx);
            let (sw, ta, ap) = (s.switcher_open, s.tasks_open, s.approvals_open);
            // Opened: the keyboard comes here from the composer, so ↑↓, Y,
            // C, N and Enter reach the inbox.
            if ap && !self.inbox_was_open {
                window.focus(&self.focus, cx);
            }
            self.inbox_was_open = ap;
            let p = &mut self.presence;
            let out = t.size.menu_out_ms;
            BarFrames {
                switcher: p.switcher.frame(sw.then_some(()), out, window).map(|f| f.1),
                tasks: p.tasks.frame(ta.then_some(()), out, window).map(|f| f.1),
                approvals: p
                    .approvals
                    .frame(ap.then_some(()), out, window)
                    .map(|f| f.1),
                panel_moves: (super::motion::BarMove::Slide, super::motion::BarMove::Slide),
            }
        };
        let s = self.state.read(cx);
        let compact = is_compact(window, &t);
        let (sidebar_open, side_w) = sidebar_room(s, compact, &t);
        let (onboarding, screen, loading) = (s.onboarding, s.screen, s.loading);
        // Which chat shows: its transcript animates in when it changes.
        let chat_key = s.chat().map_or(usize::MAX, |c| c.id);
        let presenting = s.presenting;
        let empty = s.chat().is_none_or(|c| c.messages.is_empty());
        // The side column: the file or tab in it and the Files pane, kept
        // while it slides back out after it closes.
        // Keyed by which file is open, not by its text: a file KodAct is
        // writing changes with every chunk (`AppState::watch_draft`), and a
        // new key would play the panel's close and open over and over.
        let doc_id = s.doc.as_ref().map(|d| crate::state::FileRef {
            content: SharedString::default(),
            bytes: None,
            ..d.clone()
        });
        // The Session tab is about a chat: with none open there is no panel.
        // It is a glance, never worth crushing the chat for: where the chat
        // would drop under its narrowest beside it (and the dock), it steps
        // aside, staying on, and returns when there is room again.
        let session_fits = Self::session_fits_width(
            f32::from(window.viewport_size().width),
            side_w,
            s.terminal_open,
            compact,
            &t,
        );
        let panel_now = s.panel.filter(|p| {
            crate::state::chat_tab_shows(*p, s.screen)
                && (*p != crate::state::PanelTab::Session || (s.current.is_some() && session_fits))
        });
        let side_now = (s.doc.is_some() || panel_now.is_some()).then(|| (doc_id, panel_now));
        let side_f = self
            .presence
            .side
            .frame(side_now, super::motion::close_ms(&t), window);
        let side_leaving = side_f.as_ref().is_some_and(|(_, leaving)| *leaving);
        let side_open = side_f.is_some();
        let (side_id, side_panel) = side_f.map(|(k, _)| k).unwrap_or((None, None));
        // The file itself while it is the one open; the last one seen while
        // the panel slides out.
        let side_doc = match (side_id, s.doc.clone()) {
            (Some(id), Some(doc)) if id.name == doc.name && id.path == doc.path => {
                self.last_side_doc = Some(doc.clone());
                Some(doc)
            }
            (Some(_), _) => self.last_side_doc.clone(),
            (None, _) => None,
        };
        let panel_full = !loading
            && screen == Screen::Chat
            && side_doc.is_none()
            && side_panel.is_some_and(|p| matches!(p, PanelTab::Agents | PanelTab::Browser))
            && s.panel_full;
        let doc_full_want = !loading && side_doc.is_some() && s.doc_full;
        let doc_full_t = self
            .presence
            .doc_full
            .value(doc_full_want, 320, 260, window);
        let doc_full_settled = doc_full_t >= 0.999;
        let doc_full_active = doc_full_t > 0.001;
        // With full-screen active, the side column stands beside the chat.
        let below = s.doc_below && !panel_full && !doc_full_active;
        // The panel's toggle moves as the column below does (`side_col`):
        // beside the chat it slides in and out, below it it rises in and
        // goes at once, and full screen it neither slides in nor out.
        bar.panel_moves = {
            use super::motion::BarMove;
            let opening = if panel_full {
                BarMove::Still
            } else if below {
                BarMove::Ease
            } else {
                BarMove::Slide
            };
            let closing = if below || panel_full || doc_full_settled {
                BarMove::Still
            } else {
                BarMove::Slide
            };
            (opening, closing)
        };
        // The terminal dock, kept while it slides back out.
        let dock_f = self.presence.dock.frame(
            s.terminal_open.then_some(()),
            super::motion::close_ms(&t),
            window,
        );
        let dock_leaving = dock_f.is_some_and(|(_, leaving)| leaving);
        let terminal_open = dock_f.is_some();
        // What is left of the window beside the sidebar is shared by the
        // chat, the side panel and the dock; the chat keeps its narrowest.
        let beside = f32::from(window.viewport_size().width) - side_w;
        let dock_want = self.dock_want(window, cx);
        let wide = side_doc
            .as_ref()
            .is_some_and(|f| f.is_diagram() || f.office() == Some(crate::office::Kind::Xlsx));
        let panel_share = self.state.read(cx).panel_share;
        // The panel's own tabs (Session, Plan, Agents, Files, Browser) are a
        // glance beside the reply, not a workspace: they share one narrower
        // width, so moving between them never squeezes the chat. A file
        // opened in the panel takes its wider share (a width you dragged
        // wins), easing to and from it.
        let session_t = self.presence.session_w.value(
            side_panel.is_some() && side_doc.is_none(),
            t.size.panel_in_ms,
            t.size.panel_out_ms,
            window,
        );
        let (panel_w, dock_w) = share_out(
            beside,
            (side_open && !below && !panel_full).then(|| {
                let after_dock = beside - if terminal_open { dock_want } else { 0. };
                let panel_min = 320.0_f32.min(f32::from(t.size.doc_pane));
                let want = match panel_share {
                    Some(share) => (after_dock * share).max(panel_min),
                    None => {
                        let other = super::doc_pane::width(after_dock, wide, &t);
                        let glance = f32::from(t.size.session_panel);
                        other + (glance - other) * session_t
                    }
                };
                (want, panel_min)
            }),
            terminal_open.then(|| (dock_want, f32::from(t.size.terminal_min))),
            if panel_full {
                0.
            } else {
                f32::from(t.size.chat_min)
            },
        );
        let dock = self.dock(dock_w, dock_leaving, cx);
        // The chat column's width: under `NARROW_CHAT`, the composer's tray
        // shows its folder and model as icons, so nothing is cut mid-word.
        let chat_w = beside
            - if side_open && !below && !panel_full {
                panel_w
            } else {
                0.
            }
            - if terminal_open { dock_w } else { 0. };
        let narrow = chat_w < NARROW_CHAT;
        if self.composer.read(cx).narrow != narrow {
            self.composer.update(cx, |c, cx| {
                c.narrow = narrow;
                cx.notify();
            });
        }

        // The stage runs flush, as the mock's: the sidebar (or its rail)
        // ends at a hairline, the side panel draws its own.
        let sheet = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .when(side_w > 0., |d| d.border_l_1().border_color(t.colors.border))
            .overflow_hidden()
            .bg(t.extra.stage);
        // What's on the sheet: each screen arrives on it (`screen_in`),
        // while the sheet itself stays.
        let main = div().flex_1().min_w_0().min_h_0().flex().flex_col();
        let screen_key = match screen {
            Screen::Chat => 0,
            Screen::Rules => 1,
            Screen::Projects => 2,
            Screen::Documents => 3,
            Screen::Design => 4,
            Screen::Board => 5,
            Screen::Project(id) => 6 + id,
        };
        // A file opened from the Files tab is pushed over its list (and
        // pulled back); a file opened from a reply just arrives.
        let push_frame = self.presence.push.frame(
            side_doc.clone().filter(|_| side_panel.is_some() && !below),
            t.size.window_in_ms,
            window,
        );
        // The Files tab's explorer lists the project: read it when it shows.
        {
            let s = self.state.read(cx);
            if s.panel == Some(crate::state::PanelTab::Files)
                && s.project_file_index().is_none()
                && !s.completions_loading
            {
                let st = self.state.clone();
                cx.defer(move |cx| st.update(cx, |s, cx| s.ensure_completions(cx)));
            }
        }
        // A deck's shapes, read for its version, to edit on its slides.
        {
            let s = self.state.read(cx);
            let want = s.doc.as_ref().filter(|f| f.office() == Some(crate::office::Kind::Pptx)).map(crate::state::doc_version_key);
            if want.is_some() && s.deck_shapes.as_ref().map(|(k, ..)| k) != want.as_ref() {
                let st = self.state.clone();
                cx.defer(move |cx| st.update(cx, |s, cx| s.ensure_deck_shapes(cx)));
            }
        }
        // The title menu's name field opens filled with the file's name.
        {
            let (menu, name) = {
                let s = self.state.read(cx);
                (s.doc_menu, s.doc.as_ref().map(|f| f.name.clone()))
            };
            if menu == Some(crate::state::DocMenu::Title) {
                if self.md_rename_for != name {
                    if let Some(n) = &name {
                        let stem = n.rsplit_once('.').map_or(n.as_ref(), |(a, _)| a).to_string();
                        self.md_rename.update(cx, |i, cx| {
                            i.set_value(stem, window, cx);
                            i.focus(window, cx);
                        });
                    }
                    self.md_rename_for = name;
                }
            } else {
                self.md_rename_for = None;
            }
        }
        // A file opened from a reply, or the setup guide, sits beside the session.
        let pane = {
            let s = self.state.read(cx);
            let main_width = beside - if terminal_open { dock_w } else { 0. };
            let effective_doc_w = if doc_full_active {
                panel_w + (main_width - panel_w) * doc_full_t
            } else {
                panel_w
            };
            let fit = super::doc_pane::Fit {
                width: if below { main_width } else { effective_doc_w },
                scale: window.scale_factor(),
                fit: s.doc_fit,
                below,
                full: doc_full_want,
                full_t: doc_full_t,
                from_tab: side_panel,
                text: s.doc_text,
                source: s.source_view,
                sheet_print: s.sheet_print,
                sheet_pages: s
                    .sheet_pages
                    .as_ref()
                    .filter(|(k, _)| side_doc.as_ref().is_some_and(|f| crate::state::doc_version_key(f) == *k))
                    .map(|(_, r)| r.clone()),
                version: {
                    let (all, at) = s.doc_versions();
                    (at, all.len().max(1))
                },
                show_changes: s.doc_show_changes,
                page_pick: s.doc_page_pick,
                scroll: s.doc_scroll.clone(),
                live: s.doc_is_live(),
                height: {
                    let stage = f32::from(window.viewport_size().height)
                        - f32::from(t.size.titlebar)
                        - f32::from(t.size.statusbar);
                    (if below {
                        stage * s.below_share
                    } else {
                        stage
                    }) - f32::from(t.size.panel_header + t.size.panel_toolbar + t.size.panel_footer)
                },
                zoom: s.doc_zoom_here(),
                fitted: s.doc_fitted.clone(),
                sharp: s.doc_sharp.pages.clone(),
                early: side_doc
                    .as_ref()
                    .and_then(|f| s.card_strips.get(&crate::strip::key(f)).cloned().flatten())
                    .map(|strip| {
                        strip
                            .frames
                            .iter()
                            .filter_map(|fr| match &fr.art {
                                crate::strip::Art::Page { image, width, height } => {
                                    Some(crate::office::Page {
                                        image: image.clone(),
                                        width: *width,
                                        height: *height,
                                        ready: None,
                                    })
                                }
                                _ => None,
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                sheet_nav: self.sheet_editor.read(cx).nav.clone(),
                thumbs: s.doc_thumbs_here(),
                menu: s.doc_menu,
                drag: s.doc_drag.clone(),
                dirty: s.doc_dirty(),
                device: s.web_device,
                edit_text: s.doc_edit.as_ref().map(|(_, t)| t.clone()),
                md_mode: s.md_mode(),
                deck: s
                    .deck_shapes
                    .as_ref()
                    .filter(|(k, ..)| side_doc.as_ref().is_some_and(|f| crate::state::doc_version_key(f) == *k))
                    .map(|(_, shapes, size)| super::doc_pane::DeckView {
                        shapes: shapes.clone(),
                        size: *size,
                        sel: s.deck_sel,
                        drag: s.deck_drag.clone(),
                        fill_menu: s.deck_fill_menu,
                    }),
                crumbs: side_doc
                    .as_ref()
                    .and_then(|f| f.path.as_ref())
                    .map(|p| {
                        let p = std::path::Path::new(p.as_ref());
                        let rel = p.strip_prefix(&s.project_dir).unwrap_or(p);
                        let mut out: Vec<SharedString> = vec![];
                        if !rel.is_absolute() {
                            if let Some(n) = s.project_dir.file_name() {
                                out.push(n.to_string_lossy().to_string().into());
                            }
                        }
                        out.extend(
                            rel.components()
                                .filter_map(|c| match c {
                                    std::path::Component::Normal(n) => {
                                        Some(SharedString::from(n.to_string_lossy().to_string()))
                                    }
                                    _ => None,
                                }),
                        );
                        out
                    })
                    .unwrap_or_default(),
                md_saved: s
                    .md_saved_at
                    .is_some_and(|at| at.elapsed() < std::time::Duration::from_secs(4)),
            };
            let doc_changes = s
                .doc_changes
                .as_ref()
                .filter(|(k, _)| {
                    side_doc
                        .as_ref()
                        .is_some_and(|f| crate::state::doc_version_key(f) == *k)
                })
                .map(|(_, c)| c);
            let (pane_width, pane_below) = (fit.width, fit.below);
            let read = s
                .doc_preview
                .as_ref()
                .filter(|(k, _)| {
                    side_doc
                        .as_ref()
                        .is_some_and(|f| k.split_once('#').map(|(n, _)| n) == Some(f.name.as_ref()))
                })
                .map(|(_, r)| r);
            // The questions the chat's agents wait on, for the Agents tab.
            let agent_asks: Vec<(String, crate::state::AgentAsk)> = s
                .current
                .and_then(|c| s.agents.get(&c).map(|runs| (c, runs)))
                .map(|(c, runs)| {
                    runs.iter()
                        .filter_map(|r| s.agent_ask(c, r).map(|a| (r.id.clone(), a)))
                        .collect()
                })
                .unwrap_or_default();
            let panel = side_panel.map(|tab| {
                super::workbench::render(
                    super::workbench::View {
                        tab,
                        messages: s.chat().map_or(&[][..], |c| c.messages.as_slice()),
                        working: s.busy(),
                        browser: self.browser.clone().into(),
                        explorer: self.explorer.clone().into(),
                        agents: s
                            .current
                            .and_then(|c| s.agents.get(&c))
                            .map_or(&[][..], |r| r.as_slice()),
                        agents_open: &s.agents_open,
                        ui_toggles: &s.ui_toggles,
                        selected_agent: s.selected_agent_id().map(str::to_string),
                        full: panel_full,
                        copied: s.copied.clone(),
                        width: fit.width,
                        below,
                        scale: fit.scale,
                        plan_version: s.plan_version,
                        source: s.source_view,
                        agent_page: s.agent_page_open(),
                        chat: s.current,
                        agent_asks: &agent_asks,
                        agent_jumper_focus: &s.agent_jumper_focus,
                        session: (tab == crate::state::PanelTab::Session)
                            .then(|| {
                                s.current.map(|chat| {
                                    super::session_panel::body(&t, &self.state, s, chat)
                                })
                            })
                            .flatten(),
                        live: s
                            .current
                            .and_then(|chat| super::session_panel::live_line(&t, s, chat)),
                        subagents: s.chat_caps().subagents,
                    },
                    self.state.clone(),
                    &t,
                )
            });
            let extra_rows = s.sheet_extra_rows.get(&s.doc_sheet).copied().unwrap_or(0);
            let extra_cols = s.sheet_extra_cols.get(&s.doc_sheet).copied().unwrap_or(0);
            let panel_resizing = s.panel_resizing;
            let below_share = s.below_share;
            let below_resizing = s.below_resizing;
            let leaving_fit = fit.clone();
            let doc_view = |f: &crate::state::FileRef, fit: super::doc_pane::Fit, leaving: bool| {
                // A file leaving has nothing to edit or comment on any more.
                let (md_page, md_rename) = if leaving {
                    (div().into_any_element(), div().into_any_element())
                } else {
                    (
                        self.md_page.clone().into_any_element(),
                        gpui::component::input::Input::new(&self.md_rename)
                            .appearance(false)
                            .into_any_element(),
                    )
                };
                let (editor, comments, find, page_field, text_editor, browser, office_editor) =
                    if leaving {
                        (
                            div().into_any_element(),
                            div().into_any_element(),
                            div().into_any_element(),
                            div().into_any_element(),
                            div().into_any_element(),
                            div().into_any_element(),
                            div().into_any_element(),
                        )
                    } else {
                        (
                            self.sheet_editor.clone().into_any_element(),
                            self.doc_comments.clone().into_any_element(),
                            self.doc_find.clone().into_any_element(),
                            self.page_field.clone().into_any_element(),
                            self.text_editor.clone().into_any_element(),
                            self.browser.clone().into_any_element(),
                            self.office_editor.clone().into_any_element(),
                        )
                    };
                super::doc_pane::render(
                    f,
                    self.state.clone(),
                    s.copied.clone(),
                    fit,
                    read,
                    s.doc_sheet,
                    s.doc_pick,
                    &s.sheet_edits,
                    (extra_rows, extra_cols),
                    editor,
                    doc_changes,
                    comments,
                    find,
                    page_field,
                    text_editor,
                    browser,
                    office_editor,
                    (md_page, md_rename),
                    &t,
                )
            };
            use super::motion::PushFrame;
            let column = match (push_frame, side_doc.as_ref(), panel) {
                (PushFrame::Forward(k), Some(f), Some(list)) => Some(super::motion::push(
                    list,
                    doc_view(f, fit, false),
                    pane_width,
                    true,
                    k,
                )),
                (PushFrame::Back(old, k), None, Some(list)) => Some(super::motion::push(
                    list,
                    doc_view(&old, leaving_fit, true),
                    pane_width,
                    false,
                    k,
                )),
                (_, Some(f), _) => Some(doc_view(f, fit, false)),
                (_, None, panel) => panel,
            }
            .map(|inner| {
                if panel_full || doc_full_active || side_leaving {
                    return inner;
                }
                let grip_state = self.state.clone();
                let line = t.colors.primary;
                if pane_below {
                    return div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .flex()
                        .flex_col()
                        .child(inner)
                        .child(
                            div()
                                .id("below-panel-grip")
                                .occlude()
                                .tooltip(|w, cx| {
                                    gpui::component::tooltip::Tooltip::new(
                                        "Drag to resize · Double-click to reset",
                                    )
                                    .build(w, cx)
                                })
                                .absolute()
                                .top_0()
                                .left_0()
                                .right_0()
                                .h(px(6.))
                                .cursor(gpui::CursorStyle::ResizeUpDown)
                                .when(below_resizing, |d| d.bg(line.opacity(0.35)))
                                .hover(move |st| st.bg(line.opacity(0.35)))
                                .on_mouse_down(gpui::MouseButton::Left, move |ev, _, cx| {
                                    grip_state.update(cx, |s, cx| {
                                        if ev.click_count >= 2 {
                                            s.below_share = super::doc_pane::BELOW_SHARE;
                                            s.below_resizing = false;
                                            s.save_window();
                                        } else {
                                            s.below_resizing = true;
                                        }
                                        cx.notify();
                                    });
                                    cx.stop_propagation();
                                }),
                        )
                        .into_any_element();
                }
                div()
                    .relative()
                    .flex_none()
                    .h_full()
                    .flex()
                    .child(inner)
                    .child(
                        div()
                            .id("side-panel-grip")
                            .occlude()
                            .tooltip(|w, cx| {
                                gpui::component::tooltip::Tooltip::new(
                                    "Drag to resize · Double-click to reset",
                                )
                                .build(w, cx)
                            })
                            .absolute()
                            .left(px(-3.))
                            .top_0()
                            .bottom_0()
                            .w(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(gpui::CursorStyle::ResizeLeftRight)
                            .when(panel_resizing, |d| d.bg(line.opacity(0.35)))
                            .hover(move |st| st.bg(line.opacity(0.35)))
                            .on_mouse_down(gpui::MouseButton::Left, move |ev, _, cx| {
                                grip_state.update(cx, |s, cx| {
                                    if ev.click_count >= 2 {
                                        s.panel_share = None;
                                        s.panel_resizing = false;
                                        s.save_window();
                                    } else {
                                        s.panel_resizing = true;
                                    }
                                    cx.notify();
                                });
                                cx.stop_propagation();
                            }),
                    )
                    .into_any_element()
            });
            column.and_then(|p| match side_leaving {
                // Leaving: back out to the edge (below the chat, gone at once).
                true => (!pane_below && !panel_full && !doc_full_settled)
                    .then(|| super::motion::slide_out(p, pane_width, "side-panel", &t)),
                // Full-screen focus keeps the pane in the same slide-in
                // wrapper, only wider (`pane_width` follows the tween): a
                // different wrapper would remount it and replay its entrance
                // from nothing, which blanked the pane as focus began or ended.
                false => Some(if panel_full {
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .child(p)
                        .into_any_element()
                } else if pane_below {
                    super::motion::split_in(p, below_share, &t)
                } else {
                    super::motion::slide_in(p, pane_width, pane_below, &t)
                }),
            })
        };
        let main = if screen == Screen::Rules {
            main.child(self.rules.clone())
        } else if screen == Screen::Design {
            // The gallery, and a card's page beside it when previewed.
            main.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .when(below, |d| d.flex_col())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .flex()
                            .child(self.design_home.clone()),
                    )
                    .children(pane),
            )
        } else if screen == Screen::Board {
            let page = {
                let s = self.state.read(cx);
                super::board::render(&t, &self.state, s)
            };
            main.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .when(below, |d| d.flex_col())
                    .child(div().flex_1().min_w_0().min_h_0().flex().child(page))
                    .children(pane),
            )
        } else if screen == Screen::Documents {
            // A card opens its file beside the list, as from a chat.
            let page = {
                let s = self.state.read(cx);
                super::documents::render(&t, &self.state, s, window.scale_factor())
            };
            main.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .when(below, |d| d.flex_col())
                    .child(div().flex_1().min_w_0().min_h_0().flex().child(page))
                    .children(pane),
            )
        } else if matches!(screen, Screen::Projects | Screen::Project(_)) {
            // A project page opens its knowledge files in the side panel too.
            let doc_open =
                matches!(screen, Screen::Project(_)) && self.state.read(cx).doc.is_some();
            main.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .when(below, |d| d.flex_col())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .flex()
                            .child(self.projects.clone()),
                    )
                    .when(doc_open, |d| d.children(pane)),
            )
        } else if empty {
            main.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .when(below, |d| d.flex_col())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .child(self.welcome(window, cx)),
                    )
                    .children(pane),
            )
        } else if loading {
            main.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(super::skeleton::transcript(&t)),
            )
            .child(
                div()
                    .flex()
                    .justify_center()
                    .px(t.space.xl)
                    .pt(t.space.sm)
                    .pb(t.space.lg)
                    .child(
                        div()
                            .w_full()
                            .max_w(t.size.column)
                            .child(self.composer.clone()),
                    ),
            )
        } else {
            let conversation = div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .relative()
                // Behind a chat the stage is plain, as the text wants it;
                // the home screen's field follows only if you asked for it.
                // Always there: the bar draws itself while open and as it leaves.
                .child(self.find.clone())
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .relative()
                        .child(self.chat.clone())
                        // Each chat opened fades and rises in, its task pill
                        // with it.
                        .with_animation(
                            ("transcript-in", chat_key),
                            gpui::Animation::new(std::time::Duration::from_millis(
                                if super::motion::reduced_motion() {
                                    1
                                } else {
                                    t.size.panel_in_ms
                                },
                            ))
                            .with_easing(gpui::ease_out_quint()),
                            |d, k| d.opacity(k).mt(px(10. * (1. - k))),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .justify_center()
                        .px(t.space.xl)
                        .pt(t.space.sm)
                        .pb(t.space.lg)
                        .child(
                            div()
                                .w_full()
                                .max_w(t.size.column)
                                .child(self.composer.clone()),
                        ),
                )
                // This turn's tasks, opt-in: the pill and its list show only
                // when you ask for them (Show this turn's tasks, Ctrl Shift T).
                // At rest nothing floats over the transcript: "working" shows
                // on the working line and the sidebar row only (SPEC §1).
                .children(
                    bar.tasks.and_then(|shown| {
                        super::tasks::render(&t, &self.state, window, Some(shown), cx)
                    })
                    .map(|pill| {
                        div()
                            .absolute()
                            .top(t.space.md)
                            .right(t.space.lg)
                            .child(pill)
                    }),
                );
            let chat_stage = if doc_full_active && !doc_full_settled {
                let fade = (1.0 - doc_full_t).clamp(0.0, 1.0).powf(1.6);
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_hidden()
                    .flex()
                    .opacity(fade)
                    .relative()
                    .left(px(-20.0 * doc_full_t))
                    .child(conversation)
                    .into_any_element()
            } else {
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .child(conversation)
                    .into_any_element()
            };
            main.child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .when(below, |d| d.flex_col())
                    .when(!panel_full && !doc_full_settled, |d| d.child(chat_stage))
                    .children(pane),
            )
        };

        theme::app_root(&t)
            .id("workspace")
            .key_context("Workspace")
            .track_focus(&self.focus)
            // A press lands before its click: if the keyboard sits on
            // something no longer drawn, take it back here first, so the
            // button's action reaches the window's handlers.
            .capture_any_mouse_down(cx.listener(|this, _, window, cx| {
                this.take_stray_keys(true, window, cx)
            }))
            // A click on blank space of a chat leaves the keyboard with no
            // one (or on the window): give it back to the composer once the
            // click is done, so typing goes on in the box and Shift Tab
            // still turns the mode. A click that focused something (a
            // button, a menu, the transcript's find bar) keeps it.
            .on_any_mouse_down(cx.listener(|_, _, window, cx| {
                cx.on_next_frame(window, |this, window, cx| {
                    let nobody = this.focus.is_focused(window) || window.focused(cx).is_none();
                    if nobody && this.composer_takes_keys(cx) {
                        this.focus_composer(window, cx);
                    }
                });
            }))
            // While a chat's menu shows, its letters run its rows, wherever
            // the focus is (Claude Code's session menu works the same).
            // Tab and Shift Tab walk the controls (rows, pills, buttons) when
            // the focused one doesn't take the key itself; Enter or Space
            // presses it.
            .on_key_down(cx.listener(|this, ev: &gpui::KeyDownEvent, window, cx| {
                let m = &ev.keystroke.modifiers;
                // Nothing has the keyboard (a menu that closed gave it to
                // the window): on a chat the composer takes it back, so
                // typed words start the message instead of vanishing.
                let nobody = this.focus.is_focused(window) || window.focused(cx).is_none();
                let bare = nobody && this.composer_takes_keys(cx);
                if bare && !m.control && !m.alt && !m.platform {
                    if let Some(text) = ev.keystroke.key_char.as_deref().filter(|c| typed_char(c)) {
                        cx.stop_propagation();
                        this.composer.update(cx, |c, cx| c.type_in(text, window, cx));
                        return;
                    }
                }
                if ev.keystroke.key == "tab" && !m.control && !m.alt && !m.platform {
                    cx.stop_propagation();
                    if m.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                }
            }))
            .capture_key_down(cx.listener(|this, ev: &gpui::KeyDownEvent, _, _| {
                // Bindings run before listeners: a one-key answer reads the
                // time of the key typed before it.
                let k = &ev.keystroke;
                if !k.modifiers.modified() && k.key.chars().count() == 1 {
                    this.typed_at = Some(std::time::Instant::now());
                }
            }))
            .capture_key_down(cx.listener(|this, ev: &gpui::KeyDownEvent, _, cx| {
                let k = &ev.keystroke;
                if k.modifiers.modified() {
                    return;
                }
                // Esc closes the agents' jumper before anything focused (the
                // composer) can take the key.
                if k.key == "escape" && this.state.read(cx).ui_toggles.contains(AGENT_JUMPER) {
                    cx.stop_propagation();
                    this.state.update(cx, |s, cx| {
                        s.ui_toggles.remove(AGENT_JUMPER);
                        cx.notify();
                    });
                    return;
                }
                let Some(id) = this.state.read(cx).chat_menu else {
                    return;
                };
                if let Some(f) = super::chat_menu::letter(&k.key) {
                    cx.stop_propagation();
                    this.state.update(cx, |s, cx| f(s, id, cx));
                }
            }))
            .relative()
            .flex()
            .flex_col()
            .on_action(cx.listener(|this, a: &super::OpenFileChip, _, cx| {
                this.state.update(cx, |s, cx| s.open_named_file(&a.name, cx))
            }))
            .on_action(cx.listener(|this, _: &ToggleSession, window, cx| {
                let t = cx.theme().clone();
                let compact = is_compact(window, &t);
                let is_open = {
                    let s = this.state.read(cx);
                    let (_, side_w) = sidebar_room(s, compact, &t);
                    let fits = Self::session_fits_width(
                        f32::from(window.viewport_size().width),
                        side_w,
                        s.terminal_open,
                        compact,
                        &t,
                    );
                    s.doc.is_none() && s.panel == Some(PanelTab::Session) && fits
                };
                if is_open {
                    this.state.update(cx, |s, cx| s.toggle_session(cx));
                } else {
                    this.open_session_tab(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &OpenDocuments, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.screen = crate::state::Screen::Documents;
                    cx.notify();
                })
            }))
            .on_action(cx.listener(|this, _: &NewChat, window, cx| {
                this.state.update(cx, |s, cx| s.new_plain_chat(cx));
                this.focus_composer(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowProjectMap, _, cx| {
                this.state.update(cx, |s, cx| s.toggle_map(cx))
            }))
            .on_action(cx.listener(|this, _: &ChangeRemoteFolder, _, cx| {
                this.state.update(cx, |s, cx| s.change_remote_folder(cx))
            }))
            .on_action(cx.listener(|this, _: &FindInFile, window, cx| {
                // With no file beside the chat, the key searches the chats.
                if this.state.read(cx).doc.is_none() {
                    window.dispatch_action(Box::new(SearchChats), cx);
                } else {
                    this.state.update(cx, |s, cx| s.toggle_doc_find(cx))
                }
            }))
            .on_action(cx.listener(|this, _: &SearchChats, window, cx| {
                // The chats are searched in the palette, opened on its Chats
                // tab so what you type finds chats first.
                if !this.state.read(cx).palette_open {
                    this.state.update(cx, |s, cx| {
                        s.open_overlay(crate::overlay::Overlay::Palette);
                        s.palette_open = true;
                        cx.notify();
                    });
                }
                this.palette.update(cx, |p, cx| p.open_on_chats(window, cx));
            }))
            .on_action(cx.listener(|this, _: &NextPage, _, cx| {
                this.state.update(cx, |s, cx| s.step_doc_page(1, cx))
            }))
            .on_action(cx.listener(|this, _: &PreviousPage, _, cx| {
                this.state.update(cx, |s, cx| s.step_doc_page(-1, cx))
            }))
            .on_action(cx.listener(|this, _: &SaveDocEdits, _, cx| {
                this.state.update(cx, |s, cx| s.save_doc_edits(cx))
            }))
            .on_action(cx.listener(|this, _: &DiscardDocEdits, _, cx| {
                this.state.update(cx, |s, cx| s.discard_doc_edits(cx))
            }))
            .on_action(cx.listener(|this, _: &UndoDocEdit, window, cx| {
                this.text_editor
                    .update(cx, |e, cx| e.step(true, window, cx))
            }))
            .on_action(cx.listener(|this, _: &RedoDocEdit, window, cx| {
                this.text_editor
                    .update(cx, |e, cx| e.step(false, window, cx))
            }))
            .on_action(cx.listener(|this, _: &DocZoomIn, _, cx| {
                this.state.update(cx, |s, cx| s.zoom_doc(true, cx))
            }))
            .on_action(cx.listener(|this, _: &DocZoomOut, _, cx| {
                this.state.update(cx, |s, cx| s.zoom_doc(false, cx))
            }))
            .on_action(cx.listener(|this, _: &DocZoomFit, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.set_doc_zoom(crate::doc_zoom::Zoom::FitWidth, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &ToggleTextAnimation, _, cx| {
                this.state.update(cx, |s, cx| s.set_animate_text(!s.animate_text, cx))
            }))
            .on_action(cx.listener(|this, _: &ToggleThumbnails, _, cx| {
                this.state.update(cx, |s, cx| s.toggle_doc_thumbs(cx))
            }))
            .on_action(cx.listener(|this, _: &GoToPage, window, cx| {
                this.page_field.update(cx, |f, cx| f.focus(window, cx))
            }))
            .on_action(cx.listener(|this, _: &ExportPdf, _, cx| {
                this.state.update(cx, |s, cx| match s.doc.clone() {
                    Some(f) => s.export_pdf(&f, cx),
                    None => s.show_toast("Open a Word, Excel or PowerPoint file to export it.", cx),
                })
            }))
            .on_action(cx.listener(|this, _: &TogglePanel, window, cx| {
                // Opening on Session where it has no room would do nothing you
                // can see: make room (or say why), as Ctrl+1 does.
                let t = cx.theme().clone();
                let compact = is_compact(window, &t);
                let session_hidden = {
                    let s = this.state.read(cx);
                    let showing = s
                        .panel
                        .is_some_and(|p| crate::state::chat_tab_shows(p, s.screen));
                    let (_, side_w) = sidebar_room(s, compact, &t);
                    let fits = Self::session_fits_width(
                        f32::from(window.viewport_size().width),
                        side_w,
                        s.terminal_open,
                        compact,
                        &t,
                    );
                    let opening = s.doc.is_none() && !showing;
                    let on_session = s.current.is_some()
                        && (opening || s.panel == Some(PanelTab::Session));
                    s.doc.is_none() && on_session && !fits
                };
                if session_hidden {
                    this.open_session_tab(window, cx);
                } else {
                    this.state.update(cx, |s, cx| s.toggle_panel(cx));
                }
            }))
            .on_action(cx.listener(|this, _: &ZoomIn, _, cx| {
                this.state.update(cx, |s, cx| s.web_zoom_step(1, cx))
            }))
            .on_action(cx.listener(|this, _: &ZoomOut, _, cx| {
                this.state.update(cx, |s, cx| s.web_zoom_step(-1, cx))
            }))
            .on_action(cx.listener(|this, _: &ZoomReset, _, cx| {
                this.state.update(cx, |s, cx| s.web_zoom_to(1.0, cx))
            }))
            .on_action(cx.listener(|this, _: &ZoomFit, _, cx| {
                this.state.update(cx, |s, cx| s.web_zoom_fit(cx))
            }))
            .on_action(cx.listener(|this, _: &CritiquePage, _, cx| {
                this.state.update(cx, |s, cx| s.design_critique(cx))
            }))
            .on_action(cx.listener(|this, _: &DesignChat, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.design_surface(crate::design::prompt::Surface::Any, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &DesignDeck, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.design_surface(crate::design::prompt::Surface::Deck, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &DesignPrototype, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.design_surface(crate::design::prompt::Surface::Prototype, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &DesignDocument, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.design_surface(crate::design::prompt::Surface::Document, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &EndDesignChat, _, cx| {
                this.state.update(cx, |s, cx| s.set_design(None, cx))
            }))
            .on_action(cx.listener(|this, _: &Present, _, cx| {
                this.state
                    .update(cx, |s, cx| s.set_presenting(!s.presenting, cx))
            }))
            .on_action(cx.listener(|this, _: &SavePagePng, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.design_export(crate::design::export::Format::Png, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &SavePagePptx, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.design_export(crate::design::export::Format::Pptx, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &SavePagePptxEditable, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.design_export(crate::design::export::Format::PptxEditable, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &SavePageFigma, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.design_export(crate::design::export::Format::Figma, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &SavePageHtml, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.design_export(crate::design::export::Format::Html, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &SavePagePdf, _, cx| {
                this.state.update(cx, |s, cx| s.design_export_pdf(cx))
            }))
            .on_action(cx.listener(|this, _: &LayoutGuides, _, cx| {
                this.state
                    .update(cx, |s, cx| s.design_set_guides(!s.design_guides, cx))
            }))
            .on_action(cx.listener(|this, _: &PageOutline, _, cx| {
                this.state
                    .update(cx, |s, cx| s.design_set_outline(!s.design_outline, cx))
            }))
            .on_action(cx.listener(|this, _: &UndoPage, _, cx| {
                this.state.update(cx, |s, cx| s.design_step(-1, cx))
            }))
            .on_action(cx.listener(|this, _: &RedoPage, _, cx| {
                this.state.update(cx, |s, cx| s.design_step(1, cx))
            }))
            .on_action(cx.listener(|this, _: &DuplicatePage, _, cx| {
                this.state.update(cx, |s, cx| s.design_duplicate(cx))
            }))
            .on_action(cx.listener(|this, _: &CommentTool, _, cx| {
                this.state.update(cx, |s, cx| {
                    if s.design_on_screen().is_some() {
                        s.design_set_select(!s.design_select, cx)
                    } else {
                        s.show_toast("Show a page KodAct designed to comment on it.", cx)
                    }
                })
            }))
            .on_action(cx.listener(|this, _: &NewDesignPage, window, cx| {
                this.state.update(cx, |s, cx| s.design_new_page(cx));
                this.focus_composer(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowSessionView, window, cx| {
                this.open_session_tab(window, cx)
            }))
            .on_action(cx.listener(|this, _: &ShowPlanView, _, cx| {
                this.state
                    .update(cx, |s, cx| s.show_panel(PanelTab::Plan, cx))
            }))
            .on_action(cx.listener(|this, _: &ShowAgentsView, _, cx| {
                this.state
                    .update(cx, |s, cx| s.show_panel(PanelTab::Agents, cx))
            }))
            .on_action(cx.listener(|this, _: &ToggleAgentJumper, _, cx| {
                this.state.update(cx, |s, cx| s.toggle_agent_jumper(cx))
            }))
            .on_action(cx.listener(|this, _: &ShowFilesView, _, cx| {
                this.state
                    .update(cx, |s, cx| s.show_panel(PanelTab::Files, cx))
            }))
            .on_action(cx.listener(|this, _: &ShowBrowserView, _, cx| {
                this.state
                    .update(cx, |s, cx| s.show_panel(PanelTab::Browser, cx))
            }))
            .on_action(cx.listener(|this, _: &ToggleSplit, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.doc_below = !s.doc_below;
                    if s.doc.is_none() {
                        s.show_toast(
                            if s.doc_below {
                                "Files you open from a chat will show below it."
                            } else {
                                "Files you open from a chat will show beside it."
                            },
                            cx,
                        );
                    }
                    cx.notify();
                })
            }))
            .on_action(cx.listener(|this, _: &ToggleDocFull, window, cx| {
                enum Kind {
                    Doc,
                    Panel(bool),
                    None,
                }
                let kind = this.state.update(cx, |s, cx| {
                    if s.doc.is_some() {
                        s.toggle_doc_full(cx);
                        Kind::Doc
                    } else if matches!(s.panel, Some(PanelTab::Agents | PanelTab::Browser)) {
                        s.toggle_panel_full(cx);
                        Kind::Panel(s.panel_full)
                    } else {
                        s.show_toast("Open a file, Agents, or Browser first to view full screen.", cx);
                        Kind::None
                    }
                });
                if let Kind::Panel(full) = kind {
                    if full {
                        window.focus(&this.focus, cx);
                    } else {
                        this.focus_composer(window, cx);
                    }
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleSidebar, window, cx| {
                let compact = is_compact(window, cx.theme());
                this.state.update(cx, |s, cx| {
                    if compact {
                        s.compact_sidebar = !s.compact_sidebar;
                        cx.notify();
                    } else {
                        let open = !s.sidebar_open;
                        s.set_sidebar_open(open, cx);
                    }
                })
            }))
            .on_action(cx.listener(|this, _: &ToggleCommandPalette, window, cx| {
                let open = !this.state.read(cx).palette_open;
                if open {
                    // The inbox, a menu, Tasks: whatever floats closes first.
                    this.state.update(cx, |s, cx| {
                        s.open_overlay(crate::overlay::Overlay::Palette);
                        s.palette_open = true;
                        cx.notify();
                    });
                    this.palette.update(cx, |p, cx| p.open(window, cx));
                } else {
                    this.palette.update(cx, |p, cx| p.dismiss(window, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleBrowser, _, cx| {
                this.state.update(cx, |s, cx| s.toggle_browser(cx))
            }))
            .on_action(cx.listener(|this, _: &CheckForUpdates, _, cx| {
                this.state.update(cx, |s, cx| s.check_for_update(true, cx))
            }))
            .on_action(cx.listener(|this, _: &RestartToUpdate, _, cx| {
                this.state.update(cx, |s, cx| s.restart_to_update(false, cx))
            }))
            .on_action(cx.listener(|this, _: &ReportProblem, _, cx| {
                this.state.update(cx, |s, cx| s.open_report(cx))
            }))
            .on_action(cx.listener(|this, _: &SetUpDocumentTools, _, cx| {
                this.state.update(cx, |s, cx| s.set_up_doc_tools(cx))
            }))
            .on_action(cx.listener(|this, _: &InstallLibreOffice, _, cx| {
                this.state.update(cx, |s, cx| s.install_libreoffice(cx))
            }))
            // Remote development (`ui/remote_menu.rs`): the sidebar opens so
            // its indicator's menu shows.
            .on_action(cx.listener(|this, _: &OpenRemoteMenu, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.sidebar_open = true;
                    s.toggle_remote_menu(cx)
                })
            }))
            .on_action(cx.listener(|this, _: &ConnectWsl, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.open_remote_page(crate::state::RemotePage::Wsl, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &ConnectHost, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.open_remote_page(crate::state::RemotePage::Ssh, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &AttachContainer, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.open_remote_page(crate::state::RemotePage::Containers, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &ReopenInContainer, _, cx| {
                this.state.update(cx, |s, cx| s.reopen_in_container(cx))
            }))
            .on_action(cx.listener(|this, _: &RebuildContainer, _, cx| {
                this.state.update(cx, |s, cx| s.rebuild_container(cx))
            }))
            .on_action(cx.listener(|this, _: &ReopenLocally, _, cx| {
                this.state.update(cx, |s, cx| s.reopen_locally(cx))
            }))
            .on_action(cx.listener(|this, _: &CloseRemote, _, cx| {
                this.state.update(cx, |s, cx| s.close_remote(cx))
            }))
            .on_action(cx.listener(|this, _: &ToggleTheme, _, cx| {
                let (dark, look) = (!this.state.read(cx).dark, this.state.read(cx).look);
                this.state.update(cx, |s, cx| {
                    s.dark = dark;
                    s.save_window();
                    cx.notify();
                });
                set_theme(look, dark, cx);
            }))
            .on_action(
                cx.listener(|this, _: &FocusComposer, window, cx| this.focus_composer(window, cx)),
            )
            .on_action(cx.listener(|this, _: &ToggleModelPicker, _, cx| {
                this.state.update(cx, |s, cx| {
                    if !s.picker_open {
                        s.open_overlay(crate::overlay::Overlay::Models);
                    }
                    s.picker_open = !s.picker_open;
                    s.reasoning_open = false;
                    s.modes_open = false;
                    s.bypass_warning = false;
                    s.design_menu = None;
                    s.project_menu = false;
                    s.context_open = false;
                    s.title_menu = None;
                    s.title_menu_dismissed = None;
                    cx.notify();
                })
            }))
            .on_action(cx.listener(|this, _: &CycleMode, _, cx| {
                this.state.update(cx, |s, cx| s.cycle_mode(cx))
            }))
            .on_action(cx.listener(|this, _: &StopAgents, _, cx| {
                this.state.update(cx, |s, cx| s.stop_agents(cx))
            }))
            // The agent the Agents panel shows: stop it, copy what it said,
            // or give the panel the whole window.
            .on_action(cx.listener(|this, _: &StopShownAgent, _, cx| {
                this.state.update(cx, |s, cx| {
                    if let Some(id) = s.selected_agent_id().map(str::to_string) {
                        s.stop_agent(&id, cx);
                    }
                })
            }))
            .on_action(cx.listener(|this, _: &CopyAgentOutput, _, cx| {
                this.state.update(cx, |s, cx| {
                    if let Some(id) = s.selected_agent_id().map(str::to_string) {
                        s.copy_agent_output(&id, cx);
                    }
                })
            }))
            .on_action(cx.listener(|this, _: &TogglePanelFull, window, cx| {
                let full = this.state.update(cx, |s, cx| {
                    if !matches!(
                        s.panel,
                        Some(crate::state::PanelTab::Agents | crate::state::PanelTab::Browser)
                    ) {
                        s.show_panel(crate::state::PanelTab::Agents, cx);
                    }
                    s.toggle_panel_full(cx);
                    s.panel_full
                });
                // Full view hides the composer: the keyboard stays with the
                // workspace, so its shortcuts (this one too) keep working.
                if full {
                    window.focus(&this.focus, cx);
                } else {
                    this.focus_composer(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &EditQueued, window, cx| {
                this.state.update(cx, |s, cx| s.edit_last_queued(cx));
                window.dispatch_action(Box::new(FocusComposer), cx);
            }))
            .on_action(cx.listener(|this, _: &RemoveQueued, _, cx| {
                this.state.update(cx, |s, cx| s.remove_all_queued(cx))
            }))
            .on_action(cx.listener(|this, _: &StopReply, window, cx| {
                let (palette, picker) = {
                    let s = this.state.read(cx);
                    (s.palette_open, s.picker_open)
                };
                this.state.update(cx, |s, cx| {
                    // Esc closes what is open, the newest first, before it stops a reply.
                    if s.ui_toggles.contains(AGENT_JUMPER) {
                        s.ui_toggles.remove(AGENT_JUMPER);
                        cx.notify();
                    } else if s.presenting {
                        s.set_presenting(false, cx);
                    } else if s.design_menu.is_some() {
                        s.design_menu_to(None, cx);
                    } else if s.design_pick.is_some() {
                        s.design_cancel_pick(cx);
                    } else if s.design_tool.is_some() {
                        s.design_set_tool(None, cx);
                    } else if s.design_select {
                        s.design_set_select(false, cx);
                    } else if s.map_open {
                        s.toggle_map(cx);
                    } else if s.command_modal.is_some() {
                        s.command_modal = None;
                        cx.notify();
                    } else if s.close_top_overlay(cx).is_some() {
                        // The newest floating layer only (`overlay.rs`): the
                        // palette, the inbox, Tasks, a menu, the model menu.
                    } else if let Some((chat, msg)) = s.versions_open {
                        s.toggle_versions(chat, msg, cx);
                    } else if s.find.is_some() && !s.busy() {
                        s.close_find(cx);
                    } else if s.doc_finding {
                        // The find bar first, then the file.
                        s.toggle_doc_find(cx);
                    } else if s.panel_full
                        && matches!(
                            s.panel,
                            Some(crate::state::PanelTab::Agents | crate::state::PanelTab::Browser)
                        )
                    {
                        s.panel_full = false;
                        cx.notify();
                    } else if s.doc_full && s.doc.is_some() {
                        s.doc_full = false;
                        cx.notify();
                    } else if s.doc.is_some() && !s.busy() {
                        s.close_doc(cx);
                    } else if s.command_draft.is_some() {
                        // Editing a waiting command: Esc puts it back.
                        s.cancel_command_edit(cx);
                    } else if s.answer_waiting(crate::state::Verdict::Denied, cx) {
                        // A tool waiting on you: Esc denies it (its card's key).
                    } else {
                        s.stop(cx);
                    }
                });
                // The palette closed: the keyboard goes back where it was.
                if palette && !this.state.read(cx).palette_open {
                    this.palette.update(cx, |p, cx| p.dismiss(window, cx));
                } else if picker && !this.state.read(cx).picker_open {
                    this.focus_composer(window, cx);
                }
                this.keep_keys_in_view(window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenSettings, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.open_settings(crate::state::SettingsTab::General, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &OpenSlashCommands, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.open_settings(crate::state::SettingsTab::Commands, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &OpenAgents, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.open_settings(crate::state::SettingsTab::Agents, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &OpenSkills, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.open_settings(crate::state::SettingsTab::Skills, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &InstallSkill, _, cx| {
                this.state.update(cx, |s, cx| s.install_skill(cx))
            }))
            .on_action(cx.listener(|this, _: &OpenMarketplaces, _, cx| {
                this.state.update(cx, |s, cx| s.open_marketplaces(cx))
            }))
            .on_action(cx.listener(|this, _: &OpenHooks, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.open_settings(crate::state::SettingsTab::Hooks, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &OpenPlugins, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.open_settings(crate::state::SettingsTab::Plugins, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &OpenMcpServers, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.open_settings(crate::state::SettingsTab::Mcp, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &OpenPermissions, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.open_settings(crate::state::SettingsTab::Permissions, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &OpenProfiles, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.open_settings(crate::state::SettingsTab::Profiles, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &OpenGuide, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.open_settings(crate::state::SettingsTab::Guide, cx)
                })
            }))
            .on_action(cx.listener(|this, _: &CopyLastReply, _, cx| {
                let reply = this.state.read(cx).last_reply();
                this.state.update(cx, |s, cx| match reply {
                    Some(text) => {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                        s.show_toast("Copied the last reply.", cx);
                    }
                    None => s.show_toast("No reply to copy yet.", cx),
                });
            }))
            .on_action(cx.listener(|this, _: &ChangeName, window, cx| {
                this.state.update(cx, |s, cx| {
                    s.onboarding = true;
                    s.palette_open = false;
                    cx.notify();
                });
                this.onboarding.update(cx, |o, cx| o.open(window, cx));
            }))
            .on_action(cx.listener(|this, _: &ChangeAvatar, window, cx| {
                this.state.update(cx, |s, cx| {
                    s.onboarding = true;
                    s.palette_open = false;
                    cx.notify();
                });
                this.onboarding
                    .update(cx, |o, cx| o.open_avatar(window, cx));
            }))
            .on_action(cx.listener(|this, _: &OpenProjects, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.screen = Screen::Projects;
                    s.palette_open = false;
                    s.switcher_open = false;
                    cx.notify();
                })
            }))
            .on_action(cx.listener(|this, _: &NextLanguage, _, cx| {
                let l = super::command_palette::use_next_language(cx);
                this.state.update(cx, |s, cx| {
                    s.show_toast(format!("{}: {}", crate::i18n::tr("Language"), l.name()), cx)
                })
            }))
            .on_action(
                cx.listener(|this, _: &NextPet, _, cx| {
                    this.state.update(cx, |s, cx| s.next_pet(cx))
                }),
            )
            .on_action(
                cx.listener(|this, _: &HidePet, _, cx| {
                    this.state.update(cx, |s, cx| s.hide_pet(cx))
                }),
            )
            .on_action(cx.listener(|this, _: &OpenDesign, _, cx| {
                this.state.update(cx, |s, cx| s.open_design_home(cx))
            }))
            .on_action(cx.listener(|this, _: &OpenRules, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.screen = Screen::Rules;
                    s.palette_open = false;
                    s.picker_open = false;
                    cx.notify();
                });
                this.rules.update(cx, |r, cx| r.reload(cx));
            }))
            .on_action(cx.listener(|this, _: &EndpointGuide, _, cx| {
                this.state.update(cx, |s, cx| s.add_endpoint(cx))
            }))
            .on_action(cx.listener(|this, _: &OpenEndpointsFile, _, cx| {
                this.state.update(cx, |s, cx| s.open_endpoints_file(cx))
            }))
            .on_action(cx.listener(|this, _: &ToggleFind, window, cx| {
                if this.current_chat(cx).is_some() {
                    this.find.update(cx, |f, cx| f.open(window, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleTasks, _, cx| {
                this.state.update(cx, |s, cx| s.toggle_tasks(cx))
            }))
            // With the inbox open the keys answer its highlighted row, from
            // any chat; otherwise the open chat's card.
            .on_action(cx.listener(|this, _: &AllowWaiting, _, cx| {
                this.state.update(cx, |s, cx| {
                    if !(s.approvals_open && s.inbox_answer(crate::state::AskAnswer::Allow, cx)) {
                        s.answer_waiting(crate::state::Verdict::Allowed, cx);
                    }
                });
            }))
            .on_action(cx.listener(|this, _: &InboxNext, _, cx| {
                if this.state.read(cx).approvals_open {
                    this.state.update(cx, |s, cx| s.inbox_move(1, cx));
                } else {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &InboxPrevious, _, cx| {
                if this.state.read(cx).approvals_open {
                    this.state.update(cx, |s, cx| s.inbox_move(-1, cx));
                } else {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &InboxOpen, _, cx| {
                let focused = {
                    let s = this.state.read(cx);
                    s.approvals_open.then(|| s.inbox_focused()).flatten()
                };
                match focused {
                    Some((_, ask)) => this.state.update(cx, |s, cx| s.open_ask(&ask, cx)),
                    None => cx.propagate(),
                }
            }))
            .on_action(cx.listener(|this, _: &AlwaysAllowWaiting, _, cx| {
                this.state.update(cx, |s, cx| {
                    s.answer_waiting(crate::state::Verdict::AllowedAlways, cx)
                });
            }))
            .on_action(cx.listener(|this, _: &AllowWaitingForChat, _, cx| {
                this.state.update(cx, |s, cx| {
                    if !(s.approvals_open && s.inbox_answer(crate::state::AskAnswer::AllowChat, cx)) {
                        s.answer_waiting(crate::state::Verdict::AllowedChat, cx);
                    }
                });
            }))
            .on_action(cx.listener(|this, _: &EditWaitingCommand, _, cx| {
                this.state.update(cx, |s, cx| {
                    if s.waiting_command().is_some() {
                        s.edit_command(cx);
                    }
                });
            }))
            .on_action(cx.listener(|this, _: &DenyWaiting, _, cx| {
                this.state.update(cx, |s, cx| {
                    if !(s.approvals_open && s.inbox_answer(crate::state::AskAnswer::Deny, cx)) {
                        s.answer_waiting(crate::state::Verdict::Denied, cx);
                    }
                });
            }))
            // The one-key answers (Y, A, N): as the actions, unless the key
            // came straight after another typed letter (a word, not an answer).
            .on_action(cx.listener(|this, _: &AllowWaitingKey, window, cx| {
                if !this.typing() {
                    window.dispatch_action(Box::new(AllowWaiting), cx);
                }
            }))
            .on_action(cx.listener(|this, _: &AlwaysAllowWaitingKey, window, cx| {
                if !this.typing() {
                    window.dispatch_action(Box::new(AlwaysAllowWaiting), cx);
                }
            }))
            .on_action(cx.listener(|this, _: &AllowWaitingForChatKey, window, cx| {
                if !this.typing() {
                    window.dispatch_action(Box::new(AllowWaitingForChat), cx);
                }
            }))
            .on_action(cx.listener(|this, _: &EditWaitingCommandKey, window, cx| {
                if !this.typing() {
                    window.dispatch_action(Box::new(EditWaitingCommand), cx);
                }
            }))
            .on_action(cx.listener(|this, _: &DenyWaitingKey, window, cx| {
                if !this.typing() {
                    window.dispatch_action(Box::new(DenyWaiting), cx);
                }
            }))
            .on_action(cx.listener(|this, _: &SendReviewComments, _, cx| {
                this.state.update(cx, |s, cx| s.send_comments(cx))
            }))
            .on_action(cx.listener(|this, _: &ShowBoard, _, cx| {
                this.state.update(cx, |s, cx| s.toggle_board(cx))
            }))
            .on_action(cx.listener(|this, _: &ShowApprovals, _, cx| {
                this.state.update(cx, |s, cx| s.toggle_approvals(cx))
            }))
            .on_action(cx.listener(|this, _: &ExportChatJson, _, cx| {
                if let Some(id) = this.current_chat(cx) {
                    this.state.update(cx, |s, cx| s.export_chat_json(id, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &ShareChat, _, cx| {
                if let Some(id) = this.current_chat(cx) {
                    this.state.update(cx, |s, cx| s.share_chat(id, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &ShowContext, _, cx| {
                this.state.update(cx, |s, cx| s.toggle_context(cx))
            }))
            .on_action(cx.listener(|this, _: &AttachFiles, _, cx| {
                super::attachments::pick(this.state.clone(), cx)
            }))
            // Text selected in the transcript (`select.rs`): a press
            // anywhere clears it (a paragraph pressed starts a new one), and
            // Ctrl+C copies it, before the focused box sees the key.
            .capture_any_mouse_down(|_, window, _| {
                if super::select::clear() {
                    window.refresh();
                }
            })
            .capture_key_down(|ev: &gpui::KeyDownEvent, _, cx| {
                let k = &ev.keystroke;
                if k.key == "c" && k.modifiers.secondary() && !k.modifiers.shift && !k.modifiers.alt
                {
                    if let Some(text) = super::select::selected_text() {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                        cx.stop_propagation();
                    }
                }
            })
            .on_action(cx.listener(|this, _: &GoBack, _, cx| {
                this.state.update(cx, |s, cx| s.step_place(false, cx))
            }))
            .on_action(cx.listener(|this, _: &GoForward, _, cx| {
                this.state.update(cx, |s, cx| s.step_place(true, cx))
            }))
            .on_action(cx.listener(|this, _: &JumpToLatest, _, cx| {
                this.chat.update(cx, |c, cx| c.jump_to_latest(cx))
            }))
            .on_action(cx.listener(|this, _: &ShowShortcuts, _, cx| {
                this.state.update(cx, |s, cx| {
                    if !s.shortcuts_open {
                        s.open_overlay(crate::overlay::Overlay::Shortcuts);
                    }
                    s.shortcuts_open = !s.shortcuts_open;
                    cx.notify();
                })
            }))
            .on_action(cx.listener(|this, _: &super::FirstCell, _, cx| {
                this.state.update(cx, |s, cx| s.jump_sheet_cell(false, false, cx));
                let pick = this.state.read(cx).doc_pick;
                this.sheet_editor.read(cx).nav.reveal(pick);
            }))
            .on_action(cx.listener(|this, _: &super::LastCell, _, cx| {
                this.state.update(cx, |s, cx| s.jump_sheet_cell(true, false, cx));
                let pick = this.state.read(cx).doc_pick;
                this.sheet_editor.read(cx).nav.reveal(pick);
            }))
            .on_action(cx.listener(|this, _: &super::SelectToFirstCell, _, cx| {
                this.state.update(cx, |s, cx| s.jump_sheet_cell(false, true, cx));
                let pick = this.state.read(cx).doc_pick;
                this.sheet_editor.read(cx).nav.reveal(pick);
            }))
            .on_action(cx.listener(|this, _: &super::SelectToLastCell, _, cx| {
                this.state.update(cx, |s, cx| s.jump_sheet_cell(true, true, cx));
                let pick = this.state.read(cx).doc_pick;
                this.sheet_editor.read(cx).nav.reveal(pick);
            }))
            .on_action(cx.listener(|this, _: &super::CancelCellEdit, _, cx| {
                this.state.update(cx, |s, cx| s.cancel_cell_edit(cx))
            }))
            .on_action(cx.listener(|this, _: &super::EditCell, _, cx| {
                this.state.update(cx, |s, cx| s.edit_picked_cell(cx))
            }))
            .on_action(cx.listener(|this, _: &RenameChat, _, cx| {
                if let Some(id) = this.current_chat(cx) {
                    this.state.update(cx, |s, cx| s.start_rename(id, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &DuplicateChat, _, cx| {
                if let Some(id) = this.current_chat(cx) {
                    this.state.update(cx, |s, cx| s.duplicate_chat(id, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &ExportChat, _, cx| {
                if let Some(id) = this.current_chat(cx) {
                    this.state.update(cx, |s, cx| s.export_chat(id, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &DeleteChat, _, cx| {
                if let Some(id) = this.current_chat(cx) {
                    this.state.update(cx, |s, cx| s.ask_delete(id, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &ArchiveChat, _, cx| {
                if let Some(id) = this.current_chat(cx) {
                    this.state.update(cx, |s, cx| s.toggle_archive(id, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleDetailedView, _, cx| {
                if let Some(id) = this.current_chat(cx) {
                    this.state.update(cx, |s, cx| {
                        let on = s.chats.iter().any(|c| c.id == id && c.detailed);
                        s.set_detailed(id, !on, cx)
                    });
                }
            }))
            .on_action(cx.listener(|this, _: &ContinueInNewChat, _, cx| {
                if let Some(id) = this.current_chat(cx) {
                    this.state
                        .update(cx, |s, cx| s.continue_in_new_chat(id, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &CopyChatMarkdown, _, cx| {
                if let Some(id) = this.current_chat(cx) {
                    this.state.update(cx, |s, cx| s.copy_chat_markdown(id, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &OpenInVsCode, _, cx| {
                if let Some(id) = this.current_chat(cx) {
                    this.state.update(cx, |s, cx| s.open_chat_in_vscode(id, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &ToggleChatWorktree, _, cx| {
                this.state.update(cx, |s, cx| s.toggle_worktree_next(cx))
            }))
            .on_action(cx.listener(|this, _: &RemoveChatWorktree, _, cx| {
                if let Some(id) = this.current_chat(cx) {
                    this.state.update(cx, |s, cx| s.ask_remove_worktree(id, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &CommitWorktree, _, cx| {
                if let Some(id) = this.current_chat(cx) {
                    this.state.update(cx, |s, cx| s.ask_commit_worktree(id, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &PushWorktree, _, cx| {
                if let Some(id) = this.current_chat(cx) {
                    this.state.update(cx, |s, cx| s.push_worktree(id, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &OpenWorktreePr, _, cx| {
                if let Some(id) = this.current_chat(cx) {
                    this.state.update(cx, |s, cx| s.open_worktree_pr(id, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &MergeWorktree, _, cx| {
                if let Some(id) = this.current_chat(cx) {
                    this.state.update(cx, |s, cx| s.ask_merge_worktree(id, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &OpenChatFolder, _, cx| {
                if let Some(id) = this.current_chat(cx) {
                    this.state.update(cx, |s, cx| s.open_chat_folder(id, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &RegenerateReply, _, cx| {
                this.state.update(cx, |s, cx| s.regenerate_last(cx))
            }))
            .on_action(cx.listener(|this, _: &ContinueReply, _, cx| {
                this.state.update(cx, |s, cx| s.continue_reply(cx))
            }))
            .on_action(
                cx.listener(|this, _: &ToggleTerminal, window, cx| {
                    this.toggle_terminal(window, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &NewTerminal, window, cx| this.new_terminal(window, cx)),
            )
            .on_action(cx.listener(|this, _: &FocusTerminal, window, cx| {
                if this.state.read(cx).terminal_open && this.terminal.read(cx).has_tabs() {
                    this.terminal.update(cx, |d, cx| d.focus(window, cx));
                } else {
                    this.state.update(cx, |s, _| s.terminal_open = false);
                    this.toggle_terminal(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ShowAgentOutput, window, cx| {
                let feed = this.state.update(cx, |s, _| s.take_agent_feed());
                let Some(feed) = feed else {
                    this.state
                        .update(cx, |s, cx| s.show_toast("No command in this chat yet.", cx));
                    return;
                };
                this.state.update(cx, |s, cx| {
                    s.terminal_open = true;
                    s.save_window();
                    cx.notify();
                });
                this.terminal
                    .update(cx, |d, cx| d.show_feed(feed, window, cx));
            }))
            .on_action(cx.listener(|this, _: &ClearTerminal, _, cx| {
                this.terminal.update(cx, |d, cx| d.clear(cx))
            }))
            .on_action(cx.listener(|this, _: &KillTerminal, _, cx| {
                this.terminal.update(cx, |d, cx| d.kill(cx))
            }))
            .on_action(cx.listener(|this, _: &OpenAppSettings, _, cx| {
                this.state.update(cx, |s, cx| s.open_app_settings(cx))
            }))
            .on_mouse_move(cx.listener(|this, ev: &gpui::MouseMoveEvent, window, cx| {
                let compact = is_compact(window, cx.theme());
                let (term_drag, panel_drag, below_drag, sidebar_w, terminal_open) = {
                    let s = this.state.read(cx);
                    (
                        s.terminal_resizing,
                        s.panel_resizing,
                        s.below_resizing,
                        sidebar_room(s, compact, cx.theme()).1,
                        s.terminal_open,
                    )
                };
                if !term_drag && !panel_drag && !below_drag {
                    return;
                }
                // A drag lasts while the button is held: a release that went
                // elsewhere (the screen changed under the press) ends it here,
                // so the panel never follows a pointer that isn't dragging.
                if ev.pressed_button != Some(gpui::MouseButton::Left) {
                    this.state.update(cx, |s, cx| {
                        s.terminal_resizing = false;
                        s.panel_resizing = false;
                        s.below_resizing = false;
                        s.save_window();
                        cx.notify();
                    });
                    return;
                }
                let vw = f32::from(window.viewport_size().width);
                if term_drag {
                    let share = ((vw - f32::from(ev.position.x)) / vw).clamp(0.05, 0.6);
                    this.state.update(cx, |s, cx| {
                        s.terminal_share = share;
                        cx.notify();
                    });
                } else if panel_drag {
                    let dock_used = if terminal_open {
                        this.dock_want(window, cx)
                    } else {
                        0.
                    };
                    let after_dock = (vw - sidebar_w - dock_used).max(1.);
                    let right_edge = vw - dock_used;
                    let share =
                        ((right_edge - f32::from(ev.position.x)) / after_dock).clamp(0.25, 0.72);
                    this.state.update(cx, |s, cx| {
                        s.panel_share = Some(share);
                        cx.notify();
                    });
                } else if below_drag {
                    let t = cx.theme();
                    let vh = f32::from(window.viewport_size().height);
                    let stage_bottom = vh - f32::from(t.size.statusbar);
                    let stage = (stage_bottom - f32::from(t.size.titlebar)).max(1.);
                    let share = ((stage_bottom - f32::from(ev.position.y)) / stage).clamp(0.2, 0.75);
                    this.state.update(cx, |s, cx| {
                        s.below_share = share;
                        cx.notify();
                    });
                }
            }))
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.state.update(cx, |s, cx| {
                        if s.terminal_resizing || s.panel_resizing || s.below_resizing {
                            s.terminal_resizing = false;
                            s.panel_resizing = false;
                            s.below_resizing = false;
                            s.save_window();
                            cx.notify();
                        }
                    })
                }),
            )
            .on_action(cx.listener(|_, _: &Quit, _, cx| cx.quit()))
            .when(!presenting, |d| d.child(self.title_bar(bar, window, cx)))
            .children(super::status_bar::banner(
                self.state.read(cx),
                self.state.clone(),
                &t,
            ))
            .when(onboarding, |d| d.child(self.onboarding.clone()))
            // Presenting: the page alone fills the window.
            .when(!onboarding && presenting, |d| {
                d.child(div().flex_1().min_h_0().flex().child(self.browser.clone()))
            })
            .when(!onboarding && !presenting, |d| {
                d.child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .bg(t.extra.pane)
                        .map(|d| {
                            // It slides out of its rail, and folds back into it.
                            if sidebar_open {
                                d.child(super::motion::sidebar_slide(
                                    self.sidebar.clone().into_any_element(),
                                    t.size.rail,
                                    t.size.sidebar,
                                    "sidebar-open",
                                    &t,
                                ))
                            } else {
                                d.child(super::motion::sidebar_slide(
                                    super::sidebar::rail(&t, screen, &self.state)
                                        .into_any_element(),
                                    t.size.sidebar,
                                    t.size.rail,
                                    "sidebar-close",
                                    &t,
                                ))
                            }
                        })
                        .child(
                            sheet
                                .relative()
                                .child(super::motion::screen_in(main, screen_key, &t))
                                .when(screen == Screen::Chat, |m| m.child(self.pet.clone())),
                        )
                        .when(terminal_open, |d| d.child(dock)),
                )
                .child(super::status_bar::render(
                    self.state.read(cx),
                    self.state.clone(),
                    self.remote_picker.clone(),
                    &t,
                ))
            })
            // Where the link under the pointer goes, over the status bar.
            .children(super::markdown::address_bubble(&t))
            .when(palette_f.is_some(), |d| d.child(self.palette.clone()))
            .child(self.side.clone())
            .child(self.settings.clone())
            .children(
                map_f.map(|(_, leaving)| super::project_map::render(&t, &self.state, leaving, cx)),
            )
            .children(
                shortcuts_f.map(|(_, leaving)| super::shortcuts::render(&t, &self.state, leaving)),
            )
            .children(command_modal_f.map(|(modal, leaving)| {
                super::command_modal::render(&t, &self.state, &modal, window, leaving, cx)
            }))
            .children(self.chat_menu(chat_f, window, cx))
            .children(self.title_menu(title_f, window, cx))
            // Under the confirm's scrim, which it can raise.
            // The corner cards: a crash last time, an update.
            .child(
                div()
                    .absolute()
                    .bottom(t.size.statusbar + t.space.md)
                    .right(t.space.lg)
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap(t.space.md)
                    .children(super::crash_card::render(&t, &self.state, cx))
                    .children(super::update_card::render(&t, &self.state, cx)),
            )
            .child(self.announcer.clone())
            .child(self.report.clone())
            .child(self.confirm.clone())
            .child(self.attachment_editor.clone())
            .child(self.askpass.clone())
            .child(self.commit_sheet.clone())
            .children(self.toast(toast_f, cx))
            // The opening over everything; a key or a click skips it.
            .when_some(self.intro, |d, since| {
                d.capture_key_down(cx.listener(|w, _: &gpui::KeyDownEvent, _, cx| {
                    if w.intro.take().is_some() {
                        cx.stop_propagation();
                        cx.notify();
                    }
                }))
                .capture_any_mouse_down(cx.listener(|w, _: &gpui::MouseDownEvent, _, cx| {
                    if w.intro.take().is_some() {
                        cx.stop_propagation();
                        cx.notify();
                    }
                }))
                .child(super::intro::render(&t, since, window.viewport_size()))
            })
            // The agents panel or the command window still writing text in
            // (built above, so its clock has stepped): draw the next frame.
            .map(|d| {
                if super::reveal::live_where(super::reveal::panel_key) {
                    window.request_animation_frame();
                }
                d
            })
            .into_any_element()
    }
}

/// What each window the workspace draws last showed, so it can leave.
#[derive(Default)]
struct Presences {
    palette: super::motion::Presence<()>,
    shortcuts: super::motion::Presence<()>,
    command_modal: super::motion::Presence<crate::state::CommandModal>,
    map: super::motion::Presence<()>,
    title: super::motion::Presence<(TitleMenu, gpui::Point<gpui::Pixels>)>,
    chat: super::motion::Presence<usize>,
    toast: super::motion::Presence<SharedString>,
    dock: super::motion::Presence<()>,
    switcher: super::motion::Presence<()>,
    tasks: super::motion::Presence<()>,
    approvals: super::motion::Presence<()>,
    side: super::motion::Presence<(
        Option<crate::state::FileRef>,
        Option<crate::state::PanelTab>,
    )>,
    doc_full: super::motion::Tween,
    /// The side panel narrowing to its tabs' one width and back to a file's.
    session_w: super::motion::Tween,
    /// A file pushed over the Files tab's list, and pulled back.
    push: super::motion::Push<crate::state::FileRef>,
}

/// The title bar's popovers: Some(leaving) while each shows or leaves.
#[derive(Clone, Copy, Default)]
struct BarFrames {
    switcher: Option<bool>,
    tasks: Option<bool>,
    approvals: Option<bool>,
    /// How the side panel moves as it opens, and as it closes, where it
    /// sits now: its toggle's icon follows the same move.
    panel_moves: (super::motion::BarMove, super::motion::BarMove),
}

/// A window to draw (its key), and whether it is leaving.
type Frame<K> = Option<(K, bool)>;

impl Workspace {
    /// A small menu: the title bar's Share or ⋮, the sidebar's More or your name.
    fn title_menu(
        &self,
        frame: Frame<(TitleMenu, gpui::Point<gpui::Pixels>)>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let t = cx.theme().clone();
        let s = self.state.read(cx);
        let ((which, at), leaving) = frame?;
        let chat = s.current;
        let close = self.state.clone();
        // The title bar's open under their button, right edges level; the
        // sidebar's where they were asked for, your name's rising from it.
        let (at, corner) = match which {
            TitleMenu::Share => (
                gpui::point(
                    at.x - t.size.menu_width + t.space.lg,
                    t.size.titlebar - px(2.),
                ),
                gpui::Anchor::TopLeft,
            ),
            TitleMenu::Account => (at, gpui::Anchor::BottomLeft),
        };
        Some(
            gpui::deferred(
                gpui::anchored()
                    .anchor(corner)
                    .position(at)
                    .snap_to_window_with_margin(t.space.sm)
                    .child(
                        div()
                            .when(!leaving, |d| {
                                d.on_mouse_down_out(move |ev, _, cx| {
                                    close.update(cx, |s, cx| {
                                        s.dismiss_title_menu(which, ev.position, cx)
                                    })
                                })
                            })
                            .child(super::motion::unfold(
                                div().child(super::title_menus::render(
                                    &t,
                                    &self.state,
                                    which,
                                    chat,
                                    window,
                                )),
                                &format!("title-menu-{which:?}"),
                                which == TitleMenu::Account,
                                leaving,
                                &t,
                            )),
                    ),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }

    /// The open chat menu, anchored where it was asked for (under the
    /// title bar's chat name, or at a sidebar row), over everything.
    fn chat_menu(
        &self,
        frame: Frame<usize>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let t = cx.theme().clone();
        let s = self.state.read(cx);
        let (id, leaving) = frame?;
        let c = s.chats.iter().find(|c| c.id == id)?;
        let info = super::chat_menu::MenuChat {
            id: c.id,
            pinned: c.pinned,
            archived: c.archived,
            detailed: c.detailed,
            remote: s.chat_remote(c.id).is_some(),
            worktree: c.worktree.is_some(),
        };
        let targets = if s.chat_sub == Some(crate::state::ChatSub::Move) {
            s.move_targets(c.id)
        } else {
            vec![]
        };
        let close = self.state.clone();
        Some(
            gpui::deferred(
                gpui::anchored()
                    .position(s.chat_menu_at)
                    .snap_to_window_with_margin(t.space.sm)
                    .child(
                        div()
                            .when(!leaving, |d| {
                                d.on_mouse_down_out(move |_, _, cx| {
                                    close.update(cx, |s, cx| s.open_chat_menu(None, cx))
                                })
                            })
                            .child(super::motion::unfold(
                                div().child(super::chat_menu::render(
                                    &t,
                                    &self.state,
                                    info,
                                    s.chat_sub,
                                    targets,
                                    window,
                                )),
                                &format!("chat-menu-{id}"),
                                false,
                                leaving,
                                &t,
                            )),
                    ),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }
}

/// Under this width the chat column is narrow: the composer's tray goes to
/// icons, the welcome's artifact cards to two a row.
pub const NARROW_CHAT: f32 = 600.;

/// At or under `Sizes::compact_window` the sidebar folds to its rail and
/// the Session panel steps aside, so the chat keeps its room.
/// A key that types a character into a text box: printable, not a
/// control code (Enter, Escape and Backspace carry those).
fn typed_char(c: &str) -> bool {
    !c.is_empty() && c.chars().all(|ch| !ch.is_control())
}

fn is_compact(window: &Window, t: &crate::theme::Theme) -> bool {
    window.viewport_size().width <= t.size.compact_window
}

/// Whether the sidebar shows, and the width it (or its rail) takes: in a
/// compact window it folds to its rail unless Ctrl+B (or a click on the
/// rail) asked for it. The rail always stays, so the way around the app is
/// never hidden in a window that isn't full screen.
fn sidebar_room(s: &crate::state::AppState, compact: bool, t: &crate::theme::Theme) -> (bool, f32) {
    let open = if compact { s.compact_sidebar } else { s.sidebar_open };
    let w = if open {
        f32::from(t.size.sidebar)
    } else {
        f32::from(t.size.rail)
    };
    (open, w)
}

/// The widths of the side panel and the dock, each given as (wanted,
/// narrowest) when it is open, in `avail` beside the sidebar. Each gets what
/// it wants while the chat keeps `chat_min`; past that the panel gives way
/// first, then the dock, neither below its narrowest.
fn share_out(
    avail: f32,
    panel: Option<(f32, f32)>,
    dock: Option<(f32, f32)>,
    chat_min: f32,
) -> (f32, f32) {
    let (mut p, p_min) = panel.unwrap_or((0., 0.));
    let (mut d, d_min) = dock.unwrap_or((0., 0.));
    let over = p + d + chat_min - avail;
    if over > 0. {
        let from_panel = over.min((p - p_min).max(0.));
        p -= from_panel;
        d -= (over - from_panel).min((d - d_min).max(0.));
    }
    (p, d)
}

/// How far above its place the dot after your name starts, as a share of
/// its own size, before it drops in.
const DOT_DROP: f32 = 3.2;
/// The drop, then the pulse: a status light breathing, nothing louder.
const DOT_DROP_MS: u64 = 900;
const DOT_PULSE_MS: u64 = 2600;

/// The home screen's welcome: KodAct's mark in quiet grey, fading into the
/// page; under it a short lead ("Welcome back,") in muted text; then your
/// name, large, ended by the burgundy dot, the one colour on the page.
/// The dot drops into place as the page opens, then pulses softly like a
/// status light; under reduced motion it simply sits there. While the
/// app's opening plays (`welcome`), the dot is the opening's: this one
/// stays hidden and notes its place, and the lead and the name rise in
/// on the opening's clock.
fn welcome_hero(
    lead: &str,
    name: &str,
    split: bool,
    welcome: super::intro::Welcome,
    t: &crate::theme::Theme,
) -> impl IntoElement {
    use super::intro::Welcome;
    let k = if split { 0.78 } else { 1. };
    let mark_size = (f32::from(t.size.mark_home) * 1.25 * k).round();
    // A long name steps down to the heading's size, so it stays on one line.
    let name_size = if split {
        f32::from(t.size.greeting)
    } else if name.chars().count() > 14 {
        f32::from(t.size.home_heading)
    } else {
        f32::from(t.size.home_name)
    };
    let dot = (name_size * 0.22).round();
    let reduced = super::motion::reduced_motion();
    let accent = t.extra.accent;

    // The mark: every stroke one grey, a little lighter than the page, with
    // the page's own colour washing over its lower part so it fades out.
    let canvas = t.colors.canvas;
    let quiet = quiet_grey(canvas, t.colors.text_strong);
    let mark = div()
        .relative()
        .flex_none()
        .size(px(mark_size))
        .child(super::logo(mark_size).quiet(quiet))
        .when(matches!(welcome, Welcome::Opening(_)), |d| d.child(super::intro::origin()))
        .child(
            div().absolute().top_0().left_0().size_full().bg(gpui::linear_gradient(
                180.,
                gpui::linear_color_stop(canvas.opacity(0.), 0.15),
                gpui::linear_color_stop(canvas.opacity(0.8), 1.),
            )),
        );

    // The dot: a small lit sphere (`art.rs`), the opening's own; it drops
    // in, then breathes a soft ring of its own colour.
    let light = div()
        .flex_none()
        .size(px(dot))
        .rounded_full()
        .child(super::art::Art::Sphere.image(t).size_full());
    let light = if reduced {
        light.into_any_element()
    } else {
        light
            .with_animation(
                "welcome-dot-pulse",
                Animation::new(Duration::from_millis(DOT_PULSE_MS))
                    .repeat_synced()
                    .with_max_fps(30.),
                move |d, k| {
                    let breath = (k * std::f32::consts::TAU).sin().max(0.);
                    d.shadow(vec![gpui::BoxShadow {
                        color: accent.opacity(0.16 * breath),
                        offset: gpui::point(px(0.), px(0.)),
                        blur_radius: px(dot * 0.5 * breath),
                        spread_radius: px(dot * 0.4 * breath),
                        inset: false,
                    }])
                },
            )
            .into_any_element()
    };
    let drop_from = dot * DOT_DROP;
    let opening = match welcome {
        Welcome::Opening(since) => Some(since),
        _ => None,
    };
    let dot_slot = div()
        .flex_none()
        .relative()
        // On the name's baseline: its line box keeps room under the
        // letters for descenders, and the dot sits on the letters.
        .mb(px(name_size * 0.2))
        .child(div().opacity(if opening.is_some() { 0. } else { 1. }).child(light))
        .when(opening.is_some(), |d| d.child(super::intro::place()));
    let dot_slot = if reduced || welcome != Welcome::Own {
        dot_slot.into_any_element()
    } else {
        dot_slot
            .with_animation(
                "welcome-dot-drop",
                Animation::new(Duration::from_millis(DOT_DROP_MS)).with_easing(dot_landing),
                move |d, k| d.top(px(-drop_from * (1. - k))).opacity(k.clamp(0., 1.) * 3.),
            )
            .into_any_element()
    };

    // While the opening plays, line `i` rises into place on its clock.
    let rising = move |el: gpui::Div, i: usize| -> gpui::AnyElement {
        let Some(since) = opening else {
            return el.into_any_element();
        };
        let t2 = t.clone();
        let left = super::intro::total_ms(t).saturating_sub(since.elapsed().as_millis() as u64).max(1);
        el.relative()
            .with_animation(
                SharedString::from(format!("welcome-rise-{i}")),
                Animation::new(Duration::from_millis(left)),
                move |d, _| {
                    let k = super::intro::rise_at(&t2, super::intro::elapsed_ms(since), i);
                    d.top(px(super::intro::RISE * (1. - k))).opacity(k)
                },
            )
            .into_any_element()
    };

    div()
        .id("greeting")
        .role(gpui::accesskit::Role::Heading)
        .aria_label(SharedString::from(format!("{lead} {name}.")))
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .child(mark)
        .child(rising(
            div()
                .mt(if split { t.space.md } else { t.space.loose })
                .text_size(if split { t.text.subheading } else { t.text.heading_sm })
                .text_color(t.colors.text_muted)
                .line_height(gpui::relative(1.2))
                .whitespace_nowrap()
                .child(lead.to_string()),
            0,
        ))
        .child(
            div()
                .mt(t.space.xs)
                .max_w_full()
                .flex()
                .items_end()
                .gap(px((name_size * 0.08).round()))
                .child(rising(
                    div()
                        .min_w_0()
                        .font_family(t.font_display.clone())
                        .font_weight(t.display_weight)
                        .text_size(px(name_size))
                        .text_color(t.colors.text_strong)
                        .line_height(gpui::relative(1.15))
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(name.to_string()),
                    1,
                ))
                .child(dot_slot),
        )
}

/// The mark's grey: a little of the ink over the page, so on black it's a
/// dark grey and on white a pale one, never a colour.
fn quiet_grey(canvas: gpui::Hsla, ink: gpui::Hsla) -> gpui::Hsla {
    let (a, b) = (canvas.to_rgb(), ink.to_rgb());
    let k = 0.3;
    gpui::Rgba {
        r: a.r + (b.r - a.r) * k,
        g: a.g + (b.g - a.g) * k,
        b: a.b + (b.b - a.b) * k,
        a: 1.,
    }
    .into()
}

/// The dot's fall: quick, a touch past its place, and settled.
fn dot_landing(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    if t < 0.6 {
        let u = t / 0.6;
        1.05 * (1. - (1. - u).powi(3))
    } else {
        let u = (t - 0.6) / 0.4;
        1.05 - 0.05 * (1. - (1. - u).powi(2))
    }
}

/// The project switcher's menu: every project, then All projects and New
/// project…; placed `top` below its opener's container. The title bar opens
/// it, or the sidebar's project header when the sidebar shows.
pub fn project_switcher(
    state: &Entity<AppState>,
    window: &Window,
    cx: &App,
    top: Pixels,
) -> impl IntoElement + use<> {
    let t = cx.theme().clone();
    switcher_menu(state, window, cx, t.size.titlebar)
        .absolute()
        .top(top)
        .left_0()
}

/// The switcher's list, unplaced: the title bar drops it below its opener,
/// the composer's project chip lifts it above. `room_top` is how far down
/// the window the menu can start, for its height.
pub fn switcher_menu(
    state: &Entity<AppState>,
    window: &Window,
    cx: &App,
    room_top: Pixels,
) -> gpui::Stateful<gpui::Div> {
    let t = cx.theme().clone();
    let s = state.read(cx);
    let home = crate::rules::home_dir();
    let hover = t.colors.hover;
    let mut projects: Vec<_> = s
        .projects
        .iter()
        .filter(|p| p.saved && (!p.archived || p.id == s.current_project))
        .cloned()
        .collect();
    projects.sort_by_key(|p| (p.id != s.current_project, !p.pinned, p.opened_minutes_ago));
    let connected: Vec<_> = s
        .projects
        .iter()
        .filter(|p| !p.saved && !p.scratch)
        .cloned()
        .collect();
    let row = |id: SharedString, current: bool| {
        div()
            .id(id)
            .map(|d| super::button::reachable(d, &t))
            .flex()
            .items_center()
            .gap(t.space.md)
            .px(t.space.sm)
            .py(t.space.xs + px(2.))
            .rounded(t.radius.button)
            .cursor_pointer()
            .when(current, |d| d.bg(t.extra.selected))
            .when(!current, |d| d.hover(move |st| st.bg(hover)))
    };
    let label = |text: &'static str| {
        div()
            .px(t.space.sm)
            .pt(t.space.sm)
            .pb(t.space.xs)
            .text_size(t.text.caption)
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.colors.text_subtle)
            .child(text)
    };
    let entry = |p: &crate::state::Project, meta: String, current: bool| {
        let (state, id) = (state.clone(), p.id);
        let tip: SharedString = crate::rules::display_path(&p.path, home.as_deref()).into();
        row(format!("switch-{}", p.id).into(), current)
            .tooltip(move |w, cx| gpui::component::tooltip::Tooltip::new(tip.clone()).build(w, cx))
            .child(super::projects::project_tile(&t, &p.name, &p.path, px(28.)))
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
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.colors.text_strong)
                            .child(p.name.clone()),
                    )
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(t.text.caption)
                            .text_color(t.colors.text_subtle)
                            .child(meta),
                    ),
            )
            .child(div().w(t.size.icon).when(current, |d| {
                d.child(icon("icons/check.svg", t.size.icon_sm, t.colors.primary))
            }))
            .on_click(move |_, _, cx| {
                state.update(cx, |s, cx| {
                    s.select_project(id, cx);
                    if !matches!(s.screen, Screen::Rules) {
                        s.screen = Screen::Chat;
                    }
                })
            })
    };
    let mut list = div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .when(!projects.is_empty(), |d| d.child(label("Projects")));
    // Rows rise in one after another as the menu opens.
    let mut i = 0;
    for p in &projects {
        let chats = s.chats.iter().filter(|c| c.project == p.id).count();
        let current = p.id == s.current_project;
        let e = entry(
            p,
            super::projects::project_meta(chats, current, p.opened_minutes_ago),
            current,
        );
        list = list.child(super::motion::row_in(e, ("switch-in", i), i, &t));
        i += 1;
    }
    // Folders you're connected to that aren't projects: here to come back to.
    if !connected.is_empty() {
        list = list.child(label("Connected"));
        for p in &connected {
            let place = crate::remote::Remote::parse(&p.path)
                .map(|r| r.target.label())
                .unwrap_or_default();
            let current = p.id == s.current_project;
            let e = entry(p, place, current);
            list = list.child(super::motion::row_in(e, ("switch-in", i), i, &t));
            i += 1;
        }
    }
    let (all, open, change) = (state.clone(), state.clone(), state.clone());
    // Connected to a host: another folder there, without reconnecting.
    let elsewhere = s.current_remote().map(|r| r.target.label());
    theme::fit_window(
        theme::popover(&t).id("switcher"),
        window,
        &t,
        room_top,
        None,
    )
    .w(px(340.))
    .p(t.space.xs)
    .child(list)
    .child(theme::rule(&t).my(t.space.xs))
    .children(elsewhere.map(|host| {
        row("switch-change".into(), false)
            .child(
                div()
                    .size(px(28.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(
                        "icons/folder-open.svg",
                        t.size.icon_sm,
                        t.colors.text_muted,
                    )),
            )
            .child(
                div()
                    .text_color(t.colors.text)
                    .child(format!("Open another folder on {host}…")),
            )
            .on_click(move |_, _, cx| {
                change.update(cx, |s, cx| {
                    s.project_menu = false;
                    s.change_remote_folder(cx)
                })
            })
    }))
    .child(
        row("switch-all".into(), false)
            .child(
                div()
                    .size(px(28.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(
                        "icons/layout-grid.svg",
                        t.size.icon_sm,
                        t.colors.text_muted,
                    )),
            )
            .child(div().text_color(t.colors.text).child("All projects"))
            .on_click(move |_, _, cx| {
                all.update(cx, |s, cx| {
                    s.switcher_open = false;
                    s.project_menu = false;
                    s.screen = Screen::Projects;
                    cx.notify();
                })
            }),
    )
    .child(
        row("switch-open".into(), false)
            .child(
                div()
                    .size(px(28.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon("icons/plus.svg", t.size.icon_sm, t.colors.text_muted)),
            )
            .child(div().text_color(t.colors.text).child("New project…"))
            .on_click(move |_, _, cx| {
                open.update(cx, |s, cx| {
                    s.project_menu = false;
                    s.open_new_project(cx)
                })
            }),
    )
    .cued(Ground::popover(&t), &t)
}

/// What the title bar holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum BarKind {
    /// The brand, the project, the search field and the panel toggles.
    App,
    /// Only the window's own buttons: the first run's name and avatar
    /// steps come before the app, so none of its controls show over them.
    Bare,
}

/// The bar for the screen showing. It hangs on the step alone, never on the
/// window's size: maximizing or going full screen on a first-run step must
/// not bring the app's controls in.
fn bar_kind(onboarding: bool) -> BarKind {
    if onboarding {
        BarKind::Bare
    } else {
        BarKind::App
    }
}

#[cfg(test)]
mod tests {
    use super::share_out;

    #[test]
    fn the_first_run_steps_keep_the_bar_bare() {
        use super::{bar_kind, BarKind};
        // Asking your name (or avatar): no search field, project or toggles.
        assert_eq!(bar_kind(true), BarKind::Bare);
        // Once you're in, the bar has the app's controls.
        assert_eq!(bar_kind(false), BarKind::App);
    }

    #[test]
    fn the_chats_tabs_show_beside_the_chat_only() {
        use crate::state::{chat_tab_shows, PanelTab, Screen};
        for tab in [PanelTab::Session, PanelTab::Plan, PanelTab::Files, PanelTab::Agents] {
            assert!(chat_tab_shows(tab, Screen::Chat));
            for page in [Screen::Documents, Screen::Board, Screen::Design, Screen::Projects, Screen::Rules] {
                assert!(!chat_tab_shows(tab, page), "{tab:?} beside {page:?}");
            }
        }
        // The browser also previews a design, so it shows on the Design page.
        assert!(chat_tab_shows(PanelTab::Browser, Screen::Design));
        assert!(chat_tab_shows(PanelTab::Browser, Screen::Chat));
    }

    #[test]
    fn only_printable_keys_go_to_the_composer() {
        use super::typed_char;
        assert!(typed_char("a") && typed_char(" ") && typed_char("é") && typed_char("?"));
        assert!(!typed_char("") && !typed_char("\n") && !typed_char("\u{1b}") && !typed_char("\u{8}"));
    }

    #[test]
    fn the_welcome_dot_lands_on_its_place() {
        use super::dot_landing;
        assert_eq!(dot_landing(0.), 0.);
        assert!((dot_landing(1.) - 1.).abs() < 1e-6);
        // It passes its place a touch, then settles: never far past it.
        let most = (0..=100).map(|i| dot_landing(i as f32 / 100.)).fold(0f32, f32::max);
        assert!(most > 1. && most <= 1.06, "{most}");
    }

    #[test]
    fn the_welcome_mark_is_a_grey_near_the_page() {
        use gpui::{rgb, Hsla};
        let black: Hsla = rgb(0x000000).into();
        let ink: Hsla = rgb(0xf5f5f5).into();
        let g = super::quiet_grey(black, ink).to_rgb();
        // A grey, between the page and the ink, much nearer the page.
        assert!((g.r - g.g).abs() < 1e-3 && (g.g - g.b).abs() < 1e-3);
        assert!(g.r > 0.2 && g.r < 0.4, "{}", g.r);
        let white: Hsla = rgb(0xfcfcfc).into();
        let dark: Hsla = rgb(0x18181b).into();
        let l = super::quiet_grey(white, dark).to_rgb();
        assert!(l.r > 0.6 && l.r < 0.8, "{}", l.r);
    }

    #[test]
    fn the_chat_keeps_its_minimum_width_when_the_panel_opens() {
        let chat_min = 400.;
        // 1280 wide with the sidebar: 990 beside it.
        let avail = 990.;
        // The panel wants 560 and may shrink to 320: the chat keeps 400.
        let (panel, dock) = share_out(avail, Some((560., 320.)), None, chat_min);
        assert!(avail - panel - dock >= chat_min, "panel {panel}");
        // A wide window keeps all three.
        let wide = 1700.;
        let (panel, dock) = share_out(wide, Some((560., 320.)), None, chat_min);
        assert!(wide - panel - dock >= chat_min, "panel {panel}");
        // The dock and the panel together never push the chat under its
        // minimum while either can still give way.
        let (panel, dock) = share_out(avail, Some((560., 320.)), Some((400., 260.)), chat_min);
        assert!(avail - panel - dock >= chat_min - 0.5, "{panel} + {dock}");
    }

    #[test]
    fn the_chat_keeps_its_narrowest_and_the_panel_gives_way_first() {
        // Room for all: each gets what it wants.
        assert_eq!(
            share_out(2000., Some((600., 460.)), Some((500., 280.)), 400.),
            (600., 500.)
        );
        // Tight: the panel shrinks to its narrowest before the dock gives way.
        assert_eq!(
            share_out(1300., Some((600., 460.)), Some((500., 280.)), 400.),
            (460., 440.)
        );
        // Tighter still: both at their narrowest, the chat takes what's left.
        assert_eq!(
            share_out(900., Some((600., 460.)), Some((500., 280.)), 400.),
            (460., 280.)
        );
        // Only the dock.
        assert_eq!(share_out(1000., None, Some((700., 280.)), 400.), (0., 600.));
    }
}

/// Whether something focused but not drawn gets another frame before the
/// keyboard is taken back: it does when first seen, and when seen again in
/// the same frame (two checks can run between the same two frames).
fn waits_a_frame(first_seen_at: Option<u64>, frame: u64) -> bool {
    first_seen_at.is_none_or(|f| f == frame)
}

#[cfg(test)]
mod stray_keys_tests {
    #[test]
    fn a_box_focused_as_it_opens_gets_one_drawn_frame() {
        // First seen out of view: wait.
        assert!(super::waits_a_frame(None, 7));
        // A second check before another frame is drawn: still wait.
        assert!(super::waits_a_frame(Some(7), 7));
        // Still out of view after a frame was drawn: take the keyboard back.
        assert!(!super::waits_a_frame(Some(7), 8));
    }
}
