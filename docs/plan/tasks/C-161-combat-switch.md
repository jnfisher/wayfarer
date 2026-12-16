---
id: C-161
title: "A Combat switch: off, the bot attacks nothing and does not fight back, on a loop, a Go to or standing"
tier: B
size: M
wave: 31
depends: []
crate: wayfarer-brain
touches:
  - crates/wayfarer-proto/src/lib.rs (`Bot::combat_off`, `set_combat`)
  - crates/wayfarer-brain/src/modes.rs (`Bot::set_combat`, `journey_fight`, `passive`)
  - crates/wayfarer-brain/src/fight.rs (`set_passive`), session.rs, brain.rs
  - crates/wayfarer-store/src/lib.rs (`BotRecord`)
  - crates/wayfarer-brain/tests/combat_switch.rs (new)
  - ui/src/Tile.svelte, ui/src/lib/bot.ts, ui/src/lib/gateway.ts (`setCombat`)
  - docs/brain.md ("The bot's states"), docs/protocol.md, docs/web-ui.md
---

## Goal

The player can turn the bot's fighting off and on for a character in any state. Off is what
today only a Go to can do ("fight on the way" unticked), made the character's own switch, and
stricter: off, the bot does not defend itself either.

John (2026-12-16): "we may want a separate button for whether the bot is set to attack while
on. Right now the "go" in map has a checkbox for "fight on the way" but Megamud has a combat
toggle that may be more flexible and worth putting at the top of the tile." Asked whether a
character with Combat off should hit back when attacked: "no it should not defend itself, off
is off".

## Inputs

- `docs/plan/11-modern-ui.md` "The pane's controls".
- `journey.rs` (a passive Go to), `modes.rs` `journey_fight`, `fight.rs` `set_passive` and
  `set_defend_only`; C-143 for how the flee switch was added.

## Behaviour

- **The switch**: `set_combat {session, on}`; `bot.combat_off` on the wire (left out when on).
  It is the character's: kept with the bot's record, so it comes back as it was after a brain
  restart, an update and an entry into the realm. Start, a loop and a Go to do not change it.
- **Off**: the bot sends no attack, cast or backstab at anything, opens no fight, and does
  not answer a monster that attacks it. It still does everything else its state asks: walks
  its loop or Go to through rooms with monsters in them, rests, heals, blesses, picks up,
  follows, and flees or hangs up at its lines when those are on. An attack spell or a blow the
  player types is the player's and goes through.
- **Turned off in a fight**: the bot stops attacking (`break`, as a passive Go to does on
  meeting a fight) and goes on with what it was doing. **Turned on**: it fights by its
  settings from the next look at the room.
- **Said**: "Combat off: it attacks nothing and does not fight back" and "Combat on"; while
  off, the narration of a loop, a Go to and Stay ends ", fighting nothing". In boss fight mode
  with Combat off it stands and attacks nothing, and says so.
- **A party**: the switch is each character's. A follower with it off follows and does not
  join the fight; a leader with it off does not hold the party for a room's monsters.
- **The Go to's tick** stays for today's page: a Go to asked for without fighting holds Combat
  off until it arrives or is dropped, shows `combat_off` for that long, and the switch turned
  on during it is `journey_fight` on. Arrived, the character's own setting is back.
- **Today's tile** gets the switch beside the flee switch (`[⚔]`, lit when on), so it can be
  used before the new header (C-168) exists.

## Design notes

- One flag in `Bot` beside `flee_on`, read where `passive()` is read today; a passive journey
  becomes "combat held off by the journey". `defend_only` (fleeing off under the line) is a
  different thing and stays: with Combat on it still fights what attacks it.
- Not a setting: it is the bot's state, like the flee switch, but unlike it this one is stored.

## Done when

- `tests/combat_switch.rs`:
  - standing with Combat off, a rat arrives and bites: no attack is sent for five rounds; at
    the flee line with fleeing on, it flees; with fleeing off it rests where it is;
  - a loop with Combat off walks through its stops' monsters without a fight and without
    waiting for them;
  - turned off mid-fight: `break` once, then nothing; turned on: the next round it attacks;
  - a typed `a rat` with Combat off is sent;
  - a brain restart puts the switch back off; a Go to without fighting, arrived, leaves a
    character whose switch was on with it on;
  - a follower with Combat off stays out of the leader's fight.
- `ui/tests/bot.test.ts`: the switch shows, turns over, and shows off during a Go to that
  fights nothing.
- The three docs say so.

## Tests

As above.

## Notes for the agent

- "Off is off" is John's answer to exactly the question of defending; do not add a setting for
  it.
- Whether Start or a loop should turn Combat back on, as they do the flee switch, was not
  asked. This card keeps it as the player left it (MegaMud's toggle does) and says ", fighting
  nothing" wherever the bot is on with it off, so it cannot be missed. If John wants it reset,
  it is one line in `Bot::start`.
