# PR 6: finishing worktree chats

Screens: the Session panel's Worktree card (light; dark after the merge), the commit sheet (light), the merge confirm (light and dark), and the composer's branch chip with "3 to commit" and "1 ahead". Linux, demo mode.

## P1 (fixed)
- **Merge confirm (Affordance and colour):** it used the red delete button and a trash icon for a step that loses nothing. It is now a filled primary button with the merge icon.
- **Commit (Feedback):** Ctrl+Enter added a blank line before the field let go, so the toast said "Committed:" with no subject. The sheet now catches the key first, and the message is trimmed.

## P2 (fixed)
- **Card buttons (Composition):** Merge wrapped onto a line of its own. Only the step put forward keeps its icon, so the four buttons fit one line.
- **Merge body (Density):** it repeated the long branch name, which the title already shows. It now states the rule in three short sentences.
- **Wording:** after a merge the card read "Nothing new: the same as main". It now reads "Up to date with main".

## P3
- Disabled buttons are faint. PR 7 checks their contrast against the 3:1 floor.
- The commit field's mono text is small. It matches the command editor.

Strongest area: hierarchy. One filled next step (Commit, then Open PR), and merge stays a choice.
Weakest area: the disabled states.
