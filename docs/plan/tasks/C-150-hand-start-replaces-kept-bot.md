---
id: C-150
title: "What the player starts by hand replaces a bot kept for the next entry"
tier: B
size: S
wave: 27
depends: [C-107, C-148]
crate: wayfarer-brain
touches:
  - crates/wayfarer-brain/src/session.rs (`Session::go`, `run_loop`, `bot_control`)
---

## Goal

After a log-off, the bot that goes back on is the one that was on at the log-off: a bot kept
for the next entry (C-107) and never put back is forgotten when the player starts the bot, a
loop or a Go to by hand.

John (2026-12-10): "the characters Rocco and Sasha's wayfarer script is running an area that
should yield a combined 400k+ exp but over the past 10 hours they've gotten 237k?"

## Inputs

The live host's `notes.log` and `brain.log` for Rocco, 2026-12-09 21:42 to 22:26 (local), two
updates forty minutes apart:

- 21:42:29 `run_loop DNESLOOP.mp`: "Running loop Red Dragon Hatchlings" (15 stops).
- 21:45:59 the v0.1.69 update: "Stopped: the gateway is logging off". The bot is kept for the
  next entry with that loop. The v0.1.69 brain attached with the session already in the realm,
  saw no entry and put nothing back (the fault C-148 then fixed), so the kept bot stayed kept.
- 21:47:20 Start by hand; 21:48:51 `run_loop DNESLOO2.mp`: "Running loop Red Dragon Hatchlings
  (party loop)" (40 stops).
- 22:25:12 the v0.1.70 update: "Stopped: the gateway is logging off". `keep_for_entry` keeps
  the bot only when nothing is kept yet, so the 15-stop loop stayed kept, and the store got it.
- 22:25:16 the v0.1.70 brain (C-148): "Resumed: running loop Red Dragon Hatchlings at stop
  7/15 (back in the realm)".

He ran the 15-stop loop for 10.7 hours at 238k exp an hour; the party loop had given 415k (its
other 25 stops have the young and adolescent dragons).

`crates/wayfarer-brain/src/session.rs`: `keep_for_entry` (kept only when nothing is), and the
places a kept bot is dropped: an entry into the realm, `resume` (C-148), ■. Since C-148 a kept
bot still outlives its moment when the new brain finds the session in the realm and cannot
put it back: `bot.start_on_logon` off, an errand in progress, or the bot already on.

## Behaviour

- Start, `run_loop`, `walk_loop` and `walk_to` (whatever turns the bot on at the player's
  word) forget a bot kept for the next entry. The next log-off, or the session leaving the
  realm, keeps the bot as it is then, and that is the one put back.
- Nothing else changes: a bot kept and put back at an entry or by `resume` is put back as
  before, ■ forgets it as before, and a bot stopped by a death or a hang-up stays stopped (with
  a stale kept bot it would have come back on at the next entry).

## Done when

- `tests/store.rs`, each with a bot kept for the next entry that the brain does not put back,
  then an update's log-off; each kept the old loop without the change:
  - `a_loop_run_by_hand_replaces_the_bot_kept_for_the_next_entry`: the store keeps the loop
    run by hand, with its stops.
  - `a_bot_started_by_hand_replaces_the_bot_kept_for_the_next_entry`: the store keeps no
    loop, and the next brain says "Resumed: fighting in Newhaven, Arena (back in the realm)".
  - `a_go_to_by_hand_replaces_the_bot_kept_for_the_next_entry`: the store keeps no loop.
