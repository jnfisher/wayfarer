---
id: C-153
title: "A boss gone for with a spell is fought with it: the `*Combat Off*` an attack brings is not the fight's end"
tier: B
size: S
wave: 29
depends: [C-075, C-105]
crate: wayfarer-brain
touches:
  - crates/wayfarer-brain/src/fight.rs (`Opened`, `Fight::step`, `on_event`, `gone_for`, `switch_to_first`)
---

## Goal

A character set to cast at a boss casts at it. The bot no longer follows its own attack on a
monster to attack first with a second one, "switching" to the monster it had just gone for.

John (2026-12-14): "WHY is lexi sendind 'a master' here? her settings are clearly for her to
cast as many nukes as possible ina boss fight."

## Inputs

Lexi's and Penny's logs on the live host, 2026-12-14 19:48:57 UTC, Tasloi Village, Dead End:
six giant wasps and the tasloi animal master, a boss.

- Lexi's acid tempest (an area spell) kills the six wasps; the boss is left. She looks and
  opens on it: `stne master`, "Fight: tasloi animal master with summon stone elemental".
- The game answers `*Combat Off*`, then `*Combat Engaged*`: it was still in the area spell's
  auto-combat, and ends that before it engages anew.
- 13 ms after her cast she sends `a master`, "Fight: tasloi animal master is here: switching
  to it". The attack command takes the spell's place: the round is her staff, 11 and 54
  damage, until John casts by hand (372).
- Penny in the same fight: "Fight: too few to cast at, now tasloi animal master with bs",
  and 10 ms later "switching to it", a second `bs master`.

Why. `Fight::on_event` takes any `*Combat Off*` it has not marked as its own for the fight's
end and forgets the target. `switch_to_first` (C-075), with no target and a boss in the room,
takes the boss for one that has just come in, and it always switched with the attack command.
Three ways to the same place:

1. The `*Combat Off*` is the answer to its own attack (Lexi, above).
2. The attack that takes over from an area fight marks its `*Combat Off*` as its own, and that
   arm forgets the target too (Penny).
3. The party's kill of another monster in the room: `You gain … experience.` forgets the
   target while the fight with the boss goes on.

It is old: in the notes kept on the live host a spell opening was followed within a second by
"switching to it" 72 times for Lexi since 2026-12-05 and 18 for Asa since 2026-11-15, and
Penny's attack 115 times since 2026-11-03. Only monsters to attack first are touched: with no
target and no such monster in the room the bot sends nothing and the game's auto-combat goes
on as it was.

## Behaviour

- **The answer puts the fight back.** When an attack of its own (a command that waits for
  `*Combat Engaged*`) is answered `*Combat Off*`, then `*Combat Engaged*`, the fight is the one
  the attack began: its target, whether it is a spell's and how many casts it has had, the
  backstab, the area spell. A kill before the answer (experience) leaves things as they were:
  the monster the attack named may be the one that died.
- **Its own attack is the going for it.** An attack that names a monster to attack first
  counts as the switch to it, so none comes on top, whatever forgets the target afterwards.
- **A switch goes with what a fight on it opens with**: the attack spell while there is one to
  cast (not on hold after a refusal, not after the most casts at that monster), else the
  attack command. The narration says so: "Fight: Thrag is here: switching from dire wolf,
  casting lightning bolt".
- Unchanged: which monsters are attacked first, once for each time one comes, and no switch
  during an area fight (the spell hits it too).

## Design notes

- The fight as the attack set it is kept while the attack is in flight (`Opened`) and put back
  at `*Combat Engaged*` only when a `*Combat Off*` came in between. Ignoring a `*Combat Off*`
  while an attack is in flight was tried first and is wrong for a kill that comes before the
  answer, which the fight must still take for its end.
- Not done here: `You gain … experience.` for a kill that is not the bot's own still forgets
  the target (way 3). The spell goes on, cast by the game every round, but its casts are no
  longer counted for `spells.max_casts_per_monster` or the mana line. Telling the party's kill
  from its own is its own card.

## Done when

`tests/spells.rs`:

- `a_boss_opened_on_with_a_spell_is_fought_with_it_when_the_game_restarts_combat`: `lbol
  Thrag` answered `*Combat Off*`, `*Combat Engaged*`; nothing more is sent.
- `the_party_s_kill_beside_a_boss_leaves_the_spell_on_the_boss`: experience mid-fight; nothing
  more is sent.
- `a_caster_switches_to_a_boss_with_its_attack_spell`: a boss comes in mid-fight; `lbol Thrag`
  and its narration, once.
- `a_boss_an_area_fight_hands_over_to_is_attacked_once`: "too few to cast at, now Thrag with
  magic missile"; no second attack.

Each sent `a Thrag` before the change. `tests/rules.rs`
`a_boss_coming_in_mid_fight_is_switched_to_once` (a character with no spell) is unchanged.

## KB notes

`docs/kb/spells.md`: an attack sent while auto-combat is on is answered `*Combat Off*`, then
`*Combat Engaged*`, an area spell's auto-combat included when one monster is left.
