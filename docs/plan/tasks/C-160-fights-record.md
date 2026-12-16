---
id: C-160
title: "A record of each fight: its rounds, what was fought, the damage by source, the overkill"
tier: B
size: M
wave: 31
depends: [C-159]
crate: wayfarer-brain
touches:
  - crates/wayfarer-brain/src/combat_stats.rs (`FightLog`), session.rs
  - crates/wayfarer-store/src/lib.rs (`fights`, a migration)
  - crates/wayfarer-proto/src/lib.rs (`FightRow`, `FightStats`, `fights`)
  - crates/wayfarer-brain/tests/combat_stats.rs
  - docs/brain.md, docs/protocol.md
---

## Goal

The brain keeps a row for every fight a character was in, and can answer what the Damage view
asks: how many rounds fights take, the damage per round by source, what each kind of fight
cost, and the damage wasted on the dead.

## Inputs

- `docs/plan/12-combat-numbers.md` "Fights, and units". John, 2026-12-16: "note that many
  fights end in a single round."
- `ui-mockups/damage.png`: "One-round fights", "Longer fights", "Rounds to clear a room".
- `combat_stats.rs` (`round`, `close_round_if_due`, `kill`, `flee`), `time_stats.rs`.

## Behaviour

- **A fight** starts when the character's fight does (`*Combat Engaged*`, or a blow taken) and
  ends when the room has nothing left to fight, the character flees, dies or leaves. Its row:
  the run, when it started, the room, what was in it (names with counts, "3 magma worm"), the
  rounds it took, the character's damage by source (the kinds of C-159, a spell by name), the
  damage taken, the kills, exp gained, how it ended (cleared, fled, died, left), who opened
  it and with what.
- **Overkill**: at each kill, the damage of the killing line beyond the hit points the monster
  had left, where the pack gives its hit points and the character's lines account for all of
  it; else nothing is recorded (not zero). In a party the monster's hit points are shared by
  everyone's damage: the row keeps the character's own part only, and overkill is recorded on
  the killer's row from the party's summed damage when every member is one of ours.
- **Asked for**: `fights { session | party, window }` answers `FightStats`: the distribution of
  rounds (1, 2, 3 to 5, 6 and more), the one-round fights grouped by what the room held
  (times, damage, damage per kill, overkill, who opened, exp each), and the longer fights as
  rows, newest first, capped at 200. The window is a start time, so the page can ask for
  the fight under way, the last ten minutes, the last hour, the last day or the run.
- **Kept** with the run in the store, and deleted with the run's other rows. A fight under way
  when the brain stops is not kept.

## Design notes

- One table, `fights`, a row per fight and character, the damage by source as a small JSON
  column. A character that fights 400 times an hour writes 400 short rows; write them at the
  fight's end, not per round.
- The party's view is the members' rows joined on room and start time (within a round).
- Nothing here changes how a fight is fought.

## Done when

- `tests/combat_stats.rs`: a one-round fight of three worms killed by one area cast and a
  swing gives one row (1 round, "3 magma worm", the two sources, cleared); a ten-round fight
  that ends in a flee gives "fled"; the distribution and the grouping come out as the mock-up
  shows them; overkill is recorded for a monster whose hit points the pack has and left out
  for one it has not.
- A store from before this card opens and migrates; `Store::in_memory` tests cover the table.
- `docs/brain.md` and `docs/protocol.md` describe the record and the request.

## Tests

As above.

## Notes for the agent

- Where the time goes is already kept (`TimeSpent`); the view reads it as it is.
- Hit points in the pack are a monster's maximum; a monster that regenerated or was hurt
  before the fight makes overkill wrong by that much. Say so in `docs/brain.md`.
