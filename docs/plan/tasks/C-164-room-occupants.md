---
id: C-164
title: "What is in the room with the character, on the wire"
tier: C
size: S
wave: 31
depends: [C-163]
crate: wayfarer-brain
touches:
  - crates/wayfarer-proto/src/lib.rs (`CharacterState::here`, `RoomHere`)
  - crates/wayfarer-brain/src/session.rs, fight.rs (the presence it already keeps)
  - crates/wayfarer-brain/tests/room_here.rs (new)
  - docs/protocol.md
---

## Goal

The character's state says who and what is in its room, so the Command view and the Reader can
show it without reading the terminal.

John (2026-12-16): "If it's simple to track "what's in the room with us", I'm ok to add it."
It is simple: the brain keeps it already, to fight.

## Inputs

- `docs/plan/11-modern-ui.md` "Command", "Focus"; `ui-mockups/command.png` (the chips under
  the room's title).
- The brain's presence: `AlsoHere` (with name colours, C-129), `MonsterArrives`,
  `MonsterLeaves`, deaths, `RoomItems`.

## Behaviour

- `CharacterState::here`: the monsters in the room (name, how many of that name, hostile or
  not as the brain judges it, whether it is a boss, whether it is the one being fought), the
  players (names; ours marked), and the items and coins on the floor as last seen.
- It changes with the room, an arrival, a leaving, a death and a look, and is sent with the
  state as other fields are. In the dark, or with the position unknown, it is left out, not
  sent empty.
- No health for a monster: the game does not say it. (The mock-up's chips have a bar; the
  page leaves it out.)

## Design notes

- No new tracking: wire up what `fight.rs` and the session hold. If something on the list is
  not held today, leave it out and say so in the pull request.

## Done when

- `tests/room_here.rs`: a look at a room of two orcs and a player gives them; an orc dies and
  one is left; the character walks on and the list is the next room's; a dark room has none.
- `docs/protocol.md` has the field.

## Tests

As above.

## Notes for the agent

- It follows C-163 only because both change `wayfarer-proto`.
