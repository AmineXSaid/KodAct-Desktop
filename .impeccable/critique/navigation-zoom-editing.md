# Navigation, zoom and editing: Word, Excel, PowerPoint

Design review of screenshots taken in KodAct desktop (Linux, Xvfb, 1x screen),
light and dark. Windows not yet seen.

## What was wrong (before)

| Priority | Surface | Finding |
|---|---|---|
| High | Pages zoom | Zooming from page 3 jumped to page 2: the reader's place was lost. |
| High | Pages zoom | The + button moved as the label went "Fit width" to "75%", so repeat clicks missed. |
| High | Sheet | Arrow keys did nothing; F2 renamed the chat; typing went to the composer; Esc closed the panel. |
| Medium | Pages zoom | Pages were one 1.5 px/pt picture: soft past ~110%, and at 100% on a 1.5x or 2x screen. |
| Medium | Pages zoom | Ctrl + touchpad zoomed a step per event: one swipe flew to 400%. |
| Medium | Deck | Double-clicking a shape opened Edit text at the top, not at that shape's words. |
| Medium | Panel | Opening another file kept the last file's scroll (deck opened on slide 5) and its comment card. |

## Fixed (after)

- Zoom keeps the page and the spot in it (`nav-zoom-keeps-place.png`: 3 of 4 throughout, 75 → 100 → 125 → 100).
- The zoom label has a fixed width; +/− stay put.
- Ctrl + touchpad accumulates to one step per 60 px.
- Pages in view are drawn again at the scale they show at, in the background (`nav-zoom-175-sharp.png`).
- Sheet keys: arrows, Shift + arrows (range), Tab/Shift Tab, Enter/Shift Enter, Home, Page Up/Down,
  F2 edits, typing replaces, Delete clears, Esc cancels. The cell walked to is scrolled into view,
  above the comment card (`nav-sheet-keys.png`, `nav-sheet-dark.png`).
- Double-click a slide shape: Edit text with the cursor in its paragraph (`nav-deck-dblclick-edit.png`).
- Another file opens at its top, with no stale comment card.

Edits saved and checked on disk: a cell (xlsx, row 81), a slide title (pptx), a heading (docx).

## Left

- A page shows white for ~2 s while LibreOffice draws it the first time.
- Ctrl + Home/End and Ctrl + arrows (jump to data edges) are not in the sheet yet.
