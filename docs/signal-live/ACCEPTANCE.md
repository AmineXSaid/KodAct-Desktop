# Acceptance

A phase is done when every box below is ticked **and** you've said what you
saw, where (Linux, Windows) and how.

## Every phase

- [ ] `cargo build` with zero warnings, `cargo test` green.
- [ ] `src/palette_check.rs` green. If a token changed:
      `UPDATE_SYSTEM_MD=1 cargo test system_md` run, and
      `.interface-design/system.md` and `DESIGN.md` regenerated.
- [ ] No literal colour, size or duration in a view. Every one is a token
      (`rg 'rgb\(|hsla\(|px\([0-9]' src/ui/<your files>` shows only
      one-off nudges).
- [ ] Every new shortcut is a GPUI action bound in `main.rs` and listed in the
      command palette.
- [ ] Every new icon is registered in `src/assets.rs` (static) or present in
      `assets/anim/` (animated), at 12, 14, 16 or 20px only.
- [ ] `.hover()` called at most once per element (a second call panics).
- [ ] No I/O or blocking work in `render`.
- [ ] Screenshots in light **and** dark (`cargo build && scripts/screenshots.sh`,
      plus your own state for the part you built), compared side by side with
      the matching file in `docs/signal-live/reference/`.
- [ ] `/visual-critique:critique-screen` run on those screenshots and every
      P1 and P2 item fixed. The critique saved in `.impeccable/critique/`.
- [ ] `KODACT_REDUCED_MOTION=1`: no loops, every state change still visible.
- [ ] `KODACT_SLOW_MOTION=8`: the part's motion matches `MOTION.md`
      frame by frame (timing, order, curve).
- [ ] Committed with a message that says what changed and what was seen.

## Comparing with the references

Don't sign off on "looks close". Check these, in this order:

1. **Hierarchy:** the reply is the loudest thing on screen. Then the card
   that needs you. Then the work. Chrome is quietest.
2. **One signal per job:** count where "working" shows. It's two places
   (the working line and the sidebar row).
3. **Alignment:** the rail's dots sit centred on the line, the step labels
   on one left edge, the times on one right edge in tabular figures.
4. **Heat:** ember appears only on running work. Rose appears only where
   you're needed or on your own controls. Done is ink.
5. **Crispness:** at 100%, 125%, 150% and 200% scaling, hairlines are one
   device pixel, icons aren't blurry, and the animated icons are as sharp as
   the static ones next to them.
6. **States:** hover, pressed, focus (keyboard), disabled, empty (inbox with
   nothing, no goal, no comments), error (a failed step, a denied
   permission), stopped.

## Windows (the release target)

Say what you checked on Windows and what only on Linux. On Windows, check
at least:

- [ ] scaling at 100%, 125% and 150%: hairlines, icons, the ribbon's ticks
- [ ] the title bar: the badge, the caption buttons, and the inbox popover
      under the badge, not off screen
- [ ] keyboard: Y, A, N, Ctrl J, Ctrl K, Ctrl \, Ctrl 1–5 and Esc
- [ ] the animated icons at 60 Hz and 144 Hz, with no stutter while a turn
      streams

## The whole design (last phase)

Play this turn end to end with demo data (`KODACT_DEMO=1`), and check that
each step looks like its reference:

1. Tests stream into the terminal block, the rail glows, a spark runs
   down (`01-running`).
2. The tests pass, the step cools, and the bench agent starts.
3. A permission arrives: card, rose sidebar row, badge `2 need you`, rose
   tick (`02-permission`). The inbox lists both asks from two chats
   (`03-inbox`).
4. Comment on a diff line (`04-diff-comment`). The review bar appears.
5. Press Y. The card folds to one line, the bench runs, and the measurement
   card draws.
6. The reply streams. Changed files arrive. The goal check lists 2 of 3
   met. The queued message goes out (`05-done`).
7. Scroll up while it works: Jump to latest (`07-jump-to-latest`).
8. Ctrl K and type "pa" (`06-palette`).
