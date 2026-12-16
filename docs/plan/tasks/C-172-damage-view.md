---
id: C-172
title: "The Damage view: the party's damage per round by source, rounds to kill, where the time goes, the fights"
tier: B
size: M
wave: 33
depends: [C-160, C-171]
crate: ui
touches:
  - ui/src/damage/Damage.svelte and its parts (new)
  - ui/src/lib/damage.ts (new), ui/tests/damage.test.ts
  - ui/src/lib/gateway.ts (`fights`), ui/src/shell/TopBar.svelte (the Damage tab)
  - docs/web-ui.md ("Damage")
---

## Goal

A view of how the party fights, in the units that fit a game where most fights last a round:
damage per round and who does it with what, how many rounds a room takes, what the damage was
spent on, and where the hour went.

John (2026-12-16): "dont need end of run recap also would like to see the dps stats views";
then "note that many fights end in a single round."

## Inputs

- `docs/plan/12-combat-numbers.md` "Fights, and units", "What the text never shows".
- `ui-mockups/damage.png`. C-160's `fights` and `FightStats`; C-159's rows; `TimeSpent`.

## Behaviour

- **Who**: the party of the focused character, or one member, from tabs across the top; a
  character in no party is a party of one. **When**: this fight, the last ten minutes, this
  run. **Units**: per round (the default) or per second.
- **The party meter**: a bar per member, split by source kind (swings, single spells, area
  spells, a weapon's or item's spells, weaves, shields), with its damage per round, its share,
  and what it took or healed per round; the party's total above. Counted over rounds in a
  fight only, and it says how much of the run that was.
- **Damage per round over time**, stacked by member in one-minute steps, with a mark where
  the party moved to another area and where someone fled or died.
- **Rounds to clear a room**: the share of fights that took one round, two, three to five,
  six or more.
- **Where the time goes**: resting, walking, waiting, fighting, upkeep, from `TimeSpent` summed
  over the members, with one sentence on what it means for the pace.
- **One-round fights**, grouped by what the room held: times, damage, damage per kill,
  overkill where it is known, who opened and with what, exp each. **Longer fights** as rows:
  when, against what, rounds, damage per round, the top member, damage taken, how it ended.
- Where a figure is an estimate (an area spell's unseen damage, overkill without the
  monster's hit points) it is marked "about" and its tooltip says why; where the game shows
  nothing (lasting damage) the view says so once, at the foot.

## Design notes

- `lib/damage.ts` does the sums from `FightStats`, the rows and `TimeSpent`; the components
  draw. Charts are plain SVG in the theme's tokens; no chart library.
- An empty run shows the frames with "no fights yet", not a blank page.

## Done when

- `ui/tests/damage.test.ts`: the meter's shares from two members' rows; the distribution; the
  grouping of one-round fights; per round and per second agree through the round's length;
  an estimate is marked.
- A screenshot beside `damage.png`; `docs/web-ui.md` has "Damage".

## Tests

As above, `npm run check`.

## Notes for the agent

- A round is the game's five seconds; take its length from where the brain already has it.
- It depends on C-171 only to keep the UI cards one at a time.
