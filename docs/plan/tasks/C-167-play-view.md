---
id: C-167
title: "The Play view: one to six terminal panes, a roster to pick them, one input line that goes to one, several or the party, Keys mode"
tier: B
size: L
wave: 32
depends: [C-166]
crate: ui
touches:
  - ui/src/play/Play.svelte, Pane.svelte, PaneHeader.svelte, InputLine.svelte (new)
  - ui/src/Terminal.svelte (the terminal taken out of `Tile.svelte`, used by both)
  - ui/src/lib/input.ts, ui/src/lib/panes.ts (new), ui/src/lib/keys.ts
  - ui/tests/panes.test.ts, ui/tests/input.test.ts
  - docs/web-ui.md ("Play")
---

## Goal

In the new page the characters are played in panes: the same terminals as today's tiles, under
a header that reads at a glance, with one input line for the view that can speak to one
character, to those on screen, or to a party.

John (2026-12-16): "show me how it looks if I want to interact with a given character or
multiple of them in their actual game view"; and "its useful to have a "keys" option …
where typed characters are happening in the game (eg for the fullscreen stat editor,
which needs direct key input). I think I'd like exp rate (exp/hr) in the individual character
tiles in the party view, along with mana bars (if they have them)".

## Inputs

- `docs/plan/11-modern-ui.md` "Play"; `docs/plan/05-ui.md` on typing beside the bot.
- `ui-mockups/play.png`, `play-one.png`, `play-party.png`, `play-keys.png`.
- `ui/src/Tile.svelte` (the terminal, scrollback, font fitting, the input line, keys mode),
  `ui/src/lib/input.ts`, `lib/header.ts`, `docs/web-ui.md` "Tiles", "The header", "Keys",
  "Resizing tiles".

## Behaviour

- **Panes.** The roster's ticks choose who is on screen, one to six; the order is the
  roster's. One pane fills the view; two and three sit side by side; four to six are two rows.
  Presets under the roster: "1 up" (the focused one), "Fighters" (those in a fight or on a
  loop), "Party" (the focused character's party), "All". The choice is kept per browser.
- **A pane** is the character's terminal exactly as a tile's is (80 columns, the VGA font
  fitted to the pane, scrollback, selection, `Ctrl +`, `Ctrl -`, `Ctrl 0`), with a header:
  - first row: a dot for the state, the name, class and level, the HP bar and numbers, the
    mana bar and numbers when the class has mana, exp per hour, the party chip ("Leading 4",
    "Following Elsabet", "Separated"; a click does what today's chip does), **Map**, **Keys**,
    `⋯`;
  - second row: today's bot controls, from the same functions the tile uses (`botButtons`,
    the flee and boss switches, the errands menu, the connection button), until C-168;
  - third row: the room's title and the narration line.
  The bars move to a new length over about 300 ms; nothing blinks or pulses.
- **Focus**: a click in a pane, or `Alt+1` to `Alt+6`; the focused pane has the accent
  border. `Alt+Z` shows the focused pane alone and back.
- **The input line** is one, under the panes. It sends to the focused character with every
  rule today's line has (history per character, `?` on an empty line, the keypad, what a typed
  command does to the bot). **Typing to** widens it: the focused pane, everyone shown, the
  whole party. A prefix addresses one line without changing anything: `2:rest` (the second
  pane), `kas:n` (the one character whose name starts so), `party:n`, `all:rest` (every
  character in the realm). A prefix is one only when the text before the colon is a pane's
  number, `party`, `all` or the start of exactly one name; anything else is sent as typed,
  and a line starting `\` is sent without its `\` and never read as a prefix.
- A line to several goes to each as if typed in its own line, a moment apart in roster order.
- **Keys mode** (the pane's **Keys**, or `Ctrl+K` for the focused pane): as today, what is
  typed goes to that pane's game key by key; the pane says so on its border and the input
  line shows "keys go to Kasimir: Esc Esc or Keys to leave" and what was sent. Only one pane
  at a time.

## Design notes

- Take the terminal out of `Tile.svelte` into its own component first, used by the tile and
  the pane, with no change to the tile (its tests and screenshot hold).
- `lib/panes.ts` holds what is pure: which panes for a preset, the grid for a count, the
  reading of a prefix. `lib/input.ts` keeps the rules of a typed line.
- No bot logic here, and nothing new on the wire.

## Done when

- `ui/tests/panes.test.ts`: presets, the grid for one to six, the stored choice; prefixes: a
  number, a name's start, an ambiguous start (sent as typed), `party`, `all`, `\`.
- `ui/tests/input.test.ts`: a line to three panes is three lines in order; history stays per
  character.
- Today's page is unchanged (its screenshot, its tests).
- The pull request has a screenshot beside each of the four mock-ups and says what differs
  and why.
- `docs/web-ui.md` has "Play".

## Tests

As above, `npm run check`.

## Notes for the agent

- The mock-ups show up to four panes; six is required because today's page shows six tiles
  and John's rule for this work is "Above all else I Don't want to lose functionality".
- The mock-up's hint "Tab completes monsters and spells" is not asked for; leave it out.
