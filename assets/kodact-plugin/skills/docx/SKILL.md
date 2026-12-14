---
name: docx
description: >-
  Make, edit, review and check Word documents (.docx): designed reports, memos, letters and
  guides in a theme picked for the reader (cover, KPIs, callouts, styled tables, native charts,
  cards, steps, timelines, comparisons, quotes, images, a table of contents), built block by block
  so the person watches the file grow; Markdown in, Word out; real comments and tracked changes
  that keep the formatting around them, with a check that rejecting the changes gives back the
  original; and a rendered preview to look at before replying. Use for any .docx or Word task.
---

# Word documents

The scripts are in `${KODACT_SKILL_DIR}/scripts`. Call them with `python` and that full path.
`T="${KODACT_SKILL_DIR}/scripts"` below stands for that folder.

## Make a new document: plan, build, check, look

**Quality first, then no wasted turns.** Every step below stays: plan, build, check, fix every
error and every `note:`, look, and fix what the look shows. What saves time is fewer turns, not
fewer checks: build the opening (cover, summary and KPIs) in one call so the file shows at once, then the rest a
part of the story per call; check and look together in one call (`finish.py`).

1. **Plan before any file.** Who reads it, and what must they know or decide by the end? Put
   the answer first (a summary, the KPIs, the recommendation), the evidence after, the detail in
   an appendix. Headings say what the section shows ("Costs rose 12%", not "Costs").
2. **Start the real file first**, so the person sees it at once:
   `python "$T/docx_tool.py" init report.docx --audience "WHO READS IT" --title "…" --subtitle "…"`
   (`--theme` clean, kids, corporate, bold, editorial or warm; `--page a4` outside the US). It
   writes the cover, the theme on Word's own styles, a header and page numbers.
   When the person chose a design system (a design chat sets `KODACT_DESIGN_SYSTEM`, which `init`
   and `doc_kit.Doc` use on their own) or names one's folder, `--design FOLDER` takes its colours
   and fonts from its `tokens.css`, and every `add` after keeps that look; don't pass `--theme`
   then, since a named theme wins over the design system.
   **The design system wins over every other look.** A document styled by a python-docx script
   of your own takes every colour and font from
   `deck_design.from_tokens(os.environ["KODACT_DESIGN_SYSTEM"])` (`bg`, `ink`, `soft`, `card`,
   `accents`, `head`, `body`; import it after
   `sys.path.insert(0, r"${KODACT_SKILL_DIR}/../../scripts")`), never hex values of your own,
   even when the request names colours or an earlier build script in the project has its own:
   change those. `validate.py` fails a document made here that doesn't use the design system's
   accent (a person's own document, commented or redlined, keeps its look).
3. **Add blocks**, a part of the story per call after the opening, as JSON (a list, or `@blocks.json`):
   `python "$T/docx_tool.py" add report.docx --json @blocks.json`.
   Every block and its keys: `python "$T/docx_tool.py" --help` (heading, text with `**bold**`,
   bullets, callout, table, kpis, cards with icons, steps, timeline, compare, quote, chart,
   image, toc, pagebreak). Prefer the block that fits the content: a number → `kpis`; a risk →
   `callout` kind warning; a choice → `compare`; a process → `steps`; data → `table` or `chart`.
   Long prose can come as Markdown instead:
   `python "$T/docx_tool.py" append report.docx report.docx --markdown body.md`; in a document
   made by `init`, its tables take the theme too.
4. **Check it and look at it, in one call**:
   `python "${KODACT_SKILL_DIR}/../../scripts/finish.py" report.docx`. It runs `validate.py` (the
   package, comments and tracked changes, every part against the Office Open XML schemas: what
   Word would refuse or repair) while the preview is drawn, and prints the verdict and the grid to
   open. Fix every error and run it again. Open the grid once: page breaks in odd places, a
   heading alone at a page's foot, a table split badly, an empty page. For a detail, open that page's
   `preview/page-N.png`; don't read every page. (A table of contents shows as a note in
   the preview: Word fills it when the file is opened.)
5. **Reply** with the file's name and one line on what it says. Don't paste its text back.

**What the blocks don't do** (footnotes, a landscape appendix, two-column pages, headers and
footers per section, tables with set widths, merged cells or a totals row, links, mixed
formatting in one sentence): write it as code with `doc_kit`, on the same theme, alongside the
blocks:
```python
import sys; sys.path.insert(0, r"${KODACT_SKILL_DIR}/scripts")
from doc_kit import Doc
with Doc("report.docx") as d:
    d.heading("Results", 1)
    d.para("Visits grew ").add("75%", bold=True).add(" after the east clinic opened.") \
        .footnote("Booked visits, July to September; source: scheduling system.")
    d.block({"block": "kpis", "items": [{"value": "210k", "label": "Visits", "delta": "+40%"}]})
    d.table(["Site", "Visits", "Wait"], rows, widths=[3, 1.5, 1.5], total="Visits")
    d.section(orientation="landscape", columns=2, header="Appendix", footer="Confidential")
```
`help(doc_kit)` lists all of it. Tables fit the column they are in.

A plain document with no design (a quick conversion): `python "$T/docx_tool.py" create out.docx
--markdown notes.md`.

## Change, review or redline a document

Always write a new file (OUT) and leave the person's original as it was, unless they asked
otherwise.

- Read it: `python "$T/docx_tool.py" read in.docx` (headings, lists, paragraphs and tables as
  Markdown, in order). A long document prints its opening and an outline of the later headings;
  then read the part the task needs with `--section "heading words"` (or `-o all.md` to search).
- Replace text, keeping each run's formatting, even across Word's run boundaries:
  `python "$T/docx_tool.py" replace in.docx out.docx --find "old" --replace "new"` (repeat pairs).
- Comment on a passage: `python "$T/docx_tool.py" comment in.docx out.docx --quote "exact words"
  --text "Your note" --author "Name"`.
- Tracked changes the person can accept or reject in Word:
  `python "$T/docx_tool.py" track in.docx out.docx --find "30 days" --replace "45 days"`, then
  `python "${KODACT_SKILL_DIR}/../../scripts/finish.py" out.docx --baseline in.docx`, which proves that rejecting every change
  gives the original text back. `accept` accepts them all.
- Many redlines and comments at once, from one JSON
  (`{"replacements": [{"find", "replace", "occurrence"}], "comments": [{"anchor", "comment"}]}`):
  `python "$T/redline_tools.py" in.docx edits.json -o out.docx`, then the same `--baseline` check.
- Formatting the blocks don't cover (a custom table, a field): python-docx with the helpers in
  `references/ooxml_patterns.md`.
- Anything else (footnotes, a header's XML, numbering): `python "$T/unpack.py" in.docx work/`,
  edit the XML, `python "$T/pack.py" work/ out.docx` (it validates as it packs).

## Rules that hold for every document

- One theme; body 10.5-11pt, headings in Word's Heading styles (they build the table of contents
  and the navigation pane). Don't set fonts by hand on top of the theme.
- Tables: a header row, numbers right-aligned, at most about 7 columns; wider data belongs in a
  spreadsheet, linked or attached.
- A paragraph of more than about 6 lines is two paragraphs, or a list.
- Make it a PDF to send: `python "${KODACT_SKILL_DIR}/../pdf/scripts/make_pdf.py" from-office report.docx report.pdf`.
- Never claim the document was checked or looked at when a step failed: say which.
