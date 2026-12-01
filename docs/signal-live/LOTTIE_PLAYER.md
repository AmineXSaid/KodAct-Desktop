# Animated icons: a small Lottie player for GPUI

The 25 icons in `assets/anim/` are useAnimations' Lottie files (MIT: code and
animations free for commercial use; keep `assets/anim/LICENSE` and add
useAnimations to the app's licence list). They're drawn on a 32×32 canvas with
the icon on a 24×24 grid in the middle (anchor 12,12 at 16,16), 2px strokes,
round caps and joins. That's Lucide's geometry, which the app's static icons
use.

GPUI has no Lottie support, so the app needs a player. These files use only a
small part of the format, so write a player for exactly that part and nothing
more. Don't add a general Lottie crate. `velato` draws through vello, not
GPUI's renderer. A frame-by-frame bitmap export would come out blurry at 125%
and 150% scaling.

## What the 25 files use (scanned, not guessed)

| Feature | Files | Needed |
|---|---|---|
| Shape layers (`ty: 4`) | all 25 | yes |
| Groups (`gr`) with a group transform (`tr`) | all 25 | yes |
| Paths (`sh`): vertices `v`, in/out tangents `i`/`o`, closed `c` | all 25 | yes |
| Animated paths (path morph) | folder, maximize | yes: interpolate vertex by vertex (same count) |
| Stroke (`st`): colour, width 2, round caps and joins | all 25 | yes, but **ignore its colour**: draw in the icon's text colour |
| Fill (`fl`) | bell-ring (the clapper) | yes, in the text colour |
| Trim paths (`tm`), start and end animated, offset 0, mode 1 | copy, check, edit, pull-request, share, arrow-down, list, folder | yes |
| Merge paths (`mm`) | refresh, maximize | treat as a no-op (they're only stroked) |
| Layer transform: position, rotation, scale, opacity animated | 4–8 each | yes |
| Group transform: position, rotation, scale, opacity animated | 1–5 each | yes |
| Layer parenting (`parent`) | bell-ring | yes: compose the parent's transform first |
| Keyframes with bezier easing (`i`/`o`) | all 25 | yes |
| Hold keyframes (`h: 1`) | terminal | yes |
| Spatial tangents (`to`/`ti`) on position | copy, trash, edit, share | yes: position moves on a cubic between keyframes |
| Masks, mattes, effects, expressions, precomps, images, text | none | **no**: reject a file that has them (debug assert) |

## Design

Two files, `src/ui/lottie.rs` (pure, no GPUI types except geometry) and
`src/ui/anim_icon.rs` (the element).

**`lottie.rs`**

- Embed the files in the binary like the icons are: an `anims!` list in
  `src/assets.rs` with `include_bytes!("../assets/anim/<name>.json")`.
  `serde_json` (already pinned) parses them.
- `serde` structs for the subset above (`#[serde(default)]` wherever a field
  can be missing). Parse once per file into an `Arc<Anim>` and cache it by
  name in a `OnceLock<HashMap>`.
- `Anim { w, h, ip, op, fr, layers }`. `Value<T>` is either `Static(T)` or
  `Keyed(Vec<Keyframe<T>>)`. `T` is `f32`, `[f32; 2]`, `[f32; 3]` or `PathData`.
- `fn sample(&self, frame: f32) -> Vec<Stroke>` returns, per drawable shape,
  its cubic segments in canvas units after all transforms and trim, plus
  `filled: bool` and `opacity: f32`.
- Easing: Lottie's `o` (out tangent of the previous key) and `i` (in tangent
  of the next) are the control points of a CSS-style cubic-bezier in time.
  Solve x→t with Newton steps (5 iterations, bisection fallback), then
  evaluate y.
- Transform order (per layer and per group): translate(position) ·
  rotate(r°) · scale(s/100) · translate(−anchor). Compose parent layers
  first, then groups from the outside in.
- Trim: measure the path's length (flatten each cubic into 16 segments),
  keep the part between start% and end% (swap them if start > end), and
  rebuild it as cubics with de Casteljau splits at the cut points.
- Frames: `frame = ip + elapsed * fr`, clamped to `[ip, op − 1]`. Playing
  backward runs `elapsed` down.

**`anim_icon.rs`**

- `AnimIcon::new("settings").size(t.size.icon_sm).interaction(Hover)`,
  colour from `text_color`, like the existing `icon()` helper.
- Draw with `canvas` → `PathBuilder::stroke(width)` and
  `PathBuilder::fill()` → `window.paint_path(path, color.opacity(o))`.
- **Scale:** the canvas is 32 units and the icon's 24-unit grid must land on
  the element's size. Use `scale = size / 24` and offset by `−4 · scale`
  (draw the 32-unit canvas 133.33% of the element's size, centred). Stroke
  width = `2 · scale`, the same as the app's Lucide SVGs at that size.
- **Crisp, not pixelated:** paths are vectors drawn every frame at the
  window's scale factor. Never cache a bitmap of a frame. Don't round
  vertex positions. Do snap the element's own origin to a whole device
  pixel, as the other icons are.
- State per instance (a small struct in the parent view, keyed by an
  `ElementId`): `progress`, `direction`, `playing`, `started_at`. While
  playing, call `window.request_animation_frame()` from the paint
  callback. Stop requesting when it ends. No timers.
- Hover and focus come from the host button: the button passes its hover
  state down (`.on_hover`). The icon never takes the mouse itself.
- `reduced_motion()`: show frame 0 (or the last frame for an "on" toggle,
  or after `once`), and never request frames.

## Where each icon goes

| Place | File | Interaction |
|---|---|---|
| Needs you badge | `bell-ring` | once, each time a new ask arrives |
| Inbox popover title | `inbox` | once, when it opens |
| Side panel toggle | `sidebar` | click-replay |
| Settings (sidebar foot) | `settings` | hover |
| Your message: Edit, Retry, Copy | `edit`, `retry`, `copy` | hover, hover-replay, hover (then a drawn check on copy) |
| Queued message: remove | `trash` | hover |
| Composer add | `plus-to-x` | toggle with the add menu |
| Window maximize | `maximize` | toggle with the window state |
| Lens tabs: Session, Plan, Files, Browser | `layers`, `list`, `file`, `globe` | once, when the tab is chosen; hover-replay |
| Permission card title | `shield` | once, when the card arrives |
| Answered line | `check` | once |
| Create PR | `pull-request` | hover-replay |
| Status bar Terminal | `terminal` | hover-replay |
| Share | `share` | hover |
| Project chip, Projects, Documents | `folder`, `file` | hover, hover-replay |
| Jump to latest | `arrow-down` | once, when it appears |
| Theme switch | `sun`, `moon` | once, on switch |
| Components (design tools only) | `tag` | hover-replay |

## Tests (in `lottie.rs`)

- Every file in `assets/anim/` parses, and has none of the rejected features.
- `sample(ip)` and `sample(op − 1)` are finite for every file (no NaN).
- Easing: a linear key (`o = i = (0,0)/(1,1)`) gives `y == x` within 1e-4.
- Trim at 0–100% returns the whole path, and 50–50% returns nothing.
- The settings gear at frame 0 matches the static `settings` Lucide icon's
  bounding box within 0.5 units.
- A golden test: render `check` at frames 0, 10 and 44 into point lists, and
  compare with stored values.
