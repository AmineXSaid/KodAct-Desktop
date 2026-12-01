# Critique: Signal, live phase 6 (goal check, goal strip)

Screens: `phase6-dark.png`, `phase6-light.png` (Linux, Xvfb, 100%), the demo
turn played to its end. The strip was also checked mid-turn (during the
Windows CI run). Compared with `docs/signal-live/reference/*-05-done.png`.

## Checks

- Goal strip: `/goal`, the goal in bold, and on the right a 10×4 bar per
  criterion (met in ink, being checked in heat with a 6px glow, not yet a
  hairline) and "2 of 3 met · CI run 4812". The strip's working mark is
  gone (one signal per job); without criteria it says where it stands in
  words.
- Goal check card at the newest turn's end: "Checked against your goal",
  "3 of 3 met", one 30px row per criterion (its mark, the criterion in
  13.5 strong ink, its evidence in the data face; heat while checked).
  Met checks come in 90ms apart.
- Honesty: KodAct CLI sends one verdict, not criteria; a real goal shows
  one row (the goal, the last check's words). The demo's three criteria
  are demo data, read in four checks along its story.

## Fix list

### P1
None.

### P2
None.

### P3 (left for later)
- The reference catches the turn while CI still runs (2 of 3 met); the
  demo's turn ends after CI passes, so its card reads 3 of 3.
- The checks fade in; the drawn check (stroke drawing in) comes with the
  animated icons in phase 8.
- After a queued message goes out, the card moves to that newest turn.

## Assessment

Strongest: the turn answers "did it do what I asked?" in one card, with
evidence. Weakest: per-criterion evidence needs the CLI to send criteria.
