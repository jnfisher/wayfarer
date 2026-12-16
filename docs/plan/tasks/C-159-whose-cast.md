---
id: C-159
title: "Whose cast it was: a strike that names nobody goes to who started it; a chain is one cast; a weapon's spell and a shield are sources; damage by element"
tier: B
size: L
wave: 31
depends: [C-157, C-158, C-161]
crate: wayfarer-brain
touches:
  - crates/wayfarer-brain/src/combat_stats.rs (`Attack`, `Tally`, `CombatTally::event`, `wire`)
  - crates/wayfarer-brain/src/fight.rs (`line`, the area cast count)
  - crates/wayfarer-world/src/spells.rs (`SpellDef`: element, chain, start line), pack.rs (`Spell`, `Item`)
  - crates/wayfarer-proto/src/lib.rs (`AttackRow`, `CombatStats`)
  - crates/wayfarer-brain/tests/combat_stats.rs
  - docs/brain.md ("Combat numbers"), docs/protocol.md
---

## Goal

Every damage line of the character's is counted once, under what did it: forked lightning,
fireball, elemental fury and a weapon's own spell are in the combat numbers, a chain counts as
one cast with its strikes by element, and nothing another caster did is counted as ours.

## Inputs

- `docs/plan/12-combat-numbers.md`, "What the game prints" and "The model".
- `docs/kb/spells.md` "Damage lines a client must attribute".
- C-157's events: `SpellCast`, `SpellStrike { spells, target, damage }`, `SpellStart`,
  `ShieldHit`.
- `combat_stats.rs` as it is (C-123, C-124): `Attack`, `Tally::cast`, `know_spells`.

## Behaviour

- **Whose strike.** A `SpellStrike` is the character's when, since the last line that was
  somebody else's act (another player's or a monster's blow or cast), the character has had one
  of:
  - a `SpellStart` naming one of the strike's spells (a class spell: every one of the 26 that
    print no caster has a starting line), or its own command to cast one of them when the
    spell has no starting line;
  - its own hit line (`YouHit`) while it wields a weapon whose on-hit spell is one of the
    strike's spells;
  - a strike already taken as its own whose spell chains to one of this strike's spells.
  Otherwise it is not the character's and changes none of its numbers. When two of the
  strike's spells fit, the one the character has (known, or on the weapon) is taken.
- **A cast and its lines.** A row for a spell counts `casts` and `lines`. A plain spell: each
  line is a cast (meteor swarm four times a round is four). **A chain**: the spell that starts
  it is the cast; the strikes of the spells it chains to are lines of that cast, counted in
  the starter's row with their own elements, and never rows of their own. Mana is charged per
  cast for a plain spell and per line for a chain (each link has its own cost in the record).
- **Sources.** `AttackRow::kind` gains `proc` (a weapon's or an item's spell, named
  "<item>: <spell>") and `shield`; `swing`, `backstab`, `cast` stay, and openings and weaves
  stay where they are. A weapon's spell is not a swing and not a cast: it has no tries of its
  own beyond its lines, no mana, and it does not count towards `cast`.
- **Element.** Each line's damage is kept by the element of the spell that struck (0 cold,
  1 fire, 2 stone, 3 lightning, 5 water, 6 poison; 4 is none and is not shown). A row sends
  `elements` when it has more than one or one that is not none; `CombatStats` sends the
  character's damage by element, and each `FoeRow` the damage that monster took by element.
- **Area.** An area cast is one cast and one line, with the amount seen. The row also sends
  `area_seen` (the monsters in the room when it was cast, from the fight's presence) summed
  over its casts, so the page can show "about" figures; no total includes an estimate.
- **Kills.** A kill whose last own line was a strike taken as the character's is a spell kill.
- **Taken.** A monster's spell on the character (`spell_cast_on_you` with an amount) is damage
  taken from that monster, kept by element in `TakenRow`.
- The tally saved in the store loads as before: the new fields default to nothing.

## Design notes

- "The last line that was somebody else's act" needs only a small state in `CombatTally`: what
  the character last started (a spell, a hit with which weapon, a chain link) and whether
  anything of another's has come since. A prompt, a status line and the character's own
  further lines do not clear it; a round's end does.
- The pack must carry, per spell, its element, the spell it chains to (ability 151) and its
  starting message, and per weapon its on-hit spell (Auto Use 114 with One Time Cast 43; the
  order rule is in `kb/spells.md` "Learning"). `import-world` already keeps the raw record;
  read them from it. A pack without them counts as today and says so once.
- `fight.rs` counts an area spell's casts by `SpellDef::is_cast_line`; it now gets them from
  the same attribution, so the two cannot disagree.
- Protocol: fields are added, none removed (`docs/plan/11-modern-ui.md` "How it is built").

## Done when

- `tests/combat_stats.rs`, each from a short scripted fight:
  - forked lightning: start line, strike, start line, strike: one row, 2 casts, 2 lines, its
    mana twice, lightning;
  - elemental fury on one monster for two rounds: one row "elemental fury", 2 casts, 8 lines,
    four elements, mana of all eight links; a round where the monster dies on the second link:
    2 lines;
  - fireball into a room of four: 1 cast, 1 line, the amount seen, `area_seen` 4;
  - a strike with no start of ours, after another player's blow: nothing counted;
  - a hit with a weapon that casts, then its spell's strike: a `swing` and a `proc` row; the
    same strike with a plain sword wielded: nothing counted;
  - a monster's "You are engulfed in flames for 14 damage!": 14 taken, fire, from the monster
    in the fight; no cast row;
  - a shield's line: a `shield` row.
- A tally saved before this card loads and keeps its numbers.
- `docs/brain.md` and `docs/protocol.md` say all of the above; `docs/kb/` is right already
  (say so under "KB notes").

## Tests

The above, and a replay of a capture with a caster's fight from `tests/fixtures/captures/` if
one has an area or chain spell (say which was used, or that none has one).

## Notes for the agent

- Elemental fury's four lines a round are from the server's source, not a capture. John plays
  a druid: ask him for a minute of fury from the live log (`/logs`) and check the order of the
  lines against the test before merging. If they differ, the live log wins, and
  `kb/spells.md` is corrected in this pull request.
- A second character of ours in the room sees the same strike as a room line. Each session
  counts only its own; do not move damage between sessions.
- It depends on C-161 only because both change `wayfarer-proto` and `fight.rs`.
