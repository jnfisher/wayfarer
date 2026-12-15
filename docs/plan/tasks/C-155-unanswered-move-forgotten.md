---
id: C-155
title: "A move the game never answered is forgotten, and a blind spell landing is not a room"
tier: B
size: S
wave: 30
depends: [C-082, C-108, C-128]
crate: wayfarer-brain
touches:
  - crates/wayfarer-brain/src/position.rs (`moving`, `event`)
  - crates/wayfarer-brain/src/walker.rs (`outcome`, the `TimedOut` arms)
  - crates/wayfarer-parse/src/typed.rs (`GameEvent::Blind`), if the event has to tell the two lines apart
  - crates/wayfarer-brain/tests/walk.rs, crates/wayfarer-brain/tests/task.rs
  - docs/kb/recovery.md "Light and darkness", docs/kb/changelog.md, docs/brain.md
---

## Goal

A step the game never answered does not move the bot's position later, and "You are blind!"
(a blind spell landing) is read as blindness, not as the dark room a move brought.

John (2026-12-15), after Riley's loop stopped itself overnight: agreed to both.

## Inputs

Riley's log on the live host, 2026-12-15, the Saracen Zealots loop (`SHPHLOOP.mp`), blind in
Plaster Hallway 12:2154 (times UTC):

- 05:33:42 the bot sent `s` (to 12:2155), the third move in a row. Two zealots had just come
  in ("You hear movement to the south." twice).
- 05:33:44 the zealots' round: three swings, then "Saracen zealot casts hold person on you!",
  "Your legs are paralyzed!", a prompt, and a second bare prompt. No room, no "You are
  blind.", no "You can't seem to move anywhere!": the move got no answer.
- 05:33:47 the walker: "Stopped walking: no answer to `s`". The bot fought.
- 05:34:15 "Short saracen zealot casts blind on you!", "You are blind!". The position log
  has a `room` entry here with `"move":"s","how":"dark"`: the belief went to 12:2155. Riley
  was still in 12:2154 (the `look` at 05:34:49 showed "Obvious exits: north, south"; 12:2155
  has a way southwest).
- 05:34:30 to 05:34:38 `sw` three times: twice "You can't seem to move anywhere!", then
  "There is no exit in that direction!", so "lost in the dark" (C-128), and C-156's give-up
  followed.

Why, in the code:

- `Position::moving` keeps a move until its room comes, it is refused, or another move is
  sent (`Position::sent` clears it: "A move that never got its room is forgotten"). A walk
  step that ends `Outcome::TimedOut` leaves it there, so the next room, dark or blind line,
  however late, completes it.
- The pattern `blind` is `You are blind[.!]`, and `Position::event` treats `GameEvent::Blind`
  as a room too dark to see. The game prints "You are blind." where the room would be (a
  move, a `look`) and "You are blind!" when the spell lands; only the first says a move
  went.

On the game's side (read in quicksilver's source, `commands/movement.rs` `cmd_move` and
`commands/pending.rs`): a move is queued and made a tick later, two ticks later after two
moves in a row, so a monster's round can land between the command and the move. Why the
refusal did not show is not settled; the attack-interrupt flush (`combat::interrupt_output`)
is the likely cause.

## Behaviour

- A move whose step ends with no answer is forgotten by the position: a room, a dark room or
  a blind line that comes later moves the belief nowhere on its account.
- "You are blind!" completes no move and shows no room. It still makes the character blind
  for the fight (C-154) and the status.
- "You are blind." in answer to a move or a `look` is unchanged: the move went (C-108).
- After an unanswered move the bot does not know whether it went. In the light, the next room
  seen places it. In the dark or blind, both the room it was in and the room the move led to
  are held as candidates until something tells them apart (see Design notes).

## Design notes

- The smallest change for the first point is a `Position` method the walker calls from both
  `TimedOut` arms of `Walker::outcome`, doing what `sent` does for the move in flight.
- For the last point, check what the belief does today with a refused move among several
  candidates (C-084: "a surprise while unsure is not being lost") before choosing between
  widening the belief and leaving it at the room the move was sent from. Riley's case must
  come out with the belief on 12:2154 after the `sw` is refused with "no exit", not lost.
- For the blind line, either the typed event carries which line it was, or the position
  ignores a `Blind` that follows a "casts blind on you" line. `tests/fixtures/` copies are not
  edited; find where the running patterns come from first.

## Done when

- Riley's sequence above, replayed, leaves the belief on the room the `s` was sent from, and
  the loop walks on from there when the hold ends.
- A blind spell landing with no move in flight, and with one in flight, moves nothing.

## Tests

- `tests/walk.rs`: a move with no answer, then "You are blind!" after the walker's timeout:
  the position log has no `room` entry with that move.
- `tests/task.rs`: Riley's case end to end: blind on a loop, a step unanswered when hold
  person lands, a blind cast mid-fight, then the next leg goes from the right room.
- `tests/task.rs`: the C-108 test still passes ("You are blind." in place of each room moves
  the belief).

## Notes for the agent

- KB: "You are blind." against "You are blind!" [C], and a move left unanswered when a hold
  lands in the same round [C], go in `docs/kb/recovery.md` with a changelog line. Why the
  refusal is not shown is quicksilver's behaviour: a note for John, not the KB.
- Runs before or with C-156; neither needs the other to merge.
