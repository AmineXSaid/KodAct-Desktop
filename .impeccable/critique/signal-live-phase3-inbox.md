# Critique: Signal, live phase 3 (Needs you inbox)

Screens: `phase3-dark.png`, `phase3-light.png` (Linux, Xvfb, 100%), the demo
with two asks from two chats, opened with Ctrl J. Compared with
`docs/signal-live/reference/{dark,light}-03-inbox.png`. Answering was
checked in place (a choice, then Allow once), in slow motion for the
slide-out, through to the empty state and the close.

## Checks

- Badge: 24px rose pill, bell, "2 need you", the Ctrl J keycap; only while
  something waits.
- Inbox: 400px under the badge; "Needs you" with "answers go straight to
  the chat"; one row per ask from every chat, oldest first, each with its
  chat, state mark and age; a permission's Allow once / Deny (Y and N shown
  for the chat you are in), a question's choices plus Open chat.
- Answering one answers the other: the inbox calls the card's own path.
- The answered row slides 12px right and fades (200ms, in); with nothing
  left, "Nothing needs you. Chats keep working.", then it closes and the
  badge goes. Esc or a click outside closes it.
- Ctrl J opens it; Jump to latest moved to Ctrl End (sheet, README,
  palette, tooltip updated).

## Fix list

### P1
None.

### P2
- **The ask did not wrap and ran off the edge** (Composition). Fixed: the
  words wrap; the command sits on its own line in the data face.
- **The inbox dropped 10px when the badge went** (Composition). Fixed: the
  badge's slot keeps its height.

### P3 (left for later)
- GPUI breaks a line before a closing "?" when the word fills the line.
- A free-text question would need a field in the inbox; the engine's
  questions always offer choices, so these open the chat instead.
- The bell does not ring yet; phase 8 (`bell-ring`, once per new ask).
- The inbox can't scale in from its corner (no transform on a div): it
  fades in and rises 4px.

## Assessment

Strongest: one place answers everything, honestly the same answer as the
card. Weakest: the slide-out is subtle at normal speed (ease-in over
200ms), as the mock has it.
