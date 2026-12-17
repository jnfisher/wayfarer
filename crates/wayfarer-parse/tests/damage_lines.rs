//! Every spell and damage-shield line the game can print (`tests/fixtures/damage-lines/`, see
//! its PROVENANCE.md), read with a registry built from the stock export (C-157): a spell's
//! texts by their place, a strike that names no caster as its own event, damage shields read.
//!
//! The fixture was built from the Quicksilver database; its messages are the stock ones plus
//! eight, so the stock registry reads these lines as Quicksilver's does.

mod common;

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use serde_json::Value as Json;
use wayfarer_parse::typed::{Blow, GameEvent};
use wayfarer_parse::{Event, Parser, Registry};

fn reg() -> &'static Arc<Registry> {
    static REG: OnceLock<Arc<Registry>> = OnceLock::new();
    REG.get_or_init(common::registry)
}

/// The events of one line, fed whole.
fn read(text: &str) -> Vec<Event> {
    let mut p = Parser::new(reg().clone());
    let mut evs = p.feed(&format!("{text}\n"));
    evs.extend(p.finish());
    evs
}

/// Spells whose lines a monster's blow text takes before the spell's own. Blizzard's caster's
/// text ("A storm of freezing hail smashes your %sfoes for %d damage!") is also a melee blow's
/// "%s smashes %s for %s damage!" (message 8472, a named monster's blow on another, priority
/// 56 to the spell's 57); C-158 left it (its pull request says why).
const LOST_TO_BLOWS: &[&str] = &["blizzard"];

/// Damage shields whose first text is also a spell's own strike (`%s is scorched for %d
/// damage!` is sunsword's too, `%s is shocked ...` shock hit's): the line reads as the
/// spell's `spell_strike`, which names the spells, and the brain tells the two apart from the
/// line before (C-159). By the shield's message number.
const SHIELD_IS_A_STRIKE: &[i64] = &[1145, 1446];

fn str_of<'a>(l: &'a Json, k: &str) -> &'a str {
    l[k].as_str().unwrap_or_default()
}

fn none_if_empty(s: &str) -> Option<String> {
    (!s.is_empty()).then(|| s.to_owned())
}

/// What a line read as, for a failure message.
fn show(evs: &[Event]) -> String {
    evs.iter()
        .map(|e| format!("{} {:?}", e.name, e.fields))
        .collect::<Vec<_>>()
        .join("; ")
}

/// A blow, by its typed reading.
fn is_blow(g: &GameEvent, e: &Event) -> bool {
    match g {
        GameEvent::AttackedBy { .. } | GameEvent::YouHit { .. } | GameEvent::YouMiss { .. } => true,
        GameEvent::Other(_) => e.name.starts_with("mon_") || e.name.starts_with("other_"),
        _ => false,
    }
}

/// Damage taken: `TookDamage`, a blow that hit, or a spell cast on the character with its
/// amount.
fn took(g: &GameEvent, e: &Event, dmg: i64) -> bool {
    match g {
        GameEvent::TookDamage { amount } => *amount == dmg,
        GameEvent::AttackedBy {
            blow: Some(Blow::Hit(n)),
            ..
        } => *n == dmg,
        _ => e.name == "spell_cast_on_you" && e.text("dmg") == Some(&dmg.to_string()),
    }
}

// About a second: it reads every one of the fixture's spell and damage-shield lines through a
// registry built from the whole stock export.
#[test]
fn damage_lines() {
    let lines: Vec<Json> =
        common::read_gz_lines(&common::fixtures().join("damage-lines/lines.jsonl.gz"))
            .iter()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
    // kind -> (lines, right)
    let mut counts: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut bad: Vec<String> = Vec::new();
    let mut lost: BTreeMap<String, usize> = BTreeMap::new();
    let mut shield_strikes = 0;
    // how the own_spell lines read right read: SpellCast or SpellStrike
    let mut readings: BTreeMap<&str, usize> = BTreeMap::new();
    for l in &lines {
        let kind = str_of(l, "kind");
        if !matches!(
            kind,
            "own_spell"
                | "spell_on_you"
                | "room_spell"
                | "shield_you_sting"
                | "shield_stings_you"
                | "shield_room"
        ) {
            continue;
        }
        let line = str_of(l, "line");
        let spell = str_of(l, "spell");
        let dmg = l["dmg"].as_i64().unwrap();
        let evs = read(line);
        assert_eq!(evs.len(), 1, "{kind} {line:?}: {}", show(&evs));
        let e = &evs[0];
        let g = GameEvent::from_event(e);
        let target = none_if_empty(str_of(l, "target"));
        // the caster's text is, letter for letter, the room's (an amount `%d` in one, `%s` in
        // the other)
        let tpl = |i: usize| l["tpl"][i].as_str().unwrap_or_default().replace("%d", "%s");
        let strike = kind == "own_spell" && tpl(0) == tpl(2);
        let ok = match kind {
            "own_spell" if !l["hasnum"].as_bool().unwrap() => {
                // No amount to the caster: nothing to count, and not a failure.
                let c = counts.entry("own_spell, no amount".into()).or_default();
                c.0 += 1;
                c.1 += 1;
                continue;
            }
            "own_spell" => match &g {
                GameEvent::SpellCast { .. } if strike => false,
                GameEvent::SpellStrike { .. } if !strike => false,
                GameEvent::SpellCast {
                    spell: s,
                    target: t,
                    damage,
                } => s == spell && *t == target && *damage == dmg,
                GameEvent::SpellStrike {
                    spells,
                    target: t,
                    damage,
                } => spells.iter().any(|s| s == spell) && *t == target && *damage == dmg,
                _ => false,
            },
            "spell_on_you" => {
                !matches!(
                    g,
                    GameEvent::SpellCast { .. } | GameEvent::SpellStrike { .. }
                ) && (!l["hasnum"].as_bool().unwrap()
                    || !line.contains(&dmg.to_string())
                    || e.fields
                        .values()
                        .any(|v| v.as_str() == Some(&dmg.to_string())))
            }
            "room_spell" => {
                !matches!(g, GameEvent::SpellCast { .. })
                    && e.text("caster")
                        .is_none_or(|c| Some(c) != target.as_deref())
            }
            "shield_you_sting" => match &g {
                GameEvent::ShieldHit { target: t, damage } => {
                    Some(t.as_str()) == target.as_deref() && *damage == dmg
                }
                GameEvent::SpellStrike { .. }
                    if SHIELD_IS_A_STRIKE
                        .contains(&e.field("msgnum").and_then(|v| v.as_int()).unwrap_or(0)) =>
                {
                    shield_strikes += 1;
                    true
                }
                _ => false,
            },
            "shield_stings_you" => took(&g, e, dmg),
            "shield_room" => e.name != "unknown",
            _ => unreachable!(),
        };
        // never a blow, never left unread
        let ok = ok && !(kind == "own_spell" && (is_blow(&g, e) || e.name == "spell_cast_room"));
        let c = counts.entry(kind.to_owned()).or_default();
        c.0 += 1;
        if ok {
            c.1 += 1;
            if kind == "own_spell" {
                let r = if matches!(g, GameEvent::SpellStrike { .. }) {
                    "SpellStrike"
                } else {
                    "SpellCast"
                };
                *readings.entry(r).or_default() += 1;
            }
        } else if LOST_TO_BLOWS.contains(&spell) {
            *lost.entry(format!("{kind} {spell}")).or_default() += 1;
        } else {
            bad.push(format!(
                "{kind} {spell:?} {line:?}: {}",
                show(std::slice::from_ref(e))
            ));
        }
    }
    for (k, (n, ok)) in &counts {
        eprintln!("{k}: {ok} of {n}");
    }
    for (k, n) in &lost {
        eprintln!("lost to a blow: {k}: {n}");
    }
    eprintln!("own_spell read as: {readings:?}");
    assert_eq!(readings.get("SpellCast"), Some(&56));
    assert_eq!(readings.get("SpellStrike"), Some(&59));
    assert!(
        bad.is_empty(),
        "{} lines misread:\n{}",
        bad.len(),
        bad.join("\n")
    );
    // The counts this card reaches: a later card may raise them, never lower them unsaid.
    let got = |k: &str| counts.get(k).copied().unwrap_or_default();
    assert_eq!(got("own_spell"), (116, 115));
    assert_eq!(got("own_spell, no amount"), (27, 27));
    assert_eq!(got("spell_on_you"), (352, 352));
    assert_eq!(got("room_spell"), (143, 143));
    assert_eq!(got("shield_you_sting"), (9, 9));
    assert_eq!(got("shield_stings_you"), (9, 9));
    assert_eq!(got("shield_room"), (9, 9));
    assert_eq!(
        shield_strikes, 2,
        "shield texts that are a spell's strike too"
    );
    assert_eq!(
        lost,
        BTreeMap::from([("own_spell blizzard".to_owned(), 1)]),
        "spell lines lost to a blow"
    );
}

fn lines_of(file: &str) -> Vec<Json> {
    common::read_gz_lines(&common::fixtures().join("damage-lines").join(file))
        .iter()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

/// The one event of a line, typed.
fn typed(line: &str) -> (Event, GameEvent) {
    let evs = read(line);
    assert_eq!(evs.len(), 1, "{line:?}: {}", show(&evs));
    let g = GameEvent::from_event(&evs[0]);
    (evs[0].clone(), g)
}

/// Every monster's every hit text on the character is a blow on it by that monster, with the
/// amount (C-158): the seventeen named monsters of one word and the barmaid too.
#[test]
fn monster_blows() {
    let lines = lines_of("monster-blows.jsonl.gz");
    assert_eq!(lines.len(), 1553);
    let mut bad = Vec::new();
    for l in &lines {
        let line = str_of(l, "line");
        let (e, g) = typed(line);
        let ok = matches!(
            &g,
            GameEvent::AttackedBy { name, blow: Some(Blow::Hit(n)) }
                if name.eq_ignore_ascii_case(str_of(l, "mon")) && *n == l["dmg"].as_i64().unwrap()
        );
        if !ok {
            bad.push(format!("{line:?} ({}): {}", str_of(l, "src"), show(&[e])));
        }
    }
    assert!(
        bad.is_empty(),
        "{} blows misread:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// The character's own weapon hits, in all four forms, are `YouHit` on the fixture's target,
/// whatever the verb (of several words, or none: an item whose hit message is blank); its
/// openings name the fixture's target; its misses are misses (C-158).
#[test]
fn own_blows() {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut bad = Vec::new();
    let lines = lines_of("lines.jsonl.gz");
    for l in &lines {
        let kind = str_of(l, "kind");
        let target = str_of(l, "target");
        let dmg = l["dmg"].as_i64();
        let line = str_of(l, "line");
        let want_crit = kind.contains("crit");
        let want_bs = kind.contains("backstab");
        let ok = match kind {
            "own_hit" | "own_crit" | "own_backstab" | "own_crit_backstab" => matches!(
                typed(line).1,
                GameEvent::YouHit { target: t, damage, crit, backstab }
                    if t == target && Some(damage) == dmg && crit == want_crit && backstab == want_bs
            ),
            "own_opening" | "room_opening" => matches!(
                typed(line).1,
                GameEvent::Opening { target: Some(t), verb, damage, .. }
                    if t == target && verb == str_of(l, "verb") && Some(damage) == dmg
            ),
            "own_miss" | "own_dodged" => matches!(
                typed(line).1,
                GameEvent::YouMiss { target: t, dodged }
                    if t == target && dodged == (kind == "own_dodged")
            ),
            _ => continue,
        };
        *counts.entry(kind).or_default() += 1;
        if !ok {
            bad.push(format!("{kind} {line:?}: {}", show(&[typed(line).0])));
        }
    }
    assert!(
        bad.is_empty(),
        "{} lines misread:\n{}",
        bad.len(),
        bad.join("\n")
    );
    assert_eq!(
        counts,
        BTreeMap::from([
            ("own_backstab", 74),
            ("own_crit", 74),
            ("own_crit_backstab", 74),
            ("own_dodged", 21),
            ("own_hit", 74),
            ("own_miss", 21),
            ("own_opening", 74),
            ("room_opening", 74),
        ])
    );
}

/// Message 18 ("You cast %s on %s for %d damage!") is in a spell-casting monster's slot of the
/// spell kind, not a blow text: the line is the character's cast (C-158).
#[test]
fn message_18_on_a_spell_slot_is_a_cast() {
    let (e, g) = typed("You cast stonestrike on giant bat for 22 damage!");
    assert_eq!(e.name, "spell_cast_you");
    assert_eq!(
        g,
        GameEvent::SpellCast {
            spell: "stonestrike".into(),
            target: Some("giant bat".into()),
            damage: 22
        }
    );
    // and the target's text, a monster's cast on the character, is no blow on another
    let (e, _) = typed("Dark priest casts unholy force on you for 12 damage!");
    assert_eq!(e.name, "spell_cast_on_you");
}

/// A named monster of one word hitting the character is a blow on it; a player hitting
/// another player stays `other_hits` (C-158).
#[test]
fn thrag_smashes_you() {
    assert_eq!(
        typed("Thrag smashes you for 17 damage!").1,
        GameEvent::AttackedBy {
            name: "Thrag".into(),
            blow: Some(Blow::Hit(17))
        }
    );
    assert_eq!(
        typed("Thrag kicks you with a huge foot for 9 damage!").1,
        GameEvent::AttackedBy {
            name: "Thrag".into(),
            blow: Some(Blow::Hit(9))
        }
    );
    let (e, _) = typed("Thornwyn smashes Aldric for 17 damage!");
    assert_eq!(e.name, "other_hits");
    assert_eq!(e.text("who"), Some("Thornwyn"));
    assert_eq!(e.text("target"), Some("Aldric"));
}

/// An opening carries a verb of several words whole (C-158).
#[test]
fn an_opening_with_slice_and_dice() {
    assert_eq!(
        typed("You find an opening and slice and dice giant rat for 23 damage!").1,
        GameEvent::Opening {
            who: None,
            target: Some("giant rat".into()),
            verb: "slice and dice".into(),
            damage: 23
        }
    );
    assert_eq!(
        typed("Thornwyn finds an opening and slices and dices giant rat for 23 damage!").1,
        GameEvent::Opening {
            who: Some("Thornwyn".into()),
            target: Some("giant rat".into()),
            verb: "slices and dices".into(),
            damage: 23
        }
    );
}

/// The chakram's line is a hit with its amount, not a miss: the spell's text (spell 428), not
/// the miss verb "hurl your chakram at"; and the weapon's own hit verb is a hit (C-158).
#[test]
fn the_chakram_hits() {
    let (e, g) = typed("You hurl your chakram at giant rat, striking them for 9 damage!");
    assert!(
        !matches!(g, GameEvent::YouMiss { .. }),
        "{}",
        show(std::slice::from_ref(&e))
    );
    assert_eq!(
        g,
        GameEvent::SpellCast {
            spell: "chakram".into(),
            target: Some("giant rat".into()),
            damage: 9
        }
    );
    assert_eq!(
        typed("You hurl your chakram and strike giant rat for 9 damage!").1,
        GameEvent::YouHit {
            target: "giant rat".into(),
            damage: 9,
            crit: false,
            backstab: false
        }
    );
    // a plain miss is still one
    assert_eq!(
        typed("You hurl your chakram at giant rat!").1,
        GameEvent::YouMiss {
            target: "giant rat".into(),
            dodged: false
        }
    );
}

/// A player's backstab or critical hit on the character is `other_hits` with the player, the
/// backstab and the critical marked, not a blow by a monster named "Remik surprise": a
/// monster's text that opens with its name, above `other_hits` since C-158, has the same shape.
#[test]
fn a_players_backstab_on_you_is_other_hits() {
    for (line, crit) in [
        ("Remik surprise slashes you for 400 damage!", false),
        (
            "Remik critically surprise slashes you for 400 damage!",
            true,
        ),
    ] {
        let (e, g) = typed(line);
        assert_eq!(
            e.name,
            "other_hits",
            "{line:?}: {}",
            show(std::slice::from_ref(&e))
        );
        assert_eq!(e.text("who"), Some("Remik"), "{line:?}");
        assert_eq!(e.text("surprise"), Some("surprise"), "{line:?}");
        assert_eq!(
            e.text("crit").is_some_and(|c| !c.is_empty()),
            crit,
            "{line:?}"
        );
        assert_eq!(e.text("verb"), Some("slashes"), "{line:?}");
        assert_eq!(e.text("target"), Some("you"), "{line:?}");
        assert_eq!(e.text("dmg"), Some("400"), "{line:?}");
        assert!(
            !matches!(g, GameEvent::AttackedBy { .. }),
            "{line:?}: {g:?}"
        );
    }
    // a critical hit alone too (by a verb no monster's own critical text has: "%s critically
    // slashes you ..." is the monster Sylk's)
    let (e, _) = typed("Remik critically smashes you for 40 damage!");
    assert_eq!(e.name, "other_hits");
    assert_eq!(e.text("who"), Some("Remik"));
    assert_eq!(e.text("crit"), Some("critically"));
}

/// A heal's amount is no damage (C-158): the caster's line is the character's cast, and the
/// target's text carries an `amount`, not a `dmg`.
#[test]
fn a_heal_is_a_cast_with_an_amount() {
    let (e, g) = typed("You cast minor healing on Aldric, healing 5 damage!");
    assert_eq!(
        g,
        GameEvent::YouCast {
            spell: "minor healing".into()
        },
        "{}",
        show(&[e])
    );
    let (e, _) = typed("Aldric casts healing rain on you, healing 5 damage!");
    assert_eq!(
        e.text("amount"),
        Some("5"),
        "{}",
        show(std::slice::from_ref(&e))
    );
    assert_eq!(e.text("dmg"), None, "{}", show(std::slice::from_ref(&e)));
}
