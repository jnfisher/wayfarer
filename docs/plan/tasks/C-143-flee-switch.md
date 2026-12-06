---
id: C-143
title: "A flee switch on the tile, off at every entry into the realm, and a room that only spawns is nothing to run from"
tier: B
size: M
wave: 27
depends: [C-054, C-100, C-142]
crate: wayfarer-brain
touches:
  - crates/wayfarer-proto/src/lib.rs (`Bot::flee_on`, `set_flee`)
  - crates/wayfarer-brain/src/modes.rs (`Bot::set_flee`, `may_flee`, `entered_realm`)
  - crates/wayfarer-brain/src/session.rs (`set_flee`, `no_flee_on_entry`)
  - crates/wayfarer-brain/src/flee.rs (`Flee::wants`)
  - crates/wayfarer-brain/src/fight.rs (`set_defend_only`)
  - crates/wayfarer-brain/tests/flee.rs
  - ui/src/Tile.svelte, ui/src/lib/bot.ts (`fleeTitle`), ui/src/lib/gateway.ts (`setFlee`)
  - docs/brain.md ("Flee", "The bot's states"), docs/protocol.md
---

## Goal

The player decides whether the bot may move the character to get away. A switch on the tile
shows and sets it; a reconnect never hands a hurt character to a flee. Below the line in a room
with nothing in it, the bot rests instead of running through a lair.

John (2026-12-06): "why do I reconnect after they hang and the bot just is fleeing all over the
place? once I reconnect I never want the brain moving the character for me in a "flee" mode.
in fact, maybe we should have a toggle for fleeing in the tile at the top that shows whether or
not fleeing is possible (eg, when in boss mode it's off, it gets toggled on by default when GO
or LOOPing, but I can also turn it off in those modes)."

## Inputs

Penny's logs on the live host, 2026-12-06 12:06 to 12:09 (local):

- 12:06:01 she backstabbed an orc warlord in an Orc Barracks, Commanders Quarters room of ten
  orcs and ogres; one round took her from 245 HP to 23 (9%) and the hang-up guard dropped her.
- 12:06:46, reconnected: `bot.start_on_logon` started the bot. Lexi had won the fight: only
  Lexi was in the room. At 28/245 (11%) Flee took control because the room spawns
  (`spawns_here` in `Flee::wants`), went south, then "Fleeing on: … spawns" east into an orc
  captain, who took her to 7%: hung up again. 12:07:09, the same (north, west, south) until
  John paused her; 12:09:04, started by hand at 26%, the same again.

## Behaviour

- **The switch**: `set_flee {session, on}`; `bot.flee_on` (left out when off). Start, a loop
  (`run_loop`) and a Go to turn it on; a brain restart's put-back turns it on too (it is not
  stored). Entering the realm turns it off after whatever start or put-back came with the entry,
  with the notice "Entered the realm: fleeing is off until you turn it on". The player turns it
  either way: "Fleeing on: below the flee line it runs", "Fleeing off: below the flee line it
  stays, fights what attacks it and rests here"; off ends a flee under way.
- **Off** (or in boss fight mode): no flee under the line, for a stalemate, blind, with the
  party, or before a log-off. A stalemate or a blind blow is said "(fleeing is off)". Under the
  line, Fight opens no fight of its own (`defend_only`): it fights what attacks it, and Recover
  rests where it is.
- **Something to run from** under the line: an attacker, a fight it is in, or a hostile monster
  in the room; not a room that only spawns.
- **The tile**: `[»]` after the skull, lit (light green) while the bot may flee, grey while
  not; disabled and grey in boss fight mode.

## Done when

- `tests/flee.rs`:
  - `back_in_the_realm_the_bot_starts_with_fleeing_off`: started on entry after a hang-up, the
    rat in the room, it neither runs nor attacks; it rests; `flee_on` is off.
  - `with_fleeing_off_under_the_line_it_stays_until_it_is_turned_on`: turned off mid-fight it
    fights back at 22%; turned on, it runs up and on east.
  - `under_the_line_in_an_empty_room_that_spawns_it_rests_there`: the Arena empty at 8%: it
    rests there.
  - The two older hang-up tests, started by hand with the rat in the room, still flee.
- `ui/tests/bot.test.ts`: the switch shows, turns over and is held off in boss fight mode.
- `docs/brain.md` and `docs/protocol.md` say so.

## Notes for the agent

- The switch is the bot's, not a setting: a per-character default would come back on at the
  next start anyway.
