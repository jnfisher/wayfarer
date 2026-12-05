---
id: C-142
title: "An area cast refused for evil warnings skips no monster, and a flee not sure of its room goes by a way out every room it may be has"
tier: B
size: S
wave: 27
depends: [C-105, C-141]
crate: wayfarer-brain
touches:
  - crates/wayfarer-brain/src/fight.rs (`area_refused`)
  - crates/wayfarer-brain/src/flee.rs (`UNSURE_ROOMS`)
  - crates/wayfarer-brain/src/policy.rs (`shared_flee_dirs`)
  - crates/wayfarer-brain/src/modes.rs (`View::rooms`)
  - crates/wayfarer-brain/tests/spells.rs
  - crates/wayfarer-brain/tests/flee.rs
  - docs/brain.md (Flee "Cornered", "Area spells")
---

## Goal

A party member is helped against the monster it fights, and a party flee is not stuck in a
room the position is unsure of when every room it may be leads out the same way.

John (2026-12-05): "she's not assisting penny in a fight right now".

## Inputs

Lexi's logs on the live host (2026-12-05, 18:27:46 to 18:28:46), just after the v0.1.62
restart reconnected her:

- Her first earthquake came back "To do this action, you must turn off your evil warnings."
  (quicksilver refuses an area spell that would hit a good monster with the warnings on). The
  executor takes that as a target refusal (`ATTACK_REFUSALS`), and Fight skipped its target
  for the room: the fierce ogre gladiator, listed first. Lexi fought every orc and never the
  ogre; once the orcs were dead she stood mending Penny while Penny fought it alone.
- The re-sync left her position between two Orc Barracks rooms alike (15/145 and 15/2225,
  exits south and east). Penny fell to 23%, then 33%, then 34%; each party flee was
  "cornered: not sure which room this is; fighting only what attacks; breaking off".

## Behaviour

- A target refusal of an area cast (the action is the area spell's) turns area spells off
  in that room (`area_refused`, cleared on leaving it) and skips no monster; Fight goes on one
  monster at a time from the first.
- A flee not sure which of up to `UNSURE_ROOMS` (8) rooms it is in goes by a way out that is a
  flee exit of every one of them (`policy::shared_flee_dirs`), ranked as from the believed
  room; with none shared it is cornered as before.

## Done when

- `tests/spells.rs` `an_area_cast_refused_for_evil_warnings_skips_no_monster`: after the
  refused fireball the first rat is fought with magic missile, not the second.
- `tests/flee.rs` `an_unsure_flee_goes_by_a_way_out_every_room_has`: the shared directions of
  two rooms of the test pack, and none for two that share none.
- `docs/brain.md` says so.
