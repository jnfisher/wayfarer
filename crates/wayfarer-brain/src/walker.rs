//! The walker: a route to a room over the world graph, walked one confirmed step at a time
//! (docs/brain.md "Walking"). It decides what to send next from each action's outcome; the
//! session sends it through the executor. It never fights: combat stops it.
//!
//! A pipelined walk (Task mode's legs) may have two moves in flight: with the belief sure of
//! the room, the next plain move goes ahead of the one in flight ([`Next::ahead`]). Each room
//! confirms its move in order. When the first goes wrong (a room that disagrees, a refusal, a
//! door) the move ahead has gone already: its confirmation is void, and once its answer is in
//! the walker plans again from wherever the belief puts the character.
//!
//! A locked door the character cannot open (its odds nil, [`Traveller::lock_odds`]) is given
//! up at once, with no `bash`. A route through a Hidden exit not showing in the room's exits
//! line searches for it first (`search <dir>`) until it is found, up to [`MAX_SEARCHES`] times.
//!
//! A route through a path window (a stretch of a MegaMud path that opens a sealed Hidden exit
//! from elsewhere, `wayfarer_world::Window`) has its steps in place: a phrase on the way (`pull
//! lever`) is typed and its prompt awaited, and the sealed exit is walked without a search.
//!
//! A locked Door or Gate a lever opens (`Step::lever`, C-077) is tried first like any door;
//! when it refuses and the character cannot open it, the walker goes to the lever, types its
//! phrase, comes back and tries again, once a walk.
//!
//! A route through an Item or Key exit whose item a shop sells goes by the shop when that is the
//! only or the shorter way ([`route_buying`]): there the walker sends `buy <item>` and goes on. A
//! one-charge item (a room ticket) is used up by its exit, so it is no longer counted as carried.
//!
//! [`Traveller::lock_odds`]: wayfarer_world::Traveller::lock_odds

use std::collections::BTreeSet;

use wayfarer_parse::typed::{GameEvent, Refusal};
use wayfarer_proto::{BossLair, RoomKey, Walking};
use wayfarer_world::{
    Belief, Category, Edge, ExitType, Gate, Key, LockState, Purchase, Route, Step, Traveller, mm,
    route_buying, route_within,
};

use crate::brain::Atlas;
use crate::executor::{Action, Confirmed, Expect, Outcome, Refused};
use crate::flee::dir_name;
use crate::position::Position;

/// `bash` commands sent at one locked door, at most, before the walker gives up on it.
pub const MAX_BASHES: u32 = 50;
/// The fewest `bash` commands at a door before giving up on it.
pub const MIN_BASHES: u32 = 3;
/// `bash` commands at a door whose odds are not known (the character's strength not seen yet).
pub const BASHES_UNKNOWN: u32 = 15;

/// How many `bash` commands to send at a locked door the character opens with `odds` per cent
/// a time (`Traveller::lock_odds`; `kb/navigation.md`: genrdn(0,100) < Str + exitpar2): until
/// failing that many times in a row is under one chance in a hundred, between [`MIN_BASHES`]
/// and [`MAX_BASHES`] (C-091). At 30% that is 13; at 10%, 44. A failed bash costs two ticks and
/// now and then 1-4 HP, so three in a row was giving a door up on a coin toss.
pub fn bash_limit(odds: Option<u32>) -> u32 {
    let Some(odds) = odds else {
        return BASHES_UNKNOWN;
    };
    if odds == 0 || odds >= 100 {
        return MIN_BASHES;
    }
    let miss = 1.0 - f64::from(odds) / 100.0;
    let n = (0.01f64.ln() / miss.ln()).ceil();
    // n is positive and small: odds 1% gives 459, clamped below.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = n as u32;
    n.clamp(MIN_BASHES, MAX_BASHES)
}
/// The default of `movement.search_limit`: `search` commands for one hidden exit that find nothing
/// before the walker blocks it for the
/// session. A search is a dice roll (`max(3, perception - 15)` percent, `kb/navigation.md`
/// "Hidden"), so a clumsy character needs many: at the 3% floor 300 empty searches in a row is
/// a one in ten thousand chance, which means the belief is wrong, not the dice.
pub const MAX_SEARCHES: u32 = 300;
/// After the first empty search, and after every this many more, the walker sends `look`: an
/// exit found lately by someone else shows and finds nothing to search.
pub const RECHECK_EVERY: u32 = 5;
/// Rounds of a blocked hidden exit's phrases when they roll for it (`clear rubble`, a test of
/// strength, C-145) before the walker gives the exit up for the walk.
pub const UNBLOCK_TRIES: u32 = 5;
/// The walker says it is still searching after this many empty searches, and each this many.
pub const NARRATE_EVERY: u32 = 10;
/// "No exit" answers in one walk, or from one believed room across walks begun again from it
/// (C-128): the first relocates (look, then replan), the second stops.
pub const MAX_RELOCATIONS: u32 = 2;
/// Routes planned again in one walk before it gives up (the prototype's five attempts).
pub const MAX_REPLANS: u32 = 5;

/// A line for the dev panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Say {
    Notice(String),
    Warning(String),
}

/// What the walker wants done after a call.
#[derive(Debug, Default)]
pub(crate) struct Next {
    /// The action to submit to the executor.
    pub action: Option<Action>,
    pub says: Vec<Say>,
    /// The route started, changed or ended.
    pub route_changed: bool,
    /// The walk ended in its destination: this room.
    pub arrived: Option<Key>,
    /// A move to send ahead of `action` or of the move in flight, if the session may
    /// (pipelining): it says so with [`Walker::went_ahead`].
    pub ahead: Option<Action>,
    /// The walk stopped because the character could not move for now (knocked down, held,
    /// stunned): not a failed walk. A journey walks on from where it is (C-082).
    pub held: bool,
    /// Entries for the position log (C-085): the plans and the surprises.
    pub traces: Vec<serde_json::Value>,
}

impl Next {
    fn notice(&mut self, text: impl Into<String>) {
        self.says.push(Say::Notice(text.into()));
    }

    fn warning(&mut self, text: impl Into<String>) {
        self.says.push(Say::Warning(text.into()));
    }
}

/// What the action in flight is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Doing {
    Move,
    Open,
    Bash,
    /// `use <key>` at a Key exit the character holds the key of.
    UseKey,
    Search,
    /// A phrase that takes a block off a blocked Hidden exit (`Step::unblock`).
    Unblock,
    /// `look` after a search that found nothing, or a blocked exit's phrases: is the exit
    /// showing?
    Recheck,
    Look,
    /// `look` after a room command or a crossing's phrase (C-055): a teleport shows no room
    /// ("You find yourself...elsewhere."), so where it went is looked at, and checked as a
    /// move's room is.
    Arrive,
    /// `buy <item>` in the shop the route passes, for an exit ahead that needs it.
    Buy,
    /// `disarm trap <dir>` at an armed trap the character can disarm (`Step::disarm`, C-117).
    Disarm,
}

/// `disarm trap` tries at one trap before the walk goes through it anyway (MegaMud's Max.
/// Disarm Attempts).
const DISARM_TRIES: u32 = 3;

#[derive(Debug)]
struct Walk {
    to: Key,
    name: String,
    route: Route,
    /// The step of `route` in progress.
    next: usize,
    doing: Doing,
    /// Moves confirmed over the whole walk.
    confirmed: u32,
    bashes: u32,
    /// `use <key>` commands at the step in progress, and the key's name.
    key_tries: u32,
    key: Option<String>,
    /// `search` commands at the step in progress that found nothing.
    searches: u32,
    /// The step in progress's hidden exit was found by a search: move.
    searched: bool,
    /// The phrases of the step in progress's blocked hidden exit typed so far.
    typed: usize,
    /// Rounds of those phrases that left the exit shut ([`UNBLOCK_TRIES`]).
    unblock_tries: u32,
    /// `disarm trap` commands at the step in progress, and whether its trap is done with:
    /// disarmed, or given up on after [`DISARM_TRIES`] (C-117).
    disarm_tries: u32,
    disarmed: bool,
    relocations: u32,
    replans: u32,
    /// Rooms that were not the one the route expected.
    drifts: u32,
    /// Such rooms while the belief held several candidates (C-084): planned again, not lost.
    unsure_moves: u32,
    /// The route was planned while the belief held several candidates: its room is a guess,
    /// and a surprise on it tells which candidate it was not, however sure the belief is
    /// after the move (C-085).
    guessed: bool,
    /// Stop when the action in flight is done, and why.
    stopping: Option<String>,
    /// Moves may be pipelined on this walk.
    pipelined: bool,
    /// The move of step `next + 1` went ahead of the one in flight.
    ahead: bool,
    /// The step before the move ahead went wrong: the move ahead's answer is awaited, then the
    /// walk plans again (`Ok`, why) or ends (`Err`, why).
    void: Option<Result<String, String>>,
    /// The boss lair this walk stops one room short of: `to` is the room before it.
    short_of: Option<Lair>,
    /// An item to buy on the way, for an exit ahead that needs it.
    purchase: Option<Purchase>,
    /// What the shop said to the `buy` in flight: bought, or refused and why.
    heard_buy: Option<Result<(), &'static str>>,
    /// Doors whose lever this walk has gone to (`Step::lever`): a second refusal gives them up.
    levered: BTreeSet<(Key, u8)>,
}

/// A boss lair a walk stops short of.
#[derive(Debug, Clone)]
struct Lair {
    key: Key,
    name: String,
    bosses: Vec<String>,
}

impl Lair {
    /// "Large Wooden Room (boss: minotaur chieftain)".
    fn describe(&self) -> String {
        if self.bosses.is_empty() {
            format!("{} (a boss lair)", self.name)
        } else {
            format!("{} (boss: {})", self.name, self.bosses.join(", "))
        }
    }
}

#[derive(Debug)]
pub(crate) struct Walker {
    walk: Option<Walk>,
    /// Searches for one hidden exit before it is given up (`movement.search_limit`).
    search_limit: u32,
    /// "No exit" answers from one believed room, over every walk begun from it since (C-128):
    /// a walk stopped and begun again does not start the count over.
    relocated: Option<(Key, u32)>,
    /// A `walk_to` that came while an action of the walk it replaces was in flight, and whether
    /// it stops short of a boss lair.
    then: Option<(Key, bool)>,
}

impl Default for Walker {
    fn default() -> Self {
        Self::with_search_limit(MAX_SEARCHES)
    }
}

impl Walker {
    /// Search for a hidden exit up to `limit` times from now on (a walk in progress goes on).
    pub fn set_search_limit(&mut self, limit: u32) {
        self.search_limit = limit;
    }

    /// A walker that searches for a hidden exit up to `limit` times.
    pub fn with_search_limit(limit: u32) -> Self {
        Self {
            walk: None,
            search_limit: limit,
            relocated: None,
            then: None,
        }
    }
}

fn room_name(atlas: &Atlas, k: Key) -> String {
    atlas
        .graph
        .room(k)
        .map_or_else(|| format!("{}/{}", k.0, k.1), |r| r.name.clone())
}

/// Moves into a room the route did not expect, while the belief held several look-alike
/// candidates, that are planned again rather than counted as lost (C-084). The Dragon's Teeth
/// Hills are 931 rooms of one name with 54 exit layouts between them.
pub const MAX_UNSURE_MOVES: u32 = 20;
/// How a walk that starts goes.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Start {
    /// The moves are pipelined.
    pub pipelined: bool,
    /// Unsure of the room, the first step is voted among the candidates from the start (a
    /// loop's leg, C-156), not planned from the lowest of them.
    pub voted: bool,
}

/// Candidates a walk's first step is voted among, at most (C-084).
pub(crate) const VOTERS: usize = 16;

/// The room to plan a walk again to `to` from: the believed room when it is certain; else the
/// first of `near` still a candidate (where the walk was: a refused move or a phrase that was
/// only speech left it there); else, among several look-alike candidates (C-084), the one whose
/// route's first step most of them share, so the first move is right for most of them and the
/// room it reaches narrows them (rather than the lowest-numbered candidate's, right for one).
/// `None`: the position is unknown. With `moving` (a walk that starts, C-156) a candidate that
/// is `to` itself has no vote: "already there" is a guess, and a step tells.
fn origin(
    pos: &Position,
    atlas: &Atlas,
    to: Key,
    lair: Option<Key>,
    near: &[Key],
    moving: bool,
) -> Option<Key> {
    let cands = pos.belief.candidates();
    if cands.len() <= 1 {
        return pos.best();
    }
    if let Some(&k) = near.iter().find(|k| cands.contains(k)) {
        return Some(k);
    }
    // After a move never answered, the room it was sent from, not a vote (C-155).
    if let Some(k) = pos.belief.lean().filter(|&k| !moving || k != to) {
        return Some(k);
    }
    let mut votes: Vec<(String, u32, Key)> = Vec::new();
    for &c in cands.iter().take(VOTERS).filter(|&&c| !moving || c != to) {
        let Some(r) = route_within(&atlas.graph, c, to, &pos.traveller, |k| Some(k) != lair) else {
            continue;
        };
        let first = r.first().map_or_else(String::new, |s| s.command.clone());
        match votes.iter_mut().find(|(cmd, _, _)| *cmd == first) {
            Some(v) => v.1 += 1,
            None => votes.push((first, 1, c)),
        }
    }
    // The most votes; ties to the first seen (the lowest key).
    let mut best: Option<&(String, u32, Key)> = None;
    for v in &votes {
        if best.is_none_or(|b| v.1 > b.1) {
            best = Some(v);
        }
    }
    best.map(|v| v.2).or_else(|| pos.best())
}

/// `use <key>` at one Key exit before the walker gives it up.
const MAX_KEY_TRIES: u32 = 2;

/// The name of the key that turns the Key exit, or the keyed door or gate (C-130), of `step`,
/// when the character holds it.
fn key_for(pos: &Position, atlas: &Atlas, step: &Step) -> Option<String> {
    let e = atlas
        .graph
        .edges(step.from)
        .iter()
        .find(|e| e.dir == step.dir)?;
    held_key(pos, atlas, e)
}

/// The name of the key that turns `e` (a Key exit, or a keyed door or gate), when the
/// character holds it: what the walker types `use <key> <dir>` with.
fn held_key(pos: &Position, atlas: &Atlas, e: &Edge) -> Option<String> {
    match e.gate {
        wayfarer_world::Gate::Key { item } if pos.traveller.keys.contains(&item) => {
            atlas.item_names.get(&item).cloned()
        }
        _ => None,
    }
}

/// Why the locked door of `step` is beyond the character, if its odds are nil: "The door east
/// is beyond my strength (needs more than 250)".
fn hopeless(pos: &Position, atlas: &Atlas, step: &Step) -> Option<String> {
    let e = atlas
        .graph
        .edges(step.from)
        .iter()
        .find(|e| e.dir == step.dir && e.door.is_some())?;
    (pos.traveller.lock_odds(e) == Some(0)).then(|| {
        let what = door_word(atlas, step);
        let dir = dir_name(step.dir);
        // A keyed door without its key (C-130): the key is what it needs.
        if let wayfarer_world::Gate::Key { item } = e.gate
            && let Some(key) = atlas.item_names.get(&item)
        {
            return format!(
                "The {what} {dir} needs the {key} (a bash needs more than {} strength)",
                -e.params[1]
            );
        }
        format!(
            "The {what} {dir} is beyond my strength (needs more than {})",
            -e.params[1]
        )
    })
}

/// "gate" for a Gate, else "door".
fn door_word(atlas: &Atlas, step: &Step) -> &'static str {
    match atlas.graph.edge(step.from, step.dir).map(|e| e.kind) {
        Some(ExitType::Gate) => "gate",
        _ => "door",
    }
}

fn plural(n: usize, one: &str) -> String {
    match n {
        1 => format!("one {one}"),
        n => format!("{n} {one}s"),
    }
}

/// "6 steps, one door".
pub(crate) fn describe(route: &Route) -> String {
    let doors = route.iter().filter(|s| s.door.is_some()).count();
    let mut s = plural(route.len(), "step");
    if doors > 0 {
        s = format!("{s}, {}", plural(doors, "door"));
    }
    s
}

/// "6 steps, buying a room ticket at The Homely Hearth, Common Room".
fn describe_buying(atlas: &Atlas, route: &Route, purchase: Option<&Purchase>) -> String {
    match purchase {
        Some(p) => format!(
            "{}, buying a {} at {}",
            describe(route),
            p.name,
            room_name(atlas, p.shop)
        ),
        None => describe(route),
    }
}

/// Why a shop would not sell: `BuyRefused`'s reason in words.
fn refusal_words(why: &str) -> &'static str {
    match why {
        "poor" => "cannot afford it",
        "not_here" => "not sold here now",
        _ => "unknown to the shop",
    }
}

impl Walker {
    pub fn walking(&self) -> bool {
        self.walk.is_some()
    }

    /// The walk's phrase went and its look where it took the character is the action queued
    /// (`Doing::Arrive`): a stop keeps that look, or the position is lost.
    pub fn arriving(&self) -> bool {
        self.walk.as_ref().is_some_and(|w| w.doing == Doing::Arrive)
    }

    /// A game event: what the shop says to the walk's `buy`.
    pub fn heard(&mut self, ev: &GameEvent) {
        let Some(w) = &mut self.walk else {
            return;
        };
        if w.doing != Doing::Buy {
            return;
        }
        match ev {
            GameEvent::Bought { .. } => w.heard_buy = Some(Ok(())),
            GameEvent::BuyRefused { why } => w.heard_buy = Some(Err(why)),
            _ => {}
        }
    }

    /// The move [`Next::ahead`] proposed went to the executor.
    pub fn went_ahead(&mut self) {
        if let Some(w) = &mut self.walk {
            w.ahead = true;
        }
    }

    /// The move ahead was dropped before it went (combat started).
    pub fn ahead_dropped(&mut self) {
        if let Some(w) = &mut self.walk {
            w.ahead = false;
        }
    }

    /// The wire's `walking`.
    pub fn snapshot(&self) -> Option<Walking> {
        let w = self.walk.as_ref()?;
        Some(Walking {
            to: RoomKey {
                map: w.to.0,
                room: w.to.1,
            },
            name: w.name.clone(),
            steps_left: u32::try_from(w.route.len() - w.next).unwrap_or(u32::MAX),
            step: w.confirmed + 1,
            commands: w.route[w.next..]
                .iter()
                .map(|s| s.command.clone())
                .collect(),
            short_of: w.short_of.as_ref().map(|l| BossLair {
                map: l.key.0,
                room: l.key.1,
                name: l.name.clone(),
                bosses: l.bosses.clone(),
            }),
        })
    }

    /// The locked door the walk is bashing: its room and direction, while it is at it.
    pub fn bashing(&self) -> Option<(Key, u8)> {
        let w = self.walk.as_ref()?;
        let step = w.route.get(w.next)?;
        (w.doing == Doing::Bash).then_some((step.from, step.dir))
    }

    /// Where the walk in progress goes.
    pub fn destination(&self) -> Option<Key> {
        self.walk.as_ref().map(|w| w.to)
    }

    /// The rooms still to pass, from the one the step in progress leaves.
    pub fn route_keys(&self) -> Option<Vec<Key>> {
        let w = self.walk.as_ref()?;
        let rest = &w.route[w.next..];
        let first = rest.first()?.from;
        Some(
            std::iter::once(first)
                .chain(rest.iter().map(|s| s.to))
                .collect(),
        )
    }

    /// A walk to `to`. `busy`: an action of the walk in progress is in flight; the new walk
    /// starts when it is done. It goes as `start` says, and stops one room
    /// short of `to` when `short` and `to` is a boss lair (docs/brain.md "Go to").
    pub fn start_with(
        &mut self,
        pos: &mut Position,
        atlas: &Atlas,
        to: Key,
        busy: bool,
        start: Start,
        short: bool,
    ) -> Next {
        let mut next = Next::default();
        if !atlas.graph.contains(to) {
            next.warning(format!("walk: no room {}/{} in the world pack", to.0, to.1));
            return next;
        }
        if let Some(w) = &mut self.walk {
            if busy {
                w.stopping = Some(format!("walking to {} instead", room_name(atlas, to)));
                self.then = Some((to, short));
                return next;
            }
            self.walk = None;
            next.route_changed = true;
        }
        let name = room_name(atlas, to);
        let from = if start.voted {
            origin(pos, atlas, to, None, &[], true)
        } else {
            pos.best()
        };
        let Some(from) = from else {
            next.warning(format!("Not walking to {name}: the position is unknown"));
            return next;
        };
        let Some((mut r, mut purchase)) = route_buying(
            &atlas.graph,
            from,
            to,
            &pos.traveller,
            &atlas.exit_items,
            |_| true,
        ) else {
            next.warning(format!(
                "Not walking to {name}: no way there from {}",
                room_name(atlas, from)
            ));
            return next;
        };
        if r.is_empty() {
            next.notice(format!("Arrived: {name}"));
            next.arrived = Some(to);
            return next;
        }
        // Stop-short is a route cut: the destination becomes the room before the lair.
        let lair = short
            .then(|| atlas.finder.boss_lair(to, &atlas.monsters))
            .flatten()
            .map(|bosses| Lair {
                key: to,
                name: name.clone(),
                bosses: bosses.iter().map(|m| m.name.clone()).collect(),
            });
        let (to, name) = match &lair {
            Some(lair) => {
                let before = r.pop().expect("a route of a step or more").from;
                // The exit the item was for may have been the lair's.
                purchase = purchase.filter(|p| p.at < r.len());
                if r.is_empty() {
                    next.notice(format!("Stopped one room short of {}", lair.describe()));
                    next.arrived = Some(before);
                    return next;
                }
                next.notice(format!(
                    "Walking to {}: {}, stopping one room short",
                    lair.name,
                    describe_buying(atlas, &r, purchase.as_ref())
                ));
                (before, room_name(atlas, before))
            }
            None => {
                next.notice(format!(
                    "Walking to {name}: {}",
                    describe_buying(atlas, &r, purchase.as_ref())
                ));
                (to, name)
            }
        };
        let mut w = Walk {
            short_of: lair,
            to,
            name,
            route: r,
            next: 0,
            doing: Doing::Move,
            confirmed: 0,
            bashes: 0,
            key_tries: 0,
            key: None,
            searches: 0,
            disarm_tries: 0,
            disarmed: false,
            searched: false,
            typed: 0,
            unblock_tries: 0,
            relocations: 0,
            replans: 0,
            drifts: 0,
            unsure_moves: 0,
            guessed: !pos.belief.certain(),
            stopping: None,
            pipelined: start.pipelined,
            ahead: false,
            void: None,
            purchase,
            heard_buy: None,
            levered: BTreeSet::new(),
        };
        next.traces.push(w.plan_trace(pos, "start"));
        let doing = w.first(pos, &mut next);
        next.action = Some(w.send(doing));
        next.ahead = w.propose_ahead(pos);
        next.route_changed = true;
        self.walk = Some(w);
        next
    }

    /// Stop after the move in flight (`walk_stop`, combat, a typed line). `busy`: an action of
    /// the walk is queued or in flight.
    pub fn stop(&mut self, why: &str, busy: bool) -> Next {
        let mut next = Next::default();
        self.then = None;
        match &mut self.walk {
            None => {}
            Some(w) if busy => {
                if w.stopping.is_none() {
                    w.stopping = Some(why.to_owned());
                }
            }
            Some(_) => self.end(&mut next, Say::Notice(format!("Stopped walking: {why}"))),
        }
        next
    }

    /// Stop at once: the action in flight will never be answered (the session left the realm).
    pub fn abandon(&mut self, why: &str) -> Next {
        let mut next = Next::default();
        self.then = None;
        if self.walk.is_some() {
            self.end(&mut next, Say::Notice(format!("Stopped walking: {why}")));
        }
        next
    }

    fn end(&mut self, next: &mut Next, say: Say) {
        self.walk = None;
        next.says.push(say);
        next.route_changed = true;
    }

    /// The walk's action is done. The position has already read the room it brought, if any;
    /// `seen` is the belief as that room left it (with a move ahead, the position may have
    /// read that move's room too since).
    pub fn outcome(
        &mut self,
        pos: &mut Position,
        atlas: &Atlas,
        action: &Action,
        outcome: Outcome,
        seen: Option<&Belief>,
    ) -> Next {
        let mut next = Next::default();
        let search_limit = self.search_limit;
        let relocated = &mut self.relocated;
        let Some(w) = &mut self.walk else {
            return next;
        };
        if let Some(void) = w.void.take() {
            // The move that went ahead of a step that went wrong: the belief has read its room
            // (or its refusal), so plan from wherever that is.
            let result = match (void, outcome) {
                (Err(why), _) => Err(why),
                (Ok(_), Outcome::TimedOut) => Err(format!("no answer to `{}`", action.command)),
                (Ok(why), _) => w.replan(pos, atlas, &mut next, &why),
            };
            return self.after(pos, atlas, result, next);
        }
        let doing = w.doing;
        let step = w.route[w.next].clone();
        let mut advanced = false;
        let result = match (doing, outcome) {
            (_, Outcome::TimedOut) => Err(format!("no answer to `{}`", action.command)),
            // The game heard a MegaMud crossing's phrase as speech (`You say "go hole"`): the
            // path's walk placed it in the wrong room, and there is no way through here. The
            // character stayed, the crossing is barred for the session, and the walk goes
            // round (C-086). A room command is the game's own: speech there means the position
            // is wrong, and the look after it tells where the character is (C-055).
            (Doing::Move, Outcome::Confirmed(Confirmed::Prompt))
                if step.exit_type == ExitType::PathCommand && pos.spoken(&action.command) =>
            {
                pos.block(step.from, step.dir);
                next.traces.push(serde_json::json!({
                    "kind": "barred",
                    "phrase": action.command,
                    "from": key_str(step.from),
                    "to": key_str(step.to),
                }));
                next.warning(format!(
                    "`{}` is only speech in {}: going round",
                    action.command,
                    room_name(atlas, step.from)
                ));
                w.replan(
                    pos,
                    atlas,
                    &mut next,
                    &format!("`{}` was only speech", action.command),
                )
            }
            // The phrase went and its prompt came: look where it took the character.
            (Doing::Move, Outcome::Confirmed(Confirmed::Prompt)) if step.exit_type.is_command() => {
                Ok(Doing::Arrive)
            }
            // A path window's phrase on the way (`pull lever`): typed, its prompt came, and the
            // character stays where it is.
            (Doing::Move, Outcome::Confirmed(Confirmed::Prompt))
                if step.exit_type == ExitType::RemoteAction =>
            {
                w.advance();
                advanced = true;
                Ok(Doing::Move)
            }
            (Doing::Move | Doing::Arrive, Outcome::Confirmed(Confirmed::Room)) => {
                if seen.unwrap_or(&pos.belief).contains(step.to) {
                    // A one-charge item (a room ticket) stays in the exit's box.
                    if let Some(Gate::Item { item }) =
                        atlas.graph.edge(step.from, step.dir).map(|e| e.gate)
                        && atlas.exit_items.get(&item).is_some_and(|i| i.used_up())
                    {
                        pos.traveller.items.remove(&item);
                        pos.traveller.keys.remove(&item);
                    }
                    w.advance();
                    advanced = true;
                    if w.next == w.route.len() {
                        let (arrival, to) = (w.arrival(), w.to);
                        self.end(&mut next, Say::Notice(arrival));
                        next.arrived = Some(to);
                        return self.then_start(pos, atlas, next);
                    }
                    Ok(Doing::Move)
                } else if doing == Doing::Arrive
                    && step.needs_empty
                    && seen.unwrap_or(&pos.belief).contains(step.from)
                {
                    // The game would not take the phrase while a monster is here (C-119).
                    Err(format!(
                        "`{}` works only with no monster in {}",
                        step.command,
                        room_name(atlas, step.from)
                    ))
                } else {
                    let belief = seen.unwrap_or(&pos.belief);
                    let unsure = !belief.certain();
                    let counted = if (unsure || w.guessed) && w.unsure_moves < MAX_UNSURE_MOVES {
                        "unsure"
                    } else {
                        "drift"
                    };
                    next.traces.push(serde_json::json!({
                        "kind": "surprise",
                        "move": action.command,
                        "expected": key_str(step.to),
                        "count": belief.candidates().len(),
                        "cands": cands_str(belief),
                        "guessed": w.guessed,
                        "unsure": unsure,
                        "counted": counted,
                    }));
                    let seen = pos.title.clone().unwrap_or_else(|| "unknown".to_owned());
                    if counted == "unsure" {
                        // Among rooms that look alike (C-084): the move told which of them it
                        // was not; plan again from what is left, and it is not being lost. A
                        // plan from a guess is the same, sure as the belief may be now (C-085).
                        w.unsure_moves += 1;
                        w.replans = w.replans.saturating_sub(1);
                        w.replan(pos, atlas, &mut next, &format!("not sure which {seen}"))
                    } else {
                        w.drifts += 1;
                        if w.drifts > 1 {
                            Err(format!(
                                "lost the way: expected {}, the room was {seen}",
                                room_name(atlas, step.to)
                            ))
                        } else {
                            w.replan(pos, atlas, &mut next, &format!("the room was {seen}"))
                        }
                    }
                }
            }
            // A shut Key exit ("There is a closed door in that direction!", `kb/navigation.md`
            // "Key"), or a keyed door or gate ("The gate is closed!", its key in `exitpar4`,
            // C-130) with the key held: `use <key> <dir>`, twice at most, then `open <dir>`.
            (
                Doing::Move,
                Outcome::Refused(Refused::DoorClosed { .. } | Refused::Move(Refusal::ClosedDoor)),
            )
            | (Doing::Open, Outcome::Refused(Refused::Locked))
                if step.exit_type == ExitType::Key || key_for(pos, atlas, &step).is_some() =>
            {
                if w.key_tries < MAX_KEY_TRIES && key_for(pos, atlas, &step).is_some() {
                    w.key_tries += 1;
                    w.key = key_for(pos, atlas, &step);
                    Ok(Doing::UseKey)
                } else if w.key_tries == 0 && doing == Doing::Move {
                    // No key held: it may be shut but not locked.
                    Ok(Doing::Open)
                } else {
                    pos.block(step.from, step.dir);
                    let why = format!("the door {} would not unlock", dir_name(step.dir));
                    w.replan(pos, atlas, &mut next, &why)
                }
            }
            // Unlocked (or it was not locked): still shut until opened.
            (Doing::UseKey, Outcome::Confirmed(Confirmed::Prompt)) => Ok(Doing::Open),
            (Doing::Buy, Outcome::Confirmed(_)) => {
                let p = w.purchase.take().expect("buying");
                match w.heard_buy.take() {
                    Some(Ok(())) => {
                        pos.traveller.items.insert(p.item);
                        pos.traveller.keys.insert(p.item);
                        Ok(Doing::Move)
                    }
                    Some(Err(why)) => Err(format!(
                        "could not buy a {}: {}",
                        p.name,
                        refusal_words(why)
                    )),
                    None => Err(format!("could not buy a {}: no answer", p.name)),
                }
            }
            (Doing::Move, Outcome::Refused(Refused::DoorClosed { locked: false })) => {
                Ok(Doing::Open)
            }
            (Doing::Move, Outcome::Refused(Refused::DoorClosed { locked: true }))
            | (Doing::Open, Outcome::Refused(Refused::Locked))
                if !step.lever.is_empty()
                    && !w.levered.contains(&(step.from, step.dir))
                    && hopeless(pos, atlas, &step).is_some() =>
            {
                // Its lever (C-077): there, the phrase and back, then the door again. Only now
                // that it refused: the lever swaps it, so pulling it open would lock it.
                w.levered.insert((step.from, step.dir));
                let what = door_word(atlas, &step);
                let way: Vec<&str> = step.lever.iter().map(|s| s.command.as_str()).collect();
                next.notice(format!(
                    "The {what} {} is opened by a lever: {}",
                    dir_name(step.dir),
                    way.join(", ")
                ));
                w.route.splice(w.next..w.next, step.lever.iter().cloned());
                Ok(Doing::Move)
            }
            (Doing::Move, Outcome::Refused(Refused::DoorClosed { locked: true }))
            | (Doing::Open, Outcome::Refused(Refused::Locked)) => match hopeless(pos, atlas, &step)
            {
                // No `bash` at a door the character can never open.
                Some(why) => {
                    next.notice(why);
                    pos.block(step.from, step.dir);
                    let door = format!("the door {} cannot be opened", dir_name(step.dir));
                    w.replan(pos, atlas, &mut next, &door)
                }
                None => Ok(Doing::Bash),
            },
            (Doing::Move, Outcome::Refused(Refused::Move(Refusal::NoExit)))
                if pos.in_the_dark() && pos.no_exit(atlas, &step.command, step.from) =>
            {
                // Too dark to see, but unsure which of several rooms it was in (C-155): the
                // refusal told which it was not, and it is planned again from what is left.
                let why = format!("no exit `{}`: not where it was thought", step.command);
                w.replan(pos, atlas, &mut next, &why)
            }
            (Doing::Move, Outcome::Refused(Refused::Move(Refusal::NoExit)))
                if pos.in_the_dark() =>
            {
                // Too dark to see (C-128): no look here can put the belief right, so it is
                // given up, and the next room the game shows places the character again.
                pos.lose();
                Err(format!(
                    "lost in the dark: `{}` from {} ({}/{}) was refused",
                    step.command,
                    room_name(atlas, step.from),
                    step.from.0,
                    step.from.1
                ))
            }
            (Doing::Move, Outcome::Refused(Refused::Move(Refusal::NoExit))) => {
                // Pitfall 34: the believed position is wrong. Look, and plan again from
                // where the game says the character is. Counted in this walk, and for the
                // believed room over the walks begun again from it (C-128).
                w.relocations += 1;
                let here = match *relocated {
                    Some((k, n)) if k == step.from => n + 1,
                    _ => 1,
                };
                *relocated = Some((step.from, here));
                if w.relocations >= MAX_RELOCATIONS || here >= MAX_RELOCATIONS {
                    Err(format!("no exit `{}` twice: lost", step.command))
                } else {
                    next.notice(format!("No exit `{}`: looking to relocate", step.command));
                    Ok(Doing::Look)
                }
            }
            // Knocked flat, held or stunned (C-082): the walk stops, and it is not the route's
            // fault; a journey begins it again once the character can move.
            // Lost to confusion each time it was sent (C-095), or with a move ahead from the
            // wrong room: not the route's fault; held, so a journey begins it again.
            (_, Outcome::Refused(Refused::Lost)) => {
                next.held = true;
                Err(format!("`{}` lost to confusion", step.command))
            }
            (Doing::Move, Outcome::Refused(Refused::Move(Refusal::CantMove))) => {
                next.held = true;
                Err(format!(
                    "`{}` refused: {}",
                    step.command,
                    Refusal::CantMove.describe()
                ))
            }
            (Doing::Move, Outcome::Refused(Refused::Move(Refusal::Combat))) => {
                Err("in combat".to_owned())
            }
            (Doing::Move, Outcome::Refused(Refused::Move(reason))) => {
                pos.refused(atlas, &step.command);
                w.replan(
                    pos,
                    atlas,
                    &mut next,
                    &format!("`{}` refused: {}", step.command, reason.describe()),
                )
            }
            (Doing::Open, Outcome::Confirmed(Confirmed::DoorOpened))
            | (Doing::Bash, Outcome::Confirmed(Confirmed::Bash { ok: true })) => Ok(Doing::Move),
            (Doing::Bash, Outcome::Confirmed(Confirmed::Bash { ok: false })) => {
                let odds = atlas
                    .graph
                    .edge(step.from, step.dir)
                    .and_then(|e| pos.traveller.lock_odds(e));
                if w.bashes < bash_limit(odds) {
                    Ok(Doing::Bash)
                } else {
                    pos.block(step.from, step.dir);
                    w.replan(pos, atlas, &mut next, "the door would not bash open")
                }
            }
            (Doing::Disarm, Outcome::Confirmed(Confirmed::Disarm { ok: true })) => {
                w.disarmed = true;
                Ok(Doing::Move)
            }
            // A failure by less than 10 does nothing; a worse one sets the trap off, as walking
            // into it would. Tried again, then walked through (C-117).
            (Doing::Disarm, Outcome::Confirmed(Confirmed::Disarm { ok: false })) => {
                if w.disarm_tries < DISARM_TRIES {
                    Ok(Doing::Disarm)
                } else {
                    w.disarmed = true;
                    next.notice(format!(
                        "Could not disarm the trap {}: going through",
                        dir_name(step.dir)
                    ));
                    Ok(Doing::Move)
                }
            }
            (Doing::Search, Outcome::Confirmed(Confirmed::Search { found: true })) => {
                w.searched = true;
                Ok(Doing::Move)
            }
            // No search without light (`kb/recovery.md` "Light and darkness").
            (Doing::Search, Outcome::Refused(Refused::TooDark)) => Err(format!(
                "too dark to search for the hidden exit {}",
                dir_name(step.dir)
            )),
            (Doing::Search, Outcome::Confirmed(Confirmed::Search { found: false })) => {
                w.searches += 1;
                if w.searches < search_limit {
                    if w.searches % NARRATE_EVERY == 0 {
                        next.notice(format!(
                            "Still searching for the hidden exit {} ({} tries)",
                            dir_name(step.dir),
                            w.searches
                        ));
                    }
                    if w.searches % RECHECK_EVERY == 1 {
                        // An exit found lately (by anyone) needs no search and finds nothing:
                        // `look` to see whether it shows.
                        Ok(Doing::Recheck)
                    } else {
                        Ok(Doing::Search)
                    }
                } else {
                    pos.block(step.from, step.dir);
                    let why = format!("no hidden exit {} found", dir_name(step.dir));
                    w.replan(pos, atlas, &mut next, &why)
                }
            }
            (Doing::Unblock, Outcome::Confirmed(Confirmed::Prompt)) => {
                if w.typed < step.unblock.len() {
                    Ok(Doing::Unblock)
                } else {
                    Ok(Doing::Recheck)
                }
            }
            // A blocked exit its phrases left shut, when they roll for it: typed again, a few
            // rounds (C-145).
            (Doing::Recheck, Outcome::Confirmed(Confirmed::Room))
                if step.unblock_retry
                    && !pos.showing(step.from, step.dir)
                    && w.unblock_tries + 1 < UNBLOCK_TRIES =>
            {
                w.unblock_tries += 1;
                w.typed = 0;
                Ok(Doing::Unblock)
            }
            // A blocked exit its phrases left shut: not tried again this walk.
            (Doing::Recheck, Outcome::Confirmed(Confirmed::Room))
                if !step.unblock.is_empty() && !pos.showing(step.from, step.dir) =>
            {
                pos.block(step.from, step.dir);
                let why = format!("the hidden exit {} did not open", dir_name(step.dir));
                w.replan(pos, atlas, &mut next, &why)
            }
            // Showing: move; else search again (`after`, `Walk::first`).
            (Doing::Recheck, Outcome::Confirmed(Confirmed::Room)) => Ok(Doing::Move),
            (Doing::Look, Outcome::Confirmed(Confirmed::Room)) => {
                w.replan(pos, atlas, &mut next, "relocated")
            }
            (_, other) => Err(format!("`{}`: unexpected {other:?}", action.command)),
        };
        let w = self.walk.as_mut().expect("still walking");
        if w.ahead {
            w.ahead = false;
            if advanced {
                // The move ahead is the move of this step, in flight already; perhaps the next
                // goes ahead of it.
                w.doing = Doing::Move;
                next.ahead = w.propose_ahead(pos);
            } else {
                // It went after a step that went wrong: wait for its answer.
                w.void = Some(result.map(|_| "a move went ahead of a wrong step".to_owned()));
            }
            return next;
        }
        self.after(pos, atlas, result, next)
    }

    /// Go on from an outcome's `result`: stop the walk, arrive, or send the next action.
    fn after(
        &mut self,
        pos: &mut Position,
        atlas: &Atlas,
        result: Result<Doing, String>,
        mut next: Next,
    ) -> Next {
        let w = self.walk.as_mut().expect("still walking");
        match result {
            Err(why) => {
                self.end(&mut next, Say::Warning(format!("Stopped walking: {why}")));
                self.then_start(pos, atlas, next)
            }
            // A phrase that went: where it took the character is looked at before the walk
            // stops, or the position is lost (a teleport shows no room).
            Ok(Doing::Arrive) if w.stopping.is_some() => {
                next.action = Some(w.send(Doing::Arrive));
                next
            }
            Ok(_) if w.stopping.is_some() => {
                let why = w.stopping.take().expect("stopping");
                self.end(&mut next, Say::Notice(format!("Stopped walking: {why}")));
                self.then_start(pos, atlas, next)
            }
            Ok(_) if w.next == w.route.len() => {
                // Replanned from the destination itself.
                let (arrival, to) = (w.arrival(), w.to);
                self.end(&mut next, Say::Notice(arrival));
                next.arrived = Some(to);
                next
            }
            Ok(doing) => {
                let doing = match doing {
                    Doing::Move => w.first(pos, &mut next),
                    other => other,
                };
                next.action = Some(w.send(doing));
                next.ahead = w.propose_ahead(pos);
                next
            }
        }
    }

    /// Start the walk a `walk_to` asked for while the last one was finishing. Only the new
    /// walk's arrival counts: the old one was replaced.
    fn then_start(&mut self, pos: &mut Position, atlas: &Atlas, mut next: Next) -> Next {
        if let Some((to, short)) = self.then.take() {
            let started = self.start_with(pos, atlas, to, false, Start::default(), short);
            next.action = started.action;
            next.says.extend(started.says);
            next.route_changed = true;
            next.arrived = started.arrived;
        }
        next
    }
}

impl Walk {
    /// The step in progress is done: on to the next.
    fn advance(&mut self) {
        self.next += 1;
        self.confirmed += 1;
        self.bashes = 0;
        self.key_tries = 0;
        self.searches = 0;
        self.searched = false;
        self.typed = 0;
        self.unblock_tries = 0;
        self.disarm_tries = 0;
        self.disarmed = false;
    }

    /// What the walk says when it ends in its destination.
    fn arrival(&self) -> String {
        match &self.short_of {
            Some(lair) => format!("Stopped one room short of {}", lair.describe()),
            None => format!("Arrived: {}", self.name),
        }
    }

    /// What to do first at the step in progress: search for its hidden exit when it is not
    /// showing (not in the room's exits line, not found lately), else move.
    fn first(&self, pos: &Position, next: &mut Next) -> Doing {
        if self.purchase.as_ref().is_some_and(|p| p.at == self.next) {
            return Doing::Buy;
        }
        let s = &self.route[self.next];
        if s.exit_type == ExitType::RemoteAction {
            next.notice(format!("Typing `{}` to open the way ahead", s.command));
            return Doing::Move;
        }
        // An armed trap: disarmed first, and the party follows through while it is (C-117).
        if s.disarm && !self.disarmed {
            if self.disarm_tries == 0 {
                next.notice(format!("Disarming the trap {}", dir_name(s.dir)));
            }
            return Doing::Disarm;
        }
        if s.exit_type != ExitType::Hidden
            || s.passable
            || self.searched
            || pos.showing(s.from, s.dir)
        {
            return Doing::Move;
        }
        // Blocked, not hidden: no search finds it, its room's phrases open it.
        if !s.unblock.is_empty() {
            if self.typed == 0 {
                next.notice(format!(
                    "Opening the hidden exit {}: {}",
                    dir_name(s.dir),
                    s.unblock.join(", ")
                ));
            }
            return Doing::Unblock;
        }
        if self.searches == 0 {
            next.notice(format!("Searching for the hidden exit {}", dir_name(s.dir)));
        }
        Doing::Search
    }

    /// The move of the step after the one in progress, to go ahead of it: on a pipelined walk,
    /// with the belief sure of the room, both steps plain moves (a direction, no door), the step
    /// in progress a move, and the walk not stopping.
    fn propose_ahead(&self, pos: &Position) -> Option<Action> {
        let plain = |i: usize| {
            self.route.get(i).filter(|s| {
                s.door.is_none()
                    && !s.disarm
                    && s.exit_type != ExitType::Hidden
                    && mm::direction(&s.command).is_some()
            })
        };
        if !self.pipelined
            || self.ahead
            || self.void.is_some()
            || self.stopping.is_some()
            || self.doing != Doing::Move
            || !pos.belief.certain()
            || self
                .purchase
                .as_ref()
                .is_some_and(|p| p.at <= self.next + 1)
        {
            return None;
        }
        plain(self.next)?;
        let step = plain(self.next + 1)?;
        Some(Action::new(step.command.clone(), Expect::RoomSeen))
    }

    /// The action for `doing` at the step in progress.
    fn send(&mut self, doing: Doing) -> Action {
        self.doing = doing;
        if doing == Doing::Unblock {
            let phrase = self.route[self.next].unblock[self.typed].clone();
            self.typed += 1;
            return Action::new(phrase, Expect::Prompt);
        }
        let step = &self.route[self.next];
        // A room command or a crossing has no direction; only doors are opened by one.
        let dir = mm::DIRS
            .get(usize::from(step.dir))
            .copied()
            .unwrap_or_default();
        match doing {
            // A path window's phrase on the way: its prompt; the character stays.
            Doing::Move if step.exit_type == ExitType::RemoteAction => {
                Action::new(step.command.clone(), Expect::Prompt)
            }
            // A room command or a crossing: its prompt, then a look (`Doing::Arrive`).
            Doing::Move if step.exit_type.is_command() => {
                Action::new(step.command.clone(), Expect::Prompt)
            }
            Doing::Move => Action::new(step.command.clone(), Expect::RoomSeen),
            // After a phrase whose script waits (`adddelay`): the game acts and shows the
            // room only then (the vortices' five seconds), so the look waits as long.
            Doing::Arrive => Action::new("look", Expect::RoomSeen)
                .after(std::time::Duration::from_secs(u64::from(step.delay_secs))),
            Doing::Open => Action::new(format!("open {dir}"), Expect::DoorOpened),
            // A key takes the word after its name as the direction; with none it unlocks nothing.
            Doing::UseKey => Action::new(
                format!("use {} {dir}", self.key.clone().unwrap_or_default()),
                Expect::Prompt,
            ),
            Doing::Bash => {
                self.bashes += 1;
                Action::new(format!("bash {dir}"), Expect::BashResult)
            }
            Doing::Search => Action::new(format!("search {dir}"), Expect::SearchResult),
            Doing::Disarm => {
                self.disarm_tries += 1;
                Action::new(format!("disarm trap {dir}"), Expect::DisarmResult)
            }
            Doing::Unblock => unreachable!("sent above"),
            Doing::Buy => {
                self.heard_buy = None;
                let name = self.purchase.as_ref().map_or("", |p| p.name.as_str());
                Action::new(format!("buy {name}"), Expect::Prompt)
            }
            // `look`, not an empty line: an empty line redisplays the room only in statline
            // FULL modes (`kb/screen-parsing.md`).
            Doing::Look | Doing::Recheck => Action::new("look", Expect::RoomSeen),
        }
    }

    /// Plan again from the believed room. `Ok(Move)` with the new route in place (empty when
    /// already there), or why not.
    fn replan(
        &mut self,
        pos: &Position,
        atlas: &Atlas,
        next: &mut Next,
        why: &str,
    ) -> Result<Doing, String> {
        self.replans += 1;
        if self.replans > MAX_REPLANS {
            return Err(format!("{why}; gave up after {MAX_REPLANS} replans"));
        }
        // A walk stopping short of a boss lair never plans through it.
        let lair = self.short_of.as_ref().map(|l| l.key);
        // Where the step in progress went from: still a candidate (the move was refused, or a
        // phrase was only speech), the walk is still there.
        let near: Vec<Key> = self
            .route
            .get(self.next)
            .map(|s| s.from)
            .into_iter()
            .collect();
        let Some(from) = origin(pos, atlas, self.to, lair, &near, false) else {
            // In a room the map lacks (a player's house): say which.
            return Err(match pos.title.as_deref() {
                Some(t) if atlas.graph.rooms_named(t).is_empty() => {
                    format!("{why}; in {t}, a room not on the map")
                }
                _ => format!("{why}; the position is unknown"),
            });
        };
        let r = route_buying(
            &atlas.graph,
            from,
            self.to,
            &pos.traveller,
            &atlas.exit_items,
            |k| Some(k) != lair,
        );
        let Some((r, purchase)) = r else {
            return Err(format!(
                "{why}; no way to {} from {}",
                self.name,
                room_name(atlas, from)
            ));
        };
        self.bashes = 0;
        self.searches = 0;
        self.searched = false;
        self.typed = 0;
        self.unblock_tries = 0;
        next.route_changed = true;
        if !r.is_empty() {
            next.notice(format!(
                "Replanned ({why}): {}",
                describe_buying(atlas, &r, purchase.as_ref())
            ));
        }
        self.route = r;
        self.next = 0;
        self.purchase = purchase;
        self.guessed = pos.belief.candidates().len() > 1;
        let mut t = self.plan_trace(pos, why);
        t["from"] = key_str(from).into();
        next.traces.push(t);
        Ok(Doing::Move)
    }

    /// The position log's entry for the route just planned (C-085).
    fn plan_trace(&self, pos: &Position, why: &str) -> serde_json::Value {
        serde_json::json!({
            "kind": "plan",
            "why": why,
            "from": self.route.first().map(|s| key_str(s.from)),
            "to": key_str(self.to),
            "steps": self.route.len(),
            "guessed": self.guessed,
            "count": pos.belief.candidates().len(),
            "cands": cands_str(&pos.belief),
        })
    }
}

/// A room as the position log writes it: `2/190`.
pub(crate) fn key_str(k: Key) -> String {
    format!("{}/{}", k.0, k.1)
}

/// The first candidates of `belief`, as the position log writes them.
pub(crate) fn cands_str(belief: &wayfarer_world::Belief) -> Vec<String> {
    belief
        .candidates()
        .iter()
        .take(8)
        .map(|&k| key_str(k))
        .collect()
}

/// What a marked exit's card on the map says (C-163, `map_exit`): its kind in words, what it
/// needs and whether the character has it, whether routes take it, and what the walker does
/// there. The words come from the same checks the walker and the router make
/// ([`wayfarer_world::Traveller::can_take`], the lock odds and [`bash_limit`], the key held,
/// the search limit), so the card cannot say one thing and the bot do another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ExitWords {
    pub kind: String,
    pub needs: Option<String>,
    pub meets: Option<bool>,
    pub has: Option<String>,
    pub passes: bool,
    pub does: String,
}

impl Walker {
    /// The searches for one hidden exit before it is given up (`movement.search_limit`).
    pub fn search_limit(&self) -> u32 {
        self.search_limit
    }
}

/// The item a shop sells (`items`, [`wayfarer_world::exit_items::load`]) that would open the
/// Item or Key exit `e` to `t`, who lacks it: the walk buys it on the way, as
/// [`route_buying`] plans. `None` when `t` passes anyway, or no bought item would help.
pub(crate) fn bought_open<'a>(
    items: &'a std::collections::BTreeMap<i64, wayfarer_world::ExitItem>,
    t: &Traveller,
    e: &Edge,
) -> Option<&'a wayfarer_world::ExitItem> {
    let (Gate::Item { item: n } | Gate::Key { item: n }) = e.gate else {
        return None;
    };
    let sold = items.get(&n).filter(|s| !s.shops.is_empty())?;
    if t.holds(n) || t.can_take(e) {
        return None;
    }
    let mut with = t.clone();
    with.items.insert(n);
    with.keys.insert(n);
    with.can_take(e).then_some(sold)
}

/// Whether `t` gets through exit `e`, buying its item on the way when a shop sells it: what
/// the map's barred marks and an exit's card ([`exit_words`]) both go by, so they agree.
pub(crate) fn passes_buying(
    items: &std::collections::BTreeMap<i64, wayfarer_world::ExitItem>,
    t: &Traveller,
    e: &Edge,
) -> bool {
    t.can_take(e) || bought_open(items, t, e).is_some()
}

/// The words of exit `e` for the character at `pos` ([`ExitWords`]); `search_limit` as the
/// walker's.
#[allow(clippy::too_many_lines)]
pub(crate) fn exit_words(pos: &Position, atlas: &Atlas, e: &Edge, search_limit: u32) -> ExitWords {
    let t = &pos.traveller;
    let way = if e.kind.is_command() {
        format!("`{}`", e.command)
    } else {
        dir_name(e.dir).to_owned()
    };
    let item = |n: i64| {
        atlas
            .item_names
            .get(&n)
            .map_or_else(|| "an item".to_owned(), |name| format!("the {name}"))
    };
    let holding = |n: i64| {
        if t.keys.contains(&n) {
            Some("on the key ring".to_owned())
        } else if t.items.contains(&n) {
            Some("carried".to_owned())
        } else {
            None
        }
    };
    let mut w = ExitWords {
        kind: "an exit".to_owned(),
        needs: None,
        meets: None,
        has: None,
        passes: t.can_take(e),
        does: format!("Goes {way}"),
    };
    // What a gate on who passes, or an item, or a key, asks for.
    match e.gate {
        Gate::Level { min, max } => {
            w.kind = "a level gate".to_owned();
            w.needs = Some(match (min, max) {
                (a, b) if a == b => format!("level {a}"),
                (a, 0) => format!("level {a}"),
                (0, b) => format!("level {b} or below"),
                (a, b) => format!("level {a} to {b}"),
            });
            w.has = t.level.map(|l| format!("level {l}"));
        }
        Gate::Class { only, barred } => {
            w.kind = "a class gate".to_owned();
            let name = |n: i64| {
                atlas
                    .classes
                    .iter()
                    .find(|&(_, &v)| v == n)
                    .map_or_else(|| format!("class {n}"), |(k, _)| k.clone())
            };
            w.needs = Some(if only != 0 {
                format!("a {}", name(only))
            } else {
                format!("any class but {}", name(barred))
            });
            w.has = t.class.map(|c| format!("a {}", name(c)));
        }
        Gate::Race { only, barred } => {
            w.kind = "a race gate".to_owned();
            let name = |n: i64| {
                atlas
                    .races
                    .iter()
                    .find(|&(_, &v)| v == n)
                    .map_or_else(|| format!("race {n}"), |(k, _)| k.clone())
            };
            w.needs = Some(if only != 0 {
                format!("a {}", name(only))
            } else {
                format!("any race but {}", name(barred))
            });
            w.has = t.race.map(|r| format!("a {}", name(r)));
        }
        Gate::Alignment { .. } => {
            w.kind = "an alignment gate".to_owned();
            w.needs = Some("another alignment".to_owned());
        }
        Gate::Item { item: n } | Gate::Key { item: n } => {
            w.needs = Some(item(n));
            w.has = holding(n);
            w.meets = Some(w.has.is_some());
            if matches!(e.gate, Gate::Item { .. }) {
                w.kind = "an item gate".to_owned();
            }
        }
        Gate::Toll { crowns } => {
            w.kind = "a toll".to_owned();
            w.needs = Some(format!("a toll of {crowns}"));
        }
        Gate::Spell | Gate::Cast { .. } => {
            w.kind = "a spell gate".to_owned();
            w.needs = Some("a spell".to_owned());
        }
        Gate::Ability { .. } => {
            w.kind = "an ability gate".to_owned();
            w.needs = Some("an ability".to_owned());
        }
        Gate::Unnamed => w.kind = "a player's house".to_owned(),
        Gate::None => {}
    }
    if matches!(
        e.gate,
        Gate::Level { .. } | Gate::Class { .. } | Gate::Race { .. } | Gate::Alignment { .. }
    ) {
        let known = match e.gate {
            Gate::Level { .. } => t.level.is_some(),
            Gate::Class { .. } => t.class.is_some(),
            Gate::Race { .. } => t.race.is_some(),
            _ => t.evil.is_some(),
        };
        w.meets = known.then(|| t.passer().passes(e.gate));
    }
    let needs = w.needs.clone().unwrap_or_default();
    // Given up on this session: whatever it is, routes leave it until the block lapses.
    if t.blocked.contains(&(e.from, e.dir)) {
        w.passes = false;
        w.does = "Cannot pass for now: given up on this session, tried again within ten minutes"
            .to_owned();
        if e.door.is_some() {
            w.kind = door_kind(e, t.lock_state(e));
        }
        return w;
    }
    match e.kind {
        ExitType::Door | ExitType::Gate | ExitType::Key => {
            let state = if e.kind == ExitType::Key {
                // A Key exit is shut until its key turns it.
                Some(LockState::Locked)
            } else {
                t.lock_state(e)
            };
            w.kind = door_kind(e, state);
            let what = if e.kind == ExitType::Gate {
                "gate"
            } else {
                "door"
            };
            let key = held_key(pos, atlas, e);
            w.does = match state {
                Some(LockState::Open) => format!("Goes {way}: the {what} is open"),
                Some(LockState::Closed) => format!("Opens it, then goes {way}"),
                _ if key.is_some() => format!(
                    "Unlocks it with the {}, then opens it",
                    key.unwrap_or_default()
                ),
                _ if e.kind == ExitType::Key => format!("Cannot pass: {needs} needed"),
                _ => match t.lock_odds(e) {
                    Some(0) if !e.lever.is_empty() && w.passes => {
                        w.kind = format!("{}, opened by a lever elsewhere", w.kind);
                        let steps: Vec<&str> = e.lever.iter().map(|s| s.command.as_str()).collect();
                        format!(
                            "Goes to its lever and back ({}), then goes {way}",
                            steps.join(", ")
                        )
                    }
                    Some(0) if !needs.is_empty() => format!(
                        "Cannot pass: {needs} needed, and a bash needs more than {} strength",
                        -e.params[1]
                    ),
                    Some(0) => format!(
                        "Cannot pass: a bash needs more than {} strength",
                        -e.params[1]
                    ),
                    Some(odds) => format!(
                        "Bashes it open: {odds}% a try, up to {} tries",
                        bash_limit(Some(odds))
                    ),
                    None => format!(
                        "Bashes it open, up to {BASHES_UNKNOWN} tries (its strength not known yet)"
                    ),
                },
            };
        }
        ExitType::Hidden => {
            w.kind = "a hidden exit".to_owned();
            let missing: Vec<String> = e
                .needs
                .iter()
                .filter(|&&i| !t.items.contains(&i))
                .map(|&i| item(i))
                .collect();
            if !e.needs.is_empty() {
                let names: Vec<String> = e.needs.iter().map(|&i| item(i)).collect();
                w.needs = Some(names.join(" and "));
                w.meets = Some(missing.is_empty());
                w.has = missing.is_empty().then(|| "carried".to_owned());
            }
            w.does = if t.found.contains(&(e.from, e.dir)) || pos.showing(e.from, e.dir) {
                format!("Goes {way}: found, showing now")
            } else if e.passable() {
                format!("Goes {way}: never listed, it needs no search")
            } else if e.sealed() {
                if !e.levers.is_empty() && w.passes {
                    w.kind = "a hidden exit opened by a lever elsewhere".to_owned();
                    let levers: Vec<String> = e
                        .levers
                        .iter()
                        .map(|l| format!("`{}` in {}", l.phrase, room_name(atlas, l.room)))
                        .collect();
                    format!(
                        "Goes to its levers first ({}), then goes {way}",
                        levers.join(", ")
                    )
                } else {
                    w.kind = "a hidden exit opened from elsewhere".to_owned();
                    "Cannot pass: it is opened from elsewhere".to_owned()
                }
            } else if !e.unblock.is_empty() {
                if !missing.is_empty() {
                    format!(
                        "Cannot pass: opens with {}, not carried",
                        missing.join(" and ")
                    )
                } else {
                    let said: Vec<String> = e.unblock.iter().map(|p| format!("`{p}`")).collect();
                    let again = if e.unblock_retry {
                        format!(", again until it opens (up to {UNBLOCK_TRIES} times)")
                    } else {
                        String::new()
                    };
                    format!("Says {}{again}, then goes {way}", said.join(", "))
                }
            } else if w.passes {
                let odds = t
                    .search_odds()
                    .map_or_else(String::new, |p| format!(" ({p}% a search)"));
                format!("Searches {way} up to {search_limit} times{odds}, then goes through")
            } else if known_would_take(t, e) {
                "Cannot pass: not known to be here, so no route searches for it".to_owned()
            } else if !missing.is_empty() {
                format!("Cannot pass: needs {}, not carried", missing.join(" and "))
            } else {
                // A gate bars it: left to the gate's wording below.
                format!("Goes {way}")
            };
        }
        ExitType::Text => {
            w.kind = "a phrase".to_owned();
            w.does = if e.command.is_empty() {
                "Cannot pass: no phrase known".to_owned()
            } else {
                format!("Says `{}`", e.command)
            };
        }
        k if k.is_command() => {
            w.kind = match k {
                ExitType::ItemCommand => "an item used here",
                ExitType::AskCommand => "a question asked here",
                ExitType::PathCommand => "a MegaMud crossing",
                ExitType::PathWindow => "a MegaMud path",
                _ => "a room command",
            }
            .to_owned();
            let mut does = if e.command.is_empty() {
                "Cannot pass: no phrase known".to_owned()
            } else {
                format!("Types `{}`", e.command)
            };
            if e.needs_empty {
                does.push_str(" with no monster in the room");
            }
            if e.delay_secs > 0 {
                does.push_str(&format!(", then waits {} s", e.delay_secs));
            }
            w.does = does;
        }
        ExitType::RemoteAction => {
            w.kind = "a lever".to_owned();
            w.passes = false;
            w.does = "Never walked: it opens or shuts another exit".to_owned();
        }
        ExitType::Trap | ExitType::SpellTrap => {
            w.kind = "a trap".to_owned();
            w.does = if t.disarms(e) {
                format!("Disarms the trap first (up to {DISARM_TRIES} tries), then goes {way}")
            } else if e.armed_trap() {
                format!("Goes {way}, through the trap")
            } else {
                format!("Goes {way}: the trap is not armed")
            };
        }
        _ => {}
    }
    // A gate on who passes, an item or a toll, when the kind said nothing of its own.
    if !w.passes && w.does.starts_with("Goes ") {
        let party = e.gate != Gate::None && t.passer().passes(e.gate) && !t.party.is_empty();
        w.does = match e.gate {
            Gate::Toll { .. } => format!("Cannot pass: {needs}, and the bot pays no tolls"),
            _ if party => format!("Cannot pass: {needs} needed by everyone in the party"),
            Gate::Unnamed => "Cannot pass: it leads into a player's house".to_owned(),
            _ if !needs.is_empty() => format!("Cannot pass: {needs} needed"),
            _ => "Cannot pass".to_owned(),
        };
    } else if w.passes && matches!(e.gate, Gate::Item { .. }) && w.meets == Some(true) {
        w.does = format!("Goes {way} with {needs}");
    }
    // An Item or Key exit whose item a shop sells: the walk buys it on the way, at the shop
    // nearest the route (`route_buying` picks it, so a card names it only when there is one).
    if let Some(sold) = bought_open(&atlas.exit_items, t, e) {
        w.passes = true;
        let at = match sold.shops.as_slice() {
            [shop] => room_name(atlas, *shop),
            _ => "the nearest shop that sells it".to_owned(),
        };
        w.does = format!("Buys a {} at {at} on the way, then goes {way}", sold.name);
    }
    debug_assert_eq!(
        w.passes,
        e.kind != ExitType::RemoteAction && passes_buying(&atlas.exit_items, t, e),
        "the card and the map's marks agree"
    );
    w
}

/// Whether `t` would take the hidden exit `e` if it were known to be there: if so, not being
/// known is all it lacks.
fn known_would_take(t: &Traveller, e: &Edge) -> bool {
    let mut known = t.clone();
    known.allow.insert(Category::Hidden);
    known.can_take(e)
}

/// "a door", "a locked gate", "an open door".
fn door_kind(e: &Edge, state: Option<LockState>) -> String {
    let what = if e.kind == ExitType::Gate {
        "gate"
    } else {
        "door"
    };
    match state {
        Some(LockState::Locked) => format!("a locked {what}"),
        Some(LockState::Open) => format!("an open {what}"),
        _ => format!("a {what}"),
    }
}
