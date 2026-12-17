//! Fixed places for every room (C-162): the stock world's numbers, and small hand-made worlds.

mod common;

use std::collections::{HashMap, HashSet};

use wayfarer_world::WorldPack;
use wayfarer_world::layout::OFFSETS;
use wayfarer_world::sheets::{ExitIn, RoomIn, Sheets, area_name, place_rooms};

const NORMAL: i64 = 0;
const MAP_CHANGE: i64 = 8;
const REMOTE_ACTION: i64 = 12;
const N: u8 = 0;
const S: u8 = 1;
const E: u8 = 2;
const W: u8 = 3;
const NW: u8 = 5;
const SE: u8 = 6;
const U: u8 = 8;
const D: u8 = 9;

/// The stock world's rooms and exits, as `build` gives them to `place_rooms`.
fn stock_rooms(pack: &WorldPack) -> Vec<RoomIn> {
    let mut rooms: Vec<RoomIn> = pack
        .all_rooms()
        .unwrap()
        .into_iter()
        .map(|r| RoomIn {
            key: (r.map, r.room),
            name: r.name,
            exits: Vec::new(),
        })
        .collect();
    for (key, e) in pack.all_exits().unwrap() {
        let i = rooms.binary_search_by_key(&key, |r| r.key).unwrap();
        rooms[i].exits.push(ExitIn {
            dir: e.dir,
            to: (e.to_map, e.to_room),
            type_code: e.type_code,
        });
    }
    rooms
}

/// Within a sheet no two rooms share a cell, and every exit not listed as a misfit joins two
/// rooms of one sheet one step apart in its direction.
fn assert_true(rooms: &[RoomIn], s: &Sheets) {
    let mut cells = HashSet::new();
    for p in &s.places {
        assert!(
            cells.insert((p.sheet, p.x, p.y, p.level)),
            "{:?} shares a cell",
            p.key
        );
    }
    for r in rooms {
        for e in &r.exits {
            if !s.fits(r.key, e.dir) {
                continue;
            }
            assert_ne!(e.type_code, REMOTE_ACTION, "{:?} {}", r.key, e.dir);
            let (a, b) = (s.place(r.key).unwrap(), s.place(e.to).unwrap());
            let (dx, dy, dl) = OFFSETS[usize::from(e.dir)];
            assert_eq!(
                (b.sheet, b.x, b.y, b.level),
                (a.sheet, a.x + dx, a.y + dy, a.level + dl),
                "{:?} {} fits but does not join neighbours",
                r.key,
                e.dir
            );
        }
    }
}

// Reads the stock pack's 26,720 rooms and 62,352 exits and places them twice: about half a
// second in a debug build (once the shared pack is built).
#[test]
fn the_stock_world_is_placed_truly_well_and_the_same_every_time() {
    let pack = WorldPack::open(common::pack_path()).unwrap();
    assert!(pack.has_places());
    let rooms = stock_rooms(&pack);
    let s = place_rooms(&rooms);
    assert_true(&rooms, &s);

    // The pack holds what `place_rooms` gives, and a second run gives the same.
    assert_eq!(pack.places().unwrap().unwrap(), s.places);
    assert_eq!(pack.sheets().unwrap().unwrap(), s.sheets);
    assert_eq!(pack.areas().unwrap().unwrap(), s.areas);
    assert_eq!(pack.exit_misfits().unwrap().unwrap(), s.misfits);
    assert_eq!(place_rooms(&rooms), s);

    // Good: the bar from the experiment of 2026-12-16 (96%, 15,000, 400).
    let exits: usize = rooms.iter().map(|r| r.exits.len()).sum();
    let fit = exits - s.misfits.len();
    assert!(fit * 100 >= exits * 96, "{fit} of {exits} exits fit");
    assert!(s.sheets[0].rooms >= 15_000, "largest {}", s.sheets[0].rooms);
    assert!(s.singles() <= 400, "{} sheets of one room", s.singles());
    assert_eq!(s.places.len(), rooms.len());
    assert!(s.sheets.windows(2).all(|w| w[0].rooms >= w[1].rooms));

    // The Town Gates start the largest sheet.
    let gates = s.place((1, 1)).unwrap();
    assert_eq!((gates.sheet, gates.x, gates.y, gates.level), (1, 0, 0, 0));

    // A room's area, and its area row on its sheet and level.
    let names: HashMap<_, _> = rooms.iter().map(|r| (r.key, r.name.as_str())).collect();
    for (key, area) in [
        ((1, 1), "Town Gates"),
        ((1, 63), "Strange Mansion"),
        ((1, 101), "Silver Street"),
        ((1, 1056), "Crypt"),
        ((9, 1291), "Ancient Darkwood Tree"),
    ] {
        assert_eq!(area_name(names[&key]), area, "{key:?}");
        let p = s.place(key).unwrap();
        let row = s
            .areas
            .iter()
            .find(|a| a.sheet == p.sheet && a.level == p.level && a.name == area)
            .unwrap_or_else(|| panic!("no area row for {key:?}"));
        assert!(row.rooms >= 1);
    }
    let rooms_in_areas: u32 = s.areas.iter().map(|a| a.rooms).sum();
    assert_eq!(rooms_in_areas as usize, rooms.len());
}

fn room(key: (i64, i64), name: &str, exits: &[(u8, (i64, i64), i64)]) -> RoomIn {
    RoomIn {
        key,
        name: name.to_string(),
        exits: exits
            .iter()
            .map(|&(dir, to, type_code)| ExitIn { dir, to, type_code })
            .collect(),
    }
}

fn at(s: &Sheets, key: (i64, i64)) -> (u32, i32, i32, i32) {
    let p = s.place(key).unwrap();
    (p.sheet, p.x, p.y, p.level)
}

#[test]
fn a_loop_that_closes_one_cell_off_keeps_its_rooms_and_misfits_the_closing_exit() {
    let (a, b, c, d) = ((1, 1), (1, 2), (1, 3), (1, 4));
    let rooms = [
        room(a, "Yard, North West", &[(E, b, NORMAL)]),
        room(b, "Yard, North East", &[(W, a, NORMAL), (S, c, NORMAL)]),
        room(c, "Yard, South East", &[(N, b, NORMAL), (W, d, NORMAL)]),
        // South west, one step south of a: its way back is drawn north west, one cell off.
        room(d, "Yard, South West", &[(E, c, NORMAL), (NW, a, NORMAL)]),
    ];
    let s = place_rooms(&rooms);
    assert_true(&rooms, &s);
    assert_eq!(s.sheets.len(), 1);
    assert_eq!(at(&s, d), (1, 0, 1, 0));
    assert_eq!(s.misfits, vec![(d, NW)]);
    assert_eq!(s.sheets[0].name, "Yard");
    assert_eq!((s.areas[0].x, s.areas[0].y), (0.5, 0.5));
}

#[test]
fn two_rooms_claiming_one_cell_put_the_second_on_a_sheet_of_its_own() {
    let (a, b, c, d) = ((1, 1), (1, 2), (1, 3), (1, 4));
    let rooms = [
        room(a, "Hall", &[(E, b, NORMAL), (N, c, NORMAL)]),
        room(b, "East Room", &[(W, a, NORMAL)]),
        room(c, "North Room", &[(S, a, NORMAL), (SE, d, NORMAL)]),
        // One step south east of c is b's cell.
        room(d, "Closet", &[]),
    ];
    let s = place_rooms(&rooms);
    assert_true(&rooms, &s);
    assert_eq!(at(&s, b), (1, 1, 0, 0));
    assert_eq!(at(&s, d), (2, 0, 0, 0));
    assert_eq!(s.misfits, vec![(c, SE)]);
    assert_eq!(s.singles(), 1);
    assert_eq!(s.sheets[1].name, "Closet");
}

#[test]
fn up_and_down_change_the_level_and_keep_the_cell() {
    let (a, b) = ((1, 1), (1, 2));
    let rooms = [
        room(a, "Tower, Base", &[(U, b, NORMAL)]),
        room(b, "Tower, Top", &[(D, a, NORMAL)]),
    ];
    let s = place_rooms(&rooms);
    assert_true(&rooms, &s);
    assert_eq!(at(&s, b), (1, 0, 0, 1));
    assert!(s.misfits.is_empty());
    assert_eq!((s.sheets[0].min_level, s.sheets[0].max_level), (0, 1));
    assert_eq!(s.areas.len(), 2, "one row per level");
}

#[test]
fn a_map_change_is_followed_into_the_second_map() {
    let (a, b, c) = ((1, 1), (2, 5), (2, 6));
    let rooms = [
        room(a, "Gate", &[(E, b, MAP_CHANGE)]),
        room(b, "Road", &[(W, a, MAP_CHANGE), (E, c, NORMAL)]),
        room(c, "Road", &[(W, b, NORMAL)]),
    ];
    let s = place_rooms(&rooms);
    assert_true(&rooms, &s);
    assert_eq!(at(&s, c), (1, 2, 0, 0));
    assert!(s.misfits.is_empty());
    assert_eq!(s.sheets.len(), 1);
    assert_eq!(s.sheets[0].name, "Road");
}

#[test]
fn a_remote_action_is_not_followed_and_never_fits() {
    let (a, b, c) = ((1, 1), (1, 2), (1, 3));
    let rooms = [
        room(a, "Lever Room", &[(N, c, NORMAL), (E, b, REMOTE_ACTION)]),
        room(b, "Vault", &[]),
        room(c, "Corridor", &[(S, a, NORMAL)]),
    ];
    let s = place_rooms(&rooms);
    assert_true(&rooms, &s);
    assert_eq!(at(&s, c), (1, 0, -1, 0));
    assert_eq!(at(&s, b), (2, 0, 0, 0));
    assert_eq!(s.misfits, vec![(a, E)]);
}

#[test]
fn a_room_reached_only_by_an_exit_into_the_sheet_is_placed_against_it() {
    // A one-way exit out of a room nothing leads to still places that room.
    let (a, b) = ((1, 1), (1, 2));
    let rooms = [room(a, "Pit", &[]), room(b, "Ledge", &[(D, a, NORMAL)])];
    let s = place_rooms(&rooms);
    assert_eq!(at(&s, b), (1, 0, 0, 1));
    assert!(s.misfits.is_empty());
    assert_eq!(s.sheets.len(), 1);
}

#[test]
fn an_exit_to_a_missing_room_or_to_itself_is_a_misfit() {
    let a = (1, 1);
    let rooms = [room(a, "Odd", &[(N, (1, 99), NORMAL), (S, a, NORMAL)])];
    let s = place_rooms(&rooms);
    assert_eq!(s.misfits, vec![(a, N), (a, S)]);
}

#[test]
fn an_area_is_the_name_up_to_the_first_comma() {
    assert_eq!(area_name("Silvermere, Market Square"), "Silvermere");
    assert_eq!(area_name("Town Gates"), "Town Gates");
    assert_eq!(area_name("Crypt, Stone Hallway, North"), "Crypt");
}

#[test]
fn a_pack_from_before_the_places_opens_without_them() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.sqlite");
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch(
        "CREATE TABLE pack_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
         INSERT INTO pack_meta VALUES ('schema_version', '1');",
    )
    .unwrap();
    drop(conn);
    let pack = WorldPack::open(&path).unwrap();
    assert_eq!(pack.schema_version(), 1);
    assert!(!pack.has_places());
    assert!(pack.places().unwrap().is_none());
    assert!(pack.sheets().unwrap().is_none());
    assert!(pack.areas().unwrap().is_none());
    assert!(pack.exit_misfits().unwrap().is_none());

    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute("UPDATE pack_meta SET value = '3'", [])
        .unwrap();
    drop(conn);
    assert!(WorldPack::open(&path).is_err(), "a newer pack is refused");
}
