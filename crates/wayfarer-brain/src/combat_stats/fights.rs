//! The fights record (C-160, docs/brain.md "The fights record"): a row for every fight the
//! character was in, written when it ends: when and where, what the room held, its rounds,
//! the character's damage by source, what it took, the kills and the exp after them, how it
//! ended, who opened it and with what, and each death with what the character's lines did to
//! the monster, for the overkill. [`fight_stats`] answers a `fights_request` from the rows of
//! a character or of its party.
//!
//! The [`FightLog`] is fed by the combat numbers ([`super::CombatTally`]), which know whose
//! each line is; the session tells it the room and what in it is to be fought before each
//! line ([`FightLog::scene`]).

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::time::Instant;
use wayfarer_parse::typed::{Blow, GameEvent};
use wayfarer_proto::{
    FIGHT_MARKS, FIGHT_POINTS, FIGHT_ROWS, FightGroup, FightMark, FightMarkKind, FightMinute,
    FightOpener, FightResult, FightRow, FightStats, MemberDamage, ROUND_MS, RoomKey, RoundsBin,
    SourceDamage,
};

use super::{EXP_AFTER_KILL, ROUND_SPAN, split_key};

/// A room: (map, room).
pub type Key = (i64, i64);

/// A fight with no line of the character's and no blow at it for this long is over: three
/// rounds. With nothing left here to fight it was cleared; else the character left it be.
pub const FIGHT_LAPSE: Duration = Duration::from_secs(15);

/// Two members' rows are one party fight when they started in the same room within this many
/// milliseconds: a round.
pub const SAME_FIGHT_MS: i64 = 5000;

/// One source's part of a fight: its damage and its lines (a miss is a line of no damage).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub damage: i64,
    pub lines: u32,
    /// Its lines that were an area spell's (C-172), their damage, and that damage counted
    /// once for each monster the room held at the line: the estimate of what they did.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub area_lines: u32,
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub area_damage: i64,
    #[serde(default, skip_serializing_if = "is_zero_i64")]
    pub area_about: i64,
}

impl Source {
    fn add(&mut self, o: &Source) {
        self.damage += o.damage;
        self.lines += o.lines;
        self.area_lines += o.area_lines;
        self.area_damage += o.area_damage;
        self.area_about += o.area_about;
    }

    /// The estimate of its damage with what its area lines did not show; `None` with none.
    pub fn about(&self) -> Option<i64> {
        (self.area_lines > 0).then(|| self.damage - self.area_damage + self.area_about)
    }
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

fn is_zero_i64(n: &i64) -> bool {
    *n == 0
}

/// A monster that died in the fight, and what the character's lines did to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Death {
    /// Without adjectives, lower case.
    pub name: String,
    /// Its hit points in the pack (its maximum), when the pack gives one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hp: Option<i64>,
    /// The character's damage to it since the last death of that name in the fight.
    pub dealt: i64,
    /// The damage of the character's last line on it, and when (unix ms); none if it never
    /// struck it.
    pub last: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_ms: Option<i64>,
    /// No line that names nobody (an area spell) did damage while it was here: what it took is
    /// all in `dealt` (from the character).
    pub whole: bool,
}

/// One fight of one character, as kept in the store (`fights.record`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fight {
    /// Unix milliseconds.
    pub started_ms: i64,
    pub ended_ms: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room: Option<Key>,
    /// What the room held to fight, the most of each name seen at once.
    pub monsters: BTreeMap<String, u32>,
    /// Rounds with a line of the character's or a blow at it.
    pub rounds: u32,
    /// The character's damage by source: the keys of [`super::Tally::attacks`] (`swing`,
    /// `backstab`, `cast:<spell>`, `proc:<item>: <spell>`, `shield`), `opening` and `weave`.
    pub sources: BTreeMap<String, Source>,
    pub taken: i64,
    pub kills: u32,
    pub exp: u64,
    pub result: FightResult,
    /// The source of the character's first line, and its lines in that round.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opener: Option<String>,
    #[serde(default)]
    pub opener_lines: u32,
    /// When the character's first line came (unix ms).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_ms: Option<i64>,
    /// The character's HP (percent) at the end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hp_percent: Option<i32>,
    #[serde(default)]
    pub deaths: Vec<Death>,
}

impl Fight {
    /// The character's damage.
    pub fn damage(&self) -> i64 {
        self.sources.values().map(|s| s.damage).sum()
    }

    /// The character's overkill alone: see [`overkill`].
    pub fn overkill(&self) -> Option<i64> {
        joined_overkill(&[self])
    }

    /// What the room held, `2 lava elemental, fire giant`.
    pub fn held(&self) -> String {
        held(&self.monsters)
    }
}

/// The damage of the killing line beyond the hit points the monster had left: known only
/// where the pack gives its hit points (`hp`), the lines counted in `dealt` are all the damage
/// it took (`whole`), and they add up (`dealt` reaches `hp`, and did not before the killing
/// line, of `last`). Hit points in the pack are a maximum: a monster that regenerated or was
/// hurt before makes it wrong by that much.
pub fn overkill(hp: Option<i64>, dealt: i64, last: i64, whole: bool) -> Option<i64> {
    let hp = hp.filter(|h| *h > 0)?;
    (whole && last > 0 && dealt >= hp && dealt - last < hp).then_some(dealt - hp)
}

/// The overkill of fights that are one (a party's members' rows): each death is matched by
/// its name and its place among the deaths of that name; its damage is everybody's, its
/// killing line the last struck (the killer's). The sum over the deaths where it is known;
/// `None` where none is.
fn joined_overkill(fights: &[&Fight]) -> Option<i64> {
    let mut deaths: BTreeMap<(String, usize), Vec<&Death>> = BTreeMap::new();
    for f in fights {
        let mut nth: BTreeMap<&str, usize> = BTreeMap::new();
        for d in &f.deaths {
            let n = nth.entry(&d.name).or_default();
            deaths.entry((d.name.clone(), *n)).or_default().push(d);
            *n += 1;
        }
    }
    let mut sum = None;
    for parts in deaths.values() {
        let Some(killer) = parts
            .iter()
            .filter(|d| d.last_ms.is_some())
            .max_by_key(|d| d.last_ms)
        else {
            continue;
        };
        let dealt = parts.iter().map(|d| d.dealt).sum();
        let whole = parts.iter().all(|d| d.whole);
        let hp = parts.iter().find_map(|d| d.hp);
        if let Some(o) = overkill(hp, dealt, killer.last, whole) {
            *sum.get_or_insert(0) += o;
        }
    }
    sum
}

/// `2 lava elemental, fire giant`.
fn held(monsters: &BTreeMap<String, u32>) -> String {
    monsters
        .iter()
        .map(|(name, n)| {
            if *n > 1 {
                format!("{n} {name}")
            } else {
                name.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The character's damage to one monster since the last death of its name.
#[derive(Debug, Clone, Default)]
struct Struck {
    dealt: i64,
    last: i64,
    last_at: Option<Instant>,
}

/// A fight going on, or over and not yet written.
#[derive(Debug, Clone)]
struct Open {
    started: Instant,
    ended: Option<Instant>,
    /// The last line of the fight: the character's or a blow at it.
    last_line: Option<Instant>,
    round_start: Option<Instant>,
    rounds: u32,
    room: Option<Key>,
    monsters: BTreeMap<String, u32>,
    sources: BTreeMap<String, Source>,
    taken: i64,
    kills: u32,
    exp: u64,
    result: FightResult,
    opener: Option<String>,
    opener_lines: u32,
    opener_round: u32,
    first: Option<Instant>,
    hp_percent: Option<i32>,
    deaths: Vec<(Death, Option<Instant>)>,
    struck: BTreeMap<String, Struck>,
    /// Names whose damage taken is not all known: here when a line that names nobody did
    /// damage, or struck while more than one of the name was here.
    tainted: BTreeSet<String>,
    last_death: Option<Instant>,
}

impl Open {
    fn new(now: Instant, room: Option<Key>, foes: &[(String, Option<i64>)]) -> Self {
        let mut f = Open {
            started: now,
            ended: None,
            last_line: None,
            round_start: None,
            rounds: 0,
            room,
            monsters: BTreeMap::new(),
            sources: BTreeMap::new(),
            taken: 0,
            kills: 0,
            exp: 0,
            result: FightResult::UnderWay,
            opener: None,
            opener_lines: 0,
            opener_round: 0,
            first: None,
            hp_percent: None,
            deaths: Vec::new(),
            struck: BTreeMap::new(),
            tainted: BTreeSet::new(),
            last_death: None,
        };
        f.saw(foes);
        f
    }

    /// The monsters to fight here now: the most of each name seen at once.
    fn saw(&mut self, foes: &[(String, Option<i64>)]) {
        let mut now: BTreeMap<&str, u32> = BTreeMap::new();
        for (name, _) in foes {
            *now.entry(name).or_default() += 1;
        }
        for (name, n) in now {
            let had = self.monsters.entry(name.to_owned()).or_default();
            *had = (*had).max(n);
        }
    }

    /// A line of the fight: a new round when it comes [`ROUND_SPAN`] after the round's first.
    fn line(&mut self, now: Instant) {
        if self
            .round_start
            .is_none_or(|s| now.duration_since(s) >= ROUND_SPAN)
        {
            self.rounds += 1;
            self.round_start = Some(now);
        }
        self.last_line = Some(now);
    }

    fn named(&mut self, name: &str) {
        self.monsters.entry(name.to_owned()).or_insert(1);
    }

    fn to_fight(&self, to_ms: &dyn Fn(Instant) -> i64, now: Instant) -> Fight {
        Fight {
            started_ms: to_ms(self.started),
            ended_ms: to_ms(self.ended.unwrap_or(now)),
            room: self.room,
            monsters: self.monsters.clone(),
            rounds: self.rounds,
            sources: self.sources.clone(),
            taken: self.taken,
            kills: self.kills,
            exp: self.exp,
            result: self.result,
            opener: self.opener.clone(),
            opener_lines: self.opener_lines,
            first_ms: self.first.map(to_ms),
            hp_percent: self.hp_percent,
            deaths: self
                .deaths
                .iter()
                .map(|(d, at)| Death {
                    last_ms: at.map(to_ms),
                    ..d.clone()
                })
                .collect(),
        }
    }
}

/// The character's fights: the one going on, the one just over (its exp may still come), and
/// those over to be written.
#[derive(Debug, Default)]
pub struct FightLog {
    open: Option<Open>,
    closing: Option<Open>,
    done: Vec<Open>,
    /// The room and what in it is to be fought, as the session last said.
    room: Option<Key>,
    foes: Vec<(String, Option<i64>)>,
    hp_percent: Option<i32>,
    /// The next line is an area spell's, cast with this many monsters in the room (C-172).
    area: Option<u64>,
}

impl FightLog {
    /// The next own line is an area spell's, cast with `present` monsters in the room: its
    /// damage was done to each of them, and only the first's shows.
    pub fn area_line(&mut self, present: u64) {
        self.area = Some(present);
    }

    /// Where the character is and what here is to be fought (monsters by name without
    /// adjectives, lower case, with their hit points in the pack where it gives one), and its
    /// HP in percent, before the next line. A fight whose room is left is over (`left`); one
    /// with a death and nothing more here to fight is cleared.
    pub fn scene(
        &mut self,
        room: Option<Key>,
        foes: Vec<(String, Option<i64>)>,
        hp_percent: Option<i32>,
        now: Instant,
    ) {
        self.room = room;
        self.foes = foes;
        self.hp_percent = hp_percent.or(self.hp_percent);
        let Some(f) = &mut self.open else { return };
        if let (Some(was), Some(here)) = (f.room, room)
            && was != here
        {
            self.end(FightResult::Left, now);
            return;
        }
        f.room = f.room.or(room);
        f.saw(&self.foes);
        if self.foes.is_empty() && f.kills > 0 {
            let at = f.last_death.unwrap_or(now);
            self.end(FightResult::Cleared, at);
        }
    }

    /// A game event, with the monster it names (`foe`, as in the scene) and, when it is one of
    /// the character's own lines, its source and damage.
    pub fn line(
        &mut self,
        ev: &GameEvent,
        foe: Option<&str>,
        own: Option<(&str, i64)>,
        now: Instant,
    ) {
        let area = self.area.take();
        self.due(now);
        if matches!(ev, GameEvent::YouKilled) {
            if self.open.is_some() {
                self.end(FightResult::Died, now);
            }
            return;
        }
        let blow = matches!(ev, GameEvent::AttackedBy { blow: Some(_), .. });
        if self.open.is_none() && (own.is_some() || blow || *ev == GameEvent::CombatEngaged) {
            self.release();
            self.open = Some(Open::new(now, self.room, &self.foes));
        }
        if let GameEvent::ExpGain { amount } = ev {
            let amount = u64::try_from(*amount).unwrap_or(0);
            let recent = |f: &Open| {
                f.last_death
                    .is_some_and(|at| now.duration_since(at) <= EXP_AFTER_KILL)
            };
            if let Some(f) = self.open.as_mut().filter(|f| recent(f)) {
                f.exp += amount;
            } else if let Some(f) = self.closing.as_mut().filter(|f| recent(f)) {
                f.exp += amount;
            }
            return;
        }
        let Some(f) = &mut self.open else { return };
        if let Some((key, damage)) = own {
            f.line(now);
            let s = f.sources.entry(key.to_owned()).or_default();
            s.damage += damage;
            s.lines += 1;
            if let Some(present) = area {
                s.area_lines += 1;
                s.area_damage += damage;
                s.area_about += damage * i64::try_from(present.max(1)).unwrap_or(1);
            }
            match &f.opener {
                None => {
                    f.opener = Some(key.to_owned());
                    f.opener_lines = 1;
                    f.opener_round = f.rounds;
                    f.first = Some(now);
                }
                Some(o) if o == key && f.rounds == f.opener_round => f.opener_lines += 1,
                Some(_) => {}
            }
            match foe {
                Some(name) => {
                    f.named(name);
                    // Struck is kept by name: with two of a name here, which one took this
                    // blow is unknown, so neither's overkill is all known.
                    let here = self.foes.iter().filter(|(n, _)| n == name).count();
                    if here > 1 || f.monsters.get(name).is_some_and(|n| *n > 1) {
                        f.tainted.insert(name.to_owned());
                    }
                    let s = f.struck.entry(name.to_owned()).or_default();
                    s.dealt += damage;
                    if damage > 0 {
                        s.last = damage;
                        s.last_at = Some(now);
                    }
                }
                // An area spell's line names nobody: what each monster here took is unknown.
                None if damage > 0 => {
                    let here = self.foes.iter().map(|(n, _)| n.clone());
                    f.tainted.extend(here.chain(f.struck.keys().cloned()));
                }
                None => {}
            }
            return;
        }
        match ev {
            GameEvent::AttackedBy { blow: Some(b), .. } => {
                f.line(now);
                if let Some(name) = foe {
                    f.named(name);
                }
                if let Blow::Hit(d) = b {
                    f.taken += d;
                }
            }
            GameEvent::Other(e) if e.name == "spell_cast_on_you" => {
                if let Some(d) = e.text("dmg").and_then(|d| d.trim().parse::<i64>().ok()) {
                    f.taken += d;
                }
            }
            GameEvent::MonsterDeath { monsters } => {
                let names: Vec<String> = monsters.iter().map(|m| m.to_lowercase()).collect();
                // The one the character struck, else one here to fight, else one fought.
                let name = names
                    .iter()
                    .find(|n| f.struck.get(*n).is_some_and(|s| s.dealt > 0))
                    .or_else(|| {
                        names
                            .iter()
                            .find(|n| self.foes.iter().any(|(m, _)| m == *n))
                    })
                    .or_else(|| names.iter().find(|n| f.monsters.contains_key(*n)))
                    .or(names.first())
                    .cloned();
                let Some(name) = name else { return };
                let hp = self
                    .foes
                    .iter()
                    .find(|(n, _)| *n == name)
                    .and_then(|(_, hp)| *hp);
                let s = f.struck.remove(&name).unwrap_or_default();
                f.deaths.push((
                    Death {
                        name: name.clone(),
                        hp,
                        dealt: s.dealt,
                        last: s.last,
                        last_ms: None,
                        whole: !f.tainted.contains(&name),
                    },
                    s.last_at,
                ));
                f.kills += 1;
                f.last_death = Some(now);
                let died = u32::try_from(f.deaths.iter().filter(|(d, _)| d.name == name).count())
                    .unwrap_or(u32::MAX);
                let n = f.monsters.entry(name.clone()).or_default();
                *n = (*n).max(died);
                // Gone from the room: with nothing else here to fight, the room is cleared.
                if let Some(i) = self.foes.iter().position(|(n, _)| *n == name) {
                    self.foes.remove(i);
                }
                if self.foes.is_empty() {
                    self.end(FightResult::Cleared, now);
                }
            }
            _ => {}
        }
    }

    /// The character fled: its fight is over.
    pub fn fled(&mut self, now: Instant) {
        self.end(FightResult::Fled, now);
    }

    /// The character left the realm: its fight is over.
    pub fn left(&mut self, now: Instant) {
        self.end(FightResult::Left, now);
    }

    fn end(&mut self, result: FightResult, at: Instant) {
        let Some(mut f) = self.open.take() else {
            return;
        };
        f.result = result;
        f.ended = Some(at);
        f.hp_percent = self.hp_percent;
        self.release();
        self.closing = Some(f);
    }

    /// The fight just over goes to be written; one where nothing happened is dropped.
    fn release(&mut self) {
        if let Some(f) = self.closing.take()
            && (f.rounds > 0 || f.kills > 0)
        {
            self.done.push(f);
        }
    }

    /// A fight gone quiet is over; one over has had the time its exp could take.
    pub fn due(&mut self, now: Instant) {
        if let Some(f) = &self.open {
            let last = f.last_line.unwrap_or(f.started);
            if now.duration_since(last) >= FIGHT_LAPSE {
                let result = if self.foes.is_empty() {
                    FightResult::Cleared
                } else {
                    FightResult::Left
                };
                self.end(result, last);
            }
        }
        if let Some(f) = &self.closing {
            let from = f
                .last_death
                .unwrap_or(f.started)
                .max(f.ended.unwrap_or(now));
            if now.duration_since(from) >= EXP_AFTER_KILL {
                self.release();
            }
        }
    }

    /// When [`FightLog::due`] has something to do.
    pub fn deadline(&self) -> Option<Instant> {
        let lapse = self
            .open
            .as_ref()
            .map(|f| f.last_line.unwrap_or(f.started) + FIGHT_LAPSE);
        let exp = self.closing.as_ref().map(|f| {
            f.last_death
                .unwrap_or(f.started)
                .max(f.ended.unwrap_or(f.started))
                + EXP_AFTER_KILL
        });
        lapse.into_iter().chain(exp).min()
    }

    /// The fights over, to be written, times in unix ms by `to_ms`; with `all`, the one whose
    /// exp may still come too (the brain is stopping).
    pub fn take(&mut self, to_ms: &dyn Fn(Instant) -> i64, all: bool, now: Instant) -> Vec<Fight> {
        if all {
            self.release();
        }
        self.done
            .drain(..)
            .map(|f| f.to_fight(to_ms, now))
            .collect()
    }

    /// The fight going on, its numbers so far.
    pub fn under_way(&self, to_ms: &dyn Fn(Instant) -> i64, now: Instant) -> Option<Fight> {
        self.open.as_ref().map(|f| {
            let mut fight = f.to_fight(to_ms, now);
            fight.hp_percent = self.hp_percent;
            fight
        })
    }
}

/// The fights asked for, of one member or of several (a party), into a `fights` answer.
/// `rows`: each member's fights over, any order; `under_way` each member's fight going on;
/// `area_of` a room's area, for the marks where the party moved (C-172).
pub fn fight_stats(
    session: &str,
    party: bool,
    since: Option<String>,
    members: Vec<String>,
    rows: &[(String, Fight)],
    under_way: &[(String, Fight)],
    area_of: &dyn Fn(Key) -> Option<String>,
) -> FightStats {
    let mut fights = join(rows, party);
    // Oldest first, for the minutes and the marks.
    fights.sort_by_key(|j| j.started_ms());
    let (minutes, minute_step) = minutes(&fights, &members);
    let marks = marks(&fights, area_of);
    let fought_rounds: u64 = fights.iter().map(|j| u64::from(j.rounds())).sum();
    let totals = totals(rows, &members);
    // Newest first.
    fights.sort_by_key(|j| std::cmp::Reverse(j.started_ms()));
    let mut bins = [0u32; 4];
    for j in &fights {
        bins[match j.rounds() {
            0 | 1 => 0,
            2 => 1,
            3..=5 => 2,
            _ => 3,
        }] += 1;
    }
    let rounds = ["1", "2", "3-5", "6+"]
        .iter()
        .zip(bins)
        .map(|(r, n)| RoundsBin {
            rounds: (*r).to_owned(),
            fights: n,
        })
        .collect();
    let (one, longer): (Vec<&Joined>, Vec<&Joined>) = fights.iter().partition(|j| j.rounds() <= 1);
    let longer_rounds: u64 = longer.iter().map(|j| u64::from(j.rounds())).sum();
    let longer_count = u32::try_from(longer.len()).unwrap_or(u32::MAX);
    FightStats {
        session: session.to_owned(),
        party,
        since,
        members,
        fights: u32::try_from(fights.len()).unwrap_or(u32::MAX),
        rounds,
        one_round: groups(&one),
        longer: longer_count,
        longer_rounds_tenths: u32::try_from(
            (longer_rounds * 10)
                .checked_div(u64::from(longer_count))
                .unwrap_or(0),
        )
        .unwrap_or(u32::MAX),
        longer_rows: longer.iter().take(FIGHT_ROWS).map(|j| j.row()).collect(),
        under_way: join(under_way, party)
            .iter()
            .map(|j| {
                let mut row = j.row();
                row.result = FightResult::UnderWay;
                row.who = None;
                row
            })
            .collect(),
        round_ms: ROUND_MS,
        fought_rounds: u32::try_from(fought_rounds).unwrap_or(u32::MAX),
        totals,
        last: fights.first().map(|j| j.row()),
        minutes,
        minute_step,
        marks,
    }
}

/// A fighter's sources as rows, most damage first.
fn source_rows(sources: &BTreeMap<String, Source>) -> Vec<SourceDamage> {
    let mut rows: Vec<SourceDamage> = sources
        .iter()
        .map(|(k, s)| {
            let (kind, name) = split_key(k);
            SourceDamage {
                kind: kind.to_owned(),
                name,
                damage: s.damage,
                lines: s.lines,
                about: s.about(),
            }
        })
        .collect();
    rows.sort_by_key(|s| std::cmp::Reverse(s.damage));
    rows
}

/// Each member's damage, damage taken and sources over its fights, those of `members` that
/// fought, most damage first.
fn totals(rows: &[(String, Fight)], members: &[String]) -> Vec<MemberDamage> {
    let mut out: Vec<MemberDamage> = members
        .iter()
        .filter_map(|m| {
            let mut sources: BTreeMap<String, Source> = BTreeMap::new();
            let mut taken = 0;
            let mut any = false;
            for (_, f) in rows.iter().filter(|(who, _)| who == m) {
                any = true;
                taken += f.taken;
                for (k, s) in &f.sources {
                    sources.entry(k.clone()).or_default().add(s);
                }
            }
            any.then(|| MemberDamage {
                member: m.clone(),
                damage: sources.values().map(|s| s.damage).sum(),
                taken,
                sources: source_rows(&sources),
            })
        })
        .collect();
    out.sort_by_key(|m| std::cmp::Reverse(m.damage));
    out
}

/// The fights (oldest first) by the step they started in: their rounds and each member's
/// damage, in the order of `members`; and the step in minutes. A step is a minute, or as many
/// as keep the steps from the first fight's minute to the last's at [`FIGHT_POINTS`] or fewer
/// (the chart's rule), so a long run does not send thousands of minutes every poll.
fn minutes(fights: &[Joined], members: &[String]) -> (Vec<FightMinute>, u32) {
    let first = fights
        .first()
        .map_or(0, |j| j.started_ms().div_euclid(60_000));
    let last = fights
        .last()
        .map_or(0, |j| j.started_ms().div_euclid(60_000));
    let span = u64::try_from(last - first + 1).unwrap_or(1).max(1);
    let step = span.div_ceil(FIGHT_POINTS as u64).max(1);
    let step_i = i64::try_from(step).unwrap_or(i64::MAX);
    let mut by: BTreeMap<i64, (u64, Vec<i64>)> = BTreeMap::new();
    for j in fights {
        let minute = j.started_ms().div_euclid(60_000);
        let (rounds, damage) = by
            .entry(first + (minute - first).div_euclid(step_i) * step_i)
            .or_insert_with(|| (0, vec![0; members.len()]));
        *rounds += u64::from(j.rounds());
        for (m, f) in &j.parts {
            if let Some(i) = members.iter().position(|x| x == m) {
                damage[i] += f.damage();
            }
        }
    }
    let out = by
        .into_iter()
        .map(|(minute, (rounds, damage))| FightMinute {
            at: crate::stats::rfc3339_at(minute * 60),
            rounds: u32::try_from(rounds).unwrap_or(u32::MAX),
            damage,
        })
        .collect();
    (out, u32::try_from(step).unwrap_or(u32::MAX))
}

/// The marks between the fights (oldest first): a fight in another area than the one before
/// it with an area, and a member that fled or died; the newest [`FIGHT_MARKS`].
fn marks(fights: &[Joined], area_of: &dyn Fn(Key) -> Option<String>) -> Vec<FightMark> {
    let mut out = Vec::new();
    let mut was: Option<String> = None;
    for j in fights {
        let area = j
            .parts
            .iter()
            .find_map(|(_, f)| f.room)
            .and_then(area_of)
            .filter(|a| !a.is_empty());
        if let Some(area) = area {
            if was.as_ref().is_some_and(|w| *w != area) {
                out.push(FightMark {
                    at: crate::stats::rfc3339_at(j.started_ms().div_euclid(1000)),
                    kind: FightMarkKind::Moved,
                    who: None,
                    area: Some(area.clone()),
                });
            }
            was = Some(area);
        }
        for (kind, r) in [
            (FightMarkKind::Died, FightResult::Died),
            (FightMarkKind::Fled, FightResult::Fled),
        ] {
            for (m, f) in j.parts.iter().filter(|(_, f)| f.result == r) {
                out.push(FightMark {
                    at: crate::stats::rfc3339_at(f.ended_ms.div_euclid(1000)),
                    kind,
                    who: Some((*m).to_owned()),
                    area: None,
                });
            }
        }
    }
    let skip = out.len().saturating_sub(FIGHT_MARKS);
    out.drain(..skip);
    out
}

/// One fight: a member's row, or several members' rows joined.
struct Joined<'a> {
    parts: Vec<(&'a str, &'a Fight)>,
}

/// The rows as fights: each alone, or (`party`) those of different members that started in
/// the same room (where both know it) within [`SAME_FIGHT_MS`] of the first joined.
fn join(rows: &[(String, Fight)], party: bool) -> Vec<Joined<'_>> {
    let mut sorted: Vec<&(String, Fight)> = rows.iter().collect();
    sorted.sort_by_key(|(_, f)| f.started_ms);
    let mut out: Vec<Joined> = Vec::new();
    for (member, f) in sorted {
        let fits = |j: &Joined| {
            let (_, first) = j.parts[0];
            f.started_ms - first.started_ms <= SAME_FIGHT_MS
                && !j.parts.iter().any(|(m, _)| m == member)
                && match (first.room, f.room) {
                    (Some(a), Some(b)) => a == b,
                    _ => true,
                }
        };
        match out.iter_mut().rev().take(8).find(|j| party && fits(j)) {
            Some(j) => j.parts.push((member, f)),
            None => out.push(Joined {
                parts: vec![(member, f)],
            }),
        }
    }
    out
}

impl Joined<'_> {
    fn started_ms(&self) -> i64 {
        self.parts
            .iter()
            .map(|(_, f)| f.started_ms)
            .min()
            .unwrap_or(0)
    }

    fn rounds(&self) -> u32 {
        self.parts.iter().map(|(_, f)| f.rounds).max().unwrap_or(0)
    }

    fn damage(&self) -> i64 {
        self.parts.iter().map(|(_, f)| f.damage()).sum()
    }

    fn kills(&self) -> u32 {
        self.parts.iter().map(|(_, f)| f.kills).max().unwrap_or(0)
    }

    fn exp(&self) -> u64 {
        self.parts.iter().map(|(_, f)| f.exp).sum()
    }

    fn monsters(&self) -> BTreeMap<String, u32> {
        let mut m: BTreeMap<String, u32> = BTreeMap::new();
        for (_, f) in &self.parts {
            for (name, n) in &f.monsters {
                let had = m.entry(name.clone()).or_default();
                *had = (*had).max(*n);
            }
        }
        m
    }

    fn overkill(&self) -> Option<i64> {
        let fights: Vec<&Fight> = self.parts.iter().map(|(_, f)| *f).collect();
        joined_overkill(&fights)
    }

    /// Who struck first: the member whose first line came first.
    fn opener(&self) -> Option<FightOpener> {
        let (member, f) = self
            .parts
            .iter()
            .filter(|(_, f)| f.first_ms.is_some() && f.opener.is_some())
            .min_by_key(|(_, f)| f.first_ms)?;
        let (kind, name) = split_key(f.opener.as_deref()?);
        Some(FightOpener {
            member: (*member).to_owned(),
            kind: kind.to_owned(),
            name,
            lines: f.opener_lines,
        })
    }

    /// How it ended: a member died, else one fled, else cleared if any cleared, else left;
    /// with who for a party, and that one's HP (the character's, alone).
    fn result(&self) -> (FightResult, Option<String>, Option<i32>) {
        let alone = self.parts.len() == 1;
        for r in [FightResult::Died, FightResult::Fled] {
            if let Some((m, f)) = self.parts.iter().find(|(_, f)| f.result == r) {
                return (r, (!alone).then(|| (*m).to_owned()), f.hp_percent);
            }
        }
        let r = if self
            .parts
            .iter()
            .any(|(_, f)| f.result == FightResult::Cleared)
        {
            FightResult::Cleared
        } else {
            self.parts[0].1.result
        };
        (r, None, alone.then(|| self.parts[0].1.hp_percent).flatten())
    }

    fn row(&self) -> FightRow {
        let rounds = self.rounds();
        let damage = self.damage();
        let (result, who, hp_percent) = self.result();
        let mut members: Vec<MemberDamage> = self
            .parts
            .iter()
            .map(|(m, f)| MemberDamage {
                member: (*m).to_owned(),
                damage: f.damage(),
                taken: f.taken,
                sources: source_rows(&f.sources),
            })
            .collect();
        members.sort_by_key(|m| std::cmp::Reverse(m.damage));
        let first = self
            .parts
            .iter()
            .map(|(_, f)| f)
            .min_by_key(|f| f.started_ms);
        FightRow {
            started_at: crate::stats::rfc3339_at(self.started_ms().div_euclid(1000)),
            held: held(&self.monsters()),
            room: first
                .and_then(|f| f.room)
                .or_else(|| self.parts.iter().find_map(|(_, f)| f.room))
                .map(|(map, room)| RoomKey { map, room }),
            rounds,
            damage,
            per_round: div_round(damage, i64::from(rounds.max(1))),
            taken: self.parts.iter().map(|(_, f)| f.taken).sum(),
            kills: self.kills(),
            exp: self.exp(),
            result,
            who,
            hp_percent,
            overkill: self.overkill(),
            opened_by: self.opener(),
            members,
        }
    }
}

/// `n / d` to the nearest whole number; 0 over nothing.
fn div_round(n: i64, d: i64) -> i64 {
    if d == 0 {
        return 0;
    }
    (2 * n + d.signum() * d) / (2 * d)
}

/// A count of one name, binned for the grouping: 1, 2, 3 to 4, 5 to 8, more.
fn bin(n: u32) -> u32 {
    match n {
        0 | 1 => 1,
        2 => 2,
        3..=4 => 3,
        5..=8 => 5,
        _ => 9,
    }
}

/// The one-round fights grouped by what the room held, each name's count binned
/// ([`bin`]); a group's `held` gives the counts seen, `3–4 magma worm`. The most often first.
fn groups(fights: &[&Joined]) -> Vec<FightGroup> {
    #[derive(Default)]
    struct G {
        times: u32,
        damage: i64,
        kills: u64,
        exp: u64,
        /// Overkill and the damage of the fights that have one, and how many they are.
        overkill: Option<(i64, i64)>,
        overkill_of: u32,
        /// The counts seen of each name.
        counts: BTreeMap<String, (u32, u32)>,
        /// Openers by how often, with the newest's order to break ties.
        openers: Vec<(FightOpener, u32)>,
    }
    let mut groups: BTreeMap<Vec<(String, u32)>, G> = BTreeMap::new();
    for j in fights {
        let monsters = j.monsters();
        let key = monsters.iter().map(|(n, c)| (n.clone(), bin(*c))).collect();
        let g = groups.entry(key).or_default();
        g.times += 1;
        let damage = j.damage();
        g.damage += damage;
        g.kills += u64::from(j.kills());
        g.exp += j.exp();
        if let Some(o) = j.overkill() {
            let (sum, of) = g.overkill.get_or_insert((0, 0));
            *sum += o;
            *of += damage;
            g.overkill_of += 1;
        }
        for (name, n) in monsters {
            let c = g.counts.entry(name).or_insert((n, n));
            c.0 = c.0.min(n);
            c.1 = c.1.max(n);
        }
        if let Some(o) = j.opener() {
            match g.openers.iter_mut().find(|(x, _)| *x == o) {
                Some((_, n)) => *n += 1,
                None => g.openers.push((o, 1)),
            }
        }
    }
    let mut out: Vec<FightGroup> = groups
        .into_values()
        .map(|g| {
            let held = g
                .counts
                .iter()
                .map(|(name, (lo, hi))| match (lo, hi) {
                    (lo, hi) if lo != hi => format!("{lo}–{hi} {name}"),
                    (1, _) => name.clone(),
                    (n, _) => format!("{n} {name}"),
                })
                .collect::<Vec<_>>()
                .join(", ");
            let times = i64::from(g.times);
            // The commonest; of those as common, the one seen first (the newest).
            let opened_by = g
                .openers
                .iter()
                .rev()
                .max_by_key(|(_, n)| *n)
                .map(|(o, _)| o.clone());
            FightGroup {
                held,
                times: g.times,
                damage: div_round(g.damage, times),
                per_kill: div_round(g.damage, i64::try_from(g.kills).unwrap_or(i64::MAX)),
                overkill_per_mille: g.overkill.and_then(|(o, of)| {
                    (of > 0).then(|| u32::try_from(o.max(0) * 1000 / of).unwrap_or(u32::MAX))
                }),
                overkill_of: g.overkill_of,
                opened_by,
                exp_each: u64::try_from(div_round(i64::try_from(g.exp).unwrap_or(i64::MAX), times))
                    .unwrap_or(0),
            }
        })
        .collect();
    out.sort_by(|a, b| b.times.cmp(&a.times).then_with(|| a.held.cmp(&b.held)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overkill_needs_the_hit_points_and_every_line() {
        // 40 left, a 52 killing line: 12 over.
        assert_eq!(overkill(Some(100), 112, 52, true), Some(12));
        assert_eq!(overkill(None, 112, 52, true), None);
        // Somebody else's damage, or an area spell's: not all accounted for.
        assert_eq!(overkill(Some(100), 80, 30, true), None);
        assert_eq!(overkill(Some(100), 112, 52, false), None);
        // Dead before the last line: the numbers do not add up.
        assert_eq!(overkill(Some(100), 160, 20, true), None);
        // Exactly dead.
        assert_eq!(overkill(Some(100), 100, 30, true), Some(0));
    }

    /// Blows on "orc" while the room holds `orcs` of them (50 hp each), then a death.
    fn orc_fight(orcs: usize, blows: &[i64]) -> Fight {
        let t0 = Instant::now();
        let mut log = FightLog::default();
        let foes = vec![("orc".to_owned(), Some(50)); orcs];
        log.scene(None, foes, None, t0);
        for (i, d) in blows.iter().enumerate() {
            let at = t0 + Duration::from_secs(u64::try_from(i).unwrap());
            log.line(
                &GameEvent::CombatEngaged,
                Some("orc"),
                Some(("hit", *d)),
                at,
            );
        }
        let end = t0 + Duration::from_secs(10);
        let death = GameEvent::MonsterDeath {
            monsters: vec!["Orc".into()],
        };
        log.line(&death, None, None, end);
        // With an orc still here the fight goes on: leaving the realm ends it.
        log.left(end);
        let mut fights = log.take(&|_| 0, true, end);
        assert_eq!(fights.len(), 1);
        fights.remove(0)
    }

    #[test]
    fn two_of_a_name_leave_the_overkill_unknown() {
        // One orc: 30 + 25 on 50 hp, 5 over.
        let one = orc_fight(1, &[30, 25]);
        assert!(one.deaths[0].whole);
        assert_eq!(one.overkill(), Some(5));
        // Two: 30 on one, 10 on the other, 25 kills the first. Kept by name, the struck
        // would say 65 dealt and 15 over; which orc took which blow is unknown.
        let two = orc_fight(2, &[30, 10, 25]);
        assert_eq!(two.deaths.len(), 1);
        assert!(!two.deaths[0].whole);
        assert_eq!(two.overkill(), None);
    }

    #[test]
    fn rounding_and_bins() {
        assert_eq!(div_round(742, 5), 148);
        assert_eq!(div_round(7, 2), 4);
        assert_eq!(div_round(5, 0), 0);
        let b: Vec<u32> = (1..=10).map(bin).collect();
        assert_eq!(b, [1, 2, 3, 3, 5, 5, 5, 5, 9, 9]);
    }
}
