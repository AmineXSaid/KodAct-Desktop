# Critique: Signal, live phase 9 (the whole design)

The demo turn (`KODACT_DEMO=1`, "Fix Windows scroll jank") played end to
end on Linux (Xvfb, lavapipe, 1440×880 at 100%), captured at each of the
reference states and compared side by side: `phase9-dark-01..07.png` and
`phase9-light-01/02/03/05.png` against `docs/signal-live/reference/`.

## The turn, step by step

1. Tests stream into the terminal block, the rail glows, the spark runs
   down (01): matches. Plan and work group, heat only on running work.
2. The tests pass, the step cools (checked frame by frame in phase 1),
   the bench starts: matches.
3. The permission arrives (02): card with the rose ring, rose sidebar row
   ("you"), badge "2 need you", the ribbon's rose tick. The inbox lists
   both asks from two chats (03): matches.
4. A comment on a diff line (04), then the review bar: matches (box,
   saved comment with your avatar, the bar in the dock).
5. Y: the card folds into "Allowed once: cargo bench · by you", the
   bench runs, the measurement card draws (27.0 → 8.3 ms, the 120 fps
   budget line).
6. The reply streams, the changed files arrive, the goal check lists its
   criteria, the queued message goes out (05).
7. Scrolled up while it works: Jump to latest with its ember dot (07).
8. Ctrl K and "pa" (06): grouped, matched letters bold and underlined.

## Fixes made in this pass

### P1
- **A word typed with the focus out of a field answered the permission**:
  its letters ran the one-key answers ("Round" denied cargo bench; seen
  in the 04 capture). Fixed: Y, A and N bind to key-only actions that do
  nothing when the key comes within 700ms of another typed letter; a
  lone key still answers, and the palette's answers are never muted
  (its own actions). Checked: "Round and any" left the card waiting; N
  alone a second later denied it.

### P2
- **The changed-files card** read "Edited 3 files" with file-type icons.
  Fixed to the reference: "3 files changed", RS / MD badges (source in
  rust, tests in slate, Markdown grey), each file's folder beside it, no
  "−0". The side panel's Changes rows take the same badges.

### P3 (left, with reasons)
- The reference's changed-files card has Review and Create PR in its
  header and little change bars per file; Review has no engine yet, and
  Create PR lives in the side panel's Changes card.
- The goal check reads 3 of 3 (the demo's CI passes before the turn
  ends); the reference catches it at 2 of 3.
- The status bar shows "This computer" (the demo's place); the reference
  shows a WSL remote.
- Done plan items show an outlined circle-check, not the filled disc.
- Seven places in the animated icon table still use static icons
  (phase 8 list).

## Acceptance

- Hierarchy: the reply, then the card that needs you, then the work;
  chrome quietest. Holds in both modes.
- One signal per job: "working" on the working line and the sidebar row
  (plus the rail's live dot and the plan item, as the mock has them).
- Heat: ember only on running work; rose only where you are needed or
  on your own controls; done is ink.
- Reduced motion (`KODACT_REDUCED_MOTION=1`): no loops; still frames;
  every state change still shows (phases 1, 2 and 8 checked).
- Slow motion (`KODACT_SLOW_MOTION=8`): cooling, slide-outs and the fold
  checked frame by frame.

## Windows versus Linux

Everything above was seen on Linux only. Not checked anywhere yet, and
needing the Windows build on a Windows machine: scaling at 125% and 150%
(hairlines, icons, the ribbon's ticks), the title bar's badge and
caption buttons with the inbox under the badge, the keys (Y, A, N,
Ctrl J, Ctrl K, Ctrl \, Ctrl 1–5, Esc), and the animated icons at 60
and 144 Hz while a turn streams.
