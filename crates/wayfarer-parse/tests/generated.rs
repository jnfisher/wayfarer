//! Generated-pattern parity: the registry built from the world export is the one `patterns.py`
//! builds (`tests/fixtures/parse-golden/registry.jsonl.gz`), pattern for pattern: the same role,
//! category, priority, specificity, index key and regex, in the same order (but for the texts
//! of the monsters' attack slots that are not melee, C-158); and each generated regex reads its
//! own game text as Python's does.

mod common;

use std::collections::{HashMap, HashSet};

use serde_json::Value as Json;
use wayfarer_parse::{GameTexts, Pattern};

// Over a second (about two in a debug build): it compiles every one of the 6,886 regexes,
// which the parser otherwise compiles only when a line first needs one.
#[test]
fn registry_matches_the_prototype() {
    let reg = common::registry();
    let want: Vec<Json> =
        common::read_gz_lines(&common::fixtures().join("parse-golden/registry.jsonl.gz"))
            .iter()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
    // Quicksilver 1.20's lines are wayfarer's own, after the prototype's (C-063).
    let got: Vec<&Pattern> = reg
        .patterns()
        .iter()
        .filter(|p| p.rules.is_none() && !p.own)
        .collect();
    assert_eq!(got.len(), want.len());

    // The texts of the monsters' attack slots that are not melee (kind 2, and 229 in a few
    // records): the prototype read them as blow texts, so it registered each where such a slot
    // first named it; wayfarer reads only the melee slots' (C-158), so a text one names too sits
    // where that slot first names it. These are compared as a set; the rest in order.
    let texts = GameTexts::from_export(common::fixtures().join("world")).unwrap();
    let msg: HashMap<i32, &[String; 3]> = texts
        .messages
        .iter()
        .map(|m| (m.number, &m.texts))
        .collect();
    let slot_texts: HashSet<&str> = texts
        .monsters
        .iter()
        .flat_map(|m| &m.attacks)
        .filter(|a| a.kind > 1)
        .flat_map(|a| [a.hit_msg, a.defend_msg, a.miss_msg])
        .filter_map(|n| msg.get(&n))
        .flat_map(|t| t.iter())
        .map(|t| t.trim_end())
        .collect();
    let in_slot = |t: Option<&str>| t.is_some_and(|t| slot_texts.contains(t));
    let (want_set, want_seq): (Vec<&Json>, Vec<&Json>) =
        want.iter().partition(|w| in_slot(w["text"].as_str()));
    let (got_set, got_seq): (Vec<&Pattern>, Vec<&Pattern>) = got
        .into_iter()
        .partition(|p| in_slot(p.template.as_deref()));
    assert_eq!(got_seq.len(), want_seq.len());
    let mut pairs: Vec<(&Pattern, &Json)> = got_seq.into_iter().zip(want_seq).collect();
    // the set: by text, role and message, with the roles C-158 changed (`MOVED`)
    let key = |t: &str, n: &str, m: i64| format!("{t}\u{0}{n}\u{0}{m}");
    let mut by_key: HashMap<String, &Json> = want_set
        .iter()
        .map(|w| {
            let (t, n, m) = (
                w["text"].as_str().unwrap(),
                w["name"].as_str().unwrap(),
                w["msgnum"].as_i64().unwrap(),
            );
            match MOVED.iter().find(|x| (x.0, x.1, x.2) == (t, n, m)) {
                Some(x) => (key(t, x.3, x.4), *w),
                None => (key(t, n, m), *w),
            }
        })
        .collect();
    let mut moved = 0;
    for p in got_set {
        let (t, m) = (p.template.as_deref().unwrap(), i64::from(p.msgnum.unwrap()));
        let w = by_key
            .remove(&key(t, &p.name, m))
            .unwrap_or_else(|| panic!("{} {t:?} ({m}): not the prototype's", p.name));
        if w["name"] != p.name.as_str() {
            // a role C-158 changed: the regex is the new role's
            moved += 1;
            assert!(p.regex().is_some(), "{t:?}: does not compile");
            continue;
        }
        pairs.push((p, w));
    }
    assert!(
        by_key.is_empty(),
        "the prototype's, not ours: {:?}",
        by_key.keys()
    );
    assert_eq!(moved, MOVED.len(), "the texts whose role C-158 changed");

    let mut generated = moved;
    // (the prototype's role, ours) -> texts
    let mut respelled: std::collections::BTreeMap<(String, String), usize> = Default::default();
    for (p, w) in pairs {
        let what = format!("pattern {} ({} {:?})", w["order"], w["name"], w["text"]);
        assert_eq!(p.cat, w["cat"].as_str().unwrap(), "{what}");
        // a monster's blow on the character goes above `other_hits` (C-158)
        let prio = match (p.name.as_str(), w["prio"].as_i64().unwrap()) {
            ("mon_hits_you", 55) => 51,
            (_, prio) => prio,
        };
        assert_eq!(p.prio as i64, prio, "{what}");
        assert_eq!(p.key.as_deref(), w["key"].as_str(), "{what}");
        // wayfarer's own reading of a spell's texts (C-157): by their place (caster, target,
        // room), filled by the spell's flags, where the prototype read them by their wording;
        // a caster's text that is the room's too is `spell_strike`. The text, its message, its
        // priority and its index key are the prototype's; the role and the regex's group names
        // may not be. (C-157's pull request lists them.)
        if p.cat == "spell"
            && p.template.is_some()
            && (p.name != w["name"].as_str().unwrap() || p.source != w["rx"].as_str().unwrap())
        {
            *respelled
                .entry((w["name"].as_str().unwrap().to_owned(), p.name.clone()))
                .or_default() += 1;
            assert_eq!(p.template.as_deref(), w["text"].as_str(), "{what}");
            assert_eq!(p.msgnum.map(i64::from), w["msgnum"].as_i64(), "{what}");
            assert!(
                p.regex().is_some(),
                "{what}: does not compile: {}",
                p.source
            );
            generated += 1;
            continue;
        }
        assert_eq!(p.name, w["name"].as_str().unwrap(), "{what}");
        assert_eq!(p.spec as u64, w["spec"].as_u64().unwrap(), "{what}");
        assert!(
            p.regex().is_some(),
            "{what}: does not compile: {}",
            p.source
        );
        // C-158: a miss names no amount.
        let rx = match p.name.as_str() {
            "you_miss" => w["rx"]
                .as_str()
                .unwrap()
                .replace("(?P<target>.+?)!", r"(?P<target>\D+?)!"),
            _ => w["rx"].as_str().unwrap().to_owned(),
        };
        if p.source != rx {
            // The weapon-verb alternations list equally long verbs in Python's set order,
            // which changes from run to run: compare those as sets of alternatives (the text
            // around the verb group, the verbs sorted). C-158 adds a verb of no letters, last:
            // the blank hit and miss texts' (message 1).
            let alts = |s: &str, ours: bool| {
                let (head, rest) = s.split_once("(?P<verb>").unwrap();
                let (verbs, tail) = rest.split_once(')').unwrap();
                let mut v: Vec<&str> = verbs.split('|').collect();
                if ours {
                    assert_eq!(v.pop(), Some(""), "{what}: the verb of no letters, last");
                }
                v.sort_unstable();
                (head.to_owned(), v.join("|"), tail.to_owned())
            };
            assert!(
                p.template.is_none() && p.source.contains("(?P<verb>"),
                "{what}: {} != {rx}",
                p.source
            );
            assert_eq!(alts(&p.source, true), alts(&rx, false), "{what}");
        }
        if w["generated"].as_bool().unwrap() {
            generated += 1;
            assert_eq!(p.template.as_deref(), w["text"].as_str(), "{what}");
            assert_eq!(p.msgnum.map(i64::from), w["msgnum"].as_i64(), "{what}");
            let text = p.template.as_deref().unwrap();
            let own = p.fullmatch(text).map(|c| {
                let mut f = serde_json::Map::new();
                for name in p.regex().unwrap().capture_names().flatten() {
                    if let Some(m) = c.name(name) {
                        f.insert(name.to_owned(), Json::String(m.as_str().to_owned()));
                    }
                }
                Json::Object(f)
            });
            assert_eq!(
                own.as_ref().unwrap_or(&Json::Null),
                &w["self_match"],
                "{what}: its own text"
            );
        }
    }
    assert_eq!(generated, 6443);
    let respelled: Vec<(&str, &str, usize)> = respelled
        .iter()
        .map(|((a, b), n)| (a.as_str(), b.as_str(), *n))
        .collect();
    eprintln!("spell texts read by place: {respelled:?}");
    assert_eq!(
        respelled, RESPELLED,
        "the spell texts whose reading C-157 changed"
    );
}

/// The texts whose role C-158 changed by reading only a monster's melee attack slots (kind 1)
/// for blow texts: (text, the prototype's role, its message, wayfarer's role, its message). A
/// text in a slot of the spell kind is read as its spell reads it (17, 18, 20, 8441, 8502:
/// another spell's message has it too), as the melee slot that has it reads it (8295, 8308), or
/// as a plain game message (1209, 1545, 8442: the monster's spell prints its own).
const MOVED: &[(&str, &str, i64, &str, i64)] = &[
    (
        "You cast %s on %s!",
        "mon_hits_you",
        17,
        "spell_cast_you",
        7,
    ),
    (
        "%s casts a spell on you!",
        "mon_hits_other",
        17,
        "spell_cast_on_you",
        16,
    ),
    (
        "You cast %s on %s for %d damage!",
        "mon_hits_you",
        18,
        "spell_cast_you",
        20,
    ),
    (
        "%s casts %s on you for %d damage!",
        "mon_hits_other",
        18,
        "spell_cast_on_you",
        14,
    ),
    (
        "The %s casts %s on you! You feel unlucky!",
        "mon_hits_you",
        8441,
        "wccmsg",
        8441,
    ),
    (
        "The %s casts %s on %s!",
        "mon_hits_other",
        8441,
        "spell_cast_room",
        201,
    ),
    (
        "You sing the %s to %s!",
        "mon_deflect_you",
        8502,
        "spell_cast_you",
        8507,
    ),
    (
        "%s sings the %s to you!",
        "mon_deflect_other",
        8502,
        "spell_cast_on_you",
        8507,
    ),
    (
        "%s sings the %s to %s!",
        "mon_dodge_you",
        8502,
        "spell_cast_room",
        8507,
    ),
    (
        "The %s breathes fire on you for %d damage!",
        "mon_hits_you",
        8442,
        "wccmsg",
        8442,
    ),
    (
        "The %s breathes fire on %s for %s damage!",
        "mon_hits_other",
        8442,
        "wccmsg",
        8442,
    ),
    (
        "The %s skewers you and slams you down for %d damage!",
        "mon_hits_you",
        1209,
        "wccmsg",
        1209,
    ),
    (
        "The %s skewers %s, who is slammed into the ground for %s damage!",
        "mon_hits_other",
        1209,
        "wccmsg",
        1209,
    ),
    (
        "The %s sprays you with a cloud of spores for %d damage!",
        "mon_hits_you",
        1545,
        "wccmsg",
        1545,
    ),
    (
        "The %s sprays %s with a cloud of spores for %s damage!",
        "mon_hits_other",
        1545,
        "wccmsg",
        1545,
    ),
    (
        "The %s %sclaws at %s, %sbut %s dodges out of the way!",
        "mon_deflect_you",
        8295,
        "mon_dodge_other",
        8295,
    ),
    (
        "The %s %sswipes at %s with its %sclaws!",
        "mon_dodge_you",
        8295,
        "mon_miss_other",
        8295,
    ),
    (
        "The %s %sclaws at %s, but %s armour deflects the blow!",
        "mon_miss_you",
        8308,
        "mon_deflect_other",
        8308,
    ),
];

/// The spell texts read by their place that the prototype read otherwise (C-157): its role,
/// ours, how many texts. A same-role entry is a text whose groups are named by the spell's
/// flags now (`SPF_ALTMSG`: the target, not a caster), or, since C-158, whose amount is not
/// damage (a heal's: `amount`, not `dmg`; two on the target, five the caster's).
const RESPELLED: &[(&str, &str, usize)] = &[
    ("spell_cast_on_you", "spell_cast_on_you", 3),
    ("spell_cast_on_you", "spell_cast_room", 1),
    ("spell_cast_on_you", "spell_cast_you", 79),
    ("spell_cast_on_you", "spell_strike", 2),
    ("spell_cast_room", "spell_cast_on_you", 82),
    ("spell_cast_room", "spell_cast_room", 89),
    ("spell_cast_room", "spell_cast_you", 40),
    ("spell_cast_room", "spell_strike", 155),
    ("spell_cast_you", "spell_cast_on_you", 47),
    ("spell_cast_you", "spell_cast_room", 3),
    ("spell_cast_you", "spell_cast_you", 9),
    ("spell_cast_you", "spell_strike", 1),
];

#[test]
fn static_examples_match_their_own_pattern() {
    // As `patterns.selftest`: an example may be taken by a more specific pattern of another
    // category, never by a less specific one or by nothing.
    let reg = common::registry();
    let mut bad = Vec::new();
    for own in reg.patterns().iter().filter(|p| p.template.is_none()) {
        if own.example.is_empty() || own.example.contains("...") || own.seen == "I" {
            continue;
        }
        match reg.match_line(own.example.trim()) {
            None => bad.push(format!("{}: nothing for {:?}", own.name, own.example)),
            Some((p, _)) if p.name != own.name && p.prio >= own.prio && p.cat != own.cat => {
                bad.push(format!("{}: {} for {:?}", own.name, p.name, own.example))
            }
            Some(_) => {}
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
    for t in reg.table_rows() {
        assert!(
            t.fullmatch(t.example.trim()).is_some(),
            "{} {:?}",
            t.name,
            t.example
        );
    }
}
