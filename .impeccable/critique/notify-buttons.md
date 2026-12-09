# Answering from the notification

Seen on Linux only (dunst on a private session bus). Not seen on Windows.

- A permission's notification carries Allow and Deny (Allow once, never
  "always" from a toast). A question with one to three choices carries a
  button per choice, labels clipped to 28 characters. Anything more (four
  or more choices, several questions, a plan) has no buttons: the body
  opens the chat, as before.
- A button answers in place, through the inbox's `answer_ask`. KodAct stays
  in the background. It answers only the ask the notification was for, and
  only while it still waits; a stale toast brings KodAct forward instead.
- Verified: dunst listed "Embed fonts" and "Substitute"; choosing
  Substitute sent ActionInvoked, the chat went on ("Thinking about the
  result"), and the hand and the "1 needs you" pill went away
  (notify-button-answered.png, before | after).
- Not exercised end to end: Allow/Deny on a permission (the demo starts on a
  question); it shares the same path and its mapping is unit-tested.
- Windows: the vendored backend writes each action as a toast <action>
  and reads its arguments back on activation, so it should behave the same,
  but no toast has been seen on Windows (CI is billing-locked).
