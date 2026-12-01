# Critique: Signal, live phase 2 (permission card)

Screens: `phase2-dark.png`, `phase2-light.png` (Linux, Xvfb, lavapipe, 1440×880
at 100%), the demo turn waiting on `cargo bench`. Compared with
`docs/signal-live/reference/{dark,light}-02-permission.png`. The fold was
checked frame by frame after pressing Y (focus out of the composer).

## Checks

1. Hierarchy: the card that needs you is the loudest thing after the reply:
   rose ring, the ask in 15/22 strong ink, one filled button.
2. One signal per job: "needs you" shows on the card, the sidebar row (rose
   dot with a slow ping, "you"), the title-bar badge and the working line
   ("Waiting for you", Y and N keycaps, the gem still and rose). The ribbon's
   rose tick comes with phase 4.
3. Facts: only what the app knows: where it runs, and the folder. No
   invented "about 90 s" or "nothing leaves this machine".
4. Keys: Y, A and N answer while focus is not in a text field, the terminal
   or the browser; Enter, Shift Enter and Esc still answer from an empty
   composer. All three are in the palette and on the shortcuts sheet.
5. Answered: the card folds (280ms, move) and fades, and "Allowed once:
   cargo bench · by you" arrives in its place with the time on the right.

## Fix list

### P1
None.

### P2
- **The CLI's reason was promoted to the question, with a "?" added**
  (Hierarchy / honesty). Fixed: the question is the call's own description
  only; the reason stays the quiet line.

### P3 (left for later)
- In the mock the waiting step also sits on the rail with a rose dot; the
  app hides a waiting command's row so the command shows once, on the card.
- "Always allow" names the rule in mono (`cargo bench *`); the mock writes
  "Always allow cargo bench" in one face.
- The answered line's check is a static icon; phase 8 draws it in
  (`check`, once).
- The arrival can't scale (0.985 → 1): GPUI divs have no transform. It
  rises 8px, fades in and the rose ring draws in from 12px.

## Assessment

Strongest: the waiting state, consistent across card, working line and
sidebar in both modes. Weakest: the fold depends on the card's measured
height from the frame before; a card answered on its very first frame (by
a key held down) folds from no height, so the line simply appears.
