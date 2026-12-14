# Critique: text that writes itself in (`src/ui/reveal.rs`)

## Run 1 (2026-12-14), Linux under Xvfb, 1440x900, 30 fps captures

Seen only on Linux under Xvfb with software Vulkan (lavapipe). Not seen on Windows.

What was recorded (frames 33ms apart, x11grab):

- A long mixed demo reply streaming (heading, inline code, callouts, a table, a list), dark and light.
- Typing "show the reading styles" into the composer, one key every 120ms.
- The sent bubble as it appears.
- The same with `KODACT_SLOW_MOTION=8` and with `KODACT_REDUCED_MOTION=1`.

Measured on the frames (ink of a newly drawn pixel on its first frame, as a share of its final ink):

| Run | Composer, median first frame | Reply, median first frame |
|---|---|---|
| Dark | 0.55 (min 0.36) | 0.56 |
| Light | | 0.38 |
| Slow motion x8 | 0.38 (min 0.34) | 0.36 |
| Reduced motion | 1.00 (min 0.99) | 1.00 |

The fade starts at the 0.35 token (anti-aliasing and the 33ms capture step put the normal runs a little above it), and reduced motion shows text at once.

| # | Heuristic | Score | Note |
|---|---|---|---|
| 1 | Visibility of system status | 4 | The newest words are the faint ones: you see where the reply is without a cursor or a glow |
| 2 | Match with the real world | 3 | Reads like ink settling; no colour, no movement of the letters |
| 3 | User control and freedom | 4 | Animate text in Settings and the palette; reduced motion is honoured |
| 4 | Consistency and standards | 3 | Same clock for chat, agents panel, command window and tool output; structure (callout box, table frame) still appears whole before its text |
| 5 | Error prevention | 3 | A reply that ends early still writes in to its end; nothing is cut |
| 6 | Recognition over recall | 3 | |
| 7 | Flexibility and efficiency | 3 | Old chats, scroll-back and long replies opened mid-stream show at once |
| 8 | Aesthetic and minimalist design | 3 | Calm; the only jump is block chrome popping in ahead of its words |
| 9 | Error recovery | 3 | |
| 10 | Help and documentation | 3 | The setting's hint says what it does |
| | **Total** | **32/40** | Good |

Priority issues:

- P2: block chrome pops. A callout's box, a table's frame and a code block's background appear at full strength the moment their first character arrives, and only the text inside fades. Fading the block surface with its first line would finish the effect.
- P2: an unfinished Markdown link shows its raw source (`[the harness notes](https:/`) until it closes. This comes from the parser, not the reveal, and was there before.
- P3: the sent bubble rises at the same moment the side panel opens on a first message, so the bubble also slides sideways. The rise itself is 4px and settles in about 7 frames.
- P3: an idle, settled chat still repaints because of the spinning context ring (11%) in the session tab and composer. With Animate text off, idle CPU was the same (2755 vs 2782 ticks in 10s), so the reveal asks for no frames once settled; the ring is older.

Files: frames are in the project folder under `kodact-screens/text-reveal/`.
