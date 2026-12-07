# The opening

Clip: intro-dark.gif; frames: intro-dark-frames.png, intro-light-frames.png
(1/12 s apart). Linux, Xvfb, debug build on software rendering: frames are
slower and fewer than on a real GPU; the timeline is clock-driven, so it
keeps its length and skips frames rather than stretching.

Timeline (ms after the first frame drawn):
- 0-1135: the mark's own `Arriving` (activity3d.rs, the owner's design),
  1.5x: the dot, then the slash spinning in, then the angle, white hot,
  cooling into the mark's colours as it swings to rest. A burgundy bloom
  swells behind it with the heat and settles to a glow.
- 700-1050: "KodAct" rises 8 px under the mark (ease out).
- 1150-1600: the mark flies to the title bar's mark and shrinks to 16 px
  (ease in-out); the curtain (the chat's own ground) and the name fade
  (ease in), revealing the app, loaded underneath from the start.

Rules kept: one sequence, under 1.6 s; leads with the mark; skippable by any
key or click (the keystroke does not leak into the composer); reduced motion
and KODACT_NO_INTRO never play it; not over the first-run welcome, which has
its own landing; clock starts on the first frame drawn.

Seen: dark and light, both cool to the mark's colours; the bloom reads as
light, not a disc. Watch on Windows: the frame rate of the 3D pieces at 128 px.
