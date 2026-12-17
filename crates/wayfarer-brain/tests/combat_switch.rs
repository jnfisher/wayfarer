//! The Combat switch (docs/brain.md "The bot's states", C-161): off, the bot attacks nothing,
//! opens no fight and does not fight back, standing, on a loop or on a Go to; it still flees at
//! its line, rests and walks. Against the fake game of `game/mod.rs`, in the Newhaven Arena, on
//! a paused clock.

mod game;

use std::path::Path;
use std::time::UNIX_EPOCH;

use game::arena::*;
use game::*;
use wayfarer_brain::{Brain, FixedClock, InstantClock, Store};
use wayfarer_proto::{BotAction, BotState};

const RAT: &str = "large giant rat";
const NEWHAVEN_LOOP: &str = "1:2140:8:doors:0";
/// North of the Dungeon Entrance: a Lair of cave bears, left out of the loop here.
const SMALL_CAVERN: Key = (1, 2156);

fn lunge(hp: i32) -> String {
    line("The large giant rat lunges at you!", hp)
}

impl Game {
    async fn set_combat(&mut self, on: bool) {
        self.send(ToClient::SetCombat {
            session: ID.into(),
            on,
        })
        .await;
    }

    async fn set_flee(&mut self, on: bool) {
        self.send(ToClient::SetFlee {
            session: ID.into(),
            on,
        })
        .await;
    }
}

/// The rat's bites that nobody answers, a round each.
async fn bitten(g: &mut Game, rounds: usize, hp: i32) {
    for _ in 0..rounds {
        g.round("The large giant rat lunges at you!", hp).await;
    }
}

/// In the Arena with the rat, Combat turned off, then started: it stands there.
async fn standing_off() -> (Game, Run) {
    standing_off_with("").await
}

/// The same, the brain's settings being `text` (a TOML character file).
async fn standing_off_with(text: &str) -> (Game, Run) {
    let clock = Arc::new(FixedClock(UNIX_EPOCH + Duration::from_secs(T0)));
    let brain = Brain::new(world(), clock, None).with_settings(test_settings(text));
    let (mut g, run) = Game::start_brain(SessionState::Realm, arena(&[RAT], 35), brain).await;
    g.until(|m| matches!(m, ToGateway::MapView { .. }).then_some(()))
        .await;
    g.idle(Duration::from_secs(20)).await;
    g.set_combat(false).await;
    g.narrated("Combat off: it attacks nothing and does not fight back")
        .await;
    g.expect("st", status(35));
    g.expect("look", arena(&[RAT], 35));
    g.bot(BotAction::Start).await;
    g.narrated("Starting in Newhaven, Arena, fighting nothing: re-syncing")
        .await;
    g.narrated("Waiting here, fighting nothing").await;
    (g, run)
}

#[tokio::test(start_paused = true)]
async fn standing_with_combat_off_it_does_not_fight_back_and_flees_at_its_line() {
    let (mut g, run) = standing_off().await;
    bitten(&mut g, 5, 30).await;
    // 8 of 35 is 22%: under the flee line, with fleeing on (Start turned it on).
    g.expect("u", at_hp(&room(NARROW_ROAD), 8));
    g.output(&lunge(8)).await;
    g.narrated("Fleeing: HP 22%: up to Newhaven, Narrow Road")
        .await;
    g.idle(Duration::from_secs(1)).await;
    g.freeze();
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u"]);
    let b = bot(&seen);
    assert!(b.combat_off);
    assert_eq!(b.state, BotState::Running);
}

#[tokio::test(start_paused = true)]
async fn standing_with_combat_and_fleeing_off_it_rests_where_it_is() {
    // Resting in the Arena, which spawns, as the player may allow (`docs/brain.md` "Flee").
    let (mut g, run) = standing_off_with("[health]\nrest_quiet_room = false\n").await;
    g.set_flee(false).await;
    bitten(&mut g, 5, 30).await;
    bitten(&mut g, 3, 8).await;
    // The rat wanders off: nothing attacks it now, and it rests where it is.
    g.expect("rest", format!("You are now resting.\r\n{}", resting(8)));
    g.output(&arena(&[], 8)).await;
    g.narrated("Recover: resting to 85% in Newhaven, Arena")
        .await;
    g.idle(Duration::from_secs(1)).await;
    g.freeze();
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "rest"]);
}

#[tokio::test(start_paused = true)]
async fn turned_off_mid_fight_it_breaks_off_once_and_turned_on_it_attacks() {
    let (mut g, run) = in_arena(&[RAT]).await;
    start(&mut g, &[RAT], 35).await;
    g.expect("a rat", line(ENGAGED, 35));
    g.narrated("Fight: large giant rat").await;
    g.round("The large giant rat lunges at you!", 33).await;
    g.expect("break", line("*Combat Off*", 33));
    g.set_combat(false).await;
    g.narrated("Combat off: it attacks nothing and does not fight back")
        .await;
    g.narrated("Combat off: breaking off the fight").await;
    bitten(&mut g, 5, 31).await;
    // On again: it looks at the room, then attacks the rat on its next step.
    g.expect("look", arena(&[RAT], 31));
    g.expect("a rat", line(ENGAGED, 31));
    g.set_combat(true).await;
    g.narrated("Combat on").await;
    g.narrated("Fight: large giant rat").await;
    g.idle(Duration::from_secs(1)).await;
    g.freeze();
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat", "break", "look", "a rat"]);
    assert!(!bot(&seen).combat_off);
}

#[tokio::test(start_paused = true)]
async fn a_blow_the_player_types_with_combat_off_is_sent() {
    let (mut g, run) = standing_off().await;
    g.expect("a rat", line(ENGAGED, 35));
    g.send(ToClient::UserInput {
        session: ID.into(),
        text: "a rat".into(),
        from: "ui-1".into(),
    })
    .await;
    bitten(&mut g, 3, 33).await;
    g.freeze();
    let (_, played) = g.close(run).await;
    // The player's attack went; the bot neither breaks it off nor adds its own.
    assert_eq!(played, ["st", "look", "a rat"]);
}

#[tokio::test(start_paused = true)]
async fn a_loop_with_combat_off_walks_past_its_stops_monsters() {
    let (mut g, run) = Game::start(SessionState::Realm, VILLAGE_ENTRANCE).await;
    g.pipelining = true;
    g.idle(Duration::from_secs(20)).await;
    g.set_combat(false).await;
    g.narrated("Combat off: it attacks nothing and does not fight back")
        .await;
    g.expect("st", status(35));
    g.expect("look", room(VILLAGE_ENTRANCE));
    g.expect("w", room(NARROW_PATH));
    g.expect("w", room(NARROW_ROAD));
    g.expect("d", arena(&[RAT], 35));
    g.expect("n", says("The door is closed!"));
    g.expect("bash n", says("You bashed the door open."));
    g.expect("n", room(BEYOND_ARENA));
    g.expect("s", arena(&[RAT], 35));
    g.send(ToClient::RunLoop {
        session: ID.into(),
        id: NEWHAVEN_LOOP.into(),
        skip: Some(vec![key(SMALL_CAVERN)]),
    })
    .await;
    g.narrated("Running loop Newhaven, fighting nothing: re-syncing")
        .await;
    g.narrated("Stop 1/3: passing through, fighting nothing")
        .await;
    g.narrated("Stop 2/3: passing through, fighting nothing")
        .await;
    g.narrated("Stop 1/3: passing through, fighting nothing")
        .await;
    g.freeze();
    let (seen, played) = g.close(run).await;
    assert_eq!(
        played,
        ["st", "look", "w", "w", "d", "n", "bash n", "n", "s"]
    );
    let b = bot(&seen);
    assert!(b.combat_off);
    assert!(b.task.is_some());
}

#[tokio::test(start_paused = true)]
async fn a_go_to_without_fighting_shows_combat_off_and_arrived_gives_it_back() {
    let (mut g, run) = in_arena(&[RAT]).await;
    g.expect("st", status(35));
    g.expect("look", arena(&[RAT], 35));
    g.expect("u", room(NARROW_ROAD));
    g.walk_to_with(NARROW_ROAD, None, Some(false)).await;
    g.narrated("Going to Newhaven, Narrow Road, fighting nothing on the way: re-syncing")
        .await;
    g.narrated("Arrived: Newhaven, Narrow Road").await;
    g.idle(Duration::from_secs(5)).await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u"]);
    // Held off on the way; the character's own switch (on) once there.
    let on_the_way: Vec<bool> = journey_states(&seen)
        .into_iter()
        .filter(|(going, _)| *going)
        .map(|(_, off)| off)
        .collect();
    assert!(!on_the_way.is_empty() && on_the_way.iter().all(|&off| off));
    let b = bot(&seen);
    assert!(!b.combat_off);
    assert_eq!(b.journey, None);
}

/// The bot as the UIs saw it after each message: (on a journey, `combat_off`).
fn journey_states(seen: &[ToGateway]) -> Vec<(bool, bool)> {
    let first = seen
        .iter()
        .position(|m| matches!(m, ToGateway::Character { .. }))
        .expect("a snapshot");
    (first + 1..=seen.len())
        .filter_map(|n| as_ui_sees(&seen[..n]).bot)
        .map(|b| (b.journey.is_some(), b.combat_off))
        .collect()
}

fn brain_on(path: &Path) -> Brain {
    let (store, _) = Store::open(path).unwrap();
    let clock = InstantClock::new(UNIX_EPOCH + Duration::from_secs(T0));
    Brain::new(world(), Arc::new(clock), None).with_store(store)
}

#[tokio::test(start_paused = true)]
async fn a_restarted_brain_puts_the_switch_back_off() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("store.sqlite");
    let (mut g, run) =
        Game::start_brain(SessionState::Realm, arena(&[RAT], 35), brain_on(&path)).await;
    g.idle(Duration::from_secs(20)).await;
    g.set_combat(false).await;
    g.narrated("Combat off: it attacks nothing and does not fight back")
        .await;
    g.expect("st", status(35));
    g.expect("look", arena(&[RAT], 35));
    g.bot(BotAction::Start).await;
    g.narrated("Waiting here, fighting nothing").await;
    g.close(run).await;
    assert!(
        Store::open(&path)
            .unwrap()
            .0
            .bot(ID)
            .unwrap()
            .unwrap()
            .combat_off
    );

    // A new brain on the same store: the bot is back on, still fighting nothing.
    let (mut g, run) =
        Game::start_brain(SessionState::Realm, arena(&[RAT], 35), brain_on(&path)).await;
    g.idle(Duration::from_secs(20)).await;
    bitten(&mut g, 3, 33).await;
    g.freeze();
    let (seen, played) = g.close(run).await;
    assert!(!played.iter().any(|c| c == "a rat"), "{played:?}");
    let b = bot(&seen);
    assert!(b.combat_off);
    assert_eq!(b.state, BotState::Running);
}

#[tokio::test(start_paused = true)]
async fn boss_fight_mode_with_combat_off_stands_and_says_so() {
    let (mut g, run) = standing_off().await;
    g.send(ToClient::SetBossMode {
        session: ID.into(),
        on: true,
    })
    .await;
    g.narrated(
        "Boss fight mode: standing here, no fleeing or walking, fighting nothing (Combat is off)",
    )
    .await;
    g.narrated("Boss fight: standing here, fighting nothing (Combat is off)")
        .await;
    bitten(&mut g, 3, 30).await;
    g.freeze();
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look"]);
}
