# Design System: KodAct desktop (kodact-desktop)

> Generated from `src/theme.rs` by `src/system_md.rs`. Change a token in theme.rs, then run
> `UPDATE_SYSTEM_MD=1 cargo test system_md`; `cargo test` fails while this file is stale.
> Every colour pair below is held to its floor by `src/palette_check.rs`.

## Direction

**Personality:** calmly smooth: a warm editorial workspace, confident and unhurried, closer to a printed quarterly than a dashboard (after the Anchor style reference).

**Foundation:** KodAct burgundy on neutral paper and pure black. By day: the canvas #fcfcfc, sidebar and title bar #fafafa, cards #ffffff; type #18181b, muted #686870. At night, flat pure black across chrome and reading grounds: chat, sidebar, title bar and side panel #000000; cards, menus, callouts and the composer #111111; user bubbles, table headers and selected rows #1d1d1d; hairlines white at 8%, strong borders #2a2a2a, hover wash white at 3.5%; type and links #f5f5f5, muted and subtle text #a1a1a1. One colour, burgundy (#7a1f3d by day, garnet #c44673 at night, filled #861f43), reserved solely for the brand mark and the single primary action. Everything else is ink, with plum (#7a3d78 by day, #cf9bd0 at night) marking needs-you state across header and permissions. Errors are brick red (#b82a1a / #ff8a7a).

**Depth:** nearly flat. Hairlines inside cards; the session and the user's message lift on paper grain (three 1px shadows at 6/4/1% ink); popovers and the permission card a touch more.

**Shape:** two shapes. Everything you press is a pill (buttons, icon buttons, action pills); everything that holds content is rounded: cards, menus, fields, starter chips and the composer 12px, rows 8px, with nested corners one step down so the curves stay parallel.

**Type:** Anthropic Sans only, the Text cut for every word (code included) and the Display cut for the greeting and headings: 400 for text, 500 for labels, 600 for headings and buttons. Small labels in sentence case, never uppercase and never above a heading. The app bundles no font; diagrams are redrawn in it whatever they name.

## Tokens

### Spacing
Base: 4px
Scale: 4, 6, 8, 10, 12, 16, 20, 24, 32, 40

### Radius
Two shapes: rounded for everything that holds content (cards, fields and the composer 12px, rows 8px; an inner element in a card takes the next step down), pill for everything you press.
Scale: 1px (a line's ends), 4px (key caps), 4px (rows and squarer buttons), 4px (cards, tool rows, menus), 4px (fields), 4px (the composer), pill (buttons, chips, icon buttons, segments, the send button, switches, badges, avatars)

### Typography
Interface: Inter in 400 and 600 only, bundled (OFL); headings in 600
Display: Inter 600 (the greeting, headings)
Code: JetBrains Mono
Scale: 12 caption, 13 UI and chat, 14 input, 18 subheading, 20 heading, 32 greeting, 36 home heading
Weights: 400, 500 (labels, buttons), 600 (headings, the project name)
Prose line height: 1.5333333

### Icons
Lucide, 2px stroke as drawn. Sizes: 12 / 14 / 16 / 20 only.

### Sizes
- `titlebar`: 40px, the title bar's height
- `sidebar`: 299px, the sidebar's width
- `column`: 680px, the reading column
- `menu_row`: 26px, a row in a chat's menu
- `session_panel`: 420px, the side panel's width on its Session tab (a width you dragged wins)
- `card_head`: 38px, a Session card's header row: its name, and its gist at the end
- `composer_line`: 46px, the composer box with one line in it: +, the text, send
- `menu_width`: 200px, a chat menu's width, and its flyouts' least
- `thumb_w`: 32px, a picture a call returned, as a thumbnail at its step row's right end
- `thumb_h`: 20px, that thumbnail's height, the picture cropped to fill it
- `empty_art`: 160px, an empty page's 3D picture (Documents, Projects, Design), 10:7
- `tool_image`: 360px, that picture's widest, in the call's opened body
- `composer_width`: 640px, the composer's widest
- `row`: 30px, sidebar rows, menu items
- `control`: 26px, small buttons, pills, title-bar controls
- `palette`: 560px, the command palette's width
- `hairline`: 1px, every border
- `doc_pane`: 460px, the document panel's narrowest (it takes half the session)
- `doc_measure`: 680px, a document's widest line
- `terminal_text`: 13px, the terminal dock's monospace
- `terminal_min`: 280px, the terminal dock's narrowest
- `chat_min`: 400px, the chat's narrowest: the side panel, then the dock, give way to it
- `remote_menu`: 288px, the remote quick pick's width
- `design_menu`: 340px, the composer's design menu's width
- `scroll_fade`: 28px, a scroll box's edge fading out where more sits past it
- `scroll_thumb`: 4px, a scroll box's always-on thumb, shown only when it has more than it shows
- `design_menu_list`: 400px, the design menu's list at its tallest: every kind of work
- `edge_bar`: 3px, the jewel edge a window draws as it opens
- `hit_sm`: 28px, an icon button in a dense row
- `hit`: 34px, an icon button's square
- `hit_lg`: 30px, the composer's outlined + and send
- `button_h`: 30px, a labelled button
- `button_sm`: 28px, a compact button, a selector
- `switch_w`: 36px, a switch's track (20px tall, 14px thumb)
- `rail`: 52px, the collapsed sidebar
- `mark_home`: 44px, the mark beside the home greeting
- `panel_header`: 44px, every right-side panel's title row (title 14 semibold)
- `panel_toolbar`: 36px, the file view's second row (labels 12 medium)
- `panel_footer`: 32px, the file view's status line
- `tool_btn`: 28px, a toolbar button
- `thumb_rail`: 112px, the thumbnail rail
- `lens_open`: 136px, the side panel's open view pill
- `lens_open_narrow`: 104px, the open view pill when the panel is tight
- `lens_closed`: 30px, a closed view tab in the Lens
- `lens_h`: 28px, the Lens tab row's height
- `tree_row`: 22px, a file explorer tree row's height

### Surfaces
The cream stack: the title bar and the sidebar share the canvas, the session steps up from it, cards step up again (`palette_check.rs`).

| Token | Light | L | Dark | L | Role |
|---|---|---|---|---|---|
| `chrome` | `#fcfcfc` | 0.991 | `#000000` | 0.000 | the title bar |
| `pane` | `#fafafa` | 0.985 | `#000000` | 0.000 | the sidebar |
| `stage` | `#fcfcfc` | 0.991 | `#000000` | 0.000 | the session: chat, welcome, Rules, Projects |
| `surface` | `#ffffff` | 1.000 | `#111111` | 0.178 | cards, the composer, popovers |
| `panel` | `#fcfcfc` | 0.991 | `#000000` | 0.000 | every right-side surface: side bar, Session column, file view |
| `selected` | `#ffffff` | 1.000 | `#1d1d1d` | 0.231 | the selected sidebar row |

### Theme
One look, Calmly smooth, in light and dark (`window.json` keeps the mode). Every face is Anthropic Sans: Text for every word (interface, replies, code, the terminal, diagrams), Display for the large lines (`fonts.rs`). It passes `palette_check.rs` in both modes.

| | Light | Dark |
|---|---|---|
| Canvas / session / accent | `#fafafa` / `#fcfcfc` / `#7a1f3d` | `#000000` / `#000000` / `#c44673` |

Faces (UI / display / code / replies): Inter / Inter / JetBrains Mono / Inter. Corners button · card · field · composer · pressed: 8 · 12 · 12 · 12 · 8. Row · title bar · chat: 30 · 40 · 15.

### Terminal
The dock's 16 colours, on `stage` (`palette_check.rs` holds them to AA).

| # | Light | Dark |
|---|---|---|
| 0 | `#262626` | `#595959` |
| 1 | `#a82e22` | `#e87d6d` |
| 2 | `#46750c` | `#a8e052` |
| 3 | `#85510e` | `#e5b96e` |
| 4 | `#285680` | `#8ab0d6` |
| 5 | `#7a1f3d` | `#e0889f` |
| 6 | `#1e6668` | `#7ec2be` |
| 7 | `#636363` | `#d4d4d4` |
| 8 | `#575757` | `#8c8c8c` |
| 9 | `#bf3626` | `#f29687` |
| 10 | `#3d6909` | `#baed6b` |
| 11 | `#945615` | `#edc987` |
| 12 | `#23649e` | `#a3c4e5` |
| 13 | `#8f2447` | `#eb9eb2` |
| 14 | `#1b7375` | `#9ad3cf` |
| 15 | `#171717` | `#f5f5f5` |

### Colors
Contrast is the WCAG ratio of text on `stage`, of a colour on `surface`, or of white text on a fill.

| Token | Light | Contrast | Dark | Contrast | Role |
|---|---|---|---|---|---|
| `text_strong` | `#18181b` | 17.3:1 | `#f5f5f5` | 19.3:1 | headings, names |
| `text` | `#18181b` | 17.3:1 | `#f5f5f5` | 19.3:1 | body text |
| `text_body` | `#18181b` | 17.3:1 | `#f5f5f5` | 19.3:1 | secondary prose |
| `text_muted` | `#696972` | 5.3:1 | `#a1a1a1` | 8.1:1 | labels, captions, icons |
| `text_subtle` | `#6a6a73` | 5.2:1 | `#a1a1a1` | 8.1:1 | placeholders and meta lines; AA on every ground |
| `border` | `#000000 @ 7.5%` | 1.2:1 | `#ffffff @ 8.0%` | 1.1:1 | hairlines |
| `border_strong` | `#d4d4d8` | 1.5:1 | `#2a2a2a` | 1.3:1 | outlined buttons, a switch at rest |
| `primary` | `#1a1816` | 17.7:1 | `#f5f5f5` | 17.3:1 | links, selected text, the focus edge |
| `accent` | `#7a1f3d` | 10.0:1 | `#c44673` | 4.0:1 | the mark, accent dots and lines (lifted at night) |
| `accent_fill` | `#7a1f3d` | 10.0:1 | `#861f43` | 8.4:1 | send, Save, the new-chat mark: the burgundy as a fill (deeper at night, white label) |
| `fill` | `#7a1f3d` | 10.0:1 | `#861f43` | 8.4:1 | filled buttons: ink on paper, paper on charcoal |
| `toggle_on` | `#1a1816` | 17.7:1 | `#f5f5f5` | 17.3:1 | a switch that is on |
| `mark_top` | `#7a1f3d` | 9.8:1 | `#c44673` | 4.5:1 | KodAct's mark, both strokes (`ui/kodact_mark.rs`) |
| `art_garnet` | `#822042` | 9.2:1 | `#ab3262` | 3.4:1 | the 3D garnet: the working dot's ball, the welcome sphere and the pictures (`ui/moons.rs`, `scripts/render-art`) |
| `art_grey` | `#8f8a8c` | 3.3:1 | `#9a9aa0` | 7.5:1 | the working dot's grey bead, the pictures' grey |
| `art_ring` | `#18181b` | 17.3:1 | `#c8c8cc` | 12.6:1 | the working dot's rings, before they fade toward the ground |
| `page_ink` | `#7a1f3d` | 10.0:1 | `#7a1f3d` | 10.0:1 | marks drawn on a design page, on their halo (`ui/design_marks.rs`) |
| `mark_heat_white` | `#fff6f8` | 1.0:1 | `#fff6f8` | 19.8:1 | the mark at its brightest as it arrives (onboarding); never at rest |
| `mark_heat` | `#c44673` | 4.6:1 | `#c44673` | 4.5:1 | the mark's bright signal as it settles, and a push's flare |
| `mark_heat_ember` | `#7a1f3d` | 9.8:1 | `#7a1f3d` | 2.1:1 | the mark's deep burgundy as it settles |
| `mark_heat_iron` | `#2a0d17` | 17.5:1 | `#2a0d17` | 1.2:1 | the mark near dark, last before its own colour |
| `fill_danger` | `#b82a1a` | 6.2:1 | `#ff8a7a` | 8.6:1 | destructive confirms |
| `success` | `#2f6b2b` | 6.4:1 | `#9fd39a` | 11.0:1 | done, passed |
| `danger` | `#b82a1a` | 6.2:1 | `#ff8a7a` | 8.2:1 | failed, errors |
| `warning` | `#8a5600` | 6.2:1 | `#ffc85a` | 12.3:1 | needs you |
| `memory` | `#6f5b1c` | 5.6:1 | `#e5c77a` | 8.5:1 | memory and rules, on its tint |
| `skill` | `#5a44c0` | 6.9:1 | `#b4a2ff` | 8.6:1 | a skill named in the composer, bold |
| `mode_auto` | `#6247c7` | 6.5:1 | `#a08cf2` | 6.8:1 | Auto mode |
| `mode_plan` | `#1f75cb` | 4.7:1 | `#428fdc` | 5.6:1 | Plan mode |
| `mode_bypass` | `#a32c12` | 7.2:1 | `#ec5941` | 5.5:1 | Dangerous mode |

### Contrast floors
- Meaningful text: 4.5:1 on every surface and hover wash.
- Icons, mode edges, the send arrow: 3:1.
- Placeholders and disabled text (`text_subtle`): 2.5:1, never body copy.
- Hairlines: 1.15:1 on every surface.
- Surface steps: at least 0.02 OKLab L apart, each within 0.004 of the mean step.

## Patterns

### Buttons (`ui/button.rs`)
One family; every control takes keyboard focus (a `primary` edge shows for the keyboard only), names itself to assistive technology, and swallows clicks while disabled or loading.
- Primary: 30px tall, padding 0 14px, radius 8px, `fill` with `fill_fg`, 500 weight. One per surface.
- Secondary and Outlined: `surface`, 1px `border_strong`, `hover` wash.
- Ghost: clear until hovered. Danger: `fill_danger`, white.
- Icon: 34px square, radius 8px, a 16px icon in `text_muted`; outlined squares 30px at 8px radius.
- Send: 30px, radius 8px, `accent_fill` with a white arrow; `accent_soft` with nothing to send; Stop is an ink ring round a square.
- Switch: 36x20px pill, 14px thumb sliding over 120ms; `toggle_on` when on, `border_strong` when off.
- Segmented: a `sunk` track, radius 8px; the chosen segment raised onto `surface` at 8px.

### Composer
- Width: up to 640px, centred
- One unit: a white box (radius 12px, 1px `border`, `border_strong` while focused, tinted by the mode when one is set) resting in a `sunk` tray
- Text: 14px; the outlined + bottom left and Send bottom right, 10px from the box's edges
- The tray: the project, the context ring, the model and the mode as quiet 28px selectors: a 14px icon, the label, an up-down chevron (a selector's mark; a lone chevron is only ever an expander, turning from right to down); washed on hover, raised onto `surface` with a hairline while open

### Card Default
- Border: 1px `border`
- Padding: 24px
- Radius: 12px
- Background: `surface`
- Usage: tool calls, file cards, code blocks

### Popover
- Border: 1px `border`, radius 12px, padding 4px
- Background: `surface`, with the two-layer popover shadow
- Usage: menus, pickers, the command palette

### File Card
- A file KodAct made, in its reply: up to 440px, `surface`, 1px `border`, radius 12px, padding 8px
- A 36x44 page tile (radius 4px, concentric with the card) previews it, its type in mono `primary`
- Title 600 `text_strong`; "Document · MD" caption `text_muted`; a bordered Download button
- Open: the edge turns `primary` at 60%

### Document Pane
- Beside the conversation, half the session, at least 460px; `surface` with a hairline on its left
- Header 48px: file icon, title, type; Copy, Download, Close as 26px quiet buttons
- Text 15px at 1.65 leading, lines up to 680px; the title in the display serif at 28px
- Enters with a 220ms ease-out, fading in from 16px to the right; Escape closes it

### Sidebar Row
- Height: 30px, radius 8px
- Current: the `active` wash, 500 weight, no border
- New chat: a round `accent` mark with a white +
- Collapsed: a 52px rail of icon buttons for the same actions
- Group labels: 12px caption

## Decisions

| Decision | Rationale | Date |
|----------|-----------|------|
| One colour, moss, not terracotta | The reference rations one warm orange to the primary action; KodAct keeps the rationing and takes the reference's own moss, calmer on cream and kin to the mark. | 2026-10-18 |
| Dusty blue, not moss | Moss read as too green beside the cream; a dusty blue from the Slate theme's family, warmed for cream, keeps the same rationing and contrast (5.4:1 on the session). | 2026-10-19 |
| Paper on paper | The session is a rounded sheet on the cream canvas with paper grain; the title bar and sidebar have no dividers, the sheet's edge is the split. | 2026-10-18 |
| Pills to press, rounded cards to hold | The contrast between the two shapes is the system: it says at a glance what acts and what holds. Cards, menus and fields are 12px, rows 8px, the composer 16px (they were 4px). | 2026-10-18 |
| Ink pills for the loud neutrals | New chat and needs-you are ink pills; the accent is kept for the one decision in front of you (Allow once, Send). | 2026-10-18 |
| Anthropic Sans only | One family everywhere, in its Text and Display cuts: the interface, replies, code, the terminal and diagrams. No other face is bundled or named. | 2026-10-26 |
| One look | The theme picker and its eleven other looks are gone; Calmly smooth, light and dark, is the app's one look. | 2026-10-26 |
| No generic AI icons | No sparkles, magic wands, robot heads or brains: each icon names its thing. Design is pencil-ruler (the Pen tool keeps pen-tool), skills a scroll, agents boxes (KodAct's cubes, many), memory a notebook, effort a gauge, context a ring (the composer's own), the permission mode a shield; thinking shows KodAct's own strike mark. One glyph, one meaning: the hand only ever says a chat waits on you. | 2026-11-02 |
| Three durations | Every transition takes one of three times: fast 120ms (anything leaving, a menu arriving, the edge draw), base 200ms (hovers, dialogs and notices arriving, the panel leaving), slow 280ms (the side panel arriving). Loops (the strike mark, a working node) keep their own beat. | 2026-11-02 |
| The heat rail | KodAct's signature: a run's opened steps hang on one rail, a node each in the shared status language (ember working, ink done, danger failed or declined, warning stopped); a running node glows in a ring of its heat, rose while it waits on you; the moment a step lands it flashes hot and cools to ink over 900ms, once, its label with it; while the run is live the rail glows ember with a spark running down it, and when it ends the glow cools off to a hairline (`heat_rail.rs`). | 2026-11-02 |
| One control per kind of choice | One of a few short options is a segmented control (`editor_kit::choice`); one of several options that each need a line of description is a radio list; chips are for picking several, or one from a long list. Where a setting is kept reads the same everywhere: This project, just me · This project, shared · All my projects. | 2026-11-02 |
| KodAct Ember | Warm paper and warm graphite, the sidebar a step deeper than the session, and one copper heat for the action, the current state and links: the forge's own colour, as calm as Claude Code's. | 2026-10-23 |
| KodAct Signal | The app takes KodAct's identity: its mark (a step, then a chevron) in place of the ingot, warm ink and paper, and two colours with separate jobs. Turquoise is rationed to the mark, Send, the one decisive action and a waiting dot; peach, the terminal's warm accent, is for links, focus, selection and switches; buttons and work in progress are ink. It replaces KodAct Ember, and an all-turquoise first pass that put the accent on every control. | 2026-11-11 |
| Lit where you read | Dark mode stacks as paper does by day: the frame (sidebar, title bar, side panel) deepest at #121212, the session a step up at #1a1a1a, cards #232323, so the conversation is the lit surface rather than a hole. At night the tints turn solid and neutral-leaning: the code pill #26303a, a table's header #2c2c2c on a card, callouts at a 0.09 wash so only their bar carries the hue; your message #2e2327; body text #e6e4e1 so long replies don't glow; the composer takes the session's ground under a #3a3a3a edge. | 2026-11-29 |
| A black night | Dark mode goes from charcoal to black, as a reading surface beside the new accents: the session #0e0e0e, the sidebar and title bar #161616, cards #1f1f1f, wells #0a0a0a, the selected row #262626, the terminal #121212, your message #261d21. Each step stays at least 0.036 apart in OKLab lightness; type, muted type and every accent keep AA on every ground. | 2026-11-28 |
| Postman's greys | The warm paper and the blue-black obsidian give way to plain neutral greys, after Postman's, so everything reads easily: by day #efefef / #f7f7f7 / white, at night #212121 / #282828 / #303030 with white type and #b0b0b0 secondary (a touch brighter than Postman's #a6a6a6, to keep AA on hovered and selected rows). Burgundy stays the one colour. | 2026-11-20 |
| KodAct burgundy | One colour replaces turquoise and peach: burgundy for the mark (`./<`), Send, filled buttons and the decision in front of you, and a lighter burgundy for links, focus, selection and switches. The Windows icon and the brand SVG carry the same burgundy; the startup film and the onboarding orbit are gone, and the working mark types, runs and clears `./<` like a line at a prompt. | 2026-11-20 |
| Sidebars lighter than the chat | At night the grounds are neutral greys with no cast, and the chat is the darkest place you read: the chat #141414; the sidebar a clear grey, #272727 (at least 0.08 OKLab L above the chat, held by palette_check); the side panel flat black matching the chat; the title bar between, #1b1b1b; cards #1f1f1f, your message #252525, the composer #1e1e1e, a selected row #333333. The secondary inks are lighter to read on them (#a8a8af, #808088). Colour comes from status (ember, rose, green) and faces, not from the grounds. By day paper keeps its ladder. | 2026-12-01 |
| Black night, blush day | The owner asked for better background colours, a black night and a premium look: the night grounds go near-black with only the faintest warmth of the burgundy, and the day takes a trace of it (OKLab chroma at most 0.02 at night and by day, within 25 degrees of the accent, held by palette_check). Night: the chat #0d090a, the sidebar #221a1d, the title bar and side panel #120d0e, cards and the composer #181214, a selected row #362a2e. Day: the chat #fef6f8, the sidebar #f9ecf0, the title bar #f3e5e9, cards white. The terminal stays neutral. | 2026-12-12 |
| One meaning per hue | Every coloured token belongs to one family and each family means one thing (palette_check::HUES checks every token's OKLab hue against its band): crimson is KodAct and the one primary action; red a fault or a destructive choice; amber work under way and what stops it; gold memory; green a change that landed; plum a chat that waits on you, and nothing else; sea (teal to sky) and indigo which project a row belongs to, the sidebar's project folders; blue the model's own work (reasoning, tools, Plan mode); violet what you add or let run on its own (skills, Auto mode). Everything else is ink: inline code, links, selection, focus. | 2026-12-11 |
| Signal: work is heat | Work in progress takes one colour of its own, the ember (`extra.ember`, `live`), held at least 25 degrees of hue from the burgundy and readable as text on every surface. The working mark (`activity3d.rs`), KodAct's own `./<` in depth: the dot, the slash and the angle cut as three solid pieces. Working, in ember, the dot orbits the slash (heating as it passes in front, hidden behind it), the slash turns on its long axis, and the angle pushes ahead as each orbit ends; it replaces every spinner wherever something runs: the working line, a chat in the sidebar, a task, a todo, an agent, a slash command. Waiting on you, it sways slowly in the mark's colours; cooled, it rests in muted ink; under reduced motion, the rest pose. Done work cools to ink. The `./<` mark stays the brand at rest. | 2026-11-30 |
| Burgundy, and ink for the rest | The accent is `#7a1f3d` (`#e0889f` at night) and keeps only the main action, the mark and a waiting dot. Links (underlined), focus, selection and switches become ink, so burgundy is the only colour on screen; errors move to a brick red held at least 25 degrees of hue away from it. Every right-side panel shares one header (44px), one background (`panel`) and one chrome (`ui/panel_chrome.rs`). | 2026-11-23 |
| One garnet for the 3D look | The owner saw that the Thinking dot and the 3D pictures did not match: the dot was the bright mark garnet (`#c44673`) with a flat light and near-white rings, the pictures a deeper garnet with a soft studio light. Both now meet at one 3D garnet (`art_garnet`, `#ab3262` at night, `#822042` by day) for the dot's ball, the welcome sphere and every picture, and the dot takes the pictures' soft light, grey bead and greyer rings (`art_grey`, `art_ring`). Marks, links and fills keep their own garnets. | 2026-12-20 |
| Garnet on one black | The owner found the night accent pink on the black: it becomes garnet, the burgundy as marks (`#c44673`, held at 3:1 on a hovered row and 25 degrees of hue from the error red) and as fills (`#861f43` for Send, Save and filled buttons, `#94234a` under the pointer). The setup window takes the app's own black (#000000, cards #111111) and garnet, so the first screen you see matches every screen after it. | 2026-12-16 |
| One panel choreography | Opening, the side panel's width slides in (slow, 280ms) and its content rises 8px and fades in 40ms behind it; closing, the content fades first (fast, 120ms) and then the width closes (base, 200ms). A file opened from the Files tab is pushed in 24px from the right over the list, which dims back; going back reverses it. A tab switch cross-fades with a 6px shift toward the tab, under an ink underline that slides between tabs. Moving the panel below the chat slides it up into its share. Full screen has no shimmer bar. Reduced motion keeps every end state with no movement. | 2026-11-23 |
| A neutral wash for the open row | The accent stays for the action; the open chat and the open screen lift by a grey wash. | 2026-10-23 |
| Composer at 620px | A comfortable measure for a prompt, the same in a chat and on the welcome page. | 2026-10-11 |
| Composer on the reading column | In a chat the composer takes the 760px column the reply is read in, so the two line up; on the welcome page it keeps its own measure. | 2026-10-23 |
| No name over a reply | The user's bubble already separates the turns; a name and mark over every reply only repeated it. | 2026-10-23 |
| Deny is quiet | A permission has one filled action, Allow once; Deny is a ghost button, a way out rather than an alarm. | 2026-10-23 |
| Every window leaves as it came | Each group has its own motion, in and out (`ui/motion.rs`): dialogs rise 14px over a dimming backdrop and sink away (200/120ms); the palette drops from above and lifts away; menus at an anchor unfold and fade back toward it (120ms); the composer's menus draw their jewel edge and fade back down; questions draw their edge in their colour and sink away; side panels and the dock slide in and back out (280/200ms); a notice springs up and drops away. A window that closes is kept a beat (`Presence`) so it leaves rather than vanishes. | 2026-10-25 |
| Replies at 15/24, rows 8 apart | Calm sets a reply at 15px on 24px lines and keeps a reply's rows (text, tool lines, cards) 8px apart, as Claude Code does: a third more on screen, read as a tool rather than a document. Paragraphs keep their own gap. | 2026-10-24 |
| Icons on a 12/14/16/20 scale | Desktop density: 14 in rows, 16 in controls, 20 for the composer's +; 12 inside captions. | 2026-10-12 |
