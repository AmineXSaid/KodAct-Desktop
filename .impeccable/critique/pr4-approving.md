# PR 4: approving (permission, plan and question cards)

Screens: a Bash permission card with three scopes (light, dark), the command
in edit mode (dark), the answered line with its "edited" chip (light), the
inbox's permission row (light), and the question panel (light, dark).
Linux only (Xvfb, lavapipe); not yet seen on Windows.

## Fixed
- P2 Composition: with three scopes Deny dropped alone to a second line.
  The allows now wrap as a group and Deny keeps its place.
- P2 Affordance: the command field looked like the read-only well. While
  editing, the well takes the focus edge.
- P2 Typography: the field's text was smaller than the command and sat
  off the `$`. Same mono size, least inner padding.
- P2 Affordance (question panel): options read as text, not buttons. They
  are now outlined rows with hover, a check once picked, keys as keycaps, and
  Back/Skip/Next as buttons.
- P3 Hierarchy (question panel): the question is the loudest line, and
  "question 2 of 3" is on the shared header.

## Left
- P3: the "edited" chip shows the original command only on hover.
- P3: the inbox offers no "Always allow" (unchanged, by design: the rule
  needs the card's context).
