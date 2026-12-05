---
id: C-139
title: "A prompt answers the bot's command only after its echo, a character that meditated never falls back to rest, and a leader's own rest is the party's"
tier: B
size: M
wave: 27
depends: [C-045, C-067, C-138]
crate: wayfarer-brain
touches:
  - crates/wayfarer-brain/src/executor.rs (`Echo`, `ECHO_WAIT`, `chunk`)
  - crates/wayfarer-brain/src/session.rs (`feed`)
  - crates/wayfarer-brain/src/recover.rs (`outcome`)
  - crates/wayfarer-brain/src/party.rs (party rest)
  - crates/wayfarer-brain/tests/fight.rs, tests/party.rs, tests/game/mod.rs (`before_echo`)
  - docs/brain.md ("Typing beside the bot", Recover on 1.20, "Parties")
---

## Goal

A follower meditates with its leader instead of meditating and then resting at once, and
stands by no more while the leader rests or meditates.

John (2026-12-04), Penny with Lexi in the Orc Barracks: "why is penny meditating THEN resting
when med is always preferable to resting? a player with med should never rest", and "if a
leader stops to rest/med, the follower should rest/med".

## Inputs

Penny's and Lexi's logs on the live host (2026-12-04, 20:28 to 20:37):

- Penny's Recover sent `meditate`; `Lexi kneels to meditate.` and its prompt reached the brain
  after the line went but before the game echoed it. The executor took that prompt as the
  answer; Recover, having heard no `You are now meditating.`, logged "no answer to meditate:
  the character rests instead" and sent `rest` 5 ms later. The game's own answer came next.
  Lexi did the same nearly every rest that evening, on Penny's lines.
- Lexi's rest, broken by a fight and taken up again over her rest line ("Recover: not
  finished"), was her own: no one was under a rest line, so no party rest, and Penny stood
  ("Waiting here").
- The server echoes a command's text after the prompt, then `\r\n` for its Enter; a line from
  another player starts with `ESC[79D ESC[K` and ends with a prompt of its own.

## Behaviour

- Once the connection has echoed a command's line, a prompt answers the command in flight only
  after its echo. No echo within `ECHO_WAIT` (1 s): the next prompt answers it, as before.
- A character that has meditated is never taken for one without Meditate.
- A party rest starts when the leader rests or meditates at all, as when a member falls under
  its rest line; a follower resting on its own still does not start one.

## Done when

- `tests/fight.rs` `on_1_20_a_prompt_before_the_echo_does_not_answer_meditate`: another
  player's line and prompt between `meditate` and its echo; no `rest` goes.
- `executor` unit tests: the echo's shape; a stray prompt before the echo does not answer;
  `ECHO_WAIT`; a connection never seen to echo answers at once.
- `party` unit test `a_leader_resting_above_its_rest_line_rests_the_party`.
- `docs/brain.md` says so.
