//! Whose cast it was (C-159, docs/brain.md "Combat numbers"): a strike that names nobody is the
//! character's only after its own start, its hit with a weapon that casts, or its own chain; a
//! chain is one cast; a weapon's spell and a shield are sources of their own; damage is kept by
//! element. Each test is a short scripted fight: the game's lines read by the parser on the
//! stock world's texts, fed to the combat numbers as the session feeds them.
//!
//! Each test process loads the world pack once (`game::world`, about half a second alone, more
//! beside the rest of the suite); the scripts themselves take milliseconds.

mod game;

use std::time::Duration;

use game::*;
use tokio::time::Instant;
use wayfarer_brain::combat_stats::{CombatTally, KnownSpell};
use wayfarer_parse::Parser;
use wayfarer_parse::typed::GameEvent;
use wayfarer_proto::{AttackRow, CombatStats, ElementDamage};

const RAT: &str = "giant rat";
/// Element numbers (`kb/spells.md`).
const COLD: u8 = 0;
const FIRE: u8 = 1;
const STONE: u8 = 2;
const LIGHTNING: u8 = 3;

struct Script {
    tally: CombatTally,
    parser: Parser,
    now: Instant,
}

impl Script {
    /// A character that knows `spells` (short, name, mana), its `spells` screen.
    fn new(spells: &[(&str, &str, i64)]) -> Script {
        let w = world();
        let mut tally = CombatTally::load(None, 0);
        tally.know_spells(
            spells
                .iter()
                .map(|(short, name, mana)| KnownSpell {
                    short: (*short).to_owned(),
                    name: (*name).to_owned(),
                    mana: *mana,
                    attack: true,
                })
                .collect(),
        );
        tally.know_strikes(w.atlas.as_ref().unwrap().spells.strikes());
        Script {
            tally,
            parser: Parser::new(w.registry.clone()),
            now: Instant::now(),
        }
    }

    /// The game's line, read and counted as the session counts it: the monster it names is its
    /// foe.
    fn line(&mut self, text: &str) -> Vec<GameEvent> {
        let mut evs = self.parser.feed(&format!("{text}\r\n"));
        evs.extend(self.parser.finish());
        let mut typed = Vec::new();
        for ev in evs {
            let g = GameEvent::from_event(&ev);
            let foe = match &g {
                GameEvent::YouHit { target, .. } => Some(target.clone()),
                GameEvent::SpellCast { target, .. } | GameEvent::SpellStrike { target, .. } => {
                    target.clone()
                }
                GameEvent::ShieldHit { target, .. } => Some(target.clone()),
                GameEvent::AttackedBy { name, .. } => Some(name.clone()),
                _ => None,
            }
            .map(|n| n.to_lowercase());
            self.tally.event(&g, true, self.now);
            self.tally.foe_event(&g, foe.as_deref(), self.now);
            if matches!(g, GameEvent::MonsterDeath { .. }) {
                self.tally.kill();
            }
            typed.push(g);
        }
        typed
    }

    /// The next round, 5 s on.
    fn round(&mut self) {
        self.now += Duration::from_secs(5);
    }

    fn wire(&mut self) -> CombatStats {
        self.tally
            .close_round_if_due(self.now + Duration::from_secs(60));
        self.tally.to_wire().expect("something was counted")
    }
}

fn row<'a>(w: &'a CombatStats, kind: &str, name: Option<&str>) -> &'a AttackRow {
    w.attacks
        .iter()
        .find(|r| r.kind == kind && r.name.as_deref() == name)
        .unwrap_or_else(|| panic!("no {kind} {name:?} row in {:#?}", w.attacks))
}

fn el(element: u8, damage: i64) -> ElementDamage {
    ElementDamage { element, damage }
}

#[test]
fn the_lines_read_as_the_card_says() {
    let mut s = Script::new(&[]);
    let start = s.line("You raise your hands and utter a word of power!");
    assert!(
        matches!(&start[..], [GameEvent::SpellStart { spells }] if spells.iter().any(|n| n == "forked lightning")),
        "{start:?}"
    );
    let strike = s.line("Forked lightning streaks out and fries giant rat for 31 damage!");
    assert!(
        matches!(&strike[..], [GameEvent::SpellStrike { .. }]),
        "{strike:?}"
    );
    // A party member's start of the same spell: somebody else's.
    let other = s.line("Riley raises a hand and utters a word of power!");
    assert!(
        matches!(&other[..], [GameEvent::Other(e)] if e.name == "spell_start_other"),
        "{other:?}"
    );
}

#[test]
fn forked_lightning_is_two_casts_of_two_lines() {
    let mut s = Script::new(&[("fork", "forked lightning", 10)]);
    for dmg in [31, 27] {
        s.line("You raise your hands and utter a word of power!");
        s.line(&format!(
            "Forked lightning streaks out and fries giant rat for {dmg} damage!"
        ));
    }
    let w = s.wire();
    let fork = row(&w, "cast", Some("forked lightning"));
    assert_eq!((fork.casts, fork.lines, fork.hits), (2, 2, 2));
    assert_eq!(fork.mana, 20, "its mana twice");
    assert_eq!(fork.elements, [el(LIGHTNING, 58)]);
    assert_eq!(w.elements, [el(LIGHTNING, 58)]);
    let rat = w.monsters.iter().find(|m| m.name == RAT).unwrap();
    assert_eq!(
        (rat.dealt, &rat.elements[..]),
        (58, &[el(LIGHTNING, 58)][..])
    );
}

/// Elemental fury's lines in the order a live log shows them (2026-12-17): the start, stone,
/// lightning, fire; the fourth, ice, is from the server's source (in the log every monster was
/// dead by the third). Each link after the first comes after a fresh prompt, 5 mana lower.
const FURY: [&str; 4] = [
    "Shards of stone slice giant rat for {} damage!",
    "Lightning strikes giant rat for {} damage!",
    "Fire burns giant rat for {} damage!",
    "Ice freezes giant rat for {} damage!",
];

/// One round of elemental fury as the game prints it: the start and the first link together,
/// then each further link after a prompt, `mana` before the round, 5 a link.
fn fury_round(s: &mut Script, links: usize, dmg: i64, mana: i64) {
    s.line(&format!(
        "[HP=40/MA={mana}]:You summon the power of the elements!"
    ));
    for (i, l) in FURY[..links].iter().enumerate() {
        let l = l.replace("{}", &dmg.to_string());
        if i == 0 {
            s.line(&l);
        } else {
            let left = mana - 5 * i64::try_from(i).unwrap();
            s.line(&format!("[HP=40/MA={left}]:{l}"));
        }
    }
}

#[test]
fn elemental_fury_is_one_cast_with_a_line_per_link() {
    let mut s = Script::new(&[("fury", "elemental fury", 5)]);
    fury_round(&mut s, 4, 10, 100);
    s.round();
    fury_round(&mut s, 4, 10, 80);
    let w = s.wire();
    // One row: the links are lines of the cast that started them, never rows of their own.
    let spells: Vec<_> = w.attacks.iter().filter(|r| r.kind == "cast").collect();
    assert_eq!(spells.len(), 1, "{spells:#?}");
    let fury = row(&w, "cast", Some("elemental fury"));
    assert_eq!((fury.casts, fury.lines), (2, 8));
    // 5 mana for each of the eight links (each has its own cost in the record).
    assert_eq!(fury.mana, 40);
    let mut by = fury.elements.clone();
    by.sort_by_key(|e| e.element);
    assert_eq!(
        by,
        [el(COLD, 20), el(FIRE, 20), el(STONE, 20), el(LIGHTNING, 20)]
    );
    assert_eq!(w.round.as_ref().unwrap().count, 2);
}

#[test]
fn a_fury_round_cut_short_by_the_death_has_two_lines_and_is_a_spell_kill() {
    let mut s = Script::new(&[("fury", "elemental fury", 5)]);
    // As in the live log: stone and lightning, the death, and no fire or ice.
    fury_round(&mut s, 2, 12, 100);
    s.line("[HP=40/MA=90]:The giant rat falls to the ground with a tortured squeak.");
    let w = s.wire();
    let fury = row(&w, "cast", Some("elemental fury"));
    assert_eq!((fury.casts, fury.lines), (1, 2));
    // The links that never came are not charged.
    assert_eq!(fury.mana, 10);
    assert_eq!((w.kills, w.spell_kills), (1, 1));
    // The next round's start begins a new cast, the chain's leftover links forgotten; this one
    // ends on fire, the most the live log shows.
    s.round();
    fury_round(&mut s, 3, 12, 90);
    s.line("[HP=40/MA=75]:The giant rat falls to the ground with a tortured squeak.");
    let w = s.wire();
    let fury = row(&w, "cast", Some("elemental fury"));
    assert_eq!((fury.casts, fury.lines), (2, 5));
    assert_eq!(fury.mana, 25);
    assert_eq!((w.kills, w.spell_kills), (2, 2));
}

#[test]
fn a_failed_fury_then_one_that_lands_in_the_same_round() {
    // The live log's round: the casting roll fails (2 mana, half of 5, no lines), then the next
    // try lands with its three lines.
    let mut s = Script::new(&[("fury", "elemental fury", 5)]);
    s.line("You attempt to cast elemental fury, but fail.");
    fury_round(&mut s, 3, 20, 98);
    let w = s.wire();
    let fury = row(&w, "cast", Some("elemental fury"));
    assert_eq!(
        (fury.tries, fury.hits, fury.resisted, fury.casts, fury.lines),
        (2, 1, 1, 1, 3)
    );
    assert_eq!(fury.mana, 2 + 15);
    assert_eq!(w.cast_misses, 1);
    let mut by = fury.elements.clone();
    by.sort_by_key(|e| e.element);
    assert_eq!(by, [el(FIRE, 20), el(STONE, 20), el(LIGHTNING, 20)]);
}

#[test]
fn a_fireball_into_a_room_of_four_is_one_cast_seen_by_four() {
    let mut s = Script::new(&[("fbal", "fireball", 34)]);
    s.tally.present(4);
    s.line("The fireball explodes, causing 40 damage!");
    assert_eq!(s.tally.take_cast(), Some(("fireball".to_owned(), false)));
    let w = s.wire();
    let fb = row(&w, "cast", Some("fireball"));
    assert_eq!((fb.casts, fb.lines, fb.area_seen), (1, 1, 4));
    // The amount seen, never the estimate.
    assert_eq!((fb.min, fb.max), (40, 40));
    assert_eq!(w.round.as_ref().unwrap().max, 40);
    assert_eq!(fb.elements, [el(FIRE, 40)]);
}

#[test]
fn a_strike_after_another_players_blow_is_not_counted() {
    let mut s = Script::new(&[("fork", "forked lightning", 10)]);
    s.line("You smack giant rat for 4 damage!");
    // No start of ours at all.
    s.line("Thornwyn whaps giant rat for 4 damage!");
    s.line("Forked lightning streaks out and fries giant rat for 31 damage!");
    // Ours started, but another's blow came between.
    s.round();
    s.line("You raise your hands and utter a word of power!");
    s.line("Thornwyn whaps giant rat for 4 damage!");
    s.line("Forked lightning streaks out and fries giant rat for 33 damage!");
    // A party member's own start of it.
    s.round();
    s.line("You raise your hands and utter a word of power!");
    s.line("Riley raises a hand and utters a word of power!");
    s.line("Forked lightning streaks out and fries giant rat for 35 damage!");
    let w = s.wire();
    assert!(
        w.attacks.iter().all(|r| r.kind == "swing"),
        "{:#?}",
        w.attacks
    );
    assert!(w.elements.is_empty());
    let rat = w.monsters.iter().find(|m| m.name == RAT).unwrap();
    assert_eq!(rat.dealt, 4);
}

#[test]
fn a_start_of_a_spell_it_does_not_know_is_not_its_own() {
    let mut s = Script::new(&[("fork", "forked lightning", 10)]);
    // Elemental fury's start, by a druid in the room whose start reads as ours: not on this
    // character's `spells` screen, so nobody of ours (a monster's or an item's start likewise).
    let start = s.line("You summon the power of the elements!");
    assert!(matches!(&start[..], [GameEvent::SpellStart { .. }]));
    s.line("Shards of stone slice giant rat for 20 damage!");
    assert!(s.tally.to_wire().is_none(), "{:#?}", s.tally.to_wire());
}

#[test]
fn a_weapon_that_casts_has_a_proc_row_and_a_plain_sword_none() {
    let mut s = Script::new(&[]);
    s.tally.wield(Some("golden broadsword"));
    s.line("You smack giant rat for 4 damage!");
    s.line("Lightning strikes giant rat for 12 damage!");
    let w = s.wire();
    assert_eq!(row(&w, "swing", None).hits, 1);
    let proc = row(&w, "proc", Some("golden broadsword: lightning hits"));
    assert_eq!((proc.tries, proc.hits, proc.lines, proc.mana), (1, 1, 1, 0));
    assert_eq!(proc.elements, [el(LIGHTNING, 12)]);
    // Not a cast.
    assert!(w.attacks.iter().all(|r| r.kind != "cast"));
    assert!(w.rows.iter().all(|r| r.kind != "cast"));

    let mut s = Script::new(&[]);
    s.tally.wield(Some("shortsword"));
    s.line("You smack giant rat for 4 damage!");
    s.line("Lightning strikes giant rat for 12 damage!");
    let w = s.wire();
    let kinds: Vec<_> = w.attacks.iter().map(|r| r.kind.as_str()).collect();
    assert_eq!(kinds, ["swing"]);
}

#[test]
fn a_monsters_spell_on_the_character_is_damage_taken_by_element() {
    let mut s = Script::new(&[]);
    s.line("You smack giant rat for 4 damage!");
    let on_you = s.line("A tower of flame engulfs you for 14 damage!");
    assert!(
        matches!(&on_you[..], [GameEvent::Other(e)] if e.name == "spell_cast_on_you"),
        "{on_you:?}"
    );
    let w = s.wire();
    let taken = w.taken.as_ref().unwrap();
    assert_eq!((taken.spell_hits, taken.spell_damage), (1, 14));
    assert_eq!(taken.elements, [el(FIRE, 14)]);
    // From the monster in the fight.
    let rat = w.monsters.iter().find(|m| m.name == RAT).unwrap();
    assert_eq!(rat.taken, 14);
    let kinds: Vec<_> = w.attacks.iter().map(|r| r.kind.as_str()).collect();
    assert_eq!(kinds, ["swing"], "no cast row");
}

#[test]
fn a_shields_line_is_a_shield_row() {
    let mut s = Script::new(&[]);
    s.line("The giant rat bites you for 2 damage!");
    let hit = s.line("The collar spikes stab giant rat for 9 damage!");
    assert!(matches!(&hit[..], [GameEvent::ShieldHit { .. }]), "{hit:?}");
    // A shield whose text is also a weapon's spell's (sunsword): after a blow on the
    // character, with no hit of a sunsword's of its own.
    s.line("The giant rat bites you for 3 damage!");
    s.line("giant rat is scorched for 6 damage!");
    let w = s.wire();
    let shield = row(&w, "shield", None);
    assert_eq!((shield.hits, shield.min, shield.max), (2, 6, 9));
    assert_eq!(shield.mana, 0);
    assert_eq!(w.spell_kills, 0);
    // The same text after its own hit with a sunsword is the sword's.
    let mut s = Script::new(&[]);
    s.tally.wield(Some("sunsword"));
    s.line("You smack giant rat for 4 damage!");
    s.line("giant rat is scorched for 6 damage!");
    let w = s.wire();
    assert_eq!(
        row(&w, "proc", Some("sunsword: sunsword")).elements,
        [el(FIRE, 6)]
    );
}

#[test]
fn a_party_members_shield_line_is_not_ours() {
    // The same text to the owner and the room, with no blow on the character before it.
    let mut s = Script::new(&[]);
    s.line("You smack giant rat for 4 damage!");
    let hit = s.line("The collar spikes stab giant rat for 9 damage!");
    assert!(matches!(&hit[..], [GameEvent::ShieldHit { .. }]), "{hit:?}");
    let w = s.wire();
    assert!(
        w.attacks.iter().all(|r| r.kind != "shield"),
        "{:#?}",
        w.attacks
    );
    let rat = w.monsters.iter().find(|m| m.name == RAT).unwrap();
    assert_eq!(rat.dealt, 4);
}

#[test]
fn a_shield_answers_only_the_line_straight_after_the_blow() {
    // A blow on the character, a party member's blow, then the party member's sunsword: the
    // shield text comes, but not straight after the blow.
    let mut s = Script::new(&[]);
    s.line("You smack giant rat for 4 damage!");
    s.line("The giant rat bites you for 3 damage!");
    let other = s.line("Thornwyn whaps giant rat for 4 damage!");
    assert!(!other.is_empty(), "the party member's blow is a line read");
    s.line("giant rat is scorched for 6 damage!");
    // And a shield's own line after another's act.
    s.line("The giant rat bites you for 3 damage!");
    s.line("Thornwyn whaps giant rat for 4 damage!");
    s.line("The collar spikes stab giant rat for 9 damage!");
    let w = s.wire();
    let kinds: Vec<_> = w.attacks.iter().map(|r| r.kind.as_str()).collect();
    assert_eq!(kinds, ["swing"]);
    let rat = w.monsters.iter().find(|m| m.name == RAT).unwrap();
    assert_eq!(rat.dealt, 4);
}

#[test]
fn a_spell_on_the_character_long_after_a_fight_is_no_old_monsters() {
    let mut s = Script::new(&[]);
    s.line("You smack giant rat for 4 damage!");
    s.now += Duration::from_secs(120);
    s.line("A tower of flame engulfs you for 14 damage!");
    let w = s.wire();
    let taken = w.taken.as_ref().unwrap();
    assert_eq!((taken.spell_hits, taken.spell_damage), (1, 14));
    let rat = w.monsters.iter().find(|m| m.name == RAT).unwrap();
    assert_eq!(rat.taken, 0);
}

/// A tally the store kept before this card: no links, elements or area figures.
const BEFORE: &str = r#"{"since":1000,"hit":{"count":1,"min":4,"max":4,"sum":4},"crit":{"count":0,"min":0,"max":0,"sum":0},"backstab":{"count":0,"min":0,"max":0,"sum":0},"backstab_crits":0,"backstab_tries":0,"glances":0,"misses":0,"dodged":0,"cast":{"count":2,"min":20,"max":30,"sum":50},"cast_misses":1,"round":{"count":2,"min":24,"max":30,"sum":54},"kills":1,"flees":0,"lowest_hp":null,"lowest_mana":null,"attacks":{"swing":{"hits":1,"crits":0,"misses":0,"dodged":0,"glances":0,"resisted":0,"damage":{"count":1,"min":4,"max":4,"sum":4},"hist":{"4":1},"mana":0},"cast:god's wrath":{"hits":2,"crits":0,"misses":0,"dodged":0,"glances":0,"resisted":1,"damage":{"count":2,"min":20,"max":30,"sum":50},"hist":{"20":1,"30":1},"mana":14}},"taken":{"hits":1,"misses":0,"dodged":0,"deflected":0,"damage":{"count":1,"min":7,"max":7,"sum":7},"hist":{"7":1}},"foes":{"orc":{"kills":1,"exp":40,"rounds":2,"dealt":54,"taken":{"hits":1,"misses":0,"dodged":0,"deflected":0,"damage":{"count":1,"min":7,"max":7,"sum":7},"hist":{"7":1}}}}}"#;

#[test]
fn a_tally_saved_before_loads_and_keeps_its_numbers() {
    let c = CombatTally::load(Some(BEFORE), 5000);
    let w = c.to_wire().unwrap();
    assert_eq!(w.since, "1970-01-01T00:16:40Z");
    let gw = row(&w, "cast", Some("god's wrath"));
    assert_eq!((gw.tries, gw.hits, gw.resisted), (3, 2, 1));
    // Its counts as saved; the mana is worked out from them, a miss at half price: 2 × 14 + 7.
    assert_eq!((gw.casts, gw.lines, gw.mana), (2, 2, 35));
    assert!(gw.elements.is_empty());
    assert_eq!(gw.area_seen, 0);
    assert_eq!(w.cast_accuracy_per_mille, 666);
    let orc = &w.monsters[0];
    assert_eq!((orc.dealt, orc.taken, orc.kills), (54, 7, 1));
    let taken = w.taken.unwrap();
    assert_eq!((taken.hits, taken.spell_hits), (1, 0));
    assert!(w.elements.is_empty());
    // And goes back to the store as it came, the new fields empty.
    assert!(CombatTally::load(Some(&c.to_json()), 0).to_wire().unwrap() == c.to_wire().unwrap());
}
