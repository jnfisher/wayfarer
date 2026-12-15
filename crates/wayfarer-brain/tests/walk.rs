//! Walking (docs/brain.md "Walking") against the fake gateway of `game/mod.rs`, whose game
//! answers each command from the test's script. On a paused clock.

mod game;

use game::arena::{arena, bot};
use game::*;
use wayfarer_proto::{BotState, ExitKind};

#[tokio::test(start_paused = true)]
async fn walks_a_route_confirming_each_step() {
    let (mut g, run) = Game::start(SessionState::Realm, VILLAGE_ENTRANCE).await;
    g.expect("w", room(NARROW_PATH));
    g.expect("w", room(NARROW_ROAD));
    g.expect("d", arena(&[], 35));
    g.walk_to(ARENA).await;
    assert_eq!(
        g.walk_narration().await,
        "Walking to Newhaven, Arena: 3 steps"
    );
    assert_eq!(g.walk_narration().await, "Arrived: Newhaven, Arena");
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["w", "w", "d"]);

    // The walk showed on the character with the commands still to type, and is gone at the end
    // (the first view of it comes with the re-sync's whole character).
    assert!(seen.iter().any(|m| match m {
        ToGateway::CharacterPatch { patch, .. } => {
            patch["walking"]["to"] == serde_json::json!({"map": 1, "room": 2150})
                && patch["walking"]["commands"] == serde_json::json!(["w", "w", "d"])
        }
        ToGateway::Character { state, .. } =>
            state.walking.as_ref().is_some_and(|w| {
                (w.to.map, w.to.room) == ARENA && w.commands == ["w", "w", "d"]
            }),
        _ => false,
    }));
    assert!(seen.iter().any(|m| matches!(
        m,
        ToGateway::CharacterPatch { patch, .. }
            if patch["walking"]["commands"] == serde_json::json!(["d"])
    )));
    let ui = as_ui_sees(&seen);
    assert_eq!(ui.walking, None);
    let pos = ui.position.unwrap();
    assert_eq!(
        (pos.map, pos.room, pos.candidates),
        (Some(1), Some(2150), 1)
    );
    assert_eq!(pos.title.as_deref(), Some("Newhaven, Arena"));

    // The catch-up's view, one when the route starts, one after each room, centred on it; the
    // route in it while walking. Arriving ends the route in the last room's view.
    let v = views(&seen);
    let centers: Vec<RoomKey> = v.iter().map(|(c, _)| *c).collect();
    assert_eq!(
        centers,
        [
            VILLAGE_ENTRANCE,
            VILLAGE_ENTRANCE,
            NARROW_PATH,
            NARROW_ROAD,
            ARENA
        ]
        .map(key)
    );
    assert_eq!(v[0].1, None, "the catch-up's view");
    assert_eq!(
        v[1].1,
        Some(
            [VILLAGE_ENTRANCE, NARROW_PATH, NARROW_ROAD, ARENA]
                .map(key)
                .to_vec()
        )
    );
    assert_eq!(v[3].1, Some([NARROW_ROAD, ARENA].map(key).to_vec()));
    assert_eq!(v[4].1, None);
}

#[tokio::test(start_paused = true)]
async fn the_map_view_puts_the_believed_room_at_the_center() {
    let (mut g, run) = Game::start(SessionState::Realm, VILLAGE_ENTRANCE).await;
    g.send(ToClient::MapRequest {
        session: ID.into(),
        radius: Some(4),
        center: None,
    })
    .await;
    let (rooms, exits) = g
        .until(|m| match m {
            ToGateway::MapView { rooms, exits, .. } => Some((rooms.clone(), exits.clone())),
            _ => None,
        })
        .await;
    let at = |k: Key| rooms.iter().find(|r| (r.map, r.room) == k).unwrap();
    let c = &rooms[0];
    assert_eq!((c.map, c.room, c.x, c.y, c.level), (1, 2140, 0, 0, 0));
    assert!(c.candidate && c.visited);
    assert_eq!(c.name, "Newhaven, Village Entrance");
    let shop = at(WEAPONS_SHOP);
    assert_eq!((shop.x, shop.y), (0, -1));
    assert_eq!(shop.kind, Some(wayfarer_proto::RoomKind::Shop));
    assert!(!shop.visited && !shop.candidate);
    assert_eq!((at(NARROW_PATH).x, at(NARROW_PATH).y), (-1, 0));
    let arena = at(ARENA);
    assert_eq!((arena.x, arena.level), (-2, -1));
    assert_eq!(arena.kind, Some(wayfarer_proto::RoomKind::Arena));
    // Within four steps only.
    assert!(rooms.iter().all(|r| r.x.abs() <= 4 && r.y.abs() <= 4));
    assert!(
        exits.iter().any(|e| {
            e.from == key(VILLAGE_ENTRANCE) && e.to == key(WEAPONS_SHOP) && e.dir == "n"
        })
    );
    assert!(
        exits.iter().any(|e| e.kind == ExitKind::Door),
        "the Arena's door"
    );
    g.close(run).await;
}

#[tokio::test(start_paused = true)]
async fn a_map_request_with_a_center_looks_at_a_room_far_away() {
    let (mut g, run) = Game::start(SessionState::Realm, VILLAGE_ENTRANCE).await;
    // A room on another map, far from the character: the view is laid out around it, and no
    // room of it is where the character is believed to be.
    g.send(ToClient::MapRequest {
        session: ID.into(),
        radius: Some(3),
        center: Some(key(FLAMING_CHAMBER)),
    })
    .await;
    let (center, rooms) = g
        .until(|m| match m {
            ToGateway::MapView { center, rooms, .. } => Some((*center, rooms.clone())),
            _ => None,
        })
        .await;
    assert_eq!(center, key(FLAMING_CHAMBER));
    let c = &rooms[0];
    assert_eq!((c.map, c.room, c.x, c.y, c.level), (17, 2978, 0, 0, 0));
    assert!(rooms.iter().all(|r| !r.candidate && !r.visited));
    assert!(rooms.iter().any(|r| (r.map, r.room) == BURNING_VALLEY));
    // A room the world pack lacks: a warning, no view.
    g.send(ToClient::MapRequest {
        session: ID.into(),
        radius: None,
        center: Some(wayfarer_proto::RoomKey { map: 999, room: 1 }),
    })
    .await;
    let text = g
        .until(|m| match m {
            ToGateway::Warning { text, .. } => Some(text.clone()),
            _ => None,
        })
        .await;
    assert_eq!(text, "map: no room 999:1 in the world pack");
    g.close(run).await;
}

#[tokio::test(start_paused = true)]
async fn the_position_follows_a_character_played_by_hand() {
    let (mut g, run) = Game::start(SessionState::Realm, VILLAGE_ENTRANCE).await;
    g.typed("n").await;
    g.output(&format!("n\r\n{}", room(WEAPONS_SHOP))).await;
    let center = g
        .until(|m| match m {
            ToGateway::MapView { center, .. } => Some(*center),
            _ => None,
        })
        .await;
    assert_eq!(center, key(WEAPONS_SHOP));
    let (_, played) = g.close(run).await;
    assert_eq!(played, Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn no_exit_looks_and_replans_from_where_the_game_says() {
    // Pitfall 34: the brain thinks it is at the Village Entrance; it is on the Narrow Path.
    let (mut g, run) = Game::start(SessionState::Realm, VILLAGE_ENTRANCE).await;
    g.expect("w", says("There is no exit in that direction!"));
    g.expect("look", room(NARROW_PATH));
    g.expect("w", room(NARROW_ROAD));
    g.expect("d", arena(&[], 35));
    g.walk_to(ARENA).await;
    let said = g.walk_narrated("Arrived: Newhaven, Arena").await;
    assert_eq!(
        said,
        [
            "Walking to Newhaven, Arena: 3 steps",
            "No exit `w`: looking to relocate",
            "Replanned (relocated): 2 steps",
            "Arrived: Newhaven, Arena",
        ]
    );
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["w", "look", "w", "d"]);
}

#[tokio::test(start_paused = true)]
async fn a_second_no_exit_stops_the_walk() {
    let (mut g, run) = Game::start(SessionState::Realm, VILLAGE_ENTRANCE).await;
    g.expect("w", says("There is no exit in that direction!"));
    g.expect("look", room(VILLAGE_ENTRANCE));
    g.expect("w", says("There is no exit in that direction!"));
    g.walk_to(ARENA).await;
    let said = g
        .walk_narrated("Stopped walking: no exit `w` twice: lost")
        .await;
    assert_eq!(said.len(), 4, "{said:?}");
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["w", "look", "w"]);
    assert_eq!(as_ui_sees(&seen).walking, None);
}

#[tokio::test(start_paused = true)]
async fn a_shut_door_is_opened_then_walked_through() {
    let (mut g, run) = Game::start_with(SessionState::Realm, arena(&[], 35)).await;
    g.expect("n", says("The door is Closed!"));
    g.expect("open n", says("The door is now open."));
    g.expect("n", room(BEYOND_ARENA));
    g.walk_to(BEYOND_ARENA).await;
    let name = atlas().graph.room(BEYOND_ARENA).unwrap().name.clone();
    let said = g.walk_narrated(&format!("Arrived: {name}")).await;
    assert_eq!(said[0], format!("Walking to {name}: one step, one door"));
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["n", "open n", "n"]);
}

#[tokio::test(start_paused = true)]
async fn a_locked_door_is_bashed_as_often_as_its_odds_call_for() {
    // Bashed open on the second try.
    let (mut g, run) = Game::start_with(SessionState::Realm, arena(&[], 35)).await;
    g.expect("n", says("The door is closed!"));
    g.expect("bash n", says("Your attempts to bash through fail!"));
    g.expect("bash n", says("You bashed the door open."));
    g.expect("n", room(BEYOND_ARENA));
    g.walk_to(BEYOND_ARENA).await;
    let name = atlas().graph.room(BEYOND_ARENA).unwrap().name.clone();
    g.walk_narrated(&format!("Arrived: {name}")).await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["n", "bash n", "bash n", "n"]);

    // Its bashes all fail (as many as the door's odds call for, C-091): the door is marked, and
    // there is no other way.
    let (mut g, run) = Game::start_with(SessionState::Realm, arena(&[], 35)).await;
    g.expect("n", says("The door is closed!"));
    for _ in 0..arena_door_bashes(false) {
        g.expect("bash n", says("Your attempts to bash through fail!"));
    }
    g.walk_to(BEYOND_ARENA).await;
    let said = g.walk_narration().await;
    assert!(said.starts_with("Walking to"), "{said}");
    let said = g.walk_narration().await;
    assert!(
        said.starts_with("Stopped walking: the door would not bash open; no way to"),
        "{said}"
    );
    let (_, played) = g.close(run).await;
    let mut want = vec!["n".to_owned()];
    want.extend((0..arena_door_bashes(false)).map(|_| "bash n".to_owned()));
    assert_eq!(played, want);
}

#[tokio::test(start_paused = true)]
async fn a_locked_door_open_refused_then_bashed() {
    // `open` on a locked door (the reply the room-walk capture has), then bash.
    let (mut g, run) = Game::start_with(SessionState::Realm, arena(&[], 35)).await;
    g.expect("n", says("The door is Closed!"));
    g.expect("open n", says("The door is locked."));
    g.expect("bash n", says("You bashed the door open."));
    g.expect("n", room(BEYOND_ARENA));
    g.walk_to(BEYOND_ARENA).await;
    let name = atlas().graph.room(BEYOND_ARENA).unwrap().name.clone();
    g.walk_narrated(&format!("Arrived: {name}")).await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["n", "open n", "bash n", "n"]);
}

#[tokio::test(start_paused = true)]
async fn a_refusal_marks_the_exit_and_the_replan_avoids_it() {
    // The Healer's level exit (Narrow Road west, levels 1-3), refused: the brain doesn't know
    // the level yet, so it plans through; then it can't.
    let healer = (1, 2190);
    let (mut g, run) = Game::start(SessionState::Realm, NARROW_ROAD).await;
    g.expect(
        "w",
        says("You have progressed too far to go through this exit!"),
    );
    g.walk_to(healer).await;
    let said = g.walk_narration().await;
    assert_eq!(said, "Walking to Newhaven, Healer: one step");
    let said = g.walk_narration().await;
    assert!(
        said.starts_with("Stopped walking: `w` refused: level too high; no way to"),
        "{said}"
    );
    // A walk the player asks for again starts with the exits given up on cleared (C-091): it
    // tries the exit once more, and is refused again.
    g.expect(
        "w",
        says("You have progressed too far to go through this exit!"),
    );
    g.walk_to(healer).await;
    let said = g.walk_narration().await;
    assert_eq!(said, "Walking to Newhaven, Healer: one step");
    let said = g.walk_narration().await;
    assert!(
        said.starts_with("Stopped walking: `w` refused: level too high; no way to"),
        "{said}"
    );
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["w", "w"]);
}

#[tokio::test(start_paused = true)]
async fn a_refused_exit_is_walked_round() {
    // Silvermere Docks 1:27 west to 1:33 refused: round by River Street (s, w, n).
    let (from, to) = ((1, 27), (1, 33));
    let a = atlas();
    let around = wayfarer_world::route(
        &a.graph,
        from,
        to,
        &wayfarer_world::Traveller {
            blocked: [(from, 3)].into(),
            ..Default::default()
        },
    )
    .unwrap();
    let (mut g, run) = Game::start(SessionState::Realm, from).await;
    // Two neighbouring rooms are "Docks" with the same exits: the lower key is believed.
    let pos = g.position().await;
    assert_eq!((pos.room, pos.candidates), (Some(27), 2), "{pos:?}");
    g.expect("w", says("You may not go through this exit!"));
    for s in &around {
        g.expect(&s.command, room(s.to));
    }
    g.walk_to(to).await;
    let name = a.graph.room(to).unwrap().name.clone();
    let said = g.walk_narrated(&format!("Arrived: {name}")).await;
    assert!(
        said[1].starts_with("Replanned (`w` refused: forbidden)"),
        "{said:?}"
    );
    let (_, played) = g.close(run).await;
    let mut want = vec!["w".to_owned()];
    want.extend(around.iter().map(|s| s.command.clone()));
    assert_eq!(played, want);
}

#[tokio::test(start_paused = true)]
async fn combat_mid_walk_stops_after_the_move_in_flight() {
    let (mut g, run) = Game::start(SessionState::Realm, VILLAGE_ENTRANCE).await;
    let path = room(NARROW_PATH);
    let cut = path.rfind(PROMPT).unwrap();
    g.expect(
        "w",
        format!("{}\x1b[1;31m*Combat Engaged*\r\n{PROMPT}", &path[..cut]),
    );
    g.walk_to(ARENA).await;
    g.walk_narrated("Stopped walking: combat started").await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["w"]);
    let ui = as_ui_sees(&seen);
    assert_eq!(ui.walking, None);
    assert_eq!(ui.position.unwrap().room, Some(NARROW_PATH.1));
}

#[tokio::test(start_paused = true)]
async fn a_typed_move_stops_the_walk() {
    let (mut g, run) = Game::start(SessionState::Realm, VILLAGE_ENTRANCE).await;
    g.expect("w", room(NARROW_PATH));
    g.after_cmd = Some((
        "w".into(),
        ToClient::Sent {
            session: ID.into(),
            seq: 1,
            text: "n".into(),
        },
    ));
    g.walk_to(ARENA).await;
    g.walk_narrated("Stopped walking: you moved").await;
    // The bot plays where the player took the character: no more of the walk.
    g.idle(Duration::from_secs(30)).await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["w"]);
    let b = bot(&seen);
    assert_eq!((b.state, b.journey), (BotState::Running, None));
}

#[tokio::test(start_paused = true)]
async fn a_typed_line_that_is_no_move_leaves_the_walk_alone() {
    let (mut g, run) = Game::start(SessionState::Realm, VILLAGE_ENTRANCE).await;
    g.expect("w", room(NARROW_PATH));
    g.expect("w", room(NARROW_ROAD));
    g.expect("d", arena(&[], 35));
    g.after_cmd = Some((
        "w".into(),
        ToClient::Sent {
            session: ID.into(),
            seq: 1,
            text: "say hello".into(),
        },
    ));
    g.walk_to(ARENA).await;
    g.walk_narrated("Arrived: Newhaven, Arena").await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["w", "w", "d"]);
}

#[tokio::test(start_paused = true)]
async fn walk_stop_stops_after_the_move_in_flight() {
    let (mut g, run) = Game::start(SessionState::Realm, VILLAGE_ENTRANCE).await;
    g.expect("w", room(NARROW_PATH));
    g.walk_to(ARENA).await;
    g.walk_narrated("Walking to Newhaven, Arena: 3 steps").await;
    g.send(ToClient::WalkStop { session: ID.into() }).await;
    let said = g.narrated("Stopped walking: asked to stop").await;
    // The bot stays on, playing where the walk stopped.
    assert!(
        said.contains(&"Stopped Newhaven, Arena: playing here".to_owned()),
        "{said:?}"
    );
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["w"]);
    let b = bot(&seen);
    assert_eq!((b.state, b.journey), (BotState::Running, None));
    assert_eq!(
        as_ui_sees(&seen).position.unwrap().room,
        Some(NARROW_PATH.1)
    );
}

#[tokio::test(start_paused = true)]
async fn nothing_goes_outside_the_realm() {
    let (mut g, run) = Game::start(SessionState::Menu, VILLAGE_ENTRANCE).await;
    g.walk_to(ARENA).await;
    assert_eq!(
        g.walk_narration().await,
        "walk_to: the character is not in the realm"
    );
    // Leaving the realm mid-walk stops it; nothing more is sent.
    g.set_state(SessionState::Realm).await;
    g.expect("w", room(NARROW_PATH));
    g.walk_to(ARENA).await;
    assert_eq!(
        g.walk_narration().await,
        "Walking to Newhaven, Arena: 3 steps"
    );
    // The session leaves the realm while the first move is in flight.
    g.after_cmd = Some((
        "w".into(),
        ToClient::SessionState {
            session: ID.into(),
            state: SessionState::Menu,
        },
    ));
    g.walk_narrated("Stopped walking: the session left the realm")
        .await;
    g.idle(Duration::from_secs(30)).await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["w"]);
}

/// The Flaming Chamber: its east door to the Burning Valley is open in the pack, with
/// `exitpar2` -999 (no strength opens it locked).
const FLAMING_CHAMBER: Key = (17, 2978);
const BURNING_VALLEY: Key = (17, 2976);
/// The Hidden Keep in the Darkwood Forest; a Hidden exit north to the Keep Wall.
const HIDDEN_KEEP: Key = (9, 724);
const KEEP_WALL: Key = (9, 725);

/// The status screen's strength line, as `st` shows it.
fn strength(n: u32) -> String {
    format!("\r\nStrength:  {n}     Agility: 40          Tracking:        0\r\n{PROMPT}")
}

#[tokio::test(start_paused = true)]
async fn a_locked_door_beyond_the_characters_strength_is_given_up_without_a_bash() {
    let (mut g, run) = Game::start(SessionState::Realm, FLAMING_CHAMBER).await;
    g.output(&strength(50)).await;
    g.expect("e", says("The door is closed!"));
    g.walk_to(BURNING_VALLEY).await;
    // Its key (C-130: the slimey spiked key in `exitpar4`) is named, not held.
    let said = g
        .walk_narrated(
            "The door east needs the slimey spiked key (a bash needs more than 999 strength)",
        )
        .await;
    assert_eq!(said[0], "Walking to Burning Valley: one step, one door");
    let stop = g.walk_narration().await;
    assert!(
        stop.starts_with("Stopped walking: the door east cannot be opened; no way to"),
        "{stop}"
    );
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["e"]);
}

#[tokio::test(start_paused = true)]
async fn a_door_the_character_may_open_is_still_bashed() {
    // Strength unknown: the odds are not checked, and the door is bashed as before.
    let (mut g, run) = Game::start(SessionState::Realm, FLAMING_CHAMBER).await;
    g.expect("e", says("The door is closed!"));
    g.expect("bash e", says("You bashed the door open."));
    g.expect("e", room(BURNING_VALLEY));
    g.walk_to(BURNING_VALLEY).await;
    g.walk_narrated("Arrived: Burning Valley").await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["e", "bash e", "e"]);
}

/// Search for the hidden exit north of the Hidden Keep as the player, and find it.
async fn found_north(g: &mut Game) {
    g.typed("search n").await;
    g.output(&format!(
        "search n\r\n{}",
        says("You found an exit to the north!")
    ))
    .await;
}

#[tokio::test(start_paused = true)]
async fn a_hidden_exit_found_lately_is_walked_without_a_search() {
    let (mut g, run) = Game::start(SessionState::Realm, HIDDEN_KEEP).await;
    found_north(&mut g).await;
    g.expect("n", room(KEEP_WALL));
    g.walk_to(KEEP_WALL).await;
    g.walk_narrated("Arrived: Darkwood Forest, Keep Wall").await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["n"]);
}

#[tokio::test(start_paused = true)]
async fn the_walker_searches_for_a_hidden_exit_that_has_hidden_again() {
    let (mut g, run) = Game::start(SessionState::Realm, HIDDEN_KEEP).await;
    found_north(&mut g).await;
    // Five minutes on, it has hidden again: the walker knows it is there, and searches.
    g.idle(wayfarer_brain::HIDDEN_FOR + Duration::from_secs(1))
        .await;
    g.expect(
        "search n",
        says("You notice nothing different to the north."),
    );
    // Is it showing after all (found lately by someone else)? No.
    g.expect("look", room(HIDDEN_KEEP));
    g.expect("search n", says("You found an exit to the north!"));
    g.expect("n", room(KEEP_WALL));
    g.walk_to(KEEP_WALL).await;
    let said = g.walk_narrated("Arrived: Darkwood Forest, Keep Wall").await;
    assert_eq!(
        said,
        [
            "Walking to Darkwood Forest, Keep Wall: one step",
            "Searching for the hidden exit north",
            "Arrived: Darkwood Forest, Keep Wall",
        ]
    );
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["search n", "look", "search n", "n"]);
}

#[tokio::test(start_paused = true)]
async fn the_walker_searches_until_the_hidden_exit_is_found() {
    use wayfarer_brain::{NARRATE_EVERY, RECHECK_EVERY};
    // A clumsy character: the exit comes on the 23rd search. `look` after the first empty
    // search and every fifth after it; a word every tenth.
    const FOUND_ON: u32 = 23;
    let (mut g, run) = Game::start(SessionState::Realm, HIDDEN_KEEP).await;
    found_north(&mut g).await;
    g.idle(wayfarer_brain::HIDDEN_FOR + Duration::from_secs(1))
        .await;
    let mut expected = Vec::new();
    for n in 1..FOUND_ON {
        g.expect(
            "search n",
            says("You notice nothing different to the north."),
        );
        expected.push("search n");
        if n % RECHECK_EVERY == 1 {
            g.expect("look", room(HIDDEN_KEEP));
            expected.push("look");
        }
    }
    g.expect("search n", says("You found an exit to the north!"));
    g.expect("n", room(KEEP_WALL));
    expected.extend(["search n", "n"]);
    g.walk_to(KEEP_WALL).await;
    let said = g.walk_narrated("Arrived: Darkwood Forest, Keep Wall").await;
    let still: Vec<String> = (1..FOUND_ON)
        .filter(|n| n % NARRATE_EVERY == 0)
        .map(|n| format!("Still searching for the hidden exit north ({n} tries)"))
        .collect();
    let mut want = vec![
        "Walking to Darkwood Forest, Keep Wall: one step".to_owned(),
        "Searching for the hidden exit north".to_owned(),
    ];
    want.extend(still);
    want.push("Arrived: Darkwood Forest, Keep Wall".to_owned());
    assert_eq!(said, want);
    let (_, played) = g.close(run).await;
    assert_eq!(played, expected);
}

#[tokio::test(start_paused = true)]
async fn a_hidden_exit_never_found_blocks_after_max_searches() {
    let (mut g, run) = Game::start(SessionState::Realm, HIDDEN_KEEP).await;
    // Str 50: the doors of the long way round are beyond it too.
    g.output(&strength(50)).await;
    found_north(&mut g).await;
    g.idle(wayfarer_brain::HIDDEN_FOR + Duration::from_secs(1))
        .await;
    let mut expected = Vec::new();
    for n in 1..=wayfarer_brain::MAX_SEARCHES {
        g.expect(
            "search n",
            says("You notice nothing different to the north."),
        );
        expected.push("search n");
        if n % wayfarer_brain::RECHECK_EVERY == 1 && n < wayfarer_brain::MAX_SEARCHES {
            g.expect("look", room(HIDDEN_KEEP));
            expected.push("look");
        }
    }
    g.walk_to(KEEP_WALL).await;
    g.walk_narrated("Searching for the hidden exit north").await;
    // Blocked, the walk plans again: only the long way round is left, by a rope and grapple
    // bought on the way (docs/brain.md "Walking").
    let replan = loop {
        let n = g.walk_narration().await;
        if n.starts_with("Replanned") || n.starts_with("Stopped walking") {
            break n;
        }
    };
    g.freeze();
    assert!(
        replan.starts_with("Replanned (no hidden exit north found)")
            && replan.contains("buying a rope and grapple"),
        "{replan}"
    );
    let (_, played) = g.close(run).await;
    assert_eq!(played, expected);
}

#[tokio::test(start_paused = true)]
async fn a_search_in_the_dark_stops_the_walk() {
    // `search` needs light: in a room too dark to see the game answers with the darkness line
    // (as silvermere did in Newhaven's Secret Passage, C-037's live check).
    let (mut g, run) = Game::start(SessionState::Realm, HIDDEN_KEEP).await;
    found_north(&mut g).await;
    g.idle(wayfarer_brain::HIDDEN_FOR + Duration::from_secs(1))
        .await;
    g.expect(
        "search n",
        says("The room is very dark - you can't see anything"),
    );
    g.walk_to(KEEP_WALL).await;
    g.walk_narrated("Searching for the hidden exit north").await;
    assert_eq!(
        g.walk_narration().await,
        "Stopped walking: too dark to search for the hidden exit north"
    );
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["search n"]);
}

/// The Hidden Keep as the game shows it with the hidden exit north found (by anyone, lately).
fn keep_with_north_showing() -> String {
    room(HIDDEN_KEEP).replace("Obvious exits: ", "Obvious exits: secret passage north, ")
}

#[tokio::test(start_paused = true)]
async fn an_empty_search_for_an_exit_already_showing_moves_on_after_a_look() {
    // A search for an exit someone found lately finds nothing (it needs no search,
    // `kb/navigation.md` "Hidden"); the look after it shows the exit, and the walker goes.
    let (mut g, run) = Game::start(SessionState::Realm, HIDDEN_KEEP).await;
    found_north(&mut g).await;
    g.idle(wayfarer_brain::HIDDEN_FOR + Duration::from_secs(1))
        .await;
    g.expect(
        "search n",
        says("You notice nothing different to the north."),
    );
    g.expect("look", keep_with_north_showing());
    g.expect("n", room(KEEP_WALL));
    g.walk_to(KEEP_WALL).await;
    g.walk_narrated("Arrived: Darkwood Forest, Keep Wall").await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["search n", "look", "n"]);
}

#[tokio::test(start_paused = true)]
async fn a_passable_hidden_exit_is_walked_without_a_search() {
    // The Dirt Road (7:1137) north to the Black Weed Fields: never listed, but `EXF_PASSABLE`.
    let (road, fields) = ((7, 1137), (7, 1142));
    let (mut g, run) = Game::start(SessionState::Realm, road).await;
    g.expect("n", room(fields));
    g.walk_to(fields).await;
    let said = g.walk_narrated("Arrived: Black Weed Fields").await;
    assert!(!said.iter().any(|s| s.contains("Searching")), "{said:?}");
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["n"]);
}

/// The Slimy Tunnel in the sewers: west, a Hidden exit `push switch` opens (a search never
/// finds it), to the Narrow Stone Tunnel.
const SLIMY_TUNNEL: Key = (1, 619);
const NARROW_TUNNEL: Key = (1, 2320);

/// The Slimy Tunnel with its stone door open.
fn tunnel_with_west_open() -> String {
    room(SLIMY_TUNNEL).replace("Obvious exits: ", "Obvious exits: secret passage west, ")
}

#[tokio::test(start_paused = true)]
async fn a_hidden_exit_a_phrase_opens_is_opened_with_it_not_searched_for() {
    let (mut g, run) = Game::start(SessionState::Realm, SLIMY_TUNNEL).await;
    g.expect(
        "push switch",
        says("You push the switch, and you hear a loud grinding noise!\r\nA small stone door pops open!"),
    );
    g.expect("look", tunnel_with_west_open());
    g.expect("w", room(NARROW_TUNNEL));
    g.walk_to(NARROW_TUNNEL).await;
    let said = g.walk_narration().await;
    assert!(said.starts_with("Walking to "), "{said}");
    assert_eq!(
        g.walk_narration().await,
        "Opening the hidden exit west: push switch"
    );
    let arrived = g.walk_narration().await;
    assert!(arrived.starts_with("Arrived: "), "{arrived}");
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["push switch", "look", "w"]);
}

const BROKEN_STAIRWELL: Key = (9, 1032);
const CATACOMBS_BEYOND: Key = (9, 1049);
const MOSSY_WATERFALL: Key = (3, 1);
const DIRT_PATH_ABOVE: Key = (9, 1009);

/// A walk until it arrives or gives up: what it said, and the last word.
async fn walk_until_done(g: &mut Game) -> (Vec<String>, String) {
    let mut said = Vec::new();
    loop {
        let n = g.walk_narration().await;
        said.push(n.clone());
        if n.starts_with("Arrived") || n.starts_with("Stopped") || n.starts_with("Not ") {
            return (said, n);
        }
    }
}

#[tokio::test(start_paused = true)]
async fn a_blocked_passage_that_asks_for_the_titanium_fork_opens_with_it() {
    // The Catacombs' Broken Stairwell (9:1032): east is blocked, and the room's action opens
    // it with the titanium fork carried. Its message's first text, `use fork east`, is the
    // game's USE command and does nothing; `aim fork east` opens the way (live, 2026-11-25).
    let open =
        room(BROKEN_STAIRWELL).replace("Obvious exits: ", "Obvious exits: crumbling hole east, ");
    let (mut g, run) = Game::start_with(
        SessionState::Realm,
        format!(
            "{}{}",
            inventory("titanium fork (Weapon Hand), 3 potion of levitation"),
            room(BROKEN_STAIRWELL)
        ),
    )
    .await;
    g.expect(
        "aim fork east",
        says("You aim the fork at the eastern wall, and it begins to vibrate!"),
    );
    g.expect("look", open);
    g.expect("e", room(CATACOMBS_BEYOND));
    g.walk_to(CATACOMBS_BEYOND).await;
    let (said, end) = walk_until_done(&mut g).await;
    assert_eq!(end, "Arrived: Catacombs", "{said:?}");
    assert!(
        said.iter()
            .any(|s| s == "Opening the hidden exit east: aim fork east"),
        "{said:?}"
    );
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["aim fork east", "look", "e"]);
}

#[tokio::test(start_paused = true)]
async fn the_potion_of_levitation_is_the_way_up_the_waterfall() {
    // Mossy Cave, Waterfall (3:1): no exit goes up, but the potion of levitation's script,
    // used where the waterfall is, lands the character on Waterfall, Dirt Path (9:1009) above
    // the Catacombs (live, 2026-11-25).
    let (mut g, run) = Game::start_with(
        SessionState::Realm,
        format!(
            "{}{}",
            inventory("3 potion of levitation"),
            room(MOSSY_WATERFALL)
        ),
    )
    .await;
    g.expect(
        "use potion of levitation",
        says(
            "A tingling sensation comes over you, and you begin to float upwards!\r\n\
             You float up past the waterfall, and land far above at the river's edge.",
        ),
    );
    g.expect("look", room(DIRT_PATH_ABOVE));
    g.walk_to(DIRT_PATH_ABOVE).await;
    let (said, end) = walk_until_done(&mut g).await;
    assert_eq!(end, "Arrived: Waterfall, Dirt Path", "{said:?}");
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["use potion of levitation", "look"]);
}

#[tokio::test(start_paused = true)]
async fn a_hidden_exit_opened_shows_by_its_own_name_and_is_walked() {
    // Like the Crypt's knight statue: `push eye` at the Mossy Cave's Rocky Outcropping (3:36)
    // opens east, and the exits line names it by `exitpar4`'s "wide stone passage %s". Beyond is
    // the Witch's Cave, a boss lair: the walk goes all the way in.
    let (outcrop, beyond) = ((3, 36), (3, 37));
    let open = room(outcrop).replace(
        "Obvious exits: ",
        "Obvious exits: wide stone passage east, ",
    );
    let (mut g, run) = Game::start(SessionState::Realm, outcrop).await;
    g.expect("push eye", says("A section of the rock wall slides aside!"));
    g.expect("look", open);
    g.expect("e", room(beyond));
    g.walk_to_short(beyond, Some(false)).await;
    // Until it arrives or gives up: a walk that took the open exit for shut turns away.
    let mut said = Vec::new();
    let end = loop {
        let n = g.walk_narration().await;
        said.push(n.clone());
        if n.starts_with("Arrived") || n.starts_with("Stopped") || n.starts_with("Not ") {
            break n;
        }
    };
    assert_eq!(end, "Arrived: Witch's Cave", "{said:?}");
    assert!(
        said.iter()
            .any(|s| s == "Opening the hidden exit east: push eye"),
        "{said:?}"
    );
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["push eye", "look", "e"]);
}

/// The Labyrinth Passage with the brass plaque (1:1972): `river` opens east, whose name message
/// is blank, so the exits line reads `north, , west` (live, 2026-11-04; C-076). The player says
/// it; the empty slot is east, which shows, so a walk through goes at once, with no phrase again
/// (without the slot read as east, the walk went 13 steps round by the north).
#[tokio::test(start_paused = true)]
async fn a_hidden_exit_listed_as_a_blank_slot_shows_and_is_walked() {
    let (plaque, beyond) = ((1, 1972), (1, 1983));
    let shut = room(plaque);
    assert!(shut.contains("Obvious exits: north, west"), "{shut}");
    let open = shut.replace("Obvious exits: north, west", "Obvious exits: north, , west");
    let (mut g, run) = Game::start(SessionState::Realm, plaque).await;
    // The player said `river` before asking: the Go to's re-sync looks and sees it open.
    g.expect("look", open);
    g.expect("e", room(beyond));
    g.walk_to_short(beyond, Some(false)).await;
    let mut said = Vec::new();
    let end = loop {
        let n = g.walk_narration().await;
        said.push(n.clone());
        if n.starts_with("Arrived") || n.starts_with("Stopped") || n.starts_with("Not ") {
            break n;
        }
    };
    assert!(end.starts_with("Arrived: "), "{said:?}");
    let (_, played) = g.close(run).await;
    // The re-sync's look, then east: no `river` again, and not the 13 steps round.
    assert_eq!(played, ["look", "e"]);
}

/// C-145 (Asa, 2026-12-06: "no way there from Dirt Path"): the Crumbling Ruin's entrance
/// (9:1012) opens north at `clear rubble`, a room command that tests strength. Failed, it is
/// typed again; open, the exits line names it `cleared rubble north` and the walk goes in.
#[tokio::test(start_paused = true)]
async fn a_room_command_that_rolls_to_open_a_hidden_exit_is_typed_again() {
    let (entrance, beyond) = ((9, 1012), (9, 1013));
    let shut = room(entrance);
    assert!(shut.contains("Obvious exits: south"), "{shut}");
    let open = shut.replace(
        "Obvious exits: south",
        "Obvious exits: cleared rubble north, south",
    );
    let (mut g, run) = Game::start(SessionState::Realm, entrance).await;
    g.expect(
        "clear rubble",
        says("After much sweat and trouble, you fail to unblock the entrance."),
    );
    g.expect("look", shut);
    g.expect(
        "clear rubble",
        says("After much sweat and trouble, you manage to clear the rubble."),
    );
    g.expect("look", open);
    g.expect("n", room(beyond));
    g.walk_to_short(beyond, Some(false)).await;
    let mut said = Vec::new();
    let end = loop {
        let n = g.walk_narration().await;
        said.push(n.clone());
        if n.starts_with("Arrived") || n.starts_with("Stopped") || n.starts_with("Not ") {
            break n;
        }
    };
    assert!(end.starts_with("Arrived: "), "{said:?}");
    assert!(
        said.iter()
            .any(|s| s == "Opening the hidden exit north: clear rubble"),
        "{said:?}"
    );
    let (_, played) = g.close(run).await;
    assert_eq!(
        played,
        ["clear rubble", "look", "clear rubble", "look", "n"]
    );
}

#[tokio::test(start_paused = true)]
async fn a_hidden_exit_its_phrase_did_not_open_is_walked_round() {
    // Someone else's puzzle half done, or the pack wrong: the look shows no exit west, and
    // the walk goes the long way round (south first) without typing the phrase again.
    let (mut g, run) = Game::start(SessionState::Realm, SLIMY_TUNNEL).await;
    g.expect(
        "push switch",
        says("You push the switch, and you hear a loud grinding noise!"),
    );
    g.expect("look", room(SLIMY_TUNNEL));
    g.expect("s", room((1, 618)));
    g.walk_to(NARROW_TUNNEL).await;
    let replan = loop {
        let n = g.walk_narration().await;
        if n.starts_with("Replanned") {
            break n;
        }
    };
    assert!(
        replan.starts_with("Replanned (the hidden exit west did not open): "),
        "{replan}"
    );
    g.send(ToClient::WalkStop { session: ID.into() }).await;
    g.narrated("Stopped walking: asked to stop").await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["push switch", "look", "s"]);
}

#[tokio::test(start_paused = true)]
async fn a_hidden_exit_the_exits_line_shows_is_routed_through_without_a_search() {
    // Found by someone else: the brain never searched, but the room lists it.
    let (mut g, run) = Game::start_with(SessionState::Realm, keep_with_north_showing()).await;
    g.expect("n", room(KEEP_WALL));
    g.walk_to(KEEP_WALL).await;
    g.walk_narrated("Arrived: Darkwood Forest, Keep Wall").await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["n"]);
}

/// Crypt Level 1: the Stone Hallway's north (1:1056) to the Small Chamber (1:1063) is sealed:
/// two blocks, taken off by the levers at 1:1044 and 1:1038; no search finds it. `Cry1cry2.mp`
/// pulls both and goes through, a path window. The walks start at the Lower Level (1:1028), the
/// one room of its name: the Crypt has 109 Stone Hallways.
const CRYPT_ENTRY: Key = (1, 1028);
const CRYPT_HALLWAY: Key = (1, 1056);
const CRYPT_CHAMBER: Key = (1, 1063);

/// The way from the Lower Level to the first lever, each move with the room it comes to.
const TO_LEVER: [(&str, i64); 10] = [
    ("n", 1029),
    ("n", 1030),
    ("n", 1031),
    ("n", 1032),
    ("w", 1039),
    ("w", 1040),
    ("s", 1041),
    ("s", 1042),
    ("s", 1043),
    ("s", 1044),
];

/// The window's moves after the first lever, each with the room it comes to; `None` is the
/// second lever.
const CRYPT_WINDOW: [(&str, Option<i64>); 28] = [
    ("n", Some(1043)),
    ("n", Some(1042)),
    ("n", Some(1041)),
    ("n", Some(1040)),
    ("e", Some(1039)),
    ("e", Some(1032)),
    ("e", Some(1033)),
    ("e", Some(1034)),
    ("s", Some(1035)),
    ("s", Some(1036)),
    ("s", Some(1037)),
    ("s", Some(1038)),
    ("pull lever", None),
    ("n", Some(1037)),
    ("n", Some(1036)),
    ("n", Some(1035)),
    ("n", Some(1034)),
    ("w", Some(1033)),
    ("w", Some(1032)),
    ("n", Some(1045)),
    ("n", Some(1046)),
    ("n", Some(1047)),
    ("n", Some(1052)),
    ("n", Some(1053)),
    ("n", Some(1054)),
    ("n", Some(1055)),
    ("n", Some(1056)),
    ("n", Some(1063)),
];

const LEVER: &str = "You pull the lever, and hear a grinding sound in the distance.";

#[tokio::test(start_paused = true)]
async fn a_sealed_hidden_exit_is_opened_by_the_paths_levers_and_walked_without_a_search() {
    let (mut g, run) = Game::start(SessionState::Realm, CRYPT_ENTRY).await;
    for (cmd, to) in TO_LEVER {
        g.expect(cmd, room((1, to)));
    }
    g.expect("pull lever", says(LEVER));
    for (cmd, to) in CRYPT_WINDOW {
        match to {
            Some(r) => g.expect(cmd, room((1, r))),
            None => g.expect(cmd, says(LEVER)),
        }
    }
    g.walk_to(CRYPT_CHAMBER).await;
    let said = g.walk_narrated("Arrived: Crypt, Small Chamber").await;
    assert_eq!(said[0], "Walking to Crypt, Small Chamber: 39 steps");
    let levers = said
        .iter()
        .filter(|s| *s == "Typing `pull lever` to open the way ahead")
        .count();
    assert_eq!(levers, 2, "{said:?}");
    assert!(!said.iter().any(|s| s.contains("Search")), "{said:?}");
    let (_, played) = g.close(run).await;
    let mut expected: Vec<&str> = TO_LEVER.map(|(c, _)| c).to_vec();
    expected.push("pull lever");
    expected.extend(CRYPT_WINDOW.map(|(c, _)| c));
    assert_eq!(played, expected);
}

/// Walk from the Lower Level to the Stone Hallway (1:1056), whose exits line is `hallway`.
async fn to_the_hallway(g: &mut Game, hallway: String) {
    let way = [
        1029, 1030, 1031, 1032, 1045, 1046, 1047, 1052, 1053, 1054, 1055,
    ];
    for r in way {
        g.expect("n", room((1, r)));
    }
    g.expect("n", hallway);
    g.walk_to(CRYPT_HALLWAY).await;
    g.walk_narrated("Arrived: Crypt, Stone Hallway").await;
}

#[tokio::test(start_paused = true)]
async fn a_sealed_hidden_exit_the_exits_line_shows_is_walked_straight_through() {
    // Someone pulled the levers: the hallway lists north, so no lever and no search.
    let (mut g, run) = Game::start(SessionState::Realm, CRYPT_ENTRY).await;
    let open = room(CRYPT_HALLWAY).replace("Obvious exits: ", "Obvious exits: north, ");
    to_the_hallway(&mut g, open).await;
    g.expect("n", room(CRYPT_CHAMBER));
    g.walk_to(CRYPT_CHAMBER).await;
    g.walk_narrated("Arrived: Crypt, Small Chamber").await;
    let (_, played) = g.close(run).await;
    assert_eq!(played.last().map(String::as_str), Some("n"));
    assert_eq!(played.len(), 13);
}

#[tokio::test(start_paused = true)]
async fn a_shut_sealed_hidden_exit_is_never_searched_for() {
    // faye at the hallway, north shut: the walk goes back for the levers, not `search n`.
    let (mut g, run) = Game::start(SessionState::Realm, CRYPT_ENTRY).await;
    to_the_hallway(&mut g, room(CRYPT_HALLWAY)).await;
    g.expect("s", room((1, 1055)));
    g.walk_to(CRYPT_CHAMBER).await;
    assert_eq!(
        g.walk_narration().await,
        "Walking to Crypt, Small Chamber: 43 steps"
    );
    g.send(ToClient::WalkStop { session: ID.into() }).await;
    g.narrated("Stopped walking: asked to stop").await;
    let (_, played) = g.close(run).await;
    assert_eq!(played.last().map(String::as_str), Some("s"));
    assert!(
        !played.iter().any(|c| c.starts_with("search")),
        "{played:?}"
    );
}

/// The Monastery's Inner Gate (C-077): the gate north to the Courtyard is locked with
/// `exitpar2` -300; `pull lever` in the room east (1:1339) or west opens it.
const INNER_GATE: Key = (1, 1331);
const LEVER_ROOM: Key = (1, 1339);
const COURTYARD: Key = (1, 1375);
const GATE_LEVER: &str = "You pull the lever, and you hear the loud nearby rumbling of a gate.";

#[tokio::test(start_paused = true)]
async fn a_locked_gate_is_opened_by_its_lever_when_it_refuses() {
    let (mut g, run) = Game::start(SessionState::Realm, INNER_GATE).await;
    g.output(&strength(50)).await;
    g.expect("n", says("The gate is closed!"));
    g.expect("e", room(LEVER_ROOM));
    g.expect("pull lever", says(GATE_LEVER));
    g.expect("w", room(INNER_GATE));
    g.expect("n", room(COURTYARD));
    g.walk_to(COURTYARD).await;
    let said = g.walk_narrated("Arrived: Courtyard").await;
    assert_eq!(said[0], "Walking to Courtyard: one step, one door");
    assert!(
        said.contains(&"The gate north is opened by a lever: e, pull lever, w".to_owned()),
        "{said:?}"
    );
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["n", "e", "pull lever", "w", "n"]);
}

/// Morukai's door: west of the Ancient Darkwood Tree (9:1423) is a door no bash opens; the
/// shadow guards there open it when asked about Morukai (live, 2026-11-25: `ask shadow guard
/// orfeo`). The question is the door's lever, in its own room.
const DARKWOOD_TREE: Key = (9, 1423);
const MYSTICAL_CHAMBERS: Key = (9, 1425);

#[tokio::test(start_paused = true)]
async fn a_locked_door_is_opened_by_asking_the_monster_that_guards_it() {
    let (mut g, run) = Game::start(SessionState::Realm, DARKWOOD_TREE).await;
    g.output(&strength(50)).await;
    g.expect("w", says("The door is closed!"));
    g.expect(
        "ask shadow guard morukai",
        says("The shadow guard whispers \"You may pass.\""),
    );
    g.expect("w", room(MYSTICAL_CHAMBERS));
    g.walk_to(MYSTICAL_CHAMBERS).await;
    let said = g.walk_narrated("Arrived: Mystical Chambers").await;
    assert!(
        said.contains(&"The door west is opened by a lever: ask shadow guard morukai".to_owned()),
        "{said:?}"
    );
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["w", "ask shadow guard morukai", "w"]);
}

/// The Darkwood Forest's Ancient Darkwood Tree (7:1360): west is the portal room 9:1291,
/// whose `go portal` takes a character with the quest's ability up to 9:1424, beside the
/// guards' door (live, 2026-11-25: Lexi's party, with "no route known" before).
const FOREST_TREE: Key = (7, 1360);
const LOWER_PORTAL: Key = (9, 1291);
const UPPER_PORTAL: Key = (9, 1424);

#[tokio::test(start_paused = true)]
async fn the_portal_to_morukai_is_a_room_command_the_game_judges() {
    let (mut g, run) = Game::start(SessionState::Realm, FOREST_TREE).await;
    g.output(&strength(50)).await;
    g.expect("w", room(LOWER_PORTAL));
    // The teleport shows no room: the walker looks (C-055).
    g.expect(
        "go portal",
        format!("You step into the portal...\r\n{}", game::arena::prompt(35)),
    );
    g.expect("look", room(UPPER_PORTAL));
    g.expect("w", room(DARKWOOD_TREE));
    g.expect("w", says("The door is closed!"));
    g.expect(
        "ask shadow guard morukai",
        says("The shadow guard whispers \"You may pass.\""),
    );
    g.expect("w", room(MYSTICAL_CHAMBERS));
    g.walk_to(MYSTICAL_CHAMBERS).await;
    let said = g.walk_narrated("Arrived: Mystical Chambers").await;
    assert_eq!(said[0], "Walking to Mystical Chambers: 4 steps, one door");
    let (_, played) = g.close(run).await;
    assert_eq!(
        played,
        [
            "w",
            "go portal",
            "look",
            "w",
            "w",
            "ask shadow guard morukai",
            "w"
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_gate_still_locked_after_its_lever_is_given_up() {
    let (mut g, run) = Game::start(SessionState::Realm, INNER_GATE).await;
    g.output(&strength(50)).await;
    g.expect("n", says("The gate is closed!"));
    g.expect("e", room(LEVER_ROOM));
    g.expect("pull lever", says(GATE_LEVER));
    g.expect("w", room(INNER_GATE));
    g.expect("n", says("The gate is closed!"));
    g.walk_to(COURTYARD).await;
    g.walk_narrated("The gate north is beyond my strength (needs more than 300)")
        .await;
    let stop = g.walk_narration().await;
    assert!(
        stop.starts_with("Stopped walking: the door north cannot be opened"),
        "{stop}"
    );
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["n", "e", "pull lever", "w", "n"]);
}

#[tokio::test(start_paused = true)]
async fn an_open_gate_is_walked_through_without_its_lever() {
    let (mut g, run) = Game::start(SessionState::Realm, INNER_GATE).await;
    g.output(&strength(50)).await;
    g.expect("n", room(COURTYARD));
    g.walk_to(COURTYARD).await;
    let said = g.walk_narrated("Arrived: Courtyard").await;
    assert!(!said.iter().any(|s| s.contains("lever")), "{said:?}");
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["n"]);
}

#[tokio::test(start_paused = true)]
async fn a_go_to_held_where_it_stands_walks_on_once_it_can_move() {
    // C-082: an ankheg knocked Lexi flat in the Dragon's Teeth and the move was refused with
    // "You can't seem to move anywhere!". That was no answer to the walker, so the Go to was
    // dropped. Now the refusal stops the leg, not the journey, and it walks again.
    let (mut g, run) = game::arena::in_arena(&[]).await;
    game::arena::start(&mut g, &[], 35).await;
    g.narrated("re-synced").await;
    // Down for a while (C-083): each refusal waits a moment and does not count as a try, so
    // more refusals than the journey's three tries still end in the walk going on.
    for _ in 0..5 {
        g.expect("u", says("You can't seem to move anywhere!"));
    }
    g.expect("u", room(NARROW_ROAD));
    g.expect("e", room(NARROW_PATH));
    g.expect("e", room(VILLAGE_ENTRANCE));
    g.walk_to(VILLAGE_ENTRANCE).await;
    let arrived = g
        .until(|m| match m {
            ToGateway::Notice { text, .. } | ToGateway::Warning { text, .. }
                if text.starts_with("Arrived") || text.starts_with("Not going") =>
            {
                Some(text.clone())
            }
            _ => None,
        })
        .await;
    assert!(arrived.starts_with("Arrived"), "{arrived}");
    let (seen, played) = g.close(run).await;
    assert_eq!(
        played,
        ["st", "look", "u", "u", "u", "u", "u", "u", "e", "e"]
    );
    let said = game::arena::notices(&seen);
    assert!(
        said.iter().any(|s| s.contains("can't move for now")),
        "{said:?}"
    );
    assert!(
        said.iter()
            .any(|s| s == "Can't move for now: waiting a moment"),
        "{said:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn among_look_alike_rooms_a_go_to_narrows_down_and_gets_there() {
    // C-084: the Dragon's Teeth Hills are 931 rooms of one name with 54 exit layouts. Started
    // in 2/651, the belief holds the 32 rooms of that name and layout; the walk planned from
    // the lowest of them (2/191), was surprised twice and stopped ("lost the way: expected
    // Dragon's Teeth Hills, the room was Dragon's Teeth Hills", as Lexi did on 2026-11-10).
    // Now the first step is voted among the candidates, and a surprise while unsure plans
    // again from what is left.
    const START: Key = (2, 651);
    const TO: Key = (2, 565);
    let (mut g, run) = Game::start(SessionState::Realm, START).await;
    g.map_at = Some(START);
    g.walk_to(TO).await;
    let end = g
        .until(|m| match m {
            ToGateway::Notice { text, .. } | ToGateway::Warning { text, .. }
                if text.starts_with("Arrived") || text.starts_with("Stopped walking") =>
            {
                Some(text.clone())
            }
            _ => None,
        })
        .await;
    assert!(end.starts_with("Arrived"), "{end}");
    assert_eq!(g.map_at, Some(TO));
    g.close(run).await;
}

#[tokio::test(start_paused = true)]
async fn sure_of_the_wrong_copy_of_the_hills_the_go_to_still_gets_there() {
    // C-085: on 2026-11-10 Lexi was in 2/191 and the brain sure of 2/482, the same name and
    // exits in another copy of the same stretch of maze. Her Go to went back and forth and
    // stopped: "lost the way: expected Dragon's Teeth Hills, the room was Dragon's Teeth
    // Hills". Here the history shows 2/482's room (the same text as 2/191's) and the game
    // walks from 2/191. The re-sync's `look` places the room afresh, and the walk gets there.
    const BELIEVED: Key = (2, 482);
    const REALLY: Key = (2, 191);
    const TO: Key = (2, 182);
    let (mut g, run) = Game::start(SessionState::Realm, BELIEVED).await;
    g.map_at = Some(REALLY);
    g.walk_to(TO).await;
    let end = g
        .until(|m| match m {
            ToGateway::Notice { text, .. } | ToGateway::Warning { text, .. }
                if text.starts_with("Arrived") || text.starts_with("Stopped walking") =>
            {
                Some(text.clone())
            }
            _ => None,
        })
        .await;
    assert!(end.starts_with("Arrived"), "{end}");
    assert_eq!(g.map_at, Some(TO));
    // The position log heard the fresh start and the rooms on the way.
    let traces: Vec<&serde_json::Value> = g
        .seen
        .iter()
        .filter_map(|m| match m {
            ToGateway::PositionTrace { entry, .. } => Some(entry),
            _ => None,
        })
        .collect();
    let kinds: Vec<&str> = traces.iter().filter_map(|t| t["kind"].as_str()).collect();
    assert!(kinds.contains(&"afresh"), "{kinds:?}");
    assert!(kinds.contains(&"plan"), "{kinds:?}");
    // The re-sync's room: every room of that name and exits, 2/482 and 2/191 among them.
    let at = kinds.iter().position(|k| *k == "afresh").unwrap();
    let placed = traces[at + 1..]
        .iter()
        .find(|t| t["kind"] == "room")
        .unwrap();
    assert_eq!(placed["how"], "anywhere", "{placed}");
    assert!(placed["count"].as_u64().unwrap() > 2, "{placed}");
    let last_room = traces.iter().rev().find(|t| t["kind"] == "room").unwrap();
    assert_eq!(
        last_room["cands"],
        serde_json::json!(["2/182"]),
        "{last_room}"
    );
    g.close(run).await;
}

#[tokio::test(start_paused = true)]
async fn a_megamud_phrase_the_game_hears_as_speech_is_barred_and_not_tried_again() {
    // C-086: on 2026-11-10 Lexi's Go to typed `go hole` in 2/193, a MegaMud crossing the
    // path's walk had placed in the wrong look-alike. The game only heard speech (`You say "go
    // hole"`); the brain took the room it was still in as the hole's other side, threw the sure
    // belief away, and typed it 20 times more. Here `go arch` (`ELSAHDRU.mp`'s crossing at
    // 7/141, into 7/142) answers the same: one try, the belief stays, the crossing is barred and the walk
    // goes round or stops, without typing it again.
    const ARCH: Key = (7, 141);
    const BEYOND: Key = (7, 142);
    let (mut g, run) = Game::start(SessionState::Realm, ARCH).await;
    g.map_at = Some(ARCH);
    g.expect("go arch", format!("You say \"go arch\"\r\n{PROMPT}"));
    // 7/142 is the high druid's lair: walk into it, not one room short.
    g.walk_to_with(BEYOND, Some(false), None).await;
    let said = g
        .until(|m| match m {
            ToGateway::Warning { text, .. }
                if text.contains("only speech") || text.starts_with("Stopped walking") =>
            {
                Some(text.clone())
            }
            _ => None,
        })
        .await;
    let name = atlas().graph.room(ARCH).unwrap().name.clone();
    assert_eq!(
        said,
        format!("`go arch` is only speech in {name}: going round")
    );
    g.freeze();
    g.idle(Duration::from_secs(5)).await;
    let (seen, _) = g.close(run).await;
    let traces: Vec<&serde_json::Value> = seen
        .iter()
        .filter_map(|m| match m {
            ToGateway::PositionTrace { entry, .. } => Some(entry),
            _ => None,
        })
        .collect();
    assert!(traces.iter().any(|t| t["kind"] == "speech"), "{traces:?}");
    assert!(traces.iter().any(|t| t["kind"] == "barred"), "{traces:?}");
    // The belief was never thrown away for the crossing's other side.
    assert!(traces.iter().all(|t| t["how"] != "relocated"), "{traces:?}");
    let sent: Vec<&str> = seen
        .iter()
        .filter_map(|m| match m {
            ToGateway::InputLine { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        sent.iter().filter(|s| **s == "go arch").count(),
        1,
        "{sent:?}"
    );
}

#[tokio::test(start_paused = true)]
#[should_panic(expected = "it never came")]
async fn a_wait_for_what_never_comes_fails_instead_of_running_on() {
    // C-088: the walk below stops one room short of the high druid's lair, so the walker's
    // `go arch` line never comes. Before, `until` waited for ever on the paused clock while
    // the bot's own timers kept it talking; now the test fails, with the brain's last words.
    // Over a second: it plays out the whole `WAIT_LIMIT` (an hour of game time) of the bot's
    // timers.
    let (mut g, _run) = Game::start(SessionState::Realm, (7, 141)).await;
    g.walk_to((7, 142)).await;
    g.walk_narrated("this line never comes").await;
}

/// The Ancient Ruin's Demolished Doors, and the Inside Arch west of it through an armed trap
/// (C-117).
const DEMOLISHED_DOORS: Key = (3, 557);
const INSIDE_ARCH: Key = (3, 559);

/// The status screen's line with the disarm-traps skill, as a character without mana shows it.
fn traps(n: u32) -> String {
    format!("\r\n                                       Traps:           {n}\r\n{PROMPT}")
}

#[tokio::test(start_paused = true)]
async fn a_character_with_the_traps_skill_disarms_a_trap_then_walks_through() {
    let (mut g, run) = Game::start(SessionState::Realm, DEMOLISHED_DOORS).await;
    g.output(&traps(119)).await;
    g.expect(
        "disarm trap w",
        says("You successfully disarmed the trap to the west."),
    );
    g.expect("w", room(INSIDE_ARCH));
    g.walk_to(INSIDE_ARCH).await;
    let said = g.walk_narrated("Arrived: Ancient Ruin, Inside Arch").await;
    assert!(
        said.contains(&"Disarming the trap west".to_owned()),
        "{said:?}"
    );
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["disarm trap w", "w"]);
}

#[tokio::test(start_paused = true)]
async fn a_failed_disarm_is_tried_again_and_then_walked_through() {
    let (mut g, run) = Game::start(SessionState::Realm, DEMOLISHED_DOORS).await;
    g.output(&traps(30)).await;
    for _ in 0..3 {
        g.expect(
            "disarm trap w",
            says("You failed to disarm any trap to the west."),
        );
    }
    g.expect("w", room(INSIDE_ARCH));
    g.walk_to(INSIDE_ARCH).await;
    let said = g.walk_narrated("Arrived: Ancient Ruin, Inside Arch").await;
    assert!(
        said.contains(&"Could not disarm the trap west: going through".to_owned()),
        "{said:?}"
    );
    let (_, played) = g.close(run).await;
    assert_eq!(
        played,
        ["disarm trap w", "disarm trap w", "disarm trap w", "w"]
    );
}

#[tokio::test(start_paused = true)]
async fn a_character_without_the_skill_walks_into_the_trap() {
    let (mut g, run) = Game::start(SessionState::Realm, DEMOLISHED_DOORS).await;
    g.output(&traps(0)).await;
    g.expect("w", room(INSIDE_ARCH));
    g.walk_to(INSIDE_ARCH).await;
    g.walk_narrated("Arrived: Ancient Ruin, Inside Arch").await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["w"]);
}

/// The Black Fortress's Dark Chamber: `push panel` takes a character to the Darkened Tunnels
/// when no monster is in the room (C-119).
const DARK_CHAMBER: Key = (7, 1283);
const TUNNELS: Key = (15, 335);

#[tokio::test(start_paused = true)]
async fn the_panel_is_pushed_into_the_tunnels() {
    let (mut g, run) = Game::start(SessionState::Realm, DARK_CHAMBER).await;
    g.expect(
        "push panel",
        says("You press the panel and are sucked through an opening in the wall!"),
    );
    g.expect("look", room(TUNNELS));
    g.walk_to(TUNNELS).await;
    g.walk_narrated("Arrived: Darkened Tunnels").await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["push panel", "look"]);
}

#[tokio::test(start_paused = true)]
async fn the_panel_refused_while_a_monster_is_here_stops_the_walk_saying_why() {
    let (mut g, run) = Game::start(SessionState::Realm, DARK_CHAMBER).await;
    g.expect("push panel", says("You cannot do that right now!"));
    g.expect("look", room(DARK_CHAMBER));
    g.walk_to(TUNNELS).await;
    let stop = g.walk_narration().await;
    assert_eq!(stop, "Walking to Darkened Tunnels: one step");
    let stop = g.walk_narration().await;
    assert_eq!(
        stop,
        "Stopped walking: `push panel` works only with no monster in Dark Chamber"
    );
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["push panel", "look"]);
}

/// The Dungeon's Old Mineshaft under Newhaven: a chain of rooms too dark to see (light -200).
const MINESHAFT_SOUTH: Key = (1, 2157);
const MINESHAFT_MIDDLE: Key = (1, 2158);
const MINESHAFT_NORTH: Key = (1, 2159);

/// What the game shows after a move into a room too dark to see.
fn dark() -> String {
    says("The room is very dark - you can't see anything")
}

/// The game moved the character behind its party's leader, into a room too dark to see.
fn followed_into_the_dark(dir: &str) -> String {
    format!(
        "\x1b[79D\x1b[K -- Following your Party leader {dir} --\r\n\x1b[79D\x1b[KThe room is very \
         dark - you can't see anything\r\n{PROMPT}"
    )
}

/// C-127: Sasha followed Rocco eight rooms into the Redstone Tunnels, too dark to see, and her
/// belief never left the tunnel mouth (the follow line was nothing to the position, and a dark
/// room tells nothing), so she was taken for left behind and walked off on her own. The game's
/// follow is a move like one she typed: her belief steps along with her leader.
#[tokio::test(start_paused = true)]
async fn a_follower_moved_by_the_game_in_the_dark_keeps_its_place() {
    let (mut g, run) = Game::start(SessionState::Realm, MINESHAFT_SOUTH).await;
    g.output(&followed_into_the_dark("north")).await;
    g.output(&followed_into_the_dark("north")).await;
    let pos = g.position().await;
    assert_eq!(
        (pos.map, pos.room, pos.candidates),
        (Some(1), Some(MINESHAFT_NORTH.1), 1)
    );
    let (_, played) = g.close(run).await;
    assert!(played.is_empty(), "{played:?}");
}

/// A move the player typed that the game answered with the follow line (the leader went the
/// same way at that moment) is one move, not two.
#[tokio::test(start_paused = true)]
async fn a_typed_move_the_game_followed_counts_once() {
    let (mut g, run) = Game::start(SessionState::Realm, MINESHAFT_SOUTH).await;
    g.typed("n").await;
    g.output(&format!("n\r\n{}", followed_into_the_dark("north")))
        .await;
    let pos = g.position().await;
    assert_eq!(
        (pos.map, pos.room, pos.candidates),
        (Some(1), Some(MINESHAFT_MIDDLE.1), 1)
    );
    g.close(run).await;
}

/// C-128: a move refused where the character cannot see means the belief is wrong, and no
/// look here can put it right (Sasha sent `n` from the wrong Redstone Tunnel once a second
/// for two minutes). The walk stops as lost, the position is unknown, nothing walks until a
/// room is shown, and the first one shown places it again.
#[tokio::test(start_paused = true)]
async fn a_move_refused_in_the_dark_ends_the_walk_as_lost() {
    let (mut g, run) = Game::start(SessionState::Realm, MINESHAFT_SOUTH).await;
    g.expect("n", dark());
    g.walk_to(MINESHAFT_MIDDLE).await;
    assert_eq!(
        g.walk_narration().await,
        "Walking to Dungeon, Old Mineshaft: one step"
    );
    assert_eq!(g.walk_narration().await, "Arrived: Dungeon, Old Mineshaft");
    // The belief says the middle of the shaft; the game says otherwise.
    g.expect("s", says("There is no exit in that direction!"));
    g.walk_to(MINESHAFT_SOUTH).await;
    g.walk_narrated("Walking to Dungeon, Old Mineshaft: one step")
        .await;
    assert_eq!(
        g.walk_narration().await,
        "Stopped walking: lost in the dark: `s` from Dungeon, Old Mineshaft (1/2158) was refused"
    );
    let pos = g.position().await;
    assert_eq!((pos.map, pos.room, pos.candidates), (None, None, 0));
    // Shown a room it can see, it is placed again.
    g.output(&room(MINESHAFT_SOUTH)).await;
    let pos = g.position().await;
    assert!(pos.candidates >= 1, "{pos:?}");
    assert_eq!(pos.title.as_deref(), Some("Dungeon, Old Mineshaft"));
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["n", "s"]);
}

/// C-128: "no exit" answers from one believed room are counted over the walks begun again
/// from it, so a walk stopped and started afresh does not look and try once a second for ever.
#[tokio::test(start_paused = true)]
async fn relocations_carry_over_walks_from_one_believed_room() {
    let (mut g, run) = Game::start(SessionState::Realm, VILLAGE_ENTRANCE).await;
    g.expect("w", says("There is no exit in that direction!"));
    g.expect("look", room(VILLAGE_ENTRANCE));
    g.expect("w", says("There is no exit in that direction!"));
    g.walk_to(NARROW_PATH).await;
    let said = g
        .walk_narrated("Stopped walking: no exit `w` twice: lost")
        .await;
    assert!(
        said.contains(&"No exit `w`: looking to relocate".to_owned()),
        "{said:?}"
    );
    // The same walk again from the same room: lost at the first refusal, with no look.
    g.expect("w", says("There is no exit in that direction!"));
    g.walk_to(NARROW_PATH).await;
    let said = g
        .walk_narrated("Stopped walking: no exit `w` twice: lost")
        .await;
    assert!(
        !said.iter().any(|s| s.contains("looking to relocate")),
        "{said:?}"
    );
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["w", "look", "w", "w"]);
}

/// Every position log entry of `kind` the brain sent.
fn traces_of(seen: &[ToGateway], kind: &str) -> Vec<serde_json::Value> {
    seen.iter()
        .filter_map(|m| match m {
            ToGateway::PositionTrace { entry, .. } if entry["kind"] == kind => Some(entry.clone()),
            _ => None,
        })
        .collect()
}

/// C-155: Riley's `s` got no answer (a hold landed in the same round), and the blind cast on her
/// half a minute later ("You are blind!") was read as that move's room, too dark to see. The
/// move is forgotten when its time runs out: she is in the room it went from or the one it led
/// to, and a blind spell landing is no room.
#[tokio::test(start_paused = true)]
async fn a_move_never_answered_is_not_completed_by_a_blind_spell_landing() {
    let (mut g, run) = Game::start(SessionState::Realm, VILLAGE_ENTRANCE).await;
    g.expect("w", says("Your legs are paralyzed!"));
    g.walk_to(NARROW_PATH).await;
    g.walk_narrated("Stopped walking: no answer to `w`").await;
    g.freeze();
    g.output(&says("Short saracen zealot casts blind on you!"))
        .await;
    g.output(&says("You are blind!")).await;
    let pos = g.position().await;
    assert_eq!(
        (pos.room, pos.candidates),
        (Some(VILLAGE_ENTRANCE.1), 2),
        "where it was, or where the move led"
    );
    let (seen, _) = g.close(run).await;
    let rooms = traces_of(&seen, "room");
    assert!(rooms.iter().all(|t| t["move"].is_null()), "{rooms:?}");
    assert_eq!(traces_of(&seen, "unanswered").len(), 1);
    assert!(
        as_ui_sees(&seen)
            .statuses
            .iter()
            .flatten()
            .any(|s| s == "blind"),
        "blind all the same"
    );
}

/// C-155: a blind spell landing with a move in flight is not that move's room; the room that
/// comes after it ("You are blind.") is. With none in flight it moves nothing.
#[tokio::test(start_paused = true)]
async fn a_blind_spell_landing_is_no_room() {
    let (mut g, run) = Game::start(SessionState::Realm, VILLAGE_ENTRANCE).await;
    g.output(&says("You are blind!")).await;
    let pos = g.position().await;
    assert_eq!((pos.room, pos.candidates), (Some(VILLAGE_ENTRANCE.1), 1));
    g.typed("w").await;
    g.output(&says("You are blind!")).await;
    let pos = g.position().await;
    assert_eq!((pos.room, pos.candidates), (Some(VILLAGE_ENTRANCE.1), 1));
    g.output(&says("You are blind.")).await;
    let pos = g.position().await;
    assert_eq!((pos.room, pos.candidates), (Some(NARROW_PATH.1), 1));
    g.close(run).await;
}

/// C-155: in the light, the next room seen after an unanswered move places the character,
/// whether the move went or not.
#[tokio::test(start_paused = true)]
async fn after_an_unanswered_move_the_next_room_seen_places_it() {
    for at in [VILLAGE_ENTRANCE, NARROW_PATH] {
        let (mut g, run) = Game::start(SessionState::Realm, VILLAGE_ENTRANCE).await;
        g.expect("w", says("Your legs are paralyzed!"));
        g.walk_to(NARROW_PATH).await;
        g.walk_narrated("Stopped walking: no answer to `w`").await;
        g.freeze();
        assert_eq!(g.position().await.candidates, 2);
        g.output(&room(at)).await;
        let pos = g.position().await;
        assert_eq!((pos.room, pos.candidates), (Some(at.1), 1));
        g.close(run).await;
    }
}
