# Provenance

Every damage line the Quicksilver server can print, built from its texts (the damage audit of
2026-12-16, `docs/plan/12-combat-numbers.md`), each with what it is, so a test can say what the
parser must make of it. Built, not captured: no line here was seen on a wire.

Made from `tests/fixtures/quicksilver-db/quicksilver.db.gz` (content 1.20.3) by `gen.py`, whose
rules for filling a message in follow the Quicksilver server's source at 1.20.9
(`spells/messages.rs`, `combat/messages.rs`, `monsters/spell_support.rs`, `combat/attack.rs`,
`items/use_item.rs`). The names are placeholders: the monster is `giant rat`, a monster that
casts is `dark cleric`, the other player is `Thornwyn` and the victim `Aldric`. Do not edit
these files; a card that needs different data adds its own subdirectory.

| File | What |
|---|---|
| `lines.jsonl.gz` | 3,202 lines, one JSON object each: `kind`, `line`, and what it holds (`dmg`, `target`, `verb`, `mon`, `victim`, `who`); for a spell also `spell`, `spellno`, `alt` (the caster's text names nobody), `area`, `element`, `energy`, `start` (it prints a starting line), `endcast` (the spell it chains to), `hasnum`, `tpl` (the message's three texts) |
| `monster-blows.jsonl.gz` | 1,553 lines: each monster's each hit text on the character (`mon`, `monno`, `dmg`, `src`) |
| `gen.py` | The generator, as run (`python3 -I gen.py` with the database unpacked to `/tmp/qs/qs.db`; it writes to `/tmp/audit/`). It is kept to show how a line was made, and no test runs it |

`kind` is one of: `own_hit`, `own_crit`, `own_backstab`, `own_crit_backstab`, `own_opening`,
`own_miss`, `own_dodged`, `own_glance`, `own_weave`, `own_spell`; `room_hit`, `room_crit`,
`room_backstab`, `room_opening`, `room_miss`, `room_weave`, `room_spell` (another player's, as
the room sees it); `pvp_victim_hit`; `mon_hits_you`, `mon_hits_other`, `spell_on_you` (`bymon`
says whether a monster or a player cast it), `mon_spell_on_other`; `shield_you_sting`,
`shield_stings_you`, `shield_room`; `fixed_took`, `fixed_bash`, `fixed_lightning`.

What the parser made of them on 2026-12-16, before wave 31, is the table in
`docs/plan/12-combat-numbers.md`.
