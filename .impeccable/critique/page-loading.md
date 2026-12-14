# Opening a deck or document: no blank page

Screenshots every 0.2 s from the click on Open (Linux, Xvfb, 1x; light and dark).
Windows not yet seen.

## Before (`load-before.png`)

- About 1 s of an empty panel saying "Drawing the slides…" while LibreOffice drew the deck.
- Then empty white slide frames (thumbnails and the slide) until GPUI decoded each page's PNG
  at first paint: the blank page.
- The toolbar and thumbnail rail appeared only at the end, so the slide jumped left.
- The page field read "1 of 0" while drawing.

## After (`load-after.png`, `load-after-dark.png`)

- From the first frame: the file card's small slides, in place at full size, with the toolbar,
  the rail and the notes, under a small "Drawing the slides…" label. Nothing moves when the
  sharp slides arrive.
- Pages are handed to GPUI already decoded (made off the main thread), so each paints the frame
  it arrives: no white frames.
- "1 of 10" from the start (the card's count); navigation stays within the slides drawn.

## Found while fixing

- The pages redrawn sharper for zoom went to the thumbnail rail, not the page: fixed
  (`zoom-175-before-after-sharp.png`: left the first drawing scaled up, right the redraw).
- Another file kept the last file's sharper pages: cleared on opening another file.

## Left

- The label sits over the top edge of the first slide while drawing (slides' top margins are
  usually empty).
