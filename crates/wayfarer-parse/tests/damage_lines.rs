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

/// Spells whose lines a monster's blow text takes before the spell's own, left to C-158: a
/// spell-casting monster's attack slot is read as a blow, so its spell message's texts are
/// blow texts at a better priority than the spell's (the bard songs, message 8502; vampiric
/// touch, 17; swarm's "You cast swarm on the room ...", 18, which names "the room" as the
/// target; blizzard's, a monster's "%s smashes %s" blow, 8472). And the chakram, whose verb
/// of several words an opening does not know yet (C-158, too).
const LOST_TO_BLOWS: &[&str] = &[
    "blizzard",
    "chakram",
    "song of blasting",
    "song of discord",
    "song of draining",
    "song of pain",
    "song of sonic blast",
    "swarm",
    "vampiric touch",
];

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

/// A blow, by its typed reading: a spell-casting monster's slot message 18 ("You cast %s on
/// %s for %d damage!") is a blow text, but its typed reading is the character's `SpellCast`.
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
        eprintln!("lost to a blow (C-158): {k}: {n}");
    }
    eprintln!("own_spell read as: {readings:?}");
    assert_eq!(readings.get("SpellCast"), Some(&48));
    assert_eq!(readings.get("SpellStrike"), Some(&59));
    assert!(
        bad.is_empty(),
        "{} lines misread:\n{}",
        bad.len(),
        bad.join("\n")
    );
    // The counts this card reaches: a later card may raise them, never lower them unsaid.
    let got = |k: &str| counts.get(k).copied().unwrap_or_default();
    assert_eq!(got("own_spell"), (116, 107));
    assert_eq!(got("own_spell, no amount"), (27, 27));
    assert_eq!(got("spell_on_you"), (352, 347));
    assert_eq!(got("room_spell"), (143, 143));
    assert_eq!(got("shield_you_sting"), (9, 9));
    assert_eq!(got("shield_stings_you"), (9, 9));
    assert_eq!(got("shield_room"), (9, 9));
    assert_eq!(
        shield_strikes, 2,
        "shield texts that are a spell's strike too"
    );
    assert_eq!(
        lost.values().sum::<usize>(),
        14,
        "lines left to C-158: {lost:?}"
    );
}
