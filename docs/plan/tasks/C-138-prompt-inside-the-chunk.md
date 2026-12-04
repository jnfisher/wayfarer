---
id: C-138
title: "A prompt inside a chunk answers the last line sent: a typed line after a rank change in the same chunk goes once the game is quiet"
tier: B
size: S
wave: 27
depends: [C-101]
crate: wayfarer-brain
touches:
  - crates/wayfarer-brain/src/session.rs (`prompted`)
  - crates/wayfarer-brain/tests/typing.rs
  - docs/brain.md ("Typing beside the bot")
---

## Goal

A line the player types beside the bot after the party forms up goes at once, not 5 seconds
later, when the game printed a party member's rank change in the same chunk as our prompt.

John (2026-12-03), back in the Temple after the massive white dragon: wayfarer froze while he
typed for Lexi, he thought when the players join the group and move rank.

## Inputs

Lexi's logs on the live host (2026-12-03, 21:08 and 21:09):

- The brain sent `frontrank`. One chunk came back with the answer, the prompt, and after the
  prompt "Riley just moved to the front rank in your group." with no prompt after it.
- C-101 lets a typed line go 300 ms after such a stray line, but only once a prompt has
  answered the last line sent (`prompted`). `prompted` was set only when the chunk *ended* in
  a prompt, so the prompt inside this one never counted.
- John's Enters at 21:08:52 went in a burst at 21:08:57.66, after `TYPED_PATIENCE` (5 s);
  one at 21:09:42.9 waited until 21:09:47.0.

## Behaviour

- A prompt anywhere in a chunk counts as the game's answer to the last line sent; the
  chunk's end still decides whether the character is at a prompt now and whether a stray
  line follows it.

## Done when

- `tests/typing.rs`
  `a_line_typed_after_a_prompt_and_a_stray_line_in_one_chunk_goes_once_the_game_is_quiet`:
  after a chunk with the answer, the prompt and a `frontrank` line, the next typed line goes
  within 500 ms.
- `docs/brain.md` "Typing beside the bot" says so.
