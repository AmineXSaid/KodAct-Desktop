# Component spec

Each entry gives the file (existing ones are **extended**, new ones are
**new**), what it shows, its states, its numbers and its behaviour. Numbers
are the mock's. `TOKENS.md` says which theme token each maps to. Look at
the matching file in `reference/` while building.

Before writing any part, read the existing file, `state.rs` for its data,
and `.claude/rules/ui.md`. Extend what's there. Don't write a second
version of something the app already has.

Features with no engine behind them yet (the CLI doesn't send that data)
show the mock's demo data in `state.rs` and a toast on actions that would
need the engine, as `CLAUDE.md` asks. Each entry says which it is.

---

## 1. One signal per job (all files)

This is the rule behind the design, so check it in every phase.

| Signal | Shown in | Nowhere else |
|---|---|---|
| It's working | the working line under the turn (strike + what it does + elapsed + tokens), and the chat's sidebar row (strike) | no title-bar run chip, no floating tasks pill over the transcript, no live bar inside the plan card, no glow on the composer |
| It needs you | the card in the transcript (rose ring), the sidebar row (rose dot, "you" or "asks"), the title-bar badge with its count, and the ribbon's rose tick | — |
| Done | ink: the dot cools, the plan item is crossed out, the goal check lists what's met | not green: green is only for added lines and passing tests |

If the app already shows any of the "nowhere else" items (the tasks pill,
`tasks.rs`), make it opt-in or remove it from the transcript corner, and say
which you did.

## 2. Heat rail: extended `heat_rail.rs`, `work_group.rs`

- A work group: a 28px header button (chevron 12px, which turns 90° when
  open, a bold summary, and a size in the data face, e.g. `1m 48s` or
  `+48 −9`) and a rail under it.
- The rail: indent 20px, a 1px line 3px from the left, from 12px below the
  top to 12px above the bottom. Each step is a `quiet_line` row with a 7px
  dot centred on the line.
- Dot states: running = `heat` fill with a 3px `heat_wash` ring and a 10px
  `heat` blur; done = `text_muted` fill; failed = `danger`; waiting on you =
  `accent` with a 3px `accent_soft` ring; stopped = `warning`.
- A step: icon 12px, label (verb, then the object in bold or as a code tag),
  and on the right a time or a diffstat in the data face.
- Cooling, the live rail's glow and the spark: `MOTION.md`.
- Engine: real (tool calls already stream).

## 3. Strike mark: `activity.rs`, or wherever the working mark lives

The four-dot diamond from `MOTION.md`, at 12px (rows, pills) and 14px (the
working line). One component, used in every place work is shown. Engine:
real.

## 4. Turn map (heat ribbon): new `turn_map.rs`, in `chat_view.rs`

- An 18px-wide strip at the transcript's right edge, 18px from its top and
  bottom, 4px from the edge. The track is 2px of `border`, centred.
- One tick per top-level block of the chat (your message, a reply
  paragraph group, a work group, a card), placed at its offset ÷ the content
  height × the strip height. It's at least 3px tall, 4px wide (6px on
  hover), and rounded.
- Tick colours: you = `text_muted`; done = `border_strong`; live = `heat`
  with a 6px `heat` blur; needs you = `accent` with a 6px `accent` blur.
- A thumb over the ticks shows the visible part: a 10px rounded rectangle,
  `hover` fill, 1px `border_strong` ring (`text_subtle` on hover).
- Hover a tick: a tooltip to its left with the block's label ("You · the
  ask", "Needs you · run cargo bench", "Plan · 4 of 5"). Click a tick:
  scroll that block to the centre. Click the track: scroll there.
- Recompute on content change and scroll only. Never per frame.
- Engine: real (derived from the transcript).

## 5. Jump to latest: extended `chat_view.rs`

- The transcript keeps following the end only while you're within 160px of
  it. Scroll further up and it stops following.
- Then a pill appears, centred 14px above the transcript's foot: 30px high,
  `surface`, a 1px edge and a lift, the `arrow-down` icon and "Jump to
  latest". An 6px `heat` dot shows once something new arrives below.
- Click it: scroll to the end smoothly, and following resumes.
- Engine: real.

## 6. Permission card: extended (`message.rs` and `approvals.rs`)

- A card in the transcript: `surface`, a 1px ring in `accent` at 45%, a 4px
  outer ring in `accent_soft`, and a lift.
- Title row (12px, 500, accent): shield icon, "Permission · bench wants to
  run a command", and the time it has waited on the right (data face,
  ticking).
- The question (15/22, 500, `text_strong`): "Run the scroll benchmark in
  WSL?"
- The command in a well (`inset`, data face 12.5px): `$ cargo bench --bench
  scroll -- --save-baseline after`. It scrolls sideways if long and never
  wraps.
- **Facts** (12.5px, `text_muted`, each with a 12px icon): what it writes
  ("Writes target/criterion only"), how long ("About 90 s"), and where data
  goes ("Nothing leaves this machine"). Show only facts the CLI gives or the
  app can tell for certain (the folder, the host). Never invent one.
- Actions (on a slightly sunk strip under a hairline): **Allow once Y**
  (the one filled button, `accent_fill`), **Always allow cargo bench A**
  (outlined), then flexible space, and **Deny N** (ghost).
- Keys Y, A and N answer while the card is waiting and focus isn't in a text
  field. They're GPUI actions, bound in `main.rs` and listed in the palette.
- Answered: the card folds away, and a 28px line takes its place, with a
  check (or an x for Deny) and "Allowed once: **cargo bench** · by you" with
  the time on the right.
- While it waits: the working line says "Waiting for you" in `accent`, with
  "Y allow once · N deny" in keycaps. The strike turns still and rose. The
  sidebar row shows a rose dot and "you". The ribbon gets a rose tick. The
  badge counts it.
- Engine: real (permissions exist). The facts depend on what the CLI sends.

## 7. Needs you inbox: extended `approvals.rs` (plus `question_card.rs`)

- The badge (title bar, only while something waits): 24px pill,
  `accent_soft` fill, accent text, the bell-ring icon, "1 needs you" or "2
  need you", and the `Ctrl J` keycap. It rings once whenever a new ask
  arrives.
- Click it or press **Ctrl J**: a 400px popover under the badge (`surface`,
  12px radius in the mock, use the theme's popover radius, edge, lift). The
  header (40px) reads "Needs you" with the inbox icon, and on the right
  "answers go straight to the chat".
- One row per waiting ask, oldest first, **from every chat**: the chat's
  name with its state mark and the age on the right, then the ask in 13.5px
  `text_strong`, then its answers as buttons.
  - Permission: **Allow once Y** (filled), **Deny N** (ghost). The same
    answer as the card. Answering one answers the other.
  - Question from the agent (multiple choice): one button per choice (the
    first or recommended one filled), plus **Open chat**.
  - Free-text question: a one-line field and Send, plus Open chat.
- Answering slides the row out. When none are left: "Nothing needs you.
  Chats keep working." Then the popover closes and the badge goes.
- Esc or a click outside closes it.
- Engine: permissions are real. Questions need the CLI's question events
  (`question_card.rs` shows what's already supported). Answering a question
  in place needs the same path the card uses.

## 8. Diff-line comments: new `review_bar.rs`, extended diff view

- Hover a line in a diff: a 2px `text_subtle` mark on its left edge, and a
  small "Comment" chip on its right.
- Click a line: a box opens under it (`surface`, top and bottom hairlines,
  10px padding), with a 52px-tall field ("Comment on line 214. KodAct reads it
  with your next message.") and **Cancel** (ghost) and **Comment**
  (filled).
- Saved: the comment shows under the line with your avatar (20px).
- Above the composer (in the dock, under the goal strip): a 34px **review
  bar**: pen icon, "**1 comment** on markdown.rs · goes with your next
  message", and on the right **Send now** and **Discard**.
- Sending your next message, or Send now, sends the comments with it, as a
  quoted block per comment (`file:line`, the line's text, your comment).
  Then the bar goes.
- Engine: no change needed (it's text in your message).

## 9. Goal check: new `goal_check.rs`, extended `goal_bar.rs`

- The goal strip (above the composer, 34px, top corners rounded): `/goal` in
  the data face, the goal in bold, and on the right three 10×4px bars (met
  = `text_muted`, checking now = `heat` with a blur, not yet = `border`) and
  "2 of 3 met · CI running".
- When a turn ends with a goal set, a card in the transcript: "Checked
  against your goal" with "2 of 3 met" on the right, then one 30px row per
  criterion: a mark (drawn check / strike / empty), the criterion
  (13.5px, `text_strong`), and its **evidence** on the right in the data
  face ("7.9 ms · bench", "+121 −13", "CI run 4812" in `heat` while
  checking).
- Engine: today `Goal` holds a condition, a status and the last check's
  text. Per-criterion evidence needs the CLI to send criteria. Until then,
  show one row with the last check's text as its evidence, and keep the
  mock's three rows as demo data.

## 10. Measurement card: in `message.rs` (from a structured result)

- "Frame time, 200-block chat", "median of 120 frames" muted, and "WSL ·
  release" on the right.
- Two rows (label column 52px, the bar, value column 64px right-aligned in
  the data face): Before 26.3 ms (bar in `text_subtle`), After 7.9 ms (bar
  in `success`). The bars share one scale, 0 to 30 ms, with ticks 0, 10, 20
  and 30 under them.
- A dashed `text_muted` budget line at 8.3 ms, labelled "8.3 ms · 120 fps"
  **above** the bars (never over the axis).
- Draw it with `canvas` and one scale for bars, line and ticks.
- Engine: needs a structured result. Until then, demo data only.

## 11. Used in this chat: extended `session_panel.rs`

- A list, not a diagram. One 30px row per source: kind (Model, Shell,
  Agent, Skill, MCP) in `text_subtle`, the name, a count or state in the
  data face ("38 calls", "6 runs", "done", "reading"), and when it was last
  used ("now", "2m").
- When the chat calls a source, its row warms (`heat_wash` fill, the count
  in `heat`) and cools over `cool_ms`.
- Engine: real (tool calls name their source).

## 12. Sidebar rows: extended `sidebar.rs`

- The state mark on the left: a strike while working, a rose dot (with a
  slow ping) when it needs you, an ink dot when it finished since you last
  looked, a faint dot when idle.
- On the right in the data face: the age, or "you" or "asks" in `accent`
  while it waits.
- A row whose ask you can answer opens the inbox when clicked on its dot.

## 13. Composer and dock: extended `composer.rs`, `queued.rs`

- Typing while KodAct works and pressing Enter **queues** the message (a 36px
  row on `sunk`: a count badge, the message, "Sends when KodAct finishes",
  **Send now**, **Edit**, and remove with the trash icon). It folds shut when
  sent.
- Send and Stop are one button: the arrow and the square trade places
  (the square turns in from −45°, the arrow lifts out), 200ms out.
- Esc stops. The working line then reads "Stopped by you", with
  **Continue**.

## 14. Command palette: extended `command_palette.rs`

- Fuzzy match. Matched letters are bold, in `text_strong`, with an accent
  underline 3px below. Consecutive matches and word starts rank higher.
- Groups: Actions, Side panel, Chats, Models, Modes.
- Add the new actions: Open what needs you (Ctrl J), Allow / Deny the
  waiting permission, Jump to latest, Send review comments.
- Every new shortcut is a GPUI action bound in `main.rs` **and** listed
  here, as rule 3 in `CLAUDE.md` asks.

## 15. Animated icons: new `lottie.rs`, `anim_icon.rs`

`LOTTIE_PLAYER.md`. Static Lucide icons stay where nothing changes state
(tool rows, file icons, most chips).

## 16. Browser surfaces

Selection colour (`accent` at 30% dark, 18% light), the caret (`accent`),
focus rings (2px `accent`, 2px offset, the control's own radius) and
scrollbars all come from tokens. Numbers that line up use tabular figures.
