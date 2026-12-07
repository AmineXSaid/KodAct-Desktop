# Sidebar: parts by project (after the owner's Orca comparison)

Screenshot: sidebar-projects.png (dark left, light right; a reply running
in one chat, a question waiting in another; Linux, Xvfb).

What Orca's sidebar does better, and what changed here:

- Structure (fixed): the list is parts, not days: Pinned; each project
  with its chats under it (the one you're in first, then the most recently
  busy); then plain Chats. Inside a part: waiting first, then working, then
  newest.
- Recognisable heads (fixed): a project's initials on a small tile; a pin;
  a speech mark for plain chats. Heads are real headings (13px semibold).
- Status on its owner (fixed): a head shows an accent dot when something in
  it waits on you, and the arc with a count while work runs.
- A line on every row (fixed): the step and a running timer while it works
  ("Writing the reply 3s"), what it waits on, an error, the files it
  changed, or how its last reply began.
- Nested work (fixed, not seen: the demo runs no agents): a live chat's
  agents sit under it, an arc while running, a check when done.
- Selection (fixed): the open chat is a card with a visible edge
  (border_strong) and the card radius.
- Range (fixed): chats at rest for over a day step back to muted.
- Folding (fixed): a head folds its part (chevron on hover, kept while
  folded); a part shows five, the rest behind "Show N more".
- Demo: the app's own chats now sit in the KodAct-Desktop project so the
  structure shows.
