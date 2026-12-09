# Report a problem and the crash card

Screens: `report-light.png`, `report-dark.png`, `report-no-crash.png`,
`crash-card-light.png`, `crash-card-dark.png` (Linux, Xvfb; not yet seen on
Windows).

## What works
- One filled action (Open on GitHub); Copy report is secondary and Cancel a
  ghost, in the shared window frame.
- The person sees exactly what goes with their words before anything leaves:
  the system line and the crash, in mono on the inset, with the home folder
  as `~`. The note says plainly that KodAct sends nothing itself.
- The crash card reuses the update card's anatomy (mark on a wash, title,
  muted line, indented body and actions), so the corner speaks one language;
  the two stack when both are up.
- Dates read as people say them ("Dec 8, 09:12"), not as the log stamps them.

## Fixed during review
- The "home folder shows as ~" line showed with no crash attached; it now
  appears only when a crash goes with the report.
- Ctrl+Enter was swallowed by the text box; it now opens the issue.

## Left as is
- The crash card's Report is a secondary button, not filled: it is a notice,
  not the surface's main task, and Dismiss must stay equally easy.
- The backtrace preview scrolls at 160px: long enough to show the panic line
  and the top frames, short enough to keep the buttons in view.
