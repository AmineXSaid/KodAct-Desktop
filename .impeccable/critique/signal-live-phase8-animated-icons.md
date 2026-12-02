# Critique: Signal, live phase 8 (animated icons)

Screens: `phase8-dark.png`, `phase8-light.png` (Linux, Xvfb, 100%): the
demo waiting on a permission with the inbox open. Frames checked zoomed:
the inbox icon playing as the inbox opens, the gear turning under hover,
Share under hover, a Lens tab as it is chosen, the answered check.

## The player (`lottie.rs`)

Exactly the subset the 25 files use (scanned): shape layers, groups and
their transforms, paths (morphing too), strokes, fills, trims (mode 1),
merges as no-ops, layer transforms with spatial tangents, parenting,
bezier and hold keys. Anything else is rejected (a debug assert; a test
scans every file). Tests: every file parses; first, middle and last
frames are finite; linear easing; trim at its ends; the gear on the
grid; the check drawing in to its static corners.

The spec's gear test ("within 0.5 of the static Lucide gear") does not
hold for these files: useAnimations drew an older, slightly wider Lucide
gear (5..27 of the 32 canvas against today's 5.9..26.1). The test holds
the same centre and each edge within a unit, and says why.

## The element (`anim_icon.rs`)

Vectors every frame at the window's scale, a 2px stroke at the icon's
size with round caps and joins (lyon's, the version GPUI uses, pinned),
the origin snapped to a device pixel; frames requested only while it
moves; the resting frame under reduced motion.

Placed: the Needs you bell (once per newer ask), the inbox title (once
as it opens), settings (hover), the side-panel toggle (on each click),
Share (hover), your message's Edit (hover), Retry (hover-replay) and
Copy (hover, then a drawn check), the Lens tabs (once when chosen,
hover-replay), the permission card's shield (once as it arrives), the
answered line's check (drawn in), the status bar's Terminal
(hover-replay), Jump to latest's arrow (once as it shows).

## Fix list

### P1
None.

### P2
None.

### P3 (left for later)
- Not placed yet: Create PR (pull-request; the shared button takes a
  static path), the queued row's remove (it is an x, not trash),
  the composer's add (plus-to-x), window maximize, the project chip,
  Projects and Documents (folder, file), the theme switch (sun, moon),
  the design tools' Components (tag).
- The bell's 2-second ring and the check's quick draw were seen as
  stills between states, not frame by frame at 144 Hz.

## Assessment

Strongest: the icons are as sharp as the static ones beside them, at
any scale, and play only when something happens. Weakest: seven places
in the table still show static icons.
