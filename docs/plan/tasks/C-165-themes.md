---
id: C-165
title: "Themes: tokens for colour, type and borders; Modern, Cartographer (day and night) and Classic; a switcher"
tier: B
size: M
wave: 32
depends: [C-161]
crate: ui
touches:
  - ui/src/app.css (the `--vga-*` variables become tokens), ui/src/themes/*.css (new)
  - ui/src/lib/theme.ts (`VGA_THEME`, `themes`, `terminalTheme`), ui/tests/theme.test.ts
  - ui/src/App.svelte (the switcher on today's bar), every component that names a colour
  - ui/public/fonts/ (bundled fonts and their licences)
  - docs/web-ui.md ("Themes")
---

## Goal

The page's look is a theme: one set of named tokens, four values of it, chosen in the browser.
Today's page under Classic looks as it does now; under the others it changes colour and type
without changing layout. The new views of waves 32 and 33 are written against the tokens only.

John (2026-12-16): "Let's make classic can just be a styling theme, and also develop another
theme alongside the default (surprise me)", with "a theme switcher". After seeing the third
theme he asked for "a darker-mode" one as well: Cartographer has a Day and a Night.

## Inputs

- `docs/plan/11-modern-ui.md` "Themes"; `ui-mockups/play.png` (Modern), `cartographer.png`,
  `cartographer-night.png`, `classic.png`.
- `ui/src/app.css`, `ui/src/lib/theme.ts`, `docs/web-ui.md` on the font and the palette.

## Behaviour

- **Tokens**: surfaces (page, panel, raised, inset), text (strong, normal, dim), lines, one
  colour per state (running, fighting, resting, paused, off, danger, warning, party, loot,
  exp, mana, health), the elements' colours (cold, fire, stone, lightning, water, poison),
  fonts (ui, mono, display), sizes, radii, border style. No component names a colour, a font
  or a radius outside them.
- **Themes**: Modern (dark, as `play.png`), Cartographer Day (chart paper, ink, sea blue,
  magenta for routes, small capitals for places), Cartographer Night (the same chart on deep
  navy), Classic (the VGA palette, the VGA font everywhere, square corners, box-drawing
  borders).
- **The terminal** keeps the VGA font and the game's sixteen colours in every theme. Classic
  uses them as they are (`VGA_THEME`). Another theme may shift them only to stay readable on
  its background (black text on paper for Day), and each of the sixteen still differs from
  the others: a test holds a contrast of 4.5 to 1 against the terminal's background for the
  eight light ones and 3 to 1 for the dark.
- **The switcher** is a menu on the bar: the four by name, the current one ticked. The choice
  is kept in `localStorage` and applies at once, with no reload and no flash of another theme
  on load.
- **Default**: today's page starts in Classic, as it looks now, until the new page becomes the
  default (C-176); the new page (C-166) starts in Modern. A choice made wins for both.
- **Fonts** are bundled, with their licences: the page works with no network. Inter and
  JetBrains Mono for Modern; for Cartographer a serif with small capitals under the Open Font
  License (the card picks one and names it).

## Design notes

- CSS custom properties on the root, a `data-theme` attribute, one file per theme. The
  xterm.js theme is built from the same file's sixteen colours.
- Box-drawing characters built into strings (`lib/header.ts`, `lib/bot.ts`, `Tile.svelte`) are
  today's page and stay as they are; do not theme them.

## Done when

- Under Classic, `npm run screenshot` of today's page matches the one from before the card
  (attach both; say what differs, if anything).
- `ui/tests/theme.test.ts`: every theme defines every token; the terminal contrasts hold; the
  choice is stored and read; an unknown stored name falls back to the default.
- A search of `ui/src` finds no colour literal outside `themes/` and `theme.ts`.
- `docs/web-ui.md` has "Themes".

## Tests

As above, with `npm run check`.

## Notes for the agent

- The mock-ups' exact colours are not in the repository; take them from the pictures and say
  so. They show intent: readable and consistent beats matching a pixel.
- It depends on C-161 only because C-161 changes today's tile and `lib/bot.ts`.
