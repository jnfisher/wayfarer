---
id: C-158
title: "A monster's blow texts come from its melee slots only; a blow on \"you\" is on the character; openings and misses know verbs of several words"
tier: B
size: M
wave: 31
depends: [C-157]
crate: wayfarer-parse
touches:
  - crates/wayfarer-parse/src/registry.rs (the monster attack loop, `opportunist_*`, `you_miss`, `other_hits`)
  - crates/wayfarer-parse/src/typed.rs (the `mon_hits_you` arm for "You cast ", `other_hits`)
  - crates/wayfarer-parse/tests/damage_lines.rs
  - tests/fixtures/damage-lines/ (read only)
---

## Goal

Four misreadings the damage audit found in blow texts are gone: a spell-casting monster's slot
read as a blow, a one-word named monster's hit on the character read as two others fighting,
a Thief's opening with a verb of several words, and a thrown weapon's hit read as a miss.

## Inputs

- `docs/plan/12-combat-numbers.md`, causes 3, 4 and 5.
- `docs/kb/spells.md` "Damage lines a client must attribute" (the last three bullets).
- `tests/fixtures/damage-lines/`: `monster-blows.jsonl.gz`, and in `lines.jsonl.gz` the kinds
  `own_opening`, `room_opening`, `own_miss`, `own_hit`, `mon_hits_you`, `own_spell`.

## Behaviour

- **Melee slots only.** A monster's attack slot registers hit, miss and deflect texts only
  when its kind is 1. Today any kind but 0 does, so messages 17, 18, 20 and 8502 are blow
  texts above the spells': a bard's damage songs read as `mon_deflect_you` and vampiric touch
  loses its amount. With the slots gone, those lines read as C-157 reads them.
- The arm in `typed.rs` that turns `mon_hits_you` on a "You cast " line back into a cast was
  there for message 17 and 18. It goes if nothing reaches it; if a capture in
  `tests/fixtures/` still needs it, it stays and the pull request says which.
- **A blow on "you" is on the character.** "Thrag smashes you for 17 damage!" is `AttackedBy`
  Thrag with the amount, not `other_hits`, for every monster whose name is one capitalised
  word (seventeen in the fixture) and "barmaid". A player hitting another player ("Thornwyn
  smashes Aldric for 17 damage!") stays `other_hits`.
- **Openings.** `opportunist_you`, `opportunist_room` and `opportunist_victim` take their verb
  from the hit verbs the registry already gathers from the items (as `you_hit` does), so "You
  find an opening and slice and dice giant rat for 23 damage!" has the target "giant rat".
- **A hit is not a miss.** "You hurl your chakram at giant rat, striking them for 9 damage!"
  is `YouHit`; every hit text of every weapon in the fixture is, in all four forms.

## Design notes

- The verb alternations exist (`alternation`, `verbs.hit`, `verbs.hit3`); the opening patterns
  use the same ones, longest first.
- For the named monsters, prefer fixing the order (the monster's own hit text, which knows its
  name, above `other_hits`) to a list of names.

## Done when

- `tests/damage_lines.rs`: all 1,553 lines of `monster-blows.jsonl.gz` are `AttackedBy` with
  the monster and the amount; all `own_opening` lines have the fixture's target; `own_hit`,
  `own_crit`, `own_backstab` and `own_crit_backstab` are all `YouHit`; the known losses C-157
  listed for the bard songs and vampiric touch are gone from the list.
- No line of the existing golden and capture tests changes its reading except as the pull
  request lists.

## Tests

As above, with unit tests for message 18 on a spell slot, "Thrag smashes you", an opening with
"slice and dice", and the chakram.

## Notes for the agent

- A spell-casting monster's real cast texts are its spell's message, which C-157 reads by
  place. If a monster's spell line stops being read at all after the slots go, that is a gap
  in C-157's roles: fix it there, in this pull request, and say so.
