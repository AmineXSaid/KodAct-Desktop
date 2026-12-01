# Critique: Signal, live phase 5 (diff-line comments, review bar)

Screens: `phase5-dark.png`, `phase5-light.png` (the box open under a line),
`phase5-saved-dark.png` (saved, with the review bar). Linux, Xvfb, 100%.
Compared with `docs/signal-live/reference/dark-04-diff-comment.png`.

## Checks

- Hover a diff line: a 2px mark on its left edge, a "Comment" chip on its
  right. Click: a box under it (surface, hairlines above and below, 10px
  padding), a field two lines tall with the placeholder, Cancel (ghost)
  and Comment (filled, Ctrl Enter). It rises 4px as it fades in (200ms).
- Saved: the comment under its line with your 20px avatar.
- The review bar in the dock under the goal strip: pen, "1 comment on
  markdown.rs · goes with your next message", Send now, Discard; it rises
  4px the first time it shows.
- Your next message (or Send now) carries the comments first, a quoted
  block each (the file, the line with its +/-, your words); the bar goes.
  Never with a slash command. "Send review comments" is in the palette.

## Fix list

### P1
None.

### P2
None.

### P3 (left for later)
- The quote names the file but no line number: the CLI's edits carry the
  changed text, not where it sits in the file, so the app can't tell it
  for certain. The quoted line itself anchors it.
- A saved comment can't be edited or removed on its own; Discard drops
  all of a chat's comments.

## Code review (low)

One finding, fixed: a send that stopped on an attachment still being
prepared had already taken the comments, losing them. They are taken
only once nothing can stop the send.

## Assessment

Strongest: commenting is one click on the line, and the bar says plainly
where the comments go. Weakest: no file line numbers (engine data).
