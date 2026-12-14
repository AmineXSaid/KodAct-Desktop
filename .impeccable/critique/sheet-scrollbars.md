# Sheet scrollbars and Ctrl+Home/End (Linux, Xvfb)

- Scrollbars: always shown on the right and bottom edges of the grid, in light and dark. After Ctrl+End, row 121 sits clear of the bottom bar (sheet-scrollbars.png).
- Sideways scrolling now works: before this change the grid was clipped to the width of its strip. A plain wheel scrolls only up and down; Shift+wheel scrolls sideways.
- Ctrl+End jumps to J121, Ctrl+Home to A1, and Ctrl+Shift+Home/End extend the selection.
- Label overlap: the "Drawing the slides…" chip has moved into the footer, so the slide is no longer covered.
- Still open: page and slide views have no visible scrollbars yet. Windows has not been checked.
