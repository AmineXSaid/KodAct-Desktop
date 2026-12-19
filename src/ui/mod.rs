//! The window's views. `workspace` composes them; each file is one component.

pub mod activity;
pub mod activity3d;
pub mod add_menu;
pub mod agent_jumper;
pub mod agent_roster;
pub mod agent_row;
pub mod agents_card;
pub mod agent_strip;
pub mod agents_editor;
pub mod agents_view;
pub mod approvals;
pub mod ask_card;
pub mod ask_panel;
pub mod perm_panel;
pub mod board;
pub mod art;
pub mod askpass;
pub mod commit_sheet;
pub mod rich_draft;
pub mod attachment_editor;
pub mod attachments;
pub mod autocomplete;
pub mod browser_view;
pub mod button;
pub mod changed_files;
pub mod cli_menu;
pub mod clis_view;
pub mod chat_menu;
pub mod chat_view;
pub mod code_pick;
pub mod command_modal;
pub mod command_palette;
pub mod compose_style;
pub mod composer;
pub mod confirm;
pub mod context_menu;
pub mod context_ring;
pub mod design_bar;
pub mod design_chips;
pub mod design_comment;
pub mod design_home;
pub mod design_marks;
pub mod diagnostics;
pub mod diagram_view;
pub mod doc_changes;
pub mod doc_comments;
pub mod doc_find;
pub mod doc_pane;
pub mod download_toast;
pub mod documents;
pub mod editor_kit;
pub mod env_editor;
pub mod file_card;
pub mod file_strip;
pub mod file_icon;
pub mod file_icon_map;
pub mod file_icon_open;
pub mod explorer;
pub mod file_mark;
pub mod files_pane;
pub mod find_bar;
pub mod goal_bar;
pub mod goal_check;
pub mod guide;
pub mod heat_rail;
pub mod hooks_editor;
pub mod image_view;
pub mod intro;
pub mod kodact_mark;
mod lens;
pub mod markdown;
pub mod md_page;
pub mod marketplaces;
pub mod mcp_editor;
pub mod memory_view;
pub mod lottie;
pub mod anim_icon;
pub mod measure_card;
pub mod message;
pub mod mode_menu;
pub mod setup_chip;
pub mod reasoning_menu;
pub mod model_menu;
pub mod moons;
pub mod motion;
pub mod pop;
pub mod problem_card;
pub mod model_needed;
pub mod reveal;
pub mod new_project;
pub mod office_editor;
pub mod onboarding;
pub mod page_field;
pub mod panel_chrome;
pub mod paths;
pub mod permissions_editor;
pub mod pet;
pub mod planned;
pub mod plugins_editor;
pub mod profiles_editor;
pub mod project_defaults;
pub mod project_github;
pub mod project_knowledge;
pub mod project_map;
pub mod project_memory;
pub mod project_rail;
pub mod project_sharing;
pub mod projects;
pub mod question_card;
pub mod queued;
pub mod remote_menu;
pub mod rules_view;
pub mod sandbox_editor;
pub mod compaction_editor;
pub mod select;
pub mod session_panel;
pub mod settings;
pub mod scroll_cue;
pub mod sheet_view;
pub mod shortcuts;
pub mod side_chat;
pub mod sidebar;
pub mod skeleton;
pub mod spinner;
pub mod step_state;
pub mod skill_install;
pub mod skills_editor;
pub mod slash_commands;
pub mod source_view;
pub mod starters;
pub mod status_bar;
pub mod tasks;
pub mod update_card;
pub mod crash_card;
pub mod report;
pub mod announcer;
pub mod terminal;
pub mod terminal_dock;
pub mod text_editor;
pub mod title_menus;
pub mod todo_card;
pub mod turn_map;
pub mod review_bar;
pub mod versions;
pub mod work_group;
pub mod workbench;
pub mod wiring;
pub mod workspace;
pub mod worktree_chip;

use gpui::{div, prelude::*, px, svg, App, Div, FontWeight, Hsla, Pixels, SharedString, Svg};

use crate::theme::{ActiveTheme, Theme};

/// Open the file a reply's file chip names (`markdown.rs`): clicked, not
/// keyed, so it has no binding and no palette entry; the workspace opens it
/// when the chat's folder has it (`AppState::open_named_file`).
#[derive(Clone, PartialEq, gpui::Action)]
#[action(namespace = forge, no_json)]
pub struct OpenFileChip {
    pub name: SharedString,
}

/// The Agents panel's jumper is open (a `ui_toggles` key).
pub const AGENT_JUMPER: &str = "agent-list-open";

gpui::actions!(
    forge,
    [
        NewChat,
        ToggleSidebar,
        ToggleCommandPalette,
        ToggleTheme,
        ToggleBrowser,
        CheckForUpdates,
        RestartToUpdate,
        ReportProblem,
        SetUpDocumentTools,
        InstallLibreOffice,
        OpenRemoteMenu,
        ConnectWsl,
        ConnectHost,
        ReopenInContainer,
        RebuildContainer,
        ReopenLocally,
        AttachContainer,
        CloseRemote,
        ToggleTerminal,
        ShowAgentOutput,
        OpenAppSettings,
        KillTerminal,
        ClearTerminal,
        FocusTerminal,
        NewTerminal,
        FocusComposer,
        ToggleModelPicker,
        CycleMode,
        StopReply,
        StopAgents,
        StopShownAgent,
        CopyAgentOutput,
        TogglePanelFull,
        EditQueued,
        RemoveQueued,
        OpenSettings,
        OpenSlashCommands,
        OpenAgents,
        OpenSkills,
        InstallSkill,
        OpenMarketplaces,
        OpenHooks,
        OpenPlugins,
        OpenMcpServers,
        OpenPermissions,
        OpenProfiles,
        OpenGuide,
        ToggleSplit,
        ToggleDocFull,
        TogglePanel,
        ShowSessionView,
        ShowPlanView,
        ShowAgentsView,
        ToggleAgentJumper,
        ShowFilesView,
        ShowBrowserView,
        ShowProjectMap,
        CopyLastReply,
        ChangeName,
        ChangeAvatar,
        OpenRules,
        OpenDesign,
        NextPet,
        NextLanguage,
        HidePet,
        OpenProjects,
        EndpointGuide,
        OpenEndpointsFile,
        ToggleFind,
        FindInFile,
        SearchChats,
        ChangeRemoteFolder,
        NextPage,
        PreviousPage,
        SaveDocEdits,
        DiscardDocEdits,
        UndoDocEdit,
        RedoDocEdit,
        DocZoomIn,
        DocZoomOut,
        DocZoomFit,
        ToggleThumbnails,
        ToggleTextAnimation,
        GoToPage,
        ExportPdf,
        AttachFiles,
        ExportChatJson,
        ShareChat,
        ShowContext,
        ToggleTasks,
        ShowApprovals,
        SendReviewComments,
        AllowWaiting,
        AlwaysAllowWaiting,
        AllowWaitingForChat,
        EditWaitingCommand,
        DenyWaiting,
        AllowWaitingKey,
        ShowBoard,
        InboxNext,
        InboxPrevious,
        InboxOpen,
        AlwaysAllowWaitingKey,
        AllowWaitingForChatKey,
        EditWaitingCommandKey,
        DenyWaitingKey,
        JumpToLatest,
        GoBack,
        GoForward,
        ShowShortcuts,
        RenameChat,
        EditCell,
        CancelCellEdit,
        FirstCell,
        LastCell,
        SelectToFirstCell,
        SelectToLastCell,
        DuplicateChat,
        ExportChat,
        DeleteChat,
        ArchiveChat,
        OpenDocuments,
        ToggleSession,
        ToggleFiles,
        ShowChatFiles,
        ToggleDetailedView,
        ContinueInNewChat,
        CopyChatMarkdown,
        OpenInVsCode,
        OpenChatFolder,
        ToggleChatWorktree,
        RemoveChatWorktree,
        CommitWorktree,
        PushWorktree,
        OpenWorktreePr,
        MergeWorktree,
        RegenerateReply,
        ContinueReply,
        ZoomIn,
        ZoomOut,
        ZoomReset,
        ZoomFit,
        Present,
        SavePagePdf,
        SavePagePng,
        SavePagePptx,
        SavePagePptxEditable,
        SavePageHtml,
        SavePageFigma,
        NewDesignPage,
        CommentTool,
        LayoutGuides,
        PageOutline,
        UndoPage,
        RedoPage,
        DuplicatePage,
        CritiquePage,
        DesignChat,
        DesignDeck,
        DesignPrototype,
        DesignDocument,
        EndDesignChat,
        Quit,
    ]
);

/// A Lucide icon from the bundled set, tinted with a theme colour.
pub fn icon(path: &'static str, size: Pixels, color: Hsla) -> Svg {
    svg().path(path).size(size).flex_none().text_color(color)
}

/// The gutter every quiet line in a reply leads with (a call, a thought,
/// an event, a question): one 16px column, the mark centred in it at 14,
/// so the marks stack in one line and the words after them align.
pub fn lead(mark: impl IntoElement, t: &crate::theme::Theme) -> gpui::Div {
    div()
        .flex_none()
        .size(t.size.icon)
        .flex()
        .items_center()
        .justify_center()
        .child(mark)
}

/// A Lucide glyph in the lead gutter (`lead`).
pub fn lead_icon(path: &'static str, color: Hsla, t: &crate::theme::Theme) -> gpui::Div {
    lead(icon(path, t.size.icon_sm, color), t)
}

/// KodAct's mark (`kodact_mark.rs`), `size` px square.
pub fn logo(size: f32) -> kodact_mark::Mark {
    kodact_mark::mark(size)
}

/// The mark while KodAct works: its three strokes (`.` `/` `<`) sweep
/// through a 3D perspective wave. Reduced motion: the mark at rest.
#[allow(dead_code)]
pub fn turning_logo(size: f32, id: impl Into<gpui::ElementId>) -> gpui::AnyElement {
    kodact_mark::working(size, id, None)
}

/// Your avatar, drawn `size` px square at this screen's density.
pub fn avatar_image(name: &str, size: f32, window: &gpui::Window) -> gpui::Img {
    let px = (size * window.scale_factor()).round() as u32;
    gpui::img(SharedString::from(crate::avatars::path(name, px)))
        .size(gpui::px(size))
        .flex_none()
}

/// The platform's name for the main modifier.
pub fn mod_key() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl "
    }
}

/// A shortcut hint: `Ctrl K` / `⌘K`.
pub fn shortcut(key: &str) -> SharedString {
    format!("{}{key}", mod_key()).into()
}

/// A search field as the app draws one (the sidebar's): a recessed box
/// with a hairline edge that firms on hover, a search icon, the input.
pub fn search_field(t: &Theme, input: &gpui::Entity<gpui::component::input::InputState>) -> Div {
    let edge = t.extra.border_strong;
    div()
        .flex()
        .items_center()
        .gap(t.space.sm)
        .h(t.size.row + gpui::px(2.))
        .px(t.space.sm)
        .rounded(t.radius.field)
        .border_1()
        .border_color(t.colors.border)
        .bg(t.extra.sunk)
        .hover(move |d| d.border_color(edge))
        .child(icon(
            "icons/search.svg",
            t.size.icon_sm,
            t.colors.text_muted,
        ))
        .child(
            div().flex_1().min_w_0().child(
                gpui::component::input::Input::new(input)
                    .appearance(false)
                    .text_size(t.text.body_sm),
            ),
        )
}

/// A key cap: a bordered chip on a sunk ground, thicker underneath like the
/// key it stands for, in the mono face. The one look for a key wherever one
/// shows; `text` is the whole key ("Ctrl K").
pub fn kbd(t: &Theme, text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .px(px(4.))
        .h(px(17.))
        .rounded(t.radius.small)
        .bg(t.extra.sunk)
        .border_1()
        .border_b_2()
        .border_color(t.extra.key_line)
        .font_family(t.font_mono.clone())
        .font_weight(FontWeight::MEDIUM)
        .text_size(t.size.key_text)
        .text_color(t.colors.text_subtle)
        .child(text.into())
}

/// A key as a quiet hint at a row's end (the sidebar's New chat and
/// Search): a hairline chip in the interface's face, no sunk ground, for a
/// key that sits beside its action at rest; `kbd` is the key cap in lists
/// of keys and in tooltips.
pub fn key_hint(t: &Theme, text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .px(px(5.))
        .h(px(18.))
        .rounded(t.size.radius_tag)
        .border_1()
        .border_color(t.extra.key_line)
        .font_weight(FontWeight::MEDIUM)
        .text_size(t.size.key_text)
        .text_color(t.extra.side_meta)
        .child(text.into())
}

/// Give gpui-component's widgets (text inputs, scrollbars) our tokens, so
/// they match everything drawn by hand. Called at start and on theme change.
pub fn sync_component_theme(cx: &mut App) {
    use gpui::component::theme::{Theme as ComponentTheme, ThemeMode};
    let t = cx.theme().clone();
    ComponentTheme::change(
        if t.is_dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );
    ComponentTheme::update(cx, |c| {
        c.font_family = t.font_sans.clone();
        c.mono_font_family = t.font_mono.clone();
        c.font_size = t.text.body_sm;
        c.radius = t.radius.button;
        c.radius_lg = t.radius.card;
        c.shadow = false;
        c.background = t.extra.stage;
        c.foreground = t.colors.text;
        c.border = t.colors.border;
        c.input = t.colors.border;
        c.ring = t.colors.primary_tint;
        c.caret = t.colors.primary;
        c.selection = t.colors.primary_tint;
        c.primary = t.colors.primary;
        c.primary_hover = t.colors.primary_hover;
        c.primary_foreground = t.colors.primary_fg;
        c.muted = t.colors.hover;
        c.muted_foreground = t.colors.text_subtle;
        c.popover = t.colors.surface;
        c.popover_foreground = t.colors.text;
        c.accent = t.colors.hover;
        c.accent_foreground = t.colors.text;
        c.title_bar = t.extra.chrome;
        c.title_bar_border = t.colors.border;
        c.window_border = t.colors.border;
        c.scrollbar = t.extra.stage.opacity(0.);
        c.scrollbar_thumb = t.colors.text_subtle.opacity(0.35);
        c.scrollbar_thumb_hover = t.colors.text_subtle.opacity(0.6);
        c.highlight_theme = std::sync::Arc::new(highlight_theme(&t));
    });
}

/// The code editor's colours (files in the side panel, the composer): GitLab
/// Pajamas' syntax hues from `theme.code`, lime for its greens, on the
/// panel's own background so the editor sits flush in it.
fn highlight_theme(t: &crate::theme::Theme) -> gpui::component::highlighter::HighlightTheme {
    let hex = |c: gpui::Hsla| {
        let c = gpui::Rgba::from(c);
        let b = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
        format!("#{:02x}{:02x}{:02x}{:02x}", b(c.r), b(c.g), b(c.b), b(c.a))
    };
    let k = &t.code;
    let plain = |c| serde_json::json!({ "color": hex(c) });
    let italic = |c| serde_json::json!({ "color": hex(c), "font_style": "italic" });
    let bold = |c| serde_json::json!({ "color": hex(c), "font_weight": 600 });
    let syntax = serde_json::json!({
        "attribute": plain(k.number),
        "boolean": plain(k.number),
        "comment": italic(k.comment),
        "comment.doc": italic(k.comment),
        "constant": plain(k.number),
        "constructor": plain(k.function),
        "embedded": plain(t.colors.text),
        "emphasis": italic(t.colors.text),
        "emphasis.strong": bold(t.colors.text),
        "enum": plain(k.type_),
        "function": plain(k.function),
        "keyword": plain(k.keyword),
        "label": plain(k.variable),
        "link_text": plain(k.string),
        "link_uri": plain(k.function),
        "number": plain(k.number),
        "operator": plain(k.operator),
        "preproc": plain(k.meta),
        "property": plain(k.variable),
        "punctuation": plain(t.colors.text_muted),
        "punctuation.bracket": plain(t.colors.text_muted),
        "punctuation.delimiter": plain(t.colors.text_muted),
        "punctuation.list_marker": plain(k.operator),
        "punctuation.special": plain(k.operator),
        "string": plain(k.string),
        "string.escape": plain(k.number),
        "string.regex": plain(k.operator),
        "string.special": plain(k.string),
        "string.special.symbol": plain(k.number),
        "tag": plain(k.keyword),
        "tag.doctype": plain(k.meta),
        "text.literal": plain(k.string),
        "title": bold(k.function),
        "type": plain(k.type_),
        "variable": plain(t.colors.text),
        "variable.special": plain(k.variable),
        "variant": plain(k.type_),
    });
    let theme = serde_json::json!({
        "name": "KodAct",
        "appearance": if t.is_dark { "dark" } else { "light" },
        "style": {
            "editor.background": hex(t.extra.panel),
            "editor.foreground": hex(t.colors.text),
            "editor.active_line.background": hex(t.colors.hover),
            "editor.line_number": hex(t.colors.text_subtle),
            "editor.active_line_number": hex(t.colors.text),
            "editor.invisible": hex(t.colors.text_subtle),
            "syntax": syntax,
        }
    });
    serde_json::from_value(theme).expect("the code theme's JSON matches the kit's schema")
}

/// A scroll box inside something that scrolls (a list in Settings, a
/// tool's output in a reply). GPUI hands each wheel tick to every scroll
/// box under the pointer, so the page behind moved with the list. This one
/// keeps the wheel while it has more to show that way; one that fits, or
/// is at its end, lets the page scroll as usual. `handle` is the box's own, kept by its view.
pub fn hold_scroll(
    d: gpui::Stateful<gpui::Div>,
    handle: &gpui::ScrollHandle,
) -> gpui::Stateful<gpui::Div> {
    let h = handle.clone();
    d.overflow_y_scroll()
        .track_scroll(handle)
        .on_scroll_wheel(move |ev, window, cx| {
            // At its end the wheel goes on to the page around it, so a list
            // that fills the view never traps the page.
            let dy = ev.delta.pixel_delta(window.line_height()).y;
            let (y, max) = (h.offset().y, h.max_offset().y);
            let can = if dy < gpui::px(0.) {
                y > -max + gpui::px(0.5)
            } else {
                y < gpui::px(-0.5)
            };
            if max > gpui::px(0.) && can {
                cx.stop_propagation();
            }
        })
}

/// Keep the wheel inside a box known to have more than it shows (a
/// fixed-height prompt box, a long tool output): it scrolls, the page
/// around it stays.
pub fn hold_wheel<E: gpui::InteractiveElement>(e: E) -> E {
    e.on_scroll_wheel(|_, _, cx| cx.stop_propagation())
}

/// Switch theme and mode: our tokens, then the component layer.
pub fn set_theme(look: crate::theme::Look, dark: bool, cx: &mut App) {
    cx.set_global(Theme::of(look, dark));
    sync_component_theme(cx);
    cx.refresh_windows();
}

/// Mouse-down position for a `ClickEvent` (matches `MouseDownOutEvent.position`).
pub fn click_down(ev: &gpui::ClickEvent) -> gpui::Point<Pixels> {
    match ev {
        gpui::ClickEvent::Mouse(m) => m.down.position,
        gpui::ClickEvent::Keyboard(_) | gpui::ClickEvent::Touch(_) => ev.position(),
    }
}

/// A line-limited view over tool output or diffs (`> max_lines`), keeping the
/// full string intact behind a "Show more" toggle.
pub struct Truncated<'a> {
    pub shown: &'a str,
    pub hidden_lines: usize,
    pub truncated: bool,
}

/// Return at most `max_lines` of `text` (and cap an enormous single line at ~800
/// chars) so long output collapses cleanly without deleting anything.
pub fn truncate_lines(text: &str, max_lines: usize) -> Truncated<'_> {
    let trimmed = text.trim_end();
    let total_lines = if trimmed.is_empty() {
        0
    } else {
        trimmed.lines().count()
    };
    if total_lines > max_lines {
        let mut seen = 0usize;
        let mut cut = trimmed.len();
        for (i, ch) in trimmed.char_indices() {
            if ch == '\n' {
                seen += 1;
                if seen == max_lines {
                    cut = i;
                    break;
                }
            }
        }
        return Truncated {
            shown: trimmed[..cut].trim_end_matches('\r'),
            hidden_lines: total_lines - max_lines,
            truncated: true,
        };
    }
    const MAX_SINGLE_CHARS: usize = 800;
    if trimmed.chars().count() > MAX_SINGLE_CHARS {
        let cut = trimmed
            .char_indices()
            .nth(MAX_SINGLE_CHARS)
            .map(|(i, _)| i)
            .unwrap_or(trimmed.len());
        return Truncated {
            shown: trimmed[..cut].trim_end(),
            hidden_lines: 0,
            truncated: true,
        };
    }
    Truncated {
        shown: trimmed,
        hidden_lines: 0,
        truncated: false,
    }
}

#[cfg(test)]
mod ui_helper_tests {
    use super::*;

    #[test]
    fn truncate_lines_keeps_short_and_splits_long() {
        let short = "line 1\nline 2\nline 3";
        let t = truncate_lines(short, 10);
        assert!(!t.truncated);
        assert_eq!(t.hidden_lines, 0);
        assert_eq!(t.shown, short);

        let long = (1..=15)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let t = truncate_lines(&long, 10);
        assert!(t.truncated);
        assert_eq!(t.hidden_lines, 5);
        assert_eq!(t.shown.lines().count(), 10);
        assert!(t.shown.ends_with("line 10"));
    }

    #[test]
    fn truncate_lines_caps_huge_single_line() {
        let big = "a".repeat(1200);
        let t = truncate_lines(&big, 10);
        assert!(t.truncated);
        assert_eq!(t.shown.len(), 800);
    }
}

#[cfg(test)]
mod code_theme_tests {
    /// The code theme parses in both modes, and its types are lime.
    #[test]
    fn code_theme_parses_with_lime_types() {
        for dark in [false, true] {
            let t = crate::theme::Theme::of(crate::theme::Look::Calm, dark);
            let h = super::highlight_theme(&t);
            let ty = h.style("type").and_then(|s| s.color).unwrap();
            assert_eq!(ty, t.code.type_);
        }
    }
}
