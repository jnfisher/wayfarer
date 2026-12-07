//! The room graph: every room and exit of the pack in memory, with what it takes to go through
//! each exit (`kb/navigation.md` "Exit types and how to take them"). It holds no state: doors
//! the character opened, hidden exits found and exits the game refused belong to the caller
//! ([`crate::route::Traveller`]).

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::ops::Range;

use crate::monsters::Monsters;
use crate::pack::{Room, WorldPack};
use crate::{Error, mm};

pub use crate::walk::Key;

/// The game's exit types, in `exittypes` code order (`mm::EXIT_TYPES`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ExitType {
    Normal,
    Spell,
    Key,
    Item,
    Toll,
    Action,
    Hidden,
    Door,
    MapChange,
    Trap,
    Text,
    Gate,
    RemoteAction,
    Class,
    Race,
    Level,
    Timed,
    Ticket,
    UserCount,
    BlockGuard,
    Alignment,
    Delay,
    Cast,
    Ability,
    SpellTrap,
    /// Not an exit of the pack: a line of the room's command text that teleports (`ring chime`
    /// on Slum Street, C-052), the phrase typed.
    RoomCommand,
    /// Not an exit of the pack: an item used where its fixture is, whose script teleports (the
    /// potion of levitation at Mossy Cave, Waterfall), the game's own `use` command typed, with
    /// the item for a gate.
    ItemCommand,
    /// Not an exit of the pack: a question to a monster of the room whose answer's script
    /// teleports (`ask Balthazar journey`), typed where the monster spawns.
    AskCommand,
    /// Not an exit of the pack: a phrase a MegaMud path types where the pack has no way
    /// through to the room its next step starts in (C-052).
    PathCommand,
    /// Not an exit of the pack: a stretch of a MegaMud path, replayed step by step, that opens a
    /// sealed Hidden exit from elsewhere and goes through it ([`Edge::window`]).
    PathWindow,
}

const EXIT_TYPES: [ExitType; 25] = {
    use ExitType::*;
    [
        Normal,
        Spell,
        Key,
        Item,
        Toll,
        Action,
        Hidden,
        Door,
        MapChange,
        Trap,
        Text,
        Gate,
        RemoteAction,
        Class,
        Race,
        Level,
        Timed,
        Ticket,
        UserCount,
        BlockGuard,
        Alignment,
        Delay,
        Cast,
        Ability,
        SpellTrap,
    ]
};

/// Whether an exit shows in `Obvious exits` (`kb/screen-patterns.md` section 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listing {
    Always,
    /// Shown or not depending on state: a Trap or Timed exit, or a Hidden one once found.
    Maybe,
    /// Text and Remote Action exits are never listed.
    Never,
}

impl ExitType {
    /// The pack's name for a type: `"Normal"`, `"Map Change"`, ...
    pub fn from_name(name: &str) -> Option<ExitType> {
        mm::EXIT_TYPES
            .iter()
            .position(|n| *n == name)
            .map(|i| EXIT_TYPES[i])
    }

    pub fn name(self) -> &'static str {
        match self {
            ExitType::RoomCommand => "Room Command",
            ExitType::ItemCommand => "Item Command",
            ExitType::AskCommand => "Ask Command",
            ExitType::PathCommand => "Path Command",
            ExitType::PathWindow => "Path Window",
            _ => mm::EXIT_TYPES[self as usize],
        }
    }

    /// Taken by typing a phrase, not a direction: Text exits, room commands and MegaMud's
    /// crossings.
    pub fn is_phrase(self) -> bool {
        matches!(
            self,
            ExitType::Text
                | ExitType::RoomCommand
                | ExitType::ItemCommand
                | ExitType::AskCommand
                | ExitType::PathCommand
        )
    }

    /// Not an exit at all, but a way through C-052 or a path window adds: never listed, never
    /// drawn, and its `dir` is past the ten directions.
    pub fn is_command(self) -> bool {
        matches!(
            self,
            ExitType::RoomCommand
                | ExitType::ItemCommand
                | ExitType::AskCommand
                | ExitType::PathCommand
                | ExitType::PathWindow
        )
    }

    pub fn listing(self) -> Listing {
        match self {
            ExitType::Text
            | ExitType::RemoteAction
            | ExitType::RoomCommand
            | ExitType::ItemCommand
            | ExitType::AskCommand
            | ExitType::PathCommand
            | ExitType::PathWindow => Listing::Never,
            ExitType::Hidden | ExitType::Trap | ExitType::SpellTrap | ExitType::Timed => {
                Listing::Maybe
            }
            _ => Listing::Always,
        }
    }

    /// Doors, gates and key doors: they have a lock state.
    pub fn is_door(self) -> bool {
        matches!(self, ExitType::Door | ExitType::Gate | ExitType::Key)
    }
}

/// A door's lock state (`LOCK_OPEN/CLOSED/LOCKED`): `exitpar1` of a Door or Gate, `exitpar2`
/// of a Key exit. The pack holds the export's state; a cold start locks every door.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockState {
    Open,
    Closed,
    Locked,
}

impl LockState {
    fn from_param(p: i64) -> LockState {
        match p {
            0 => LockState::Open,
            1 => LockState::Closed,
            _ => LockState::Locked,
        }
    }
}

/// Exit kinds that need something the character may not have; routes skip them unless the
/// [`crate::route::Traveller`] allows the category. Remote Action exits are never walked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    /// Every Hidden exit, found or not (otherwise only the found ones).
    Hidden,
    Key,
    Spell,
    Item,
    Toll,
    Cast,
    Ability,
}

/// What an exit asks of the character, from its parameters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    None,
    /// `exitpar1` minimum, `exitpar2` maximum; 0 is no limit.
    Level {
        min: i64,
        max: i64,
    },
    /// `exitpar1` the one class allowed, else `exitpar2` the one barred.
    Class {
        only: i64,
        barred: i64,
    },
    Race {
        only: i64,
        barred: i64,
    },
    /// Evil points between `exitpar1` (as a signed int) and `exitpar2`.
    Alignment {
        min: i64,
        max: i64,
    },
    Item {
        item: i64,
    },
    Toll {
        crowns: i64,
    },
    Spell,
    Cast {
        spell: i64,
    },
    /// `exitpar1` the number of the key item that turns it.
    Key {
        item: i64,
    },
    Ability {
        ability: i64,
        min: i64,
        max: i64,
    },
    /// Into a room the pack has no name for: a player's house (C-053). Never taken.
    Unnamed,
}

/// One exit, as the graph keeps it.
#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    pub from: Key,
    pub to: Key,
    /// 0-9: N S E W NE NW SE SW U D; a room command or a MegaMud crossing numbers on from
    /// [`COMMAND_DIRS`].
    pub dir: u8,
    pub kind: ExitType,
    /// What to type: `n` for a direction, the phrase for a Text exit (empty for a Text exit
    /// whose message has no text, or a room command with no phrase the game would read as
    /// one, which can't be taken).
    pub command: String,
    /// Every phrase a Text exit, a room command or a crossing takes, or a Remote Action's
    /// message has; empty for other exits.
    pub phrases: Vec<String>,
    /// A Hidden exit that is blocked, not searched for: the phrases of its own room's Remote
    /// Action exits that take its blocks off, in the order to type them ([`unblocking`]).
    /// Empty for any other exit, and for one its room's Remote Actions can't open.
    pub unblock: Vec<String>,
    /// The items the `unblock` phrases ask for (`exitpar4` of the Remote Actions, carried; the
    /// Catacombs' passages open at `aim fork east` with the titanium fork). Empty for any other
    /// exit, and for phrases that ask for nothing.
    pub needs: Vec<i64>,
    /// The seconds a room command's script waits before it acts (`adddelay`): the Darkwood
    /// vortices teleport five seconds after `go vortex`, the prompt coming at once and the
    /// room when they fire. 0 for an exit, and for a way with no wait.
    pub delay_secs: u32,
    /// A Hidden exit that can be opened and whose own name (message `exitpar4`) is blank in all
    /// three texts: once open, the game lists it as an empty slot, `north, , west`, with no
    /// direction (C-076: the Labyrinth's `river` exit east, 1/1972).
    pub lists_blank: bool,
    pub gate: Gate,
    /// Doors, gates and key doors, with the pack's lock state.
    pub door: Option<LockState>,
    /// `exitpar1`..`exitpar4`, raw.
    pub params: [i64; 4],
    /// A path window's steps, in order: exits, and the phrases typed on the way as Remote
    /// Action edges from their room to itself; the last is the sealed exit they open. Empty for
    /// any other way through.
    pub window: Vec<Edge>,
    /// A Door or Gate a lever opens (a Remote Action on it, C-077): the way to the lever's room
    /// over Normal exits and Hidden exits a search finds or anyone walks (C-120: the Grand
    /// Stair's gate, 7/150, is opened from a Guard Room behind a hidden exit), the phrase as a
    /// Remote Action edge from that room to itself, and the way back; just the phrase when the
    /// lever is in the door's own room. Walked only when the door refuses, as the lever swaps
    /// the door between open and locked (`kb/navigation.md` "Remote Action"). Empty for any
    /// other exit.
    pub lever: Vec<Edge>,
    /// A sealed Hidden exit whose blocks the Remote Actions of other rooms take off (C-118):
    /// the lever rooms and their phrases, one per block (or one that takes every block), in
    /// the order the game asks for, or any order when `levers_any_order`. A route through it
    /// goes to each lever first ([`crate::route`]). Empty for any other exit.
    pub levers: Vec<Lever>,
    pub levers_any_order: bool,
    /// A room command that needs the room clear of monsters (`nomonsters`, C-119): the
    /// Dark Chamber's `push panel`.
    pub needs_empty: bool,
    /// A blocked Hidden exit some of whose `unblock` phrases roll for it (C-145: `clear
    /// rubble` is a test of strength), and the Remote Action of such a phrase: typed again when
    /// the exit stays shut. False for any other.
    pub unblock_retry: bool,
    pub(crate) to_ix: u32,
}

/// A lever that takes a block off a sealed Hidden exit from another room ([`Edge::levers`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lever {
    /// The room the phrase is typed in.
    pub room: Key,
    pub phrase: String,
}

impl Edge {
    pub fn hidden(&self) -> bool {
        self.kind == ExitType::Hidden
    }

    /// A Trap or Spell Trap that goes off on every crossing: `exitpar2` kind 0 or 3. Kind 2
    /// goes off only when walked into on purpose, 1 and 4 are disarmed (`kb/navigation.md`
    /// "Trap / Spell Trap").
    pub fn armed_trap(&self) -> bool {
        matches!(self.kind, ExitType::Trap | ExitType::SpellTrap) && matches!(self.params[1], 0 | 3)
    }

    /// A Hidden exit a `search` finds (`EXF_NEEDSEARCH`): the dice roll is `max(3, perception -
    /// 15)` percent a try (`kb/navigation.md` "Hidden"), so a route prices it by the expected
    /// searches ([`crate::route::Costs::search_cost`]).
    pub fn needs_search(&self) -> bool {
        self.hidden() && self.params[0] & EXF_NEEDSEARCH != 0
    }

    /// A Hidden exit marked `EXF_PASSABLE`: never listed, but walked without a search
    /// (`kb/navigation.md` "Hidden"); most of the wilderness's unlisted ways are.
    pub fn passable(&self) -> bool {
        self.hidden() && self.params[0] & EXF_PASSABLE != 0 && self.params[0] & EXF_NEEDSEARCH == 0
    }

    /// A Hidden exit no search finds and its own room's phrases can't open: blocked, with no
    /// `EXF_NEEDSEARCH` (`kb/navigation.md` "Hidden"), so it opens only from elsewhere (the
    /// Crypt's levers). Walked only through a path window.
    pub fn sealed(&self) -> bool {
        self.hidden()
            && !self.passable()
            && self.params[0] & EXF_NEEDSEARCH == 0
            && self.unblock.is_empty()
    }

    /// Whether typing `command` takes this exit: its direction (any spelling) for an exit
    /// walked by direction, or one of its phrases (whole line, any case) for a Text exit, a
    /// room command or a crossing.
    pub fn taken_by(&self, command: &str) -> bool {
        match self.kind {
            ExitType::RemoteAction | ExitType::PathWindow => false,
            k if k.is_phrase() => {
                let c = command.trim();
                self.phrases.iter().any(|p| p.eq_ignore_ascii_case(c))
            }
            _ => mm::direction(command) == Some(self.dir as usize),
        }
    }
}

/// The first `dir` of the ways through that are not exits ([`ExitType::is_command`]).
pub const COMMAND_DIRS: u8 = 10;

/// The most exits between a door and the room of the lever that opens it, each way
/// ([`Edge::lever`]): Normal ones, and Hidden ones a search finds or anyone walks. The stock
/// data's farthest such lever is three steps away, through a hidden exit (the Grand Stair's
/// Guard Room, 7/152).
pub const LEVER_STEPS: usize = 3;

/// A Hidden exit's flags (`exitpar1`, `EXF_`): walked without being found.
const EXF_PASSABLE: i64 = 0x0001;
/// Found by searching.
const EXF_NEEDSEARCH: i64 = 0x0002;
/// Its first block, `EXF_BLOCKED1`; blocks 2 to 10 are the bits above it.
const EXF_BLOCKED1: i64 = 0x0010;

/// The phrases that open a blocked Hidden exit with parameters `params`, in the order to type
/// them, from `actions`, the (action, phrase) of its room's Remote Actions on it; empty when it
/// is searched for, or some block has no phrase (`kb/navigation.md` "Remote Action"). The
/// game blocks it again with `|exitpar2|` blocks, 1 to n; action 0 takes them all off,
/// action n block n, and with `exitpar2` 0 or more only once block n+1 is off, so they are
/// typed from n down.
fn unblocking(params: [i64; 4], actions: &[(i64, String)]) -> Vec<String> {
    if params[0] & EXF_NEEDSEARCH != 0 {
        return Vec::new();
    }
    let Some(n) = blocks(params) else {
        return Vec::new();
    };
    if let Some((_, all)) = actions.iter().find(|(a, _)| *a == 0) {
        return vec![all.clone()];
    }
    (1..=n)
        .rev()
        .map(|b| {
            actions
                .iter()
                .find(|(a, _)| *a == b)
                .map(|(_, p)| p.clone())
        })
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
}

/// How many blocks a Hidden exit with parameters `params` has: the highest `EXF_BLOCKED` bit
/// of `exitpar1`, or `exitpar2`'s count (negative for any order), whichever is more.
fn blocks(params: [i64; 4]) -> Option<i64> {
    let set = (1..=10)
        .filter(|b| params[0] & (EXF_BLOCKED1 << (b - 1)) != 0)
        .max();
    let again = Some(params[1].abs()).filter(|n| (1..=10).contains(n));
    set.max(again)
}

/// The clauses a room command line may have and still be a way through: what they do can be
/// told beforehand (`kb/navigation.md` "Text blocks"). `cast` of a spell that only teleports is
/// one too (C-086). A check of a quest's ability (`checkability`, `testability`,
/// `failability`) is the game's to judge: the brain cannot see those abilities, so the way is
/// taken, and a character the game turns away lands where the next line says and plans again
/// (the Ancient Darkwood Tree's portal, 9/1291: `go portal` takes the invited, quest ability
/// 133 at 5, up to 9/1424, and anyone else into the Caves of Chaos). Anything else (another
/// `cast`, a `random`, a skill test, an item taken or checked, an alignment check) leaves the
/// line out.
const PLAIN_CLAUSES: [&str; 10] = [
    "message",
    "text",
    "adddelay",
    "minlevel",
    "maxlevel",
    "nomonsters",
    "teleport",
    "checkability",
    "testability",
    "failability",
];

/// Where a spell puts its caster, when all it does is teleport (C-086): the Dragon's Teeth
/// holes' `go hole` casts *fall* (336: Teleport Map 2, Teleport Room 1306), and the room it
/// names is where the player lands. Abilities 140 (`ABL_TELEPORTROOM`) and 141
/// (`ABL_TELEPORTMAP`, the caster's own map when 0 or missing); 144 (`ABL_NONMAGICAL`), and 1
/// (the damage slot) at 0, change nothing. A spell with any other ability is not only a
/// teleport.
pub fn spell_teleport(own_map: i64, raw: &str) -> Option<Key> {
    let v: serde_json::Value = serde_json::from_str(raw).ok()?;
    let abils = v.get("abilities")?.as_array()?;
    let vals = v.get("abilvals")?.as_array()?;
    let (mut room, mut map) = (None, None);
    for (a, val) in abils.iter().zip(vals) {
        let (a, val) = (a.as_i64()?, val.as_i64().unwrap_or(0));
        match a {
            0 | 144 => {}
            1 if val == 0 => {}
            140 => room = Some(val),
            141 => map = Some(val),
            _ => return None,
        }
    }
    let map = map.filter(|&m| m != 0).unwrap_or(own_map);
    room.filter(|&r| r > 0).map(|r| (map, r))
}

/// The ways through a room's command text gives (C-052): for each line that is the first with
/// its pattern, a plain pattern (no wildcard) and only [`PLAIN_CLAUSES`] with one `teleport
/// <room> <map>`, the room it puts the character in (on `map`, its own map when 0 or left
/// out), gated by `minlevel` / `maxlevel`, and whether it needs the room clear of monsters
/// (`nomonsters`, C-119), with the seconds an `adddelay` makes the game wait before the rest
/// of the line (the vortices' five). Lines to the same room with the same gate are one
/// way with every pattern as a phrase, in text order. `spell_to`: where a spell puts its
/// caster when all it does is teleport ([`spell_teleport`]); a `cast` of one is the line's
/// teleport (C-086).
pub fn room_commands(map: i64, text: &str, spell_to: &dyn Fn(i64) -> Option<Key>) -> Vec<Way> {
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<Way> = Vec::new();
    for line in text.lines() {
        let mut clauses = line.split(':');
        let pattern = clauses.next().unwrap_or("").trim().to_lowercase();
        if pattern.is_empty() || seen.contains(&pattern) {
            continue;
        }
        seen.push(pattern.clone());
        if pattern.contains(['*', '?']) {
            continue;
        }
        let (mut to, mut min, mut max, mut plain) = (None, 0, 0, true);
        let mut delay: u32 = 0;
        // `nomonsters` before another clause: the line stops while a monster is in the room
        // (as the last clause it never looks, `kb/navigation.md` "Text blocks").
        let mut empty = false;
        let clauses: Vec<&str> = clauses.collect();
        let last = clauses.len().saturating_sub(1);
        for (i, c) in clauses.iter().enumerate() {
            let mut words = c.split_whitespace();
            let Some(kw) = words.next().map(str::to_lowercase) else {
                continue;
            };
            let num = |w: Option<&str>| w.and_then(|w| w.parse::<i64>().ok());
            match kw.as_str() {
                "teleport" if to.is_none() => match (num(words.next()), num(words.next())) {
                    (Some(room), m) => to = Some((m.filter(|&m| m != 0).unwrap_or(map), room)),
                    _ => plain = false,
                },
                "cast" if to.is_none() => match num(words.next()).and_then(spell_to) {
                    Some(k) => to = Some(k),
                    None => plain = false,
                },
                "minlevel" => min = num(words.next()).unwrap_or(0),
                "maxlevel" => max = num(words.next()).unwrap_or(0),
                "adddelay" => {
                    delay = num(words.next())
                        .and_then(|n| u32::try_from(n).ok())
                        .unwrap_or(0)
                }
                "nomonsters" => empty |= i < last,
                k if PLAIN_CLAUSES.contains(&k) && k != "teleport" => {}
                _ => plain = false,
            }
        }
        let (Some(to), true) = (to, plain) else {
            continue;
        };
        let gate = if min == 0 && max == 0 {
            Gate::None
        } else {
            Gate::Level { min, max }
        };
        match out.iter_mut().find(|(t, g, ..)| *t == to && *g == gate) {
            Some((_, _, phrases, e, _)) => {
                phrases.push(pattern);
                *e |= empty;
            }
            None => out.push((to, gate, vec![pattern], empty, delay)),
        }
    }
    out
}

/// A way through a room that is not an exit: where it goes, its gate, its phrases, whether it
/// needs the room clear of monsters, and the seconds its script waits before it acts
/// ([`room_commands`]).
type Way = (Key, Gate, Vec<String>, bool, u32);

/// A monster's answer that opens an exit, as a Remote Action from the monster's room: the room
/// and exit it acts on (`params[1]`: action tens, exit units) and the question to type.
struct AskLever {
    to: Key,
    params: [i64; 4],
    phrase: String,
    /// The script rolls for it (`testskill`, C-145): typed again when it fails.
    chance: bool,
}

/// A `remoteaction <room> <msg> <action> <exit>` clause: the room it acts on, its message, the
/// action and the exit.
type Opener = (i64, i64, i64, i64);

/// What an answer's script does for a route: its `remoteaction` clauses, whatever else the
/// line checks, and the room a line of only `message`, `text`, `adddelay` and one `teleport
/// <room> <map>` puts the asker in ([`room_commands`]' rule). The first line only.
fn ask_script(script: &str) -> (Vec<Opener>, Option<Key>) {
    let Some(line) = script.lines().find(|l| !l.trim().is_empty()) else {
        return (Vec::new(), None);
    };
    let mut openers = Vec::new();
    let (mut teleport, mut plain) = (None, true);
    for clause in line.split(':') {
        let mut words = clause.split_whitespace();
        let Some(kw) = words.next().map(str::to_lowercase) else {
            continue;
        };
        let mut num = || words.next().and_then(|w| w.parse::<i64>().ok());
        match kw.as_str() {
            "remoteaction" => {
                if let (Some(room), Some(msg), Some(action), Some(exit)) =
                    (num(), num(), num(), num())
                    && (0..10).contains(&exit)
                {
                    openers.push((room, msg, action, exit));
                }
                plain = false;
            }
            "teleport" if teleport.is_none() => {
                if let (Some(room), Some(map)) = (num(), num().filter(|&m| m != 0)) {
                    teleport = Some((map, room));
                } else {
                    plain = false;
                }
            }
            "message" | "text" | "adddelay" | "checkability" | "testability" | "failability" => {}
            _ => plain = false,
        }
    }
    (openers, teleport.filter(|_| plain))
}

/// The clauses a room command's lever may have beside its `remoteaction` ([`room_openers`]).
const OPENER_CLAUSES: [&str; 4] = ["message", "text", "testskill", "nomonsters"];

/// The levers a room's command text holds (C-145): for each line that is the first with its
/// pattern, a plain pattern (no wildcard), its `remoteaction <room> <msg> <action> <exit>`
/// clauses, with every pattern that runs the same opener, in text order, and whether a line of
/// it rolls (`testskill`). Only lines whose other
/// clauses are [`OPENER_CLAUSES`]: the game judges a `testskill` (the Crumbling Ruin's `clear
/// rubble` is a test of strength, typed again when it fails) and `nomonsters`; a line that
/// needs or takes an item or a quest ability (`put diamond in hole` spends the diamond), or acts
/// after a delay (a lever typed again then would swap a gate back), is left to the player.
fn room_openers(text: &str) -> Vec<(Opener, Vec<String>, bool)> {
    let mut seen: Vec<String> = Vec::new();
    let mut out: Vec<(Opener, Vec<String>, bool)> = Vec::new();
    for line in text.lines() {
        let mut clauses = line.split(':');
        let pattern = clauses.next().unwrap_or("").trim().to_lowercase();
        if pattern.is_empty() || seen.contains(&pattern) {
            continue;
        }
        seen.push(pattern.clone());
        if pattern.contains(['*', '?']) {
            continue;
        }
        let clauses: Vec<&str> = clauses.collect();
        let plain = clauses.iter().all(|c| {
            c.split_whitespace().next().is_none_or(|k| {
                k.eq_ignore_ascii_case("remoteaction")
                    || OPENER_CLAUSES.iter().any(|o| k.eq_ignore_ascii_case(o))
            })
        });
        if !plain {
            continue;
        }
        let chance = clauses.iter().any(|c| {
            c.split_whitespace()
                .next()
                .is_some_and(|k| k.eq_ignore_ascii_case("testskill"))
        });
        for clause in clauses {
            let mut words = clause.split_whitespace();
            if !words
                .next()
                .is_some_and(|k| k.eq_ignore_ascii_case("remoteaction"))
            {
                continue;
            }
            let mut num = || words.next().and_then(|w| w.parse::<i64>().ok());
            if let (Some(room), Some(msg), Some(action), Some(exit)) = (num(), num(), num(), num())
                && (0..10).contains(&exit)
            {
                let opener = (room, msg, action, exit);
                match out.iter_mut().find(|(o, ..)| *o == opener) {
                    Some((_, phrases, c)) => {
                        phrases.push(pattern.clone());
                        *c |= chance;
                    }
                    None => out.push((opener, vec![pattern.clone()], chance)),
                }
            }
        }
    }
    out
}

/// Among a Remote Action's texts, the first `usable` one moved to the front; the rest keep their
/// order ([`RoomGraph::load_with`]).
fn prefer(mut texts: Vec<String>, usable: &dyn Fn(&str) -> bool) -> Vec<String> {
    if let Some(i) = texts.iter().position(|t| usable(t)) {
        texts[..=i].rotate_right(1);
    }
    texts
}

/// The item type of a drink (`kb/game-data.md` "Item types"), used with `drink` as well as `use`.
const ITEM_DRINK: i64 = 5;

/// What an item's script does when it is a teleport from a room with a fixture: the first line's
/// `roomitem <item> <msg>` (the fixture that must be in the room, else the message) and its
/// `teleport <room> <map>`, with only `message`, `text` and `adddelay` beside them. None for any
/// other script (a chest's `random`, a deed's `giveitem`), or a teleport with no map or no
/// fixture. The potion of levitation's: `roomitem 993 1834:message 1835:teleport 1009 9:message
/// 1836`.
pub fn item_teleport(text: &str) -> Option<(i64, Key)> {
    let line = text.lines().find(|l| !l.trim().is_empty())?;
    let (mut fixture, mut to) = (None, None);
    for clause in line.split(':') {
        let mut words = clause.split_whitespace();
        let Some(kw) = words.next().map(str::to_lowercase) else {
            continue;
        };
        let mut num = || words.next().and_then(|w| w.parse::<i64>().ok());
        match kw.as_str() {
            "roomitem" if fixture.is_none() => fixture = Some(num()?),
            "teleport" if to.is_none() => {
                let room = num()?;
                let map = num().filter(|&m| m != 0)?;
                to = Some((map, room));
            }
            "message" | "text" | "adddelay" => {}
            _ => return None,
        }
    }
    Some((fixture?, to?))
}

/// A set of directions (bit `d` for direction `d`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct DirSet(pub u16);

impl DirSet {
    /// Directions by name or command (`north`, `n`, `up`, ...); `None` if one isn't a direction.
    pub fn from_names<'a>(names: impl IntoIterator<Item = &'a str>) -> Option<DirSet> {
        names
            .into_iter()
            .map(|n| mm::direction(n).map(|d| d as u8))
            .collect()
    }

    pub fn contains(self, dir: u8) -> bool {
        self.0 & (1 << dir) != 0
    }

    pub fn insert(&mut self, dir: u8) {
        self.0 |= 1 << dir;
    }

    pub fn len(self) -> u32 {
        self.0.count_ones()
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn iter(self) -> impl Iterator<Item = u8> {
        (0..10u8).filter(move |d| self.contains(*d))
    }
}

impl FromIterator<u8> for DirSet {
    fn from_iter<I: IntoIterator<Item = u8>>(iter: I) -> DirSet {
        let mut s = DirSet::default();
        iter.into_iter().for_each(|d| s.insert(d));
        s
    }
}

/// One room in the graph.
#[derive(Clone, Debug)]
pub struct Node {
    pub room: Room,
    /// Monsters come here on their own: the spawn pass generates some (`Monsters::generated`).
    pub spawns: bool,
    edges: Range<u32>,
}

impl Node {
    pub fn key(&self) -> Key {
        (self.room.map, self.room.room)
    }
}

/// Every room and exit, indexed. Nodes are in key order; each node's edges are in direction
/// order in one flat list.
pub struct RoomGraph {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    index: HashMap<Key, u32>,
    by_name: HashMap<String, Vec<u32>>,
    /// Exits whose destination isn't a room of the pack (left out).
    pub dangling: usize,
    /// Exits into a room the pack has no name for, from a room it has one for: the doors of
    /// players' houses (map 15), whose titles the game makes up as it runs. They stay (they show
    /// in `Obvious exits`) behind [`Gate::Unnamed`], which no route, rest or flee goes through.
    pub into_unnamed: usize,
}

impl RoomGraph {
    /// Read every room and exit of the pack once.
    pub fn load(pack: &WorldPack) -> Result<RoomGraph, Error> {
        RoomGraph::load_with(pack, &|_| true)
    }

    /// [`RoomGraph::load`], preferring among a Remote Action's three texts the first that
    /// `usable` accepts (else the first there is) for its phrase: the game reads a line as one
    /// of its commands before it hears the room's exits, so a text that starts with a command
    /// word (`use fork east`) does something else; the brain passes what it knows of the
    /// commands, and `aim fork east` is typed instead.
    pub fn load_with(pack: &WorldPack, usable: &dyn Fn(&str) -> bool) -> Result<RoomGraph, Error> {
        let monsters = Monsters::load(pack)?;
        let rooms = pack.all_rooms()?;
        let exits = pack.all_exits()?;
        let index: HashMap<Key, u32> = rooms
            .iter()
            .enumerate()
            .map(|(i, r)| ((r.map, r.room), i as u32))
            .collect();
        let mut phrases: HashMap<i64, Vec<String>> = HashMap::new();
        let mut blank_names: HashMap<i64, bool> = HashMap::new();
        let spells: HashMap<i64, String> = pack
            .spells()?
            .into_iter()
            .map(|s| (s.number, s.raw))
            .collect();
        let commands: HashMap<Key, String> = pack
            .room_commands()?
            .into_iter()
            .map(|(m, r, t)| ((m, r), t))
            .collect();
        // The ways an item's script gives: used where its fixture is, it teleports (the potion
        // of levitation at Mossy Cave, Waterfall goes up to the Catacombs' Dirt Path, which no
        // exit of the pack reaches). A way from each room holding the fixture, with the item.
        let mut item_ways: HashMap<Key, Vec<Way>> = HashMap::new();
        for (item, text) in pack.item_scripts()? {
            let Some((fixture, to)) = item_teleport(&text) else {
                continue;
            };
            let mut phrases = vec![format!("use {}", item.name)];
            if item.item_type == ITEM_DRINK {
                phrases.push(format!("drink {}", item.name));
            }
            for room in pack.rooms_holding(fixture)? {
                item_ways.entry(room).or_default().push((
                    to,
                    Gate::Item { item: item.number },
                    phrases.clone(),
                    false,
                    0,
                ));
            }
        }
        // What the monsters answer when asked: a script that opens an exit (`remoteaction`) is
        // a lever pulled by the question, in every room the monster spawns in (the shadow
        // guards of 9/1423 open the door west to Morukai at `ask shadow guard morukai`; the
        // Great Pyramid's sphinxes open the way up); one that only teleports is a way through
        // from there (`ask Balthazar journey`). Conditions on an opener (a quest's ability) are
        // the game's to judge: a lever is only pulled when the door refuses, and nothing is
        // lost when the monster says no; a conditional teleport is left out, as a room
        // command's is.
        let mut ask_levers: HashMap<Key, Vec<AskLever>> = HashMap::new();
        let mut ask_ways: HashMap<Key, Vec<Way>> = HashMap::new();
        {
            let asks = pack.monster_asks()?;
            let asked: std::collections::HashSet<i64> = asks.iter().map(|a| a.monster).collect();
            let mut homes: HashMap<i64, Vec<Key>> = HashMap::new();
            for room in &rooms {
                for m in monsters.spawn_pool(room) {
                    if asked.contains(&m.number) {
                        homes
                            .entry(m.number)
                            .or_default()
                            .push((room.map, room.room));
                    }
                }
            }
            for ask in &asks {
                let Some(rooms_of) = homes.get(&ask.monster) else {
                    continue;
                };
                let phrase = format!("ask {} {}", ask.name, ask.keyword);
                let (openers, teleport) = ask_script(&ask.script);
                for &home in rooms_of {
                    for &(room, msg, action, exit) in &openers {
                        ask_levers.entry(home).or_default().push(AskLever {
                            to: (home.0, room),
                            params: [msg, action * 10 + exit, 0, 0],
                            phrase: phrase.clone(),
                            chance: false,
                        });
                    }
                    if let Some(to) = teleport {
                        ask_ways.entry(home).or_default().push((
                            to,
                            Gate::None,
                            vec![phrase.clone()],
                            false,
                            0,
                        ));
                    }
                }
            }
        }
        // A room command that opens an exit (C-145): a lever in that room, as a monster's answer
        // is (the Crumbling Ruin's entrance, 9/1012, opens north at `clear rubble`).
        for (&home, text) in &commands {
            for ((room, msg, action, exit), phrases, chance) in room_openers(text) {
                let phrases = prefer(phrases, usable);
                ask_levers.entry(home).or_default().push(AskLever {
                    to: (home.0, room),
                    params: [msg, action * 10 + exit, 0, 0],
                    phrase: phrases[0].clone(),
                    chance,
                });
            }
        }
        let mut edges = Vec::with_capacity(exits.len());
        let mut nodes = Vec::with_capacity(rooms.len());
        let mut dangling = 0;
        let unnamed: std::collections::HashSet<Key> = rooms
            .iter()
            .filter(|r| r.name.trim().is_empty())
            .map(|r| (r.map, r.room))
            .collect();
        let mut into_unnamed = 0;
        let mut ex = exits.into_iter().peekable();
        for room in rooms {
            let key = (room.map, room.room);
            let start = edges.len() as u32;
            while let Some((from, e)) = ex.next_if(|(from, _)| *from <= key) {
                let kind = ExitType::from_name(&e.exit_type)
                    .ok_or_else(|| Error::Format(format!("exit type {:?} unknown", e.exit_type)))?;
                let to = (e.to_map, e.to_room);
                let (true, Some(&to_ix)) = (from == key, index.get(&to)) else {
                    dangling += 1;
                    continue;
                };
                let house = unnamed.contains(&to) && !unnamed.contains(&key);
                into_unnamed += usize::from(house);
                let p = e.params;
                let texts = if matches!(kind, ExitType::Text | ExitType::RemoteAction) {
                    match phrases.entry(p[0]) {
                        Entry::Occupied(o) => o.get().clone(),
                        Entry::Vacant(v) => {
                            let texts = pack.message(p[0])?.unwrap_or_default();
                            v.insert(
                                texts
                                    .into_iter()
                                    .map(|t| t.trim().to_owned())
                                    .filter(|t| !t.is_empty())
                                    .collect(),
                            )
                            .clone()
                        }
                    }
                } else {
                    Vec::new()
                };
                let texts = if kind == ExitType::RemoteAction {
                    prefer(texts, usable)
                } else {
                    texts
                };
                let command = match kind {
                    ExitType::Text => texts.first().cloned().unwrap_or_default(),
                    _ => mm::DIRS[e.dir as usize].to_owned(),
                };
                let gate = match kind {
                    ExitType::Level => Gate::Level {
                        min: p[0],
                        max: p[1],
                    },
                    ExitType::Class => Gate::Class {
                        only: p[0],
                        barred: p[1],
                    },
                    ExitType::Race => Gate::Race {
                        only: p[0],
                        barred: p[1],
                    },
                    ExitType::Alignment => Gate::Alignment {
                        min: i64::from(p[0] as u32 as i32),
                        max: p[1],
                    },
                    ExitType::Item => Gate::Item { item: p[0] },
                    ExitType::Toll => Gate::Toll { crowns: p[0] },
                    ExitType::Spell => Gate::Spell,
                    ExitType::Cast => Gate::Cast { spell: p[0] },
                    ExitType::Key => Gate::Key { item: p[0] },
                    // A keyed door (C-130): `exitpar4` names the key that turns a Door or
                    // Gate (`use <key> <dir>`, `kb/navigation.md` "Door / Gate"); 0 is none.
                    ExitType::Door | ExitType::Gate if p[3] != 0 => Gate::Key { item: p[3] },
                    ExitType::Ability => Gate::Ability {
                        ability: p[0],
                        min: p[1],
                        max: p[2],
                    },
                    _ => Gate::None,
                };
                let gate = if house { Gate::Unnamed } else { gate };
                // Listed by its own name once open (`kb/navigation.md` "Hidden"); a plain
                // passable one is never listed, and 0 is the default name.
                let lists_blank = kind == ExitType::Hidden
                    && !(p[0] & EXF_PASSABLE != 0 && p[0] & EXF_NEEDSEARCH == 0)
                    && p[3] != 0
                    && match blank_names.entry(p[3]) {
                        Entry::Occupied(o) => *o.get(),
                        Entry::Vacant(v) => *v.insert(
                            pack.message(p[3])?
                                .is_none_or(|m| m.iter().all(|t| t.trim().is_empty())),
                        ),
                    };
                let door = match kind {
                    ExitType::Door | ExitType::Gate => Some(LockState::from_param(p[0])),
                    ExitType::Key => Some(LockState::from_param(p[1])),
                    _ => None,
                };
                edges.push(Edge {
                    from,
                    to,
                    dir: e.dir,
                    kind,
                    command,
                    phrases: texts,
                    unblock: Vec::new(),
                    needs: Vec::new(),
                    delay_secs: 0,
                    lists_blank,
                    gate,
                    door,
                    params: p,
                    window: Vec::new(),
                    lever: Vec::new(),
                    levers: Vec::new(),
                    levers_any_order: false,
                    needs_empty: false,
                    unblock_retry: false,
                    to_ix,
                });
            }
            // The ways through the room's command text, after its exits, then the items' scripts.
            let mut ways: Vec<(Way, ExitType)> = commands
                .get(&key)
                .map_or_else(Vec::new, |t| {
                    room_commands(key.0, t, &|n| {
                        spells.get(&n).and_then(|raw| spell_teleport(key.0, raw))
                    })
                })
                .into_iter()
                .map(|w| (w, ExitType::RoomCommand))
                .collect();
            if let Some(more) = item_ways.get(&key) {
                ways.extend(more.iter().map(|w| (w.clone(), ExitType::ItemCommand)));
            }
            if let Some(more) = ask_ways.get(&key) {
                ways.extend(more.iter().map(|w| (w.clone(), ExitType::AskCommand)));
            }
            let mut next_dir = COMMAND_DIRS + ways.len() as u8;
            // A monster's answer that opens an exit: a Remote Action from here on that exit,
            // the question for its phrase, which the levers and blocked exits below pick up.
            for l in ask_levers.get(&key).map(Vec::as_slice).unwrap_or_default() {
                let Some(&to_ix) = index.get(&l.to) else {
                    dangling += 1;
                    continue;
                };
                edges.push(Edge {
                    from: key,
                    to: l.to,
                    dir: next_dir,
                    kind: ExitType::RemoteAction,
                    command: l.phrase.clone(),
                    phrases: vec![l.phrase.clone()],
                    unblock: Vec::new(),
                    needs: Vec::new(),
                    delay_secs: 0,
                    lists_blank: false,
                    gate: Gate::None,
                    door: None,
                    params: l.params,
                    window: Vec::new(),
                    lever: Vec::new(),
                    levers: Vec::new(),
                    levers_any_order: false,
                    needs_empty: false,
                    unblock_retry: l.chance,
                    to_ix,
                });
                next_dir += 1;
            }
            for (dir, ((to, gate, phrases, empty, delay), kind)) in (COMMAND_DIRS..).zip(ways) {
                let Some(&to_ix) = index.get(&to) else {
                    dangling += 1;
                    continue;
                };
                edges.push(Edge {
                    from: key,
                    to,
                    dir,
                    kind,
                    command: phrases[0].clone(),
                    phrases,
                    unblock: Vec::new(),
                    needs: Vec::new(),
                    delay_secs: delay,
                    lists_blank: false,
                    gate,
                    door: None,
                    params: [0; 4],
                    window: Vec::new(),
                    lever: Vec::new(),
                    levers: Vec::new(),
                    levers_any_order: false,
                    needs_empty: empty,
                    unblock_retry: false,
                    to_ix,
                });
            }
            let spawns = !monsters.generated(&room).is_empty();
            nodes.push(Node {
                room,
                spawns,
                edges: start..edges.len() as u32,
            });
        }
        dangling += ex.count();
        // The blocked Hidden exits: the phrases of their room's own Remote Actions, and the
        // items those ask for (`exitpar4`: the Catacombs' titanium fork).
        for node in &nodes {
            let here = &edges[node.edges.start as usize..node.edges.end as usize];
            let mut found: Vec<(usize, Vec<String>, Vec<i64>, bool)> = Vec::new();
            for (i, e) in here.iter().enumerate() {
                if e.kind != ExitType::Hidden {
                    continue;
                }
                let mut phrases: Vec<(i64, String)> = Vec::new();
                let mut needs: Vec<i64> = Vec::new();
                let mut retry = false;
                for r in here.iter().filter(|r| {
                    r.kind == ExitType::RemoteAction
                        && r.to == r.from
                        && r.params[1] >= 0
                        && r.params[1] % 10 == i64::from(e.dir)
                }) {
                    if let Some(p) = r.phrases.first() {
                        retry |= r.unblock_retry;
                        phrases.push((r.params[1] / 10, p.clone()));
                        if r.params[3] != 0 && !needs.contains(&r.params[3]) {
                            needs.push(r.params[3]);
                        }
                    }
                }
                let unblock = unblocking(e.params, &phrases);
                if !unblock.is_empty() {
                    found.push((node.edges.start as usize + i, unblock, needs, retry));
                }
            }
            for (i, unblock, needs, retry) in found {
                edges[i].unblock = unblock;
                edges[i].needs = needs;
                edges[i].unblock_retry = retry;
            }
        }
        let mut by_name: HashMap<String, Vec<u32>> = HashMap::new();
        for (i, n) in nodes.iter().enumerate() {
            by_name
                .entry(n.room.name.clone())
                .or_default()
                .push(i as u32);
        }
        let mut graph = RoomGraph {
            nodes,
            edges,
            index,
            by_name,
            dangling,
            into_unnamed,
        };
        graph.find_levers();
        graph.find_far_levers();
        Ok(graph)
    }

    /// Give each Door and Gate a lever opens its [`Edge::lever`] (C-077): a Remote Action on
    /// it (`exitpar2` units its direction) that needs no item, in its own room or one at most
    /// [`LEVER_STEPS`] exits away and back ([`RoomGraph::lever_way`]). The shortest wins.
    fn find_levers(&mut self) {
        let mut found: HashMap<(Key, u8), Vec<Edge>> = HashMap::new();
        for r in self
            .edges
            .iter()
            .filter(|r| r.kind == ExitType::RemoteAction && r.params[1] >= 0 && r.params[3] == 0)
        {
            let Some(phrase) = r.phrases.first() else {
                continue;
            };
            let dir = (r.params[1] % 10) as u8;
            let Some(door) = self
                .edge(r.to, dir)
                .filter(|d| matches!(d.kind, ExitType::Door | ExitType::Gate))
            else {
                continue;
            };
            let (Some(there), Some(back)) = (
                self.lever_way(door.from, r.from),
                self.lever_way(r.from, door.from),
            ) else {
                continue;
            };
            let Some(&lever_ix) = self.index.get(&r.from) else {
                continue;
            };
            let pull = Edge {
                from: r.from,
                to: r.from,
                dir: COMMAND_DIRS,
                kind: ExitType::RemoteAction,
                command: phrase.clone(),
                phrases: vec![phrase.clone()],
                unblock: Vec::new(),
                needs: Vec::new(),
                delay_secs: 0,
                lists_blank: false,
                gate: Gate::None,
                door: None,
                params: r.params,
                window: Vec::new(),
                lever: Vec::new(),
                levers: Vec::new(),
                levers_any_order: false,
                needs_empty: false,
                unblock_retry: false,
                to_ix: lever_ix,
            };
            let lever: Vec<Edge> = there
                .into_iter()
                .chain(std::iter::once(pull))
                .chain(back)
                .collect();
            let at = (door.from, door.dir);
            if found.get(&at).is_none_or(|l| lever.len() < l.len()) {
                found.insert(at, lever);
            }
        }
        for ((from, dir), lever) in found {
            let i = self.index[&from];
            let range = self.nodes[i as usize].edges.clone();
            if let Some(e) = self.edges[range.start as usize..range.end as usize]
                .iter_mut()
                .find(|e| e.dir == dir)
            {
                e.lever = lever;
            }
        }
    }

    /// Give each sealed Hidden exit the levers of other rooms that open it its [`Edge::levers`]
    /// (C-118): Remote Actions on it (`exitpar2` units its direction, tens the block they take
    /// off, 0 every block) that need no item, one for each of its blocks (`exitpar1`'s
    /// `EXF_BLOCKED` bits, or `exitpar2`'s count). In order from the highest block down, or any
    /// order when `exitpar2` is negative (`kb/navigation.md` "Remote Action"). A block no lever
    /// takes off leaves the exit without levers.
    fn find_far_levers(&mut self) {
        // The Remote Actions of other rooms by the exit they act on: (room, direction).
        let mut by_exit: HashMap<(Key, u8), Vec<(i64, Lever)>> = HashMap::new();
        for r in self.edges.iter().filter(|r| {
            r.kind == ExitType::RemoteAction
                && r.to != r.from
                && r.params[1] >= 0
                && r.params[3] == 0
        }) {
            if let Some(phrase) = r.phrases.first() {
                by_exit
                    .entry((r.to, (r.params[1] % 10) as u8))
                    .or_default()
                    .push((
                        r.params[1] / 10,
                        Lever {
                            room: r.from,
                            phrase: phrase.clone(),
                        },
                    ));
            }
        }
        let mut found: Vec<(usize, Vec<Lever>, bool)> = Vec::new();
        for (i, e) in self.edges.iter().enumerate() {
            if !e.sealed() {
                continue;
            }
            let Some(pulls) = by_exit.get(&(e.from, e.dir)) else {
                continue;
            };
            let Some(blocks) = blocks(e.params) else {
                continue;
            };
            let levers: Option<Vec<Lever>> = match pulls.iter().find(|(a, _)| *a == 0) {
                Some((_, all)) => Some(vec![all.clone()]),
                None => (1..=blocks)
                    .rev()
                    .map(|b| pulls.iter().find(|(a, _)| *a == b).map(|(_, l)| l.clone()))
                    .collect(),
            };
            if let Some(levers) = levers {
                found.push((i, levers, e.params[1] < 0));
            }
        }
        for (i, levers, any) in found {
            self.edges[i].levers = levers;
            self.edges[i].levers_any_order = any;
        }
    }

    /// The fewest exits from `from` to `to` by which anyone reaches a lever, at most
    /// [`LEVER_STEPS`] (empty when they are the same room): Normal exits, and ungated Hidden
    /// exits a search finds or that are passable (C-120). A door, a key or a sealed exit on
    /// the way is not a way to a lever.
    fn lever_way(&self, from: Key, to: Key) -> Option<Vec<Edge>> {
        let mut paths: Vec<(Key, Vec<Edge>)> = vec![(from, Vec::new())];
        let mut seen = vec![from];
        for _ in 0..=LEVER_STEPS {
            if let Some((_, p)) = paths.iter().find(|(k, _)| *k == to) {
                return Some(p.clone());
            }
            let mut next = Vec::new();
            for (k, p) in &paths {
                for e in self.edges(*k) {
                    let open = e.kind == ExitType::Normal || e.passable() || e.needs_search();
                    if open && e.gate == Gate::None && !seen.contains(&e.to) {
                        seen.push(e.to);
                        let mut q = p.clone();
                        q.push(e.clone());
                        next.push((e.to, q));
                    }
                }
            }
            paths = next;
        }
        None
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn node(&self, key: Key) -> Option<&Node> {
        self.index.get(&key).map(|&i| &self.nodes[i as usize])
    }

    pub fn room(&self, key: Key) -> Option<&Room> {
        self.node(key).map(|n| &n.room)
    }

    pub fn contains(&self, key: Key) -> bool {
        self.index.contains_key(&key)
    }

    /// Every room, in key order.
    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.nodes.iter()
    }

    /// A room's exits in direction order (none for a key that isn't a room).
    pub fn edges(&self, key: Key) -> &[Edge] {
        self.index.get(&key).map_or(&[], |&i| self.edges_at(i))
    }

    /// Every exit.
    pub fn all_edges(&self) -> &[Edge] {
        &self.edges
    }

    /// A room's exit in one direction.
    pub fn edge(&self, key: Key, dir: u8) -> Option<&Edge> {
        self.edges(key).iter().find(|e| e.dir == dir)
    }

    /// Give the Text exits whose message has no text the phrases MegaMud's paths type for
    /// them, so they can be taken; returns how many it gave one.
    pub fn learn_phrases(&mut self, k: &crate::knowledge::PathKnowledge) -> usize {
        let mut learned = 0;
        for ((from, dir), phrases) in k.text_exits() {
            let Some(&i) = self.index.get(&from) else {
                continue;
            };
            let range = self.nodes[i as usize].edges.clone();
            let edges = &mut self.edges[range.start as usize..range.end as usize];
            if let Some(e) = edges.iter_mut().find(|e| e.dir == dir)
                && e.kind == ExitType::Text
                && e.command.is_empty()
            {
                e.command = phrases[0].clone();
                e.phrases = phrases.to_vec();
                learned += 1;
            }
        }
        learned
    }

    /// Give each room command the first of its phrases `reads_as_command` turns down: the game
    /// tries a room's command text only after its command parser found no command in the line
    /// (`use chime` is the USE command; `ring chime` reaches the script). With none, the room
    /// command can't be taken. Returns how many have a phrase.
    pub fn choose_phrases(&mut self, reads_as_command: impl Fn(&str) -> bool) -> usize {
        self.choose_phrases_or(reads_as_command, |_| false)
    }

    /// [`RoomGraph::choose_phrases`], and for a room command none of whose phrases escapes the
    /// command parser, the first `falls_through` accepts: a command that hands a name it finds
    /// nothing by to the room's command text. LOOK does (`cmd_look`, `LJNCMDA.C:1225-1250`), and
    /// READ of no item it carries looks instead (`LJNCMDB.C:325-355`), so the Tower bedroom's
    /// `read book` (10/235) runs its script and takes the character down to the Glacial Cavern,
    /// the only way there; every one of its phrases opens with READ or LOOK.
    pub fn choose_phrases_or(
        &mut self,
        reads_as_command: impl Fn(&str) -> bool,
        falls_through: impl Fn(&str) -> bool,
    ) -> usize {
        let mut usable = 0;
        for e in self
            .edges
            .iter_mut()
            .filter(|e| e.kind == ExitType::RoomCommand)
        {
            e.command = e
                .phrases
                .iter()
                .find(|p| !reads_as_command(p))
                .or_else(|| e.phrases.iter().find(|p| falls_through(p)))
                .cloned()
                .unwrap_or_default();
            usable += usize::from(!e.command.is_empty());
        }
        usable
    }

    /// Add MegaMud's crossings (`PathKnowledge::crossings`) as ways through where the room has
    /// none to that room taking the phrase: each a [`ExitType::PathCommand`] numbered after the
    /// room's other ways. Returns how many it added.
    ///
    /// A crossing a look-alike of its room already has (the same MegaMud room id, and a way
    /// through to the same room taking the phrase) is left out: the path was typed there, and
    /// its walk placed the step in the wrong one of rooms MegaMud can't tell apart (C-086:
    /// `Dthhstt1.mp`'s `@party go hole`, placed in 2/193 among 22 such rooms, is 2/487's).
    pub fn learn_crossings(&mut self, k: &crate::knowledge::PathKnowledge) -> usize {
        let mut by_mm: HashMap<u32, Vec<u32>> = HashMap::new();
        for (i, n) in self.nodes.iter().enumerate() {
            by_mm.entry(n.room.mm_id).or_default().push(i as u32);
        }
        let mut added: HashMap<u32, Vec<Edge>> = HashMap::new();
        for (from, to, phrase) in k.crossings() {
            let (Some(&i), Some(&to_ix)) = (self.index.get(&from), self.index.get(&to)) else {
                continue;
            };
            let have =
                |e: &Edge| e.to == to && (e.taken_by(&phrase) || e.kind == ExitType::RoomCommand);
            let elsewhere = by_mm
                .get(&self.nodes[i as usize].room.mm_id)
                .into_iter()
                .flatten()
                .filter(|&&j| j != i)
                .any(|&j| {
                    self.edges_at(j)
                        .iter()
                        .any(|e| e.to == to && e.taken_by(&phrase))
                });
            let mine = added.entry(i).or_default();
            if elsewhere || self.edges_at(i).iter().any(have) || mine.iter().any(have) {
                continue;
            }
            let dir = self
                .edges_at(i)
                .iter()
                .chain(mine.iter())
                .map(|e| e.dir + 1)
                .max()
                .unwrap_or(0)
                .max(COMMAND_DIRS);
            mine.push(Edge {
                from,
                to,
                dir,
                kind: ExitType::PathCommand,
                command: phrase.clone(),
                phrases: vec![phrase],
                unblock: Vec::new(),
                needs: Vec::new(),
                delay_secs: 0,
                lists_blank: false,
                gate: Gate::None,
                door: None,
                params: [0; 4],
                window: Vec::new(),
                lever: Vec::new(),
                levers: Vec::new(),
                levers_any_order: false,
                needs_empty: false,
                unblock_retry: false,
                to_ix,
            });
        }
        self.add_edges(added)
    }

    /// Add MegaMud's path windows (`PathKnowledge::windows`) as ways through: each a
    /// [`ExitType::PathWindow`] from the room its first step is typed in to the room past the
    /// sealed exit it opens, numbered after the room's other ways. Returns how many it added.
    pub fn learn_windows(&mut self, k: &crate::knowledge::PathKnowledge) -> usize {
        let mut added: HashMap<u32, Vec<Edge>> = HashMap::new();
        for w in k.windows() {
            let (Some(first), Some(last)) = (w.steps.first(), w.steps.last()) else {
                continue;
            };
            let (from, to) = (first.from, last.to);
            let (Some(&i), Some(&to_ix)) = (self.index.get(&from), self.index.get(&to)) else {
                continue;
            };
            let mine = added.entry(i).or_default();
            let dir = self
                .edges_at(i)
                .iter()
                .chain(mine.iter())
                .map(|e| e.dir + 1)
                .max()
                .unwrap_or(0)
                .max(COMMAND_DIRS);
            mine.push(Edge {
                from,
                to,
                dir,
                kind: ExitType::PathWindow,
                command: w.file.clone(),
                phrases: Vec::new(),
                unblock: Vec::new(),
                needs: Vec::new(),
                delay_secs: 0,
                lists_blank: false,
                gate: Gate::None,
                door: None,
                params: [0; 4],
                window: w.steps.clone(),
                lever: Vec::new(),
                levers: Vec::new(),
                levers_any_order: false,
                needs_empty: false,
                unblock_retry: false,
                to_ix,
            });
        }
        self.add_edges(added)
    }

    /// Put `added`'s edges after each room's own (by node index); returns how many.
    fn add_edges(&mut self, mut added: HashMap<u32, Vec<Edge>>) -> usize {
        let count = added.values().map(Vec::len).sum();
        if count == 0 {
            return 0;
        }
        let old = std::mem::take(&mut self.edges);
        for (i, node) in self.nodes.iter_mut().enumerate() {
            let start = self.edges.len() as u32;
            self.edges
                .extend_from_slice(&old[node.edges.start as usize..node.edges.end as usize]);
            if let Some(more) = added.remove(&(i as u32)) {
                self.edges.extend(more);
            }
            node.edges = start..self.edges.len() as u32;
        }
        count
    }

    /// The rooms with exactly this name, in key order.
    pub fn rooms_named(&self, name: &str) -> Vec<Key> {
        self.by_name.get(name).map_or_else(Vec::new, |v| {
            v.iter().map(|&i| self.nodes[i as usize].key()).collect()
        })
    }

    /// The exits a room shows in `Obvious exits`: (always shown, shown or not).
    pub fn listed_exits(&self, key: Key) -> (DirSet, DirSet) {
        let (mut always, mut maybe) = (DirSet::default(), DirSet::default());
        for e in self.edges(key) {
            match e.kind.listing() {
                Listing::Always => always.insert(e.dir),
                Listing::Maybe => maybe.insert(e.dir),
                Listing::Never => {}
            }
        }
        (always, maybe)
    }

    /// Whether `observed` can be this room's `Obvious exits`.
    pub fn exits_fit(&self, key: Key, observed: DirSet) -> bool {
        let (always, maybe) = self.listed_exits(key);
        observed.0 & always.0 == always.0 && observed.0 & !(always.0 | maybe.0) == 0
    }

    pub(crate) fn ix(&self, key: Key) -> Option<u32> {
        self.index.get(&key).copied()
    }

    pub(crate) fn key_at(&self, ix: u32) -> Key {
        self.nodes[ix as usize].key()
    }

    pub(crate) fn node_at(&self, ix: u32) -> &Node {
        &self.nodes[ix as usize]
    }

    pub(crate) fn edges_at(&self, ix: u32) -> &[Edge] {
        let r = &self.nodes[ix as usize].edges;
        &self.edges[r.start as usize..r.end as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_types_round_trip_by_name() {
        for (i, name) in mm::EXIT_TYPES.iter().enumerate() {
            let t = ExitType::from_name(name).unwrap();
            assert_eq!(t as usize, i);
            assert_eq!(t.name(), *name);
        }
        assert_eq!(ExitType::from_name("Portal"), None);
        assert_eq!(ExitType::RoomCommand.name(), "Room Command");
        assert_eq!(ExitType::PathCommand.listing(), Listing::Never);
    }

    #[test]
    fn a_room_command_that_only_teleports_is_a_way_through() {
        // Slum Street, 1:1182 (text 4087): both lines to the Entrance, one way.
        let chime = "use chime:message 3177:teleport 65 1:message 837\n\
                     ring chime:message 3177:teleport 65 1:message 837\n\n";
        assert_eq!(
            room_commands(1, chime, &|_| None),
            [(
                (1, 65),
                Gate::None,
                vec!["use chime".into(), "ring chime".into()],
                false,
                0
            )]
        );
        // The vortex at 3:25: gated by level; the map left out is the room's own; the game
        // waits five seconds before it fires (`adddelay 5`).
        let vortex = "go vortex:adddelay 5:minlevel 20 1220:message 1205:teleport 681 3:message 1221\n\
                      enter vortex:adddelay 5:minlevel 20 1220:message 1205:teleport 681\n";
        assert_eq!(
            room_commands(3, vortex, &|_| None),
            [(
                (3, 681),
                Gate::Level { min: 20, max: 0 },
                vec!["go vortex".into(), "enter vortex".into()],
                false,
                5
            )]
        );
    }

    #[test]
    fn a_room_command_that_does_more_is_left_out() {
        // A cast, a random, a wildcard, and a second line for a pattern already seen.
        let text = "dive pool:message 1943:teleport 121 12:cast 512\n\
                    orc invasion:random 4659:teleport 164 1\n\
                    jump *:teleport 5 1\n\
                    push panel:failability 3:message 1\n\
                    push panel:teleport 9 1\n";
        assert!(room_commands(1, text, &|_| None).is_empty());
        // A cast of a spell that is not only a teleport.
        assert!(room_commands(1, "go hole:cast 335", &|_| None).is_empty());
    }

    #[test]
    fn a_room_command_that_casts_a_teleport_is_a_way_through() {
        // C-086: Dragon's Teeth Hills 2/487 (text 308): `go hole` casts *fall* (336), which
        // drops the caster into Stone Tunnel, Hole Up (2/1306).
        let hole = "go hole:message 774:cast 336:message 766:text 306\n\
                    enter hole:message 774:cast 336:message 766:text 306\n\
                    crawl hole:message 774:cast 336:message 766:text 306\n";
        let fall =
            r#"{"abilities":[1,141,140,144,0,0,0,0,0,0],"abilvals":[0,2,1306,0,0,0,0,0,0,0]}"#;
        assert_eq!(spell_teleport(2, fall), Some((2, 1306)));
        let spell_to = |n: i64| (n == 336).then_some((2, 1306));
        assert_eq!(
            room_commands(2, hole, &spell_to),
            [(
                (2, 1306),
                Gate::None,
                vec!["go hole".into(), "enter hole".into(), "crawl hole".into()],
                false,
                0
            )]
        );
        // A spell that also hurts is not only a teleport.
        let hurts = r#"{"abilities":[1,140],"abilvals":[-10,1306]}"#;
        assert_eq!(spell_teleport(2, hurts), None);
    }

    #[test]
    fn dir_sets_from_names() {
        let s = DirSet::from_names(["north", "up", "se"]).unwrap();
        assert_eq!(s.iter().collect::<Vec<_>>(), [0, 6, 8]);
        assert_eq!(s.len(), 3);
        assert_eq!(DirSet::from_names(["north", "hole"]), None);
        assert!(DirSet::from_names([]).unwrap().is_empty());
    }
}

#[cfg(test)]
mod item_script_tests {
    use super::item_teleport;

    #[test]
    fn an_item_script_is_read_for_its_fixture_and_teleport() {
        // The potion of levitation's text block.
        assert_eq!(
            item_teleport("roomitem 993 1834:message 1835:teleport 1009 9:message 1836\n"),
            Some((993, (9, 1009)))
        );
        // A chest's script opens at random; a deed's gives items; a teleport with no map or
        // no fixture is left out.
        assert_eq!(item_teleport("message 1421:message 1422:random 871"), None);
        assert_eq!(item_teleport("message 2629:giveitem 844"), None);
        assert_eq!(item_teleport("roomitem 993 1834:teleport 1009"), None);
        assert_eq!(item_teleport("message 1835:teleport 1009 9"), None);
        assert_eq!(item_teleport(""), None);
    }
}

#[cfg(test)]
mod ask_script_tests {
    use super::ask_script;

    #[test]
    fn an_answers_script_is_read_for_its_openers_and_its_teleport() {
        // The shadow guard's: a quest flag checked, then the door of 1423 opened.
        assert_eq!(
            ask_script("checkability 133 4:remoteaction 1423 66 0 3:message 1841"),
            (vec![(1423, 66, 0, 3)], None)
        );
        // Balthazar's: a plain teleport. The Grey Lord's code word: a teleport behind
        // conditions, so no way; his `teleport` line is plain.
        assert_eq!(
            ask_script("teleport 2406 1:text 2897"),
            (Vec::new(), Some((1, 2406)))
        );
        assert_eq!(
            ask_script("evilaligned -50 839:goodaligned 29 839:checkability 127 2:teleport 224 1"),
            (Vec::new(), None)
        );
        assert_eq!(
            ask_script("teleport 224 1:message 837"),
            (Vec::new(), Some((1, 224)))
        );
        // A sphinx: a spell cast, then the opener; the cast makes the line no teleport way.
        assert_eq!(
            ask_script("cast 687:remoteaction 1920 0 0 8"),
            (vec![(1920, 0, 0, 8)], None)
        );
        assert_eq!(ask_script(""), (Vec::new(), None));
    }
}
