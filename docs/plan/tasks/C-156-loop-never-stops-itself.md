---
id: C-156
title: "A loop does not stop itself: unsure of its room it walks to find out, and with no stop in reach it waits"
tier: B
size: M
wave: 30
depends: [C-037, C-084, C-091, C-128]
crate: wayfarer-brain
touches:
  - crates/wayfarer-brain/src/task.rs (`unreachable`, `next_leg`, `gave_up`, `give_ups`)
  - crates/wayfarer-brain/src/modes.rs (where `take_gave_up` stops the bot)
  - crates/wayfarer-settings/src/lib.rs (`bot.give_ups`: label and help)
  - crates/wayfarer-brain/tests/task.rs
  - docs/brain.md (the loop's give-ups; the settings table)
---

## Goal

A bot on a loop never ends its own run because it cannot get to a stop. When it is not sure
which room it is in, it moves and finds out; when it is sure and no stop can be reached, it
stays on, says so, and tries again.

John (2026-12-15): "I don't really ever want a bot in a loop to 'give up', I'd prefer it
continue to try to move and figure out where it is."

## Inputs

Riley's log on the live host, 2026-12-15 (the sequence is in C-155). Lost in the dark for
eleven seconds, she could see again and looked: "Plaster Hallway", exits north and south,
which nine rooms fit, the room she was in (12:2154, a stop of the loop) among them. Five
seconds later:

```
Skipping 28 stops it cannot reach this round: the door east of Plaster Hallway, Iron Door needs the stone hand and cannot be bashed open
Loop Saracen Zealots loop: no stop can be reached
Stopped: loop Saracen Zealots loop: none of its stops can be reached from here
```

She stood in the hallway with the bot off for more than eight hours while zealots swung at
her.

Why, in the code:

- `Loop::unreachable` measures from `v.room`, which is `Position::best()`: the
  lowest-numbered candidate, here 12:2129, on the far side of the Iron Door. The walker does
  better with the same belief: `walker::origin` votes the first step among the candidates
  (C-084), so a walk narrows them.
- `Loop::next_leg` sets `gave_up` when every ticked stop is unreachable (C-037), and the leg
  code sets it after `bot.give_ups` stops are passed by in a row (C-091). Either stops the
  bot.

A stopped bot does not fight, rest or bless, so stopping is the worst thing a loop can do to
a character standing among monsters.

## Behaviour

- **Unsure of its room** (several candidates): a stop counts as unreachable only when no
  candidate has a route to it. The leg goes by the walker's vote, and the rooms it sees
  narrow the belief. The loop says nothing about stops it "cannot reach" from a guess.
- **Sure of its room and no ticked stop in reach** (a door that needs a key it does not
  carry): the bot stays on. It says why once, as a warning (`Loop <name>: no stop can be
  reached from here: <why>; waiting`), fights what attacks, rests and blesses as it does
  waiting at a stop, and checks again every minute, and at once when its room, a door's state
  or what it carries changes.
- **Stops passed by in a row** (`bot.give_ups`): the bot does not stop. At that count it
  treats its position as suspect, places itself afresh with a `look` (C-085), says so once as
  a warning, and goes on round. The count starts again.
- What still ends a loop: the player, the hang-up under the HP line, logging off, and the
  party leader's stop when a member does not catch up or is lost (C-041, C-128, which leave the bot fighting). None of
  those changes.
- Lost in the dark with no room shown (C-128) is unchanged: there is nothing to walk by until
  the game shows a room.

## Design notes

- `gave_up` and `take_gave_up` go, with the "Stopped: loop ..." texts. `give_ups` stays as
  the count that asks for the fresh `look`.
- `unreachable` takes the candidates, not one room: reach is the union of `distances` from
  each (cap the candidates as `walker::VOTERS` does). `why_unreachable` is only asked when the
  position is certain.
- `bot.give_ups` keeps its key and range. New label: "Stops passed by before the bot checks
  where it is"; help to match.
- The wait with no stop in reach is a `Step::wait` with a `wake`, like the wait for a
  respawn, so the clock brings the bot back without a tick loop.

## Done when

- Riley's case: after the `look` that nine rooms fit, the bot walks, the next room narrows
  the belief, and the loop goes on. No "Stopped:" notice.
- Started on the wrong side of a keyed door, the bot is still on after 30 minutes, has said
  the warning once, and fights a monster that walks in.
- Three stops passed by in a row bring one `look`, one warning, and the next leg.

## Tests

- `tests/task.rs`: `the_bot_stops_at_once_when_no_stop_can_be_reached` and the "could not
  get to a stop 3 times in a row" test are rewritten to the behaviour above (state stays on,
  the task is kept).
- `tests/task.rs`: look-alike rooms, one candidate with no route to any stop and one on the
  loop: a leg is walked and the belief narrows.
- `tests/task.rs`: waiting with no stop in reach, a monster attacks: it is fought.

## Notes for the agent

- No KB change: nothing here is a fact about the game.
- Open, for John: a party leader's loop still stops when a member does not catch up or is lost (C-041, C-128).
  This card leaves that alone.
- C-155 removes the mis-step that began Riley's case; this card is what keeps any other
  wrong belief from ending a run.
