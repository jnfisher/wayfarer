---
id: C-163
title: "The map on the wire: a sheet sent once, the character's position and marks as they change, what a special exit needs, a lair's bosses"
tier: B
size: M
wave: 31
depends: [C-162, C-160]
crate: wayfarer-brain
touches:
  - crates/wayfarer-proto/src/lib.rs (`map_sheet`, `MapSheet`, `MapMarks`, `map_room`, `map_exit`)
  - crates/wayfarer-brain/src/position.rs (where `MapView` is built), boss.rs, brain.rs
  - crates/wayfarer-world/src/nav.rs (`Edge`, read only)
  - crates/wayfarer-brain/tests/map_wire.rs (new)
  - docs/protocol.md, docs/brain.md
---

## Goal

A page can draw the whole of a sheet and keep it: the brain sends a sheet's rooms and exits
once, then only where the character is and what is marked. A room and an exit can each be
asked about, and the answer says what a special exit needs and what the bot would do there.

John (2026-12-16), of the exits the brain gets through with keys, commands and searches: "it
seems like we could also show these in the map in room data or perhaps on mouseover or on
clicking the actual exit edges themselves."
And (2026-12-14): "a relevant boss should show on mouseover".

## Inputs

- `docs/plan/11-modern-ui.md` "The map"; `ui-mockups/zoom.png`, `cartographer-night.png`.
- C-162's places. `position.rs` and `docs/protocol.md` for today's `MapView`, `MapRoom`
  (`visited`, `candidate`, `kind`), `MapExit` (`dir`, `kind`, `one_way`), `BossLair`.
- `nav.rs` `Edge`: `command`, `phrases`, `unblock`, `needs`, `delay_secs`, the door and gate
  fields; `docs/kb/navigation.md` for what each exit kind asks of a character.

## Behaviour

- **`map_sheet {session, sheet}`** answers `MapSheet`: the sheet's name, bounds and levels;
  its rooms (map, room, x, y, level, kind, whether it spawns, whether it is a lair); its
  fitting exits (from, to, direction, kind, one way) and its misfits (the room, the direction,
  where it leads: sheet and room); its areas. No room names. It depends on the world pack and
  the character's rules only, so the page may keep it for as long as the brain's pack is the
  same (`hello` already names the pack).
- **Marks**, sent with the character's state when they change, and small: the sheet and room
  the brain believes the character is in and whether it is sure (and the candidates while it
  is not); the route under way; the loop's stops; rooms visited this run, as what was added.
- **`map_room {session, map, room}`** answers what the room's card shows: name, kind, what
  spawns there (names), the shop or trainer and what it offers, the bosses of a lair (as
  `BossLair` has them) with when each was last killed, how many rooms away it is for this
  character or that there is no route and why (as the go box's `?` says today), its exits.
- **`map_exit {session, map, room, dir}`** answers what a marked exit's card shows: its kind in
  words (a door, a locked door or gate, a hidden exit, a phrase, a room command, a lever
  elsewhere, a toll, a level, class or item gate, a trap), what it needs by name ("the obsidian
  key"), whether this character meets it (carried, on the key ring, the level, the class), and
  what the bot does there in one line ("Unlocks with the obsidian key, then opens it"; "Says
  `rise`"; "Searches north up to five times"; "Cannot pass: level 30 needed").
- Every exit in `MapSheet` that is not a plain open exit carries a small `mark` (door, locked,
  hidden, phrase, barred) so the page can draw it without asking; "barred" is for this
  character and comes with the marks, not the sheet.
- Today's `MapView` and its requests are unchanged.

## Design notes

- The largest sheet is 15,276 rooms: send rooms and exits as compact arrays, not an object per
  room with field names, and keep it under 1.5 MB before compression.
- The exit's words come from the same code that walks it (`Edge`, the walker's steps), so the
  card cannot say one thing and the bot do another. Where the bot has no way through, say so.
- "Go through" on the page is a Go to the room beyond; no new command.

## Done when

- `tests/map_wire.rs`: the stock world's main sheet arrives whole, in size, with no names; a
  move sends marks and no sheet; `map_room` for a lair names its bosses; `map_exit` for a key
  door says the key and whether a character with and without it can pass, for a hidden exit
  says it is searched for, for a level gate says the level; an old pack answers `map_sheet`
  with "no places" and nothing breaks.
- `docs/protocol.md` has the messages; `docs/brain.md` says where the words come from.

## Tests

As above.

## Notes for the agent

- It depends on C-160 only because both change `wayfarer-proto`; nothing of C-160 is used.
