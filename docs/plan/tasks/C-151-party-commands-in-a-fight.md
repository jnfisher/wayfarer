---
id: C-151
title: "A fight holds up no party command: guard, its stop and a rank change go during one"
tier: B
size: S
wave: 27
depends: [C-068, C-149]
crate: wayfarer-brain
touches:
  - crates/wayfarer-brain/src/party.rs (`plan_guards`, the ranks, the guard's stop, `MemberInfo::at_rest`)
---

## Goal

A guard whose bot goes from each fight straight into the next walk still gets its `guard`
sent, and so does every other line the coordinator held until a fight was over.

John (2026-12-10): "Riley is not gaurding asa curently despite the party setting, why?" Then:
"ideally we're ALWAYS fighting, shit needs to happen during fights. I just manually sent a
guard command during a fight and it DOESNT INTERFERE WITH COMBAT".

## Inputs

Riley's and Asa's logs and the brain's log on the live host, 2026-12-10 (local time), Riley
leading Asa round the Salamander Tubes loop (58 stops) with the pair Riley guards Asa:

- 10:28:46 the v0.1.71 update logs both off, which ends the guard in the game; 10:28:50 both
  are back and the party forms again. From then on every PARTY screen shows Riley's row
  without a ward, and the brain's party status says she guards no one: what it believes is
  right.
- The coordinator wants `guard Asa` at every tick and never sends it: by 10:44 no `guard` has
  gone, Riley has intercepted nothing and Asa has taken 21 blows.
- Why: the coordinator planned a `guard` only for a guard that is not fighting (C-068, kept by
  C-149: "a fight still comes first"), and a session takes a coordinator line only at a prompt
  with nothing in flight and no walk under way. Riley is never both: from the `look` after a
  kill to her next step is 35 ms (median of 28 fights; 66 ms at most), against a coordinator
  tick a second. Of the 15 `par` she did take in those ten minutes, 12 went while she was in
  combat.
- The night before (the v0.1.70 update, back at 22:25:16) her `guard Asa` went at 22:32:51,
  seven and a half minutes later, at the loop's stash stop.

The game: quicksilver-dev (1.20.7) `commands/misc.rs` `cmd_guard` and `party.rs` `start_guard`
and `stop_guard` look at no fight and add no delay; `commands/dispatch.rs` ends a rest or a
meditation before a rank command and `party.rs` `change_user_rank` does nothing to a fight
either. C-068's own note had left it open ("in combat too? the handoff doesn't forbid it;
start out of combat").

## Behaviour

- The coordinator sends `guard <ward>` whether or not the guard is fighting: both joined, in
  one room, the guard's bot running, not guarding the ward already, at most every 10 s, as
  before.
- A guard's stop (`guard` alone, for a pair taken away) and a rank change (`frontrank`,
  `midrank`, `backrank`) wait for a rest or a meditation to end, as before, and no longer for
  a fight (`MemberInfo::at_rest`).
- A follower left behind still stays put while it rests or fights: walking off would be a
  flee.
- The line still goes only when the session is at a prompt with nothing in flight and no walk
  under way; in a fight that is the moment after the bot's attack.

## Done when

- `tests/party.rs` `on_1_20_a_leader_in_a_fight_guards_its_follower`: the pair is set while
  both fight a monster that does not die; the leader sends `guard Lauren` (none in 30 s
  without the change).
- `party.rs`:
  - `no_guard_apart_or_unjoined_but_one_while_fighting_or_resting`: a fighting guard gets its
    line.
  - `a_pair_taken_away_stops_its_guard_during_a_fight`: the plain `guard` goes.
  - `a_rank_change_goes_during_a_fight`: `backrank` goes; `a_refused_rank_stops_until_a_resync_and_a_rest_is_not_broken`
    still holds it for a rest.

## KB notes

`docs/kb/quicksilver-1.20.md` "GUARD": `guard` leaves a fight as it is. `docs/kb/grouping.md`:
a rank change does nothing to a fight.
