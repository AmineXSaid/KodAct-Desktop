# Motion

The idea that runs through the window: **work is heat**. Running work glows
ember. The moment a step lands it flashes hot, then cools to ink. Rose means
you're needed. Everything else in the motion is feedback: it confirms an
action or explains a change, and it's quick.

Rules:

- Every duration goes through `ui::motion::played(ms)`. With
  `KODACT_REDUCED_MOTION=1` that's 1ms. Loops stop and show a still frame,
  but **every state change still shows** (a dot still turns ink, a card
  still folds, instantly).
- Check each one frame by frame with `KODACT_SLOW_MOTION=8`.
- Animate opacity, position, scale, colour and shadow. Never animate a
  layout size frame by frame when a fold (below) does the job.
- Nothing loops off screen. A loop stops when its view is hidden or
  scrolled away.
- Things you do many times a day (palette, shortcuts, tab switches) get
  feedback, not choreography: 120ms or less.

Curves: **out** = `ease_out_quint` (the mock's `.16,1,.3,1`), **move** =
ease-in-out cubic (`.65,0,.35,1`, add as `ease_move`), **in** = `k*k`
(leaving, already `leave()` in motion.rs).

## The showpiece: cooling (`heat_rail.rs`)

A step goes from running to done.

| Time (of 900ms, `cool_ms`) | Dot fill | Dot ring and glow | Dot scale | Label colour |
|---|---|---|---|---|
| 0% | `heat_hot` | 5px ring in `heat_wash`, 14px blur in `heat` | 1.35 | `text_strong` |
| 30% | `heat` | 3px ring in `heat_wash`, 8px blur in `heat` | 1.0 | in between |
| 100% | `text_muted` (the done ink) | none | 1.0 | `text_muted` |

Curve: out. In GPUI: `with_animation(("cool", step_id), Animation::new(cool), |el, k| …)`,
interpolating the three colours across the 0–0.3 and 0.3–1 ranges, and
`box_shadow` for the ring and glow. Key the animation id by the step's id,
so it plays once when the step turns done and never on re-render.

The rail itself: while any step in the group is running, the 1px rail shows
a gradient from transparent to `heat` at 65% of its height, with an 8px
`heat` blur. When the group ends, that glow fades out over `cool_ms` and
the plain hairline (`colors.border`) is left. A **spark** runs down the live
rail: a 3×22px rounded bar, transparent → `heat_hot` → transparent, from top
to bottom in 2.2s, fading in over the first 20%, looping while live. Reduced
motion: no spark, no glow fade, instant.

## The strike mark (activity: working line, sidebar, plan, agent pill)

Four dots (3.4px, 4px in the large 14px version) in a diamond, 12px box.
Every 1.2s a "blow" lands:

- At 12%, each dot moves 1.6px toward the centre, scales to 0.78 and turns
  `heat_hot` with a 6px `heat` blur.
- By 34% it's back at rest in `heat`.
- Curve: out.

Every 2.4s the whole diamond turns 90°, as an instant step, not a spin, so
the rhythm never reads as a spinner. When it waits on you, the dots are
`accent` and still. Reduced motion: still dots in `heat`.

## Arrivals and folds

| What | Trigger | Motion | Duration, curve |
|---|---|---|---|
| A new step on a rail | the CLI reports a call | opacity 0→1, rises 4px | 200, out |
| Permission card | a permission request arrives | opacity 0→1, rises 8px, scale 0.985→1, the rose ring grows from 12px out | 280, out |
| Permission answered | Y, A, N, or a click, in the card or in the inbox | the card folds to zero height and fades. A one-line "Allowed once: cargo bench · by you" arrives in its place, with its check drawn | fold 280 move; line 200 out; check draws in 280 |
| Queued message sent | the turn ends | the queued row folds shut | 280 move |
| Diff comment box | click a diff line | rises 4px and fades in under the line | 200, out |
| Review bar (comments waiting) | first comment saved | rises 4px | 200, out |
| Measurement bars | the result arrives | each bar grows from the left (scale x 0→1), the second 120ms after the first | 700, out |
| Reply streaming | tokens arrive | words appear as they come, with a 2px `heat` caret blinking at 1s; no per-word fade | — |
| Changed-files rows | the card arrives | rows rise 4px, 40ms apart | 200, out |
| Goal check criteria | the check arrives | each met criterion's check draws in, 90ms apart | 280, out |
| Inbox popover | badge click or Ctrl J | scale 0.97→1 from its top-right, fades in, rises 4px | 200, out; leaves 140 in |
| An ask answered in the inbox | its button | slides 12px right and fades | 200, in |
| Toast | any notice | rises 6px | 200, out |
| Side panel hide/show | Ctrl \ | column width animates, panel fades | 280, move |
| Lens underline | tab change | slides to the new tab and takes its width | 280, out |
| Lens view | tab change | fades in, rises 4px | 200, out |
| Work group open/close | header click | height folds; the chevron turns 90° | 280 out; chevron 200 out |
| Jump to latest | you scroll more than 160px from the end | rises 8px and fades in; the ember dot shows once something new lands | 200, out |
| Command palette | Ctrl K | fades in, 4px | **120**, out (used many times a day) |
| Press | any button | scale 0.97 while pressed (icon buttons 0.94) | 100, out |

**Folds:** the mock folds with a grid row from `1fr` to `0fr`. In GPUI,
measure the content once and animate the container's height from that
number to 0 with `overflow_hidden`, or use the existing `Presence` helper in
`motion.rs` for leave-then-remove. Remove the element after the fold, never
before.

## Ribbon (`turn_map.rs`)

A tick's colour changes over `cool_ms` with the out curve (live → done
cools too). The view thumb follows scrolling with no easing: it's a direct
manipulation. Hovering the ribbon widens its ticks from 4 to 6px (120 out)
and shows a label tooltip after no delay.

## Animated icons (`anim_icon.rs`, see `LOTTIE_PLAYER.md`)

| Interaction | Behaviour |
|---|---|
| hover | plays forward on hover or focus, backward on leave or blur |
| hover-replay | plays once from the start on each hover or focus |
| click-replay | plays once from the start on each click |
| toggle | forward to "on", backward to "off", driven by state |
| once | the app plays it at a moment (a card arrives, an ask comes in) |

Reduced motion: show the resting frame (frame 0, or the last frame for
`once` and toggles that are on). Keep each animation's own timing (30fps
Lottie frames), and don't speed it up or slow it down.
