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
