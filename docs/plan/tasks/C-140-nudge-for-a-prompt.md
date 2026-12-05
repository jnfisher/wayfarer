---
id: C-140
title: "A running bot asks for a prompt the game did not show, and a blessing waits a round after any cast"
tier: B
size: S
wave: 27
depends: [C-101, C-105]
crate: wayfarer-brain
touches:
  - crates/wayfarer-brain/src/session.rs (`nudge_at`, `NUDGE_QUIET`)
  - crates/wayfarer-brain/src/bless.rs (`spell_at`, `CastResult::Busy`)
  - crates/wayfarer-brain/tests/spells.rs
  - docs/brain.md ("Typing beside the bot", Blessings)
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

- In the party rest after the next fight, every 5 s Lexi cast `mend` on Penny and then
  `star`, which the game refused: "You have already cast a spell this round!". Blessing took
  that for a failure: tried again a round on, after the next `mend`, and after three held for
  five minutes. Starlight never went on, and each refusal broke the meditation. John:
  "fix the starlight thing in the same release".

## Behaviour

- With the bot running, nothing in flight, no typed line waiting, no walk or re-sync, not
  resting, and the last line sent answered with a prompt: once the game has been quiet
  `NUDGE_QUIET` (1 s) after a whole line it showed with no prompt after it, the bot sends an
  empty line. Its prompt lets the bot decide. One per such line: sending clears it.
- A blessing is not cast within a round (5 s) of any cast of the character's own (a spell's
  damage or effect line, a failure or a resist), whichever mode sent it; heals go first.
- "You have already cast a spell this round!" for a blessing is not a failure: it is tried
  again a round on, with no count towards the hold.

## Done when

- `tests/spells.rs`
  `an_area_spell_with_nothing_left_and_no_prompt_is_answered_with_an_empty_line`: after the
  round that kills the last rat and a "no effect" line with no prompt, the bot sends an empty
  line and looks for the next.
- `tests/spells.rs` `a_blessing_waits_a_round_after_a_heal`: a heal, then the rest, then the
  blessing a round after the heal, not straight after it.
- `docs/brain.md` "Typing beside the bot" and the blessings section say so.
