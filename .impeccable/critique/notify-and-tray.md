# Notifications and the tray

Seen on Linux (Xvfb, dunst as the notification daemon). The tray and the Windows toast compile
for Windows (x86_64-pc-windows-gnu, `cargo check` and clippy) but have not been seen on Windows.

- KodAct behind another window, the demo's question arrives: a system notification "PPTX export
  keeps fonts has a question" with the question's text (`notify-linux.png`; the box styling is
  dunst's, Windows draws its own toast with KodAct's name and icon).
- Clicking it brings KodAct forward on that chat.
- Answering the question in the app takes the notification back (dunst: 1 shown, then 0).
- Settings > General has a new card, "While you're away": the notification switch (and, on
  Windows only, "Keep running in the tray") (`settings-away-dark.png`). Light and dark checked.

High-priority items: none. To check on Windows: the toast's look, the tray icon's crispness at
125/150% scaling, the tray menu, and the window coming back to the front from the tray.
