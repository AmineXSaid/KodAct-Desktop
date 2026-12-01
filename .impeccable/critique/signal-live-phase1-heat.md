# Critique: Signal, live phase 1 (heat)

Screens: `phase1-dark.png`, `phase1-light.png` (Linux, Xvfb, lavapipe, 1440×880
at 100%), the "Fix Windows scroll jank" demo turn while `cargo test` runs.
Compared with `docs/signal-live/reference/{dark,light}-01-running.png`.
Scope: the transcript column (plan card, work group and heat rail, working
line, sidebar row's mark). Later phases' regions are out of scope.

## Checks (ACCEPTANCE.md order)

1. Hierarchy: the reply text, then the open work, then chrome. Holds.
2. One signal per job: "working" shows on the working line and the sidebar
   row, plus the rail's ember dot and the plan item (both in the mock).
   Removed: the tasks pill (now opt-in, Ctrl Shift T), the plan card's live
   bar, the composer's ember edge, the group header's mark, the running
   row's own mark, the working line's light sweep. Still extra, owned by
   later phases: the goal strip's "Working · check 2" (phase 6) and the
   Used-in-this-chat hub (phase 7).
3. Alignment: dots centred on the 1px rail; step icons on one left edge;
   diffstats and times on one right edge, in the mono face.
4. Heat: ember only on running work; done is ink; nothing green but diffs.
5. Crispness: the gem and the rail are vector paths drawn each frame.
   Checked at 100% only (Linux); 125/150/200% not checked.

## Fix list

### P1
None.

### P2
- **Step diffstat inline after the file name** (Composition). Fixed: it sits
  at the row's end with the times (`message.rs`).
- **Running row carried its own mark** (Hierarchy / one signal). Fixed: its
  kind icon, the rail dot says it runs.
- **Live group header named the running step** (Density). Fixed: it names
  the run's kinds of work, "Editing, testing".

### P3 (left for later)
- Plan rows' done mark is an outlined circle-check; the mock has a filled
  disc with a reversed check (`todo_card.rs`).
- Step targets are set in mono bold (`…/ui/markdown.rs`); the mock sets a
  path in bold sans and a command as a code tag.
- A step with a body keeps a small chevron after its label; the mock has
  none.

## Assessment

Strongest: colour and heat discipline; the rail, the cooling and the new
gem read as one system in both modes. Weakest: typography of step targets
(mono where the mock uses sans), a P3.
