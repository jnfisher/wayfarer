---
id: C-162
title: "Every room has a fixed place on a sheet, worked out once when the world pack is built"
tier: B
size: L
wave: 31
depends: []
crate: wayfarer-world
touches:
  - crates/wayfarer-world/src/sheets.rs (new: `place_rooms`, `Sheet`, `Place`, `Area`)
  - crates/wayfarer-world/src/build.rs (`build`), pack.rs (`WorldPack::places`, `sheets`, `areas`)
  - crates/wayfarer-world/tests/sheets.rs (new)
  - docs/server.md (the pack), docs/kb/navigation.md (only if a fact about exits turns up)
---

## Goal

`import-world` gives every room a sheet, a cell and a level, so a map can be drawn that never
rearranges, zooms as far out as the world goes, and tells the truth: no two rooms in one cell,
and no line drawn where the exit does not lead.

John (2026-12-16): "I'd like a smooth zoom in/out in the map", showing more and more of the
map on the way out; "I would like to smoothly zoom in and out as far as possible"; and, of the
layout, "do some thinking on this one to make it smooth, fast and accurate."

## Inputs

- `docs/plan/11-modern-ui.md` "The map".
- `crates/wayfarer-world/src/layout.rs`: today's layout, 15 steps around the character on every
  move (`layout`, `OFFSETS`, collisions flagged). It stays as it is for today's panel.
- `docs/kb/navigation.md`: exit kinds; which leave the map (MapChange), which act elsewhere
  (RemoteAction).
- The experiment of 2026-12-16 (a throwaway script, not in the repository), on the stock
  export in `tests/fixtures/world` and on John's Quicksilver world, with the same result on
  both: one breadth-first walk from the Town Gates (1, 1), each room placed in the cell its
  exit's direction says, RemoteAction exits skipped, MapChange followed. 26,720 rooms and
  62,068 exits: 97% of exits fit, 1% bent inside a sheet, 1% between sheets; 559 sheets, the
  largest 15,276 rooms, then 3,820, 806, 661; 95% of rooms in sheets of 30 or more; 357 sheets
  of one room. The main sheet spans 329 by 253 cells and 68 levels. By kind, the exits that
  fit: Door 96%, Key 97%, Hidden 89%, Text 86%, Cast 81%, Item 76%, Class 64%.

## Behaviour

- **A place** is (sheet, x, y, level). The eight compass directions move one cell; up and down
  change the level and keep the cell.
- **True.** Within a sheet no two rooms share (x, y, level). An exit **fits** when its two
  rooms are in one sheet, one step apart in its direction. Only fitting exits may be drawn as
  lines; the pack records for every other exit that it does not fit, so the page draws a
  marker at each end.
- **Sheets.** A room that cannot go in the cell its exit says (taken, or it would contradict
  a place it already has) is not forced: the exit is a misfit, and a room no fitting exit
  reaches starts a new sheet. Sheets are numbered by size, largest first.
- **Good.** On the stock fixture: at least 96% of exits fit, the largest sheet holds at least
  15,000 rooms, and no more than 400 sheets hold a single room. The card may do better than
  the experiment (trying a room's other exits before giving up on it, choosing a better
  start); it must not do worse, and the pull request gives its numbers beside these.
- **The same every time.** The same export gives the same places, byte for byte: walk in
  (map, room) order, break ties by direction order.
- **Areas.** A room's area is its name up to the first comma ("Silvermere, Market Square" is
  in Silvermere). The pack keeps, per sheet and level, each area's name, room count and the
  middle of its rooms, for the names shown far out. A sheet's own name is its largest area's.
- **In the pack**: `places` (map, room, sheet, x, y, level), `sheets` (id, name, rooms, the
  bounds, the levels), `areas`, and a flag per exit that does not fit. The pack's version goes
  up; a brain given an older pack says "this world pack has no map places: rebuild it with
  import-world" once and maps as today.
- **Fast.** Placing the stock world adds under two seconds to `import-world`.

## Design notes

- Rust, in `wayfarer-world`, run from `build`. No randomness, no iteration to a fixed point
  that could differ between machines.
- `WorldPack::places()` loads all of it at once; 26,720 rows is small.
- Do not try to make levels pretty (68 of them on the main sheet): a level is a number.
- Leave `layout.rs` and `MapView` alone; C-163 puts places on the wire and C-171 draws them.

## Done when

- `tests/sheets.rs` on `tests/fixtures/world`: no cell holds two rooms; every exit marked as
  fitting joins neighbours in its direction; the three "Good" numbers hold; two runs give the
  same places; a room's area is right for five named rooms. It says in a comment how long it
  takes if over a second.
- Small hand-made worlds: a loop that closes one cell off (the closing exit is a misfit, both
  rooms stay in the sheet), two rooms claiming one cell, an up-down pair, a MapChange into a
  second map, a RemoteAction exit (not followed).
- `docs/server.md` says what the pack now holds and that an old pack needs rebuilding.

## Tests

As above.

## Notes for the agent

- The experiment's script is gone on purpose: the numbers above are the bar, not its code.
- If the Quicksilver world should differ from stock one day, the same rules apply; nothing
  here may read `tests/fixtures/quicksilver-db`.
