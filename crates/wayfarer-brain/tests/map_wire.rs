//! The map on the wire (C-163, docs/brain.md "The map on the wire"): a sheet sent whole once, the
//! marks with the character's state as it moves, and the cards of a room and of an exit. Against
//! the fake gateway of `game/mod.rs`, on a paused clock.
//!
//! Each test takes over a second: nextest runs it in its own process, which loads the world
//! pack (`game::world`: the game texts' patterns, the room graph and the places, most of the
//! time). The two that load a changed copy of the pack as well take about twice that.

mod game;

use game::arena::status;
use game::*;
use wayfarer_proto::{MapExitCard, MapExitRequest, MapRoomCard, MapRoomRequest, MapSheet};
use wayfarer_proto::{MapSheetRequest, ROOM_BOSS, ROOM_SPAWNS};

/// Thrag's Guardroom, with the Key exit east into his cavern (the large iron key).
const GUARDROOM: Key = (1, 1794);
const CAVERN: Key = (1, 1810);
/// The Minotaur Chieftain's Large Wooden Room, and the room north of it.
const CHIEFTAIN: Key = (1, 1865);
const BY_CHIEFTAIN: Key = (1, 1864);
/// The Crypt's Stone Hallway: north of it is an exit for level 10 only.
const STONE_HALLWAY: Key = (1, 1297);
/// The Hidden Keep, with a hidden exit north that a search finds.
const HIDDEN_KEEP: Key = (9, 724);
/// The Homely Hearth's stairwell in Silvermere: up takes a room ticket, which its common room
/// sells.
const STAIRWELL: Key = (1, 313);

async fn sheet(g: &mut Game, sheet: Option<u32>) -> MapSheet {
    g.send(ToClient::MapSheetRequest(MapSheetRequest {
        session: ID.into(),
        sheet,
    }))
    .await;
    g.until(|m| match m {
        ToGateway::MapSheet(s) => Some(s.clone()),
        _ => None,
    })
    .await
}

async fn room_card(g: &mut Game, k: Key) -> MapRoomCard {
    g.send(ToClient::MapRoomRequest(MapRoomRequest {
        session: ID.into(),
        map: k.0,
        room: k.1,
    }))
    .await;
    g.until(|m| match m {
        ToGateway::MapRoom(c) => Some(c.clone()),
        _ => None,
    })
    .await
}

async fn exit_card(g: &mut Game, k: Key, dir: &str) -> MapExitCard {
    g.send(ToClient::MapExitRequest(MapExitRequest {
        session: ID.into(),
        map: k.0,
        room: k.1,
        dir: dir.into(),
    }))
    .await;
    g.until(|m| match m {
        ToGateway::MapExit(c) => Some(c.clone()),
        _ => None,
    })
    .await
}

#[tokio::test(start_paused = true)]
async fn the_main_sheet_arrives_whole_in_size_with_no_names() {
    let (mut g, run) = Game::start(SessionState::Realm, VILLAGE_ENTRANCE).await;
    let pack = WorldPack::open(common::pack_path()).unwrap();
    let sheets = pack.sheets().unwrap().unwrap();
    // Left out, the sheet the character is on.
    let places = pack.places().unwrap().unwrap();
    let here = places.iter().find(|p| p.key == VILLAGE_ENTRANCE).unwrap();
    let mine = sheet(&mut g, None).await;
    assert_eq!((mine.sheet, mine.missing.as_deref()), (here.sheet, None));
    // The main sheet, the largest: the Town Gates' and the Minotaur Chieftain's.
    let s = sheet(&mut g, Some(1)).await;
    assert_eq!((s.sheet, s.missing.as_deref()), (1, None));
    assert_eq!(s.rooms.len(), sheets[0].rooms as usize, "every room of it");
    assert_eq!(s.name, sheets[0].name);
    assert!(s.rooms.iter().any(|r| (r.0, r.1) == (1, 1)));
    // The exits index into its rooms; a fitting exit joins neighbouring cells.
    let n = s.rooms.len() as u32;
    assert!(s.exits.iter().all(|e| e.0 < n && e.1 < n && e.2 < 10));
    assert!(s.misfits.iter().all(|m| m.0 < n));
    assert!(s.exits.len() > s.rooms.len(), "{}", s.exits.len());
    assert!(!s.areas.is_empty());
    // Flags: spawn rooms and a boss lair (the Minotaur Chieftain's, on the main sheet).
    assert!(s.rooms.iter().any(|r| r.6 & ROOM_SPAWNS != 0));
    let lair = s.rooms.iter().find(|r| (r.0, r.1) == CHIEFTAIN).unwrap();
    assert_ne!(lair.6 & ROOM_BOSS, 0);
    // In size: under 1.5 MB as it goes on the wire, before compression.
    let json = ToGateway::MapSheet(s.clone()).to_json();
    assert!(json.len() < 1_500_000, "{} bytes", json.len());
    // No room names: none of the sheet's rooms' names is a string of it. An area is named for
    // its rooms up to a comma, so a room whose whole name is an area's is left out.
    let on_sheet: std::collections::HashSet<(i64, i64)> =
        s.rooms.iter().map(|r| (r.0, r.1)).collect();
    let areas: std::collections::HashSet<&str> = s.areas.iter().map(|a| a.name.as_str()).collect();
    let mut names: Vec<String> = pack
        .all_rooms()
        .unwrap()
        .into_iter()
        .filter(|r| on_sheet.contains(&(r.map, r.room)) && !areas.contains(r.name.as_str()))
        .map(|r| r.name)
        .collect();
    names.sort();
    names.dedup();
    assert!(names.len() > 500, "{}", names.len());
    for name in &names {
        let quoted = serde_json::to_string(name).unwrap();
        assert!(!json.contains(&quoted), "{name}");
    }
    // Asked again, the same sheet.
    assert_eq!(sheet(&mut g, Some(1)).await, s);
    // A sheet the pack lacks says so.
    let none = sheet(&mut g, Some(99_999)).await;
    assert_eq!(none.missing.as_deref(), Some("no such sheet"));
    assert!(none.rooms.is_empty());
    g.close(run).await;
}

#[tokio::test(start_paused = true)]
async fn a_move_sends_marks_and_no_sheet() {
    let (mut g, run) = Game::start(SessionState::Realm, VILLAGE_ENTRANCE).await;
    g.expect("w", room(NARROW_PATH));
    g.walk_to(NARROW_PATH).await;
    g.walk_narrated("Arrived: Newhaven, Narrow Path").await;
    let (seen, _) = g.close(run).await;
    assert!(
        !seen.iter().any(|m| matches!(m, ToGateway::MapSheet(_))),
        "no sheet unasked"
    );
    // The move's patch: the room it is in now, and the room added to the visited ones alone.
    let moved = seen
        .iter()
        .find_map(|m| match m {
            ToGateway::CharacterPatch { patch, .. } if patch["map"]["at"]["room"] == 2143 => {
                Some(patch["map"].clone())
            }
            _ => None,
        })
        .expect("a patch with the marks");
    assert_eq!(moved["visited"], serde_json::json!({"1/2143": true}));
    let ui = as_ui_sees(&seen);
    let marks = ui.map.unwrap();
    assert!(marks.sheet.is_some());
    assert!(marks.sure && marks.candidates.is_empty());
    assert!(marks.route.is_empty(), "the walk is over");
    assert!(marks.visited.contains_key("1/2140") && marks.visited.contains_key("1/2143"));
}

#[tokio::test(start_paused = true)]
async fn a_lair_names_its_bosses() {
    let (mut g, run) = Game::start(SessionState::Realm, BY_CHIEFTAIN).await;
    let c = room_card(&mut g, CHIEFTAIN).await;
    assert_eq!(c.name, "Large Wooden Room");
    let lair = c.lair.expect("a boss lair");
    assert!(
        lair.bosses.contains(&"minotaur chieftain".to_owned()),
        "{lair:?}"
    );
    let boss = c
        .bosses
        .iter()
        .find(|b| b.name == "minotaur chieftain")
        .unwrap();
    assert!(boss.regen_hours.is_some());
    assert_eq!(
        (boss.last_killed.as_ref(), boss.up_in_minutes),
        (None, None)
    );
    assert!(c.spawns.contains(&"minotaur chieftain".to_owned()));
    assert!(c.steps.is_some_and(|n| n > 0), "{:?}", c.steps);
    assert!(!c.no_route);
    assert!(c.place.is_some());
    assert!(
        c.exits
            .iter()
            .any(|e| (e.to.map, e.to.room) == BY_CHIEFTAIN)
    );
    g.close(run).await;
}

#[tokio::test(start_paused = true)]
async fn a_key_door_names_its_key_and_whether_the_character_holds_it() {
    let (mut g, run) = Game::start(SessionState::Realm, GUARDROOM).await;
    let without = exit_card(&mut g, GUARDROOM, "e").await;
    assert_eq!((without.to.map, without.to.room), CAVERN);
    assert_eq!(without.kind, "a locked door");
    assert_eq!(without.mark, wayfarer_proto::MARK_LOCKED);
    assert_eq!(without.needs.as_deref(), Some("the large iron key"));
    assert_eq!((without.meets, without.has.as_deref()), (Some(false), None));
    assert!(!without.passes);
    assert_eq!(without.does, "Cannot pass: the large iron key needed");
    // The room's card marks it barred, and the marks list it.
    let card = room_card(&mut g, GUARDROOM).await;
    let east = card.exits.iter().find(|e| e.dir == "e").unwrap();
    assert!(east.barred);

    g.output(&says("You have the following keys:  large iron key."))
        .await;
    let with = exit_card(&mut g, GUARDROOM, "e").await;
    assert_eq!(
        (with.meets, with.has.as_deref()),
        (Some(true), Some("on the key ring"))
    );
    assert!(with.passes);
    assert_eq!(
        with.does,
        "Unlocks it with the large iron key, then opens it"
    );
    let (seen, _) = g.close(run).await;
    // Barred before the key, not after.
    let barred = |m: &ToGateway| match m {
        ToGateway::Character { state, .. } => {
            state.map.as_ref().map(|m| m.barred.contains(&(1, 1794, 2)))
        }
        ToGateway::CharacterPatch { patch, .. } if patch["map"].get("barred").is_some() => Some(
            patch["map"]["barred"]
                .as_array()
                .is_some_and(|a| a.contains(&serde_json::json!([1, 1794, 2]))),
        ),
        _ => None,
    };
    let states: Vec<bool> = seen.iter().filter_map(barred).collect();
    assert_eq!(states.first(), Some(&true), "{states:?}");
    assert_eq!(states.last(), Some(&false), "{states:?}");
}

#[tokio::test(start_paused = true)]
async fn a_hidden_exit_says_it_is_searched_for() {
    let (mut g, run) = Game::start(SessionState::Realm, HIDDEN_KEEP).await;
    // Found by the player: it shows for a while, and the bot walks straight through.
    g.typed("search n").await;
    g.output(&format!(
        "search n\r\n{}",
        says("You found an exit to the north!")
    ))
    .await;
    let found = exit_card(&mut g, HIDDEN_KEEP, "n").await;
    assert_eq!(found.kind, "a hidden exit");
    assert_eq!(found.mark, wayfarer_proto::MARK_HIDDEN);
    assert_eq!(found.does, "Goes north: found, showing now");
    // Hidden again: known to be there, so a route searches for it.
    g.idle(wayfarer_brain::HIDDEN_FOR + Duration::from_secs(1))
        .await;
    let hidden = exit_card(&mut g, HIDDEN_KEEP, "north").await;
    assert!(hidden.passes);
    assert_eq!(
        hidden.does,
        "Searches north up to 300 times, then goes through"
    );
    g.close(run).await;
}

#[tokio::test(start_paused = true)]
async fn a_level_gate_says_the_level() {
    // A level 1 character (its status screen in the history).
    let (mut g, run) = Game::start_with(
        SessionState::Realm,
        format!("{}{}", status(35), room(STONE_HALLWAY)),
    )
    .await;
    let c = exit_card(&mut g, STONE_HALLWAY, "n").await;
    assert_eq!(c.kind, "a level gate");
    assert_eq!(c.mark, wayfarer_proto::MARK_GATE);
    assert_eq!(c.needs.as_deref(), Some("level 10"));
    assert_eq!((c.meets, c.has.as_deref()), (Some(false), Some("level 1")));
    assert!(!c.passes);
    assert_eq!(c.does, "Cannot pass: level 10 needed");
    // An exit the room lacks is a warning.
    g.send(ToClient::MapExitRequest(MapExitRequest {
        session: ID.into(),
        map: STONE_HALLWAY.0,
        room: STONE_HALLWAY.1,
        dir: "go nowhere".into(),
    }))
    .await;
    let said = g
        .until(|m| match m {
            ToGateway::Warning { text, .. } if text.starts_with("map_exit") => Some(text.clone()),
            _ => None,
        })
        .await;
    assert!(said.contains("no exit"), "{said}");
    g.close(run).await;
}

/// SHA-256 of a file, as `WorldPackInfo.hash` gives it.
fn file_hash(path: &std::path::Path) -> String {
    use sha2::Digest;
    let digest = sha2::Sha256::digest(std::fs::read(path).unwrap());
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    format!("sha256:{hex}")
}

#[test]
fn an_old_pack_loaded_by_path_gets_its_places_and_the_hash_of_the_upgraded_file() {
    // A copy of the pack as it was before the places (C-162): their tables gone, version 1.
    // Loading a second world and placing its rooms takes about a second and a half in a
    // debug build.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.sqlite");
    std::fs::copy(common::pack_path(), &path).unwrap();
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "DROP TABLE places; DROP TABLE sheets; DROP TABLE areas; DROP TABLE exit_misfits;
             UPDATE pack_meta SET value = '1' WHERE key = 'schema_version';",
        )
        .unwrap();
    }
    let old_hash = file_hash(&path);
    let world = wayfarer_brain::World::open(&path).unwrap();
    let places = world.atlas.as_ref().unwrap().places.as_ref();
    assert!(places.is_some(), "the map has its places");
    assert_eq!(WorldPack::open(&path).unwrap().schema_version(), 2);
    let info = world.info.unwrap();
    assert_eq!(
        info.hash,
        file_hash(&path),
        "the hash is the upgraded file's"
    );
    assert_ne!(info.hash, old_hash);
}

#[tokio::test(start_paused = true)]
async fn an_old_pack_answers_no_places_and_nothing_breaks() {
    // A copy of the pack marked schema version 1, opened without `World::open` (which would
    // add the places): it opens without them. Loading a second
    // world takes about a second in a debug build: the game texts' patterns and the room graph.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.sqlite");
    std::fs::copy(common::pack_path(), &path).unwrap();
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute(
            "UPDATE pack_meta SET value = '1' WHERE key = 'schema_version'",
            [],
        )
        .unwrap();
    }
    let world = wayfarer_brain::World::from_pack(WorldPack::open(&path).unwrap()).unwrap();
    assert!(world.atlas.as_ref().unwrap().places.is_none());
    let clock = wayfarer_brain::FixedClock(std::time::UNIX_EPOCH + Duration::from_secs(T0));
    let brain =
        wayfarer_brain::Brain::new(world, Arc::new(clock), None).with_settings(test_settings(""));
    let (mut g, run) = Game::start_brain(SessionState::Realm, room(VILLAGE_ENTRANCE), brain).await;
    let s = sheet(&mut g, Some(1)).await;
    assert_eq!((s.sheet, s.missing.as_deref()), (0, Some("no places")));
    assert!(s.rooms.is_empty() && s.exits.is_empty());
    // The rest works as before: the cards, the marks without a sheet, the map view.
    let c = room_card(&mut g, VILLAGE_ENTRANCE).await;
    assert_eq!(
        (c.name.as_str(), c.place),
        ("Newhaven, Village Entrance", None)
    );
    g.expect("w", room(NARROW_PATH));
    g.walk_to(NARROW_PATH).await;
    g.walk_narrated("Arrived: Newhaven, Narrow Path").await;
    let (seen, _) = g.close(run).await;
    let marks = as_ui_sees(&seen).map.unwrap();
    assert_eq!(marks.sheet, None);
    assert_eq!(marks.at, Some(RoomKey { map: 1, room: 2143 }));
    assert!(marks.visited.is_empty());
    assert!(seen.iter().any(|m| matches!(m, ToGateway::MapView { .. })));
}

#[tokio::test(start_paused = true)]
async fn an_exit_whose_item_a_shop_sells_is_not_barred_on_the_card_or_the_marks() {
    let (mut g, run) = Game::start(SessionState::Realm, STAIRWELL).await;
    let up = exit_card(&mut g, STAIRWELL, "u").await;
    assert_eq!(up.kind, "an item gate");
    assert!(up.passes, "{up:?}");
    assert!(up.does.starts_with("Buys a room ticket at "), "{}", up.does);
    let card = room_card(&mut g, STAIRWELL).await;
    let on_card = card.exits.iter().find(|e| e.dir == "u").unwrap();
    assert!(!on_card.barred);
    let (seen, _) = g.close(run).await;
    let marks = as_ui_sees(&seen).map.unwrap();
    assert!(marks.sheet.is_some());
    let u = wayfarer_world::mm::direction("u").unwrap() as u8;
    assert!(
        !marks.barred.contains(&(STAIRWELL.0, STAIRWELL.1, u)),
        "{:?}",
        marks.barred
    );
}

#[tokio::test(start_paused = true)]
async fn a_hidden_exit_a_gate_bars_says_the_gate_not_that_it_is_unknown() {
    // The Hidden Keep's north, searched for, made to lead into a player's house (a room with no
    // name, `Gate::Unnamed`) in a copy of the pack. Loading a second world takes about a second
    // in a debug build: the game texts' patterns and the room graph.
    let north = atlas()
        .graph
        .edges(HIDDEN_KEEP)
        .iter()
        .find(|e| e.kind == wayfarer_world::ExitType::Hidden && e.dir == 0)
        .expect("the hidden exit north")
        .to;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("house.sqlite");
    std::fs::copy(common::pack_path(), &path).unwrap();
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute(
            "UPDATE rooms SET name = '' WHERE map = ?1 AND room = ?2",
            [north.0, north.1],
        )
        .unwrap();
    let world = wayfarer_brain::World::from_pack(WorldPack::open(&path).unwrap()).unwrap();
    let clock = wayfarer_brain::FixedClock(std::time::UNIX_EPOCH + Duration::from_secs(T0));
    let brain =
        wayfarer_brain::Brain::new(world, Arc::new(clock), None).with_settings(test_settings(""));
    let (mut g, run) = Game::start_brain(SessionState::Realm, room(HIDDEN_KEEP), brain).await;
    let c = exit_card(&mut g, HIDDEN_KEEP, "n").await;
    assert!(!c.passes);
    assert_eq!(c.does, "Cannot pass: it leads into a player's house");
    g.close(run).await;
}
