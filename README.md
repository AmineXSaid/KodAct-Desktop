# KodAct desktop

The KodAct desktop app, written in Rust with [GPUI](https://www.gpui.rs/) and
gpui-component (through `gpui-kit`, Apache-2.0). Each chat runs
[KodAct CLI](https://github.com/AmineXSaid/KodAct) (`kodact`) as its engine,
on the endpoint picked in the model menu. The chats the sidebar starts with
are demo data.

## Run

```sh
cargo run
cargo test
```

KodAct needs two things to answer:

- **KodAct CLI**: `kodact.exe` (`kodact` elsewhere) beside the app, on PATH, or
  named by `KODACT_CLI`. Build it from KodAct's `main` with
  `cargo build --release -p kodact-cli`.
- **An endpoint**: a profile in `endpoints.json` (the model menu opens it).
  Its URL, model and key reach `kodact` as `KODACT_*` variables
  (`src/backend.rs`); the key is read from the environment variable the
  profile names.

`KODACT_DEMO=1` plays the scripted demo reply instead, with no CLI or model.

### Coming from Forge

KodAct desktop was Forge, as KodAct CLI was ForgeCLI. Nothing set up before
the rename is lost; the app follows the same rules as the CLI:

- Every `FORGE_*` variable still works, as its `KODACT_*` name when that one
  is unset.
- A project's `.forge/` and `FORGE.md` (and `FORGE.local.md`) are used until
  its `.kodact/` and `KODACT.md` exist; the app never makes a `.kodact/`
  beside an old `.forge/` (the CLI would then stop reading the old one).
- The config folder (`%APPDATA%\Forge`, `~/.config/forge`) is used until a
  `KodAct` one exists, so chats, endpoints and keys stay. Keys saved in
  Windows Credential Manager under `Forge` are still read.
- `.forgeproject` setups still import, their files landing under the
  project's own names.

KodAct edits Word, Excel, PowerPoint and PDF files with Python and five
libraries. You install neither: the Windows installer carries its own
Python with them, and elsewhere KodAct finds a Python that has them or, the
first time it starts, makes its own in the config folder (`doc-tools/venv`)
and installs them there (`KODACT_NO_DOC_SETUP=1` stops that). Settings →
General → Documents says where this stands; LibreOffice is offered there
too (installed with winget on Windows).

Word, PowerPoint and Excel files KodAct writes open beside the chat as they
print when [LibreOffice](https://www.libreoffice.org/) is installed (KodAct
finds it on PATH or where its installer puts it; `KODACT_SOFFICE` names it).
Without it the panel shows their text. Workbooks show their own number
formats, bold, fills and widths, with a formula bar.

On first launch KodAct asks what to call you and keeps the name in its config
folder (`%APPDATA%\KodAct` on Windows; `KODACT_CONFIG_DIR` overrides it).

KodAct opens on plain chats, as a chat app does: no folder, so a question or
a lesson never runs in a folder of yours (they run in `workspace` inside the
config folder). Pick a folder from the chip under the message box, or from
Projects, to work on code there. Started on a folder (`cargo run -- .`,
`kodact-desktop C:\code\app`, or `KODACT_PROJECT_DIR`), it opens on that project.

## Keys

The same list is the shortcuts sheet (F1) and the Guide (Settings → Guide);
`src/ui/shortcuts.rs` is its source, and tests keep it, `main.rs` and this
table in step.

| Keys | Does |
| --- | --- |
| Ctrl/⌘ K | Search files, chats and commands |
| F1 | Keyboard shortcuts |
| Ctrl/⌘ , | Settings |
| Ctrl/⌘ Shift L | Light or dark theme |
| Ctrl/⌘ B | Show or hide the sidebar |
| Ctrl/⌘ Q | Quit |
| Ctrl/⌘ N | New chat |
| F2 | Rename this chat (in a sheet: edit the picked cell) |
| Ctrl/⌘ Shift P | Projects |
| Ctrl/⌘ Shift B | Board: every chat at work |
| Ctrl/⌘ Shift R | Rules and memory |
| Ctrl/⌘ Shift D | Design: start from the library |
| Ctrl/⌘ Shift I | Install a skill |
| Ctrl/⌘ J | What needs you: every ask, answered in place |
| Ctrl/⌘ Shift M | The project map |
| Ctrl/⌘ Alt O | Remote: WSL, SSH host or container |
| Ctrl ` | Show or hide the terminal |
| Ctrl Shift ` | New terminal |
| Ctrl/⌘ L | Focus the composer |
| Ctrl/⌘ U | Attach files and images |
| Ctrl/⌘ Shift T | This turn's tasks |
| Ctrl/⌘ Shift E | Side panel: plan, files, browser |
| Ctrl/⌘ 1 | Side panel: Session |
| Ctrl/⌘ 2 | Side panel: Plan |
| Ctrl/⌘ 3 | Side panel: Agents |
| Ctrl/⌘ Shift J | Jump to an agent |
| Ctrl/⌘ Alt F | Agents panel: full view |
| Ctrl/⌘ Alt C | Copy the shown agent's output |
| Ctrl/⌘ 4 | Side panel: Files |
| Ctrl/⌘ 5 | Side panel: Browser |
| Alt F | Open file: full screen, or back |
| Ctrl/⌘ S | Open file: save your edits |
| Ctrl/⌘ = (or +) | Open file: zoom in |
| Ctrl/⌘ - | Open file: zoom out |
| Ctrl/⌘ 0 | Open file: fit to the panel's width |
| Ctrl/⌘ Alt T | Open file: thumbnails |
| Ctrl/⌘ G | Open file: go to a page |
| Ctrl/⌘ Home | Open sheet: go to its first cell |
| Ctrl/⌘ Shift Home | Open sheet: select to its first cell |
| Ctrl/⌘ Shift End | Open sheet: select to its last cell in use |
| Ctrl/⌘ \ | Side panel beside or below the chat |
| Ctrl/⌘ F | Find in the conversation |
| Ctrl/⌘ Shift F | Find in the file beside the chat (else search the chats) |
| Alt ↓ | The file beside the chat: next page or slide |
| Alt ↑ | The file beside the chat: previous page or slide |
| Alt ← | Back to the chat or page you were on |
| Alt → | Forward again |
| Ctrl/⌘ [ | Back (also Alt+Left) |
| Ctrl/⌘ ] | Forward (also Alt+Right) |
| Ctrl/⌘ End | Jump to the latest message (in a sheet: its last cell in use) |
| Ctrl/⌘ Shift C | Copy the last reply |
| Ctrl/⌘ / | Choose a model |
| Shift Tab | Next permission mode |
| Esc | Stop the reply, or close what's open |
| Y | Allow the waiting permission once |
| C | Allow the waiting permission for this chat |
| A | Always allow what the permission asks |
| E | Edit the waiting command before allowing it |
| N | Deny the waiting permission |
| ↓ | Inbox: the next ask |
| ↑ | Inbox: the ask before |
| Enter | Inbox: open the ask's chat |
| Ctrl/⌘ Shift X | Stop every agent; the reply goes on |
| Ctrl/⌘ Alt X | Stop the shown agent |
| Ctrl/⌘ = | Zoom the page in |
| Ctrl/⌘ - | Zoom the page out |
| Ctrl/⌘ 0 | The page at its own size |
| F11 | Present the page: it fills the window |
| Enter / Shift Enter | Send / new line |

### Search

Ctrl/⌘ K (or the search field in the title bar) finds commands, chats, models
and modes, the project's files, and what was said in your chats, as you
type. Results stay grouped, best group first. Start with `>` for commands
only, `#` for chats, `@` for files. A document (Markdown, a diagram, an
Office file, a PDF) opens in the side panel; any other file in the app your
system opens it with; a chat found by what was said opens with the find bar
on the words. With nothing found, Enter asks KodAct in a new chat. Arrows,
Page Up/Down and Ctrl+Home/End move through the list.

### Modes

The modes are KodAct CLI's permission modes, with its names and rules: the
desktop decides nothing about a tool call itself, it shows what KodAct CLI
asks. Your allow, ask and deny rules (Settings › Permissions) hold in every
mode.

- **Manual** reads and searches freely; asks before editing files or running
  shell commands.
- **Auto** does the job without asking; stops only before damage (deletes,
  sudo, history rewrites, writes outside the project and /tmp, secrets) or
  something leaving your machine (push, publish, uploads, ssh).
- **Plan** reads anything and plans; changes nothing until the plan is
  approved ("Yes, and switch to Auto", "Yes, and ask before each edit", or
  keep planning).
- **Don't ask** never prompts: reads and pre-allowed tools run, anything that
  would ask is denied.
- **Dangerous** (`bypassPermissions`) asks for nothing, once allowed in
  Settings, and never when managed settings turn it off.

Accept edits isn't offered, as in KodAct CLI, where Auto replaced it. A chat
that a settings file starts in `acceptEdits` still shows it, and Shift+Tab
goes on to Auto from there.

Shift+Tab cycles Manual, Auto and Plan (and Dangerous once allowed), as in
KodAct CLI. A new chat starts in its project's mode, else in the
`permissions.defaultMode` of KodAct's settings files, else in Settings › New
chats start in. Web searches and page reads run without a card unless
`kodact.askBeforeWebAccess` is on.

### Replies

- **Questions.** When KodAct asks you something (AskUserQuestion), it shows a
  card with the question, its options and a tab per question. Pick an
  option, or type your own answer in the message box; **Skip** lets KodAct go
  on with its own assumptions. Your answers reach KodAct in the call itself,
  and the card then folds to one line with what you chose. Questions are
  asked every time, in every mode, so they have no "Always allow".
- **Work in a row.** Two or more tool calls in a row, with the thinking
  between them, fold into one line ("Edited 6 files, ran 2 commands"), with
  the change's size and how many failed or were stopped. It opens to the
  steps, and each step opens to its change or output. Text KodAct writes to
  you, and anything waiting on you, stands on its own.
- **Failed and stopped calls.** A failed call says so ("Couldn't write
  Cargo.toml") with its reason, and its change is marked Not applied. A
  call cut off by Stop reads "Stopped": it may have taken effect, so check
  before running it again.
- **This turn's tasks** (Ctrl/⌘ Shift T): a quiet button in the title bar
  while work runs or something failed; a click on a task scrolls to its
  row, opens it and marks it for a moment.
- **Thinking** folds to "Thought for 12s"; opened, it is set small and muted
  and a long one scrolls in place.
- **Background.** A chat sits on a plain background; Settings → General →
  "Pattern behind chats" brings the new-chat screen's dots behind it too.

## Projects

A project is a folder KodAct works in, with its own chats, instructions,
knowledge and memory. **New project** opens a folder, clones one from
GitHub, or starts a fresh one in `~/KodAct Projects` from a template (Blank,
Code, Writing, Research, Data). The Projects page lists them in All,
Starred and Archived, searched and sorted; a project's name and description
are edited in place on its page. Plain chats (no folder) have their own
place and memory.

A project's page has a rail on the right:

- **What every chat gets**: the instructions, knowledge and memory that
  load before you type, each with its token cost, against the model's
  window.
- **Instructions**: Shared (`KODACT.md`, kept with the folder) or Only me
  (`KODACT.local.md`), edited in place.
- **Knowledge**: reference files (copied into `.kodact/knowledge/`, or the
  project's own files where they are), each Always (its text goes into
  every new chat, within a share of the window) or On demand (KodAct reads
  it when it matters). Drop files on the card, add them, or write a note;
  a click opens one in the side panel.
- **Memory**: what KodAct learns there, in `.kodact/memory.md`, by topic.
  Each reply that changes it says so ("Remembered … · Undo"); facts can be
  forgotten one by one, the file edited, the memory turned off.
- **GitHub**: the repository live: branch (switch or make one), ahead and
  behind with Pull, changes; open pull requests with their checks, issues
  and the latest workflow run, through `gh` or GitHub's API. **Ask KodAct**
  starts a chat that reviews a PR, works on an issue or fixes a failing run.
- **Defaults**: the model opening the project picks, and the mode its new
  chats start in.
- **Share**: commit the setup (shared instructions, knowledge, optionally
  memory; never your own instructions) with the repository, or export it
  as a `.kodactproject` file that anyone can import.

A chat's menu moves it to another project.

## Remote development

As in VS Code, the indicator at the left of the status bar says where the
project lives (plug icon: this computer; amber while connecting; filled when
connected; red when it failed), and its menu (Ctrl/⌘ Alt O, or the command
palette) moves it: recent folders, **Connect to SSH host** (from
`~/.ssh/config` or `user@host`), **Connect to WSL** (a distro), **Reopen in
container** (the folder's `.devcontainer`) and **Attach to running
container**, then a folder there. Inside a dev container, **Rebuild
container** starts it afresh (image rebuilt, `postCreateCommand` run again)
and **Reopen folder locally** goes back to the folder it came from.
Connecting opens a folder to work in; it becomes a project only if you
**Save as project** (or make one with **New project**). Opened the wrong
folder? **Open another folder…** (the folder chip under the message box,
the project switcher, this menu or the palette) shows the host's folders
from the one above, yours marked, and keeps the connection; the folder you
leave goes if it has no chats. **Close remote connection** goes back to
where KodAct started: its folder, else a plain chat.
A chat in a remote project runs its KodAct CLI on that machine, so its tools,
shell, git and files are the remote's; this app stays the UI
(`src/remote.rs`).

- The first connection installs KodAct CLI there (`~/.kodact/bin`, or
  `remote.serverInstallDir`), from the static Linux build the installer puts
  in `bin\linux-x86_64\kodact` (or `KODACT_REMOTE_CLI`), and checks the copy
  by SHA-256.
- SSH uses the system's OpenSSH client with your keys or agent. A password
  or a key's passphrase is asked in a dialog in the app (ssh's askpass, over
  a localhost socket with a random token), kept in memory for this run and
  never saved; a wrong one says so, and Try again asks again. A host seen
  for the first time shows its key fingerprint and waits for "Trust".
- Model calls leave from this computer: a remote KodAct CLI gets a local
  proxy's address (a port there leading back here: `ssh -R`, or KodAct CLI's
  relay for WSL and containers) and a placeholder key. The real key,
  address and headers never reach the remote (`src/model_proxy.rs`). The
  side panel's browser comes back the same way.
- If the connection drops, the next message reconnects and resumes the
  conversation.

Tested here: SSH (an OpenSSH server in a container), a running container,
and dev containers from an image and from a Dockerfile, each with the real
KodAct CLI and the scripted model (`cargo test real_ -- --include-ignored`,
see `src/remote.rs`). WSL runs the same way through `wsl.exe` but has only
been checked by its unit tests (no Windows machine here).

## Skills and plugins

Skills and plugins made for Claude Code work in KodAct unchanged. KodAct CLI
reads Claude Code's folders (`~/.claude/skills`, a project's `.claude/skills`,
and `.claude-plugin/plugin.json` in a plugin) and acts on a skill's
frontmatter as Claude Code does: `$ARGUMENTS`, `${CLAUDE_SKILL_DIR}`,
`` !`command` `` lines, `allowed-tools`, `model`, `context: fork`, `hooks`.
KodAct CLI's `main` has that support.

- **Install a skill** (Ctrl/⌘ Shift I, or Settings > Skills > Install skill):
  from a GitHub repository (`owner/repo`, or a link to one folder in it), a git
  URL, a folder, or a `.zip` / `.skill` file. KodAct shows what each skill
  would run and allow before installing it into `~/.claude/skills` or the
  project's `.claude/skills`, where Claude Code finds it too. Nothing runs
  while it installs. An installed skill has Update, which fetches it again.
- **Plugins** (Settings > Plugins > Marketplaces): add a Claude Code
  marketplace (a repository with `.claude-plugin/marketplace.json`) and
  install its plugins. Each goes under KodAct CLI's config folder
  (`plugins/<marketplace>/<plugin>`) and into your `pluginDirs`.
- **WSL and SSH**: in a remote project, skills install on that machine, and
  your own skills have "Copy to this project's machine".

## Terminal

Ctrl+` (or the terminal button in the title bar) shows a terminal dock on
the right, in the current project's folder. Hiding it keeps its shells
running; the button shows a dot when one prints while hidden. Each tab is a
shell on a pseudo-terminal (ConPTY on Windows), drawn by a terminal emulator
(`alacritty_terminal`): colours, full-screen programs, scrollback.

- **Tabs:** + (Ctrl+Shift+`) opens another; the menu beside it picks the shell
  (PowerShell, cmd and WSL distros on Windows; `$SHELL`, bash, zsh, fish, sh
  elsewhere). A shell that ends says so, and any key closes its tab.
- **Remote projects:** the shell runs there, in the project folder, over
  `ssh -tt`, `wsl.exe` or `docker exec -it`; resizes reach it.
- **Keys go to the shell** (Ctrl+L, Ctrl+R, Ctrl+C...), except Ctrl+`,
  Ctrl+Shift+`, Ctrl+K and Ctrl+Alt+O. Copy with Ctrl+Shift+C, or Ctrl+C
  while text is selected; paste with Ctrl+Shift+V. Drag to select, double-
  click for a word, triple-click for a line.
- **Size:** drag the dock's left edge (between 280 px and three fifths of the
  window).
- **Right-click** for copy, paste, clear and kill; the palette has Focus,
  Clear and Kill the terminal too. The header's badge says where the active
  terminal runs (Local, or the remote).
- **Colour:** bash, zsh, sh, PowerShell and cmd start with a prompt in the
  dock's colours (bash, zsh and sh also colour `ls` and `grep`), after your
  own startup files; a prompt you coloured yourself is kept
  (`src/shell_prompt.rs`).
- The dock's open state and width come back at the next launch.
- **Agent commands:** each command the agent runs, and each approval it
  asks for, carries a badge saying where it runs ("on SSH: box", "on this
  computer"). "Show in terminal" under a command opens it and its output in
  a read-only Agent tab.

## Settings

KodAct's own settings file, `settings.json` in its config folder ("Open KodAct
settings" in the command palette writes one with every key):

| Key | Default | Does |
| --- | --- | --- |
| `remote.ssh.configFile` | `~/.ssh/config` | ssh config used to list and reach hosts (`ssh -F`) |
| `remote.ssh.extraArgs` | `[]` | more arguments for every `ssh` |
| `remote.serverInstallDir` | `~/.kodact` | where KodAct CLI goes on a remote |
| `remote.reconnect.maxAttempts` | `8` | reconnect tries before a remote shows as failed |
| `terminal.defaultShell` | first found | the shell a new terminal runs |
| `terminal.scrollback` | `10000` | lines kept above the screen |
| `terminal.fontSize` | `13` | the terminal's text size |
| `terminal.cursorStyle` | `block` | `block`, `bar` or `underline` |
| `kodact.askBeforeWebAccess` | `false` | web searches and page reads ask first, as other tools do |

Changes apply the next time they're used; no restart.

## Layout

- `src/theme.rs`: every colour, size, radius and font, in the app's one look (Calmly smooth, light and dark). Nothing else hardcodes them.
- `src/state.rs`: the app state, the transcript model, demo chats and the scripted reply.
- `src/backend.rs`: each chat's `kodact` process: launch, the stream-json events, permission answers.
- `src/forge_files.rs`: KodAct CLI's own files (commands, agents, skills, hooks,
  MCP servers, permissions, env, sandbox, plugin folders, KODACT.md), read and
  written exactly as KodAct CLI loads them; the Settings editors sit on it.
- `src/setting_profiles.rs`: settings profiles, passed to KodAct CLI as `--settings`.
- `src/diagnose.rs`: an endpoint's DNS, TCP, TLS, HTTP and key checks.
- `src/endpoints.rs`, `src/health.rs`, `src/secrets.rs`: endpoint profiles, their checks, and keys.
- `src/profile.rs`: your name and avatar on disk. `src/stubs.rs`: what isn't wired yet, and why.
- `src/web_view.rs`: the side panel's browser: a headless Chromium (Playwright's, else Chrome or Edge)
  shown live over the DevTools protocol, started through a guard (`--browser-guard`) so it closes
  with the app however the app ends.
- `src/browser_mcp.rs`: the browser tools for KodAct CLI's agents, served by this same program
  (`--browser-mcp`): navigate, state (numbered elements), click, type, press, select, hover,
  scroll, text, html, eval, wait, screenshot, console and tabs, on the page the panel shows.
- `src/assets.rs`: bundled icons (Lucide, ISC; the tool, server-2, chat and project-folder icons are Tabler, MIT, `assets/icons/LICENSE-tabler`) and animated icons (useAnimations, MIT, `assets/anim/LICENSE`; played by `ui/lottie.rs` and `ui/anim_icon.rs`). No font is bundled: every face is Anthropic Sans, read from the `fonts` folder beside the app (`fonts.rs`).
- `src/ui/`: one file per part:
  - the window: `workspace` (title bar, welcome), `sidebar`, `chat_view`,
    `message`, `markdown`, `composer`, `command_palette`, `onboarding`,
    `shortcuts`, `projects`, `rules_view`, `doc_pane` (a file in the side panel,
    beside or below the chat), `workbench` (the side panel's Plan, Files
    and Browser tabs), `browser_view` (the live browser in it), `agents_view` (sub-agents at work), `project_map`;
  - in a chat: `attachments`, `autocomplete`, `context_menu`, `tasks`,
    `approvals`, `versions`, `find_bar`, `terminal`, `file_card`;
  - Settings: `settings` (the window and its nav, General, Models, About),
    `diagnostics`, `profiles_editor`, `slash_commands`, `agents_editor`,
    `skills_editor`, `hooks_editor`, `mcp_editor`, `permissions_editor`,
    `sandbox_editor`, `env_editor`, `memory_view`, `plugins_editor`,
    `planned` (Network), `guide`, and `editor_kit`, the pieces they share;
  - the brand: `kodact_mark` (KodAct's mark, a step then a chevron, at rest
    and working, and the wordmark, the mark then KodAct with its Act in the
    theme's colour; its two strokes are SVGs drawn from its geometry and
    tinted from the theme). The wordmark heads the sidebar always, the
    project under it.
- `scripts/make_ico.py`: `assets/kodact.ico`, KodAct's `./<` mark alone on a
  transparent ground (burgundy and white, each stroke on a dark keyline, so it
  reads on any wallpaper), each size Windows asks for drawn on its own;
  `--preview out.png` shows it on light, dark and busy desktops.
- `scripts/screenshots.sh`: light and dark screenshots of every screen (see below).
- `.github/workflows/windows.yml`: fmt, clippy (`-D warnings`) and tests on
  Linux for every push and pull request; the Windows build and tests.

## End-to-end test

```
cargo build && scripts/e2e/chat.sh              # into target/e2e-chat/
```

One real chat, start to finish: the app on a virtual display, the real
KodAct CLI (`KODACT_CLI_BIN`, default `../kodact/target/debug/kodact`) and a
scripted model (`scripts/e2e/chat_model.py`). It sends a message, allows
each permission the reply asks for, sends a follow-up, then checks what
happened rather than how it looks: the files written, a workbook made by the
office-documents skill's tool on the Python the app hands the session, the
order of the tool calls, that nothing ran before it was allowed, and that
both replies are in the saved chat. It exits 1 naming each check that
failed. `scripts/e2e/real_kodact.sh` drives the browser tools the same way.

## Screenshots

```sh
cargo build && scripts/screenshots.sh            # into screenshots/
```

It runs the app on a virtual display (Xvfb `:99`, 1280×860) in demo mode
with a throwaway config folder, drives it with `xdotool`, and saves
welcome, chat, map, split, projects and every Settings section, light and
dark. It needs Xvfb, xdotool, ImageMagick and a Vulkan driver (without a
GPU, Mesa's lavapipe: `mesa-vulkan-drivers`). Linux only.
