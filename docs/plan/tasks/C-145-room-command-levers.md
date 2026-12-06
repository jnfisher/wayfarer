---
id: C-145
title: "A room command that opens an exit is a lever there, typed again when it rolls"
tier: B
size: S
wave: 27
depends: [C-052, C-077, C-118]
crate: wayfarer-world
touches:
  - crates/wayfarer-world/src/nav.rs (`room_openers`, `Edge::unblock_retry`)
  - crates/wayfarer-world/src/route.rs (`Step::unblock_retry`)
  - crates/wayfarer-brain/src/walker.rs (`UNBLOCK_TRIES`)
  - crates/wayfarer-world/tests/nav.rs, crates/wayfarer-brain/tests/walk.rs
  - docs/brain.md, docs/kb/navigation.md
---

## Goal

A Go to into the Crumbling Ruin goes in: the walker clears the rubble and walks north.

John (2026-12-06): "asa's in a spot that needs to use the titanium fork north I think but the
brain doesnt need it, am I right?" Then: "yeah fix it like that".

## Inputs

Asa on the live host, 2026-12-06 13:33: "Not walking to Crumbling Ruin: no way there from Dirt
Path". The entrance (9:1012) is blocked north (a Hidden exit, `exitpar1` 16, one block, never
found by a search); no Remote Action exit opens it. The room's command text (1422) does:
`clear rubble:testskill strength 0 1423:remoteaction 1012 1840 0 0` and eight other patterns.
`room_commands` (C-052) took only lines that teleport; monster answers' `remoteaction`s were
already levers (C-118/C-120's `ask_levers`).

## Behaviour

- A room command line whose clauses beside `remoteaction` are only `message`, `text`,
  `testskill` and `nomonsters` is a Remote Action edge from its room, its pattern the phrase
  (the first the game does not read as a command). Lines that need or take an item, check a
  quest ability or act after a delay are left out. Eight rooms in the stock data
  (`kb/navigation.md` "Text blocks").
- A blocked Hidden exit opened by such a phrase that tests a skill is typed again when the look
  shows it shut, up to `UNBLOCK_TRIES` (5) rounds; other phrases are typed once, as before.

## Done when

- `tests/nav.rs` `a_room_command_that_opens_a_blocked_exit_is_its_lever`: 9:1012 north unblocks
  at `clear rubble`, retried; the route from 9:1011 to 9:1013 goes `n`, `n`.
- `tests/walk.rs` `a_room_command_that_rolls_to_open_a_hidden_exit_is_typed_again`: failed once,
  typed again, walked north.
- The counts in `graph_loads_every_room_and_exit` (+8 edges) and
  `a_locked_door_a_lever_opens_carries_the_lever` (+6 own-room door levers) say why.
