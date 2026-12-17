//! Fixed places for every room: each room gets a sheet, a cell and a level once, when the pack
//! is built, so a map drawn from them never rearranges (`docs/plan/11-modern-ui.md` "The map").
//!
//! A place is (sheet, x, y, level). x grows east, y grows south, as in [`crate::layout`]; the
//! eight compass directions move one cell and up and down change the level and keep the cell.
//! Within a sheet no two rooms share a cell. An exit **fits** when its two rooms are in one
//! sheet, one step apart in its direction; only fitting exits may be drawn as lines, every
//! other exit is listed as a misfit and drawn as a marker at each end.
//!
//! [`place_rooms`] grows one sheet at a time from a seed (the Town Gates, 1/1, first; then the
//! lowest (map, room) not yet placed). Each placed room offers its neighbours the cell its exit
//! says: by its own exits (the far room goes one step in the exit's direction) and by the
//! exits that lead into it (the near room goes one step against it). Offers are taken in three
//! tiers, so the surest geometry is laid down first: an exit whose far room has the opposite
//! exit back, then any other exit out, then an exit in. Within a tier offers go in the order
//! they were made, and a room's offers in direction order, then (map, room) order. A room whose
//! offered cell is taken, or that already has a place, is not forced: the exit is a misfit. A
//! room no offer places starts a new sheet. Map Change exits are followed like any other;
//! Remote Action exits act on another room and are neither followed nor drawn.
//!
//! Sheets are numbered by size from 1, largest first (ties by the order they were started).
//! The same rooms give the same places, byte for byte: nothing here depends on a hash order.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap};

use crate::layout::OFFSETS;
use crate::walk::Key;

/// The exit type code of a Remote Action (`mm::EXIT_TYPES`).
const REMOTE_ACTION: i64 = 12;

/// The Town Gates, where the first sheet starts.
pub const START: Key = (1, 1);

/// An exit as [`place_rooms`] needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExitIn {
    /// 0-9: N S E W NE NW SE SW U D.
    pub dir: u8,
    pub to: Key,
    /// `exittypes` code (`mm::EXIT_TYPES`).
    pub type_code: i64,
}

/// A room as [`place_rooms`] needs it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomIn {
    pub key: Key,
    pub name: String,
    pub exits: Vec<ExitIn>,
}

/// A room's fixed place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub key: Key,
    pub sheet: u32,
    pub x: i32,
    pub y: i32,
    pub level: i32,
}

/// One sheet: rooms joined by fitting exits, numbered by size from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sheet {
    pub id: u32,
    /// Its largest area's name.
    pub name: String,
    pub rooms: u32,
    pub min_x: i32,
    pub min_y: i32,
    pub max_x: i32,
    pub max_y: i32,
    pub min_level: i32,
    pub max_level: i32,
}

/// An area's rooms on one level of one sheet: for the names shown far out.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub sheet: u32,
    pub level: i32,
    /// The room name up to the first comma ([`area_name`]).
    pub name: String,
    pub rooms: u32,
    /// The middle of its rooms: the mean of their cells.
    pub x: f64,
    pub y: f64,
}

/// Every room's place, the sheets, the areas and the exits that do not fit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheets {
    /// In (map, room) order.
    pub places: Vec<Place>,
    /// By id.
    pub sheets: Vec<Sheet>,
    /// By (sheet, level, name).
    pub areas: Vec<Area>,
    /// (room, direction) of every exit that does not fit, in (map, room, direction) order.
    pub misfits: Vec<(Key, u8)>,
}

impl Sheets {
    pub fn place(&self, key: Key) -> Option<&Place> {
        self.places
            .binary_search_by_key(&key, |p| p.key)
            .ok()
            .map(|i| &self.places[i])
    }

    pub fn fits(&self, from: Key, dir: u8) -> bool {
        self.misfits.binary_search(&(from, dir)).is_err()
    }

    /// Sheets of one room.
    pub fn singles(&self) -> usize {
        self.sheets.iter().filter(|s| s.rooms == 1).count()
    }
}

/// A room's area: its name up to the first comma ("Silvermere, Market Square" is in
/// Silvermere), trimmed.
pub fn area_name(room_name: &str) -> &str {
    room_name.split(',').next().unwrap_or("").trim()
}

/// The direction that undoes `dir` (N and S, NE and SW, U and D, ...).
pub fn opposite(dir: u8) -> u8 {
    match dir {
        0 => 1,
        1 => 0,
        2 => 3,
        3 => 2,
        4 => 7,
        7 => 4,
        5 => 6,
        6 => 5,
        8 => 9,
        9 => 8,
        d => d,
    }
}

type Cell = (u32, i32, i32, i32);

fn step(at: Cell, dir: u8, sign: i32) -> Cell {
    let (dx, dy, dl) = OFFSETS[usize::from(dir)];
    (at.0, at.1 + sign * dx, at.2 + sign * dy, at.3 + sign * dl)
}

/// An exit that may place a room: not a Remote Action, not to itself, to a room that exists.
fn walkable(from: Key, e: &ExitIn, known: &HashMap<Key, usize>) -> bool {
    e.type_code != REMOTE_ACTION
        && e.to != from
        && usize::from(e.dir) < OFFSETS.len()
        && known.contains_key(&e.to)
}

/// Place every room (see the module's notes).
pub fn place_rooms(rooms: &[RoomIn]) -> Sheets {
    let mut order: Vec<usize> = (0..rooms.len()).collect();
    order.sort_by_key(|&i| rooms[i].key);
    order.dedup_by_key(|i| rooms[*i].key);
    let known: HashMap<Key, usize> = order.iter().map(|&i| (rooms[i].key, i)).collect();

    // Offers each room makes once placed: (tier, room offered, its cell relative to this one
    // as (direction, sign)). Tier 0: an exit with the opposite exit back; 1: any other exit
    // out; 2: an exit in.
    let mut offers: Vec<Vec<(u8, usize, u8, i32)>> = vec![Vec::new(); rooms.len()];
    let mut incoming: Vec<Vec<(Key, u8, usize)>> = vec![Vec::new(); rooms.len()];
    for &i in &order {
        let r = &rooms[i];
        for e in r.exits.iter().filter(|e| walkable(r.key, e, &known)) {
            let j = known[&e.to];
            let back = rooms[j]
                .exits
                .iter()
                .any(|b| b.to == r.key && b.dir == opposite(e.dir) && b.type_code != REMOTE_ACTION);
            offers[i].push((u8::from(!back), j, e.dir, 1));
            incoming[j].push((r.key, e.dir, i));
        }
    }
    for (j, ins) in incoming.iter_mut().enumerate() {
        ins.sort();
        for &(_, dir, i) in ins.iter() {
            offers[j].push((2, i, dir, -1));
        }
    }
    for o in &mut offers {
        // Tier, then direction order for exits out; exits in are already in (map, room) order.
        o.sort_by_key(|&(tier, _, dir, sign)| (tier, if sign > 0 { dir } else { 0 }));
    }

    let mut cell_of: Vec<Option<Cell>> = vec![None; rooms.len()];
    let mut taken: HashMap<Cell, usize> = HashMap::new();
    let mut sheet_sizes: Vec<u32> = Vec::new();
    let seeds = known
        .get(&START)
        .copied()
        .into_iter()
        .chain(order.iter().copied());
    let mut heap: BinaryHeap<Reverse<(u8, u64, usize, Cell)>> = BinaryHeap::new();
    let mut seq = 0u64;
    for seed in seeds {
        if cell_of[seed].is_some() {
            continue;
        }
        let sheet = sheet_sizes.len() as u32;
        sheet_sizes.push(0);
        heap.push(Reverse((0, seq, seed, (sheet, 0, 0, 0))));
        seq += 1;
        while let Some(Reverse((_, _, room, cell))) = heap.pop() {
            if cell_of[room].is_some() || taken.contains_key(&cell) {
                continue;
            }
            cell_of[room] = Some(cell);
            taken.insert(cell, room);
            sheet_sizes[sheet as usize] += 1;
            for &(tier, other, dir, sign) in &offers[room] {
                if cell_of[other].is_none() {
                    heap.push(Reverse((tier, seq, other, step(cell, dir, sign))));
                    seq += 1;
                }
            }
        }
    }

    // Number sheets by size, largest first; ties keep the order they were started in.
    let mut by_size: Vec<u32> = (0..sheet_sizes.len() as u32).collect();
    by_size.sort_by_key(|&s| (Reverse(sheet_sizes[s as usize]), s));
    let mut renumber = vec![0u32; sheet_sizes.len()];
    for (new, &old) in by_size.iter().enumerate() {
        renumber[old as usize] = new as u32 + 1;
    }

    let places: Vec<Place> = order
        .iter()
        .map(|&i| {
            let (s, x, y, level) = cell_of[i].expect("every room is placed");
            Place {
                key: rooms[i].key,
                sheet: renumber[s as usize],
                x,
                y,
                level,
            }
        })
        .collect();
    let place_of = |k: Key| -> Option<&Place> {
        places
            .binary_search_by_key(&k, |p| p.key)
            .ok()
            .map(|i| &places[i])
    };

    let mut misfits = Vec::new();
    for &i in &order {
        let r = &rooms[i];
        let mut exits: Vec<&ExitIn> = r.exits.iter().collect();
        exits.sort_by_key(|e| e.dir);
        for e in exits {
            let fits = walkable(r.key, e, &known)
                && match (place_of(r.key), place_of(e.to)) {
                    (Some(a), Some(b)) => {
                        let (dx, dy, dl) = OFFSETS[usize::from(e.dir)];
                        a.sheet == b.sheet
                            && b.x == a.x + dx
                            && b.y == a.y + dy
                            && b.level == a.level + dl
                    }
                    _ => false,
                };
            if !fits {
                misfits.push((r.key, e.dir));
            }
        }
    }
    misfits.sort();
    misfits.dedup();

    // Areas per (sheet, level, name): rooms and the sum of their cells.
    let mut acc: BTreeMap<(u32, i32, &str), (u32, i64, i64)> = BTreeMap::new();
    let mut per_sheet: BTreeMap<(u32, &str), u32> = BTreeMap::new();
    let mut sheets: Vec<Sheet> = (1..=sheet_sizes.len() as u32)
        .map(|id| Sheet {
            id,
            name: String::new(),
            rooms: 0,
            min_x: i32::MAX,
            min_y: i32::MAX,
            max_x: i32::MIN,
            max_y: i32::MIN,
            min_level: i32::MAX,
            max_level: i32::MIN,
        })
        .collect();
    for (p, &i) in places.iter().zip(&order) {
        let name = area_name(&rooms[i].name);
        let a = acc.entry((p.sheet, p.level, name)).or_default();
        a.0 += 1;
        a.1 += i64::from(p.x);
        a.2 += i64::from(p.y);
        *per_sheet.entry((p.sheet, name)).or_default() += 1;
        let s = &mut sheets[p.sheet as usize - 1];
        s.rooms += 1;
        s.min_x = s.min_x.min(p.x);
        s.min_y = s.min_y.min(p.y);
        s.max_x = s.max_x.max(p.x);
        s.max_y = s.max_y.max(p.y);
        s.min_level = s.min_level.min(p.level);
        s.max_level = s.max_level.max(p.level);
    }
    // A sheet's name: its largest area's, the first by name on a tie.
    let mut best: BTreeMap<u32, (u32, &str)> = BTreeMap::new();
    for (&(sheet, name), &n) in &per_sheet {
        let b = best.entry(sheet).or_insert((0, ""));
        if n > b.0 {
            *b = (n, name);
        }
    }
    for (sheet, (_, name)) in best {
        sheets[sheet as usize - 1].name = name.to_string();
    }
    let areas = acc
        .into_iter()
        .map(|((sheet, level, name), (n, sx, sy))| Area {
            sheet,
            level,
            name: name.to_string(),
            rooms: n,
            x: sx as f64 / f64::from(n),
            y: sy as f64 / f64::from(n),
        })
        .collect();

    Sheets {
        places,
        sheets,
        areas,
        misfits,
    }
}
