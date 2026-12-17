//! Task (docs/brain.md "Running a loop", docs/plan/03-engine.md section 4): the bot runs a loop
//! the player chose. It walks to the loop's stop nearest the character, then on to each next
//! stop in loop order, passing by the stops the player unticked and those it passed by lately
//! (a monster to keep away from, a leg that would not get there). There is no respawn clock:
//! every other stop is always ready, and the bot fights whatever it finds, in the room or on the
//! way (instant-spawn lairs come back when the character steps out and in again). At a stop the
//! stop is home, so Fight and Recover work there as in "fight here"; once nothing Fight would
//! attack is left (or what is left has been quiet for [`STOP_QUIET`]) the stop is cleared and
//! Task moves on. With every stop passed by it rests if it must, else waits where it is.
//!
//! Task is below Flee, Recover and Fight: it has control only when none of them wants it. It
//! asks the walker for each leg ([`Step::walk`]); a fight on the way stops the leg (the
//! session sees to that), and Task walks on from wherever it is once the fight is over.
//!
//! A stop no route reaches from where the character is (behind a door it cannot open, a
//! hidden exit it does not know) is passed by for the round without a leg, and tried again
//! the next round; it does not count towards [`GIVE_UPS`]. Unsure of its room, a stop any of
//! the rooms it may be has a route to is one to walk to: the rooms on the way tell which it was.
//!
//! A loop never stops itself (C-156): with no ticked stop in reach it waits where it is and
//! looks again, and after [`GIVE_UPS`] stops passed by in a row it checks where it is.

use std::collections::BTreeSet;
use std::time::Duration;

use tokio::time::Instant;
use wayfarer_parse::typed::GameEvent;
use wayfarer_settings::Settings;
use wayfarer_world::{ExitType, Key, RoomGraph, Traveller, distances, mm, route};

use crate::brain::Atlas;
use crate::executor::{Action, Expect, Outcome};
use crate::flee::dir_name;
use crate::modes::{Mode, Step, View};
use crate::policy::hostile;
use crate::walker::{VOTERS, describe};

/// How long a stop the bot passed by (a monster to keep away from last seen there, a leg that
/// would not get there, a stalemate) is left alone before the loop tries it again.
pub const PASSED_FOR: Duration = Duration::from_secs(5 * 60);
/// The setting that overrides it, in minutes.
const PASSED_BY_MINUTES: &str = "bot.passed_by_minutes";
/// A stop where hostile monsters Fight will not attack are left (refused targets) is cleared
/// once the character's own combat has been quiet this long there.
pub const STOP_QUIET: Duration = Duration::from_secs(20);
/// Legs to one stop that end elsewhere, with no fight on the way, before the stop is passed by
/// this time round ([`PASSED_FOR`] then runs).
pub const LEG_TRIES: u32 = 3;
/// Stops passed by in a row, with no stop reached and nothing killed between, before the bot
/// doubts its position and places itself afresh with a `look`.
pub const GIVE_UPS: u32 = 3;
/// After a leg that ended away from its stop, how long before the next leg starts (C-053): a
/// walk that keeps failing at once (a position the game does not bear out) must not flood the
/// game with moves.
pub const LEG_PAUSE: Duration = Duration::from_secs(5);
/// With no stop in reach, how often the bot checks again by the clock (a block that ran out);
/// what the game shows has it check at once.
const CHECK_AGAIN: Duration = Duration::from_secs(60);

/// The way back of each direction, by its index in [`mm::DIRS`].
const BACK: [u8; 10] = [1, 0, 3, 2, 7, 6, 5, 4, 9, 8];

/// The last step taken only to find out which room it is in ([`Task::find_out`]).
#[derive(Debug)]
struct FindOut {
    at: Instant,
    dir: u8,
    /// The rooms it may have been in then, and the ways tried from that same belief: a step
    /// that was refused told nothing, so the next goes another way.
    rooms: BTreeSet<Key>,
    tried: BTreeSet<u8>,
}

/// Steps from where the character is to `to` by the routes the traveller can take, if any.
pub(crate) fn steps_to(v: &View, to: Key) -> Option<usize> {
    route(&v.atlas.graph, v.room?, to, v.traveller).map(|r| r.len())
}

/// How long until a stop passed by at `passed_at` is tried again ([`PASSED_FOR`]); zero when
/// it never was, or the time is up.
pub fn passed_left(now: Instant, passed_at: Option<Instant>, passed_for: Duration) -> Duration {
    passed_at.map_or(Duration::ZERO, |at| {
        (at + passed_for).saturating_duration_since(now)
    })
}

/// Why no route reaches `to` from `from`: the first exit the traveller `t` may not take on
/// the way a traveller with no strength, no refusals, no gate checked and every hidden exit
/// would go.
pub(crate) fn why_unreachable(
    g: &RoomGraph,
    t: &Traveller,
    keys: &std::collections::HashMap<i64, String>,
    from: Key,
    to: Key,
) -> String {
    let mut open = Traveller {
        level: None,
        class: None,
        race: None,
        evil: None,
        strength: None,
        picklocks: None,
        blocked: BTreeSet::new(),
        party: Vec::new(),
        ..t.clone()
    };
    open.allow.extend(Traveller::anyone().allow);
    let room = |k: Key| {
        g.room(k)
            .map_or_else(|| format!("{}/{}", k.0, k.1), |r| r.name.clone())
    };
    let stuck = route(g, from, to, &open).and_then(|r| {
        r.into_iter().find_map(|s| {
            let e = g
                .edges(s.from)
                .iter()
                .find(|e| e.dir == s.dir && e.to == s.to)?;
            (!t.can_take(e)).then(|| (e.clone(), room(s.from)))
        })
    });
    let Some((e, at)) = stuck else {
        return "no route known".to_owned();
    };
    // A room command or a crossing goes by its phrase: "the exit `go vortex` of ...".
    let dir = if e.kind.is_command() {
        format!("`{}`", e.phrases.first().map_or("", String::as_str))
    } else {
        dir_name(e.dir).to_owned()
    };
    let door = if e.kind == wayfarer_world::ExitType::Gate {
        "gate"
    } else {
        "door"
    };
    if t.door_odds(&e) == Some(0) && e.lever.is_empty() {
        // A keyed door (C-130) without its key, and no strength to bash it.
        if let Some(need) = gate_need(&e, keys)
            && matches!(e.gate, wayfarer_world::Gate::Key { .. })
        {
            return format!("the {door} {dir} of {at} {need} and cannot be bashed open");
        }
        format!("the {door} {dir} of {at} cannot be opened")
    } else if e.door.is_some() && t.blocked.contains(&(e.from, e.dir)) {
        format!("the {door} {dir} of {at} would not open")
    } else if t.blocked.contains(&(e.from, e.dir)) {
        format!("the exit {dir} of {at} was refused")
    } else if e.hidden() && e.needs.iter().any(|i| !t.items.contains(i)) {
        // Its phrases ask for an item the character does not carry (the titanium fork).
        let missing: Vec<String> = e
            .needs
            .iter()
            .filter(|i| !t.items.contains(i))
            .map(|i| {
                keys.get(i)
                    .map_or_else(|| "an item".to_owned(), |n| format!("the {n}"))
            })
            .collect();
        format!(
            "the hidden exit {dir} of {at} opens with {}, not carried",
            missing.join(" and ")
        )
    } else if e.sealed() {
        format!("the hidden exit {dir} of {at} is opened from elsewhere")
    } else if e.hidden() {
        format!("the hidden exit {dir} of {at} is not known")
    } else if let Some(need) = gate_need(&e, keys) {
        // The traveller would pass; a member of the party it leads would not.
        let party = if t.passer().passes(e.gate) {
            ", and not everyone in the party is"
        } else {
            ""
        };
        format!("the exit {dir} of {at} {need}{party}")
    } else {
        "no route known".to_owned()
    }
}

/// What a gated exit asks that the traveller does not have: "is for level 10 only".
pub(crate) fn gate_need(
    e: &wayfarer_world::Edge,
    keys: &std::collections::HashMap<i64, String>,
) -> Option<String> {
    use wayfarer_world::{ExitType, Gate};
    Some(match e.gate {
        Gate::Level { min, max } if min == max => format!("is for level {min} only"),
        Gate::Level { min, max: 0 } => format!("is for level {min} and up"),
        Gate::Level { min: 0, max } => format!("is for level {max} and below"),
        Gate::Level { min, max } => format!("is for levels {min} to {max}"),
        Gate::Class { .. } => "is for another class".to_owned(),
        Gate::Race { .. } => "is for another race".to_owned(),
        Gate::Alignment { .. } => "is for another alignment".to_owned(),
        Gate::Item { item } => match keys.get(&item) {
            Some(name) => format!("needs the {name}"),
            None => "needs an item".to_owned(),
        },
        Gate::Toll { crowns } => format!("takes a toll of {crowns}"),
        Gate::Spell | Gate::Cast { .. } => "needs a spell".to_owned(),
        Gate::Key { item } => match keys.get(&item) {
            Some(name) => format!("needs the {name}"),
            None => "needs a key".to_owned(),
        },
        Gate::Ability { .. } => "needs an ability".to_owned(),
        Gate::Unnamed => "leads into a player's house".to_owned(),
        Gate::None if e.kind == ExitType::RemoteAction => "is opened from elsewhere".to_owned(),
        Gate::None if e.kind.is_phrase() => "takes a phrase not known".to_owned(),
        Gate::None => return None,
    })
}

/// Whole minutes, rounded up: "3 m".
fn minutes(d: Duration) -> String {
    format!("{} m", d.as_secs().div_ceil(60).max(1))
}

/// The loop the bot runs, as the store keeps it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TaskLoop {
    pub id: String,
    /// The stops when the loop was started; they win over what `id` resolves to now.
    pub stops: Vec<Key>,
    /// The stop it is at or walking to.
    pub index: usize,
    /// Stops to pass by this time round.
    pub skip: Vec<usize>,
}

/// One stop of the loop, with what its respawn needs.
#[derive(Debug, Clone)]
struct Stop {
    key: Key,
    name: String,
    /// An arena: its monsters come back at once, with no need to step out and in.
    arena: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Phase {
    /// On the way to the stop at `index` (or about to be).
    Going,
    /// At the stop: hunting it. `quiet_from`: when the character last fought there.
    At {
        kills: Vec<String>,
        quiet_from: Instant,
    },
    /// At the stop, cleared, with no other stop ready: waiting for respawns.
    Waiting,
}

#[derive(Debug)]
pub(crate) struct Task {
    id: String,
    name: String,
    stops: Vec<Stop>,
    /// The stop it is at or walking to.
    index: usize,
    skip: BTreeSet<usize>,
    /// When the bot last passed each stop by, not getting there: [`PASSED_FOR`] runs from then,
    /// so the bot does not try again at once.
    passed: Vec<Option<Instant>>,
    /// How long a stop passed by is left alone (`bot.passed_by_minutes`).
    passed_for: Duration,
    /// `bot.leg_tries`, `bot.give_ups` and `bot.stop_quiet_seconds`.
    leg_tries: u32,
    give_up_after: u32,
    stop_quiet: Duration,
    /// Stops passed by in a row since it last reached a stop or killed something.
    give_ups: u32,
    /// [`GIVE_UPS`] stops were passed by in a row: the `look` it sends places the room afresh.
    suspect: bool,
    /// Sure of its room, with no ticked stop in reach: when it checks again.
    stuck_until: Option<Instant>,
    /// The last "no stop can be reached" line said, so it is said once until it changes or a
    /// stop is reached.
    stuck_said: Option<String>,
    find_out: Option<FindOut>,
    phase: Phase,
    /// Legs to the stop at `index` begun since it last arrived, fought or got closer.
    tries: u32,
    /// It arrived at the loop's first stop since last asked (C-092: the coins are hidden
    /// there).
    at_first: bool,
    /// Stepping out of the stop it stands in and back in: on its way there, but not arrived
    /// until it has been out (C-104).
    stepping_out: bool,
    /// Steps from the stop when the last leg began: a leg that ends closer is progress, not a
    /// try (C-091).
    leg_from: Option<usize>,
    /// When the last leg was seen to have ended away from its stop: the next waits
    /// [`LEG_PAUSE`] from then.
    failed_at: Option<Instant>,
    /// Lines to narrate before the step's own: the stops passed by.
    notes: Vec<String>,
    /// Waiting for respawns with HP to top up: Recover rests first.
    rest: bool,
    /// The last "skipping unreachable stops" line said, so it is said once until it changes.
    unreachable_said: Option<String>,
    /// A room with a monster to fight that a move sent ahead walked past: the next leg goes
    /// back to it first.
    back_to: Option<Key>,
    /// The Combat switch is off (C-161): a stop's monsters are walked past, not waited for.
    no_fight: bool,
}

impl Task {
    /// The loop `id` named `name` with these stops, going first to stop `first`, passing by
    /// the stops `skip`. The stops' names come from the world pack.
    pub fn new(
        atlas: &Atlas,
        settings: &Settings,
        id: String,
        name: String,
        stops: &[Key],
        first: usize,
        skip: BTreeSet<usize>,
    ) -> Task {
        let stops: Vec<Stop> = stops
            .iter()
            .map(|&key| {
                let room = atlas.graph.room(key);
                Stop {
                    key,
                    name: room.map_or_else(|| format!("{}/{}", key.0, key.1), |r| r.name.clone()),
                    arena: room.is_some_and(|r| r.room_type == 2),
                }
            })
            .collect();
        let n = stops.len();
        Task {
            id,
            name,
            passed: vec![None; n],
            passed_for: u64::try_from(settings.int(PASSED_BY_MINUTES))
                .map_or(PASSED_FOR, |m| Duration::from_secs(m * 60)),
            leg_tries: u32::try_from(settings.int("bot.leg_tries")).unwrap_or(LEG_TRIES),
            give_up_after: u32::try_from(settings.int("bot.give_ups")).unwrap_or(GIVE_UPS),
            stop_quiet: u64::try_from(settings.int("bot.stop_quiet_seconds"))
                .map_or(STOP_QUIET, Duration::from_secs),
            no_fight: false,
            give_ups: 0,
            suspect: false,
            stuck_until: None,
            stuck_said: None,
            find_out: None,
            index: first.min(n.saturating_sub(1)),
            skip: skip.into_iter().filter(|&i| i < n).collect(),
            stops,
            phase: Phase::Going,
            tries: 0,
            at_first: false,
            stepping_out: false,
            leg_from: None,
            failed_at: None,
            notes: Vec::new(),
            rest: false,
            unreachable_said: None,
            back_to: None,
        }
    }

    /// The leg stopped for a monster in `room`, but a move sent ahead had gone already: go back
    /// to it before going on.
    pub fn monster_behind(&mut self, room: Key) {
        self.back_to = Some(room);
    }

    /// A stored loop, put back after a restart: on the way to its stop again, nothing cleared.
    pub fn restore(atlas: &Atlas, settings: &Settings, name: String, t: &TaskLoop) -> Task {
        Task::new(
            atlas,
            settings,
            t.id.clone(),
            name,
            &t.stops,
            t.index,
            t.skip.iter().copied().collect(),
        )
    }

    /// What the store keeps.
    pub fn stored(&self) -> TaskLoop {
        TaskLoop {
            id: self.id.clone(),
            stops: self.stops.iter().map(|s| s.key).collect(),
            index: self.index,
            skip: self.skip.iter().copied().collect(),
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// The wire's `task`.
    pub fn snapshot(&self) -> wayfarer_proto::Task {
        let key = |k: Key| wayfarer_proto::RoomKey {
            map: k.0,
            room: k.1,
        };
        wayfarer_proto::Task {
            loop_id: self.id.clone(),
            loop_name: self.name.clone(),
            stop: u32::try_from(self.index).unwrap_or(u32::MAX),
            stops: self.stops.iter().map(|s| key(s.key)).collect(),
            skip: self.skip.iter().map(|&i| key(self.stops[i].key)).collect(),
        }
    }

    /// The stops to pass by from now on (a `run_loop` for this loop again).
    pub fn set_skip(&mut self, skip: BTreeSet<usize>) {
        self.skip = skip.into_iter().filter(|&i| i < self.stops.len()).collect();
    }

    /// The stop it is walking to is one the player unticked.
    pub fn heading_to_skipped(&self) -> bool {
        self.phase == Phase::Going && self.skip.contains(&self.index)
    }

    /// Where Recover rests from and walks back to: the stop it is at or walking to.
    pub fn home(&self) -> Key {
        self.stops[self.index].key
    }

    /// The bot's tick, whichever mode has control: arriving at the stop it walks to starts the
    /// hunt there, so what Fight kills on arrival counts for the stop.
    pub fn observe(&mut self, v: &View) {
        if self.stops.is_empty() {
            return;
        }
        // Out of the stop it steps out of: the way back in is an arrival again.
        if self.stepping_out && v.room.is_some_and(|r| r != self.home()) {
            self.stepping_out = false;
        }
        // Still in the stop it is to step out of (the step held back, or stopped by a fight):
        // not an arrival, so no new stash round and no second clear (C-104).
        if self.phase == Phase::Going && !self.stepping_out && v.room == Some(self.home()) {
            self.tries = 0;
            self.give_ups = 0;
            self.passed[self.index] = None;
            self.stuck_until = None;
            self.stuck_said = None;
            self.at_first |= self.index == 0;
            self.phase = Phase::At {
                kills: Vec::new(),
                quiet_from: v.now,
            };
        }
    }

    /// Whether the bot fights (the Combat switch, C-161): with it off, a stop's monsters are
    /// not waited for.
    pub fn set_fighting(&mut self, fighting: bool) {
        self.no_fight = !fighting;
    }

    /// It arrived at the loop's first stop since last asked.
    pub fn take_at_first(&mut self) -> bool {
        std::mem::take(&mut self.at_first)
    }

    /// The loop's first stop: where its coins are stashed (C-092).
    pub fn first(&self) -> Option<Key> {
        self.stops.first().map(|s| s.key)
    }

    /// A monster died: one more for the stop, if it is at one.
    pub fn killed(&mut self, name: &str, now: Instant) {
        self.give_ups = 0;
        match &mut self.phase {
            Phase::At { kills, quiet_from } => {
                kills.push(name.to_owned());
                *quiet_from = now;
            }
            Phase::Waiting => {
                self.phase = Phase::At {
                    kills: vec![name.to_owned()],
                    quiet_from: now,
                }
            }
            Phase::Going => {}
        }
    }

    /// The bot left the stop it was at or heading to for a monster it does not fight (a flee
    /// from, a stalemate): that stop is passed by this time round, not cleared, and the loop
    /// goes on to the next stop that is ticked and ready (or waits for one).
    pub fn move_on(&mut self, v: &View) {
        let n = self.stops.len();
        if n == 0 {
            return;
        }
        let left = self.index;
        self.passed[left] = Some(v.now);
        self.tries = 0;
        self.notes.push(format!(
            "Stop {} {}: leaving it for now",
            self.nth(left),
            self.stops[left].name
        ));
        let next = (1..n)
            .map(|k| (left + k) % n)
            .find(|&j| !self.skip.contains(&j) && self.ready_in(v.now, j).is_zero());
        match next {
            Some(j) => {
                self.index = j;
                self.phase = Phase::Going;
            }
            None => self.phase = Phase::Waiting,
        }
    }

    /// The lines to narrate before the step's own.
    pub fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    /// Whether the `look` it just asked for is to place the room afresh.
    pub fn take_suspect(&mut self) -> bool {
        std::mem::take(&mut self.suspect)
    }

    /// Waiting with no stop in reach: there is no stop to walk back to after a rest.
    pub fn stuck(&self) -> bool {
        self.stuck_until.is_some()
    }

    /// Whether it wants Recover to rest before the wait for respawns.
    pub fn take_rest(&mut self) -> bool {
        std::mem::take(&mut self.rest)
    }

    /// When a wait ends, for the clock to wake the bot: the next stop to respawn, or a stop's
    /// quiet time running out.
    pub fn wake(&self, now: Instant) -> Option<Instant> {
        let quiet = match &self.phase {
            Phase::At { quiet_from, .. } if !self.no_fight => Some(*quiet_from + self.stop_quiet),
            _ => None,
        };
        let respawn = (0..self.stops.len())
            .filter(|i| !self.skip.contains(i))
            .map(|i| self.ready_in(now, i))
            .filter(|d| !d.is_zero())
            .min()
            .map(|d| now + d);
        let retry = self.failed_at.map(|t| t + LEG_PAUSE).filter(|&t| t > now);
        let find_out = self.find_out.as_ref().map(|f| f.at + LEG_PAUSE);
        let check = self.stuck_until.into_iter().chain(find_out);
        quiet
            .into_iter()
            .chain(respawn)
            .chain(retry)
            .chain(check.filter(|&t| t > now))
            .min()
    }

    fn ready_in(&self, now: Instant, i: usize) -> Duration {
        passed_left(now, self.passed[i], self.passed_for)
    }

    /// The leg its last step asked for did not go (the bot sneaks first, C-048): it is not
    /// counted as a try.
    pub fn walk_deferred(&mut self) {
        self.tries = self.tries.saturating_sub(1);
    }

    /// "stop 3/9".
    fn nth(&self, i: usize) -> String {
        format!("{}/{}", i + 1, self.stops.len())
    }

    /// Head for the stop at `i`: a leg through the walker, or nothing to do when already there.
    fn leg(&mut self, v: &View, i: usize) -> Step {
        self.index = i;
        self.phase = Phase::Going;
        self.tries += 1;
        self.failed_at = None;
        self.stuck_until = None;
        self.leg_from = steps_to(v, self.stops[i].key);
        let s = &self.stops[i];
        let steps = if v.rooms.len() > 1 {
            format!("unsure which of {} rooms this is", v.rooms.len())
        } else {
            v.room
                .and_then(|from| route(&v.atlas.graph, from, s.key, v.traveller))
                .map_or_else(|| "no route known".to_owned(), |r| describe(&r))
        };
        Step::walk(
            s.key,
            format!(
                "Loop {}: to stop {} {} ({steps})",
                self.name,
                self.nth(i),
                s.name
            ),
        )
    }

    /// The ticked stops no route reaches from the character's room. Unsure of the room, those
    /// no walk leads to from any room it may be (at most [`VOTERS`] of them, as the walker
    /// votes): being in the stop already is a guess, not a way there (C-156). None when the
    /// room is unknown.
    fn unreachable(&self, v: &View) -> BTreeSet<usize> {
        let mut out: BTreeSet<usize> = (0..self.stops.len())
            .filter(|i| !v.rooms.is_empty() && !self.skip.contains(i))
            .collect();
        for &from in v.rooms.iter().take(VOTERS) {
            if out.is_empty() {
                break;
            }
            let reach = distances(&v.atlas.graph, from, u32::MAX, v.traveller);
            out.retain(|&i| {
                let to = self.stops[i].key;
                !reach.contains_key(&to) || (!v.certain && to == from)
            });
        }
        out
    }

    /// Why no route reaches the first of the stops `out`, from the room it is sure to be in.
    fn why_not(&self, v: &View, out: &BTreeSet<usize>) -> Option<String> {
        let from = v.room.filter(|_| v.certain)?;
        Some(why_unreachable(
            &v.atlas.graph,
            v.traveller,
            &v.atlas.item_names,
            from,
            self.stops[*out.first()?].key,
        ))
    }

    /// The stops `out` are passed by this round, said once while they and the reason stay the
    /// same: "Skipping 31 stops it cannot reach this round: the door east of Darkwood Forest,
    /// Hidden Keep cannot be opened". Nothing is said from a guess.
    fn say_unreachable(&mut self, v: &View, out: &BTreeSet<usize>) {
        if out.is_empty() {
            self.unreachable_said = None;
            return;
        }
        let Some(why) = self.why_not(v, out) else {
            return;
        };
        let stops = match out.len() {
            1 => "one stop".to_owned(),
            n => format!("{n} stops"),
        };
        let text = format!("Skipping {stops} it cannot reach this round: {why}");
        if self.unreachable_said.as_ref() != Some(&text) {
            self.notes.push(text.clone());
            self.unreachable_said = Some(text);
        }
    }

    /// Sure of its room, and no ticked stop is in reach: it stays on and waits, resting first
    /// if HP is short, and checks again at every tick and each [`CHECK_AGAIN`].
    fn no_stop_in_reach(&mut self, v: &View, why: &str) -> Step {
        let entering = self.stuck_until.is_none();
        self.phase = Phase::Waiting;
        self.stuck_until = Some(v.now + CHECK_AGAIN);
        let text = format!(
            "Loop {}: no stop can be reached from here: {why}; waiting",
            self.name
        );
        self.rest |= entering && v.hp.is_some_and(|hp| hp < v.rest_until());
        if self.stuck_said.as_ref() != Some(&text) {
            self.stuck_said = Some(text.clone());
            return Step::wait(text).warning();
        }
        Step::wait(format!("Loop {}: waiting for a way to a stop", self.name))
    }

    /// Unsure which room it is in, and no leg to a stop would tell: one step by the plain exit
    /// most of the rooms it may be in have, for the room it shows to narrow them down; on the
    /// way it was going rather than back, and [`LEG_PAUSE`] apart. A step, not a walk: a walk
    /// would go on to a room picked by the guess, wherever that led. `None`: not yet (the
    /// party holds, boss fight mode moves nothing), or no such exit.
    fn find_out(&mut self, v: &View) -> Option<Step> {
        let last = self.find_out.as_ref();
        if v.certain
            || v.boss
            || v.party.hold().is_some()
            || last.is_some_and(|f| v.now < f.at + LEG_PAUSE)
        {
            return None;
        }
        let mut votes = [0u32; BACK.len()];
        for &from in v.rooms.iter().take(VOTERS) {
            for e in v.atlas.graph.edges(from) {
                if e.kind == ExitType::Normal
                    && e.door.is_none()
                    && v.traveller.can_take(e)
                    && v.shunned(e.to).is_none()
                    && !v.atlas.finder.is_boss_lair(e.to)
                    && let Some(n) = votes.get_mut(usize::from(e.dir))
                {
                    *n += 1;
                }
            }
        }
        let mut tried = last
            .filter(|f| f.rooms == *v.rooms)
            .map(|f| f.tried.clone())
            .unwrap_or_default();
        let back = last.map(|f| BACK[usize::from(f.dir)]);
        let (dir, _) = (0u8..)
            .zip(votes)
            .filter(|&(_, n)| n > 0)
            .min_by_key(|&(d, n)| (tried.contains(&d), std::cmp::Reverse(n), back == Some(d)))?;
        tried.insert(dir);
        self.phase = Phase::Waiting;
        self.find_out = Some(FindOut {
            at: v.now,
            dir,
            rooms: v.rooms.clone(),
            tried,
        });
        Some(
            Step::send(
                Action::new(mm::DIRS[usize::from(dir)], Expect::RoomSeen),
                format!(
                    "Loop {}: going {} to find out which of {} rooms this is",
                    self.name,
                    dir_name(dir),
                    v.rooms.len()
                ),
            )
            .doing("finding out where it is"),
        )
    }

    /// The stop at `index` is cleared (or was waited at): on to the next stop in loop order that
    /// is ticked and ready; with none, rest if HP is short, else wait here.
    fn next_leg(&mut self, v: &View) -> Step {
        let n = self.stops.len();
        let unreachable = self.unreachable(v);
        if !unreachable.is_empty() && unreachable.len() + self.skip.len() == n {
            if let Some(why) = self.why_not(v, &unreachable) {
                return self.no_stop_in_reach(v, &why);
            }
            self.phase = Phase::Waiting;
            return self.find_out(v).unwrap_or_else(|| {
                Step::wait(format!(
                    "Loop {}: unsure which of {} rooms this is; waiting a moment",
                    self.name,
                    v.rooms.len()
                ))
            });
        }
        self.stuck_until = None;
        self.say_unreachable(v, &unreachable);
        let mut notes = Vec::new();
        for k in 1..=n {
            let j = (self.index + k) % n;
            let s = &self.stops[j];
            if self.skip.contains(&j) {
                notes.push(format!("Skipping {} (unticked)", s.name));
                continue;
            }
            if unreachable.contains(&j) {
                continue;
            }
            let wait = self.ready_in(v.now, j);
            if !wait.is_zero() {
                notes.push(format!(
                    "Stop {} not ready ({})",
                    self.nth(j),
                    minutes(wait)
                ));
                continue;
            }
            if let Some(name) = v.shunned(s.key).filter(|_| Some(s.key) != v.room) {
                // A monster to keep away from was last seen there: passed by this time round.
                notes.push(format!(
                    "Skipping stop {} {}: {name} was last seen there",
                    self.nth(j),
                    s.name
                ));
                self.passed[j] = Some(v.now);
                continue;
            }
            if Some(s.key) == v.room {
                // Ready, and here: the loop's only stop ready, or an arena. Step out and back
                // in to bring the monster of an instant-spawn lair; an arena, or a stop with no
                // way out, waits here.
                self.index = j;
                if !self.stops[j].arena
                    && let Some(step) = self.step_out(v)
                {
                    self.notes.extend(notes);
                    return step;
                }
                // Only a guess that it is here: standing still would not tell (C-156).
                if let Some(step) = self.find_out(v) {
                    self.notes.extend(notes);
                    return step;
                }
                break;
            }
            self.notes.extend(notes);
            return self.leg(v, j);
        }
        let entering = self.phase != Phase::Waiting;
        self.phase = Phase::Waiting;
        if entering {
            // Why it waits, said once.
            self.notes.extend(notes);
        }
        if entering && v.hp.is_some_and(|hp| hp < v.rest_until()) {
            self.rest = true;
            return Step::wait("Waiting for respawns: resting first");
        }
        // Away from the stop it was heading to (passed by): its own wait counts too.
        let here = Some(self.stops[self.index].key) == v.room;
        let next = (0..n)
            .filter(|&j| !(here && j == self.index) && !self.skip.contains(&j))
            .map(|j| self.ready_in(v.now, j))
            .filter(|d| !d.is_zero())
            .min();
        match next {
            Some(d) => Step::wait(format!("Waiting for respawns: next in {}", minutes(d))),
            None if self.skip.len() == n => Step::wait("Waiting: every stop is unticked"),
            None => Step::wait(format!(
                "Waiting for respawns in {}",
                self.stops[self.index].name
            )),
        }
    }

    /// The only ready stop is the one the character stands in, cleared: step out to a room
    /// beside it and back in, which brings an instant-spawn lair's monster (it spawns when a
    /// player enters). An arena needs none of this. The room out is a plain exit, no door, not
    /// a boss lair; a room that is not a Lair is preferred, so the monsters met on the way out
    /// are the fewest. `None` when no exit qualifies: the bot waits here, as it would.
    fn step_out(&mut self, v: &View) -> Option<Step> {
        let g = &v.atlas.graph;
        let from = self.stops[self.index].key;
        let out = g
            .edges(from)
            .iter()
            .filter(|e| e.kind == ExitType::Normal && e.door.is_none() && e.to != from)
            .filter(|e| !v.atlas.finder.is_boss_lair(e.to))
            .filter(|e| route(g, from, e.to, v.traveller).is_some_and(|r| r.len() == 1))
            .filter_map(|e| g.room(e.to).map(|r| (e.to, r.room_type == 3)))
            .min_by_key(|&(_, lair)| lair)?
            .0;
        self.phase = Phase::Going;
        self.stepping_out = true;
        self.tries = 0;
        Some(Step::walk(
            out,
            format!(
                "Loop {}: stepping out of {} and back in",
                self.name, self.stops[self.index].name
            ),
        ))
    }

    /// "Stop 3/9 cleared: 2 minotaurs".
    fn cleared_text(&self, kills: &[String]) -> String {
        let mut counts: Vec<(&str, usize)> = Vec::new();
        for k in kills {
            match counts.iter_mut().find(|(n, _)| n == k) {
                Some((_, c)) => *c += 1,
                None => counts.push((k, 1)),
            }
        }
        let what = if counts.is_empty() {
            "nothing there".to_owned()
        } else {
            counts
                .iter()
                .map(|(n, c)| match c {
                    1 => format!("1 {n}"),
                    c => format!("{c} {n}s"),
                })
                .collect::<Vec<_>>()
                .join(", ")
        };
        format!("Stop {} cleared: {what}", self.nth(self.index))
    }
}

impl Mode for Task {
    fn wants(&self, _v: &View) -> Option<String> {
        Some(format!("running loop {}", self.name))
    }

    fn step(&mut self, v: &View) -> Step {
        if self.stops.is_empty() {
            return Step::wait(format!("Loop {}: no stops", self.name));
        }
        let here = Some(self.home()) == v.room;
        if self.heading_to_skipped() && !here {
            // Unticked on the way: on to the next one.
            return self.next_leg(v);
        }
        if !here {
            // Once: a walk back that ends elsewhere is not tried again.
            if let Some(k) = self.back_to.take()
                && v.room != Some(k)
            {
                return Step::walk(
                    k,
                    format!(
                        "Loop {}: back to {} (a monster there)",
                        self.name,
                        v.room_name(Some(k))
                    ),
                );
            }
            match self.phase {
                // Waiting away from the loop's stops: for one to be ready.
                Phase::Waiting => return self.next_leg(v),
                // Away from the stop it was at (a rest, a flee): back to it.
                Phase::At { .. } => {
                    self.phase = Phase::Going;
                    self.tries = 0;
                }
                Phase::Going => {}
            }
            // The last leg ended closer to the stop than it began: progress, whatever stopped
            // it (a monster that left, a rest, a pickup), so it is not a try (C-091).
            if self.tries > 0
                && let (Some(was), Some(now)) =
                    (self.leg_from, steps_to(v, self.stops[self.index].key))
                && now < was
            {
                self.tries = 0;
                self.failed_at = None;
            }
            if self.tries > 0 {
                // The last leg ended away from the stop: a pause before the next.
                let at = *self.failed_at.get_or_insert(v.now);
                if v.now < at + LEG_PAUSE {
                    return Step::wait(format!(
                        "Loop {}: did not get to stop {}; trying again in a moment",
                        self.name,
                        self.nth(self.index)
                    ))
                    .doing("waiting");
                }
            }
            if self.tries >= self.leg_tries {
                let s = &self.stops[self.index];
                let text = format!(
                    "Stop {} {}: could not get there; passing it by this time round",
                    self.nth(self.index),
                    s.name
                );
                self.passed[self.index] = Some(v.now);
                self.tries = 0;
                self.give_ups += 1;
                if self.give_ups >= self.give_up_after {
                    // The position may be what is wrong: placed afresh, then on round (C-156).
                    let stops = match self.give_ups {
                        1 => "a stop passed by".to_owned(),
                        n => format!("{n} stops passed by in a row"),
                    };
                    self.give_ups = 0;
                    self.suspect = true;
                    self.notes.push(text);
                    return Step::send(
                        Action::new("look", Expect::RoomSeen),
                        format!("Loop {}: {stops}; looking to check where it is", self.name),
                    )
                    .warning()
                    .doing("checking where it is");
                }
                let step = self.next_leg(v);
                self.notes.insert(0, text);
                return step;
            }
            if !self.ready_in(v.now, self.index).is_zero()
                || self.unreachable(v).contains(&self.index)
            {
                // Passed by lately (the look after several was), or no route there now: passed
                // by this round, not a failed leg.
                return self.next_leg(v);
            }
            return self.leg(v, self.index);
        }
        self.observe(v);
        if let Phase::At { kills, quiet_from } = &self.phase {
            // Fight wants nothing here; what hostile monsters remain, it will not attack.
            let lingering = v
                .presence
                .here
                .iter()
                .any(|n| hostile(&v.atlas.monsters, n, v.presence.hint(n)));
            if lingering && !self.no_fight && v.now < *quiet_from + self.stop_quiet {
                return Step::wait(format!(
                    "Stop {}: waiting for it to go quiet",
                    self.nth(self.index)
                ));
            }
            let text = if self.no_fight {
                format!(
                    "Stop {}: passing through, fighting nothing",
                    self.nth(self.index)
                )
            } else {
                self.cleared_text(kills)
            };
            self.notes.push(text);
        }
        self.next_leg(v)
    }

    fn on_event(&mut self, ev: &GameEvent, now: Instant) {
        let at_stop = matches!(self.phase, Phase::At { .. } | Phase::Waiting);
        match ev {
            GameEvent::CombatEngaged | GameEvent::AttackedBy { .. } if at_stop => {
                if let Phase::At { quiet_from, .. } = &mut self.phase {
                    *quiet_from = now;
                } else {
                    self.phase = Phase::At {
                        kills: Vec::new(),
                        quiet_from: now,
                    };
                }
            }
            // A fight on the way: the leg was not a failed one.
            GameEvent::CombatEngaged => self.tries = 0,
            _ => {}
        }
    }

    fn outcome(&mut self, _action: &Action, _outcome: Outcome) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_stop_passed_by_is_left_alone_for_five_minutes() {
        let t0 = Instant::now();
        let min = Duration::from_secs(60);
        // Never passed by: ready.
        assert_eq!(passed_left(t0, None, PASSED_FOR), Duration::ZERO);
        // Passed by now: five minutes.
        assert_eq!(passed_left(t0, Some(t0), PASSED_FOR), 5 * min);
        assert_eq!(passed_left(t0 + 2 * min, Some(t0), PASSED_FOR), 3 * min);
        assert_eq!(
            passed_left(t0 + 5 * min, Some(t0), PASSED_FOR),
            Duration::ZERO
        );
        assert_eq!(
            passed_left(t0 + 9 * min, Some(t0), PASSED_FOR),
            Duration::ZERO
        );
    }

    #[test]
    fn waits_are_whole_minutes_rounded_up() {
        assert_eq!(minutes(Duration::from_secs(1)), "1 m");
        assert_eq!(minutes(Duration::from_secs(60)), "1 m");
        assert_eq!(minutes(Duration::from_secs(61)), "2 m");
        assert_eq!(minutes(Duration::ZERO), "1 m");
    }
}
