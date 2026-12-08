# Lead marks, question in the composer, segmented fit

Seen on Linux only (Xvfb, lavapipe), light and dark. Not seen on Windows.

## Question card B
- The question now lives in the composer (`ask_panel.rs`): number keys pick,
  typing gives your own answer, Esc skips. The chat keeps one accent line,
  "Asked you about X ↓", with the hand mark a waiting call already uses.
- Verified: 1 picks, 2 picks without a click (the composer takes focus when
  a chat with a question opens), Esc gives "Skipped 1 question".

## Segmented control
- The track's corner is concentric with the selected segment (segment radius
  + 3px padding + 1px border), so the selected segment sits in the curve.

## Lead marks (`ui::lead`, `ui::lead_icon`)
- Before: the marks came in four sizes (12px glyph, 14px K mark, a 7px dot,
  a 20px tinted disc). Each line started its text at a different x, and
  "stopped" was amber like a warning.
- After: one 16px gutter with the glyph at 14, centred, and the text at
  24px on every quiet line: calls, thoughts, events, the working and
  waiting marks, asked, answered, agent rows. The thought and answer rules
  sit under the middle of the gutter.
- Colour: tool glyphs in subtle ink; "stopped" and Interrupted are muted (a
  stop you asked for is not a fault); only the first sentence of an event is
  strong; Continue is plain ink (red stays on error cards).

## Left for later
- Windows: the toast, the tray and close-to-tray are still unseen there.

## Follow-up: Continue, and the hand everywhere
- Continue was a red link adrift at the far right of the column. It is now
  a compact secondary button under the words it answers (Resume as well).
  An event's first sentence is in body ink, the rest muted.
- The hand marks "waits on you" in every place: the chat line, the sidebar
  row and group header (it replaces the breathing dot), the top bar pill
  (it replaces the bell; it waves once per new ask, still in reduced
  motion), and the OS notification title ("✋ Chat has a question"; GPUI's
  notification takes no image). Notification verified on the Linux session
  bus (dbus-monitor); Windows toast not seen.

## Follow-up: the hand in its own colour
- The hand was the brand burgundy, which also means Send and reads close to
  red. It now has its own token, `waits` (teal: #0b7569 by day, #5cd0c0 at
  night) with `waits_tint`, a hue nothing else uses: the hand, "Asked you…",
  the sidebar's "Question ·", "Waiting for you" and the "1 needs you" pill.
  AA contrast checked in palette_check.
