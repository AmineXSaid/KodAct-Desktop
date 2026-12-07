# Dark: Orca's colours, exactly

Screenshot: dark-orca-exact.png (Linux, Xvfb). Surfaces measured from the
screenshot's pixels, against the owner's Orca recording (five frames).

| | Orca | KodAct |
|---|---|---|
| sidebar | #292929 | #292929 |
| chat | #141414 | #141414 |
| title bar | #171717 | #171717 |
| side panel | #171717 | #171717 |
| cards, composer | #1e1e1e | #1e1e1e |
| selected row | #404040 | #404040 |
| reply text | #c8c8c8 | #c8c8c8 |
| row text | #e4e7ee | #e4e7ee |
| titles | #e9edf8 | #e9edf8 |
| secondary | #a0a8b7 | #a0a8b7 |
| quiet | #8f9195 | #8f9195 |

Text values are the consistent readings across frames (video chroma bleeds
into thin strokes; the greys are taken where frames agree).

Checks relaxed for the owner's call, narrowly (palette_check):
- side panel and title bar a hair above the chat (>= 0.01 OKLab L, was 0.015/0.02);
- secondary text on a selected row 4.3:1 (floor 4.5 elsewhere); a selected
  row is never washed by hover, so that ground is skipped for it.
