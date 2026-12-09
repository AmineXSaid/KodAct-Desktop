# Auto-update: the update card and its logic

Seen on Linux only (Xvfb), light and dark. The real setup's `--update` install was
not run (it writes the Windows registry); a stand-in setup recorded what KodAct
handed it. Not seen on Windows.

## Experience
- Nothing interrupts work: checks run 20 s after launch, then every 6 hours, and
  download in the background. A failed periodic check stays quiet.
- When an update is ready, the update card rises once, bottom right, above the
  status bar: the version, "You have 0.1.0. Downloaded and checked.", what's new,
  Restart now (the one filled button) and Later. Its footnote says it also
  installs when you quit; with a chat mid-reply, it says that reply would stop.
- Later puts it away; the status bar keeps "KodAct 0.2.0 is ready", which brings
  the card back. The palette offers "Restart to update to KodAct 0.2.0".
- Restart with a chat mid-reply asks first (primary button, not red: nothing is
  lost; Continue picks the reply up).
- The launch after an update says "Updated to KodAct 0.2.0" with what's new,
  once; a failed install says why in plain words and that you're still on 0.1.0,
  with Try again.
- Settings > General > Updates: the switch, the version, Check now (or Restart).

## Verified (Linux)
A Later, then reopen from the status bar. B Restart now, confirm, Enter: KodAct
quits and hands the setup `--update --dir <its folder> --wait <pid>`; the pending
record is saved. C Ctrl+Q with an update ready: `--no-launch`. D the next launch
shows the failed card (the stand-in installs nothing). E a tampered latest.json:
refused, nothing downloaded. F a setup changed after signing: refused, deleted.
G "KodAct 0.1.0 is the newest." H no release yet: says so.

## Fixed during review
- "1 chat is working" for a chat waiting on you: now "hasn't finished".
- The card stayed bright above the confirm's scrim: now under it.
- Card text aligned to the title column; its mark in the burgundy of Restart.
- The setup's manual-install wording replaced by what actually happened.
- Chat CLIs are stopped before the hand-over (on Windows a child outlives KodAct
  and would hold bin\kodact.exe).
