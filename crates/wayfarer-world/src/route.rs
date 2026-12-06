//! Shortest routes over the room graph, with the commands to type (`kb/navigation.md`
//! "Routing"; the prototype's `World.path`).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, VecDeque};

use crate::exit_items::ExitItem;
use crate::nav::{Category, Edge, ExitType, Gate, Key, LockState, RoomGraph};

/// What entering a room the traveller avoids costs by default: more than any detour, so
/// another way wins whenever there is one, and still a way when there is not.
pub const AVOID_COST: u32 = 1000;

/// Extra costs on top of 1 per step. The default is the shortest route (John, 2026-10-19):
/// no penalty for rooms that spawn monsters; a door costs one extra step, the `open`, and a
/// hidden exit two per expected `search` ([`Costs::search_cost`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Costs {
    /// Entering a room that spawns monsters (not the destination).
    pub spawn: u32,
    /// Going through a door, gate or key door; a locked one costs this per expected try
    /// ([`Costs::door_cost`]).
    pub door: u32,
    /// Entering a room in [`Traveller::avoid`] (not the destination).
    pub avoid: u32,
    /// Going through a Hidden exit not showing now (not in [`Traveller::found`]): one
    /// `search`; one a search finds costs this per expected search ([`Costs::search_cost`]).
    pub hidden: u32,
    /// Going through an armed trap the traveller cannot disarm ([`Edge::armed_trap`]): it
    /// goes off on every crossing, so a trap-free way round of a few more steps wins (C-117).
    /// One the traveller disarms costs one step, the `disarm trap`.
    pub trap: u32,
}

impl Default for Costs {
    fn default() -> Costs {
        Costs {
            spawn: 0,
            door: 1,
            avoid: AVOID_COST,
            hidden: 2,
            trap: 10,
        }
    }
}

impl Costs {
    /// What a door costs at `odds` percent a try of opening it ([`Traveller::door_odds`]):
    /// `door` per expected try, `door * ceil(100 / odds)`, so a door at 90 % costs two doors
    /// and one at 20 % five. `None` (not locked, or the odds unknown) is one try.
    pub fn door_cost(&self, odds: Option<u32>) -> u32 {
        match odds {
            Some(p) => self.door * 100u32.div_ceil(p.clamp(1, 100)),
            None => self.door,
        }
    }

    /// What searching for a hidden exit costs at `odds` percent a try of finding it
    /// ([`Traveller::search_odds`], C-120): `hidden` per expected search, `hidden * ceil(100 /
    /// odds)`, so a character who finds one in two tries pays four steps and one at the 3 %
    /// floor 68: a known way round of fewer steps wins, and a shorter way through a hidden
    /// exit is taken and searched for, as any player would. `None` (the perception not seen
    /// yet) is one search.
    pub fn search_cost(&self, odds: Option<u32>) -> u32 {
        match odds {
            Some(p) => self.hidden * 100u32.div_ceil(p.clamp(1, 100)),
            None => self.hidden,
        }
    }
}

/// What a gated exit checks of one character: `None` is unknown, and the gate is not checked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Passer {
    pub level: Option<i64>,
    pub class: Option<i64>,
    pub race: Option<i64>,
    /// Evil points.
    pub evil: Option<i64>,
}

impl Passer {
    /// Whether the gate lets this character through: the gates on who the character is
    /// (level, class, race, alignment); every other gate does.
    pub fn passes(&self, gate: Gate) -> bool {
        let in_range = |v: Option<i64>, lo: i64, hi: i64| {
            v.is_none_or(|v| (lo == 0 || v >= lo) && (hi == 0 || v <= hi))
        };
        let one_of = |v: Option<i64>, only: i64, barred: i64| {
            v.is_none_or(|v| if only != 0 { v == only } else { v != barred })
        };
        match gate {
            Gate::Level { min, max } => in_range(self.level, min, max),
            Gate::Class { only, barred } => one_of(self.class, only, barred),
            Gate::Race { only, barred } => one_of(self.race, only, barred),
            Gate::Alignment { min, max } => self.evil.is_none_or(|v| v >= min && v <= max),
            _ => true,
        }
    }
}

/// Who is walking: what the gated exits check, and what this session has learned.
#[derive(Clone, Debug, Default)]
pub struct Traveller {
    /// `None` is unknown, and the gate is not checked.
    pub level: Option<i64>,
    pub class: Option<i64>,
    pub race: Option<i64>,
    /// Evil points.
    pub evil: Option<i64>,
    /// The character's strength and picklocks skill: what a locked door's odds are
    /// ([`Traveller::door_odds`]). `None` is unknown, and every locked door may be bashed.
    pub strength: Option<i64>,
    pub picklocks: Option<i64>,
    /// The character's disarm-traps skill (the status screen's `Traps`): an armed trap on the
    /// route is disarmed first when it is above 0 ([`Traveller::disarms`], C-117).
    pub disarm: Option<i64>,
    /// The character's perception (the status screen's `Perception`): how likely a `search`
    /// finds a hidden exit ([`Traveller::search_odds`], C-120). `None` is unknown.
    pub perception: Option<i64>,
    /// Exits the game refused this session: (room, direction).
    pub blocked: BTreeSet<(Key, u8)>,
    /// Hidden exits showing now: found by a `search`, they hide again after about five
    /// minutes (the caller forgets them).
    pub found: BTreeSet<(Key, u8)>,
    /// The numbers of the key items the character holds: a Key exit they turn can be taken.
    pub keys: BTreeSet<i64>,
    /// The numbers of the items carried that Item exits ask for (a rope and grapple, a room
    /// ticket): the exits they open can be taken.
    pub items: BTreeSet<i64>,
    /// Hidden exits known to be there, to be searched for when not showing: found once this
    /// session, or named by a loop's path.
    pub searchable: BTreeSet<(Key, u8)>,
    /// Doors and gates as the game showed them this session, over the pack's lock states.
    pub doors: BTreeMap<(Key, u8), LockState>,
    /// Exit categories allowed beyond the default.
    pub allow: BTreeSet<Category>,
    /// The members in the realm of the party the traveller leads: they follow it through every
    /// exit it takes, so a level, class, race or alignment gate must let each of them through
    /// too (a level 20 vortex strands a level 12 follower).
    pub party: Vec<Passer>,
    /// Doors, gates and key doors are not taken (a loop generated without doors).
    pub no_doors: bool,
    /// Sealed Hidden exits are not opened by going to their levers first ([`Edge::levers`],
    /// C-118): a loop's legs, and the ways to and from the levers themselves.
    pub no_levers: bool,
    /// Rooms to keep out of when there is another way: where a monster the bot avoids was
    /// last seen. Costly, not impassable ([`Costs::avoid`]).
    pub avoid: BTreeSet<Key>,
    pub costs: Costs,
}

impl Traveller {
    /// Anyone through anything but a Remote Action exit, with no extra costs: how rooms are
    /// connected at all (the belief's search radius).
    pub fn anyone() -> Traveller {
        Traveller {
            allow: [
                Category::Hidden,
                Category::Key,
                Category::Spell,
                Category::Item,
                Category::Toll,
                Category::Cast,
                Category::Ability,
            ]
            .into(),
            costs: Costs {
                spawn: 0,
                door: 0,
                avoid: 0,
                hidden: 0,
                trap: 0,
            },
            ..Traveller::default()
        }
    }

    /// The traveller's own level, class, race and alignment.
    pub fn passer(&self) -> Passer {
        Passer {
            level: self.level,
            class: self.class,
            race: self.race,
            evil: self.evil,
        }
    }

    /// Whether the traveller disarms the trap `e` before going through: an armed trap and a
    /// disarm skill above 0. `disarm trap` succeeds when the skill beats a roll of 0 to 100,
    /// and a failure sets the trap off only as walking into it would, so any skill is worth
    /// the try (`kb/navigation.md` "Trap / Spell Trap").
    pub fn disarms(&self, e: &Edge) -> bool {
        e.armed_trap() && self.disarm.is_some_and(|d| d > 0)
    }

    fn allows(&self, c: Category) -> bool {
        self.allow.contains(&c)
    }

    /// The odds, in percent a try, that a `search` finds a hidden exit: `max(3, perception -
    /// 15)` (`kb/navigation.md` "Hidden"), from 3 to 100. `None` with the perception unknown.
    pub fn search_odds(&self) -> Option<u32> {
        let p = self.perception?;
        Some(u32::try_from((p - 15).clamp(3, 100)).expect("3 to 100"))
    }

    /// What going through the Hidden exit `e` costs this traveller beyond the step: nothing
    /// while it shows or needs no search, the expected searches when a search finds it
    /// ([`Costs::search_cost`]), one search's worth otherwise (its room's phrases).
    fn hidden_cost(&self, e: &Edge) -> u32 {
        if !e.hidden() || e.passable() || self.found.contains(&(e.from, e.dir)) {
            0
        } else if e.needs_search() {
            self.costs.search_cost(self.search_odds())
        } else {
            self.costs.hidden
        }
    }

    /// What walking a door's lever path costs ([`Edge::lever`]): a step each, and the searches
    /// of any hidden exit on the way (C-120).
    fn lever_cost(&self, e: &Edge) -> u32 {
        e.lever
            .iter()
            .map(|s| 1 + self.hidden_cost(s))
            .fold(0u32, u32::saturating_add)
    }

    /// A door's lock state: as the game last showed it, else the pack's.
    pub fn lock_state(&self, e: &Edge) -> Option<LockState> {
        e.door
            .map(|pack| *self.doors.get(&(e.from, e.dir)).unwrap_or(&pack))
    }

    /// The odds, in percent a try, of opening a locked door or gate whatever its state: the
    /// better of a bash, `strength + exitpar2`, and a pick, `picklocks + exitpar2` with
    /// picklocks above 0 (`kb/navigation.md` "Door / Gate"), from 0 to 100; 100 for a keyed
    /// door (`exitpar4` its key, C-130) whose key the traveller holds. `None` for an exit that
    /// is not a Door or Gate (a Key exit is opened with its key), or with the strength unknown.
    pub fn lock_odds(&self, e: &Edge) -> Option<u32> {
        if !matches!(e.kind, ExitType::Door | ExitType::Gate) {
            return None;
        }
        if let Gate::Key { item } = e.gate
            && self.keys.contains(&item)
        {
            return Some(100);
        }
        let bash = self.strength? + e.params[1];
        let pick = self
            .picklocks
            .filter(|&p| p > 0)
            .map_or(i64::MIN, |p| p + e.params[1]);
        Some(u32::try_from(bash.max(pick).clamp(0, 100)).expect("0 to 100"))
    }

    /// [`Traveller::lock_odds`] for a door that is locked ([`Traveller::lock_state`]); `None`
    /// for one that opens with `open`, or is open.
    pub fn door_odds(&self, e: &Edge) -> Option<u32> {
        (self.lock_state(e) == Some(LockState::Locked))
            .then(|| self.lock_odds(e))
            .flatten()
    }

    /// Whether this traveller may take the exit.
    pub fn can_take(&self, e: &Edge) -> bool {
        // A keyed door (C-130) is open to a traveller allowed every key, as a Key exit is,
        // whatever its bash odds; the odds still price it.
        let key_allowed = matches!(e.gate, Gate::Key { .. }) && self.allows(Category::Key);
        if self.blocked.contains(&(e.from, e.dir))
            || (self.no_doors && e.door.is_some())
            || (self.door_odds(e) == Some(0) && e.lever.is_empty() && !key_allowed)
        {
            return false;
        }
        let gate_ok = match e.gate {
            Gate::None => true,
            g @ (Gate::Level { .. }
            | Gate::Class { .. }
            | Gate::Race { .. }
            | Gate::Alignment { .. }) => {
                self.passer().passes(g) && self.party.iter().all(|p| p.passes(g))
            }
            Gate::Item { item } => self.allows(Category::Item) || self.items.contains(&item),
            Gate::Toll { .. } => self.allows(Category::Toll),
            Gate::Spell => self.allows(Category::Spell),
            Gate::Cast { .. } => self.allows(Category::Cast),
            // A keyed door or gate (C-130) is also bashed or picked open as any locked one,
            // when the odds allow (`door_odds`: `None` is not locked, or the strength unknown).
            Gate::Key { item } => {
                self.allows(Category::Key)
                    || self.keys.contains(&item)
                    || (matches!(e.kind, ExitType::Door | ExitType::Gate)
                        && self.door_odds(e).is_none_or(|odds| odds > 0))
            }
            Gate::Ability { .. } => self.allows(Category::Ability),
            Gate::Unnamed => false,
        };
        gate_ok
            && match e.kind {
                ExitType::RemoteAction => false,
                // A sealed exit is never searched for: taken while it shows (opened from
                // elsewhere), or by a path window.
                ExitType::Hidden if e.sealed() => {
                    self.found.contains(&(e.from, e.dir))
                        || (!e.levers.is_empty() && !self.no_levers)
                }
                ExitType::Hidden => {
                    let at = (e.from, e.dir);
                    // Opening it may ask for an item (the Catacombs' titanium fork, `needs`):
                    // carried, or allowed every item; one already showing needs nothing.
                    let tools = e
                        .needs
                        .iter()
                        .all(|i| self.items.contains(i) || self.allows(Category::Item));
                    e.passable()
                        || self.found.contains(&at)
                        || (tools
                            && (self.allows(Category::Hidden) || self.searchable.contains(&at)))
                }
                ExitType::Text
                | ExitType::RoomCommand
                | ExitType::ItemCommand
                | ExitType::AskCommand
                | ExitType::PathCommand => !e.command.is_empty(),
                // Its phrases are typed and its sealed exit opened on the way; every other step
                // the traveller must be able to take.
                ExitType::PathWindow => e
                    .window
                    .iter()
                    .all(|s| s.kind == ExitType::RemoteAction || s.sealed() || self.can_take(s)),
                _ => true,
            }
    }
}

/// One step of a route.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub command: String,
    pub from: Key,
    pub to: Key,
    pub dir: u8,
    pub exit_type: ExitType,
    /// A door on the way, with its lock state as the traveller knows it (the game's this
    /// session, else the pack's): `open`, then `bash` if locked.
    pub door: Option<LockState>,
    /// A blocked Hidden exit: the phrases that open it, typed in its room ([`Edge::unblock`]).
    pub unblock: Vec<String>,
    /// Its phrases roll for it: typed again when the exit stays shut ([`Edge::unblock_retry`]).
    pub unblock_retry: bool,
    /// A Hidden exit walked without a search: `Edge::passable`, or a sealed exit a path
    /// window has opened.
    pub passable: bool,
    /// A Door or Gate a lever opens ([`Edge::lever`]): the steps to the lever, the phrase and
    /// the steps back, walked when the door refuses.
    pub lever: Vec<Step>,
    /// A sealed Hidden exit opened by levers elsewhere, which the route goes to first
    /// ([`Edge::levers`], C-118).
    pub levered: bool,
    /// A room command the game takes only with no monster in the room (`nomonsters`, C-119).
    pub needs_empty: bool,
    /// An armed trap the traveller disarms first (`disarm trap <dir>`, C-117).
    pub disarm: bool,
    /// A room command whose script waits this many seconds before it acts ([`Edge::delay_secs`]):
    /// the look after the phrase waits for it.
    pub delay_secs: u32,
}

impl Step {
    /// The step through `e` (not a path window) for `t`.
    fn through(e: &Edge, t: &Traveller) -> Step {
        Step {
            command: e.command.clone(),
            from: e.from,
            to: e.to,
            dir: e.dir,
            exit_type: e.kind,
            door: t.lock_state(e),
            unblock: e.unblock.clone(),
            unblock_retry: e.unblock_retry,
            passable: e.passable() || e.sealed(),
            lever: e.lever.iter().map(|s| Step::through(s, t)).collect(),
            disarm: t.disarms(e),
            delay_secs: e.delay_secs,
            needs_empty: e.needs_empty,
            levered: e.sealed()
                && !e.levers.is_empty()
                && !t.no_levers
                && !t.found.contains(&(e.from, e.dir)),
        }
    }

    /// A lever's phrase, typed in its room, as a Remote Action step from the room to itself.
    fn pull(l: &crate::nav::Lever) -> Step {
        Step {
            command: l.phrase.clone(),
            from: l.room,
            to: l.room,
            dir: crate::nav::COMMAND_DIRS,
            exit_type: ExitType::RemoteAction,
            door: None,
            unblock: Vec::new(),
            unblock_retry: false,
            passable: false,
            lever: Vec::new(),
            levered: false,
            disarm: false,
            delay_secs: 0,
            needs_empty: false,
        }
    }
}

pub type Route = Vec<Step>;

/// The cheapest route from `from` to `to` (Dijkstra): 1 per step (a path window its steps, and
/// the route has them in its place), plus `costs.spawn` for
/// entering a room that spawns monsters and `costs.avoid` for one the traveller avoids (the
/// destination exempt from both), [`Costs::door_cost`] per door and `costs.hidden` per Hidden
/// exit to search for. Doors the traveller cannot open are left out ([`Traveller::can_take`]).
/// `None` when there is no way; an empty route when `from` is `to`.
pub fn route(graph: &RoomGraph, from: Key, to: Key, t: &Traveller) -> Option<Route> {
    route_within(graph, from, to, t, |_| true)
}

/// [`route`] through the rooms `within` accepts only (`from` and `to` need not be).
pub fn route_within(
    graph: &RoomGraph,
    from: Key,
    to: Key,
    t: &Traveller,
    within: impl Fn(Key) -> bool,
) -> Option<Route> {
    route_core(graph, from, to, t, &within)
}

/// [`route`] with the pack's Hidden exits counted too, each priced by the searches it is
/// expected to take ([`Costs::search_cost`], C-120): a way through a hidden exit the character
/// has not found is taken when it is shorter, searches included, than any way round, as a
/// player who knows the map would take it, and a room whose only way in is such an exit is
/// not "no route". For a walk the player asked for (a Go to, an errand); a loop's legs stay
/// with the exits its path knows ([`route`]). Before C-120 the hidden exits were a last
/// resort, used only when no route by known exits existed, which sent a Go to the long way
/// round whenever one did.
pub fn route_or_search(graph: &RoomGraph, from: Key, to: Key, t: &Traveller) -> Option<Route> {
    route_within_or_search(graph, from, to, t, |_| true)
}

/// [`route_or_search`] through the rooms `within` accepts only.
pub fn route_within_or_search(
    graph: &RoomGraph,
    from: Key,
    to: Key,
    t: &Traveller,
    within: impl Fn(Key) -> bool,
) -> Option<Route> {
    if t.allows(Category::Hidden) {
        return route_core(graph, from, to, t, &within);
    }
    let mut any = t.clone();
    any.allow.insert(Category::Hidden);
    route_core(graph, from, to, &any, &within)
}

fn route_core(
    graph: &RoomGraph,
    from: Key,
    to: Key,
    t: &Traveller,
    within: &dyn Fn(Key) -> bool,
) -> Option<Route> {
    let (src, dst) = (graph.ix(from)?, graph.ix(to)?);
    let mut best: HashMap<u32, u32> = HashMap::from([(src, 0)]);
    let mut prev: HashMap<u32, &Edge> = HashMap::new();
    let mut heap = BinaryHeap::from([Reverse((0u32, src))]);
    while let Some(Reverse((cost, cur))) = heap.pop() {
        if cur == dst {
            break;
        }
        if cost > best[&cur] {
            continue;
        }
        for e in graph.edges_at(cur) {
            if !t.can_take(e) || (e.to_ix != dst && !within(e.to)) {
                continue;
            }
            let mut c = cost + u32::try_from(e.window.len().max(1)).unwrap_or(u32::MAX);
            if e.to_ix != dst && graph.node_at(e.to_ix).spawns {
                c += t.costs.spawn;
            }
            if e.to_ix != dst && t.avoid.contains(&e.to) {
                c += t.costs.avoid;
            }
            if e.door.is_some() {
                c += match t.door_odds(e) {
                    // Opened by its lever: the door, and the way to the lever and back.
                    Some(0) => t.costs.door.saturating_add(t.lever_cost(e)),
                    odds => t.costs.door_cost(odds),
                };
            }
            if e.kind == ExitType::Hidden {
                c = c.saturating_add(t.hidden_cost(e));
                // Opened by levers elsewhere: the way to them and back, more than any detour.
                if e.sealed() && !e.levers.is_empty() && !t.found.contains(&(e.from, e.dir)) {
                    c += LEVER_TOUR_COST;
                }
            }
            if e.armed_trap() {
                c += if t.disarms(e) { 1 } else { t.costs.trap };
            }
            if best.get(&e.to_ix).is_none_or(|&b| c < b) {
                best.insert(e.to_ix, c);
                prev.insert(e.to_ix, e);
                heap.push(Reverse((c, e.to_ix)));
            }
        }
    }
    if src != dst && !prev.contains_key(&dst) {
        return None;
    }
    let mut steps = Vec::new();
    let mut at = dst;
    while at != src {
        let e = prev[&at];
        if e.kind == ExitType::PathWindow {
            // The window types its own levers' phrases on the way: no tour of its own.
            steps.extend(e.window.iter().rev().map(|s| Step {
                levered: false,
                ..Step::through(s, t)
            }));
        } else {
            steps.push(Step::through(e, t));
        }
        at = graph
            .ix(e.from)
            .expect("an edge leaves a room of the graph");
    }
    steps.reverse();
    with_lever_tours(graph, steps, t)
}

/// What a sealed Hidden exit opened by levers elsewhere costs on a route (C-118): the walk to
/// them and back is not known when the route is planned, so it is taken only when there is no
/// other way, a MegaMud path window through the same levers among them (the Crypt's).
pub const LEVER_TOUR_COST: u32 = 1000;

/// `steps` with the lever tour of each sealed Hidden exit it goes through put before it
/// (C-118): from the exit's room to each lever, its phrase there, and back. The levers go in
/// the order the game asks for; in any order, the one nearest the exit goes last, as the
/// passage closes again one exit step (up to about five minutes) after the last block comes off.
/// `None` when a lever cannot be reached.
fn with_lever_tours(graph: &RoomGraph, steps: Vec<Step>, t: &Traveller) -> Option<Route> {
    if !steps.iter().any(|s| s.levered) {
        return Some(steps);
    }
    let plain = Traveller {
        no_levers: true,
        ..t.clone()
    };
    let way = |a: Key, b: Key| route_core(graph, a, b, &plain, &|_| true);
    let mut out = Vec::new();
    for s in steps {
        if s.levered
            && let Some(e) = graph.edge(s.from, s.dir)
        {
            let exit = s.from;
            let mut levers = e.levers.clone();
            if e.levers_any_order {
                // The nearest to the exit last; the others nearest first from the exit.
                let back =
                    |l: &crate::nav::Lever| way(l.room, exit).map_or(usize::MAX, |r| r.len());
                levers.sort_by_key(|l| std::cmp::Reverse(back(l)));
            }
            let mut at = exit;
            for l in &levers {
                out.extend(way(at, l.room)?);
                out.push(Step::pull(l));
                at = l.room;
            }
            out.extend(way(at, exit)?);
        }
        out.push(s);
    }
    Some(out)
}

/// An item to buy on the way: `name` (item number `item`) in the shop room `shop`, before the
/// route's step `at` (the step at `at` leaves the shop).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Purchase {
    pub at: usize,
    pub item: i64,
    pub name: String,
    pub shop: Key,
}

/// The item an Item or Key exit asks for.
fn gate_item(e: &Edge) -> Option<i64> {
    match e.gate {
        Gate::Item { item } | Gate::Key { item } => Some(item),
        _ => None,
    }
}

impl Traveller {
    /// Carries `item`, as an item or as a key.
    pub fn holds(&self, item: i64) -> bool {
        self.items.contains(&item) || self.keys.contains(&item)
    }

    /// This traveller carrying `items` too, as items and as keys.
    fn holding(&self, items: impl IntoIterator<Item = i64>) -> Traveller {
        let mut t = self.clone();
        for n in items {
            t.items.insert(n);
            t.keys.insert(n);
        }
        t
    }

    /// This traveller carrying every item of `items` (those a shop sells).
    fn holding_all(&self, items: &BTreeMap<i64, ExitItem>) -> Traveller {
        self.holding(items.keys().copied())
    }
}

/// [`route_within_or_search`], and when a way through an Item or Key exit whose item a shop
/// sells (`items`, [`crate::exit_items::load`]) is open to the traveller only with that item,
/// the way through the nearest shop selling it: from here to the shop, then on holding it.
/// That way wins when it is the only one or shorter than the plain route. One item a plan: a
/// second is found when the walk plans again after the first.
pub fn route_buying(
    graph: &RoomGraph,
    from: Key,
    to: Key,
    t: &Traveller,
    items: &BTreeMap<i64, ExitItem>,
    within: impl Fn(Key) -> bool,
) -> Option<(Route, Option<Purchase>)> {
    let plain = route_within_or_search(graph, from, to, t, &within);
    let plain_only = |plain: Option<Route>| plain.map(|r| (r, None));
    if items.keys().all(|&n| t.holds(n)) {
        return plain_only(plain);
    }
    let Some(any) = route_within_or_search(graph, from, to, &t.holding_all(items), &within) else {
        return plain_only(plain);
    };
    let Some(item) = any.iter().find_map(|s| {
        graph
            .edge(s.from, s.dir)
            .and_then(gate_item)
            .filter(|&n| items.contains_key(&n) && !t.holds(n))
    }) else {
        return plain_only(plain);
    };
    let sold = &items[&item];
    let holding = t.holding([item]);
    let best = sold
        .shops
        .iter()
        .filter_map(|&shop| {
            let there = route_within_or_search(graph, from, shop, t, &within)?;
            let on = route_within_or_search(graph, shop, to, &holding, &within)?;
            Some((there.len() + on.len(), there, on, shop))
        })
        .min_by_key(|(n, ..)| *n);
    match (plain, best) {
        (Some(p), Some((n, ..))) if p.len() <= n => Some((p, None)),
        (_, Some((_, mut there, on, shop))) => {
            let at = there.len();
            there.extend(on);
            Some((
                there,
                Some(Purchase {
                    at,
                    item,
                    name: sold.name.clone(),
                    shop,
                }),
            ))
        }
        (plain, None) => plain_only(plain),
    }
}

/// [`distances`] as if the traveller carried every item of `items`: the rooms a bought room
/// ticket or rope opens count, in steps from here not counting the way to the shop.
pub fn distances_buying(
    graph: &RoomGraph,
    from: Key,
    radius: u32,
    t: &Traveller,
    items: &BTreeMap<i64, ExitItem>,
) -> HashMap<Key, u32> {
    distances(graph, from, radius, &t.holding_all(items))
}

/// [`distances`], and beyond them the rooms only the pack's Hidden exits lead to, as far as a
/// route would take them ([`route_or_search`]): what is reachable at all.
pub fn distances_any(
    graph: &RoomGraph,
    from: Key,
    radius: u32,
    t: &Traveller,
) -> HashMap<Key, u32> {
    let mut out = distances(graph, from, radius, t);
    if !t.allows(Category::Hidden) {
        let mut any = t.clone();
        any.allow.insert(Category::Hidden);
        for (k, d) in distances(graph, from, radius, &any) {
            out.entry(k).or_insert(d);
        }
    }
    out
}

/// Steps to every room within `radius` steps of `from` (breadth first) by exits the
/// traveller may take.
pub fn distances(graph: &RoomGraph, from: Key, radius: u32, t: &Traveller) -> HashMap<Key, u32> {
    let mut out = HashMap::new();
    let Some(src) = graph.ix(from) else {
        return out;
    };
    let mut seen: HashMap<u32, u32> = HashMap::from([(src, 0)]);
    let mut queue = VecDeque::from([src]);
    while let Some(cur) = queue.pop_front() {
        let d = seen[&cur];
        if d >= radius {
            continue;
        }
        for e in graph.edges_at(cur) {
            if t.can_take(e) && !seen.contains_key(&e.to_ix) {
                seen.insert(e.to_ix, d + 1);
                queue.push_back(e.to_ix);
            }
        }
    }
    out.extend(seen.into_iter().map(|(i, d)| (graph.key_at(i), d)));
    out
}

/// The Hidden exits out of a small pocket: when everything the traveller can reach from `from`
/// is `cap` rooms or fewer, the Hidden exits that lead out of it, (room, direction). Such a
/// pocket (a room behind a hidden door that was entered some other way) has no other way out, so
/// those exits are as good as known. Empty when the reach is larger than `cap`.
pub fn pocket_exits(
    graph: &RoomGraph,
    from: Key,
    cap: usize,
    t: &Traveller,
) -> BTreeSet<(Key, u8)> {
    let mut out = BTreeSet::new();
    let Some(src) = graph.ix(from) else {
        return out;
    };
    let mut seen = HashSet::from([src]);
    let mut queue = VecDeque::from([src]);
    while let Some(cur) = queue.pop_front() {
        for e in graph.edges_at(cur) {
            if t.can_take(e) && seen.insert(e.to_ix) {
                if seen.len() > cap {
                    return out;
                }
                queue.push_back(e.to_ix);
            }
        }
    }
    for &ix in &seen {
        for e in graph.edges_at(ix) {
            if e.hidden() && !e.sealed() && !seen.contains(&e.to_ix) {
                out.insert((graph.key_at(ix), e.dir));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_locked_door_costs_a_door_per_expected_try() {
        let c = Costs::default();
        assert_eq!(c.door_cost(None), 1);
        assert_eq!(c.door_cost(Some(100)), 1);
        assert_eq!(c.door_cost(Some(90)), 2);
        assert_eq!(c.door_cost(Some(50)), 2);
        assert_eq!(c.door_cost(Some(34)), 3);
        assert_eq!(c.door_cost(Some(20)), 5);
        assert_eq!(c.door_cost(Some(1)), 100);
        // Nil odds never reach a cost (the door is left out); they cost as 1 %.
        assert_eq!(c.door_cost(Some(0)), 100);
        assert!(c.door_cost(Some(20)) > c.door_cost(Some(90)));
        // No door cost at all: none per try either.
        let free = Traveller::anyone().costs;
        assert_eq!(free.door_cost(Some(20)), 0);
        assert_eq!((free.hidden, Costs::default().hidden), (0, 2));
    }

    /// C-120: a hidden exit a search finds costs the expected searches, from the perception.
    #[test]
    fn a_hidden_exit_costs_a_search_per_expected_try() {
        let c = Costs::default();
        assert_eq!(c.search_cost(None), 2);
        assert_eq!(c.search_cost(Some(100)), 2);
        assert_eq!(c.search_cost(Some(50)), 4);
        assert_eq!(c.search_cost(Some(25)), 8);
        assert_eq!(c.search_cost(Some(3)), 68);
        assert_eq!(Traveller::anyone().costs.search_cost(Some(3)), 0);
        let odds = |p| {
            Traveller {
                perception: p,
                ..Traveller::default()
            }
            .search_odds()
        };
        assert_eq!(odds(None), None);
        // max(3, perception - 15)
        assert_eq!(odds(Some(10)), Some(3));
        assert_eq!(odds(Some(18)), Some(3));
        assert_eq!(odds(Some(40)), Some(25));
        assert_eq!(odds(Some(65)), Some(50));
        assert_eq!(odds(Some(200)), Some(100));
    }
}
