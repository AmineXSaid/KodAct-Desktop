# Critique: making a deck in chat (ecu_security_review.pptx)

A turn that builds a 10-slide deck from a workbook with a script
(`python build_deck.py campaign.xlsx deck.pptx`), checks it, and replies.
Screens: mid-turn and finished, before and after
(`1-mid-run-before-after.png`, `2-done-before-after.png`), light and dark.
Seen on Linux (Xvfb, lavapipe) only.

## P1
- Trust: the workbook the script only read showed as a card marked
  "Writing…", as if KodAct were changing the person's data. Fixed: a watched
  file shows only once it differs from how it was when the command began.

## P2
- Affordance: while a deck's slides were first drawn, the panel fell back to
  its text with no Pages | Edit text switch, so there was no way back to the
  slides (reported by the person). Fixed: the switch shows from the start;
  Pages says "Drawing the slides…" until they are ready.
- Density / truth: "2 files changed" listed the two scripts and left out the
  deck and the report the commands made. Fixed: documents a command made are
  rows too, with their kind where code has its +/−, opening the document.
- Brand: the list and the cards used grey glyphs (a plain page for a deck)
  while the reply's chips and the panel header use the files' own coloured
  icons. Fixed: the same full-colour icons everywhere (the violet workbook
  card keeps its mark).

## P3 (fixed in a second pass, `6-toolbar-count-before-after.png`)
- Composition: the drawing toolbar (box, circle, text) floated over the
  slide's lower middle, covering its words. Fixed: a strip under the slides,
  in the layout; its Fill menu opens upward over them, as a menu does.
- Density: the slide count showed three times (toolbar, under each slide,
  footer). Fixed: the toolbar's picker ("1 / 10") is the one place; each
  slide's caption is its name ("Slide 3"), and the footer leaves it out.
