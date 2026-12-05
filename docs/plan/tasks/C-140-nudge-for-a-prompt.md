---
id: C-140
title: "A running bot asks for a prompt the game did not show: an empty line a second after a line with none after it"
tier: B
size: S
wave: 27
depends: [C-101, C-105]
crate: wayfarer-brain
touches:
  - crates/wayfarer-brain/src/session.rs (`nudge_at`, `NUDGE_QUIET`)
  - crates/wayfarer-brain/tests/spells.rs
  - docs/brain.md ("Typing beside the bot")
---

## Goal

After an area spell clears the room, the bot looks for the next at once, not when the game's
next tick happens to print a prompt.

John (2026-12-05), Lexi and Penny in the Orc Barracks: after an AOE that kills everything,
another tick of the spell says "has no effect" and the bot sits for 10 s it doesn't need to.

## Inputs

Lexi's logs on the live host (2026-12-05, 13:33):

- Lexi's earthquake killed all six orcs in one round. The game repeats a cast area spell every
  round; the next round, with nothing left, printed `Your spell has no effect in this room!`
  and no prompt after it.
- The bot decides only at a prompt. The next one came with the game's next tick, 10 s later
  (`You hear movement to the east.`); at the next room's clear John pressed Enter himself.

## Behaviour

- With the bot running, nothing in flight, no typed line waiting, no walk or re-sync, not
  resting, and the last line sent answered with a prompt: once the game has been quiet
  `NUDGE_QUIET` (1 s) after a whole line it showed with no prompt after it, the bot sends an
  empty line. Its prompt lets the bot decide. One per such line: sending clears it.

## Done when

- `tests/spells.rs`
  `an_area_spell_with_nothing_left_and_no_prompt_is_answered_with_an_empty_line`: after the
  round that kills the last rat and a "no effect" line with no prompt, the bot sends an empty
  line and looks for the next.
- `docs/brain.md` "Typing beside the bot" says so.
