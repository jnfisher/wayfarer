//! The character's combat numbers (C-050, docs/brain.md "Combat statistics"), in the shape of
//! MegaMud's Combat tab: its own blows by kind with their damage, its attack spells, the damage
//! it does in a round, and the monsters block. On a Quicksilver 1.20 server (C-065) also its
//! openings and weaves, extra damage after a normal hit that is no blow of its own, the weaves
//! resisted, the kills a spell made, and the blows it took for a ward it guards. They build up over every fight, whoever drives,
//! until the player resets them; the [`Ledger`](crate::stats::Ledger) keeps them in the store.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::time::Instant;
use wayfarer_parse::typed::{Blow, GameEvent};
use wayfarer_proto::{AttackRow, CombatStats, DamageRow, ElementDamage, FoeRow, HistRow, TakenRow};
use wayfarer_world::{ELEMENT_NONE, Strikes};

pub mod fights;
pub use fights::{Fight, FightLog};

/// A round's own lines arrive together, and rounds are 5 s apart (`kb/combat.md` "The round");
/// a line this long after the round's first starts the next.
pub const ROUND_SPAN: Duration = Duration::from_millis(2500);

/// How many and how hard: one kind of damage.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Damage {
    pub count: u64,
    pub min: i64,
    pub max: i64,
    pub sum: i64,
}

impl Damage {
    fn add(&mut self, d: i64) {
        if self.count == 0 {
            self.min = d;
            self.max = d;
        } else {
            self.min = self.min.min(d);
            self.max = self.max.max(d);
        }
        self.count += 1;
        self.sum += d;
    }

    fn row(&self, kind: &str, swings: u64) -> DamageRow {
        DamageRow {
            kind: kind.to_owned(),
            count: self.count,
            per_mille: per_mille(self.count, swings),
            min: self.min,
            max: self.max,
            avg_tenths: if self.count == 0 {
                0
            } else {
                // Rounded to the nearest tenth.
                (self.sum * 20 / i64::try_from(self.count).unwrap_or(i64::MAX) + 1) / 2
            },
        }
    }
}

impl Damage {
    /// What came since `old` was taken (C-125). The smallest and largest come from `hist`, the
    /// damage's histogram, when there is one; without, they are the whole count's.
    fn minus(&self, old: &Damage, hist: Option<&Hist>) -> Damage {
        let count = self.count.saturating_sub(old.count);
        let (min, max) = match hist {
            Some(h) => (
                h.0.keys().next().copied().unwrap_or(0),
                h.0.keys().next_back().copied().unwrap_or(0),
            ),
            None => (self.min, self.max),
        };
        if count == 0 {
            return Damage::default();
        }
        Damage {
            count,
            min,
            max,
            sum: self.sum - old.sum,
        }
    }
}

/// `n` of `of` in thousandths, rounded down; 0 of nothing.
fn per_mille(n: u64, of: u64) -> u32 {
    n.saturating_mul(1000)
        .checked_div(of)
        .map_or(0, |v| u32::try_from(v).unwrap_or(u32::MAX))
}

/// Damage by element (C-159), by the spell record's element number.
pub type Elements = BTreeMap<i64, i64>;

fn add_element(e: &mut Elements, element: i64, damage: i64) {
    if damage != 0 {
        *e.entry(element).or_default() += damage;
    }
}

/// What came since `old`.
fn elements_minus(new: &Elements, old: &Elements) -> Elements {
    new.iter()
        .map(|(k, d)| (*k, d - old.get(k).copied().unwrap_or(0)))
        .filter(|(_, d)| *d != 0)
        .collect()
}

/// For the wire: those with an element, most damage first.
fn element_rows(e: &Elements) -> Vec<ElementDamage> {
    let mut rows: Vec<ElementDamage> = e
        .iter()
        .filter(|(k, d)| **k != ELEMENT_NONE && **d != 0)
        .filter_map(|(k, d)| {
            Some(ElementDamage {
                element: u8::try_from(*k).ok()?,
                damage: *d,
            })
        })
        .collect();
    rows.sort_by_key(|r| std::cmp::Reverse(r.damage));
    rows
}

/// How often each amount of damage came (C-123): every value kept, so the page can bin them as
/// it likes. Damage is a few hundred values at most.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Hist(pub BTreeMap<i64, u64>);

impl Hist {
    pub fn add(&mut self, d: i64) {
        *self.0.entry(d).or_default() += 1;
    }

    /// What came since `old` was taken: the counts less `old`'s (C-125).
    fn minus(&self, old: &Hist) -> Hist {
        Hist(
            self.0
                .iter()
                .map(|(d, n)| (*d, n.saturating_sub(old.0.get(d).copied().unwrap_or(0))))
                .filter(|(_, n)| *n > 0)
                .collect(),
        )
    }

    fn row(&self, kind: &str, name: Option<&str>) -> HistRow {
        HistRow {
            kind: kind.to_owned(),
            name: name.map(str::to_owned),
            values: self.0.iter().map(|(d, n)| (*d, *n)).collect(),
        }
    }
}

/// One attack's tries and outcomes (C-123): the swing, the backstab, or an attack spell.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Attack {
    /// Did damage; crits among them.
    pub hits: u64,
    pub crits: u64,
    /// Did nothing; dodges among them.
    pub misses: u64,
    pub dodged: u64,
    /// Landed on armour that took it all.
    pub glances: u64,
    /// A cast resisted, or failed in a fight.
    pub resisted: u64,
    /// The hits' damage.
    pub damage: Damage,
    #[serde(default)]
    pub hist: Hist,
    /// A cast's mana, from the `spells` screen (else the spell's record); 0 for a blow, a
    /// weapon's spell or a shield.
    #[serde(default)]
    pub mana: i64,
    /// A chain's links' mana (C-159): each link costs its own, so it is added per line.
    #[serde(default)]
    pub link_mana: i64,
    /// The damage by element (C-159).
    #[serde(default)]
    pub elements: Elements,
    /// An area spell's monsters in the room at each cast, summed (C-159).
    #[serde(default)]
    pub area_seen: u64,
}

impl Attack {
    fn minus(&self, old: &Attack) -> Attack {
        let hist = self.hist.minus(&old.hist);
        Attack {
            hits: self.hits.saturating_sub(old.hits),
            crits: self.crits.saturating_sub(old.crits),
            misses: self.misses.saturating_sub(old.misses),
            dodged: self.dodged.saturating_sub(old.dodged),
            glances: self.glances.saturating_sub(old.glances),
            resisted: self.resisted.saturating_sub(old.resisted),
            damage: self.damage.minus(&old.damage, Some(&hist)),
            hist,
            mana: self.mana,
            link_mana: self.link_mana - old.link_mana,
            elements: elements_minus(&self.elements, &old.elements),
            area_seen: self.area_seen.saturating_sub(old.area_seen),
        }
    }

    fn tries(&self) -> u64 {
        self.hits + self.misses + self.glances + self.resisted
    }

    fn hit(&mut self, damage: i64, crit: bool) {
        self.hits += 1;
        if crit {
            self.crits += 1;
        }
        self.damage.add(damage);
        self.hist.add(damage);
    }

    /// A chain's next link: a damage line of the cast that started it, no cast of its own.
    fn line(&mut self, damage: i64) {
        self.damage.add(damage);
        self.hist.add(damage);
    }

    fn miss(&mut self, dodged: bool) {
        self.misses += 1;
        if dodged {
            self.dodged += 1;
        }
    }

    fn row(&self, key: &str) -> AttackRow {
        let (kind, name) = split_key(key);
        let d = self.damage.row(kind, 0);
        // A landed cast costs its mana; a failed or resisted one half, rounded down
        // (`kb/spells.md` "Casting": a failed elemental fury of 5 costs 2 in a live log); a
        // chain's links each their own.
        let mana = u64::try_from(self.mana.max(0)).unwrap_or(0);
        let mana = mana * self.hits
            + mana / 2 * self.resisted
            + u64::try_from(self.link_mana.max(0)).unwrap_or(0);
        let spell = matches!(kind, "cast" | "proc");
        AttackRow {
            kind: kind.to_owned(),
            name,
            tries: self.tries(),
            hits: self.hits,
            crits: self.crits,
            misses: self.misses,
            dodged: self.dodged,
            glances: self.glances,
            resisted: self.resisted,
            min: d.min,
            max: d.max,
            avg_tenths: d.avg_tenths,
            mana,
            per_mana_hundredths: i64::try_from(mana)
                .ok()
                .filter(|m| *m > 0)
                .map_or(0, |m| self.damage.sum * 100 / m),
            casts: if spell { self.hits } else { 0 },
            lines: if spell { self.damage.count } else { 0 },
            elements: element_rows(&self.elements),
            area_seen: self.area_seen,
        }
    }
}

/// An attack's kind and name from its key in [`Tally::attacks`].
fn split_key(key: &str) -> (&str, Option<String>) {
    if let Some(name) = key.strip_prefix(CAST_KEY) {
        ("cast", Some(name.to_owned()))
    } else if let Some(name) = key.strip_prefix(PROC_KEY) {
        ("proc", Some(name.to_owned()))
    } else {
        (key, None)
    }
}

/// The key of the swing in [`Tally::attacks`]; the backstab's is [`BACKSTAB_KEY`], a spell's
/// [`CAST_KEY`] and its name.
pub const SWING_KEY: &str = "swing";
pub const BACKSTAB_KEY: &str = "backstab";
pub const CAST_KEY: &str = "cast:";
/// A weapon's spell on a hit (C-159): `proc:` and `<item>: <spell>`; a damage shield's lines.
pub const PROC_KEY: &str = "proc:";
pub const SHIELD_KEY: &str = "shield";

/// A spell on the character's `spells` screen, for the casts it sends (C-123).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownSpell {
    pub short: String,
    pub name: String,
    pub mana: i64,
    /// An attack or area attack spell: only those count a failure in a fight as a miss.
    pub attack: bool,
}

/// Monster blows at the character (C-124): how they came out, and the damage of those that hit.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Taken {
    pub hits: u64,
    pub misses: u64,
    /// The character dodged.
    pub dodged: u64,
    /// The armour took it all.
    pub deflected: u64,
    pub damage: Damage,
    #[serde(default)]
    pub hist: Hist,
    /// Monsters' spells on the character with an amount (C-159), apart from the blows.
    #[serde(default)]
    pub spells: Damage,
    /// Those spells' damage by element.
    #[serde(default)]
    pub elements: Elements,
}

impl Taken {
    fn minus(&self, old: &Taken) -> Taken {
        let hist = self.hist.minus(&old.hist);
        Taken {
            hits: self.hits.saturating_sub(old.hits),
            misses: self.misses.saturating_sub(old.misses),
            dodged: self.dodged.saturating_sub(old.dodged),
            deflected: self.deflected.saturating_sub(old.deflected),
            damage: self.damage.minus(&old.damage, Some(&hist)),
            hist,
            spells: self.spells.minus(&old.spells, None),
            elements: elements_minus(&self.elements, &old.elements),
        }
    }

    fn spell(&mut self, damage: i64, element: i64) {
        self.spells.add(damage);
        add_element(&mut self.elements, element, damage);
    }

    fn blow(&mut self, b: Blow) {
        match b {
            Blow::Hit(d) => {
                self.hits += 1;
                self.damage.add(d);
                self.hist.add(d);
            }
            Blow::Miss => self.misses += 1,
            Blow::Dodged => self.dodged += 1,
            Blow::Deflected => self.deflected += 1,
        }
    }

    fn blows(&self) -> u64 {
        self.hits + self.misses + self.dodged + self.deflected
    }

    fn row(&self) -> TakenRow {
        let d = self.damage.row("taken", 0);
        TakenRow {
            blows: self.blows(),
            hits: self.hits,
            misses: self.misses,
            dodged: self.dodged,
            deflected: self.deflected,
            min: d.min,
            max: d.max,
            avg_tenths: d.avg_tenths,
            spell_hits: self.spells.count,
            spell_damage: self.spells.sum,
            elements: element_rows(&self.elements),
        }
    }
}

/// One kind of monster the character fought (C-124), by its name without adjectives.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Foe {
    /// Deaths of it while the character fought it.
    pub kills: u64,
    /// The exp that came within [`EXP_AFTER_KILL`] of those deaths.
    pub exp: u64,
    /// The character's rounds with a blow or cast at it.
    pub rounds: u64,
    /// The character's damage to it.
    pub dealt: i64,
    /// Its blows and spells at the character.
    pub taken: Taken,
    /// The character's damage to it by element (C-159).
    #[serde(default)]
    pub elements: Elements,
}

/// How long after a death its exp line may come.
pub const EXP_AFTER_KILL: Duration = Duration::from_secs(5);

/// How long after the character's last blow at a monster its death is still the character's
/// fight's.
pub const FOUGHT_WITHIN: Duration = Duration::from_secs(60);

/// How long a `bs` or a `cast` waits for the line that says how it came out.
pub const OUTCOME_WAIT: Duration = Duration::from_secs(10);

/// The numbers since the last reset.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Tally {
    /// Unix seconds of the last reset (or of the first count).
    pub since: i64,
    pub hit: Damage,
    pub crit: Damage,
    pub backstab: Damage,
    /// Backstabs that were also critical (counted in `backstab`).
    pub backstab_crits: u64,
    /// `bs` / `backstab` commands sent, the bot's or typed.
    pub backstab_tries: u64,
    pub glances: u64,
    /// Misses, dodges among them.
    pub misses: u64,
    pub dodged: u64,
    pub cast: Damage,
    /// Attack casts that failed or were resisted.
    pub cast_misses: u64,
    pub round: Damage,
    pub kills: u64,
    pub flees: u64,
    pub lowest_hp: Option<i64>,
    pub lowest_mana: Option<i64>,
    /// A Thief's openings (1.20): extra damage after a normal hit, not a blow.
    #[serde(default)]
    pub openings: Damage,
    /// A hybrid's weaves that landed (1.20), 0 damage among them: spell damage, not a blow.
    #[serde(default)]
    pub weaves: Damage,
    /// Weaves the target resisted: no damage.
    #[serde(default)]
    pub weaves_resisted: u64,
    /// Kills whose last own line was a spell: a cast or a weave.
    #[serde(default)]
    pub spell_kills: u64,
    /// Monster blows the character took for the ward it guards (1.20 `guard`).
    #[serde(default)]
    pub intercepts: u64,
    /// By monster name: the character's normal hits on it and its weaves into it. A monster
    /// that takes many hits and no weave from a weaver who weaves elsewhere is likely immune to
    /// its spells (a weave never picks a spell the target is immune to).
    #[serde(default)]
    pub weave_targets: BTreeMap<String, (u64, u64)>,
    /// Each attack's outcomes (C-123), by [`SWING_KEY`], [`BACKSTAB_KEY`] or [`CAST_KEY`] and
    /// the spell's name.
    #[serde(default)]
    pub attacks: BTreeMap<String, Attack>,
    /// The damage of every round, and of every blow or cast that did damage (C-123).
    #[serde(default)]
    pub round_hist: Hist,
    #[serde(default)]
    pub all_hist: Hist,
    /// Monster blows at the character (C-124).
    #[serde(default)]
    pub taken: Taken,
    /// Each kind of monster fought (C-124), by name without adjectives, lower case.
    #[serde(default)]
    pub foes: BTreeMap<String, Foe>,
    /// The character's damage by element (C-159).
    #[serde(default)]
    pub elements: Elements,
    /// The character's last own line was a spell (a cast or a weave): a death now is a spell
    /// kill. Not kept.
    #[serde(skip)]
    last_spell: bool,
}

/// Somebody else's act (C-159): a monster's blow or spell, another player's blow, cast or
/// spell's start, a party member's opening or weave. A strike after it is not the
/// character's. (A strike nobody owns is settled where it is read.)
fn is_others_act(ev: &GameEvent) -> bool {
    match ev {
        GameEvent::AttackedBy { .. } => true,
        GameEvent::Opening { who: Some(_), .. } | GameEvent::Weave { who: Some(_), .. } => true,
        GameEvent::Other(e) => {
            e.name.starts_with("other_")
                || e.name.starts_with("mon_")
                || matches!(
                    e.name.as_str(),
                    "spell_cast_room" | "spell_cast_on_you" | "spell_start_other" | "shield_room"
                )
        }
        _ => false,
    }
}

/// Normal hits on a monster with no weave into it, from a weaver who has woven elsewhere,
/// before it is listed as likely immune to the weaver's spells.
pub const NO_WEAVE_HITS: u64 = 10;

impl Tally {
    /// What was counted since `old`, these numbers as they stood earlier, from `since` (C-125).
    /// Counts and sums are exact; the smallest and largest damage are exact where there is a
    /// histogram (each attack, the round, the blows taken) and the whole count's elsewhere;
    /// the lowest HP and mana are left out.
    pub fn since(&self, old: &Tally, since: i64) -> Tally {
        let sub = |a: u64, b: u64| a.saturating_sub(b);
        let keyed = |new: &BTreeMap<String, Attack>, old: &BTreeMap<String, Attack>| {
            new.iter()
                .map(|(k, a)| {
                    (
                        k.clone(),
                        old.get(k).map_or_else(|| a.clone(), |o| a.minus(o)),
                    )
                })
                .filter(|(_, a)| a.tries() > 0)
                .collect()
        };
        let round_hist = self.round_hist.minus(&old.round_hist);
        Tally {
            since,
            hit: self.hit.minus(&old.hit, None),
            crit: self.crit.minus(&old.crit, None),
            backstab: self.backstab.minus(&old.backstab, None),
            backstab_crits: sub(self.backstab_crits, old.backstab_crits),
            backstab_tries: sub(self.backstab_tries, old.backstab_tries),
            glances: sub(self.glances, old.glances),
            misses: sub(self.misses, old.misses),
            dodged: sub(self.dodged, old.dodged),
            cast: self.cast.minus(&old.cast, None),
            cast_misses: sub(self.cast_misses, old.cast_misses),
            round: self.round.minus(&old.round, Some(&round_hist)),
            kills: sub(self.kills, old.kills),
            flees: sub(self.flees, old.flees),
            lowest_hp: None,
            lowest_mana: None,
            openings: self.openings.minus(&old.openings, None),
            weaves: self.weaves.minus(&old.weaves, None),
            weaves_resisted: sub(self.weaves_resisted, old.weaves_resisted),
            spell_kills: sub(self.spell_kills, old.spell_kills),
            intercepts: sub(self.intercepts, old.intercepts),
            weave_targets: self
                .weave_targets
                .iter()
                .map(|(k, (h, w))| {
                    let (oh, ow) = old.weave_targets.get(k).copied().unwrap_or_default();
                    (k.clone(), (sub(*h, oh), sub(*w, ow)))
                })
                .collect(),
            attacks: keyed(&self.attacks, &old.attacks),
            round_hist,
            all_hist: self.all_hist.minus(&old.all_hist),
            taken: self.taken.minus(&old.taken),
            foes: self
                .foes
                .iter()
                .map(|(k, f)| {
                    let o = old.foes.get(k).cloned().unwrap_or_default();
                    let foe = Foe {
                        kills: sub(f.kills, o.kills),
                        exp: sub(f.exp, o.exp),
                        rounds: sub(f.rounds, o.rounds),
                        dealt: f.dealt - o.dealt,
                        taken: f.taken.minus(&o.taken),
                        elements: elements_minus(&f.elements, &o.elements),
                    };
                    (k.clone(), foe)
                })
                .filter(|(_, f)| {
                    f.kills + f.rounds + f.taken.blows() + f.taken.spells.count > 0 || f.dealt != 0
                })
                .collect(),
            elements: elements_minus(&self.elements, &old.elements),
            last_spell: false,
        }
    }

    /// The histograms of these numbers (C-125): the round, every hit, the blows taken, and each
    /// attack's hits, those with any.
    pub fn hists(&self) -> Vec<HistRow> {
        let mut rows = vec![
            self.round_hist.row("round", None),
            self.all_hist.row("all", None),
            self.taken.hist.row("taken", None),
        ];
        for (k, a) in &self.attacks {
            let (kind, name) = split_key(k);
            rows.push(a.hist.row(kind, name.as_deref()));
        }
        rows.retain(|r| !r.values.is_empty());
        rows
    }

    fn landed(&self) -> u64 {
        self.hit.count + self.crit.count + self.backstab.count + self.glances
    }

    fn swings(&self) -> u64 {
        self.landed() + self.misses
    }

    fn is_empty(&self) -> bool {
        self.swings() == 0
            && self.cast.count == 0
            && self.openings.count == 0
            && self.weaves.count == 0
            && self.weaves_resisted == 0
            && self.intercepts == 0
            && self.cast_misses == 0
            && self.backstab_tries == 0
            && self.kills == 0
            && self.flees == 0
            && self.taken.blows() == 0
            && self.taken.spells.count == 0
            && self.attacks.values().all(|a| a.tries() == 0)
    }
}

/// The round in progress: its first line's time, the damage so far and the monsters it struck.
#[derive(Debug, Clone)]
struct Round {
    start: Instant,
    damage: i64,
    foes: BTreeSet<String>,
}

/// The tally and the round in progress; `dirty` until the store has it.
#[derive(Debug, Default)]
pub struct CombatTally {
    tally: Tally,
    round: Option<Round>,
    dirty: bool,
    /// The spells the `spells` screen listed, for the casts sent.
    spells: Vec<KnownSpell>,
    /// A `bs` sent: its first blow is the backstab, whatever the line says.
    backstab_sent: Option<Instant>,
    /// The attack spell last sent, for a resist that does not name it.
    cast_sent: Option<(String, Instant)>,
    /// The monsters the character struck lately, for whose death is its fight's.
    fought: BTreeMap<String, Instant>,
    /// The monster that died last in the character's fight, for the exp after it.
    last_kill: Option<(String, Instant)>,
    /// The pack's spells that strike and its weapons' spells (C-159); `None` until known.
    strikes: Option<Arc<Strikes>>,
    /// A pack with no spell records was said once.
    strikes_said: bool,
    /// The weapon in the character's hand, by name.
    wielded: Option<String>,
    /// The monsters in the room before the line: an area cast's `area_seen`.
    present: u64,
    /// What the character started lately, for whose a strike is (C-159).
    whose: Whose,
    /// The line just seen was one of the character's own spell lines: its damage and element,
    /// for the monster it names.
    own_line: Option<(i64, i64)>,
    /// A cast of the character's the line just seen was, for the fight (C-159): the spell,
    /// and whether the line was a strike (that names no caster).
    cast_seen: Option<(String, bool)>,
    /// The monster the character fought or was hit by last: whose spell a "You are engulfed
    /// in flames" is, while the character has struck it within [`FOUGHT_WITHIN`].
    last_foe: Option<String>,
    /// The line just seen was one of the character's own: its source (an [`Tally::attacks`]
    /// key, `opening` or `weave`) and damage, for the fights record (C-160).
    own_src: Option<(String, i64)>,
    /// That line was an area spell's, cast with this many monsters in the room (C-172).
    own_area: Option<u64>,
    /// Each fight's record (C-160).
    fights: FightLog,
}

/// What the character started since the last line that was somebody else's act, each until
/// the round is over (C-159, docs/brain.md "Whose strike").
#[derive(Debug, Default)]
struct Whose {
    /// Spells it started, by a starting line or its own command (lower case).
    started: Option<(Vec<String>, Instant)>,
    /// Its hit with a weapon that casts: the weapon's name and its spell.
    hit: Option<(String, String, Instant)>,
    /// A chain of its own under way: the row it counts in, and the next link's spell.
    chain: Option<(String, String, Instant)>,
    /// The line just seen was a blow that landed on it, or its shield's answer to one: a
    /// damage shield's line answers it on the very next line only.
    struck: bool,
}

impl Whose {
    fn clear(&mut self) {
        *self = Whose::default();
    }
}

/// How the character's own strike came about.
enum Source {
    /// A cast of this spell.
    Cast(String),
    /// The next link of the chain counted under this row: its spell.
    Link(String, String),
    /// The wielded weapon's spell: the weapon, the spell.
    Proc(String, String),
    Shield,
}

impl CombatTally {
    /// From the store's JSON; a fresh tally from `now` when there is none or it does not read.
    pub fn load(json: Option<&str>, now: i64) -> Self {
        let tally = json
            .and_then(|j| serde_json::from_str(j).ok())
            .unwrap_or(Tally {
                since: now,
                ..Tally::default()
            });
        Self {
            tally,
            ..Self::default()
        }
    }

    /// The spells on the character's `spells` screen.
    pub fn know_spells(&mut self, spells: Vec<KnownSpell>) {
        self.spells = spells;
    }

    fn spell_by_name(&self, name: &str) -> Option<&KnownSpell> {
        self.spells
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(name))
    }

    /// The attack a cast of `spell` counts in, with the spell's mana when it is known.
    fn cast_attack(&mut self, spell: &str) -> &mut Attack {
        let name = spell.trim().to_lowercase();
        // The `spells` screen's cost, else a class spell's record's.
        let mana = self.spell_by_name(&name).map_or_else(
            || self.fact(&name).filter(|f| f.class).map_or(0, |f| f.mana),
            |s| s.mana,
        );
        let a = self
            .tally
            .attacks
            .entry(format!("{CAST_KEY}{name}"))
            .or_default();
        if mana > 0 {
            a.mana = mana;
        }
        a
    }

    /// The attack of the blow just seen. A blow that did damage says whether it was a backstab
    /// (`surprise`); a miss or a glance does not, so it is the backstab's when a `bs` is waiting
    /// for its first blow. A plain hit while one waits means the stab became a plain attack.
    fn blow_key(&mut self, hit: Option<bool>, now: Instant) -> &'static str {
        let waiting = self
            .backstab_sent
            .take()
            .is_some_and(|at| now.duration_since(at) <= OUTCOME_WAIT);
        match hit {
            Some(true) => BACKSTAB_KEY,
            Some(false) => SWING_KEY,
            None if waiting => BACKSTAB_KEY,
            None => SWING_KEY,
        }
    }

    #[cfg(test)]
    pub fn tally(&self) -> &Tally {
        &self.tally
    }

    /// For the store: the closed rounds only (a round in progress is counted when it closes).
    pub fn to_json(&self) -> String {
        serde_json::to_string(&self.tally).expect("a tally serializes")
    }

    /// Whether there is something the store does not have yet.
    pub fn dirty(&self) -> bool {
        self.dirty
    }

    pub fn saved(&mut self) {
        self.dirty = false;
    }

    /// Zero everything, from `now` (unix seconds).
    pub fn reset(&mut self, now: i64) {
        self.tally = Tally {
            since: now,
            ..Tally::default()
        };
        self.round = None;
        self.backstab_sent = None;
        self.cast_sent = None;
        self.fought.clear();
        self.last_kill = None;
        self.last_foe = None;
        self.whose = Whose::default();
        self.dirty = true;
    }

    /// The pack's spells that strike (C-159). A pack without them counts strikes as before
    /// (not at all), and says so once.
    pub fn know_strikes(&mut self, strikes: &Arc<Strikes>) {
        if self
            .strikes
            .as_ref()
            .is_some_and(|s| Arc::ptr_eq(s, strikes))
        {
            return;
        }
        if strikes.is_empty() && !self.strikes_said {
            self.strikes_said = true;
            tracing::warn!(
                "the world pack has no spell records: spell strikes that name no caster are \
                 not counted; rebuild the pack (docs/server.md)"
            );
        }
        self.strikes = Some(strikes.clone());
    }

    /// The weapon in the character's hand now, by name.
    pub fn wield(&mut self, weapon: Option<&str>) {
        if self.wielded.as_deref() != weapon {
            self.wielded = weapon.map(str::to_owned);
        }
    }

    /// The monsters in the room now (before the line about to be seen).
    pub fn present(&mut self, monsters: usize) {
        self.present = u64::try_from(monsters).unwrap_or(0);
    }

    /// A cast of the character's the last line was (C-159): the spell's name, and whether the
    /// line was a strike. The fight counts an area spell's casts by it.
    pub fn take_cast(&mut self) -> Option<(String, bool)> {
        self.cast_seen.take()
    }

    /// When the round in progress is over.
    pub fn round_ends(&self) -> Option<Instant> {
        self.round.as_ref().map(|r| r.start + ROUND_SPAN)
    }

    /// Close the round in progress if its time is up.
    pub fn close_round_if_due(&mut self, now: Instant) {
        if let Some(r) = self
            .round
            .take_if(|r| now.duration_since(r.start) >= ROUND_SPAN)
        {
            self.tally.round.add(r.damage);
            self.tally.round_hist.add(r.damage);
            for f in r.foes {
                self.tally.foes.entry(f).or_default().rounds += 1;
            }
            self.dirty = true;
        }
    }

    /// One of the character's own attack lines, with its damage, in the round of `now`.
    fn in_round(&mut self, damage: i64, now: Instant) {
        self.close_round_if_due(now);
        match &mut self.round {
            Some(r) => r.damage += damage,
            None => {
                self.round = Some(Round {
                    start: now,
                    damage,
                    foes: BTreeSet::new(),
                });
            }
        }
        self.dirty = true;
    }

    /// What the pack says of the spell `name`.
    fn fact(&self, name: &str) -> Option<wayfarer_world::StrikeSpell> {
        self.strikes.as_ref().and_then(|s| s.spell(name)).cloned()
    }

    /// Whether the character could have started the spell `name`: one on its `spells` screen,
    /// else a class spell (a monster's or an item's starting line is not its own); anything,
    /// with nothing known.
    fn could_cast(&self, name: &str) -> bool {
        if !self.spells.is_empty() {
            return self.spell_by_name(name).is_some();
        }
        match &self.strikes {
            Some(s) if !s.is_empty() => s.spell(name).is_some_and(|f| f.class),
            _ => true,
        }
    }

    /// The wielded weapon's spell after the character's hit, while the round lasts.
    fn live_hit(&self, now: Instant) -> Option<(String, String)> {
        self.whose
            .hit
            .as_ref()
            .filter(|(_, _, until)| *until > now)
            .map(|(w, p, _)| (w.clone(), p.clone()))
    }

    /// Whose a strike naming `spells` is (C-159): the character's when it continues its
    /// chain, follows its start of one of the spells, follows its hit with a weapon that casts
    /// one, or (a shield's text) comes straight after a blow that landed on it (`struck`).
    /// `None`: somebody else's.
    fn whose_strike(&self, spells: &[String], struck: bool, now: Instant) -> Option<Source> {
        let names: Vec<String> = spells.iter().map(|s| s.trim().to_lowercase()).collect();
        if let Some((key, next, until)) = &self.whose.chain
            && *until > now
            && names.contains(next)
        {
            return Some(Source::Link(key.clone(), next.clone()));
        }
        if let Some((started, until)) = &self.whose.started
            && *until > now
        {
            let fits: Vec<&String> = names.iter().filter(|n| started.contains(n)).collect();
            // Of two that fit, the one the character knows.
            if let Some(pick) = fits
                .iter()
                .find(|n| self.spell_by_name(n).is_some())
                .or(fits.first())
            {
                return Some(Source::Cast((*pick).clone()));
            }
        }
        if let Some((weapon, spell)) = self.live_hit(now)
            && names.contains(&spell)
        {
            return Some(Source::Proc(weapon, spell));
        }
        if struck
            && names
                .iter()
                .any(|n| self.fact(n).is_some_and(|f| f.shield_text))
        {
            return Some(Source::Shield);
        }
        None
    }

    /// The character's spell lines (C-159): its cast, a strike, a starting line, its shield's
    /// line. Whether `ev` was one. `struck`: the line before was a blow that landed on the
    /// character (or its shield's answer to one).
    fn spell_event(&mut self, ev: &GameEvent, struck: bool, now: Instant) -> bool {
        match ev {
            GameEvent::SpellStart { spells } => {
                let ours: Vec<String> = spells
                    .iter()
                    .map(|s| s.trim().to_lowercase())
                    .filter(|s| self.could_cast(s))
                    .collect();
                if ours.is_empty() {
                    // A monster's or an item's start: somebody else's act.
                    self.whose.clear();
                } else {
                    self.whose.started = Some((ours, now + ROUND_SPAN));
                    self.whose.chain = None;
                }
            }
            GameEvent::SpellCast { spell, damage, .. } => {
                self.cast_sent = None;
                let name = spell.trim().to_lowercase();
                // The weapon's own spell after its hit, when it is no spell the character
                // casts itself.
                let source = match self.live_hit(now) {
                    Some((weapon, proc)) if proc == name && self.spell_by_name(&name).is_none() => {
                        Source::Proc(weapon, proc)
                    }
                    _ => Source::Cast(name),
                };
                self.own(source, *damage, false, now);
            }
            GameEvent::SpellStrike { spells, damage, .. } => {
                match self.whose_strike(spells, struck, now) {
                    Some(source) => self.own(source, *damage, true, now),
                    None => self.whose.clear(),
                }
            }
            // Most shields print the same text to the owner and the room: the line is the
            // character's only straight after a blow that landed on it, else a party member's.
            GameEvent::ShieldHit { damage, .. } if struck => {
                self.own(Source::Shield, *damage, false, now);
            }
            GameEvent::ShieldHit { .. } => self.whose.clear(),
            _ => return false,
        }
        true
    }

    /// One of the character's own spell lines, with its damage, from `source`.
    fn own(&mut self, source: Source, damage: i64, strike: bool, now: Instant) {
        let until = now + ROUND_SPAN;
        // The element, whether the line is a cast's (the `cast` damage row), whether a kill by
        // it is a spell kill.
        let (element, cast, spell) = match source {
            Source::Cast(name) => {
                self.own_src = Some((format!("{CAST_KEY}{name}"), damage));
                let f = self.fact(&name);
                let element = f.as_ref().map_or(ELEMENT_NONE, |f| f.element);
                let present = self.present;
                let a = self.cast_attack(&name);
                a.hit(damage, false);
                add_element(&mut a.elements, element, damage);
                let area = f.as_ref().is_some_and(|f| f.area);
                if area {
                    a.area_seen += present;
                }
                self.own_area = area.then_some(present);
                self.whose.chain = f
                    .and_then(|f| f.chain)
                    .map(|next| (format!("{CAST_KEY}{name}"), next.to_lowercase(), until));
                self.cast_seen = Some((name, strike));
                (element, true, true)
            }
            Source::Link(key, link) => {
                self.own_src = Some((key.clone(), damage));
                let f = self.fact(&link);
                let element = f.as_ref().map_or(ELEMENT_NONE, |f| f.element);
                let a = self.tally.attacks.entry(key.clone()).or_default();
                a.line(damage);
                a.link_mana += f.as_ref().map_or(0, |f| f.mana);
                add_element(&mut a.elements, element, damage);
                self.whose.chain = f
                    .and_then(|f| f.chain)
                    .map(|next| (key, next.to_lowercase(), until));
                (element, true, true)
            }
            Source::Proc(weapon, proc) => {
                let element = self.fact(&proc).map_or(ELEMENT_NONE, |f| f.element);
                let key = format!("{PROC_KEY}{weapon}: {proc}");
                self.own_src = Some((key.clone(), damage));
                let a = self.tally.attacks.entry(key).or_default();
                a.hit(damage, false);
                add_element(&mut a.elements, element, damage);
                (element, false, true)
            }
            Source::Shield => {
                // Another shield's line may answer the same blow.
                self.whose.struck = true;
                self.own_src = Some((SHIELD_KEY.to_owned(), damage));
                let a = self.tally.attacks.entry(SHIELD_KEY.to_owned()).or_default();
                a.hit(damage, false);
                (ELEMENT_NONE, false, false)
            }
        };
        let t = &mut self.tally;
        // A shield's sting is no spell of the character's: a kill by it is not a spell kill.
        t.last_spell = spell;
        t.all_hist.add(damage);
        if cast {
            t.cast.add(damage);
        }
        add_element(&mut t.elements, element, damage);
        self.own_line = Some((damage, element));
        self.in_round(damage, now);
    }

    /// A game event the character saw.
    pub fn event(&mut self, ev: &GameEvent, in_combat: bool, now: Instant) {
        self.own_line = None;
        self.cast_seen = None;
        self.own_src = None;
        self.own_area = None;
        // A blow on the character is answered by its shield on the very next line or never:
        // any other line in between (another's blow, a party member's spell) ends it. A prompt
        // is no line of anybody's act.
        if matches!(ev, GameEvent::Prompt { .. }) {
            return;
        }
        let struck = std::mem::take(&mut self.whose.struck);
        if self.spell_event(ev, struck, now) {
            return;
        }
        if is_others_act(ev) {
            self.whose.clear();
        }
        match ev {
            GameEvent::AttackedBy {
                blow: Some(Blow::Hit(_)),
                ..
            } => self.whose.struck = true,
            // A hit with a weapon that casts: its spell's line may follow.
            GameEvent::YouHit { .. } => {
                let proc = self.wielded.as_ref().and_then(|w| {
                    let spell = self.strikes.as_ref()?.weapon_spell(w)?;
                    Some((w.clone(), spell.to_lowercase()))
                });
                self.whose.hit = proc.map(|(w, p)| (w, p, now + ROUND_SPAN));
            }
            _ => {}
        }
        self.attack_event(ev, in_combat, now);
        let t = &mut self.tally;
        match ev {
            GameEvent::YouHit {
                target,
                damage,
                crit,
                backstab,
            } => {
                t.last_spell = false;
                t.all_hist.add(*damage);
                if !*backstab {
                    t.weave_targets.entry(target.to_lowercase()).or_default().0 += 1;
                }
                if *backstab {
                    t.backstab.add(*damage);
                    if *crit {
                        t.backstab_crits += 1;
                    }
                } else if *crit {
                    t.crit.add(*damage);
                } else {
                    t.hit.add(*damage);
                }
                self.in_round(*damage, now);
            }
            GameEvent::YouMiss { dodged, .. } => {
                t.last_spell = false;
                t.misses += 1;
                if *dodged {
                    t.dodged += 1;
                }
                self.in_round(0, now);
            }
            GameEvent::SwingGlanced { .. } => {
                t.last_spell = false;
                t.glances += 1;
                self.in_round(0, now);
            }
            // The character's own opening (1.20): damage on top of the hit before it, in the
            // round, but no blow and no crit of its own.
            GameEvent::Opening {
                who: None,
                target: Some(_),
                damage,
                ..
            } => {
                t.last_spell = false;
                t.openings.add(*damage);
                self.own_src = Some(("opening".to_owned(), *damage));
                self.in_round(*damage, now);
            }
            // The character's own weave (1.20): spell damage after a hit, or one resist roll
            // for the whole proc and no damage.
            GameEvent::Weave {
                who: None,
                target: Some(target),
                damage,
                resisted,
                ..
            } => {
                t.last_spell = true;
                t.weave_targets.entry(target.to_lowercase()).or_default().1 += 1;
                if *resisted {
                    t.weaves_resisted += 1;
                } else {
                    t.weaves.add(*damage);
                }
                self.own_src = Some(("weave".to_owned(), if *resisted { 0 } else { *damage }));
                self.in_round(*damage, now);
            }
            // The character intercepted a blow meant for its ward (1.20 `guard`).
            GameEvent::Intercept { guard: None, .. } => {
                t.intercepts += 1;
                self.dirty = true;
            }
            // A failed cast is an attack cast's miss only in a fight: out of one it is a heal
            // or a blessing.
            GameEvent::CastFailed { .. } | GameEvent::CastResisted if in_combat => {
                t.cast_misses += 1;
                self.in_round(0, now);
            }
            _ => {}
        }
    }

    /// The attack a blow or cast belongs to, and how it came out (C-123).
    fn attack_event(&mut self, ev: &GameEvent, in_combat: bool, now: Instant) {
        match ev {
            GameEvent::YouHit {
                damage,
                crit,
                backstab,
                ..
            } => {
                let key = self.blow_key(Some(*backstab), now);
                self.own_src = Some((key.to_owned(), *damage));
                let a = self.tally.attacks.entry(key.to_owned()).or_default();
                a.hit(*damage, *crit);
            }
            GameEvent::YouMiss { dodged, .. } => {
                let key = self.blow_key(None, now);
                self.own_src = Some((key.to_owned(), 0));
                self.tally
                    .attacks
                    .entry(key.to_owned())
                    .or_default()
                    .miss(*dodged);
            }
            GameEvent::SwingGlanced { .. } => {
                let key = self.blow_key(None, now);
                self.own_src = Some((key.to_owned(), 0));
                self.tally
                    .attacks
                    .entry(key.to_owned())
                    .or_default()
                    .glances += 1;
            }
            GameEvent::CastFailed { spell } if in_combat => {
                self.cast_sent = None;
                // Only an attack spell's failure is a miss: a heal's or a blessing's is not.
                if self.spells.is_empty()
                    || self.spell_by_name(spell.trim()).is_some_and(|s| s.attack)
                {
                    self.cast_attack(spell).resisted += 1;
                }
            }
            GameEvent::CastResisted if in_combat => {
                let name = self
                    .cast_sent
                    .take()
                    .filter(|(_, at)| now.duration_since(*at) <= OUTCOME_WAIT)
                    .map_or_else(|| "a spell".to_owned(), |(n, _)| n);
                self.cast_attack(&name).resisted += 1;
            }
            _ => {}
        }
    }

    /// What a game event says about the monster it names (C-124): `foe` is that monster's name
    /// without adjectives (the session knows the monsters), lower case. The character's blows
    /// and casts at it, its blows at the character, its death in the character's fight and the
    /// exp after.
    pub fn foe_event(&mut self, ev: &GameEvent, foe: Option<&str>, now: Instant) {
        // The fights record (C-160) sees every line, the character's own with their source.
        let own = self.own_src.take();
        if let Some(present) = self.own_area.take()
            && own.is_some()
        {
            self.fights.area_line(present);
        }
        self.fights
            .line(ev, foe, own.as_ref().map(|(k, d)| (k.as_str(), *d)), now);
        // A spell line of the character's own (C-159) carries its element.
        let (dealt, element) = match ev {
            GameEvent::YouHit { damage, .. } => (Some(*damage), ELEMENT_NONE),
            GameEvent::YouMiss { .. } | GameEvent::SwingGlanced { .. } => (Some(0), ELEMENT_NONE),
            _ => self
                .own_line
                .map_or((None, ELEMENT_NONE), |(d, e)| (Some(d), e)),
        };
        if let Some(foe) = foe
            && (dealt.is_some() || matches!(ev, GameEvent::AttackedBy { .. }))
        {
            self.last_foe = Some(foe.to_owned());
        }
        match (ev, foe) {
            (_, Some(foe)) if dealt.is_some() => {
                self.fought.insert(foe.to_owned(), now);
                if let Some(r) = &mut self.round {
                    r.foes.insert(foe.to_owned());
                }
                let f = self.tally.foes.entry(foe.to_owned()).or_default();
                f.dealt += dealt.unwrap_or(0);
                add_element(&mut f.elements, element, dealt.unwrap_or(0));
                self.dirty = true;
            }
            // A monster's spell on the character with an amount (C-159): damage taken from the
            // caster it names, else from the monster it fights.
            (GameEvent::Other(e), _) if e.name == "spell_cast_on_you" => {
                let Some(d) = e.text("dmg").and_then(|d| d.trim().parse::<i64>().ok()) else {
                    return;
                };
                // The spell it names, else every spell that prints the text.
                let element = match &self.strikes {
                    Some(s) => e
                        .text("spell")
                        .and_then(|n| s.spell(n))
                        .map(|f| f.element)
                        .or_else(|| {
                            e.field("msgnum")
                                .and_then(|v| v.as_int())
                                .map(|n| s.message_element(n))
                        })
                        .unwrap_or(ELEMENT_NONE),
                    None => ELEMENT_NONE,
                };
                self.tally.taken.spell(d, element);
                // The monster fought last, only while the fight lasts (as a death's).
                let from = foe.map(str::to_owned).or_else(|| {
                    self.last_foe.clone().filter(|f| {
                        self.fought
                            .get(f)
                            .is_some_and(|at| now.duration_since(*at) <= FOUGHT_WITHIN)
                    })
                });
                if let Some(from) = from {
                    self.tally
                        .foes
                        .entry(from)
                        .or_default()
                        .taken
                        .spell(d, element);
                }
                self.dirty = true;
            }
            (
                GameEvent::AttackedBy {
                    blow: Some(blow), ..
                },
                _,
            ) => {
                self.tally.taken.blow(*blow);
                if let Some(foe) = foe {
                    self.tally
                        .foes
                        .entry(foe.to_owned())
                        .or_default()
                        .taken
                        .blow(*blow);
                }
                self.dirty = true;
            }
            (GameEvent::MonsterDeath { monsters }, _) => {
                self.fought
                    .retain(|_, at| now.duration_since(*at) <= FOUGHT_WITHIN);
                let dead = monsters
                    .iter()
                    .map(|m| m.to_lowercase())
                    .find(|m| self.fought.contains_key(m));
                if let Some(dead) = dead {
                    self.fought.remove(&dead);
                    self.tally.foes.entry(dead.clone()).or_default().kills += 1;
                    self.last_kill = Some((dead, now));
                    self.dirty = true;
                }
            }
            (GameEvent::ExpGain { amount }, _) => {
                if let Some((dead, _)) = self
                    .last_kill
                    .take()
                    .filter(|(_, at)| now.duration_since(*at) <= EXP_AFTER_KILL)
                {
                    self.tally.foes.entry(dead).or_default().exp +=
                        u64::try_from(*amount).unwrap_or(0);
                    self.dirty = true;
                }
            }
            _ => {}
        }
    }

    /// The character's HP and mana now, for the lowest seen.
    pub fn vitals(&mut self, hp: Option<i64>, mana: Option<i64>) {
        let t = &mut self.tally;
        let lower = |low: &mut Option<i64>, v: Option<i64>| match (*low, v) {
            (_, None) => false,
            (Some(l), Some(v)) if v >= l => false,
            (_, v) => {
                *low = v;
                true
            }
        };
        if lower(&mut t.lowest_hp, hp) | lower(&mut t.lowest_mana, mana) {
            self.dirty = true;
        }
    }

    /// A line went to the game, the bot's or typed: a backstab try counts.
    /// Its first blow is the backstab; an attack spell's cast waits for its outcome; a spell
    /// that prints no starting line is started by the command (C-159).
    pub fn sent(&mut self, line: &str, now: Instant) {
        match crate::commands::classify(line).cmd {
            Some(crate::commands::Cmd::Backstab) => {
                self.tally.backstab_tries += 1;
                self.backstab_sent = Some(now);
                self.dirty = true;
            }
            Some(crate::commands::Cmd::Cast) => {
                let short = line.split_whitespace().nth(1).unwrap_or("");
                if let Some(name) = self
                    .spells
                    .iter()
                    .find(|s| s.short.eq_ignore_ascii_case(short))
                    .map(|s| s.name.to_lowercase())
                    && self.fact(&name).is_some_and(|f| !f.start)
                {
                    self.whose.started = Some((vec![name], now + OUTCOME_WAIT));
                    self.whose.chain = None;
                }
                if let Some(s) = self
                    .spells
                    .iter()
                    .find(|s| s.attack && s.short.eq_ignore_ascii_case(short))
                {
                    self.cast_sent = Some((s.name.to_lowercase(), now));
                }
            }
            _ => {}
        }
    }

    /// A monster died; a spell kill when the character's last own line was a spell.
    pub fn kill(&mut self) {
        self.tally.kills += 1;
        if std::mem::take(&mut self.tally.last_spell) {
            self.tally.spell_kills += 1;
        }
        self.dirty = true;
    }

    /// The monsters likely immune to the character's spells: [`NO_WEAVE_HITS`] normal hits or
    /// more and no weave, from a character that has woven into something else.
    fn no_weave(t: &Tally) -> Vec<String> {
        if t.weaves.count + t.weaves_resisted == 0 {
            return Vec::new();
        }
        t.weave_targets
            .iter()
            .filter(|(_, (hits, weaves))| *hits >= NO_WEAVE_HITS && *weaves == 0)
            .map(|(name, _)| name.clone())
            .collect()
    }

    pub fn flee(&mut self, now: Instant) {
        self.tally.flees += 1;
        self.fights.fled(now);
        self.dirty = true;
    }

    /// Where the character is, what here is to be fought (names without adjectives, lower
    /// case, with their hit points in the pack where it gives them) and its HP in percent,
    /// before the next line: for the fights record (C-160).
    pub fn scene(
        &mut self,
        room: Option<fights::Key>,
        foes: Vec<(String, Option<i64>)>,
        hp_percent: Option<i32>,
        now: Instant,
    ) {
        self.fights.scene(room, foes, hp_percent, now);
    }

    /// The character left the realm: its fight is over.
    pub fn left_the_realm(&mut self, now: Instant) {
        self.fights.left(now);
    }

    /// The fights over, to be written (times in unix ms by `to_ms`); with `all` the one just
    /// over whose exp may still come too.
    pub fn take_fights(
        &mut self,
        to_ms: &dyn Fn(Instant) -> i64,
        all: bool,
        now: Instant,
    ) -> Vec<Fight> {
        self.fights.due(now);
        self.fights.take(to_ms, all, now)
    }

    /// The fight going on, its numbers so far.
    pub fn fight_under_way(&self, to_ms: &dyn Fn(Instant) -> i64, now: Instant) -> Option<Fight> {
        self.fights.under_way(to_ms, now)
    }

    /// When a fight goes quiet, or one over has had the time its exp could take.
    pub fn fights_deadline(&self) -> Option<Instant> {
        self.fights.deadline()
    }

    /// For the `stats` message: `None` when nothing has been counted since the reset.
    pub fn to_wire(&self) -> Option<CombatStats> {
        Self::wire(&self.tally)
    }

    /// The numbers kept, for a snapshot or a window (C-125).
    pub fn tally_now(&self) -> &Tally {
        &self.tally
    }

    /// The `stats` message's numbers of `t`; `None` when nothing was counted.
    pub fn wire(t: &Tally) -> Option<CombatStats> {
        if t.is_empty() {
            return None;
        }
        let swings = t.swings();
        let landed = t.landed();
        let rows = [
            ("hit", &t.hit),
            ("crit", &t.crit),
            ("backstab", &t.backstab),
            ("cast", &t.cast),
        ]
        .into_iter()
        .filter(|(_, d)| d.count > 0)
        .map(|(k, d)| d.row(k, swings))
        // Openings and weaves come after a normal hit: their share is of those.
        .chain(
            [("opening", &t.openings), ("weave", &t.weaves)]
                .into_iter()
                .filter(|(_, d)| d.count > 0)
                .map(|(k, d)| d.row(k, t.hit.count + t.crit.count)),
        )
        .collect();
        // A chain's links are lines, not casts (C-159): the casts are the cast rows' own,
        // where a tally has them.
        let casts: u64 = t
            .attacks
            .iter()
            .filter(|(k, _)| k.starts_with(CAST_KEY))
            .map(|(_, a)| a.hits)
            .sum();
        let casts = if casts > 0 { casts } else { t.cast.count };
        Some(CombatStats {
            since: crate::stats::rfc3339_at(t.since),
            swings,
            accuracy_per_mille: per_mille(landed, swings),
            crit_rate_per_mille: per_mille(t.crit.count + t.backstab_crits, landed),
            rows,
            misses: t.misses,
            dodged: t.dodged,
            glances: t.glances,
            backstab_tries: t.backstab_tries,
            backstab_crits: t.backstab_crits,
            cast_misses: t.cast_misses,
            cast_accuracy_per_mille: per_mille(casts, casts + t.cast_misses),
            round: (t.round.count > 0).then(|| t.round.row("round", 0)),
            kills: t.kills,
            flees: t.flees,
            lowest_hp: t.lowest_hp,
            lowest_mana: t.lowest_mana,
            weaves_resisted: t.weaves_resisted,
            spell_kills: t.spell_kills,
            intercepts: t.intercepts,
            no_weave: Self::no_weave(t),
            attacks: Self::attack_rows(t),
            taken: (t.taken.blows() + t.taken.spells.count > 0).then(|| t.taken.row()),
            monsters: t
                .foes
                .iter()
                .map(|(name, f)| FoeRow {
                    name: name.clone(),
                    kills: f.kills,
                    exp: f.exp,
                    rounds: f.rounds,
                    dealt: f.dealt,
                    taken: f.taken.damage.sum + f.taken.spells.sum,
                    blows: f.taken.blows(),
                    hits: f.taken.hits,
                    elements: element_rows(&f.elements),
                })
                .collect(),
            elements: element_rows(&t.elements),
        })
    }

    /// The attacks tried at all: the swing, the backstab, the spells by name, the weapons'
    /// spells, then the shield.
    fn attack_rows(t: &Tally) -> Vec<AttackRow> {
        let a = &t.attacks;
        let keyed = |prefix: &'static str| {
            a.iter()
                .filter(move |(k, _)| k.starts_with(prefix))
                .map(|(k, x)| (k.as_str(), x))
        };
        [SWING_KEY, BACKSTAB_KEY]
            .into_iter()
            .filter_map(|k| a.get(k).map(|x| (k, x)))
            .chain(keyed(CAST_KEY))
            .chain(keyed(PROC_KEY))
            .chain(a.get(SHIELD_KEY).map(|x| (SHIELD_KEY, x)))
            .filter(|(_, x)| x.tries() > 0)
            .map(|(k, x)| x.row(k))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(damage: i64) -> GameEvent {
        GameEvent::YouHit {
            target: "rat".into(),
            damage,
            crit: false,
            backstab: false,
        }
    }

    fn miss(dodged: bool) -> GameEvent {
        GameEvent::YouMiss {
            target: "rat".into(),
            dodged,
        }
    }

    #[tokio::test(start_paused = true)]
    async fn each_kind_of_blow_counts_with_its_damage() {
        let t0 = Instant::now();
        let mut c = CombatTally::load(None, 1000);
        c.event(&hit(4), true, t0);
        c.event(&hit(10), true, t0);
        c.event(
            &GameEvent::YouHit {
                target: "rat".into(),
                damage: 34,
                crit: true,
                backstab: false,
            },
            true,
            t0,
        );
        c.event(
            &GameEvent::YouHit {
                target: "rat".into(),
                damage: 90,
                crit: true,
                backstab: true,
            },
            true,
            t0,
        );
        c.event(&miss(false), true, t0);
        c.event(&miss(true), true, t0);
        c.event(
            &GameEvent::SwingGlanced {
                target: "ooze".into(),
            },
            true,
            t0,
        );
        let t = c.tally();
        assert_eq!(
            (t.hit.count, t.hit.min, t.hit.max, t.hit.sum),
            (2, 4, 10, 14)
        );
        assert_eq!((t.crit.count, t.crit.max), (1, 34));
        assert_eq!((t.backstab.count, t.backstab_crits), (1, 1));
        assert_eq!((t.misses, t.dodged, t.glances), (2, 1, 1));
        let w = c.to_wire().unwrap();
        // 7 swings, 5 landed; 2 crits (one a backstab's) of the 5.
        assert_eq!(w.swings, 7);
        assert_eq!(w.accuracy_per_mille, 714);
        assert_eq!(w.crit_rate_per_mille, 400);
        let kinds: Vec<_> = w.rows.iter().map(|r| r.kind.as_str()).collect();
        assert_eq!(kinds, ["hit", "crit", "backstab"]);
        assert_eq!(w.rows[0].avg_tenths, 70);
        assert_eq!(w.rows[0].per_mille, 285);
    }

    #[tokio::test(start_paused = true)]
    async fn rounds_are_the_lines_that_come_together() {
        let t0 = Instant::now();
        let mut c = CombatTally::load(None, 0);
        // Round 1: two blows at once; round 2, 5 s on: a miss only; round 3: a blow and a cast.
        c.event(&hit(5), true, t0);
        c.event(&hit(7), true, t0 + Duration::from_millis(30));
        c.event(&miss(false), true, t0 + Duration::from_secs(5));
        c.event(&hit(20), true, t0 + Duration::from_secs(10));
        c.event(
            &GameEvent::SpellCast {
                spell: "mmis".into(),
                target: Some("rat".into()),
                damage: 8,
            },
            true,
            t0 + Duration::from_secs(10),
        );
        // The third closes when its time is up.
        assert_eq!(c.tally().round.count, 2);
        c.close_round_if_due(t0 + Duration::from_secs(13));
        let r = c.tally().round;
        assert_eq!((r.count, r.min, r.max, r.sum), (3, 0, 28, 40));
    }

    #[tokio::test(start_paused = true)]
    async fn a_failed_cast_misses_only_in_a_fight() {
        let t0 = Instant::now();
        let mut c = CombatTally::load(None, 0);
        c.event(
            &GameEvent::CastFailed {
                spell: "bless".into(),
            },
            false,
            t0,
        );
        assert_eq!(c.tally().cast_misses, 0);
        c.event(&GameEvent::CastResisted, true, t0);
        c.event(
            &GameEvent::SpellCast {
                spell: "mmis".into(),
                target: None,
                damage: 12,
            },
            true,
            t0,
        );
        let w = c.to_wire().unwrap();
        assert_eq!(w.cast_misses, 1);
        assert_eq!(w.cast_accuracy_per_mille, 500);
    }

    #[tokio::test(start_paused = true)]
    async fn the_tally_survives_the_store_and_resets_to_zero() {
        let t0 = Instant::now();
        let mut c = CombatTally::load(None, 0);
        c.event(&hit(9), true, t0);
        c.sent("bs rat", t0);
        c.sent("attack rat", t0);
        c.kill();
        c.flee(t0);
        c.vitals(Some(40), Some(10));
        c.vitals(Some(55), Some(4));
        c.close_round_if_due(t0 + ROUND_SPAN);
        assert!(c.dirty());
        let back = CombatTally::load(Some(&c.to_json()), 99);
        assert_eq!(back.tally(), c.tally());
        let t = back.tally();
        assert_eq!((t.backstab_tries, t.kills, t.flees), (1, 1, 1));
        assert_eq!((t.lowest_hp, t.lowest_mana), (Some(40), Some(4)));
        c.reset(500);
        assert_eq!(c.tally().since, 500);
        assert!(c.to_wire().is_none(), "nothing counted since the reset");
    }

    fn opening(who: Option<&str>, damage: i64) -> GameEvent {
        GameEvent::Opening {
            who: who.map(Into::into),
            target: Some("giant rat".into()),
            verb: "slash".into(),
            damage,
        }
    }

    fn weave(target: &str, damage: i64, resisted: bool) -> GameEvent {
        GameEvent::Weave {
            who: None,
            target: Some(target.into()),
            spell: "meteor swarm".into(),
            damage,
            resisted,
        }
    }

    #[tokio::test(start_paused = true)]
    async fn an_opening_is_damage_but_no_blow() {
        let t0 = Instant::now();
        let mut c = CombatTally::load(None, 0);
        c.event(&hit(7), true, t0);
        c.event(&opening(None, 31), true, t0);
        // Another Thief's opening is not this character's.
        c.event(&opening(Some("Thornwyn"), 23), true, t0);
        c.close_round_if_due(t0 + ROUND_SPAN);
        let t = c.tally();
        assert_eq!((t.openings.count, t.openings.sum), (1, 31));
        assert_eq!((t.hit.count, t.crit.count), (1, 0));
        assert_eq!(t.round.sum, 38, "the round's damage has the opening");
        let w = c.to_wire().unwrap();
        assert_eq!(w.swings, 1, "an opening is no swing");
        assert_eq!(w.crit_rate_per_mille, 0);
        let opening = w.rows.iter().find(|r| r.kind == "opening").unwrap();
        assert_eq!(
            (opening.count, opening.per_mille),
            (1, 1000),
            "one per normal hit"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn weaves_resists_and_a_spell_kill() {
        let t0 = Instant::now();
        let mut c = CombatTally::load(None, 0);
        c.event(&hit(10), true, t0);
        c.event(&weave("giant rat", 75, false), true, t0);
        c.event(&hit(10), true, t0 + Duration::from_secs(5));
        c.event(
            &weave("giant rat", 0, false),
            true,
            t0 + Duration::from_secs(5),
        );
        c.event(&hit(10), true, t0 + Duration::from_secs(10));
        c.event(
            &weave("giant rat", 0, true),
            true,
            t0 + Duration::from_secs(10),
        );
        c.event(&hit(10), true, t0 + Duration::from_secs(15));
        c.event(
            &weave("giant rat", 40, false),
            true,
            t0 + Duration::from_secs(15),
        );
        c.kill();
        // A kill by a blow is no spell kill.
        c.event(&hit(10), true, t0 + Duration::from_secs(20));
        c.kill();
        let t = c.tally();
        assert_eq!((t.weaves.count, t.weaves.sum, t.weaves.min), (3, 115, 0));
        assert_eq!(t.weaves_resisted, 1);
        assert_eq!((t.kills, t.spell_kills), (2, 1));
        let w = c.to_wire().unwrap();
        assert_eq!(w.swings, 5, "weaves are no swings");
        assert_eq!((w.weaves_resisted, w.spell_kills), (1, 1));
        let row = w.rows.iter().find(|r| r.kind == "weave").unwrap();
        assert_eq!((row.count, row.per_mille), (3, 600));
    }

    #[tokio::test(start_paused = true)]
    async fn the_round_goes_on_after_a_stab() {
        let t0 = Instant::now();
        let mut c = CombatTally::load(None, 0);
        c.event(
            &GameEvent::YouHit {
                target: "giant rat".into(),
                damage: 140,
                crit: true,
                backstab: true,
            },
            true,
            t0,
        );
        c.event(&hit(8), true, t0 + Duration::from_millis(20));
        c.event(
            &GameEvent::YouHit {
                target: "giant rat".into(),
                damage: 30,
                crit: true,
                backstab: false,
            },
            true,
            t0 + Duration::from_millis(40),
        );
        c.close_round_if_due(t0 + ROUND_SPAN);
        let t = c.tally();
        assert_eq!((t.backstab.count, t.backstab_crits), (1, 1));
        assert_eq!((t.hit.count, t.crit.count), (1, 1));
        assert_eq!((t.round.count, t.round.sum), (1, 178));
    }

    #[tokio::test(start_paused = true)]
    async fn intercepts_count_for_the_guard_only() {
        let t0 = Instant::now();
        let mut c = CombatTally::load(None, 0);
        c.event(
            &GameEvent::Intercept {
                guard: None,
                monster: "orc".into(),
                ward: Some("Mirelle".into()),
            },
            true,
            t0,
        );
        // The ward's view and the room's: not this character's blows.
        c.event(
            &GameEvent::Intercept {
                guard: Some("Brannoc".into()),
                monster: "orc".into(),
                ward: None,
            },
            true,
            t0,
        );
        c.event(
            &GameEvent::Intercept {
                guard: Some("Brannoc".into()),
                monster: "orc".into(),
                ward: Some("Mirelle".into()),
            },
            true,
            t0,
        );
        assert_eq!(c.tally().intercepts, 1);
        assert_eq!(c.to_wire().unwrap().intercepts, 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_monster_never_woven_into_is_listed() {
        let t0 = Instant::now();
        let mut c = CombatTally::load(None, 0);
        for _ in 0..NO_WEAVE_HITS {
            c.event(
                &GameEvent::YouHit {
                    target: "Ghost".into(),
                    damage: 5,
                    crit: false,
                    backstab: false,
                },
                true,
                t0,
            );
        }
        assert!(
            c.to_wire().unwrap().no_weave.is_empty(),
            "no weave anywhere yet: not a weaver"
        );
        c.event(&hit(5), true, t0);
        c.event(&weave("rat", 12, false), true, t0);
        assert_eq!(c.to_wire().unwrap().no_weave, ["ghost"]);
    }

    fn spells() -> Vec<KnownSpell> {
        let s = |short: &str, name: &str, mana, attack| KnownSpell {
            short: short.into(),
            name: name.into(),
            mana,
            attack,
        };
        vec![
            s("godw", "god's wrath", 14, true),
            s("mihe", "minor healing", 2, false),
        ]
    }

    fn row<'a>(w: &'a CombatStats, kind: &str) -> &'a AttackRow {
        w.attacks
            .iter()
            .find(|r| r.kind == kind || r.name.as_deref() == Some(kind))
            .unwrap()
    }

    #[tokio::test(start_paused = true)]
    async fn a_backstab_counts_its_misses_and_glances() {
        let t0 = Instant::now();
        let mut c = CombatTally::load(None, 0);
        // A stab that lands, one that misses, one the armour takes, and one that became a
        // plain attack (the monster was already fighting).
        c.sent("bs rat", t0);
        c.event(
            &GameEvent::YouHit {
                target: "rat".into(),
                damage: 120,
                crit: true,
                backstab: true,
            },
            true,
            t0,
        );
        c.event(&hit(6), true, t0);
        c.sent("bs rat", t0 + Duration::from_secs(20));
        c.event(&miss(true), true, t0 + Duration::from_secs(21));
        c.event(&miss(false), true, t0 + Duration::from_secs(21));
        c.sent("bs rat", t0 + Duration::from_secs(40));
        c.event(
            &GameEvent::SwingGlanced {
                target: "rat".into(),
            },
            true,
            t0 + Duration::from_secs(41),
        );
        c.sent("bs rat", t0 + Duration::from_secs(60));
        c.event(&hit(9), true, t0 + Duration::from_secs(61));
        // A bs long ago has no say over a miss now.
        c.sent("bs rat", t0 + Duration::from_secs(80));
        c.event(&miss(false), true, t0 + Duration::from_secs(95));
        let w = c.to_wire().unwrap();
        let bs = row(&w, "backstab");
        assert_eq!(
            (
                bs.tries, bs.hits, bs.crits, bs.misses, bs.dodged, bs.glances
            ),
            (3, 1, 1, 1, 1, 1)
        );
        assert_eq!((bs.min, bs.max), (120, 120));
        let sw = row(&w, "swing");
        assert_eq!((sw.tries, sw.hits, sw.misses), (4, 2, 2));
        assert_eq!(w.attacks[0].kind, "swing", "the swing first");
    }

    #[tokio::test(start_paused = true)]
    async fn a_spell_counts_its_resists_and_its_damage_per_mana() {
        let t0 = Instant::now();
        let mut c = CombatTally::load(None, 0);
        c.know_spells(spells());
        let cast = |damage| GameEvent::SpellCast {
            spell: "god's wrath".into(),
            target: Some("orc".into()),
            damage,
        };
        c.sent("c godw orc", t0);
        c.event(&cast(30), true, t0);
        c.sent("c godw orc", t0);
        c.event(&cast(40), true, t0);
        c.sent("c godw orc", t0);
        c.event(&GameEvent::CastResisted, true, t0);
        c.event(
            &GameEvent::CastFailed {
                spell: "god's wrath".into(),
            },
            true,
            t0,
        );
        // A heal failing in a fight is no attack's miss.
        c.event(
            &GameEvent::CastFailed {
                spell: "minor healing".into(),
            },
            true,
            t0,
        );
        let w = c.to_wire().unwrap();
        let g = row(&w, "god's wrath");
        assert_eq!(g.kind, "cast");
        assert_eq!((g.tries, g.hits, g.resisted), (4, 2, 2));
        // 70 damage for 2 casts of 14 mana and 2 misses of half that: 1.66 a mana.
        assert_eq!((g.mana, g.per_mana_hundredths), (42, 166));
        assert_eq!(w.attacks.len(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn rounds_and_every_hit_go_in_the_histograms() {
        let t0 = Instant::now();
        let mut c = CombatTally::load(None, 0);
        c.event(&hit(5), true, t0);
        c.event(&hit(5), true, t0);
        c.event(&hit(8), true, t0 + Duration::from_secs(5));
        c.close_round_if_due(t0 + Duration::from_secs(10));
        let t = c.tally();
        assert_eq!(t.all_hist.0, BTreeMap::from([(5, 2), (8, 1)]));
        assert_eq!(t.round_hist.0, BTreeMap::from([(10, 1), (8, 1)]));
        assert_eq!(t.attacks[SWING_KEY].hist.0.get(&5), Some(&2));
        let back = CombatTally::load(Some(&c.to_json()), 0);
        assert_eq!(back.tally(), t, "kept in the store");
    }

    /// The session's order: the tally, then the monster's part.
    fn both(c: &mut CombatTally, ev: &GameEvent, foe: Option<&str>, now: Instant) {
        c.event(ev, true, now);
        c.foe_event(ev, foe, now);
    }

    fn blow(name: &str, blow: Blow) -> GameEvent {
        GameEvent::AttackedBy {
            name: name.into(),
            blow: Some(blow),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn blows_taken_count_how_they_came_out() {
        let t0 = Instant::now();
        let mut c = CombatTally::load(None, 0);
        for b in [
            Blow::Hit(12),
            Blow::Hit(30),
            Blow::Miss,
            Blow::Dodged,
            Blow::Deflected,
        ] {
            both(&mut c, &blow("nasty salamander", b), Some("salamander"), t0);
        }
        // A player moving to attack is no blow.
        both(
            &mut c,
            &GameEvent::AttackedBy {
                name: "Bob".into(),
                blow: None,
            },
            Some("bob"),
            t0,
        );
        let w = c.to_wire().expect("blows taken are something counted");
        let t = w.taken.unwrap();
        assert_eq!(
            (t.blows, t.hits, t.misses, t.dodged, t.deflected),
            (5, 2, 1, 1, 1)
        );
        assert_eq!((t.min, t.max, t.avg_tenths), (12, 30, 210));
        assert_eq!(w.monsters.len(), 1);
        assert_eq!(
            (w.monsters[0].blows, w.monsters[0].hits, w.monsters[0].taken),
            (5, 2, 42)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_monster_counts_its_rounds_its_death_and_the_exp_after() {
        let t0 = Instant::now();
        let mut c = CombatTally::load(None, 0);
        let s = Duration::from_secs;
        both(&mut c, &hit(40), Some("salamander"), t0);
        both(&mut c, &miss(false), Some("salamander"), t0 + s(5));
        both(&mut c, &hit(60), Some("salamander"), t0 + s(10));
        both(
            &mut c,
            &blow("small salamander", Blow::Hit(8)),
            Some("salamander"),
            t0 + s(10),
        );
        c.close_round_if_due(t0 + s(13));
        // The death text names every monster it belongs to; the one fought is the kill.
        both(
            &mut c,
            &GameEvent::MonsterDeath {
                monsters: vec!["fire lizard".into(), "Salamander".into()],
            },
            None,
            t0 + s(13),
        );
        both(
            &mut c,
            &GameEvent::ExpGain { amount: 1500 },
            None,
            t0 + s(13),
        );
        // Exp with no death of the character's fight before it goes to no monster.
        both(&mut c, &GameEvent::ExpGain { amount: 99 }, None, t0 + s(14));
        // A death of a monster the character never struck is not its kill.
        both(
            &mut c,
            &GameEvent::MonsterDeath {
                monsters: vec!["giant rat".into()],
            },
            None,
            t0 + s(15),
        );
        let f = &c.tally().foes["salamander"];
        assert_eq!(
            (f.kills, f.exp, f.rounds, f.dealt, f.taken.damage.sum),
            (1, 1500, 3, 100, 8)
        );
        assert_eq!(c.tally().foes.len(), 1);
        let back = CombatTally::load(Some(&c.to_json()), 0);
        assert_eq!(back.tally(), c.tally(), "kept in the store");
    }

    #[test]
    fn a_tally_kept_before_1_20_loads() {
        let old = r#"{"since":5,"hit":{"count":1,"min":4,"max":4,"sum":4},
            "crit":{"count":0,"min":0,"max":0,"sum":0},
            "backstab":{"count":0,"min":0,"max":0,"sum":0},"backstab_crits":0,
            "backstab_tries":0,"glances":0,"misses":0,"dodged":0,
            "cast":{"count":0,"min":0,"max":0,"sum":0},"cast_misses":0,
            "round":{"count":0,"min":0,"max":0,"sum":0},"kills":3,"flees":0,
            "lowest_hp":null,"lowest_mana":null}"#;
        let c = CombatTally::load(Some(old), 99);
        let t = c.tally();
        assert_eq!((t.since, t.hit.count, t.kills), (5, 1, 3));
        assert_eq!((t.openings.count, t.weaves.count, t.intercepts), (0, 0, 0));
    }
}
