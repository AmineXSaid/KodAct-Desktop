# Critique: a report in Word, Markdown and text (ECU campaign)

Run through KodAct desktop on Linux (Xvfb), light and dark, with a scripted
model: the builder writes `ecu_security_report.docx` with the docx skill,
then `.md` and `.txt` from the same workbook data; the Word check and a
number cross-check of all three pass (111 numbers in .docx, 142 in .md and
.txt, 0 problems). Not seen on Windows.

## Found, high priority, fixed

1. **The .md and .txt a script wrote had no card and were missing from
   "files changed"** (`report-turn-before-files.png`: 4 files, the two asked
   for absent). The folder look after a command only took Office files and
   PDFs. Now Markdown and text the command changed count too, in the folder
   and one down (`live_docs::recent_documents`); 6 files listed
   (`report-turn-after-files.png`).
2. **Word tables broke words mid-word** ("J. Hartman|n", "Gatewa|y"): the
   docx skill gave every column the same width. Columns now follow their
   content, none narrower than its longest word (`doc_design.fit_widths`, used
   by the `table` block and `doc_kit.table`) (`report-docx-pages.png`).
3. **Markdown tables in the panel did the same** ("Hartm|ann", "Lindqv")
   (`report-md-before.png`). Columns share the width by content, floored at
   their longest word; past the panel's width a table scrolls sideways
   instead of clipping its last column (`report-md-after.png`).
4. **A text report's aligned columns fell apart**: every .txt wrapped, so the
   last column dropped to lines of its own (`report-txt-before.png`). A text
   laid out in columns (aligned with spaces, ruled with ---/===) keeps its
   lines whole, with line numbers, like code; prose still wraps
   (`report-txt-after.png`).

## Low priority, fixed

- A .txt was labelled "File" in the changed list; it says "Text" now.

## Seen, not changed

- The docx skill has no design-system support yet (pptx and xlsx have it):
  picking a design system doesn't restyle a Word report.
- The bar chart lands on page 2, away from its heading on page 1 (Word's own
  page flow; the chart has no keep-with-next).
