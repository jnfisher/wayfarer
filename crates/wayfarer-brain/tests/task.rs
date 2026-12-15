//! Running a loop (docs/brain.md "Running a loop"): `run_loop` on the Newhaven loop of the
//! fixture world (the Arena, the Dungeon Entrance behind its door, the Small Cavern north of
//! that), against the fake gateway of `game/mod.rs`, whose game answers each command from the
//! test's script with texts cut from the `room-walk` and `fight-arena` captures. On a paused
//! clock: waits (the five minutes a stop passed by is left alone) take no time.

mod game;

use std::path::Path;

use game::arena::*;
use game::*;
use wayfarer_brain::{Brain, FixedClock, GIVE_UPS, InstantClock, LEG_PAUSE, LEG_TRIES, Store};
use wayfarer_proto::{BotAction, BotMode, BotState, Stashed};

const NEWHAVEN_LOOP: &str = "1:2140:8:doors:0";
/// North of the Dungeon Entrance: a Lair of cave bears, the stop the tests untick.
const SMALL_CAVERN: Key = (1, 2156);

impl Game {
    async fn run_loop(&self, skip: &[Key]) {
        self.send(ToClient::RunLoop {
            session: ID.into(),
            id: NEWHAVEN_LOOP.into(),
            skip: Some(skip.iter().map(|&k| key(k)).collect()),
        })
        .await;
    }
}

/// A brain attached at `at`, its first re-sync done, ready for `run_loop`: its re-sync's `st`
/// and `look` are answered with full HP and the room.
async fn ready_at(at: Key) -> (Game, Run) {
    let (mut g, run) = Game::start(SessionState::Realm, at).await;
    g.pipelining = true;
    g.idle(Duration::from_secs(20)).await;
    g.expect("st", status(35));
    g.expect("look", room(at));
    (g, run)
}

/// The same, the history and the re-sync's room being the Arena as `arena` shows it (the
/// caller expects the `look`).
async fn ready_with(history: String) -> (Game, Run) {
    // The HP in the history's last prompt (`[HP=29`), else full.
    let hp = history
        .rsplit_once("[HP=")
        .and_then(|(_, rest)| rest.split(|c: char| !c.is_ascii_digit()).next())
        .and_then(|n| n.parse().ok())
        .unwrap_or(35);
    let (mut g, run) = Game::start_with(SessionState::Realm, history).await;
    g.pipelining = true;
    g.idle(Duration::from_secs(20)).await;
    g.expect("st", status(hp));
    (g, run)
}

/// The Dungeon Entrance as the game shows it after `n` from the Arena.
fn dungeon_entrance() -> String {
    room(BEYOND_ARENA)
}

/// The InputLines the brain sent, re-sync included.
fn sent(seen: &[ToGateway]) -> Vec<String> {
    seen.iter()
        .filter_map(|m| match m {
            ToGateway::InputLine { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// From the Village Entrance: to the Arena (three steps, the second and third pipelined), a
/// rat fought there, on to the Dungeon Entrance (its locked door bashed), the Small Cavern
/// passed by (unticked), back to the Arena, then the Dungeon Entrance and the Arena again: no
/// stop waits for a respawn clock.
async fn round_the_loop() -> (Vec<ToGateway>, Vec<String>, Vec<String>) {
    let (mut g, run) = ready_at(VILLAGE_ENTRANCE).await;
    g.expect("w", room(NARROW_PATH));
    g.expect("w", room(NARROW_ROAD));
    g.expect("d", arena(&["large giant rat"], 35));
    g.expect("a rat", line(ENGAGED, 35));
    g.run_loop(&[SMALL_CAVERN]).await;
    g.narrated("Running loop Newhaven: re-syncing").await;
    g.narrated("Loop Newhaven: to stop 1/3 Newhaven, Arena (3 steps)")
        .await;
    g.narrated("Fight: large giant rat").await;
    for hp in [33, 31] {
        g.round("The large giant rat lunges at you!", hp).await;
        g.round("You whap large giant rat for 6 damage!", hp).await;
    }
    // Back to full HP with the kill, so the wait for respawns is no rest.
    g.expect("look", arena(&[], 35));
    g.expect("n", says("The door is closed!"));
    g.expect("bash n", says("You bashed the door open."));
    g.expect("n", dungeon_entrance());
    g.expect("s", arena(&[], 35));
    g.output(&kill(35)).await;
    g.narrated("Stop 1/3 cleared: 1 large giant rat").await;
    g.narrated("Loop Newhaven: to stop 2/3 Dungeon, Entrance (one step, one door)")
        .await;
    g.narrated("Stop 2/3 cleared: nothing there").await;
    g.narrated("Skipping Small Cavern (unticked)").await;
    g.narrated("Loop Newhaven: to stop 1/3 Newhaven, Arena (one step)")
        .await;
    g.narrated("Stop 1/3 cleared: nothing there").await;
    // No respawn clock: on to the Dungeon Entrance at once, and the round goes on.
    g.expect("n", dungeon_entrance());
    g.expect("s", arena(&[], 35));
    g.narrated("Loop Newhaven: to stop 2/3 Dungeon, Entrance (one step, one door)")
        .await;
    g.narrated("Stop 2/3 cleared: nothing there").await;
    g.narrated("Loop Newhaven: to stop 1/3 Newhaven, Arena (one step)")
        .await;
    g.narrated("Stop 1/3 cleared: nothing there").await;
    g.freeze();
    let (seen, played) = g.close(run).await;
    let said = notices(&seen);
    (seen, played, said)
}

/// C-108: blind ("You are blind." in place of each room), the loop goes on: a move that the game
/// did not refuse went, and the map says where; nothing is seen there, so the stop is passed
/// as cleared (John, 2026-11-16: "continue on the loop its on even if blind").
#[tokio::test(start_paused = true)]
async fn a_blind_character_walks_its_loop_on() {
    let (mut g, run) = ready_at(VILLAGE_ENTRANCE).await;
    for dir in ["w", "w", "d"] {
        g.expect(dir, says("You are blind."));
    }
    g.run_loop(&[SMALL_CAVERN]).await;
    g.narrated("Loop Newhaven: to stop 1/3 Newhaven, Arena (3 steps)")
        .await;
    g.narrated("Stop 1/3 cleared: nothing there").await;
    g.narrated("Loop Newhaven: to stop 2/3 Dungeon, Entrance (one step, one door)")
        .await;
    g.freeze();
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "w", "w", "d"]);
    assert_eq!(bot(&seen).state, BotState::Running);
}

/// C-155: Riley's night on the zealots' loop. Blind, her step got no answer (a hold landed in
/// the same round), a blind was cast on her mid-fight, and the loop went on from one room past
/// where she stood, to "no exit" and lost. Now the unanswered step leaves her where she was as
/// far as the bot can tell, and the loop takes that step again when the hold ends.
#[tokio::test(start_paused = true)]
async fn blind_a_step_never_answered_leaves_the_loop_on_the_room_it_stands_in() {
    let (mut g, run) = ready_with(room(NARROW_ROAD)).await;
    g.expect("look", says("You are blind."));
    // The step to the Arena: the hold lands, and nothing says whether it went. It did not.
    g.expect(
        "d",
        format!(
            "{}{}",
            says("Large giant rat casts hold person on you!"),
            says("Your legs are paralyzed!")
        ),
    );
    g.run_loop(&[SMALL_CAVERN]).await;
    g.narrated("Stopped walking: no answer to `d`").await;
    g.expect("a rat", line(ENGAGED, 35));
    g.output(&line("The large giant rat lunges at you!", 33))
        .await;
    g.narrated("Fight: large giant rat").await;
    g.output(&line("Short giant rat casts blind on you!", 33))
        .await;
    g.output(&line("You are blind!", 33)).await;
    // Still in the Narrow Road, above the Arena: held a moment more, then the step again.
    g.expect("d", says("You can't seem to move anywhere!"));
    g.expect("d", says("You are blind."));
    g.output(&kill(35)).await;
    let said = g.narrated("Arrived: Newhaven, Arena").await;
    g.freeze();
    assert!(!said.iter().any(|s| s.contains("lost")), "{said:?}");
    let pos = g.position().await;
    assert_eq!((pos.room, pos.candidates), (Some(ARENA.1), 1));
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "d", "a rat", "d", "d"]);
    assert_eq!(bot(&seen).state, BotState::Running);
}

/// C-155: the same, but the unanswered step did go. Taken again, it is refused ("no exit"),
/// which says it was the other of the two rooms held: the bot is not lost, it is there.
#[tokio::test(start_paused = true)]
async fn blind_a_step_never_answered_that_went_is_found_out_by_the_refusal() {
    let (mut g, run) = ready_with(room(NARROW_ROAD)).await;
    g.expect("look", says("You are blind."));
    g.expect("d", says("Your legs are paralyzed!"));
    g.expect("d", says("There is no exit in that direction!"));
    g.run_loop(&[SMALL_CAVERN]).await;
    let said = g.narrated("Arrived: Newhaven, Arena").await;
    g.freeze();
    assert!(!said.iter().any(|s| s.contains("lost")), "{said:?}");
    let pos = g.position().await;
    assert_eq!((pos.room, pos.candidates), (Some(ARENA.1), 1));
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "d", "d"]);
}

/// C-155 with C-156's vote: a loop's leg begun again after an unanswered step goes from the room
/// the step was sent from, though the room it leads to has the lower number.
#[tokio::test(start_paused = true)]
async fn blind_the_leg_after_an_unanswered_step_goes_from_where_it_was() {
    let clock = FixedClock(std::time::UNIX_EPOCH + Duration::from_secs(T0));
    let brain = Brain::new(world(), std::sync::Arc::new(clock), None)
        .with_settings(test_settings(""))
        .with_store(Store::in_memory().unwrap());
    let (mut g, run) = Game::start_brain(SessionState::Realm, arena(&[], 35), brain).await;
    g.pipelining = true;
    g.idle(Duration::from_secs(20)).await;
    g.send(ToClient::SaveLoop {
        session: ID.into(),
        name: "Gate".into(),
        base: None,
        stops: vec![key(VILLAGE_ENTRANCE)],
    })
    .await;
    g.expect("st", status(35));
    g.expect("look", says("You are blind."));
    // Pipelined: the hold takes both.
    g.expect("u", says("Your legs are paralyzed!"));
    g.expect("e", PROMPT);
    g.send(ToClient::RunLoop {
        session: ID.into(),
        id: "custom:gate".into(),
        skip: None,
    })
    .await;
    g.until(|m| match m {
        ToGateway::Warning { text, .. } | ToGateway::Notice { text, .. } => {
            text.starts_with("Stopped walking").then_some(())
        }
        _ => None,
    })
    .await;
    g.freeze();
    let before = g.seen.len();
    let next = g
        .until(|m| match m {
            ToGateway::InputLine { text, .. } if is_direction(text) => Some(text.clone()),
            _ => None,
        })
        .await;
    assert_eq!(next, "u", "{:?}", notices(&g.seen[before..]));
    g.close(run).await;
}

/// C-108: blind with a fight going on in the room (a party mate's blow heard), the loop does not
/// walk away from it: the bot stays (John, 2026-11-16, Penny and Lexi blinded together by a
/// nanati's bubble of darkness), and attacks the monster it heard named, which goes blind
/// (C-154).
#[tokio::test(start_paused = true)]
async fn blind_with_a_fight_in_the_room_it_stays() {
    // In the Arena, its first stop, blind from the start; a party mate's blow is heard there.
    let (mut g, run) = ready_with(arena(&[], 35)).await;
    g.expect("look", says("You are blind."));
    g.output(&line("Rocco smashes large giant rat for 6 damage!", 35))
        .await;
    g.expect("a rat", says(ENGAGED));
    g.run_loop(&[SMALL_CAVERN]).await;
    g.narrated("Running loop Newhaven: re-syncing").await;
    g.narrated("Fight: large giant rat").await;
    g.idle(Duration::from_secs(5)).await;
    g.freeze();
    let (_, played) = g.close(run).await;
    // No `n` on to the next stop while the fight goes on.
    assert_eq!(played, ["st", "look", "a rat"]);
}

#[tokio::test(start_paused = true)]
async fn the_maps_stop_while_the_bot_walks_a_loop_drops_the_loop() {
    // The map's stop sends `walk_stop`: as ■, the loop is dropped and the bot plays where the
    // leg stopped (it ended only the leg once, and the bot took the next at once).
    let (mut g, run) = ready_at(VILLAGE_ENTRANCE).await;
    g.expect("w", room(NARROW_PATH));
    g.expect("w", room(NARROW_ROAD));
    g.run_loop(&[SMALL_CAVERN]).await;
    g.narrated("Loop Newhaven: to stop 1/3 Newhaven, Arena (3 steps)")
        .await;
    g.send(ToClient::WalkStop { session: ID.into() }).await;
    g.idle(Duration::from_secs(120)).await;
    let (seen, played) = g.close(run).await;
    // Nothing after the moves in flight: the third step (`d`) and the stops never came.
    assert!(!played.iter().any(|c| c == "d"), "{played:?}");
    let b = bot(&seen);
    assert_eq!((b.state, b.task), (BotState::Running, None));
}

#[tokio::test(start_paused = true)]
async fn run_walks_to_the_nearest_stop_fights_moves_on_skips_and_waits() {
    let (seen, played, said) = round_the_loop().await;
    // After the re-sync's `st` and `look`.
    assert_eq!(
        played,
        [
            "st", "look", "w", "w", "d", "a rat", "look", "n", "bash n", "n", "s", "n", "s"
        ]
    );
    // One attack, and nothing at all sent while engaged.
    let lines = sent(&seen);
    assert_eq!(lines.iter().filter(|l| l.starts_with("a ")).count(), 1);
    let engaged = lines.iter().position(|l| l == "a rat").unwrap();
    assert_eq!(lines[engaged + 1], "look", "{lines:?}");
    // Never to the unticked Small Cavern.
    assert!(!said.iter().any(|s| s.contains("to stop 3/3")), "{said:?}");
    let b = bot(&seen);
    assert_eq!((b.state, b.mode), (BotState::Running, BotMode::Task));
    let task = b.task.expect("the loop on the snapshot");
    assert_eq!(
        (task.loop_id.as_str(), task.loop_name.as_str(), task.stop),
        (NEWHAVEN_LOOP, "Newhaven", 1)
    );
    assert_eq!(task.stops, [ARENA, BEYOND_ARENA, SMALL_CAVERN].map(key));
    assert_eq!(task.skip, [key(SMALL_CAVERN)]);
}

#[tokio::test(start_paused = true)]
async fn the_same_game_gives_the_same_commands() {
    let (_, played_a, said_a) = round_the_loop().await;
    let (_, played_b, said_b) = round_the_loop().await;
    assert_eq!((played_a, said_a), (played_b, said_b));
}

#[tokio::test(start_paused = true)]
async fn moves_along_a_known_route_are_pipelined_two_at_a_time() {
    let (mut g, run) = ready_at(VILLAGE_ENTRANCE).await;
    g.expect("w", room(NARROW_PATH));
    g.expect("w", room(NARROW_ROAD));
    g.expect("d", arena(&[], 35));
    g.run_loop(&[SMALL_CAVERN]).await;
    g.narrated("Stop 1/3 cleared: nothing there").await;
    // The second `w` went while the first was in flight, and `d` while the second was.
    assert_eq!(g.ahead, ["w", "d"]);
    g.expect("n", says("The door is closed!"));
    g.expect("bash n", says("You bashed the door open."));
    g.expect("n", dungeon_entrance());
    g.narrated("Stop 2/3 cleared: nothing there").await;
    // A door on the way: nothing goes ahead of it.
    assert_eq!(g.ahead, ["w", "d"]);
    g.expect("s", arena(&[], 35));
    g.narrated("Stop 1/3 cleared: nothing there").await;
    g.freeze();
    g.close(run).await;
}

#[tokio::test(start_paused = true)]
async fn two_rooms_in_one_chunk_confirm_both_pipelined_moves() {
    // Seen live: the game answered both `w`s before the brain read either, and both rooms came
    // in one chunk. Each move is confirmed by its own room, not by where the belief ended up.
    let (mut g, run) = ready_at(VILLAGE_ENTRANCE).await;
    g.expect(
        "w",
        format!("{}w\r\n{}", room(NARROW_PATH), room(NARROW_ROAD)),
    );
    g.expect("w", NOTHING);
    g.expect("d", arena(&[], 35));
    g.run_loop(&[SMALL_CAVERN]).await;
    let said = g.narrated("Stop 1/3 cleared: nothing there").await;
    assert!(!said.iter().any(|s| s.starts_with("Replanned")), "{said:?}");
    assert_eq!(g.ahead, ["w", "d"]);
    g.expect("n", says("The door is closed!"));
    g.expect("bash n", says("You bashed the door open."));
    g.expect("n", dungeon_entrance());
    g.expect("s", arena(&[], 35));
    g.narrated("Stop 1/3 cleared: nothing there").await;
    g.freeze();
    g.close(run).await;
}

#[tokio::test(start_paused = true)]
async fn a_room_that_disagrees_voids_the_move_ahead_and_the_walk_replans() {
    // The brain believes it is at the Village Entrance; the first `w` shows the Narrow Road
    // (it was on the Narrow Path). The second `w`, already gone, is refused there.
    let (mut g, run) = ready_at(VILLAGE_ENTRANCE).await;
    g.expect("w", room(NARROW_ROAD));
    g.expect("w", says("There is no exit in that direction!"));
    g.expect("d", arena(&[], 35));
    g.run_loop(&[SMALL_CAVERN]).await;
    let said = g.narrated("Stop 1/3 cleared: nothing there").await;
    assert!(
        said.iter()
            .any(|s| s == "Replanned (a move went ahead of a wrong step): one step"),
        "{said:?}"
    );
    // Nothing went ahead after the wrong room: the `d` waited for the replan.
    assert_eq!(g.ahead, ["w"]);
    g.expect("n", says("The door is closed!"));
    g.expect("bash n", says("You bashed the door open."));
    g.expect("n", dungeon_entrance());
    g.expect("s", arena(&[], 35));
    g.narrated("Stop 1/3 cleared: nothing there").await;
    g.freeze();
    let (_, played) = g.close(run).await;
    assert_eq!(&played[..5], ["st", "look", "w", "w", "d"]);
}

#[tokio::test(start_paused = true)]
async fn combat_on_the_way_stops_the_leg_after_the_moves_in_flight_and_fight_takes_over() {
    let (mut g, run) = ready_at(VILLAGE_ENTRANCE).await;
    let path = room(NARROW_PATH);
    let cut = path.rfind(PROMPT).unwrap();
    g.expect(
        "w",
        format!("{}\x1b[1;31m*Combat Engaged*\r\n{PROMPT}", &path[..cut]),
    );
    // Already gone when the fight began: answered, and nothing goes after it.
    g.expect("w", room(NARROW_ROAD));
    g.run_loop(&[SMALL_CAVERN]).await;
    g.narrated("Stopped walking: combat started").await;
    g.idle(Duration::from_secs(8)).await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "w", "w"]);
    assert_eq!(bot(&seen).mode, BotMode::Fight);
}

#[tokio::test(start_paused = true)]
async fn a_hostile_monster_on_the_way_stops_the_leg_and_the_loop_goes_on_after_the_fight() {
    // From the Dungeon Entrance the nearest stop is itself; then the Arena, whose rat Fight
    // takes, then back to the loop.
    let (mut g, run) = ready_at(NARROW_ROAD).await;
    g.expect("d", arena(&["large giant rat"], 35));
    g.expect("a rat", line(ENGAGED, 35));
    g.run_loop(&[SMALL_CAVERN]).await;
    g.narrated("Fight: large giant rat").await;
    g.round("The large giant rat lunges at you!", 33).await;
    g.expect("look", arena(&[], 35));
    g.expect("n", says("The door is closed!"));
    g.expect("bash n", says("You bashed the door open."));
    g.expect("n", dungeon_entrance());
    g.output(&kill(35)).await;
    g.narrated("Stop 1/3 cleared: 1 large giant rat").await;
    g.narrated("Stop 2/3 cleared: nothing there").await;
    g.expect("s", arena(&[], 35));
    g.narrated("Loop Newhaven: to stop 1/3 Newhaven, Arena (one step)")
        .await;
    g.narrated("Stop 1/3 cleared: nothing there").await;
    g.freeze();
    g.close(run).await;
}

/// The Narrow Path with a rat in it that has not attacked.
fn path_with_rat() -> String {
    let path = room(NARROW_PATH);
    let at = path.find("\x1b[0;32mObvious exits").unwrap();
    format!(
        "{}\x1b[0;35mAlso here: \x1b[1;35mlarge giant rat\x1b[0m\x1b[0;35m.\r\n{}",
        &path[..at],
        &path[at..]
    )
}

#[tokio::test(start_paused = true)]
async fn a_monster_a_pipelined_move_walked_past_is_walked_back_to() {
    // Faye on the live rig (2026-10-26): the move ahead had gone when the room it left showed
    // bandits, and the loop went on without them. The leg stops, and the next goes back first.
    let (mut g, run) = ready_at(VILLAGE_ENTRANCE).await;
    g.expect("w", path_with_rat());
    // The move ahead, gone already.
    g.expect("w", room(NARROW_ROAD));
    g.expect("e", path_with_rat());
    g.expect("a rat", line(ENGAGED, 35));
    g.run_loop(&[SMALL_CAVERN]).await;
    g.narrated("Loop Newhaven: back to Newhaven, Narrow Path (a monster there)")
        .await;
    g.narrated("Fight: large giant rat").await;
    g.round("The large giant rat lunges at you!", 35).await;
    g.freeze();
    let (_, played) = g.close(run).await;
    assert_eq!(&played[2..], ["w", "w", "e", "a rat"]);
}

#[tokio::test(start_paused = true)]
async fn pause_on_the_way_and_resume_goes_on_to_the_same_stop() {
    let (mut g, run) = ready_at(VILLAGE_ENTRANCE).await;
    g.expect("w", room(NARROW_PATH));
    g.expect("w", room(NARROW_ROAD));
    g.run_loop(&[SMALL_CAVERN]).await;
    g.narrated("Loop Newhaven: to stop 1/3 Newhaven, Arena (3 steps)")
        .await;
    g.bot(BotAction::Pause).await;
    g.narrated("Paused: asked to pause").await;
    g.idle(Duration::from_secs(30)).await;
    assert_eq!(g.played, ["st", "look", "w", "w"]);
    // Resume re-syncs, then walks on to the same stop.
    g.expect("st", status(35));
    g.expect("look", room(NARROW_ROAD));
    g.expect("d", arena(&[], 35));
    g.bot(BotAction::Resume).await;
    g.narrated("Resuming: re-syncing").await;
    g.narrated("Loop Newhaven: to stop 1/3 Newhaven, Arena (one step)")
        .await;
    g.narrated("Stop 1/3 cleared: nothing there").await;
    g.expect("n", says("The door is closed!"));
    g.expect("bash n", says("You bashed the door open."));
    g.expect("n", dungeon_entrance());
    g.expect("s", arena(&[], 35));
    g.narrated("Stop 1/3 cleared: nothing there").await;
    g.freeze();
    let (seen, _) = g.close(run).await;
    assert_eq!(bot(&seen).state, BotState::Running);
}

#[tokio::test(start_paused = true)]
async fn unticking_the_stop_it_walks_to_turns_it_round() {
    // On the way from the Arena to the Dungeon Entrance, the Dungeon Entrance is unticked: the
    // leg ends after the move in flight and the bot waits in the Arena, the only stop left.
    let (mut g, run) = ready_with(arena(&[], 35)).await;
    g.expect("look", arena(&[], 35));
    g.expect("n", says("The door is closed!"));
    g.run_loop(&[SMALL_CAVERN]).await;
    g.narrated("Loop Newhaven: to stop 2/3 Dungeon, Entrance (one step, one door)")
        .await;
    // Unticked while the `n` is in flight: the door it meets is left shut.
    g.run_loop(&[SMALL_CAVERN, BEYOND_ARENA]).await;
    g.narrated("Loop Newhaven: passing by Dungeon, Entrance, Small Cavern")
        .await;
    g.narrated("Waiting for respawns in Newhaven, Arena").await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "n"]);
    let task = bot(&seen).task.unwrap();
    assert_eq!(task.skip, [key(BEYOND_ARENA), key(SMALL_CAVERN)]);
}

#[tokio::test(start_paused = true)]
async fn stop_drops_the_loop_and_the_bot_plays_where_it_is() {
    let (mut g, run) = ready_at(VILLAGE_ENTRANCE).await;
    g.expect("w", room(NARROW_PATH));
    g.expect("w", room(NARROW_ROAD));
    g.run_loop(&[SMALL_CAVERN]).await;
    g.narrated("Loop Newhaven: to stop 1/3 Newhaven, Arena (3 steps)")
        .await;
    g.bot(BotAction::Stop).await;
    g.narrated("Stopped loop Newhaven: playing here").await;
    g.idle(Duration::from_secs(30)).await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "w", "w"]);
    let b = bot(&seen);
    assert_eq!((b.state, b.task), (BotState::Running, None));
}

fn brain_on(path: &Path) -> Brain {
    let (store, _) = Store::open(path).unwrap();
    let clock = InstantClock::new(std::time::UNIX_EPOCH + Duration::from_secs(T0));
    Brain::new(world(), Arc::new(clock), None).with_store(store)
}

#[tokio::test(start_paused = true)]
async fn a_restarted_brain_goes_on_with_the_loop_at_the_same_stop() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");

    // The first brain: in the Arena, cleared, and gone as the walk to the Dungeon Entrance
    // starts (its `n` never answered).
    let (mut g, run) =
        Game::start_brain(SessionState::Realm, arena(&[], 35), brain_on(&path)).await;
    g.until(|m| matches!(m, ToGateway::MapView { .. }).then_some(()))
        .await;
    g.idle(Duration::from_secs(20)).await;
    g.expect("st", status(35));
    g.expect("look", arena(&[], 35));
    g.expect("n", PROMPT);
    g.run_loop(&[SMALL_CAVERN]).await;
    g.narrated("Loop Newhaven: to stop 2/3 Dungeon, Entrance (one step, one door)")
        .await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "n"]);
    let saved = Store::open(&path).unwrap().0.bot(ID).unwrap().unwrap();
    assert_eq!(
        (saved.loop_id.as_deref(), saved.stop_index, saved.skip),
        (Some(NEWHAVEN_LOOP), 1, vec![2])
    );

    // The second brain, the character still in the Arena: the loop goes on to stop 2.
    let (mut g, run) =
        Game::start_brain(SessionState::Realm, arena(&[], 35), brain_on(&path)).await;
    g.pipelining = true;
    g.expect("n", dungeon_entrance());
    g.expect("s", arena(&[], 35));
    g.narrated("Loop Newhaven: to stop 2/3 Dungeon, Entrance (one step, one door)")
        .await;
    g.narrated("Stop 2/3 cleared: nothing there").await;
    g.narrated("Stop 1/3 cleared: nothing there").await;
    g.freeze();
    let (seen, played) = g.close(run).await;
    assert!(
        notices(&seen)
            .iter()
            .any(|s| s == "Resumed: running loop Newhaven at stop 2/3 (brain restarted)"),
        "{:?}",
        notices(&seen)
    );
    assert_eq!(played, ["n", "s"]);
}

#[tokio::test(start_paused = true)]
async fn with_hp_short_it_rests_before_waiting_for_respawns() {
    // 29 of 35 is 83%: not low enough for Recover by itself (60%), short of the 85% a rest reaches.
    let (mut g, run) = ready_with(arena(&[], 29)).await;
    g.expect("look", arena(&[], 29));
    g.expect("u", at_hp(&room(NARROW_ROAD), 29));
    g.expect("rest", format!("You are now resting.\r\n{}", resting(29)));
    g.run_loop(&[BEYOND_ARENA, SMALL_CAVERN]).await;
    g.narrated("Waiting for respawns: resting first").await;
    g.narrated("Recover: resting to 85% in Newhaven, Narrow Road")
        .await;
    g.idle(Duration::from_secs(20)).await;
    g.expect("d", arena(&[], 31));
    g.output(&resting(31)).await;
    g.narrated("Recover: rested; walking back to Newhaven, Arena")
        .await;
    g.narrated("Waiting for respawns in Newhaven, Arena").await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u", "rest", "d"]);
}

#[tokio::test(start_paused = true)]
async fn a_stop_it_cannot_get_to_is_passed_by_after_three_legs() {
    // Each `n` toward the Dungeon Entrance is refused: three legs, then the stop is passed by
    // this time round and the bot waits in the Arena.
    let (mut g, run) = ready_with(arena(&[], 35)).await;
    g.expect("look", arena(&[], 35));
    for _ in 0..3 {
        g.expect("n", says("You may not enter that room while in combat."));
    }
    g.run_loop(&[SMALL_CAVERN]).await;
    let said = g.narrated("Waiting for respawns: next in 1 m").await;
    assert!(
        said.iter().any(|s| s
            == "Stop 2/3 Dungeon, Entrance: could not get there; passing it by this time round"),
        "{said:?}"
    );
    // The leg's narration is said once (it does not change); the walker's, each time.
    let legs = said
        .iter()
        .filter(|s| s.starts_with("Walking to Dungeon, Entrance"))
        .count();
    assert_eq!(legs, 3, "{said:?}");
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "n", "n", "n"]);
}

#[tokio::test(start_paused = true)]
async fn a_leg_that_fails_is_tried_again_only_after_a_pause() {
    // C-053: a walk that keeps failing at once must not flood the game. Three refused legs
    // to the Dungeon Entrance take two pauses at least, each said.
    let (mut g, run) = ready_with(arena(&[], 35)).await;
    g.expect("look", arena(&[], 35));
    for _ in 0..3 {
        g.expect("n", says("You may not enter that room while in combat."));
    }
    let started = tokio::time::Instant::now();
    g.run_loop(&[SMALL_CAVERN]).await;
    let said = g.narrated("Waiting for respawns: next in 1 m").await;
    let took = started.elapsed();
    assert!(took >= 2 * LEG_PAUSE, "{took:?}");
    assert!(
        said.iter()
            .any(|s| s == "Loop Newhaven: did not get to stop 2/3; trying again in a moment"),
        "{said:?}"
    );
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "n", "n", "n"]);
}

#[tokio::test(start_paused = true)]
async fn three_stops_passed_by_in_a_row_bring_one_look_and_the_loop_goes_on() {
    // The Arena the only ticked stop, every `d` toward it refused: three legs, then it is
    // passed by for five minutes. After three give-ups in a row the bot does not stop (C-156):
    // it looks, once, to place itself afresh, says so as a warning, and goes on round.
    let (mut g, run) = ready_at(NARROW_ROAD).await;
    let tries = (LEG_TRIES * GIVE_UPS) as usize;
    for _ in 0..tries {
        g.expect("d", says("You may not enter that room while in combat."));
    }
    g.expect("look", room(NARROW_ROAD));
    g.expect("d", arena(&[], 35));
    g.run_loop(&[BEYOND_ARENA, SMALL_CAVERN]).await;
    let started = tokio::time::Instant::now();
    let said = g.narrated("Waiting for respawns: next in 5 m").await;
    assert!(
        said.iter()
            .any(|s| s
                == "Stop 1/3 Newhaven, Arena: could not get there; passing it by this time round"),
        "{said:?}"
    );
    let why = "Loop Newhaven: 3 stops passed by in a row; looking to check where it is";
    g.narrated(why).await;
    let took = started.elapsed();
    assert!(took >= Duration::from_secs(2 * 5 * 60), "{took:?}");
    g.narrated("Stop 1/3 cleared: nothing there").await;
    g.idle(Duration::from_secs(30 * 60)).await;
    let (seen, played) = g.close(run).await;
    let mut want = vec!["d"; tries];
    want.extend(["look", "d"]);
    assert_eq!(played[2..], want);
    let warned = seen
        .iter()
        .filter(|m| matches!(m, ToGateway::Warning { text, .. } if text == why))
        .count();
    assert_eq!(warned, 1, "{:?}", notices(&seen));
    // The look places it afresh (C-085), as the re-sync's does.
    let afresh = seen
        .iter()
        .filter(|m| {
            matches!(m, ToGateway::PositionTrace { entry, .. }
                if entry["kind"] == "afresh" && entry["why"] == "stops passed by")
        })
        .count();
    assert_eq!(afresh, 1);
    assert_still_on(&seen);
}

#[tokio::test(start_paused = true)]
async fn stops_it_cannot_reach_are_passed_by_each_round_without_giving_up() {
    // The Arena's door north will not bash open: the Dungeon Entrance and the Small Cavern
    // behind it are passed by, said once, and the Arena goes round on its own. No give-up.
    let (mut g, run) = ready_with(arena(&[], 35)).await;
    g.expect("look", arena(&[], 35));
    g.expect("n", says("The door is closed!"));
    for _ in 0..arena_door_bashes(true) {
        g.expect("bash n", says("Your attempts to bash through fail!"));
    }
    g.run_loop(&[]).await;
    let skipping = "Skipping 2 stops it cannot reach this round: the door north of Newhaven, \
                    Arena would not open";
    let said = g.narrated("Waiting for respawns in Newhaven, Arena").await;
    assert!(said.iter().any(|s| s == skipping), "{said:?}");
    // Round two: a rat comes in, is fought and killed; the stops behind the door are passed by
    // again without a word.
    g.expect("a rat", line(ENGAGED, 35));
    g.expect("look", arena(&[], 35));
    g.output(&arena(&["large giant rat"], 35)).await;
    g.narrated("Fight: large giant rat").await;
    g.output(&kill(35)).await;
    let said = g.narrated("Waiting for respawns in Newhaven, Arena").await;
    assert!(
        said.iter()
            .any(|s| s == "Stop 1/3 cleared: 1 large giant rat"),
        "{said:?}"
    );
    assert!(
        !said.iter().any(|s| s.starts_with("Skipping 2")),
        "{said:?}"
    );
    // Under BLOCKED_FOR: after it, the door is tried again (C-091).
    g.idle(Duration::from_secs(5 * 60)).await;
    let (seen, played) = g.close(run).await;
    let bashes = arena_door_bashes(true) as usize;
    assert_eq!(played[2], "n");
    assert!(
        played[3..3 + bashes].iter().all(|l| l == "bash n"),
        "{played:?}"
    );
    assert_eq!(bot(&seen).state, BotState::Running);
    assert!(!notices(&seen).iter().any(|s| s.starts_with("Stopped:")));
}

#[tokio::test(start_paused = true)]
async fn with_no_stop_in_reach_the_bot_stays_on_and_tries_again() {
    // The Arena unticked; the door to the other two will not bash open. The bot stays on and
    // waits (C-156), and when the door is taken again (BLOCKED_FOR) it tries it.
    let (mut g, run) = ready_with(arena(&[], 35)).await;
    g.expect("look", arena(&[], 35));
    g.expect("n", says("The door is closed!"));
    for _ in 0..arena_door_bashes(true) {
        g.expect("bash n", says("Your attempts to bash through fail!"));
    }
    g.run_loop(&[ARENA]).await;
    let why = "Loop Newhaven: no stop can be reached from here: the door north of Newhaven, \
               Arena would not open; waiting";
    g.narrated(why).await;
    let started = tokio::time::Instant::now();
    g.narrated("Loop Newhaven: to stop 3/3 Small Cavern (2 steps, one door)")
        .await;
    g.freeze();
    let took = started.elapsed();
    assert!(
        took >= Duration::from_secs(9 * 60) && took <= Duration::from_secs(12 * 60),
        "{took:?}"
    );
    let (seen, _) = g.close(run).await;
    assert_still_on(&seen);
}

/// Still running its loop, and never said it stopped.
fn assert_still_on(seen: &[ToGateway]) {
    let b = bot(seen);
    assert_eq!(b.state, BotState::Running);
    assert!(b.task.is_some(), "the loop is kept");
    let said = notices(seen);
    assert!(!said.iter().any(|s| s.starts_with("Stopped:")), "{said:?}");
}

// The Plaster Hallway of Riley's loop (C-156): nine rooms of that name show "north, south",
// and only 12:2154 has a way to the loop's stops.
const HALL_NORTH: Key = (12, 2153);
const HALL: Key = (12, 2154);
const HALL_SOUTH: Key = (12, 2155);
const HALL_WEST: Key = (12, 2156);
/// A room on the far side of the Iron Door, and its neighbour, one of the nine look-alikes.
const BEHIND_DOOR: Key = (12, 2124);
const LOOK_ALIKE: Key = (12, 2129);

/// The loop of `stops` in the Plaster Hallway, run from `HALL_NORTH`, where the belief is sure,
/// while the character is in `really`: the re-sync's `look` shows that room, and the game
/// walks the map from it.
async fn in_the_hallway(stops: &[Key], really: Key) -> (Game, Run) {
    let (mut g, run) = Game::start(SessionState::Realm, HALL_NORTH).await;
    g.pipelining = true;
    g.idle(Duration::from_secs(20)).await;
    g.send(ToClient::SaveLoop {
        session: ID.into(),
        name: "Hall".into(),
        base: None,
        stops: stops.iter().map(|&k| key(k)).collect(),
    })
    .await;
    g.expect("st", status(35));
    g.expect("look", room(really));
    g.map_at = Some(really);
    g.send(ToClient::RunLoop {
        session: ID.into(),
        id: "custom:hall".into(),
        skip: None,
    })
    .await;
    g.narrated("Running loop Hall: re-syncing").await;
    (g, run)
}

#[tokio::test(start_paused = true)]
async fn unsure_of_its_room_the_bot_walks_and_the_loop_goes_on() {
    // Riley's case: the lowest-numbered of the nine rooms has no way to any stop.
    let (mut g, run) = in_the_hallway(&[HALL_WEST, HALL_SOUTH], HALL).await;
    let said = g.narrated("Stop 1/2 cleared: nothing there").await;
    assert!(
        !said
            .iter()
            .any(|s| s.contains("cannot reach") || s.contains("can be reached")),
        "{said:?}"
    );
    assert!(
        said.iter()
            .any(|s| s.contains("unsure which of 9 rooms this is")),
        "{said:?}"
    );
    g.freeze();
    let (seen, played) = g.close(run).await;
    assert_eq!(played[2..4], ["s", "sw"]);
    assert_still_on(&seen);
}

#[tokio::test(start_paused = true)]
async fn unsure_whether_it_is_at_its_only_stop_the_bot_walks_to_find_out() {
    // The one stop is one of the nine rooms: no walk leads to it from any of the others, and
    // standing still would never tell which room this is.
    let (mut g, run) = in_the_hallway(&[HALL], HALL).await;
    g.narrated("Stop 1/1 cleared: nothing there").await;
    g.freeze();
    let (seen, played) = g.close(run).await;
    // One step tells, and one leads back.
    assert_eq!(played.len(), 4, "{played:?}");
    assert_still_on(&seen);
}

#[tokio::test(start_paused = true)]
async fn behind_a_keyed_door_it_waits_fights_and_goes_once_it_has_the_key() {
    let (mut g, run) = in_the_hallway(&[HALL_WEST, HALL_SOUTH], BEHIND_DOOR).await;
    let waiting = |s: &String| s.starts_with("Loop Hall: no stop can be reached from here: ");
    let why = g
        .until(|m| match m {
            ToGateway::Warning { text, .. } if waiting(text) => Some(text.clone()),
            _ => None,
        })
        .await;
    assert!(why.ends_with("; waiting"), "{why}");
    g.idle(Duration::from_secs(10 * 60)).await;
    // A monster that walks in and attacks is fought.
    g.expect("a rat", line(ENGAGED, 35));
    g.output(&line("The large giant rat lunges at you!", 33))
        .await;
    g.narrated("Fight: large giant rat").await;
    g.expect("look", room(BEHIND_DOOR));
    g.output(&kill(35)).await;
    g.idle(Duration::from_secs(30 * 60)).await;
    // The key in hand, it goes at once.
    let got = tokio::time::Instant::now();
    g.freeze();
    g.output(&says("You have the following keys:  stone hand."))
        .await;
    g.until(|m| match m {
        ToGateway::Notice { text, .. } if text.starts_with("Loop Hall: to stop ") => Some(()),
        _ => None,
    })
    .await;
    assert!(
        got.elapsed() < Duration::from_secs(5),
        "{:?}",
        got.elapsed()
    );
    let (seen, played) = g.close(run).await;
    // Nothing walked before it, and the reason said once, the fight between.
    assert_eq!(played[2..], ["a rat", "look"]);
    assert_eq!(notices(&seen).iter().filter(|s| waiting(s)).count(), 1);
    assert_still_on(&seen);
}

#[tokio::test(start_paused = true)]
async fn in_a_look_alike_with_no_way_to_a_stop_it_walks_then_waits() {
    // Really on the far side of the Iron Door: the walk narrows the belief to there, and only
    // then is no stop in reach.
    let (mut g, run) = in_the_hallway(&[HALL_WEST, HALL_SOUTH], LOOK_ALIKE).await;
    g.until(|m| match m {
        ToGateway::Warning { text, .. } if text.contains("no stop can be reached") => Some(()),
        _ => None,
    })
    .await;
    g.idle(Duration::from_secs(30 * 60)).await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played[2..], ["s"]);
    assert_still_on(&seen);
}

#[tokio::test(start_paused = true)]
async fn the_only_stop_ready_is_stepped_out_of_and_back_into() {
    // The Arena and the Small Cavern unticked: the Dungeon Entrance, a Lair, is the loop's one
    // stop. Cleared, it steps out (to the Arena, which is no Lair) and back in, so a lair that
    // spawns when a player enters brings its monster, instead of waiting in the room.
    let (mut g, run) = ready_at(BEYOND_ARENA).await;
    g.expect("s", arena(&[], 35));
    g.expect("n", dungeon_entrance());
    g.run_loop(&[ARENA, SMALL_CAVERN]).await;
    g.narrated("Stop 2/3 cleared: nothing there").await;
    g.narrated("Loop Newhaven: stepping out of Dungeon, Entrance and back in")
        .await;
    g.narrated("Loop Newhaven: to stop 2/3 Dungeon, Entrance (one step, one door)")
        .await;
    g.narrated("Stop 2/3 cleared: nothing there").await;
    g.freeze();
    let (seen, played) = g.close(run).await;
    assert_eq!(played[2..], ["s", "n"]);
    assert_eq!(bot(&seen).state, BotState::Running);
}

#[tokio::test(start_paused = true)]
async fn an_arena_is_waited_in_not_stepped_out_of() {
    // The Arena is the one stop ticked: monsters come back there at once.
    let (mut g, run) = ready_with(arena(&[], 35)).await;
    g.expect("look", arena(&[], 35));
    g.run_loop(&[BEYOND_ARENA, SMALL_CAVERN]).await;
    g.narrated("Stop 1/3 cleared: nothing there").await;
    g.narrated("Waiting for respawns in Newhaven, Arena").await;
    g.idle(Duration::from_secs(60)).await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look"]);
}

const STASH_COINS: &str =
    "12 silver nobles, 7 gold crowns, 30 copper farthings, 2 platinum pieces, 1 runic coin, torch";

/// The game's answer to `i`, carrying `list`.
fn carrying(list: &str) -> String {
    line(&format!("You are carrying {list}"), 35)
}

/// A loop started in the Arena, its first stop, with the coins of `carrying` (an `i` line's
/// list) on the character, and the settings of `text`.
/// The coins the run's stashes hid, as the stats tab asks for them (C-097).
async fn stashed(g: &mut Game) -> Vec<Stashed> {
    g.send(ToClient::StatsRequest { session: ID.into() }).await;
    g.until(|m| match m {
        ToGateway::Stats { stashed, .. } => Some(stashed.clone()),
        _ => None,
    })
    .await
}

async fn stashing(carrying: &str, text: &str) -> (Game, Run) {
    let clock = FixedClock(std::time::UNIX_EPOCH + Duration::from_secs(T0));
    let brain = Brain::new(world(), Arc::new(clock), None).with_settings(test_settings(text));
    let (mut g, run) = Game::start_brain(SessionState::Realm, room(ARENA), brain).await;
    g.pipelining = true;
    g.idle(Duration::from_secs(20)).await;
    g.output(&line(&format!("You are carrying {carrying}"), 35))
        .await;
    g.expect("st", status(35));
    g.expect("look", arena(&[], 35));
    (g, run)
}

/// C-092: at the loop's first stop the silver, gold and copper carried are hidden there, one
/// `hide` each, and `i` reads the coins again; platinum and runic stay carried.
#[tokio::test(start_paused = true)]
async fn at_the_loops_first_stop_the_silver_gold_and_copper_are_hidden() {
    let (mut g, run) = stashing(STASH_COINS, "").await;
    g.expect("i", carrying(STASH_COINS));
    g.expect("hide 12 silver", line("You hid 12 silver nobles.", 35));
    g.expect("hide 7 gold", line("You hid 7 gold crowns.", 35));
    g.expect("hide 30 copper", line("You hid 30 copper farthings.", 35));
    g.expect("i", carrying("2 platinum pieces, 1 runic coin, torch"));
    g.run_loop(&[]).await;
    g.narrated("Stash: hiding 12 silver in Newhaven, Arena (1/2150)")
        .await;
    g.narrated("Stash: hiding 30 copper in Newhaven, Arena (1/2150)")
        .await;
    g.narrated("Stash: done").await;
    g.freeze();
    // C-097: what the game said was hidden, in the stop, for the stats tab.
    assert_eq!(
        stashed(&mut g).await,
        [Stashed {
            room: "1:2150".into(),
            gold: 7,
            silver: 12,
            copper: 30
        }]
    );
    let (seen, played) = g.close(run).await;
    assert_eq!(
        played,
        [
            "st",
            "look",
            "i",
            "hide 12 silver",
            "hide 7 gold",
            "hide 30 copper",
            "i"
        ]
    );
    let lines = sent(&seen);
    let copper = lines.iter().position(|l| l == "hide 30 copper").unwrap();
    assert_eq!(lines[copper + 1], "i", "{lines:?}");
    assert!(
        !lines
            .iter()
            .any(|l| l.contains("platinum") || l.contains("runic"))
    );
}

/// C-093: the coins hidden are the ones `i` shows when the stash starts, not the last `i`'s.
/// A give just before (Rocco, 2026-11-11: "Sasha gave you 900 gold crowns") is counted.
#[tokio::test(start_paused = true)]
async fn the_coins_given_just_before_the_stash_are_hidden_too() {
    let (mut g, run) = stashing("1 gold crown, torch", "").await;
    g.expect("i", carrying("901 gold crowns, torch"));
    g.expect("hide 901 gold", line("You hid 901 gold crowns.", 35));
    g.expect("i", carrying("torch"));
    g.run_loop(&[]).await;
    g.narrated("Stash: done").await;
    g.freeze();
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "i", "hide 901 gold", "i"]);
}

/// C-093: a `hide` the game refuses (the count changed under it: Sasha, 2026-11-11, "You
/// don't have 1859 gold crowns to hide!") is read again and tried once more with the new count.
#[tokio::test(start_paused = true)]
async fn a_refused_hide_is_tried_again_with_the_count_carried_now() {
    let (mut g, run) = stashing("1859 gold crowns, torch", "").await;
    g.expect("i", carrying("1859 gold crowns, torch"));
    g.expect(
        "hide 1859 gold",
        line("You don't have 1859 gold crowns to hide!", 35),
    );
    g.expect("i", carrying("959 gold crowns, torch"));
    g.expect("hide 959 gold", line("You hid 959 gold crowns.", 35));
    g.expect("i", carrying("torch"));
    g.run_loop(&[]).await;
    g.narrated("Stash: 959 gold still carried, hiding them again")
        .await;
    g.narrated("Stash: done").await;
    g.freeze();
    // The refused hide hid nothing: only the 959 count.
    assert_eq!(
        stashed(&mut g).await,
        [Stashed {
            room: "1:2150".into(),
            gold: 959,
            ..Stashed::default()
        }]
    );
    let (_, played) = g.close(run).await;
    assert_eq!(
        played,
        [
            "st",
            "look",
            "i",
            "hide 1859 gold",
            "i",
            "hide 959 gold",
            "i"
        ]
    );
}

/// With `cash.stash_on_loop` off, nothing is hidden.
#[tokio::test(start_paused = true)]
async fn with_stashing_off_nothing_is_hidden() {
    let (mut g, run) = stashing("7 gold crowns", "[cash]\nstash_on_loop = false\n").await;
    g.run_loop(&[]).await;
    g.narrated("Stop 1/3 cleared: nothing there").await;
    g.freeze();
    let (seen, _) = g.close(run).await;
    assert!(!sent(&seen).iter().any(|l| l.starts_with("hide")));
}

/// C-133: a globe of darkness falls while the bot fights; the monster dies but no fresh room
/// view clears it in the dark. Its attack comes back as speech twice, so it is a ghost: the
/// room is quiet and the loop walks on, instead of standing in the dark over a dead nanati for
/// the whole minute (Rocco, 2026-11-27).
#[tokio::test(start_paused = true)]
async fn in_the_dark_a_ghost_target_does_not_hold_the_loop() {
    let (mut g, run) = ready_at(VILLAGE_ENTRANCE).await;
    let dark = "The room is pitch black - you can't see anything";
    g.expect("w", room(NARROW_PATH));
    g.expect("w", room(NARROW_ROAD));
    g.expect("d", arena(&["large giant rat"], 35));
    // Darkness falls as it reaches the rat: the attack comes back as speech, a look shows only
    // the dark, the second attack is speech too.
    g.expect("a rat", says("You say \"a rat\""));
    g.expect("look", says(dark));
    g.expect("a rat", says("You say \"a rat\""));
    // A ghost now: on to the next stop.
    g.expect("n", says("The door is closed!"));
    g.expect("bash n", says("You bashed the door open."));
    g.expect("n", dungeon_entrance());
    g.run_loop(&[SMALL_CAVERN]).await;
    g.narrated("Fight: large giant rat").await;
    // The ghost no longer holds the room: the stop is cleared and the loop walks on.
    g.narrated("Stop 1/3 cleared: nothing there").await;
    g.narrated("Arrived: Dungeon, Entrance").await;
    g.freeze();
    let (seen, played) = g.close(run).await;
    assert!(
        played.contains(&"bash n".to_owned()),
        "walked on: {played:?}"
    );
    assert!(
        notices(&seen)
            .iter()
            .any(|n| n == "Loop Newhaven: to stop 2/3 Dungeon, Entrance (one step, one door)"),
        "{:?}",
        notices(&seen)
    );
}
