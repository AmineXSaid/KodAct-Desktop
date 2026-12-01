# Tokens: the mock against `src/theme.rs`

The rule from `.claude/rules/theme.md` stands: `src/theme.rs` is the single
source of tokens. Existing values are kept. New tokens go in the "KodAct
additions" section (`ExtraColors`, `Sizes`), each with a light and a dark
value. After any token change run `UPDATE_SYSTEM_MD=1 cargo test system_md`
and keep `src/palette_check.rs` green.

So: the mock's **roles** are binding. Its **CSS numbers** map onto the
theme's tokens. Where the mock needs a role the theme lacks, add a token.
Never write a literal colour or size in a view.

## Colour roles

| Mock token | Role | Use in the app |
|---|---|---|
| `--win` | the title bar and status bar ground | `extra.chrome` |
| `--side` | sidebar | `extra.pane` |
| `--stage` | the chat | `extra.stage` |
| `--card` | cards (todo, diff header, permission, changed files, goal check) | `colors.surface` |
| `--raised` | your bubble, the composer, popovers, pills | `extra.user_bubble`, `extra.composer_bg`, `colors.surface` for popovers |
| `--sunk` | diff and terminal body, command block, queued row | `extra.inset` (wells), `extra.sunk` (trays) |
| `--line`, `--line2`, `--line3` | hairline, stronger edge, strongest | `colors.border`, `extra.border_strong`; a third step only if a view needs it (add `border_emphasis`) |
| `--hover`, `--press` | row hover and pressed | `colors.hover`; pressed is `colors.text.opacity(0.07)` until a token exists |
| `--t1`…`--t4` | four inks | `colors.text_strong`, `colors.text_body`, `colors.text_muted`, `colors.text_subtle` |
| `--sig`, `--sigfill`, `--sigwash` | **you**: Send, the remote badge, the waiting dot, Needs you, the permission ring | `extra.accent`, `extra.accent_fill`, `extra.accent_soft` |
| `--add`, `--del`, `--err` | added lines and passing tests; removed lines; failure | `extra.success`, `extra.danger` (both), `extra.diff_add`, `extra.diff_del` |
| `--scrim` | behind the palette | `extra.scrim` |

## New colour tokens (add to `ExtraColors`)

Heat is the one new colour family. Today `extra.live` is a neutral grey in the
default look (`#b0b0b0` dark, `#616161` light), and `mark_heat_*` are the
mark's rose arrival, never a resting colour. Neither is the ember the mock is
built on, so add:

| Token | Dark | Light | Meaning |
|---|---|---|---|
| `heat` | `#e9a35c` | `#b0600f` | work in progress, and only that: a live step's dot, the live rail, the strike mark, the ribbon's live ticks, the "now" criterion |
| `heat_wash` | `#e9a35c` at 11% | `#b0600f` at 10% | the ring round a live dot, the warm row in "Used in this chat" |
| `heat_hot` | `#fff3e4` | `#f08a1c` | the instant a step lands (the first 30% of cooling) and the strike's blow; never a resting colour |

`palette_check.rs` must cover them: `heat` holds 3:1 as a UI part on `stage`,
`pane` and `surface` in both modes. Run `/ui-design:color-palette` if a value
has to move, then put the result in theme.rs.

## Sizes

| Mock | Theme | Decision |
|---|---|---|
| title bar 40px | `size.titlebar` 36 | keep 36 |
| sidebar 248px | `size.sidebar` 288 | keep 288 |
| reading column 680px | `size.column` 760 | keep 760 |
| side panel 364px | `size.session_panel` 300 | keep 300 unless the lens tabs don't fit; then raise the token, don't hard-code |
| status bar 26px | `size.statusbar` 26 | same |
| rows 30 / 32px | `size.row` 30 | use the token |
| quiet line (a step) 28px | `size.quiet_line` 26 | keep 26 |
| icons 12 / 14 / 16 / 20 | `icon_xs`, `icon_sm`, `icon`, `icon_lg` | same scale, 2px Lucide stroke |
| composer corners 16px | `size.composer_radius` 16 | same |
| chat text 15 / 23 | `size.chat_text`, `line_height_chat` | same |

New sizes to add:

| Token | Value | For |
|---|---|---|
| `ribbon` | 18 | the turn map's hit width (it draws 2px and 4–6px ticks inside) |
| `rail_dot` | 7 | a step's dot on the heat rail |
| `inbox_width` | 400 | the Needs you popover |
| `bench_label` | 52 | the measurement chart's label column (and 64 for its value column: `bench_value`) |

## Radii: decision D1

The mock rounds cards at 12px, buttons at 8px and rows at 7px. The theme's
`Look::Calm` form is 4px for cards, rows and fields and a pill for things you
press ("pills to press, rounded cards to hold"). **Default: keep the theme's
roles** (`radius.card`, `radius.button`, `radius.pill`, `radius.control`) and
map each mock element to its role. Only if the owner asks for the softer mock
corners, change `Look::form` (one place) rather than any view.

## Motion tokens

The theme says motion uses three durations: fast 120, base 200, slow 280.
The mock adds two:

| Token (add to `Sizes`) | Value | For |
|---|---|---|
| `tap_ms` | 100 | press feedback (scale to 0.97) |
| `cool_ms` | 900 | **the cooling**: a step landing hot and cooling to ink, the rail's glow fading. This is the one deliberate showpiece animation (decision D2 below) |

Curves: the app's `ease_out_quint` stands for the mock's
`cubic-bezier(.16,1,.3,1)`. The "move" curve `(.65,0,.35,1)` is an
ease-in-out cubic: add it beside the others in `ui/motion.rs` as `ease_move`.
Every duration goes through `motion::played(ms)`, which already handles
`KODACT_REDUCED_MOTION=1` and `KODACT_SLOW_MOTION`.

## Decisions to confirm with the owner before building

- **D1 radii:** keep the theme's roles (default) or adopt the mock's softer
  corners in `Look::form`.
- **D2 glow:** `DESIGN.md` says "no glows". The mock keeps glow on exactly two
  things: a live step's dot and the live rail. Default: allow those two,
  and write the exception into `.interface-design/system.md`'s source in
  `src/system_md.rs`, so DESIGN.md says so.
- **D3 live colour:** keep `extra.live` grey for the other places it's used
  and move only the heat rail, the strike and the ribbon to `heat` (default),
  or set `live` to ember everywhere.
- **D4 cool_ms:** a fourth duration (900) outside the three-duration rule,
  for the cooling only.
