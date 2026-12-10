# Quicksilver 1.20

Quicksilver 1.20 is a MajorMUD server that plays 1.11p with a set of rule changes, frozen as
release 1.20.0. **This page holds 1.20 facts only.** Every other page of the KB is about stock
1.11p and stays true for it; where 1.20 differs, the difference is written here and not there.

Source: the Quicksilver 1.20.0 handoff, `docs/plan/quicksilver-1.20/handoff.md` (tag **[Q]**).
A fact then seen on a 1.20 server is tagged **[Q live]**. Wayfarer's wave 12 cards (C-063 to
C-069) build on this page; each adds its section.

## Lines

1.20.0 added 22 lines; 1.20.7 took one away (`guard_resting`) and added the LOOT command's seven
("Corpses and LOOT" below) [C 1.20.7 source]. Each has a prefix no 1.11p line has, so their patterns are registered for
every server and match only on a 1.20 one [Q]. Wayfarer's copy is
`tests/fixtures/qs120/patterns-1.20.json` (each entry marked `"rules": "1.20"`; that mark is a
property of the data and is never sent over the wire). Priority 40, and 39 for the `_victim`
forms, so they are tried before every stock pattern (50 and up) [Q].

| Patterns | Lines | Meaning |
|---|---|---|
| `opportunist_you`, `_room`, `_victim` | `You find an opening and slash giant rat for 31 damage!`, `Thornwyn finds an opening and slashes giant rat for 23 damage!`, `... slashes you for 23 damage!` | A Thief's normal hit (not the stab) that left its target alive found an opening: one extra line straight after the hit line, same weapon verb, in the hit line's person. Extra damage on top of the hit; not a blow, never a crit. A killing hit gets no roll [Q] |
| `weave_you`, `_room`, `_victim` | `You weave meteor swarm into giant rat for 75 damage!` | A Paladin, Ranger, Cleric, Missionary, Warlock, Gypsy or Bard's normal hit (not the stab, not a kill) wove its best known single-target attack spell in as a free volley: one line per proc after the hit line, the damage summed, no cast line, mana or energy. A Bard's names its song. `for 0 damage!` is a landed weave that resistance zeroed. Spell damage; a weave that kills is a spell kill [Q] |
| `weave_resisted_you`, `_room`, `_victim` | `You weave meteor swarm into giant rat, but it is resisted!`, `Thornwyn weaves meteor swarm into you, but you resist!` | One resist roll for the whole proc: no damage. Not a miss or a failed cast [Q] |
| `guard_intercept_you`, `_ward`, `_room` | `You intercept the orc's attack on Mirelle!` (the guard), `Brannoc intercepts the orc's attack!` (the ward), `Brannoc intercepts the orc's attack on Mirelle!` (the room) | A guard took a monster's melee blow meant for its ward. No damage on this line: the stock monster hit or miss line that follows names the guard, and the ward took nothing from that blow [Q] |
| `guard_start_you`, `_ward`, `guard_stop_you`, `_ward` | `You are now guarding Mirelle.` / `Brannoc is now guarding you.`; `You stop guarding Mirelle.` / `Brannoc stops guarding you.` | Start and stop come in pairs, guard's side and ward's side [Q] |
| `guard_not_guarding`, `guard_not_here`, `guard_not_party`, `guard_self` | `You are not guarding anyone.`, `You don't see that player here.`, `Mirelle is not in your party.`, `You cannot guard yourself.` | The refusals of `guard` [Q] |
| `loot_you`, `loot_room`, `loot_dropped`, `loot_kept`, `corpse_crumbles`, `loot_no_corpse`, `loot_no_such` (1.20.7) | `You loot Kasimir's corpse.` / `Bob loots Kasimir's corpse.`; `Too heavy to carry, left on the floor: platemail armour.`; `No room on the floor, still on the corpse: platemail armour.`; `Kasimir's corpse crumbles to dust.`; `There is no corpse here to loot.`; `You don't see zed's corpse here.` | The LOOT command (below). What was taken is the stock `took_item` line with a list in it, `You took 3 gold crowns, quarterstaff.`, coins first then items in corpse order, a count before repeats, wrapped; it has no pattern of its own [C 1.20.7 source] |
| `look_weapon_strreq` | `It requires 75 strength to wield well (you have 92).` | After a weapon's description when its Str requirement is above 0, wherever the weapon is: the requirement and the looker's Str. Above it, the weapon is wielded badly, as in 1.11p [Q] |

- **Weave spell names.** The weave patterns' spell group is lazy (`.+?`), so it stops at the
  first ` into `; a spell whose own name has ` into ` in it is split on the last ` into ` instead,
  and the name matched against the character's known spells [Q; the first-` into ` split is how
  the regex reads, checked in wayfarer's tests].
- **Immunity.** A weave never picks a spell the target is immune to (the next candidate is used;
  with none left the hit doesn't weave), so a monster that never takes a weave from a weaver who
  weaves elsewhere is likely immune to its spells [Q].
- **Who never weaves**: Mages, Priests, Druids, Mystics, Warriors, Witchunters, Thieves and
  Ninjas [Q].
- **The critical stab.** No new text, a new combination: a stab can crit on 1.20, and prints the
  stock `critically` prefix with the stock `surprise` prefix before the weapon's verb, `You
  critically surprise slash giant rat for 140 damage!`, `Thornwyn critically surprise slashes
  giant rat for 140 damage!`. The stock `you_hit` and `other_hits` patterns read both [Q]. In
  1.11p a stab never crits, so this line is 1.20-only.
- **The round after the stab** goes on: more hit and miss lines without `surprise` follow in the
  same round, normal blows with normal crits. One stab a fight, as in 1.11p [Q].
- **Rest and meditate** print the stock lines; only when they print changed (the "Rest and
  meditate" section, C-067) [Q].
- **Lines a bot can ignore**: `The next point of Strength costs 15 CP.` (any stat, any price) in
  the stat-training editor; monster casts look exactly as in 1.11p (monsters cast stock copies of
  their spells) [Q].
- **Unchanged**: every stock line not named here, the login, menus, version line and banner, the
  prompt and its `(Resting)` / `(Meditating)` markers [Q].

## Detection

- **`help 1.20`.** A 1.20 server answers the command with a topic whose first line, after ANSI
  and trailing white space are stripped, is exactly `Quicksilver 1.20: how the rules differ from
  1.11p`, whether or not the server has the stock help text installed. A 1.11p server has no
  such topic and answers the stock `Sorry, no help is available for that topic!` [Q]. The whole
  topic is in `tests/fixtures/qs120/help-1.20.txt`: 34 lines, one of them blank, each ending in
  `\r` on the wire [Q].
- **Lines only 1.20 prints**, each impossible on 1.11p: any line of the "Lines" section; a
  backstab with both `critically` and `surprise` (in 1.11p a stab never crits); a 1.20 spell
  name in the spell list, a shop list or a scroll name (`protective aura`, `dark binding`, the
  regen line's names, `scroll of protective aura`); and `You are now meditating.` when mana is
  full and HP is not, which 1.11p refuses with `Meditation will not help at this time.` [Q].
- **Not signals.** `version` prints `MajorMUD v 1.11p-WG (...)` on a 1.20 server too, and the
  login banner is the same. `guard` is not a command on 1.11p: it falls through and is said
  aloud to the room, so it is no probe [Q].
- **The two guard refusals that read like stock lines**, `You don't see that player here.` and
  `<Name> is not in your party.`, are in no file of the stock 1.11p package (the module and its
  message files); the nearest stock texts differ (`... don't see that anywhere`, `... don't see
  your target here`, `... is not in your gang`) [C, the stock package searched 2026-11-01].
  Wayfarer still counts them as 1.20 only right after a `guard` it sent, in case a sysop's own
  text matches.

## Spells

The data is wayfarer's `crates/wayfarer-world/data/quicksilver-1.20/` (its `PROVENANCE.md` says
where each file comes from).

- **Spell Mod v2.1.** The Mage, Priest and Druid player spells carry Spell Mod v2.1's values: 132
  of the 219 spells in those books differ from 1.11p (damage minimums grow with level, caps
  raised, the alignment nukes brought level, area spells up about 15-30% at their caps, buffs
  longer, a few big heals raised; mana costs almost unchanged) [Q]. Some grow from a base of 0
  or below: maelstrom (292) is 0+2L to 60+4L (stock 62 to 35+5L), comet (1063) 0+2L to 20+5L,
  ember (207) 0+2L to -25+5L, so a spell's base minimum alone does not say whether it does
  anything [C, the server's `spells` table on a 1.20.0 realm, 2026-11-22].
- **Renamed.** Spell 24 detect magic is **protective aura** (Mage, level 5, 10 mana: magic
  resistance +4+L/5 to +3+L/2 for 20+2L/3 rounds, cap 30); item 121, the scroll that taught it,
  is `scroll of protective aura`. Spell 1056 dark plague is **dark binding** (Druid, level 50) [Q].
- **Slow (59) and solid fog (282)** no longer add energy use from their strength, for players
  and monsters alike [Q].
- **Caps at 65.** Every Mage, Priest and Druid player spell that grows with level and whose cap
  was above 65 or none is capped at 65, 825 (a Priest chant), 1379 ice shield and 1380 fire
  shield among them [Q].
- **Unchanged**: songs, kai and every other class's spells, but for the four regen songs [Q].
- **The regen line** (6000-6020): each caster family gets fixed mana-regeneration self-buffs at
  levels 5, 20, 35 and 50 (mana 4, 8, 12, 16; 120, 150, 180, 200 rounds; difficulty 0, -20, -40,
  -60), adding a fixed amount to Alter Mana Regeneration, no roll, no growth, no energy. The full
  casters get +50/+100/+150/+200%; the Gypsy and Warlock, the Cleric and Missionary, and the Bard
  get +25/+50/+75/+100%; the Paladin and Ranger get none. The level-35 tiers are the stock spells
  rewritten: mana flux (Mage, moved from level 16), nature tap (Druid, from 32), and serenity
  (good) and profane link (evil) for the Priest, each now a fixed +150% for 180 rounds at 12
  mana [Q].
- **Tiers replace each other in two casts.** Each tier removes every other tier of its family
  (full and half lines); a cast while another tier is up removes it and ends there, and a second
  cast lands the new tier. Serenity and profane link don't remove each other: their alignment
  gates keep them apart [Q].
- **Scrolls and shops.** Items 5100-5120 teach 6000-6020 in order; 5121 mana flux, 5122 nature
  tap, 5123 profane link; serenity keeps its stock scroll. The shops and prices are in
  `regen.csv`; markups are the shops' own (Newhaven Spell Shop and Orfeo's Stuff none, the others
  100%); stock is small high up (Nekojin 2, Very Powerful Spells 1, Jorah's 5), so a tier can be
  sold out. A shop sells a scroll to anyone; a class that can't use it is told `You may not use
  that item!` [Q].
- **Texts.** The new tiers share four message sets, one per family (cast to the caster and the
  room, the "when it ends" line, the status line), in `texts.csv`; mana flux, nature tap,
  serenity and profane link keep their stock texts, and mana flux's old start text, `You draw
  power from the mana surrounding you!`, is now its cast text [Q].
- **The monster copies** (5000-5056): monsters cast their own copies of the player spells they
  use, each its 1.11p original under the same name, so Spell Mod never reaches them. No player
  learns, buys or casts one; whatever removes or negates the original removes the copy too [Q].
- **The regen songs** (6017-6020) are missing from the handoff's table; their rows come from
  the server's 1.20.0 records: the Bard book (magery 4), magery level 0, self, flags 0, no cap,
  no growth, record message 5106 and descriptive message 5107; type, resist mode and element
  are those of the stock song 803 they were made from [Q, the server's records via the
  orchestrator, 2026-11-01].

## Rest and meditate

- **Rest** gives HP as in 1.11p plus mana at three times the standing rate (`rest_mana_mult`),
  for any class with mana, from level 1 (the slow tick's mana plus the rest ticks' share; the
  server keeps the remainder exact). In 1.11p a rest gives no extra mana [Q].
- **Meditate** (still the stock ability from the stock quest; a class without it gets no output
  at all, as in 1.11p) gives mana at five times the standing rate (`meditate_mana_mult`; 1.11p
  about three) **and rest's HP**, and counts the regen tiers. A meditating character never needs
  to rest [Q].
- **Both end by themselves once HP and mana are full**: rest with no line (the `(Resting)` mark
  leaves the next prompt), meditate with `You awake from deep meditation feeling stronger!`. A
  class with no mana counts as full on mana. In 1.11p a rest never ends by itself [Q].
- **Meditate starts at full mana if HP is missing**; `Meditation will not help at this time.`
  only when both bars are full [Q].
- Rest and meditate still end each other, and anything that broke them in 1.11p still does [Q].
- The standing mana a slow tick gives is, as in 1.11p, `castval × (level + 20) × (magelvl + 2) /
  1650`, then scaled by the total Alter Mana Regeneration (`× (100 + rate) / 100`), to which a
  regen tier adds its value; rest and meditate multiply the result [Q].

## GUARD

- **The command**: `guard <player>` starts guarding a party member in the room; `guard` alone
  stops. The ward must be in the guard's party and in the room; the name is matched as other
  player-target commands match it (a prefix of the first name). Guarding someone new stops the
  old ward first (the stop lines, then the start lines) [Q].
- **Refusals**: `You don't see that player here.`, `<Name> is not in your party.`, `You cannot
  guard yourself.`, `You cannot guard while resting or meditating.`, and for `guard` alone when
  not guarding, `You are not guarding anyone.` [Q].
- **What it does**: each monster melee blow aimed at the ward has `25 + 5 × combat`% (at most
  95) to hit the guard instead, `combat` being the guard's class combat rating on the help scale
  (the raw rating minus 2, at least 0: a Warrior 45%). Several guards on one ward roll in the
  order they started. A guard at 0 HP or below rolls nothing but keeps the guard [Q].
- **What it doesn't cover**: spells, robbery, PvP and room damage still reach the ward [Q].
- **It ends by itself** (1.20.0), with the stop lines, when the two part: either moves away, leaves the
  party, rests or meditates, logs off, hangs up or dies. No state survives a reconnect [Q].
- **Since 1.20.7 it lasts** like the battle rank: through moving, resting and meditating. It
  ends only on `guard` alone, or when either leaves the party or the game (logoff, hangup, a death
  that dissolves the party). It intercepts only while the two share a room; apart, it stays set
  and covers nothing. A resting or meditating guard still covers its ward and stands up when it
  takes a blow. The refusal `You cannot guard while resting or meditating.` is gone (the server's
  pattern count went from 428 to 427). **PARTY shows it**: a guard's row has the ward in the
  30-column name field, `Brannoc Stone guards Mirelle`, or `Brannoc guards Mirelle` when the full
  form does not fit; the other columns stay where they are, and the first word is still the first
  name. A client need not re-issue `guard` after a move or a rest; wayfarer reads who guards whom
  from the screen [C quicksilver-dev #62, 1.20.7].
- **`guard` leaves a rest or a meditation be** on 1.20.7: the command neither stands the
  character up nor stops the meditation, unlike FOLLOW, SHARE, a move or a rank change
  [C quicksilver-dev `commands/misc.rs` `cmd_guard`, `party.rs` `start_guard`].
- **`guard` leaves a fight as it is**: the command (to start or, alone, to stop) looks at no
  fight, breaks off no auto-combat and adds no delay, so a guard can start in the middle of
  one [C quicksilver-dev `commands/misc.rs` `cmd_guard`, `party.rs` `start_guard`,
  `stop_guard`, 1.20.7; F John, typed in a fight on 1.20.8, 2026-12-10].
- **Training stats ends it, silently for the guard**: `train stats` takes the character out of
  the realm (others see `<Name> just left the Realm.`), the ward gets `<Name> stops guarding
  you.`, and the guard's own screen shows no stop line; back in, its PARTY row has no ward
  [C live, 2026-12-08, 1.20.7].

## Corpses and LOOT (1.20.7)

[C quicksilver-dev #63, QS-084.] On death, what `game.death_drops_coins` / `game.death_drops_items`
would have dropped on the floor goes onto the character's **corpse** in the death room; no corpse
when nothing dropped. Destroy-on-death items are still destroyed, loyal and major-cursed items stay
with the character. The corpse shows **at the end of the room's `You notice ... here.` line** as
`Kasimir's corpse` (first name + `'s corpse`); it is not an item and `get` cannot take it. It lasts
until looted, through restarts and the nightly cleanup, and holds any number of items, so the old
spill of a full floor into neighbouring rooms, the trail or the lost-item room is gone. Anyone may
loot anyone's corpse.

- **`LOOT`**, `LOOT CORPSE`, `LOOT <name>` (a prefix of the owner's name, `LOOT KAS`, or
  `LOOT KASIMIR'S CORPSE`), only in full: `LOO` is still LOOK. `LOOT` alone takes **your own**
  corpse if it is in the room, else the **oldest** there. It takes every coin (most valuable first)
  and item (in the order they came off the body) the looter can carry; what does not fit falls to
  the floor of the room, as from an opened chest; an item a full floor cannot take stays on the
  corpse. The corpse crumbles once empty. Refused while mortally wounded.
- **Lines**: `You loot Kasimir's corpse.` (plain); `Bob loots Kasimir's corpse.` to the room
  (brown); `You took 3 gold crowns, quarterstaff.` (plain; coins first, then items in corpse order,
  a count before repeats, wrapped; only when something was taken); `Too heavy to carry, left on the
  floor: platemail armour.`; `No room on the floor, still on the corpse: platemail armour.` (light
  red); `Kasimir's corpse crumbles to dust.` to the room, looter included (brown); `There is no
  corpse here to loot.`; `You don't see zed's corpse here.` (the name as typed; light red).
- **Recovering a death**: back to the death room, `LOOT` (yours first), re-wield and re-wear, then
  `get` what `Too heavy to carry, left on the floor:` names. On stock 1.11p the floor pile is picked
  up as before.
- Server side: tables `corpses` and `corpse_items` (migration 9002); not client-visible.

## Fear (1.20.7)

[C quicksilver-dev #64.] Every stock spell with a Flee effect (14, all monster-only: terror beast,
Death Shrieker and Scarecrow shriek, beholder gaze, dark phoenix, monkey spirit, brine hag, fallen
angels, spores, dragon fear, mamba fear, ...) now makes the target **too afraid to attack or cast
for 2 rounds** and **never moves it through a random exit** (1.11p: 10 rounds, 100 for dragon
fear, a 35-100% chance a round of a forced random move, renewed by every new shriek). The player
may still walk away while afraid. When it ends, 2 rounds of fear immunity follow (a silent spell
6021, "Negate Flee", no message); a fear does not land on someone already afraid or immune, so
fears never chain. No new lines: the stock "afraid" refusals to attack and cast still print. For a
client: expect attacks and casts refused for about two rounds, no forced move, no re-sync needed,
and fear is no reason to flee; wayfarer's fight already waits out `You are too afraid!` and tries
again (C-108). The realm needs `quicksilver import --content-only` (content 1.20.3) for it.

## HELP 1.20 (1.20.7)

[C.] Groups: `GUARD <player>: take blows aimed at a party member in the same room. It lasts until
GUARD alone or one of you leaves the party. PARTY shows it.` A new heading `Corpses`: `A death
leaves your coins and items on your corpse, not on the floor. LOOT CORPSE takes what you can carry;
the rest falls to the floor.` And `Monster fear: 2 rounds unable to attack or cast, no running, then
2 immune.` The topic still exists, which is all wayfarer's detection asks of it.

## Numbers

The server's `[balance]` as frozen in 1.20.0, and the per-class knobs, are wayfarer's
`crates/wayfarer-world/data/quicksilver-1.20/balance.toml` and `class.toml`, as the handoff gives
them (section 7; the class knobs final since 2026-11-01). A sysop can override them; a server
that does is not running 1.20.0, and a client can't tell [Q].

- **Class knobs.** `class_melee_pct` scales the min and max damage of a class's normal blows
  (every move but the stab); `class_spell_pct` its damage spells after the casting-stat bonus,
  the weave included; `class_weave_pct` a weaving hybrid's weave on top. Each is one number or
  `[level, %]` anchors with straight lines between them, flat outside them, never falling as
  level rises; interpolated in exact fractions, then applied to the range ends in whole numbers.
  A class not listed is 100 [Q].
- **Bands.** Each class's steady-state damage a round (a target that doesn't die, the opener left
  out) is tuned to a band against the same race's Warrior at the same level; the landed figures
  at L30, L40 and L60 are the handoff's 7.2 table. The Cleric and the Ranger at L30 and L60 and
  the Paladin at L40 are outside their bands on purpose. The band is damage dealt only [Q].

## Models

- **The stab** costs 150% of the same character's normal blow's energy with the same weapon, at
  most the round's 1000, and the round goes on with normal blows: a 400-energy blow makes a 600
  stab and one more blow; a blow of 667 or more still takes the whole round with the stab. Its
  damage adds `stealth / 4` (1.11p `/ 10`) and multiplies by `(100 + 2L)%` (1.11p `100 + L`),
  L held to 60; it can crit at the normal crit chance (the knee applies, no fast-weapon bonus),
  rolling from max to 2 × max. The same for the `backstab` command, auto-combat, the quest
  backstab bonus and the Mystic's unarmed stab [Q].
- **The opening**: a Thief's normal hit on a surviving target has 10% to add
  `(2L + stealth/4 + a roll in Backstab Min..Max) × (100 + L × 50 / 100)% − DR/10`, L held to
  60, the weapon playing no part; it never crits [Q].
- **The weave**: 20% a normal hit on a surviving target for the Cleric, Missionary, Warlock,
  Gypsy and Bard, 10% for the Paladin and Ranger. The volley's expected damage is held to
  `3 × L` (L held to 60) by rolling the spell at 25% to 100% of its strength, then half the
  casting-stat bonus, the class's spell and weave knobs, and the target's element and magic
  resistance with one resist roll a proc. A Bard's is one hit of `3 × L`. Typical picks: the
  Gypsy and Warlock eldritch bolt at 20, meteor swarm at 25, dragonfire at 30, colour spray from
  35; the Cleric and Missionary godstrike at 20, god's wrath at 25, divine fury from 30 (agony at
  10); the Paladin godstrike from 20; the Ranger blaze; the Bard song of pain at 20, song of
  sonic blast from 25 [Q].
- **Knees.** A crit point counts a third past 50 (`(crit − 50) / 3 + 50`; 1.11p's knee is 40;
  crit damage, 2× to 4× max, unchanged). A player's magic-resistance stat part `(Int + 3 ×
  Wil) / 4` counts a third past 110 (gear and spells after), and Agility a third past 150 in the
  `(Agi − 50) / 3` dodge term; monsters unchanged [Q].
- **The casting stat**: a player's damage spells (single-target, area and steal hit points; not
  heals, buffs, monster casts, item casts or lasting drains) deal `amount × (1000 + max(0, stat'
  − 50) × 5) / 1000`, stat' the casting stat counting a third past 100: +25% at 100, +30% at 130,
  +50.5% at 255 [Q].
- **Area spells**: every area damage spell rolls a resist for each monster it hits, whatever its
  resist mode; a monster that resists has its share cut by `min(25, MR / 4)`%, never to zero, with
  no line saying so. The resist chance is the stock one, capped at 98%. Players hit by monster
  area spells are unchanged [Q].
- **The magic-resistance fix**: a player under 50 MR takes `amount + amount × (50 − MR) / 100`
  from "inflict damage on armour" spells (ability 17: 150% at MR 0, 120% at 30) instead of 1.11p's
  half; from 50, and with Anti-Magic, as 1.11p [Q].
- **Rank-weighted targeting**: a monster picking whom to attack weighs each candidate
  `(50 − 5 × attackers) × weight / 2`, the weight front 3, mid 2, back 1, solo 2: a front/mid/back
  party takes about 53/31/16% of first attacks [Q].
- **Witchunters** don't roll to resist a resistable spell cast by themselves or their party
  (decided at cast time; a potion or scroll they use counts as their own) [Q].
- **Scaling**: the stab, the opening and the weave budget stop growing at level 60; normal blows,
  hit chance, energy, HP and casting use the real level; player spells cap at 65 [Q].
- **Race regeneration**: Human healing rate +15 and mana regeneration +15; Dwarf healing +15; Elf
  mana +15; Gaunt One mana +25, each race's stock abilities kept; summed with the regen tier [Q].
- **Stat-lowering spells** stop at 0 and give the stat back exactly when they end; energy is
  clamped at 0; maximum HP no longer overflows [Q].
- **Stat training** goes 30 past the soft cap `max(race maximum, 90)`: the stock price to the race
  maximum, then 10 CP a point to 90, then 15, 25 and 40 a point for each ten past. Another
  character's stat above its race maximum is normal on 1.20. Wayfarer never trains stats [Q].
- **Death** plays as 1.11p unless the sysop changed it (coin and item drops, the life cost, the
  deletion at zero lives), which a client can't see [Q].
