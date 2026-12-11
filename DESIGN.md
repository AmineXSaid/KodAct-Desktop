---
name: KodAct
description: The desktop app for KodAct CLI: a calm workspace for long agent sessions
colors:
  canvas: "#fef6f8"
  canvas-dark: "#0d090a"
  surface: "#ffffff"
  surface-dark: "#181214"
  sidebar: "#f9ecf0"
  sidebar-dark: "#221a1d"
  ink-strong: "#121213"
  ink-strong-dark: "#e9edf8"
  ink: "#2a2a2c"
  ink-dark: "#e4e7ee"
  ink-body: "#2a2a2c"
  ink-body-dark: "#c8c8c8"
  ink-muted: "#5e5e64"
  ink-muted-dark: "#a0a8b7"
  ink-subtle: "#8a8a90"
  ink-subtle-dark: "#8f9195"
  border: "rgba(0, 0, 0, 0.08)"
  border-dark: "rgba(255, 255, 255, 0.06)"
  accent: "#7a1f3d"
  accent-dark: "#e0889f"
  link: "#1a1816"
  link-dark: "#edeae6"
  success: "#2f6b2b"
  success-dark: "#9fd39a"
  danger: "#b82a1a"
  danger-dark: "#ff8a7a"
  warning: "#8a5600"
  warning-dark: "#ffc85a"
typography:
  prose:
    fontFamily: "Inter"
    fontSize: "15px"
    fontWeight: 400
    lineHeight: 1.533
  ui:
    fontFamily: "Inter"
    fontSize: "13px"
    fontWeight: 400
  caption:
    fontFamily: "Inter"
    fontSize: "12px"
    fontWeight: 400
  code:
    fontFamily: "JetBrains Mono"
  code-inline:
    fontFamily: "JetBrains Mono"
rounded:
  button: "4px"
  card: "4px"
  field: "4px"
  composer: "4px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "24px"
  xxl: "32px"
components:
  button-primary:
    backgroundColor: "{colors.accent}"
    rounded: "{rounded.button}"
  user-message:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.card}"
    padding: "10px 16px"
  quiet-line:
    textColor: "{colors.ink-muted}"
    typography: "{typography.ui}"
    height: "26px"
---

# Design: KodAct

> Generated from `src/theme.rs` by `src/system_md.rs`, with `.interface-design/system.md`. Change a token in theme.rs, then run `UPDATE_SYSTEM_MD=1 cargo test system_md`. The product record is `PRODUCT.md`; the theme above is the default one, light and dark, and every other theme keeps the same roles.

## Overview

An Operate surface: an app for long agent sessions, judged against Claude Desktop's calm. The reply is the hero; everything around it (the agent's activity, the chrome, the menus) is quieter than the words. Restraint, precision and one accent, not decoration.

## Colors

- **Neutrals** carry everything: a canvas, a slightly different sidebar layer, a surface for the few things that hold content (your messages, an opened change, a card that needs you), and five inks from strong to subtle.
- **The accent** is only for the primary action, the current selection and state (a waiting dot, a switch that is on). Never for decoration or an inactive control.
- **Status colours** (success, danger, warning) only mean status: a failed call, a stopped one, a change's size.
- Text holds 4.5:1 against its ground in every theme (`src/palette_check.rs`).

## Typography

One sans for interface and prose (Inter), in regular and semibold; replies at 15px on 23px lines. Code in JetBrains Mono; a name in prose (a file, a command) in JetBrains Mono, in the body's ink on a neutral pill with a hairline edge; a link in a reply in burgundy ink. Small text is sentence case: no uppercase labels and no label above a heading.

## Layout

The transcript and the composer share one 680px column and one edge. Paragraphs 12px apart; tight groups, generous separation. The sidebar is 248px.

## Elevation & Depth

Nearly flat. Lift (`elevation_grain`) only for what holds content you act on: the composer, a card that needs you; popovers a touch more. A filled or bordered button sits a hair off its surface (`elevation_button`) on a face a shade lighter at the top (`button_face`), and goes flat when pressed. No glows, no hard offset shadows, with one exception: running work glows ember on exactly two things, a live step's dot on the heat rail and the live rail itself, and both cool to ink when the step lands.

## Shapes

Corners from the tokens above; one radius per role. No coloured edge over 1px on cards or rows: a selected row is a soft fill.

## Components

- **Activity** (tool calls, runs of calls, thinking, answers): quiet lines in the muted ink, 26px high, no icons for what worked; opened, steps indent under a 2px neutral rule.
- **Your message:** a filled bubble without a frame.
- **Cards that need you** (permission, question): a lifted card; the primary action in the accent, the rest quiet.
- **Menus and popovers:** one style (radius, padding, row height, shadow) from the tokens.

## Do's and Don'ts

- Do let the reply be the loudest thing on screen.
- Do say what happened in words ("Couldn't write Cargo.toml"), not only with an icon.
- Don't put a kicker or eyebrow above a heading.
- Don't use mono as a technical costume: mono is for code, paths in changes, and data.
- Don't use colour for what isn't primary, selected or a state.
- Don't add motion that isn't a state change; transitions take 120, 200 or 280ms; outside the three, only press feedback (100ms), the cooling of a step that lands (900ms) and the opening (1250ms: letters 35ms apart, a 330ms flight to the title bar).
