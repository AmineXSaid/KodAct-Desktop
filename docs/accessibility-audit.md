# Accessibility audit: first pass (December 2026)

How it was checked: the app ran on Linux under Xvfb with AT-SPI on, and its
accessibility tree was read the way a screen reader (Orca) reads it. GPUI
builds one tree through AccessKit for every system, so on Windows Narrator
and NVDA should get the same nodes. That hasn't been confirmed on Windows.

A node reaches a screen reader only if it has a role (`.role(...)`). Plain
text has none, so it is silent unless a parent names it.

## Before

The start screen exposed 15 nodes: the composer's controls, the four starter
buttons and New chat. These were missing:

- the whole sidebar: Search chats, Documents, Projects, every chat, the group
  headers, the account and Settings;
- the title bar: the project picker, "N needs you", search, the panel toggles;
- the status bar: where chats run, the terminal, a ready update;
- **every message in a chat.** A screen reader user could send a message but
  couldn't hear the reply.

## Fixed in this pass

| Where | Now |
|---|---|
| Messages | Each message is one article: "You: …" or "KodAct: …", in plain words with the Markdown marks dropped. A reply's tool calls ("Ran cargo test"), asks ("Asked: … (waiting for you)") and files come one per line. |
| Sidebar | Every chat is a button named by its title and state ("PPTX export keeps fonts, needs you", "…, working", "…, pinned"), selected when open. Group headers say their size and whether they're open; Pin, More, the nav rows, Account and Settings are named. |
| Title bar | The project picker, the chat title, "1 chat needs you", search and the panel toggles (open or closed). |
| Status bar | Where chats run (and whether connected), Show or Hide the terminal, a ready update. |
| Dialogs | Every window built on the shared frame (Report a problem, confirmations, Settings' editors) reads as a dialog named by its title. |
| Home | The greeting is a heading. |
| Motion | Reduced motion now follows Windows' own switch (Settings > Accessibility > Visual effects > Animation effects), not only `KODACT_REDUCED_MOTION=1`. |

The chat view is pixel for pixel the same as before: the changes are only
in the accessibility tree.

## Second pass: the keyboard

`ui::button::reachable` gives a hand-drawn control what `Button` has: a Tab
stop, Enter or Space to press it, a 2px ring drawn inside it in the focus
colour while the keyboard put it there (nothing moves), and a mouse press
that leaves the focus where it was. Tab now goes in screen order through the
title bar (project, needs you, search, panel toggles), the sidebar (New chat,
the nav, every group header and chat, Account, Settings), the composer (attach,
mode, project, design, reasoning, model, Send or Stop), the starters, the
buttons under a reply, and the status bar (where chats run, the terminal, a
ready update). Checked in light and dark: Enter on the model picker opens it,
and a mouse click on a chat opens it with no ring left behind.

## Third pass: Settings and the editors

All 102 buttons drawn by the `theme::*_button` helpers now have a role,
their own label as their name, and `reachable` (Tab, Enter or Space, the
ring). The editors' icon buttons (`editor_kit::icon_button`: Edit, Delete,
Remove, Update…) say which item they act on ("Delete:
/design-systems:audit-system"). Settings reads as a dialog, and its sections
as a tab list with the open one selected.

## Fourth pass: spoken alerts

A polite live region (`src/ui/announcer.rs`, nothing on screen) speaks when
something changes that you'd otherwise only see:

| When | Said |
| --- | --- |
| A chat starts waiting for an answer or approval | "Needs you: {title}" |
| A reply finishes in a chat you aren't looking at | "Reply finished: {title}" |
| A reply finishes in the open chat | "Reply finished" |
| A chat ends on an error | "Ended on an error: {title}" |
| Any toast | its text |

Launching says nothing; only changes are news. Each thing said is a new node,
so the same words twice are read twice. Checked on Linux by listening on
AT-SPI: sending a starter gave one `object:announcement` with "… needs you".
On Windows AccessKit raises the matching UI Automation live-region event; that
is not yet checked with Narrator or NVDA.

## Still to do, by priority

1. ~~**Keyboard reach.**~~ Done in the second pass (above), except a chat
   row's Pin and More buttons. Those show only on hover, so Tab skips them;
   the chat's menu (right-click, or the command palette) has the same
   actions.
2. ~~**The `theme::*_button` helpers.**~~ Done in the third pass (above).
3. ~~**Announcements.**~~ Done in the fourth pass (above).
4. **Long replies (medium).** A reply is read as one block. Moving through it
   by paragraph or heading needs each block to be its own node.
5. **Text size (medium).** Documents zoom, but the interface doesn't follow
   Windows' text-size setting and has no zoom of its own.
6. **Field labels (low).** Some text boxes are named by their placeholder.
   Report a problem's box is called "What you were doing…" instead of
   "What happened?".

Already good: text contrast is held to WCAG AA by `src/palette_check.rs`, and
the shortcuts sheet (F1) lists every binding.
