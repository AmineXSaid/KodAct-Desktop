# Critique: Signal, live phase 4 (turn map, Jump to latest)

Screens: `phase4-dark.png`, `phase4-light.png` (Linux, Xvfb, 100%), the demo
turn scrolled up while it works. Compared with
`docs/signal-live/reference/dark-07-jump-to-latest.png`.

## Checks

- Ribbon: 18px strip, 18px from the transcript's top and foot, 4px from
  its edge, a 2px hairline track; one tick per block (your message, a
  reply, a run of work, the plan, a card): you in muted ink, done a strong
  hairline, live ember with a 6px glow, needs you rose with a 6px glow.
  The thumb (10px, hover fill, strong ring) shows the part in view.
- A tick names its block on hover ("Plan · 3 of 5", "Needs you · cargo
  bench"); a click puts it in the middle; a click or drag on the track
  scrolls. The ribbon replaces the thin scrollbar.
- Worked out only when the view renders (content or scroll changed), from
  where each message and each reply row was last laid out.
- Following holds within 160px of the end; further up the pill shows,
  centred 14px above the foot, with an ember dot once something new lands;
  a click glides to the end (280ms, move) and following resumes.

## Fix list

### P1
- **Crash: the scroll handler measured the list while the list was still
  borrowed** (a RefCell panic on the first wheel scroll). Fixed: the
  handler only notes "following"; the distance is measured in render.

### P2
None.

### P3 (left for later)
- Ticks widen on hover at once, not over 120ms.
- The tooltip uses the app's tooltip, which waits a moment; the spec asks
  for none.
- A message not yet drawn is placed with the average height, so far-off
  ticks shift a little the first time their part is scrolled into view.

## Assessment

Strongest: one glance shows where the live work and the ask are in a long
chat. Weakest: tick placement for never-drawn messages is an estimate.
