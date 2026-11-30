# Signal theme → `src/theme.rs`

`signal-theme.css` is the theme configuration extracted from
`04-signal-live.html`. This table says which `theme.rs` token carries each
variable, in light and dark. Where the value differs from the mock, the reason
is given. Every one is held by `palette_check.rs`.

## Surfaces

| Variable | Token | Dark | Light |
|---|---|---|---|
| `--surface-chrome` | `extra.chrome` | #09090a | #e9e9e8 |
| `--surface-pane` | `extra.pane`, `extra.panel`, `colors.sidebar` | #0e0e0f | #f0f0ef |
| `--surface-stage` | `extra.stage`, `colors.canvas` | #0b0b0c | #f8f8f7 |
| `--surface-card` | `colors.surface` | #131315 | #ffffff |
| `--surface-raised` | `extra.selected`, `extra.user_bubble`, `extra.composer_bg`, `extra.table_head` | #19191c | #ffffff |
| `--surface-sunk` | `extra.sunk` | #070708 | #f1f1f0 |

## Washes, lines, depth

| Variable | Token | Dark | Light | Note |
|---|---|---|---|---|
| `--wash-hover` | `colors.hover` | white 3.5% | black 3.5% | |
| `--line` | `colors.border` | white **7.5%** | black 7.5% | Dark: the mock's 6.5% fell under the 1.15:1 hairline floor on the title bar |
| `--line-strong` | `extra.key_line` | white 11% | black 12% | |
| `--top-light` | `Theme::top_light()` | white 4.5% inset | white 90% inset | |
| `--lift` (first part) | `Theme::elevation_grain()` | black 40% 1px | black 4% 1px | cards |
| `--lift` | `Theme::elevation_popover()` | + 0 8 24 −12 black 70% | + 0 8 24 −14 black 25% | popovers, pills |

## Ink

| Variable | Token | Dark | Light |
|---|---|---|---|
| `--ink-1` | `colors.text_strong` | #f3f3f4 | #121213 |
| `--ink-2` | `colors.text`, `colors.text_body` | #d9d9dc | #2a2a2c |
| `--ink-3` | `colors.text_muted` | #9d9da4 | #5e5e64 |
| `--ink-4` | `colors.text_subtle` | #6c6c74 | #8a8a90 |

## Signal, heat, change

| Variable | Token | Dark | Light | Note |
|---|---|---|---|---|
| `--signal` | `extra.accent`, `extra.mark_top` | #e0889f | #7a1f3d | |
| `--signal-fill` | `extra.accent_fill`, `extra.fill` | #a8324f | #7a1f3d | |
| `--signal-wash` | `extra.accent_soft` | #3a1a24 (solid) | #f3dde3 | solid so it never mixes with its ground |
| `--ember` | `extra.ember` = `extra.live` | #e9a35c | **#9a520f** | Light: the mock's #a85a12 is 4.45:1 on the sidebar, under the 4.5:1 text floor |
| `--ember-wash` | `extra.ember_wash` | ember 10% | ember 9% | |
| `--white-hot` | `extra.white_hot` | #fff7ef | #7a1f3d | |
| `--add` | `extra.success`, `code.added` | #9fd39a | #2f6b2b | |
| `--del` | `code.removed` | #f0928a | #a8322a | |
| `--add` 9% / `--del` 9% | `extra.diff_add` / `extra.diff_del` | | | the diff rows' grounds |
| `--error` | `extra.danger` | #ff8a7a | #b82a1a | |

## Shape

| Variable | Token | Value |
|---|---|---|
| `--radius-control` | `radius.button`, `radius.compact`, `radius.control`, `radius.segment` (Look `corners`) | 8 |
| `--radius-card` | `radius.card`, `radius.field` | 12 |
| `--radius-box` | `size.composer_radius` | 16 |
| `--radius-key` | `radius.small` | 4 |
| `--radius-pill` | `radius.pill` | 9999 (badges only) |

## Sizes

| Variable | Token | Value |
|---|---|---|
| `--size-titlebar` | `size.titlebar` | 40 |
| `--size-statusbar` | `size.statusbar` | 26 |
| `--size-sidebar` | `size.sidebar` | 248 |
| `--size-panel` | `size.session_panel` | 372 |
| `--size-column` | `size.column` | 680 |
| `--size-lens` | `size.panel_header` | 44 |
| `--size-card-head` | `size.card_head` | 38 |
| `--size-row` | `size.row` | 30 |
| `--size-chat-row` | `size.chat_row` | 32 |
| `--size-control` | `size.control` | 26 |
| `--size-chip` | `size.hit_sm` | 28 |
| `--size-button` | `size.button_h`, `size.hit_lg` | 30 |
| `--size-kv-label` | `size.kv_label` | 62 |
| `--size-icon-sm / icon / icon-lg` | `size.icon_xs / icon_sm / icon` | 12 / 14 / 16 |

## Type

Every face is Anthropic Sans (`fonts.rs`): the theme rule names no other, so
the mock's JetBrains Mono labels are set in it. The app's scale is whole
pixels; the mock's half sizes round to the scale: 10.5 → 11 (`size.key_text`),
11.5 / 12.5 → 12 (`text.caption`) / 13 (`text.body_sm`), 13.5 → 13 or 14.
Replies: the mock's 15 on 23 in Inter is 14 on 23 in Anthropic Sans, which
runs a step large (`BRAND_STEP`; `size.chat_text`, `size.line_height_chat`).

## Motion

| Variable | Token |
|---|---|
| `--dur-fast` 120 | `size.pop_in_ms`, `size.window_out_ms` |
| `--dur-base` 200 | `motion_ms`, `size.window_in_ms`, `size.panel_out_ms` |
| `--dur-slow` 280 | `size.panel_in_ms` |
| `--beat-strike` 1.2s a blow | `activity.rs` `LAP` (two blows) |
| `--beat-spark` 2.2s | `heat_rail::live_line` |
