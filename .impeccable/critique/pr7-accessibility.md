# PR 7: contrast and keyboard focus

Screens: the chat with a waiting command card and the Session panel, light
and dark; the welcome composer. Linux (Xvfb, lavapipe) only.

## Contrast
- The palette check now also measures text on the side panel, the wells
  inside cards, the window ground, the permission card's action bar, a
  waiting chat's wash and your message bubble.
- `text_subtle` carries times, counts and paths across the app, not only
  placeholders, so it is held to AA (4.5:1) like the rest. Light only fell
  short under washes (4.09:1 on the bubble); it moves from #71717b to
  #6a6a73. Dark already read at 5.8:1 or more.

## Focus
- Tab now reaches: sidebar pin, more and new-chat buttons and filters;
  Session panel rows (Runs on, Folder, changed files); the project rail's
  rows; the changed-files list; tool previews, notices and the permission
  card's folder and more links; file cards and the attachment strip;
  "Jump to latest", tasks, the turn map and the resume chip. Each shows the
  2px inner ring while the keyboard put it there.
- Bug found: Shift+Tab on any composer chip switched the mode instead of
  moving back. It now switches the mode only from the text field.
- Menus keep their arrow keys; popover cards are not Tab stops.

## Open
- Windows: the focus ring and Shift+Tab, unchecked.
- Some 150 hand-drawn controls elsewhere (settings, browser, documents,
  design pages) still lack a Tab stop.
