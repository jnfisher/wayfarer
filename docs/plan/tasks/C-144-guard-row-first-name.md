---
id: C-144
title: "A guard's party row with the first name alone is that member's"
tier: B
size: S
wave: 27
depends: [C-131]
crate: wayfarer-brain
touches:
  - crates/wayfarer-brain/src/party_game.rs (`ParMember::is`)
---

## Goal

A leader whose follower guards someone still sees the follower in the party.

John (2026-12-06): "why is asa thinking Riley isnt in the group right now."

## Inputs

Asa's and Riley's logs on the live host, 2026-12-06 13:02 to 13:04 (local): every `par` of
Asa's listed `Riley guards Asa (Paladin) … - Frontrank`, and Riley's said "You are following
Asa", yet Asa sent `invite riley` every 10 s. Quicksilver 1.20.7 writes a guard's name column
as `<first> guards <ward>` when `<full name> guards <ward>` does not fit its 30 columns
(`docs/kb/quicksilver-1.20.md`, "PARTY shows it"); the parser gives the name `Riley`, and
`GameParty::lists`, `rank_of` and the whole-screen check compared it with `Riley Quillfen`.

## Behaviour

- A row is a member's by its full name, or, on a guard's row whose name is one word, by the
  first name (`ParMember::is`). `lists`, `rank_of` and the screen's own last row use it.

## Done when

- `party_game.rs` `a_guards_row_with_the_first_name_alone_is_that_members`: `Riley guards Asa`
  lists Riley Quillfen with his rank; the character's own short guard row ends a whole screen;
  a plain row `Riley` does not list Riley Quillfen.
