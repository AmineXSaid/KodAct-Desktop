# Critique: workbook card in chat, Excel Cells view

Screens: the violet workbook card (light, dark; `workbook-card.png`), the
Cells view of a workbook with an Excel Table, conditional formats and a
colour scale (`workbook-cells-light.png`, `workbook-cells-dark.png`). Seen on
Linux (Xvfb, lavapipe) only.

## P1
None. The workbook's colours keep their meaning in both themes (Fail red,
Blocked amber, the scale red to green); the card's text passes the palette's
contrast checks.

## P2
- Typography / hierarchy: the card's display-size title cut the file name to
  "ecu_security_cam…". Fixed: body size, semibold; the full name shows.
- Colour: in dark, pale fills (a Table's bands) drawn at a flat 28% opacity
  became loud grey stripes. Fixed: a pale fill is a faint wash of its hue.
- Composition: a sheet one column wide cut its subtitle at the cell edge.
  Fixed: the grid shows at least 8 columns, and text runs on over empty
  cells as in Excel.

## P3
- Colour: a Table header in dark is dimmer than Excel's; kept, it still
  reads as the header against the bands.
