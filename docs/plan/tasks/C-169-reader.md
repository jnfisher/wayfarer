---
id: C-169
title: "Reader: a pane can show the game's text as a modern page, and flip back to the terminal"
tier: B
size: M
wave: 32
depends: [C-164, C-168]
crate: ui
touches:
  - ui/src/play/Reader.svelte (new), ui/src/play/Pane.svelte
  - ui/src/lib/reader.ts (new), ui/tests/reader.test.ts
  - crates/wayfarer-proto/src/lib.rs, crates/wayfarer-brain/src/brain.rs (only if the events on the wire lack a line's text or colour)
  - docs/web-ui.md ("Reader")
---

## Goal

Each pane has a switch, Terminal or Reader. Reader shows the same game as text set in the
page's own type: the room as a small card, who is here and the exits as chips, damage lined up
on the right, the character's own lines apart from the rest. The terminal is always there
underneath and is what the game really sent.

John (2026-12-16), agreeing the terminal keeps the VGA font: "As an idea is it possible to
toggle between xterm.js and a modern render of the text?"

## Inputs

- `docs/plan/11-modern-ui.md` "Play", "Reader"; `ui-mockups/reader.png`.
- The events the page already gets for the dev panel (`docs/web-ui.md` "The dev panel",
  `docs/protocol.md`): each with its name, fields, and the line it came from.

## Behaviour

- **The switch** is on the pane's first row and is kept per character in the browser.
- **Reader draws from the parser's events, in order**, one row a line:
  - a room: its title as a heading, the description folded to two lines with "more", who is
    here (from C-164, hostile ones marked) and the exits as chips;
  - a blow or a cast: who, what, at whom, with the amount right-aligned in the colour of who
    took it, an element's mark on a spell's amount; a miss dimmed;
  - talk (says, gossips, telepaths, the party's) with the speaker's name set apart;
  - the character's own commands, as typed, on a line of their own;
  - a death, exp gained, loot and coins, each plainly;
  - **any line it has no drawing for, as the plain text of the line**, in the terminal's
    colours. Nothing the game sent is dropped or reordered.
- **Back to Terminal by itself** when Keys mode is turned on or the game clears the screen or
  moves the cursor (a full-screen editor, a menu); it says "Reader paused: full-screen" and
  comes back when the pane is a scrolling one again.
- **History**: Reader starts with what the page holds of that character's events (the dev
  panel's 2,000) and says "earlier lines are in Terminal" above them.
- The input line, the header and the bot are the same in both.

## Design notes

- `lib/reader.ts` turns an event into a row description; the component draws rows. A new
  event name falls through to plain text, so the parser can grow without this card's code.
- If the events lack what a row needs (the raw line with its colours, the seq), add that to
  what the brain sends and say so; do not parse the terminal's bytes in the page.

## Done when

- `ui/tests/reader.test.ts`: a recorded stretch of events (a room, a fight with a spell, talk,
  an unknown line, a death) gives the expected rows, the unknown line as text; a clear-screen
  pauses Reader.
- A screenshot beside `reader.png` in each theme.
- `docs/web-ui.md` has "Reader".

## Tests

As above, `npm run check`; the Rust checks if the wire changed.

## Notes for the agent

- This is the one card of the wave John called "an idea". If the events turn out too thin to
  draw a fight readably, ship the switch with rooms, talk and plain text, and list what is
  missing.
- It depends on C-168 only to keep the UI cards one at a time.
