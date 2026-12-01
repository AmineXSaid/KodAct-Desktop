# Brief: build "Signal, live" into KodAct

Paste everything below the line into a fresh session in this repository.

---

You're implementing the "Signal, live" design in the KodAct desktop app:
Rust, GPUI through `gpui-kit` (pinned `=0.7.1`, GPUI snapshot `gpui-pre`
0.3.8), and gpui-component. The design is finished, and your job is to
build it so the result is **as good as the mock or better**. Never cruder,
never blurry, never with a signal or a state missing.

## Read first, in this order

1. `CLAUDE.md`, `.claude/rules/ui.md`, `.claude/rules/theme.md`. They
   override anything below if the two conflict, and you say so when they
   do.
2. `docs/signal-live/README.md`, then `SPEC.md`, `TOKENS.md`, `MOTION.md`,
   `LOTTIE_PLAYER.md` and `ACCEPTANCE.md`.
3. Open `design/signal-live.html` in a browser (Playwright's Chromium is
   installed) and watch the whole turn. Press **Components** to see which
   `src/ui` file owns each region. The PNGs in `docs/signal-live/reference/`
   are the same states at 2x.
4. The code you'll extend: `src/theme.rs` (the "KodAct additions" section),
   `src/ui/motion.rs`, `heat_rail.rs`, `work_group.rs`, `activity.rs`,
   `approvals.rs`, `question_card.rs`, `goal_bar.rs`, `session_panel.rs`,
   `sidebar.rs`, `chat_view.rs`, `composer.rs`, `queued.rs`,
   `command_palette.rs`, `context_ring.rs` (a `canvas` + `PathBuilder`
   example), `src/assets.rs` and `src/main.rs` (actions and key bindings),
   and `src/state.rs` for the data each one reads.

## Ground rules

- **Extend, don't duplicate.** Most parts exist in some form. Find the
  existing file and grow it. A second inbox or a second heat rail is a bug.
- **Tokens only.** Every colour, size, radius, duration and font comes from
  `cx.theme()`. Add the new tokens from `TOKENS.md` in the "KodAct
  additions" section, light and dark. Never change an existing token's value
  without asking.
- **Ask before you decide D1–D4** (`TOKENS.md`). Use the defaults written
  there until the owner answers, and say you did.
- **Engine honesty.** Where the CLI doesn't send the data yet (per-criterion
  goal evidence, structured measurements, permission facts), use demo data
  in `state.rs` and show a toast on actions that need the engine. Never
  invent facts on a real permission card.
- **Licences.** Write everything yourself. You may read Zed's source to learn
  GPUI, but never copy from its GPL crates. The animated icons are
  useAnimations (MIT, `assets/anim/LICENSE`), so add them to the app's
  licence list. Add no dependency that isn't Apache-2.0, MIT, BSD, ISC or
  similar, and pin exact versions.
- **Crisp at every scale.** Vector paths every frame, never a cached bitmap.
  Hairlines are one device pixel. Icons only at 12, 14, 16 and 20px, with
  Lucide's 2px stroke.
- **Motion** goes through `motion::played(ms)`. Respect
  `KODACT_REDUCED_MOTION=1` (still frames, every state change still shows).
  No loop runs off screen.
- **One signal per job** (`SPEC.md` §1). If you add a second place that says
  "working", you've regressed the design.
- **Shortcuts** are GPUI actions with bindings in `main.rs`, and each one is
  also in the command palette.
- `cargo build` with zero warnings and `cargo test` green before every
  commit. Commit per phase, on the branch you were given.

## Phases

Do them in order. Each ends with the checks in `ACCEPTANCE.md` and a commit.
Show the owner the screenshots after phases 1, 3 and 8.

0. **Decisions and tokens.** Ask D1–D4. Add `heat`, `heat_wash`, `heat_hot`,
   `tap_ms`, `cool_ms`, the new sizes and `ease_move`. Extend
   `palette_check.rs` to cover the heat colours. Regenerate system.md.
1. **Heat.** The strike mark everywhere work shows, the heat rail's dot
   states, the live glow and the spark, and **the cooling**. Remove the
   duplicate "working" signals (§1).
2. **Permission card.** Facts, Y/A/N, the fold into the answered line, and
   the waiting state across the working line, the sidebar row and the badge.
3. **Needs you inbox.** Answer in place, across chats, with Ctrl J. Questions
   included, as far as the engine supports them.
4. **Turn map and Jump to latest.**
5. **Diff-line comments** and the review bar.
6. **Goal check** card and the goal strip's bars.
7. **Used in this chat** list, the measurement card and the palette's new
   commands.
8. **Animated icons.** `lottie.rs` with its tests first, then
   `anim_icon.rs`, then each place in the table in `LOTTIE_PLAYER.md`.
9. **Whole-design pass.** Play the full turn (`ACCEPTANCE.md`, last
   section), compare each state with its reference, run the critique, fix,
   and report Windows versus Linux.

## Skills to use

Load each one when its phase starts, and follow it:

| Skill | When |
|---|---|
| `impeccable` (read `reference/craft-floor.md`, `reference/operate.md`, `reference/animate.md`, `reference/polish.md`) | before every UI edit; this is the project's quality bar, and KodAct is an Operate surface |
| `interface-design` | phases 1–7: hierarchy, depth, one focal point per view |
| `motion-system`, `animation-principles` | phases 0, 1, 8: tokens, curves, choreography, reduced motion |
| `micro-interaction-spec` | the permission answer, the inbox answer, a diff comment: trigger, rules, feedback, loops |
| `state-machine` | permission (waiting → answered → folded), inbox rows, the queue, Stop and Continue |
| `feedback-patterns`, `loading-states` | the working line, toasts, streaming, Jump to latest |
| `ui-design:color-palette` | phase 0, only if a heat value must move for contrast |
| `accessibility-audit` | phases 2, 3, 9: keyboard paths, focus, contrast, motion |
| `visual-critique:critique-screen` | the end of every phase, on light and dark screenshots |
| `run` | to launch the app and take screenshots; `scripts/screenshots.sh` runs it on Xvfb in demo mode |
| `code-review` | before each commit of phases 3, 5, 8 |
| `ui-ux-pro-max` | reference only: icons, UX rules and anti-patterns. Its palettes never override the theme |

## How to report

After each phase: what you built (by file), the screenshots (light and
dark) next to the references, the critique's P1 and P2 items and how you
fixed them, what you checked on Windows and what only on Linux, and any
decision you made without the owner. Be plain about anything you didn't
finish or couldn't check.
