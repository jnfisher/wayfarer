//! What the brain keeps in the store for a session (docs/brain.md "Statistics" and "Restarts"):
//! the bot's state, saved whenever it changes, and the run from Start to Stop (or a death) with
//! its kills, deaths, flees, rests and level-ups, and a sample of exp and HP every minute. The
//! numbers of the run in progress are also kept here, for the snapshot's `run`. Without a store
//! the run is still counted, in memory only. The combat numbers (C-050) live here too, across
//! runs, until the player resets them; and where the run's time goes, with the run.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::time::Instant;
use wayfarer_proto::{ExpSample, RunStats, RunSummary};
use wayfarer_store::{
    BotRecord, BotState, CustomLoop, Event, EventKind, Place, PlaceKind, Run, Sample, Store, Totals,
};
use wayfarer_world::Key;

use crate::clock::{Clock, rfc3339};
use crate::combat_stats::CombatTally;
use crate::time_stats::{Activity, TimeTally};

/// How often a run samples the character's exp and HP.
pub const SAMPLE_EVERY: Duration = Duration::from_secs(60);
/// How many runs a `stats` message lists.
pub const STATS_RUNS: usize = 10;
/// How long the combat numbers may change before the store gets them: a brain restart loses
/// at most this much.
pub const COMBAT_SAVE_EVERY: Duration = Duration::from_secs(5);
/// How often the combat numbers are kept as they stand, for the last hour's and day's (C-125).
pub const SNAPSHOT_EVERY: i64 = 600;
/// How long those are kept: a day and an hour, so the day's window always finds its start.
pub const SNAPSHOTS_KEPT: i64 = 25 * 3600;
/// How long the run's time may go uncounted in the store.
pub const TIME_SAVE_EVERY: Duration = Duration::from_secs(30);
/// How many places the snapshot lists.
pub const PLACES_SHOWN: usize = 10;
/// Fights kept in memory without a store (C-160): a few hours' worth.
pub const FIGHTS_IN_MEMORY: usize = 5000;
/// The most fights a `fights_request` reads of one member: a day of a character fighting
/// 400 times an hour, and more.
pub const FIGHTS_READ: usize = 20_000;
/// The shortest time a run's exp per hour is taken over, so the first kill of a run is not
/// thousands an hour.
const RATE_FLOOR: i64 = 60;

/// Unix seconds.
pub(crate) fn unix(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

pub(crate) fn rfc3339_at(secs: i64) -> String {
    rfc3339(UNIX_EPOCH + Duration::from_secs(u64::try_from(secs).unwrap_or(0)))
}

/// Exp gained over the run's wall time, [`RATE_FLOOR`] at least.
fn per_hour(exp: i64, secs: i64) -> u64 {
    u64::try_from(exp.max(0) * 3600 / secs.max(RATE_FLOOR)).unwrap_or(0)
}

/// The run in progress.
#[derive(Debug)]
struct OpenRun {
    /// The store's row (0 without a store).
    id: i64,
    started_at: i64,
    totals: Totals,
    /// The last kill's row, until exp is put on it; `Some(0)` without a store.
    kill: Option<i64>,
    /// The coins its stashes hid (C-097): by room, in the order first stashed in.
    stashed: Vec<wayfarer_proto::Stashed>,
}

/// Count `n` coins of `word` (`gold`) hidden in `room` into `list`; any other coin is not
/// stashed and not counted.
fn add_stashed(list: &mut Vec<wayfarer_proto::Stashed>, room: Key, word: &str, n: u64) {
    let room = format!("{}:{}", room.0, room.1);
    let i = match list.iter().position(|s| s.room == room) {
        Some(i) => i,
        None => {
            list.push(wayfarer_proto::Stashed {
                room,
                ..Default::default()
            });
            list.len() - 1
        }
    };
    let s = &mut list[i];
    match word {
        "gold" => s.gold += n,
        "silver" => s.silver += n,
        "copper" => s.copper += n,
        _ => {}
    }
}

pub(crate) struct Ledger {
    store: Option<Arc<Mutex<Store>>>,
    clock: Arc<dyn Clock>,
    session: String,
    /// The bot as last saved, or as found in the store.
    saved: Option<BotRecord>,
    run: Option<OpenRun>,
    /// The run's numbers as last computed, for the snapshot.
    stats: Option<RunStats>,
    next_sample: Option<Instant>,
    /// Bosses killed since the brain attached, by lower-case name (the store has the rest).
    bosses: std::collections::BTreeMap<String, i64>,
    /// Custom loops made since the brain attached, by id (the store has the rest).
    custom: std::collections::BTreeMap<String, CustomLoop>,
    /// The last places of the character, newest first: the store's, and those since.
    places: Vec<Place>,
    /// The combat numbers since the player last reset them.
    combat: CombatTally,
    /// When the changed combat numbers go to the store.
    combat_save: Option<Instant>,
    /// When the combat numbers were last kept as they stood (unix seconds, C-125), and when
    /// they last changed.
    last_snapshot: Option<i64>,
    last_change: Option<i64>,
    /// Where the run's time went; nothing without a run.
    time: TimeTally,
    /// When the run's time goes to the store.
    time_save: Option<Instant>,
    /// The fights over, newest last, without a store (C-160).
    fights: Vec<crate::combat_stats::Fight>,
}

/// A session that goes keeps its last combat numbers, its run's time and the fights over (a
/// fight going on is not kept).
impl Drop for Ledger {
    fn drop(&mut self) {
        self.save_combat();
        self.save_time(self.clock.instant());
        self.write_fights(true);
    }
}

impl Ledger {
    /// The session's ledger, with what the store holds of its bot.
    pub fn new(store: Option<Arc<Mutex<Store>>>, clock: Arc<dyn Clock>, session: &str) -> Self {
        let mut ledger = Self {
            store,
            clock,
            session: session.to_owned(),
            saved: None,
            run: None,
            stats: None,
            next_sample: None,
            bosses: std::collections::BTreeMap::new(),
            custom: std::collections::BTreeMap::new(),
            places: Vec::new(),
            combat: CombatTally::default(),
            combat_save: None,
            last_snapshot: None,
            last_change: None,
            time: TimeTally::default(),
            time_save: None,
            fights: Vec::new(),
        };
        ledger.saved = ledger.with(|s, id| s.bot(id)).flatten();
        let json = ledger.with(|s, id| s.combat_stats(id)).flatten();
        ledger.combat = CombatTally::load(json.as_deref(), ledger.now());
        ledger.places = ledger
            .with(|s, id| s.places(id, PLACES_SHOWN))
            .unwrap_or_default();
        ledger
    }

    /// The bot as the store had it when the session was first seen.
    pub fn stored(&self) -> Option<&BotRecord> {
        self.saved.as_ref()
    }

    fn lock(&self) -> Option<MutexGuard<'_, Store>> {
        self.store
            .as_ref()
            .map(|s| s.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
    }

    /// Run `f` on the store; `None` without one or when it fails (logged: the bot plays on).
    fn with<T>(&self, f: impl FnOnce(&Store, &str) -> wayfarer_store::Result<T>) -> Option<T> {
        let store = self.lock()?;
        match f(&store, &self.session) {
            Ok(t) => Some(t),
            Err(e) => {
                tracing::warn!(session = %self.session, "the store: {e}");
                None
            }
        }
    }

    fn now(&self) -> i64 {
        unix(self.clock.now())
    }

    /// The time now, unix seconds.
    pub fn unix_now(&self) -> i64 {
        self.now()
    }

    /// The rules `server` was found to play at an earlier login (C-064).
    pub fn rule_set(&self, server: &str) -> Option<wayfarer_world::RuleSet> {
        let (rules, _, _) = self.with(|s, _| s.rule_set(server)).flatten()?;
        rules.parse().ok()
    }

    /// Keep the rules `server` was found to play, and why.
    pub fn save_rule_set(&self, server: &str, rules: wayfarer_world::RuleSet, reason: &str) {
        let at = self.now();
        self.with(|s, _| s.save_rule_set(server, rules.as_str(), reason, at));
    }

    /// The character killed the boss `name` just now (a run or not): kept for "should be up".
    pub fn boss_killed(&mut self, name: &str) {
        let at = self.now();
        self.bosses.insert(name.to_lowercase(), at);
        self.with(|s, id| s.boss_killed(id, name, at));
    }

    /// Keep a custom loop, replacing the one with its id.
    pub fn save_custom_loop(&mut self, l: CustomLoop) {
        let at = self.now();
        self.with(|s, _| s.save_custom_loop(&l, at));
        self.custom.insert(l.id.clone(), l);
    }

    /// Forget a custom loop (by id, any case); whether there was one.
    pub fn delete_custom_loop(&mut self, id: &str) -> bool {
        let found = self
            .custom_loops()
            .into_iter()
            .find(|c| c.id.eq_ignore_ascii_case(id));
        let Some(c) = found else { return false };
        self.custom.remove(&c.id);
        self.with(|s, _| s.delete_custom_loop(&c.id));
        true
    }

    /// The custom loops, by name: the store's, and those made since the brain attached over
    /// them.
    pub fn custom_loops(&self) -> Vec<CustomLoop> {
        let mut loops: std::collections::BTreeMap<String, CustomLoop> = self
            .with(|s, _| s.custom_loops())
            .unwrap_or_default()
            .into_iter()
            .map(|c| (c.id.clone(), c))
            .collect();
        loops.extend(self.custom.clone());
        let mut loops: Vec<CustomLoop> = loops.into_values().collect();
        loops.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
        loops
    }

    /// Remember where the character died, fled or was stopped, a run or not. The same thing
    /// in the same room as the last time is not listed twice.
    pub fn place(&mut self, kind: PlaceKind, detail: Option<&str>, room: Option<Key>) {
        let Some(room) = room else { return };
        if self
            .places
            .first()
            .is_some_and(|p| p.kind == kind && p.room == room)
        {
            return;
        }
        let place = Place {
            at: self.now(),
            kind,
            room,
            detail: detail.map(str::to_owned),
        };
        self.with(|s, id| s.add_place(id, &place));
        self.places.insert(0, place);
        self.places.truncate(PLACES_SHOWN);
    }

    /// The last places, newest first.
    pub fn places(&self) -> &[Place] {
        &self.places
    }

    /// Whether saving `bot` is the bot stopping, from running or paused.
    pub fn stopping(&self, bot: &BotRecord) -> bool {
        bot.state == BotState::Stopped
            && self
                .saved
                .as_ref()
                .is_some_and(|b| b.state != BotState::Stopped)
    }

    /// The bosses the character killed, by lower-case name, with when (unix seconds): the
    /// store's, and those since the brain attached over them.
    pub fn boss_kills(&self) -> Vec<(String, i64)> {
        let mut kills: std::collections::BTreeMap<String, i64> = self
            .with(|s, id| s.boss_kills(id))
            .unwrap_or_default()
            .into_iter()
            .collect();
        kills.extend(self.bosses.clone());
        kills.into_iter().collect()
    }

    /// A restarted brain takes up the stored bot: its run goes on (a new one if the store has
    /// none open).
    pub fn adopt(&mut self, bot: BotRecord, now: Instant) {
        let at = self.now();
        let run = self.with(|s, id| s.open_run(id)).flatten();
        let run = match run {
            Some(run) => {
                let totals = self.with(|s, _| s.totals(run.id)).unwrap_or_default();
                Some((run, totals))
            }
            None => None,
        };
        self.time = TimeTally::load(
            run.as_ref()
                .and_then(|(r, _)| self.with(|s, _| s.run_time(r.id)).flatten())
                .as_deref(),
        );
        self.run = Some(match run {
            Some((run, totals)) => {
                let mut stashed = Vec::new();
                for (room, word, n) in self.with(|s, _| s.stashed(run.id)).unwrap_or_default() {
                    add_stashed(&mut stashed, room, &word, n);
                }
                OpenRun {
                    id: run.id,
                    started_at: run.started_at,
                    totals,
                    kill: None,
                    stashed,
                }
            }
            None => self.start_run(at, bot.loop_id.as_deref()),
        });
        let keep = self.run.as_ref().map(|r| r.id);
        self.with(|s, id| s.end_other_runs(id, keep, at));
        self.saved = Some(bot);
        self.next_sample = Some(now + SAMPLE_EVERY);
        self.refresh();
    }

    fn start_run(&self, at: i64, loop_id: Option<&str>) -> OpenRun {
        let id = self
            .with(|s, id| s.start_run(id, at, loop_id))
            .map_or(0, |r: Run| r.id);
        OpenRun {
            id,
            started_at: at,
            totals: Totals::default(),
            kill: None,
            stashed: Vec::new(),
        }
    }

    /// Save the bot if it changed: a run starts when it leaves `stopped` and ends when it
    /// goes back. Whether the run's numbers changed.
    pub fn save(&mut self, bot: BotRecord, now: Instant) -> bool {
        if self.saved.as_ref() == Some(&bot) {
            return false;
        }
        let at = self.now();
        self.with(|s, id| s.save_bot(id, &bot, at));
        let mut changed = false;
        if bot.state == BotState::Stopped {
            self.save_time(now);
            self.time = TimeTally::default();
            if self.run.take().is_some() {
                changed = true;
            }
            // Also any run a brain before this one left open.
            self.with(|s, id| s.end_other_runs(id, None, at));
            self.next_sample = None;
            self.stats = None;
        } else if self.run.is_none() {
            self.run = Some(self.start_run(at, bot.loop_id.as_deref()));
            self.time = TimeTally::default();
            self.next_sample = Some(now + SAMPLE_EVERY);
            self.refresh();
            changed = true;
        }
        self.saved = Some(bot);
        changed
    }

    /// Something the run counts, if one is in progress.
    pub fn event(&mut self, kind: EventKind, value: i64, detail: Option<&str>, room: Option<Key>) {
        let at = self.now();
        let Some(run) = &self.run else { return };
        let run_id = run.id;
        let ev = Event {
            at,
            kind,
            value,
            detail: detail.map(str::to_owned),
            room,
        };
        let row = self.with(|s, _| s.record(run_id, &ev)).unwrap_or(0);
        let run = self.run.as_mut().expect("a run");
        run.totals.add(kind, value);
        if kind == EventKind::Kill {
            run.kill = Some(row);
        }
        self.refresh();
    }

    /// A stash hid `n` coins of `word` (`gold`) in `room`, as the game confirmed: counted
    /// with the run, if one is in progress.
    pub fn stashed(&mut self, word: &str, n: u64, room: Key) {
        if self.run.is_none() {
            return;
        }
        self.event(
            EventKind::Stash,
            i64::try_from(n).unwrap_or(i64::MAX),
            Some(word),
            Some(room),
        );
        if let Some(run) = self.run.as_mut() {
            add_stashed(&mut run.stashed, room, word, n);
        }
    }

    /// The coins the run's stashes hid, by room, for the `stats` message; empty with no run.
    pub fn stashed_wire(&self) -> Vec<wayfarer_proto::Stashed> {
        self.run
            .as_ref()
            .map(|r| r.stashed.clone())
            .unwrap_or_default()
    }

    /// Exp gained: the last kill's, if it has none yet; otherwise exp on its own.
    pub fn exp(&mut self, amount: i64, room: Option<Key>) {
        let Some(run) = &mut self.run else { return };
        match run.kill.take() {
            Some(row) => {
                run.totals.exp_gained += amount;
                if row != 0 {
                    self.with(|s, _| s.add_value(row, amount));
                }
                self.refresh();
            }
            None => self.event(EventKind::Exp, amount, None, room),
        }
    }

    /// End the run in progress (it stays in the history) and start another now, its numbers at
    /// zero. `false` when there is no run to reset.
    pub fn reset(&mut self, now: Instant) -> bool {
        if self.run.is_none() {
            return false;
        }
        // The old run keeps its time; the new one counts from now, at what it is doing now.
        self.save_time(now);
        self.time = TimeTally::default();
        self.run = None;
        let at = self.now();
        let loop_id = self.saved.as_ref().and_then(|b| b.loop_id.clone());
        self.with(|s, id| s.end_other_runs(id, None, at));
        self.run = Some(self.start_run(at, loop_id.as_deref()));
        self.next_sample = Some(now + SAMPLE_EVERY);
        self.refresh();
        true
    }

    /// Zero the combat numbers, from now, and keep that.
    pub fn reset_combat(&mut self) {
        let at = self.now();
        self.combat.reset(at);
        self.with(|s, id| s.clear_combat_snapshots(id));
        self.last_snapshot = None;
        self.last_change = None;
        self.save_combat();
    }

    /// The combat numbers over `window`, with their histograms (C-125): since the reset, or the
    /// numbers now less those kept when the window starts (or the oldest kept after it, the
    /// window then shorter, and `since` says so).
    pub fn combat_detail(
        &mut self,
        window: wayfarer_proto::CombatWindow,
        now: Instant,
    ) -> (
        Option<wayfarer_proto::CombatStats>,
        Vec<wayfarer_proto::HistRow>,
    ) {
        use wayfarer_proto::CombatWindow;
        self.combat.close_round_if_due(now);
        let total = self.combat.tally_now().clone();
        let span = match window {
            CombatWindow::Reset => None,
            CombatWindow::Hour => Some(3600),
            CombatWindow::Day => Some(24 * 3600),
        };
        let from = span.map(|s| self.now() - s);
        let old = from
            .filter(|f| total.since < *f)
            .and_then(|f| self.with(|s, id| s.combat_snapshot(id, f)).flatten())
            .and_then(|(at, json)| {
                serde_json::from_str::<crate::combat_stats::Tally>(&json)
                    .ok()
                    .map(|t| (at, t))
            })
            // A snapshot from before the last reset is no start.
            .filter(|(_, t)| t.since == total.since);
        let shown = match old {
            Some((at, old)) => total.since(&old, at),
            None => total,
        };
        (CombatTally::wire(&shown), shown.hists())
    }

    /// The combat numbers, to count into; the store gets them within [`COMBAT_SAVE_EVERY`].
    pub fn combat(&mut self, now: Instant) -> &mut CombatTally {
        self.snapshot_before_change(now);
        if self.combat_save.is_none() {
            self.combat_save = Some(now + COMBAT_SAVE_EVERY);
        }
        &mut self.combat
    }

    /// Keep the combat numbers as they stand, before they change, when the last were kept
    /// [`SNAPSHOT_EVERY`] ago or more (C-125). They stood so since their last change, so that
    /// is the time they are kept at: a quiet hour before a fight leaves its start findable.
    fn snapshot_before_change(&mut self, now: Instant) {
        let at = self.now();
        if self.last_snapshot.is_some_and(|t| at - t < SNAPSHOT_EVERY) {
            self.last_change = Some(at);
            return;
        }
        self.combat.close_round_if_due(now);
        let json = self.combat.to_json();
        let stood = self.last_change.unwrap_or(at);
        self.with(|s, id| s.save_combat_snapshot(id, stood, &json, at - SNAPSHOTS_KEPT));
        self.last_snapshot = Some(at);
        self.last_change = Some(at);
    }

    /// Unix milliseconds of the moment `t` of the brain's timers.
    fn to_ms(&self) -> impl Fn(Instant) -> i64 + use<> {
        let wall = self
            .clock
            .now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
        let at = self.clock.instant();
        move |t: Instant| {
            let ms = |d: Duration| i64::try_from(d.as_millis()).unwrap_or(i64::MAX);
            if t <= at {
                wall - ms(at - t)
            } else {
                wall + ms(t - at)
            }
        }
    }

    /// Write the fights that are over (C-160): with the run going on, if one is (none with
    /// the bot stopped); in memory without a store. With `all`, the one whose exp may still
    /// come too.
    pub fn write_fights(&mut self, all: bool) {
        let to_ms = self.to_ms();
        let now = self.clock.instant();
        let done = self.combat.take_fights(&to_ms, all, now);
        if done.is_empty() {
            return;
        }
        if self.store.is_none() {
            self.fights.extend(done);
            let over = self.fights.len().saturating_sub(FIGHTS_IN_MEMORY);
            self.fights.drain(..over);
            return;
        }
        let run = self.run.as_ref().map(|r| r.id).filter(|id| *id != 0);
        for f in done {
            let row = wayfarer_store::StoredFight {
                run,
                started_at: f.started_ms.div_euclid(1000),
                room: f.room,
                rounds: f.rounds,
                result: match f.result {
                    wayfarer_proto::FightResult::Cleared => "cleared",
                    wayfarer_proto::FightResult::Fled => "fled",
                    wayfarer_proto::FightResult::Died => "died",
                    wayfarer_proto::FightResult::Left | wayfarer_proto::FightResult::UnderWay => {
                        "left"
                    }
                }
                .to_owned(),
                record: serde_json::to_string(&f).expect("a fight serializes"),
            };
            self.with(|s, id| s.add_fight(id, &row));
        }
    }

    /// The fights that started at or after `since_ms` (unix ms; every one kept without), and
    /// the fight going on (C-160).
    pub fn fights(
        &mut self,
        since_ms: Option<i64>,
    ) -> (
        Vec<crate::combat_stats::Fight>,
        Option<crate::combat_stats::Fight>,
    ) {
        self.write_fights(false);
        let from = since_ms.unwrap_or(i64::MIN);
        let over = if self.store.is_none() {
            self.fights
                .iter()
                .filter(|f| f.started_ms >= from)
                .cloned()
                .collect()
        } else {
            self.with(|s, id| s.fights(id, from.div_euclid(1000), FIGHTS_READ))
                .unwrap_or_default()
                .into_iter()
                .filter_map(|row| serde_json::from_str(&row.record).ok())
                .filter(|f: &crate::combat_stats::Fight| f.started_ms >= from)
                .collect()
        };
        let to_ms = self.to_ms();
        let now = self.clock.instant();
        (over, self.combat.fight_under_way(&to_ms, now))
    }

    /// The spells on the character's `spells` screen, for the combat numbers' casts (C-123).
    pub fn know_spells(&mut self, spells: Vec<crate::combat_stats::KnownSpell>) {
        self.combat.know_spells(spells);
    }

    /// The combat numbers for the `stats` message, the round in progress closed if it is over.
    pub fn combat_wire(&mut self, now: Instant) -> Option<wayfarer_proto::CombatStats> {
        self.combat.close_round_if_due(now);
        self.combat.to_wire()
    }

    /// Close a round that is over, and save the combat numbers if they changed and their time
    /// has come.
    fn combat_due(&mut self, now: Instant) {
        self.combat.close_round_if_due(now);
        if self.combat.dirty() && self.combat_save.is_none() {
            self.combat_save = Some(now + COMBAT_SAVE_EVERY);
        }
        if self.combat_save.is_some_and(|t| now >= t) {
            self.save_combat();
        }
        self.write_fights(false);
    }

    /// Save the combat numbers if they changed, a round that is over closed first.
    fn save_combat(&mut self) {
        self.combat.close_round_if_due(self.clock.instant());
        self.combat_save = None;
        if self.combat.dirty() {
            let (json, at) = (self.combat.to_json(), self.now());
            self.with(|s, id| s.save_combat_stats(id, &json, at));
            self.combat.saved();
        }
    }

    /// The character is doing `a` from `now`, for the run's time.
    pub fn account(&mut self, a: Activity, now: Instant) {
        if self.run.is_none() {
            return;
        }
        self.time.observe(a, now);
        if self.time.dirty() && self.time_save.is_none() {
            self.time_save = Some(now + TIME_SAVE_EVERY);
        }
    }

    /// The run's time up to `now` for the `stats` message; `None` with no run.
    pub fn time_wire(&mut self, now: Instant) -> Option<wayfarer_proto::TimeSpent> {
        self.run.as_ref()?;
        self.time.flush(now);
        Some(self.time.to_wire())
    }

    /// Save the run's time up to `now`, if it changed.
    fn save_time(&mut self, now: Instant) {
        self.time_save = None;
        let Some(run) = self.run.as_ref().map(|r| r.id) else {
            return;
        };
        self.time.flush(now);
        if self.time.dirty() {
            let (json, at) = (self.time.to_json(), self.now());
            self.with(|s, _| s.save_run_time(run, &json, at));
            self.time.saved();
        }
    }

    /// When the next sample, or the combat numbers' or the time's save, is due.
    pub fn deadline(&self) -> Option<Instant> {
        self.next_sample
            .into_iter()
            .chain(self.combat_save)
            .chain(self.time_save)
            .chain(self.combat.round_ends())
            .chain(self.combat.fights_deadline())
            .min()
    }

    /// Take a sample if one is due, and save the combat numbers if that is.
    pub fn sample(&mut self, exp: Option<i64>, hp: Option<i64>, now: Instant) -> bool {
        self.combat_due(now);
        if self.time_save.is_some_and(|t| now >= t) {
            self.save_time(now);
        }
        let (Some(run), Some(due)) = (&self.run, self.next_sample) else {
            return false;
        };
        if now < due {
            return false;
        }
        let run_id = run.id;
        let s = Sample {
            at: self.now(),
            exp,
            hp,
        };
        self.with(|st, _| st.sample(run_id, &s));
        self.next_sample = Some(now + SAMPLE_EVERY);
        self.refresh();
        true
    }

    fn refresh(&mut self) {
        let now = self.now();
        self.stats = self.run.as_ref().map(|r| RunStats {
            run_started_at: rfc3339_at(r.started_at),
            exp_per_hour: per_hour(r.totals.exp_gained, now - r.started_at),
            kills: r.totals.kills,
            deaths: r.totals.deaths,
            flees: r.totals.flees,
            rests: r.totals.rests,
            exp_gained: r.totals.exp_gained,
        });
    }

    /// The run's numbers, for the snapshot.
    pub fn snapshot(&self) -> Option<RunStats> {
        self.stats.clone()
    }

    /// The last runs, newest first, and the newest one's samples (the `stats` message). Without
    /// a store, the run in progress only.
    pub fn summaries(&self) -> (Vec<RunSummary>, Vec<ExpSample>) {
        let now = self.now();
        let summary = |started_at: i64, ended_at: Option<i64>, loop_id, t: &Totals| {
            let secs = ended_at.unwrap_or(now) - started_at;
            RunSummary {
                started_at: rfc3339_at(started_at),
                ended_at: ended_at.map(rfc3339_at),
                loop_id,
                minutes: u64::try_from(secs / 60).unwrap_or(0),
                exp_per_hour: per_hour(t.exp_gained, secs),
                kills: t.kills,
                deaths: t.deaths,
                flees: t.flees,
                rests: t.rests,
                exp_gained: t.exp_gained,
            }
        };
        if self.store.is_none() {
            let runs = self.run.iter().map(|r| {
                let loop_id = self.saved.as_ref().and_then(|b| b.loop_id.clone());
                summary(r.started_at, None, loop_id, &r.totals)
            });
            return (runs.collect(), Vec::new());
        }
        let runs = self
            .with(|s, id| s.runs(id, STATS_RUNS))
            .unwrap_or_default();
        let samples = runs
            .first()
            .and_then(|r| self.with(|s, _| s.samples(r.run.id)))
            .unwrap_or_default()
            .into_iter()
            .map(|s| ExpSample {
                at: rfc3339_at(s.at),
                exp: s.exp,
                hp: s.hp.and_then(|hp| i32::try_from(hp).ok()),
            })
            .collect();
        let runs = runs
            .into_iter()
            .map(|r| summary(r.run.started_at, r.run.ended_at, r.run.loop_id, &r.totals))
            .collect();
        (runs, samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exp_per_hour_is_over_a_minute_at_least() {
        assert_eq!(per_hour(9, 10), 540);
        assert_eq!(per_hour(9, 60), 540);
        assert_eq!(per_hour(90, 1800), 180);
        assert_eq!(per_hour(-5, 600), 0);
    }
}
