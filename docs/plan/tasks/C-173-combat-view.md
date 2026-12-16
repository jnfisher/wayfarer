---
id: C-173
title: "The Combat view: one character's attacks by source and element, what it took, each monster; the stats panel and combat zoom's numbers, all of them"
tier: B
size: M
wave: 33
depends: [C-159, C-172]
crate: ui
touches:
  - ui/src/combat/Combat.svelte and its parts (new)
  - ui/src/lib/combat.ts (new), ui/src/lib/stats.ts, lib/combat-zoom.ts (reused), ui/tests/combat.test.ts
  - ui/src/shell/TopBar.svelte (the Combat tab; `Alt+S`)
  - docs/web-ui.md ("Combat")
---

## Goal

One character's fighting, laid out so that spell damage is as clear as a sword's: a row per
source with its casts and lines, its elements, its mana, and beside it what the character took
and how each monster went. Every number today's stats tab and combat zoom show is in the new
page after this card.

John (2026-12-14): "a re-think on the combat stats, in particular it doesn't track spell
damage very clearly right now", nor area damage, nor spells with "multiple various damage types
in one cast (like elemental fury for druid)".

## Inputs

- `docs/plan/12-combat-numbers.md` "The model", "What the views show".
- `ui-mockups/combat.png`. C-159's `CombatStats`.
- `docs/web-ui.md` "The stats" and "Combat zoom": the list of what must not be lost (runs,
  exp per hour, kills, deaths, flees, rests, coins stashed and where, where the time goes, the
  histograms, each monster, the party side by side, the last hour and day).

## Behaviour

- **Sources**, a row each, sorted by damage: swing, backstab, each spell cast, each weapon's
  or item's spell, weave, opening, shield. Columns: share, tries, hits, crits, misses and
  dodges, resists, least, average and most, and for a spell its casts and lines, mana, and
  damage per mana. A chain's row opens to its strikes by element. An area spell's row shows
  what was seen and "about" what it did to the room.
- **By element**: the character's damage by element, and under each monster the elements that
  hurt it most and least, where there is enough to say.
- **Taken**: by attacker and by kind (blows, spells by element), dodged and glanced, the
  lowest HP and mana.
- **Monsters**: each fought, with fights, kills, rounds to kill, damage dealt and taken, and
  the row opens to the histogram the combat zoom has today.
- **The run**: exp per hour, exp gained, kills, deaths, flees, rests, coins stashed and where,
  time by activity; the last runs as today's stats tab lists them.
- **Windows** as today: this run, the last hour, the last day. **Party**: the members side by
  side, as the combat zoom does.
- `Alt+S` opens it on the focused character.

## Design notes

- Reuse `lib/stats.ts` and `lib/combat-zoom.ts` for what they already compute; today's
  `StatsPanel.svelte` and `CombatZoom.svelte` stay for today's page.
- Element colours are the theme's tokens (C-165).

## Done when

- `ui/tests/combat.test.ts`: rows from a `CombatStats` with a chain, an area spell, a weapon's
  spell and a shield; the element totals; a row with no mana shows no damage per mana.
- A table in the pull request: each number of "The stats" and "Combat zoom" in
  `docs/web-ui.md`, and where it is now.
- A screenshot beside `combat.png`; `docs/web-ui.md` has "Combat".

## Tests

As above, `npm run check`.

## Notes for the agent

- The mock-up was drawn before the audit: its figures for area spells and for fury's chain
  are invented. The model is the plan's.
