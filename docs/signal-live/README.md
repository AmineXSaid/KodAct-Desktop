# Signal, live: the implementation handoff

This folder turns the browser mock `design/signal-live.html` into a build plan
for the Rust app (GPUI through `gpui-kit`). Give an implementing model
`PROMPT.md` as its brief. It points to everything else here.

| File | What it holds |
|---|---|
| `PROMPT.md` | The brief to paste: goal, ground rules, phases, skills, how to check each phase. |
| `SPEC.md` | Every component: what it shows, its states, its numbers, its behaviour, the file it lives in. |
| `TOKENS.md` | Each mock token mapped to `src/theme.rs`, the new tokens (light and dark), and the decisions to confirm. |
| `MOTION.md` | Every animation: trigger, property, duration, curve, reduced motion, and how to do it in GPUI. |
| `LOTTIE_PLAYER.md` | The animated icons: the Lottie subset the 25 icons use, the player's design and its tests. |
| `ACCEPTANCE.md` | The checklist a phase must pass, and how to compare the app with the references. |
| `reference/` | Screenshots of the mock's window at 2x, dark and light, one per state. |

Also in the repo:

- `design/signal-live.html` is the mock. Open it in a browser: it plays a
  scripted turn, and every control works. Press **Components** to label each
  region with its `src/ui` file.
- `assets/anim/` holds the 25 animated icons as Lottie JSON (useAnimations,
  MIT, `assets/anim/LICENSE`) and `index.json` (each file's source name,
  interaction, frames and frame rate).

## Reference screenshots

The window only, 2880×1760 (1440×880 at 2x). Dark: `dark-00` to `dark-07`.
Light: `light-01`, `02`, `03` and `05`.

| File | State |
|---|---|
| `00-components` | At rest, each region labelled with its file |
| `01-running` | Tests streaming, the live rail glowing, the plan at 3 of 5 |
| `02-permission` | The permission card waiting, rose in the sidebar, the ribbon and the badge |
| `03-inbox` | The Needs you inbox open, with two asks from two chats |
| `04-diff-comment` | A comment being written on a diff line |
| `05-done` | The finished turn: measurement, reply, changed files, goal check, the queued message sent |
| `06-palette` | The command palette with a fuzzy match highlighted |
| `07-jump-to-latest` | Scrolled up while the turn moves: the Jump to latest pill |

The mock uses Inter as a stand-in for the bundled Anthropic Sans, and CSS
pixels where the app has tokens. Match the design, not the browser's numbers:
`TOKENS.md` says which wins where.
