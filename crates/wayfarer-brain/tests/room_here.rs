//! What is in the room with the character, on the wire (C-164, docs/protocol.md `here`): the
//! monsters, players, items and coins the session keeps to fight, in its `character` state.
//! The Arena of `game/arena.rs`, against the fake gateway of `game/mod.rs`, on a paused clock.
//!
//! Each test takes over a second: nextest runs it in its own process, which loads the world
//! pack (`game::world`: the game texts' patterns and the room graph).

mod game;

use game::arena::*;
use game::*;
use wayfarer_proto::{CoinCount, HereItem, HereMonster, HerePlayer, RoomHere};

/// The death text of the orc rogue, from the world pack's messages.
const ORC_DIES: &str = "The orc rogue collapses with a grunt.";

/// The Arena with `monsters` (players among them, by a capitalised name) and, in the room's
/// view, the floor's `notice`.
fn arena_with_floor(monsters: &[&str], notice: &str) -> String {
    arena(monsters, 35).replace(
        "\x1b[0;32mObvious exits",
        &format!("\x1b[0;36mYou notice {notice} here.\r\n\x1b[0;32mObvious exits"),
    )
}

/// The player typed `look` and the game answered with `room`.
async fn look(g: &mut Game, room: &str) {
    g.typed("look").await;
    g.output(&format!("look\r\n{room}")).await;
}

/// What the brain's whole snapshot says is here, once it has read the output sent so far.
async fn here(g: &mut Game) -> Option<RoomHere> {
    g.idle(Duration::from_secs(1)).await;
    g.send(ToClient::StateRequest {
        session: Some(ID.into()),
    })
    .await;
    g.until(|m| match m {
        ToGateway::Character { state, .. } => Some(state.here.clone()),
        _ => None,
    })
    .await
}

fn orcs(count: u32) -> HereMonster {
    HereMonster {
        name: "orc rogue".into(),
        count,
        hostile: true,
        boss: false,
        fought: false,
    }
}

fn lexi() -> HerePlayer {
    HerePlayer {
        name: "Lexi".into(),
        ours: false,
    }
}

#[tokio::test(start_paused = true)]
async fn a_look_gives_who_is_here_a_death_takes_one_a_walk_the_next_room_and_dark_none() {
    let (mut g, run) = in_arena(&[]).await;
    assert_eq!(
        here(&mut g).await,
        Some(RoomHere::default()),
        "an empty Arena"
    );
    // A look at two orcs and a player, with coins and an item on the floor.
    let view = arena_with_floor(
        &["orc rogue", "Lexi", "orc rogue"],
        "5 gold crowns, 2 darkwood ring",
    );
    look(&mut g, &view).await;
    let seen = here(&mut g).await.expect("here");
    assert_eq!(seen.monsters, [orcs(2)]);
    assert_eq!(seen.players, [lexi()]);
    assert_eq!(
        seen.items,
        [HereItem {
            name: "darkwood ring".into(),
            count: 2,
        }]
    );
    assert_eq!(
        seen.coins,
        [CoinCount {
            coin: "gold crowns".into(),
            count: 5,
        }]
    );
    // An orc dies: one is left.
    g.output(&line(ORC_DIES, 35)).await;
    let seen = here(&mut g).await.expect("here");
    assert_eq!(seen.monsters, [orcs(1)]);
    assert_eq!(seen.players, [lexi()]);
    // An arrival is counted with its kind.
    g.output(&line(
        "An orc rogue walks into the room from the north.",
        35,
    ))
    .await;
    let seen = here(&mut g).await.expect("here");
    assert_eq!(seen.monsters, [orcs(2)]);
    // The character walks on: the list is the next room's, with nothing in it.
    g.expect("u", room(NARROW_ROAD));
    // A passive Go to: the orcs are not fought on the way out.
    g.walk_to_with(NARROW_ROAD, None, Some(false)).await;
    g.walk_narrated("Arrived: Newhaven, Narrow Road").await;
    assert_eq!(here(&mut g).await, Some(RoomHere::default()));
    // Back down into an Arena too dark to see: nothing is said of what is in it.
    g.expect("d", says("The room is very dark - you can't see anything"));
    g.walk_to_with(ARENA, None, Some(false)).await;
    assert_eq!(here(&mut g).await, None, "left out in the dark");
    let at = g.position().await;
    assert_eq!(
        (at.map, at.room),
        (Some(ARENA.0), Some(ARENA.1)),
        "where it is is known"
    );
    let (seen, _) = g.close(run).await;
    // The UIs, from the patches, end up with the same: no `here`.
    assert_eq!(as_ui_sees(&seen).here, None);
}

/// The one the bot fights is marked, and the patches carry each change to the UIs.
#[tokio::test(start_paused = true)]
async fn the_monster_fought_is_marked() {
    let both = ["orc rogue", "orc rogue"];
    let (mut g, run) = in_arena(&both).await;
    start(&mut g, &both, 35).await;
    g.expect("a rogue", line(ENGAGED, 35));
    g.narrated("Fight: orc rogue").await;
    g.idle(Duration::from_secs(2)).await;
    let ui = as_ui_sees(&g.seen).here.expect("here");
    assert_eq!(
        ui.monsters,
        [HereMonster {
            fought: true,
            ..orcs(2)
        }]
    );
    assert_eq!(here(&mut g).await, Some(ui));
    g.close(run).await;
}
