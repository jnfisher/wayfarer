# 12. Combat numbers

What the Damage and Combat views of [11-modern-ui.md](11-modern-ui.md) show, and what the
parser and the brain must get right first. It comes from two asks of John's:

- 2026-12-14: "a re-think on the combat stats, in particular it doesn't track spell damage
  very clearly right now", nor area damage, nor spells with "multiple various damage types in
  one cast (like elemental fury for druid)".
- 2026-12-16: a review of the whole of wayfarer to see whether it is "able to parse all damage
  types", since "some spells like fork, mete, fury create multiple damage lines per round of
  cast" and "some weapons, like blades of balance, have more esoteric damage messages".

The review is the audit below. It was done against the scrubbed Quicksilver database in
`tests/fixtures/quicksilver-db/` and the Quicksilver 1.20.9 server's own code for filling in a
message; the game facts it turned up are in `kb/spells.md` "Damage lines a client must
attribute". Built by wave 31 ([tasks/README.md](tasks/README.md)).

## The audit (2026-12-16)

4,755 lines were built from the database the way the server builds them (every weapon's hit
verbs in each form, every damage spell's three texts, every monster's blows and spells) and
run through the parser as it is. A registry built from the stock export and one built from the
Quicksilver database gave the same results: Quicksilver's messages are the stock ones plus
eight.

| Kind of line | Read right | Wrong or lost |
|---|---|---|
| The character's weapon hits: 73 verb forms on 372 weapons, normal, critical, backstab, both | 292 of 292 | "slice and dice" included |
| Its misses, dodges and glances | 60 of 60 | |
| A party member's hits | 219 of 219 | |
| Weaves (1.20) | 272 of 272 | |
| A Thief's openings (1.20) | 62 of 73 | 11: a verb of several words puts part of it in the target's name ("and dice giant rat"); the amount is right |
| Its own class spells, 70 that show a number | 29, and 2 under the wrong name | **31 not counted**; 8 more print no number |
| Spells its weapon casts on a hit, 39 | 3 | **27 not counted**; 9 print no number |
| Spells its items cast, 26 | 3 | 14 not counted; 9 print no number |
| A monster's blows on the character, 1,553 | 1,524 | 29: seventeen named monsters of one word |
| A monster's spells on the character, 257 | 157 | 21 counted as **the character's own** spell damage, 31 misread otherwise; 48 print no number |
| A party member's spells, 143 | 37 | 57 put the target where the caster goes, 12 misread; 37 print no number |
| Damage shields (9 messages) | 0 | no role at all |

So: blows are sound, and spells are not. The spells John named are all in it. Forked lightning,
elemental fury and its chain, fireball, earthquake and nearly every weapon's on-hit spell are
not counted as the character's damage; meteor swarm is.

### Why

1. **A spell's three texts are told apart by their wording, not their place.** A spell message
   has the caster's line, the target's line and the room's line, in that order. The registry
   takes a text for the character's own when it starts "You " (or, for the first, "Your "), for
   one cast on the character when it holds "you", and for the room's otherwise. 72 of the 143
   damage spells a player can cast have a caster's line that names nobody ("The forked
   lightning strikes orc for 31 damage!"), so it reads as somebody else's cast, and the tally
   counts only the character's. The other way round, a target's line that starts "You " (21
   monster spells, two shields) reads as the character's cast.
2. **For 59 of those 72 the caster's line and the room's line are the same text.** No pattern
   can say who cast it; the line before it can. Every one of the 26 class spells among them
   prints a starting line first ("You call down forked lightning!"); a weapon's spell follows
   the wielder's own hit line; a chain's next strike follows its last.
3. **A spell-casting monster's attack slot is read as a blow.** A slot of the spell kind holds
   numbers that are not blow messages; four of them are real messages of other things, so a
   bard's damage song reads as a monster's deflected blow and vampiric touch loses its amount.
4. **A named monster of one word hitting "you"** ("Thrag smashes you for 17 damage!") reads as
   a blow between two others, so it is neither an attack on the character nor damage taken.
5. **Openings and one miss text** assume a verb is one word ("You hurl your chakram at orc,
   striking them for 9 damage!" reads as a miss).
6. **Damage shields** (ability 137: "The flames about you burn orc for 6 damage!") have no
   pattern.

### What the game prints, and what a count must make of it

| The game | Lines the caster sees | Counted as |
|---|---|---|
| A single-target spell in auto-combat casts again while the energy lasts: meteor swarm (250) four times a round, magma blast (166) six, forked lightning (500) twice | One per cast, each a real cast with its own roll and mana | That many casts |
| An area spell hits every monster in the room | **One**, with the first monster's amount and no name | One cast, one line; the rest of its damage is not on the screen ([below](#what-the-text-never-shows)) |
| A chain: elemental fury is four spells, stone, lightning, fire, ice, each casting the next when it lands (250 energy and its own mana each; the chain stops when the monster dies) | One per link, up to four a round | **One cast** of elemental fury with four strikes, each with its element |
| A weapon with an on-hit spell (129 of 383 weapons) | The hit line, then the spell's line | The weapon's own source, apart from the swing |
| A weave | One line with the total | As today |
| A damage shield | One line per blow it answers | A source of its own, not a cast |
| A lasting damage spell, or an on-hit one that lasts | Nothing with a number | Not counted; the kill still is |

## The model

**A source** is what did the damage: a *swing* (with backstab and critical as today), a *cast*
by name, a *proc* (a weapon's or an item's spell, named for the item), a *weave*, an *opening*,
a *shield*. Every damage line of the character's belongs to exactly one.

**A cast and its lines.** A cast is one use of a spell: one roll, one mana cost. A line is
one damage message. Today each line is a cast, which is right for meteor swarm and wrong for a
chain. The tally keeps both: `casts` and `lines` on a spell's row, with the mana charged per
cast. A chain's links are lines of the cast that started it, each kept under its own element.

**Element.** Each spell record has one (the database's `spells.element`; the pack must carry
it). A row shows its damage by element when it has more than one; the Combat view totals the
character's damage by element, and against each monster, which is where a resistance shows.

**Whose line.** A line that names no caster is the character's when it follows, with no other
actor's line between, one of: the starting line of a spell it knows, its own hit line while it
wields a weapon with that spell, or the last link of its own chain. Otherwise it is someone
else's and is not counted for the character (the party member's own tally counts it, when that
member is one of ours).

**Area.** An area cast's line is the first monster's amount. The row shows what was seen and,
beside it, an estimate marked as one: seen × the monsters the room held at the cast (from
`Also here:` and arrivals). The estimate never goes into a total that is not marked.

**Taken.** Blows by attacker as today, with the named monsters fixed; a monster's spell on the
character is damage taken from that monster, by element.

## Fights, and units

John (2026-12-16): "many fights end in a single round." So damage per second across a fight is
noise, and the views count in rounds:

- **Damage per round** for the party and each member, by source.
- **Rounds to kill**, as a distribution (one, two, three, more), per monster.
- **Overkill**: the damage of the killing round beyond what the monster had left, when its hit
  points are known from the pack; an estimate otherwise, marked.
- **Where the time goes**: fighting, resting, walking, waiting, upkeep. The brain keeps this
  already (`time_stats.rs`); the view shows it beside the damage, because for a party that
  kills in one round the time between fights is what decides exp per hour.

For this the brain records each fight when it ends: when, the room, the monsters, the rounds,
and the damage by member and source. A fight is a small row; nothing else new is stored, and
the per-attack rows stay a running tally as today.

## What the views show

- **Damage** (`ui-mockups/damage.png`): the party's damage per round by member and source,
  rounds to kill, where the time goes, and the fights grouped by monster. Per-round units by
  default; per second is a switch.
- **Combat** (`ui-mockups/combat.png`): one character's sources as rows (tries, hits, crits,
  misses, resists, min, average, max, casts and lines, mana and damage per mana), its damage by
  element, what it took and from whom, and each monster fought. It replaces the stats panel's
  combat part and the combat zoom, with the same windows (the run, the last hour, the last
  day).

## What the text never shows

Said in the views where it matters, not hidden:

- An area spell's damage to the second and later monsters.
- Lasting damage (poison, burning) from a spell or a weapon: no number is printed.
- 8 class spells, 9 weapon spells and 9 item spells whose caster's text has no number.
- A monster's remaining hit points: overkill is exact only at a kill, from the pack's figure.

## Cards

| Card | What |
|---|---|
| C-157 | Spell texts get their role from their place in the record; a line that names no caster is its own event; damage shields are read |
| C-158 | A monster's blow texts come from its melee slots only; a blow on "you" is on the character; openings and misses know verbs of several words |
| C-159 | Whose cast it was, chains as one cast, weapon and item spells and shields as sources, elements, casts and lines |
| C-160 | The fights record: rounds to kill, damage by source, overkill |
| C-172, C-173 | The Damage and Combat views |
