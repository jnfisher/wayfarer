//! The map on the wire (C-163, docs/brain.md "The map on the wire"): a sheet's rooms and exits
//! sent once (`map_sheet`), what the map marks for a character with its state (`map`), and the
//! cards of a room (`map_room`) and of an exit (`map_exit`).
//!
//! A sheet depends on the world pack alone, so the page keeps it; the marks are small and
//! change as the character moves. What an exit's card says the bot does there comes from
//! [`crate::walker::exit_words`], beside the code that walks it.

use std::collections::{BTreeMap, HashMap, HashSet};

use wayfarer_proto::{
    MARK_CANDIDATES, MARK_DOOR, MARK_GATE, MARK_HIDDEN, MARK_LOCKED, MARK_NONE, MARK_PHRASE,
    MapMarks, MapSheet, ROOM_BOSS, ROOM_SPAWNS, RoomKey, RoomKind, SheetArea, SheetExit,
    SheetMisfit, SheetRoom,
};
use wayfarer_world::sheets::opposite;
use wayfarer_world::{
    Edge, ExitItem, ExitType, Gate, Key, LockState, MapArea, Place, RoomGraph, Sheet, Traveller,
    WorldPack,
};

use crate::brain::Atlas;

/// Every room's fixed place (C-162) in memory, with what the marks need per sheet.
#[derive(Debug, Default)]
pub struct MapPlaces {
    places: HashMap<Key, Place>,
    /// By id: `sheets[id - 1]`.
    sheets: Vec<Sheet>,
    areas: Vec<MapArea>,
    misfits: HashSet<(Key, u8)>,
    /// Each sheet's rooms, in (map, room) order.
    rooms: HashMap<u32, Vec<Key>>,
    /// Each sheet's exits that ask something of who goes through (a gate, a key, a door, a
    /// toll): the ones [`MapPlaces::barred`] looks at.
    gated: HashMap<u32, Vec<(Key, u8)>>,
}

impl MapPlaces {
    /// The places of `pack`, for the exits of `graph`; `None` for a pack built before them.
    pub fn load(
        pack: &WorldPack,
        graph: &RoomGraph,
    ) -> Result<Option<MapPlaces>, wayfarer_world::Error> {
        let (Some(places), Some(sheets), Some(areas), Some(misfits)) = (
            pack.places()?,
            pack.sheets()?,
            pack.areas()?,
            pack.exit_misfits()?,
        ) else {
            return Ok(None);
        };
        let mut rooms: HashMap<u32, Vec<Key>> = HashMap::new();
        let mut gated: HashMap<u32, Vec<(Key, u8)>> = HashMap::new();
        for p in &places {
            rooms.entry(p.sheet).or_default().push(p.key);
            for e in graph.edges(p.key).iter().filter(|e| drawn(e) && asks(e)) {
                gated.entry(p.sheet).or_default().push((p.key, e.dir));
            }
        }
        Ok(Some(MapPlaces {
            places: places.into_iter().map(|p| (p.key, p)).collect(),
            sheets,
            areas,
            misfits: misfits.into_iter().collect(),
            rooms,
            gated,
        }))
    }

    pub fn place(&self, key: Key) -> Option<&Place> {
        self.places.get(&key)
    }

    pub fn sheet(&self, id: u32) -> Option<&Sheet> {
        let i = usize::try_from(id).ok()?.checked_sub(1)?;
        self.sheets.get(i).filter(|s| s.id == id)
    }

    fn fits(&self, from: Key, dir: u8) -> bool {
        !self.misfits.contains(&(from, dir))
    }

    /// The exits of sheet `id` that `t` cannot pass: `[map, room, dir]`. Only those that ask
    /// something of who goes through ([`MapPlaces`]'s gated ones): a plain exit given up this
    /// session is not marked, though the room's card calls it barred. An Item or Key exit whose
    /// item a shop sells is not barred, as the exit's card says: the walk buys it on the way
    /// ([`crate::walker::passes_buying`]).
    pub fn barred(
        &self,
        graph: &RoomGraph,
        items: &BTreeMap<i64, ExitItem>,
        id: u32,
        t: &Traveller,
    ) -> Vec<(i64, i64, u8)> {
        let Some(gated) = self.gated.get(&id) else {
            return Vec::new();
        };
        gated
            .iter()
            .filter(|&&(k, d)| {
                graph
                    .edge(k, d)
                    .is_some_and(|e| !crate::walker::passes_buying(items, t, e))
            })
            .map(|&(k, d)| (k.0, k.1, d))
            .collect()
    }
}

/// An exit of the pack the map draws: not a room command or a crossing (they have no
/// direction), and not a Remote Action (it acts on another exit).
fn drawn(e: &Edge) -> bool {
    !e.kind.is_command() && e.kind != ExitType::RemoteAction && e.dir < 10
}

/// An exit that asks something of who goes through, or a door: the character may be barred.
fn asks(e: &Edge) -> bool {
    e.gate != Gate::None || e.door.is_some()
}

/// An exit's mark, from the pack alone (`MARK_`): a plain open exit has none.
pub(crate) fn mark(e: &Edge) -> u8 {
    match e.kind {
        ExitType::Hidden => MARK_HIDDEN,
        ExitType::Text => MARK_PHRASE,
        ExitType::Key => MARK_LOCKED,
        k if k.is_door() => {
            if e.door == Some(LockState::Locked) {
                MARK_LOCKED
            } else {
                MARK_DOOR
            }
        }
        ExitType::Normal | ExitType::MapChange if e.gate == Gate::None => MARK_NONE,
        _ => MARK_GATE,
    }
}

/// The game's exit type code: [`ExitType`] is in that order.
fn type_code(e: &Edge) -> u8 {
    e.kind as u8
}

fn kind_code(kind: Option<RoomKind>) -> u8 {
    match kind {
        None => 0,
        Some(RoomKind::Shop) => 1,
        Some(RoomKind::Trainer) => 2,
        Some(RoomKind::Bank) => 3,
        Some(RoomKind::Arena) => 4,
        Some(RoomKind::Lair) => 5,
    }
}

/// A `map_sheet` that says why there is none.
pub(crate) fn missing(session: &str, why: &str) -> MapSheet {
    MapSheet {
        session: session.to_owned(),
        sheet: 0,
        missing: Some(why.to_owned()),
        name: String::new(),
        min_x: 0,
        min_y: 0,
        max_x: 0,
        max_y: 0,
        min_level: 0,
        max_level: 0,
        rooms: Vec::new(),
        exits: Vec::new(),
        misfits: Vec::new(),
        areas: Vec::new(),
    }
}

/// Sheet `id` whole, for `session`: rooms, the exits that fit (a pair that undo each other
/// once), the misfits and the areas. No room names.
pub(crate) fn sheet(atlas: &Atlas, places: &MapPlaces, session: &str, id: u32) -> MapSheet {
    let Some(s) = places.sheet(id) else {
        return missing(session, "no such sheet");
    };
    let keys = places.rooms.get(&id).map_or(&[][..], Vec::as_slice);
    let index: HashMap<Key, u32> = keys
        .iter()
        .enumerate()
        .map(|(i, &k)| (k, u32::try_from(i).expect("rooms fit u32")))
        .collect();
    let g = &atlas.graph;
    let mut rooms: Vec<SheetRoom> = Vec::with_capacity(keys.len());
    let mut exits: Vec<SheetExit> = Vec::new();
    let mut misfits: Vec<SheetMisfit> = Vec::new();
    for (i, &k) in keys.iter().enumerate() {
        let i = u32::try_from(i).expect("rooms fit u32");
        let p = places.place(k).expect("a room of the sheet has a place");
        let mut flags = 0;
        if g.node(k).is_some_and(|n| n.spawns) {
            flags |= ROOM_SPAWNS;
        }
        if atlas.finder.is_boss_lair(k) {
            flags |= ROOM_BOSS;
        }
        rooms.push((
            k.0,
            k.1,
            p.x,
            p.y,
            p.level,
            kind_code(atlas.kinds.get(&k).copied()),
            flags,
        ));
        for e in g.edges(k).iter().filter(|e| drawn(e)) {
            let to = index.get(&e.to).copied();
            match to.filter(|_| places.fits(k, e.dir)) {
                Some(j) => {
                    // A pair that undo each other, alike, is listed once, from the lower room.
                    let back = g.edge(e.to, opposite(e.dir)).filter(|b| {
                        b.to == k
                            && drawn(b)
                            && places.fits(e.to, b.dir)
                            && b.kind == e.kind
                            && mark(b) == mark(e)
                    });
                    if back.is_some() && j < i {
                        continue;
                    }
                    let one_way = !g.edges(e.to).iter().any(|b| b.to == k);
                    exits.push((i, j, e.dir, type_code(e), mark(e), u8::from(one_way)));
                }
                None => misfits.push((
                    i,
                    e.dir,
                    e.to.0,
                    e.to.1,
                    places.place(e.to).map_or(0, |p| p.sheet),
                    type_code(e),
                    mark(e),
                )),
            }
        }
    }
    let tenths = |v: f64| {
        // The mean of a sheet's cells: far inside i32.
        #[allow(clippy::cast_possible_truncation)]
        let t = (v * 10.0).round() as i32;
        t
    };
    let areas = places
        .areas
        .iter()
        .filter(|a| a.sheet == id)
        .map(|a| SheetArea {
            name: a.name.clone(),
            level: a.level,
            rooms: a.rooms,
            x10: tenths(a.x),
            y10: tenths(a.y),
        })
        .collect();
    MapSheet {
        session: session.to_owned(),
        sheet: id,
        missing: None,
        name: s.name.clone(),
        min_x: s.min_x,
        min_y: s.min_y,
        max_x: s.max_x,
        max_y: s.max_y,
        min_level: s.min_level,
        max_level: s.max_level,
        rooms,
        exits,
        misfits,
        areas,
    }
}

fn room_key(k: Key) -> RoomKey {
    RoomKey {
        map: k.0,
        room: k.1,
    }
}

/// What the map marks for a character: where the brain believes it is (`best`, `sure`, the
/// `candidates` while unsure), the walk's `route`, the loop's `stops`, the rooms `visited` on
/// its sheet and the exits there barred to `t`.
pub(crate) struct MarksIn<'a> {
    pub best: Option<Key>,
    pub sure: bool,
    pub candidates: &'a std::collections::BTreeSet<Key>,
    pub route: Option<Vec<Key>>,
    pub stops: Vec<RoomKey>,
    pub visited: &'a HashSet<Key>,
    pub traveller: &'a Traveller,
}

pub(crate) fn marks(atlas: &Atlas, places: Option<&MapPlaces>, m: &MarksIn<'_>) -> MapMarks {
    let sheet = places
        .zip(m.best)
        .and_then(|(p, k)| p.place(k))
        .map(|p| p.sheet);
    let on_sheet =
        |k: &Key| sheet.is_some() && places.and_then(|p| p.place(*k)).map(|p| p.sheet) == sheet;
    let mut visited: Vec<&Key> = m.visited.iter().filter(|k| on_sheet(k)).collect();
    visited.sort();
    MapMarks {
        sheet,
        at: m.best.map(room_key),
        sure: m.sure && m.best.is_some(),
        candidates: if m.sure {
            Vec::new()
        } else {
            m.candidates
                .iter()
                .take(MARK_CANDIDATES)
                .copied()
                .map(room_key)
                .collect()
        },
        route: m
            .route
            .clone()
            .unwrap_or_default()
            .into_iter()
            .map(room_key)
            .collect(),
        stops: m.stops.clone(),
        visited: visited
            .into_iter()
            .map(|k| (format!("{}/{}", k.0, k.1), true))
            .collect::<BTreeMap<_, _>>(),
        barred: match (places, sheet) {
            (Some(p), Some(id)) => p.barred(&atlas.graph, &atlas.exit_items, id, m.traveller),
            _ => Vec::new(),
        },
    }
}

/// The way `dir` names among the exits of `room`: a direction (`n`, `north`), or the command
/// ([`way_name`]) or a phrase of a room command or crossing.
pub(crate) fn exit_named<'g>(graph: &'g RoomGraph, room: Key, dir: &str) -> Option<&'g Edge> {
    let edges = graph.edges(room);
    match wayfarer_world::mm::direction(dir) {
        Some(d) => edges.iter().find(|e| {
            usize::from(e.dir) == d && !e.kind.is_command() && e.kind != ExitType::RemoteAction
        }),
        None => edges.iter().find(|e| {
            e.kind.is_command()
                && (e.taken_by(dir)
                    || (!e.command.is_empty() && e.command.eq_ignore_ascii_case(dir.trim())))
        }),
    }
}

/// What `map_exit_request` and a card's exits call a way: `n` ... `d`, or what the walker
/// types for a room command or crossing.
pub(crate) fn way_name(e: &Edge) -> String {
    if e.kind.is_command() {
        e.command.clone()
    } else {
        wayfarer_world::mm::DIRS[usize::from(e.dir)].to_owned()
    }
}
