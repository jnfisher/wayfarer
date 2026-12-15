---
id: C-154
title: "Blind, the bot attacks what it can name, as in the dark"
tier: B
size: S
wave: 29
depends: [C-108, C-133]
crate: wayfarer-brain
touches:
  - crates/wayfarer-brain/src/fight.rs (`cursed` removed; `wants`, `step`)
  - crates/wayfarer-brain/tests/fight.rs, crates/wayfarer-brain/tests/task.rs
  - docs/kb/recovery.md "Light and darkness", docs/kb/changelog.md, docs/brain.md "Fight here"
---

## Goal

A blinded character fights what it can name instead of looking every few seconds while it is
hit.

John (2026-12-14): "riley's blind but not attacking, I thought we fixed this", and "a blinded
character can attack by name on any version of the game."

## Inputs

Riley's log on the live host, 2026-12-14, 12:2149: she bashed two saracen zealots; the tall
one cast blind on her ("You are blind!"); auto-combat went on and killed it blind; at
`*Combat Off*` she looked ("You are blind.") and from then on only looked, every 3 s, while
the fierce zealot hit her and cast hold person and blind again.

C-133 made the bot attack by name in the dark but kept C-108's wait-and-look for a curse
("You are blind."), on the belief that a blind character can attack nothing. That belief is
wrong: quicksilver's attack command looks the name up with no sight test
(`commands/cast.rs` `find_action_target`), and blindness costs only −10 to-hit and −10
defence (`silvermere-rules/src/combat/fighter.rs`); John confirms it for every version.

## Behaviour

- Blind ("You are blind."), the bot does what C-133 has it do in the dark: it attacks a
  monster it can name (one that is `here` or an attacker); a name that comes back as speech
  twice is a ghost; hit by what it cannot reach, it runs (a follower stays, a boss fight is
  never left); it looks only when it has nothing to go for.
- Nothing else changes: nothing is skipped for blindness, a room shown ends it, a loop or
  Go to walks on blind through a quiet room.

## Design notes

- `Fight::cursed` goes, with every branch on it: the curse and the dark are one state,
  `blind`.

## Done when

- Blinded mid-fight, after the kill it attacks the monster still hitting it by name.

## Tests

- `tests/fight.rs`: `blinded_it_attacks_what_hits_it_by_name` (Riley's case); the two C-094
  tests now attack by name after "You are blind." instead of looking until a room shows.
- `tests/task.rs`: blind with a fight in the room it stays and attacks the monster it heard.
