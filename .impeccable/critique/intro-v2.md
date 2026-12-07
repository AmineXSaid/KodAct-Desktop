# The opening, v2 (motion review)

Seen on Linux only (Xvfb + lavapipe, filmed at 20x slow and played back at 60 fps). Not yet seen on Windows.

Against the motion system (`motion-system`):

- **Tokens.** v1 ran on private numbers (1600/1150/450/350 ms). v2 runs on theme tokens:
  `opening_ms` 1250, `opening_stagger_ms` 35, `opening_flight_ms` 330, plus the existing
  slow 280 (each letter's rise) and fast 120 (the settle). The curves are named in `motion.rs`:
  `ease_out` (entering), `ease_move` (travelling), `ease_leave` (leaving, new).
- **Dead time.** The mark's arrival is squeezed into 800 ms (was 1135); the whole opening went
  from 1.6 s to 1.25 s.
- **Choreography.** The name rises letter by letter from behind a mask, 35 ms apart (the skill's
  30–50 ms), leading with K. A hairline of accent light passes under the name (head on the out
  curve, tail on the move curve) as the last letter lands. The mark lifts and glides along an
  arc to the title bar, shrinking ahead of its travel, and swells slightly on landing before
  settling. The curtain leaves on the accelerating curve during the flight.
- **Removed.** The burgundy bloom (a generic glow).
- **Reduced motion.** Unchanged: never plays. Any key or click skips it.

High-priority items: none open. Left out: the app rising 6 px under the curtain (the root has
no transform in GPUI without relaying out the whole tree).
