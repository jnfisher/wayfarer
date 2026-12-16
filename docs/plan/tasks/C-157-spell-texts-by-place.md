---
id: C-157
title: "A spell's texts are read by their place (caster, target, room); a strike that names no caster is its own event; damage shields are read"
tier: B
size: M
wave: 31
depends: []
crate: wayfarer-parse
touches:
  - crates/wayfarer-parse/src/game_texts.rs (`GameTexts::spells`, `shield_msgs`)
  - crates/wayfarer-parse/src/registry.rs (the spell loop in `Registry::new`)
  - crates/wayfarer-parse/src/typed.rs (`GameEvent::SpellStrike`, `SpellStart`, `ShieldHit`)
  - crates/wayfarer-world/src/pack.rs (`WorldPack::game_texts`)
  - crates/wayfarer-parse/tests/damage_lines.rs (new)
  - tests/fixtures/damage-lines/ (read only)
---

## Goal

The parser gives each of a spell message's three texts the role its place gives it, so a
caster's line that does not say "You" is still the caster's, and a target's line that does is
not a cast. A damage line that cannot say who cast it comes out as an event that says so, for
the brain to settle (C-159). Damage shields get roles.

## Inputs

- `docs/plan/12-combat-numbers.md`, "The audit" causes 1, 2 and 6.
- `docs/kb/spells.md` "Casting" (the message bullet) and "Damage lines a client must attribute".
- `tests/fixtures/damage-lines/` and its `PROVENANCE.md`: the lines and what each is.
- `crates/wayfarer-parse/src/registry.rs`, the loop over `w.spell_msgs`, with its comment on
  meteor swarm (2026-11-26).

## Behaviour

- **By place.** Of a spell message's texts, 0 is the caster's, 1 the target's, 2 the room's,
  whatever the words. The roles keep their names (`spell_cast_you`, `spell_cast_on_you`,
  `spell_cast_room`): the brain reads them by name in `fight.rs` and `modes.rs`.
- **The arguments follow the spell's flags.** With `SPF_ALTMSG` (flags & 1) the caster's and
  the room's texts are filled with (target, amount); without it, (spell, target, amount) and
  (caster, spell, target, amount). The spell's name then comes from the message, not the line.
- **A caster's text that is not also the room's** is the character's cast: `SpellCast` with the
  spell, the target and the amount, as today for "You cast …". "The forked lightning…" is not
  among these; "Your streaking meteor swarm strikes orc fanatic for 32 damage!" stays one.
- **A caster's text that is, letter for letter, the room's text** (59 spells) reads as
  `spell_strike`: `GameEvent::SpellStrike { spells, target, damage }`, where `spells` are the
  names of every spell that prints this text. Nothing in the parser guesses whose it is.
- **A room's text of its own** reads as `spell_cast_room` as today, with the caster where the
  text names one and nobody where it does not; never the target in the caster's place.
- **A target's text** reads as `spell_cast_on_you` even when it starts "You " ("You are
  engulfed in flames for 14 damage!"): damage taken, never `SpellCast`.
- **An area spell's line** has an empty name where the target goes: `target` is `None`.
- **The starting line** (the message of ability 120, "You call down forked lightning!"): the
  caster's text reads as `spell_start`, `GameEvent::SpellStart { spells }`; the room's text
  stays what it is today.
- **Damage shields** (ability 137's messages, on items and spells): text 0, "The flames about
  you burn orc for 6 damage!", is `shield_hit`, `GameEvent::ShieldHit { target, damage }`;
  text 1 is damage the character takes from another's shield and reads as `TookDamage` does;
  text 2 is the room's and is classified, with no event.
- A text several spells share names them all; a text that is both a spell's and something
  else's keeps the role it has today unless the fixture says that is wrong.

## Design notes

- `GameTexts` grows what the registry needs and both of its sources fill it
  (`GameTexts::from_export`, `WorldPack::game_texts`): per spell its number, name, message,
  `alt`, start message and whether its target kind prints no name (3, 9, 10, 11, 12, 13); the
  shield messages. A pack built before this card has none of it: the registry then reads
  spells as it does today and says so once in the log, and `docs/server.md` says to rebuild
  the pack.
- No new priorities: the three roles stay at 57. Leave the monster blow texts alone (C-158).
- `SpellStrike` and `ShieldHit` are not counted by anything yet; that is C-159.

## Done when

- `tests/damage_lines.rs` reads `lines.jsonl.gz` with a registry built from
  `tests/fixtures/world` and holds, by `kind`:
  - `own_spell` with `hasnum`: `SpellCast` with the line's spell, target and amount, or, for a
    line whose text is the room's too, `SpellStrike` with the spell among `spells` and the same
    target and amount. None reads as `spell_cast_room`, a blow or `Other`.
  - `spell_on_you`: never `SpellCast` or `SpellStrike`; the amount is read where there is one.
  - `room_spell`: never `SpellCast`; the caster field never holds the line's target.
  - `shield_you_sting`: `ShieldHit` with target and amount; `shield_stings_you`: damage taken.
  - The test prints a count per kind, and asserts the counts it reaches so a later card cannot
    lose them without saying so.
- The lines the bard songs and vampiric touch lose to a monster's blow text (C-158) are listed
  in the test as known, by spell name, not hidden.
- `tests/generated.rs` and the golden under `tests/fixtures/parse-golden/` are brought along
  as that fixture's README says; the pull request lists every line whose reading changed.

## Tests

The fixture test above; unit tests in `registry.rs` for forked lightning (caster's text is the
room's), meteor swarm (it is not), fireball's area line with no name, a target's text that
starts "You ", and a shield.

## Notes for the agent

- The stock export and the Quicksilver database give the same registry for these lines; the
  test uses the stock fixture because no test may read `tests/fixtures/quicksilver-db`.
- 8 class spells, 9 weapon spells and 9 item spells print no amount to the caster (`hasnum`
  false). They are not failures.
- If a `SpellStrike`'s text is also what a monster's spell prints to the room, that is the
  same event: the brain tells them apart.
