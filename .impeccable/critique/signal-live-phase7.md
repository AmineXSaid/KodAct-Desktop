# Critique: Signal, live phase 7 (Used in this chat, measurement, palette)

Screens: `phase7-dark.png`, `phase7-light.png` (the demo after the bench),
`phase7-palette-dark.png` (Ctrl K, "pa"). Linux, Xvfb, 100%. Compared with
`docs/signal-live/reference/*-05-done.png` and `dark-06-palette.png`.

## Checks

- Used in this chat: a list, a 30px row per source (kind, name, count or
  state, when); the row called now warms (heat wash, count in heat) and
  cools over cool_ms when the call ends. Seen: Shell warm during the
  bench, then github warm during the CI watch while Shell cooled.
- Measurement card: read from the bench's own output (criterion's median
  and its change against the baseline): Before 27.0 ms, After 8.3 ms, one
  scale with ticks, the goal's 120 fps as a dashed budget line labelled
  above the bars; the bars grow from the left, the second 120ms later.
- Palette: groups Actions, Side panel, Chats (Models and Modes as their
  queries find them); matched letters bold in strong ink with an accent
  underline; the new actions are listed (Open what needs you, Allow /
  Deny the waiting permission, Jump to latest, Send review comments).

## Fix list

### P1
None.

### P2
None.

### P3 (left for later)
- "When" shows only what the app knows: "now" in use, an agent's age;
  other sources have no last-used time yet.
- The model row has no call count (the CLI doesn't report one).
- The underline sits at the font's underline position, not 3px below.

## Assessment

Strongest: the measurement is honest, drawn from the run's own report.
Weakest: last-used times for sources other than agents.
