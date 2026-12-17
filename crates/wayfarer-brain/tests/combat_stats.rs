//! Whose cast it was (C-159, docs/brain.md "Combat numbers"): a strike that names nobody is the
//! character's only after its own start, its hit with a weapon that casts, or its own chain; a
//! chain is one cast; a weapon's spell and a shield are sources of their own; damage is kept by
//! element. And the record of each fight (C-160, docs/brain.md "The fights record"): its
//! rounds, what the room held, the damage by source, how it ended and the overkill, and the
//! `fights` answer's rounds and groups. Each test is a short scripted fight: the game's lines read by the parser on the
//! stock world's texts, fed to the combat numbers as the session feeds them.
//!
//! Each test process loads the world pack once (`game::world`, about half a second alone, more
//! beside the rest of the suite); the scripts themselves take milliseconds.

mod game;

use std::time::Duration;

use game::*;
use std::collections::BTreeMap;
use tokio::time::Instant;

use wayfarer_brain::combat_stats::fights::{Death, Source, fight_stats};
use wayfarer_brain::combat_stats::{CombatTally, Fight, KnownSpell};
use wayfarer_parse::Parser;
use wayfarer_parse::typed::Blow;
use wayfarer_parse::typed::GameEvent;
use wayfarer_proto::{AttackRow, CombatStats, ElementDamage, FightMarkKind, FightResult};

const RAT: &str = "giant rat";
const ROOM: (i64, i64) = (1, 2150);
const T0_MS: i64 = 1_792_411_200_000;
/// Element numbers (`kb/spells.md`).
const COLD: u8 = 0;
const FIRE: u8 = 1;
const STONE: u8 = 2;
const LIGHTNING: u8 = 3;

struct Script {
    tally: CombatTally,
    parser: Parser,
    now: Instant,
    start: Instant,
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
        let now = Instant::now();
        Script {
            tally,
            parser: Parser::new(w.registry.clone()),
            now,
            start: now,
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

    /// An event as the session counts it, with the monster it names.
    fn ev(&mut self, g: GameEvent, foe: Option<&str>) {
        self.tally.event(&g, true, self.now);
        self.tally.foe_event(&g, foe, self.now);
        if matches!(g, GameEvent::MonsterDeath { .. }) {
            self.tally.kill();
        }
    }

    /// What the session says is here to be fought, in [`ROOM`], at 90% HP.
    fn scene(&mut self, foes: &[(&str, Option<i64>)]) {
        let foes = foes.iter().map(|(n, hp)| ((*n).to_owned(), *hp)).collect();
        self.tally.scene(Some(ROOM), foes, Some(90), self.now);
    }

    fn death(&mut self, name: &str, exp: i64) {
        self.ev(
            GameEvent::MonsterDeath {
                monsters: vec![name.to_owned()],
            },
            None,
        );
        self.ev(GameEvent::ExpGain { amount: exp }, None);
    }

    /// The fights over, a minute on (their exp had its time), times in ms from [`T0_MS`].
    fn fights(&mut self) -> Vec<Fight> {
        let start = self.start;
        let to_ms = move |t: Instant| T0_MS + i64::try_from((t - start).as_millis()).unwrap();
        self.tally
            .take_fights(&to_ms, false, self.now + Duration::from_secs(60))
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

#[test]
fn a_one_round_fight_of_three_worms_is_one_row() {
    let mut s = Script::new(&[("quak", "earthquake", 60)]);
    s.scene(&[
        ("magma worm", Some(100)),
        ("magma worm", Some(100)),
        ("magma worm", Some(100)),
    ]);
    s.ev(GameEvent::CombatEngaged, None);
    s.tally.sent("cast quak", s.now);
    s.tally.present(3);
    s.line("You make a sharp gesture!");
    s.line("An earthquake rocks the room for 60 damage!");
    s.line("You smack magma worm for 45 damage!");
    for _ in 0..3 {
        s.death("magma worm", 300);
    }
    let fights = s.fights();
    assert_eq!(fights.len(), 1, "{fights:#?}");
    let f = &fights[0];
    assert_eq!(f.rounds, 1);
    assert_eq!(f.held(), "3 magma worm");
    assert_eq!(
        f.sources,
        BTreeMap::from([
            (
                "cast:earthquake".to_owned(),
                // An area spell: 60 seen, about 60 on each of the three worms (C-172).
                Source {
                    damage: 60,
                    lines: 1,
                    area_lines: 1,
                    area_damage: 60,
                    area_about: 180,
                }
            ),
            (
                "swing".to_owned(),
                Source {
                    damage: 45,
                    lines: 1,
                    ..Source::default()
                }
            ),
        ])
    );
    assert_eq!(f.result, FightResult::Cleared);
    assert_eq!((f.kills, f.exp, f.damage()), (3, 900, 105));
    assert_eq!(f.room, Some(ROOM));
    // Opened by the earthquake, one line of it.
    assert_eq!(
        (f.opener.as_deref(), f.opener_lines),
        (Some("cast:earthquake"), 1)
    );
    assert_eq!(f.sources["cast:earthquake"].about(), Some(180));
    assert_eq!(f.sources["swing"].about(), None);
    // The area spell's damage to each worm is not printed: no overkill.
    assert_eq!(f.overkill(), None);
    assert!(f.deaths.iter().all(|d| !d.whole));
}

#[test]
fn a_ten_round_fight_that_ends_in_a_flee_is_fled() {
    let mut s = Script::new(&[]);
    s.scene(&[("fire giant", Some(400))]);
    s.ev(GameEvent::CombatEngaged, None);
    for _ in 0..10 {
        s.line("You smack fire giant for 12 damage!");
        s.ev(
            GameEvent::AttackedBy {
                name: "fire giant".into(),
                blow: Some(Blow::Hit(20)),
            },
            Some("fire giant"),
        );
        s.round();
    }
    s.tally.flee(s.now);
    let fights = s.fights();
    assert_eq!(fights.len(), 1, "{fights:#?}");
    let f = &fights[0];
    assert_eq!(f.result, FightResult::Fled);
    assert_eq!((f.rounds, f.taken, f.damage(), f.kills), (10, 200, 120, 0));
    assert_eq!(f.hp_percent, Some(90));
    assert_eq!(f.held(), "fire giant");
    // The next fight is a row of its own.
    s.ev(GameEvent::CombatEngaged, None);
    s.line("You smack fire giant for 12 damage!");
    s.now += Duration::from_secs(30);
    let next = s.fights();
    assert_eq!(next.len(), 1);
    // It lapsed with the giant still here: left.
    assert_eq!((next[0].rounds, next[0].result), (1, FightResult::Left));
}

#[test]
fn overkill_is_kept_where_the_pack_gives_the_hit_points() {
    let mut s = Script::new(&[]);
    s.scene(&[("orc", Some(30)), ("kobold", None)]);
    s.ev(GameEvent::CombatEngaged, None);
    for d in [12, 12] {
        s.line(&format!("You smack orc for {d} damage!"));
        s.round();
    }
    // 6 left, a 10 kills it: 4 over.
    s.line("You smack orc for 10 damage!");
    s.death("orc", 40);
    s.scene(&[("kobold", None)]);
    s.round();
    for _ in 0..2 {
        s.line("You smack kobold for 20 damage!");
        s.round();
    }
    s.death("kobold", 30);
    s.scene(&[]);
    let fights = s.fights();
    assert_eq!(fights.len(), 1, "{fights:#?}");
    let f = &fights[0];
    assert_eq!((f.rounds, f.kills, f.exp), (5, 2, 70));
    assert_eq!(f.held(), "kobold, orc");
    let orc = &f.deaths[0];
    assert_eq!((orc.dealt, orc.last, orc.hp), (34, 10, Some(30)));
    // The kobold's hit points are not in the pack: nothing recorded for it, not zero.
    assert_eq!(f.deaths[1].hp, None);
    assert_eq!(f.overkill(), Some(4));
    let stats = fight_stats(
        "aldric",
        false,
        None,
        vec!["aldric".into()],
        &[("aldric".into(), f.clone())],
        &[],
        &|_| None,
    );
    assert_eq!(stats.longer_rows[0].overkill, Some(4));
}

/// A fight row as the store keeps it: `n` of `name` (and `more`), its rounds, one source.
#[allow(clippy::too_many_arguments)]
fn row_of(
    started_s: i64,
    monsters: &[(&str, u32)],
    rounds: u32,
    source: &str,
    damage: i64,
    lines: u32,
    kills: u32,
    exp: u64,
) -> Fight {
    Fight {
        started_ms: T0_MS + started_s * 1000,
        ended_ms: T0_MS + started_s * 1000 + i64::from(rounds) * 5000,
        room: Some(ROOM),
        monsters: monsters
            .iter()
            .map(|(n, c)| ((*n).to_owned(), *c))
            .collect(),
        rounds,
        sources: BTreeMap::from([(
            source.to_owned(),
            Source {
                damage,
                lines,
                ..Source::default()
            },
        )]),
        taken: 0,
        kills,
        exp,
        result: FightResult::Cleared,
        opener: Some(source.to_owned()),
        opener_lines: lines,
        first_ms: Some(T0_MS + started_s * 1000),
        hp_percent: None,
        deaths: Vec::new(),
    }
}

#[test]
fn the_rounds_and_the_one_round_groups_come_out_as_the_mock_up() {
    // The mock-up's 61 fights: 38 of one round, 11 of two, 7 of three to five, 5 longer.
    let mut rows = Vec::new();
    let mut t = 0;
    let mut add = |f: Fight| {
        rows.push(("elsabet".to_owned(), f));
    };
    for _ in 0..14 {
        t += 60;
        add(row_of(
            t,
            &[("magma worm", 5)],
            1,
            "cast:earthquake",
            742,
            1,
            5,
            4600,
        ));
    }
    for i in 0..11 {
        t += 60;
        let n = if i % 2 == 0 { 3 } else { 4 };
        add(row_of(
            t,
            &[("magma worm", n)],
            1,
            "cast:earthquake",
            604,
            1,
            n,
            3220,
        ));
    }
    for _ in 0..9 {
        t += 60;
        add(row_of(
            t,
            &[("lava elemental", 1)],
            1,
            "cast:elemental fury",
            231,
            2,
            1,
            1120,
        ));
    }
    for _ in 0..4 {
        t += 60;
        add(row_of(t, &[("magma worm", 1)], 1, "swing", 171, 2, 1, 920));
    }
    for rounds in [2; 11]
        .into_iter()
        .chain([3, 4, 5, 3, 4, 5, 3])
        .chain([6, 7, 10, 15, 6])
    {
        t += 60;
        add(row_of(
            t,
            &[("fire giant", 2)],
            rounds,
            "swing",
            100 * i64::from(rounds),
            2,
            2,
            1000,
        ));
    }
    let stats = fight_stats(
        "elsabet",
        false,
        Some("2026-10-19T12:00:00Z".into()),
        vec!["elsabet".into()],
        &rows,
        &[],
        &|_| None,
    );
    assert_eq!(stats.fights, 61);
    let bins: Vec<(&str, u32)> = stats
        .rounds
        .iter()
        .map(|b| (b.rounds.as_str(), b.fights))
        .collect();
    assert_eq!(bins, [("1", 38), ("2", 11), ("3-5", 7), ("6+", 5)]);

    let groups: Vec<(&str, u32, i64, i64, u64)> = stats
        .one_round
        .iter()
        .map(|g| (g.held.as_str(), g.times, g.damage, g.per_kill, g.exp_each))
        .collect();
    assert_eq!(
        groups,
        [
            ("5 magma worm", 14, 742, 148, 4600),
            // 6 fights of three and 5 of four: 6644 over 38 kills.
            ("3–4 magma worm", 11, 604, 175, 3220),
            ("lava elemental", 9, 231, 231, 1120),
            ("magma worm", 4, 171, 171, 920),
        ]
    );
    let fury = stats.one_round[2].opened_by.as_ref().unwrap();
    assert_eq!(
        (
            fury.member.as_str(),
            fury.kind.as_str(),
            fury.name.as_deref(),
            fury.lines
        ),
        ("elsabet", "cast", Some("elemental fury"), 2)
    );
    let swings = stats.one_round[3].opened_by.as_ref().unwrap();
    assert_eq!(
        (swings.kind.as_str(), swings.name.as_deref(), swings.lines),
        ("swing", None, 2)
    );
    // No deaths recorded: no overkill, not zero.
    assert!(
        stats
            .one_round
            .iter()
            .all(|g| g.overkill_per_mille.is_none())
    );

    // The longer fights, newest first, with their average.
    assert_eq!(stats.longer, 23);
    assert_eq!(stats.longer_rows.len(), 23);
    assert_eq!(stats.longer_rounds_tenths, (22 + 27 + 44) * 10 / 23);
    let newest = &stats.longer_rows[0];
    assert_eq!(
        (newest.rounds, newest.per_round, newest.held.as_str()),
        (6, 100, "2 fire giant")
    );
    assert!(
        stats
            .longer_rows
            .windows(2)
            .all(|w| w[0].started_at >= w[1].started_at)
    );
}

#[test]
fn a_partys_rows_are_one_fight_and_overkill_comes_from_the_summed_damage() {
    let death = |dealt: i64, last: i64, last_s: i64| Death {
        name: "orc".into(),
        hp: Some(100),
        dealt,
        last,
        last_ms: Some(T0_MS + last_s * 1000),
        whole: true,
    };
    // Asa swings first and does 60; Riley's 50 a round later kills it: 10 over.
    let mut asa = row_of(0, &[("orc", 1)], 2, "swing", 60, 3, 1, 50);
    asa.deaths = vec![death(60, 20, 5)];
    let mut riley = row_of(1, &[("orc", 1)], 2, "cast:fireball", 50, 1, 1, 50);
    riley.first_ms = Some(T0_MS + 6000);
    riley.deaths = vec![death(50, 50, 6)];
    riley.result = FightResult::Fled;
    riley.hp_percent = Some(27);
    // Alone, neither accounts for the orc's hit points.
    assert_eq!((asa.overkill(), riley.overkill()), (None, None));
    let rows = vec![("asa".to_owned(), asa), ("riley".to_owned(), riley)];

    let party = fight_stats(
        "asa",
        true,
        None,
        vec!["asa".into(), "riley".into()],
        &rows,
        &[],
        &|_| None,
    );
    assert_eq!(party.fights, 1);
    let f = &party.longer_rows[0];
    assert_eq!((f.damage, f.rounds, f.kills, f.exp), (110, 2, 1, 100));
    assert_eq!(f.overkill, Some(10));
    assert_eq!(
        (f.result, f.who.as_deref(), f.hp_percent),
        (FightResult::Fled, Some("riley"), Some(27))
    );
    let opener = f.opened_by.as_ref().unwrap();
    assert_eq!(
        (opener.member.as_str(), opener.kind.as_str()),
        ("asa", "swing")
    );
    let members: Vec<(&str, i64)> = f
        .members
        .iter()
        .map(|m| (m.member.as_str(), m.damage))
        .collect();
    assert_eq!(members, [("asa", 60), ("riley", 50)]);

    // The session's own view keeps them apart.
    let alone = fight_stats("asa", false, None, vec!["asa".into()], &rows, &[], &|_| {
        None
    });
    assert_eq!(alone.fights, 2);
    assert!(alone.longer_rows.iter().all(|r| r.overkill.is_none()));
}

#[test]
fn the_meter_the_minutes_and_the_marks_of_a_partys_fights() {
    // Two party fights a minute apart in two areas, and a fight of Asa's alone in the second
    // that Riley fled from (C-172).
    let mut asa1 = row_of(0, &[("orc", 1)], 1, "swing", 60, 2, 1, 50);
    asa1.taken = 10;
    let mut riley1 = row_of(1, &[("orc", 1)], 1, "cast:fireball", 40, 1, 0, 0);
    riley1.sources.get_mut("cast:fireball").unwrap().area_lines = 1;
    riley1.sources.get_mut("cast:fireball").unwrap().area_damage = 40;
    riley1.sources.get_mut("cast:fireball").unwrap().area_about = 80;
    let mut asa2 = row_of(60, &[("ogre", 1)], 3, "swing", 90, 6, 1, 90);
    asa2.room = Some((1, 9000));
    let mut riley2 = row_of(61, &[("ogre", 1)], 2, "swing", 30, 3, 0, 0);
    riley2.room = Some((1, 9000));
    riley2.result = FightResult::Fled;
    let rows = vec![
        ("asa".to_owned(), asa1),
        ("riley".to_owned(), riley1),
        ("asa".to_owned(), asa2),
        ("riley".to_owned(), riley2),
    ];
    let area_of = |k: (i64, i64)| {
        Some(
            if k == ROOM {
                "Orc Barracks"
            } else {
                "Ogre Den"
            }
            .to_owned(),
        )
    };
    let party = fight_stats(
        "asa",
        true,
        None,
        vec!["asa".into(), "riley".into()],
        &rows,
        &[],
        &area_of,
    );
    assert_eq!(party.round_ms, 5000);
    // One round and three: four rounds, each fight once.
    assert_eq!(party.fought_rounds, 4);
    let totals: Vec<(&str, i64, i64)> = party
        .totals
        .iter()
        .map(|m| (m.member.as_str(), m.damage, m.taken))
        .collect();
    assert_eq!(totals, [("asa", 150, 10), ("riley", 70, 0)]);
    let swing = &party.totals[0].sources[0];
    assert_eq!(
        (swing.kind.as_str(), swing.damage, swing.lines),
        ("swing", 150, 8)
    );
    // The fireball's estimate: 30 swung, 40 seen of it, about 80.
    let fb = party.totals[1]
        .sources
        .iter()
        .find(|s| s.kind == "cast")
        .unwrap();
    assert_eq!((fb.damage, fb.about), (40, Some(80)));
    assert_eq!(party.totals[0].sources[0].about, None);
    // A minute each, the members' damage in the members' order.
    let minutes: Vec<(u32, Vec<i64>)> = party
        .minutes
        .iter()
        .map(|m| (m.rounds, m.damage.clone()))
        .collect();
    assert_eq!(minutes, [(1, vec![60, 40]), (3, vec![90, 30])]);
    assert!(party.minutes[0].at < party.minutes[1].at);
    // Moved to the Ogre Den, then Riley fled.
    let marks: Vec<(FightMarkKind, Option<&str>, Option<&str>)> = party
        .marks
        .iter()
        .map(|m| (m.kind, m.who.as_deref(), m.area.as_deref()))
        .collect();
    assert_eq!(
        marks,
        [
            (FightMarkKind::Moved, None, Some("Ogre Den")),
            (FightMarkKind::Fled, Some("riley"), None),
        ]
    );
    // The newest fight.
    assert_eq!(party.last.as_ref().map(|f| f.rounds), Some(3));
}

#[test]
fn a_long_run_comes_in_steps_of_several_minutes() {
    // A fight a minute for 1,000 minutes: at most 120 entries, each 9 minutes (C-172).
    let rows: Vec<(String, Fight)> = (0..1000)
        .map(|i| {
            (
                "asa".to_owned(),
                row_of(i * 60, &[("orc", 1)], 1, "swing", 10, 1, 1, 5),
            )
        })
        .collect();
    let stats = fight_stats("asa", false, None, vec!["asa".into()], &rows, &[], &|_| {
        None
    });
    assert!(stats.minutes.len() <= wayfarer_proto::FIGHT_POINTS);
    assert_eq!(stats.minute_step, 9);
    assert_eq!(stats.minutes.len(), 112);
    assert_eq!(stats.minutes[0].rounds, 9);
    assert_eq!(stats.minutes.iter().map(|m| m.rounds).sum::<u32>(), 1000);
    assert_eq!(
        stats.minutes.iter().map(|m| m.damage[0]).sum::<i64>(),
        10_000
    );
    // A short span stays a minute a step.
    let short = fight_stats(
        "asa",
        false,
        None,
        vec!["asa".into()],
        &rows[..120],
        &[],
        &|_| None,
    );
    assert_eq!((short.minute_step, short.minutes.len()), (1, 120));
}
