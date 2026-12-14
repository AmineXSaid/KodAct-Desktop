# PR 5: following many chats (inbox keys, Board, turn progress)

Screens: Board in light and dark, the inbox with keyboard focus (light), and the inbox after C (dark). Linux, demo mode.

## P1
- None found.

## P2
- **Inbox focus (Affordance):** the focus was hard to see in light, with the selected tint alone. Fixed: the focused row also gets a 2px primary left bar, and only that row shows Y/C/N.
- **Board, Done rows (Composition):** a finished chat has no status mark, so its title sits in an empty gutter. That is acceptable, since it keeps the titles aligned. Check this again when the Board has more rows.

## P3
- **Spent line (Density):** "~18 tokens written" is honest but small in demo mode. The cost only shows when the CLI reports `total_cost_usd`.
- **Board subtitle (Typography):** in muted text. Its contrast gets checked in PR 7.

Strongest area: hierarchy. Waiting chats lead, with the plum edge.
Weakest area: density on the Spent line.
