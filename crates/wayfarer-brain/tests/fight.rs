//! Fight here (docs/brain.md "Fight here"): the bot started in the Newhaven Arena against the
//! fake gateway of `game/mod.rs`, whose game answers each command from the test's script, with
//! texts cut from the `fight-arena` and `room-walk` captures. On a paused clock: a test's
//! minutes of game time take no time.

mod game;

use std::collections::{BTreeMap, BTreeSet};

use game::arena::*;
use game::*;
use wayfarer_brain::ATTACK_TRIES;
use wayfarer_brain::executor::{ATTACK_REFUSALS, Action, Executor, Expect, Outcome, Refused};
use wayfarer_brain::policy::{self, RestAt};
use wayfarer_parse::Parser;
use wayfarer_parse::helpers::NameColour;
use wayfarer_parse::typed::GameEvent;
use wayfarer_proto::{BotAction, BotMode, BotState};

#[tokio::test(start_paused = true)]
async fn start_attacks_once_waits_while_engaged_and_looks_after_the_kill() {
    let (mut g, run) = in_arena(&["large giant rat"]).await;
    start(&mut g, &["large giant rat"], 35).await;
    g.expect("a rat", line(ENGAGED, 35));
    g.narrated("Fight: large giant rat").await;
    // The fight: nothing is sent while engaged (the script has nothing; anything would fail).
    for hp in [33, 33, 30, 30] {
        g.round("The large giant rat lunges at you!", hp).await;
        g.round("You whap large giant rat for 6 damage!", hp).await;
    }
    g.expect("look", arena(&[], 30));
    g.output(&kill(30)).await;
    g.narrated("Waiting here").await;
    g.idle(Duration::from_secs(60)).await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat", "look"]);
    let b = bot(&seen);
    assert_eq!((b.state, b.mode), (BotState::Running, BotMode::Idle));
    assert_eq!(b.narration, "Waiting here");
}

/// A monster with a one-word, capitalised name (`Thrag`) reads like a player in `Also here:`;
/// the monsters' names say it is one, and it is fought. A player beside it is not.
#[tokio::test(start_paused = true)]
async fn a_named_monster_listed_like_a_player_is_fought() {
    let here = ["Lauren", "Thrag"];
    let (mut g, run) = in_arena(&here).await;
    start(&mut g, &here, 35).await;
    g.expect("a Thrag", line(ENGAGED, 35));
    g.narrated("Fight: Thrag").await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a Thrag"]);
}

/// Two monsters, then a third that arrives: each attacked once, the next found by looking.
async fn two_and_an_arrival() -> (Vec<String>, Vec<String>) {
    let (mut g, run) = in_arena(&[]).await;
    let both = ["large giant rat", "fat giant rat"];
    start(&mut g, &both, 35).await;
    g.expect("a rat", line(ENGAGED, 35));
    g.narrated("Fight: large giant rat").await;
    g.round("The large giant rat lunges at you!", 32).await;
    g.expect("look", arena(&["fat giant rat"], 32));
    g.expect("a rat", line(ENGAGED, 32));
    g.output(&kill(32)).await;
    g.narrated("Fight: fat giant rat").await;
    g.round("The fat giant rat lunges at you!", 30).await;
    g.expect("look", arena(&[], 30));
    g.output(&kill(30)).await;
    g.narrated("Waiting here").await;
    g.idle(Duration::from_secs(30)).await;
    // An arrival: attacked at once.
    g.expect("a rat", line(ENGAGED, 30));
    g.output(&line(
        "A thin giant rat creeps into the room from nowhere.",
        30,
    ))
    .await;
    g.narrated("Fight: thin giant rat").await;
    g.round("The thin giant rat lunges at you!", 30).await;
    let (seen, played) = g.close(run).await;
    (played, notices(&seen))
}

#[tokio::test(start_paused = true)]
async fn below_the_rest_line_a_monster_still_in_the_room_is_fought_before_a_rest() {
    // Faye on the live rig (2026-10-26): her bandit died with her at 75%, under her rest
    // line, and she rested beside the short bandit her party went on fighting. The fight is
    // not over while a monster it would attack is here: the look after the kill goes, and the
    // next is attacked; the rest comes when the room is clear.
    let (mut g, run) = in_arena(&[]).await;
    let both = ["large giant rat", "fat giant rat"];
    start(&mut g, &both, 35).await;
    g.expect("a rat", line(ENGAGED, 35));
    g.narrated("Fight: large giant rat").await;
    // 20 of 35 is 57%: under the rest line (80), over the flee line.
    g.round("The large giant rat lunges at you!", 20).await;
    g.expect("look", arena(&["fat giant rat"], 20));
    g.expect("a rat", line(ENGAGED, 20));
    g.output(&kill(20)).await;
    g.narrated("Fight: fat giant rat").await;
    g.round("The fat giant rat lunges at you!", 20).await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat", "look", "a rat"]);
}

#[tokio::test(start_paused = true)]
async fn the_next_monster_is_found_by_looking_and_an_arrival_is_attacked() {
    let (played, _) = two_and_an_arrival().await;
    assert_eq!(
        played,
        ["st", "look", "a rat", "look", "a rat", "look", "a rat"]
    );
}

#[tokio::test(start_paused = true)]
async fn the_same_game_gives_the_same_commands() {
    let first = two_and_an_arrival().await;
    let second = two_and_an_arrival().await;
    assert_eq!(first, second);
}

#[tokio::test(start_paused = true)]
async fn by_default_low_hp_rests_where_it_stands_even_in_a_room_that_spawns() {
    // C-053: `health.rest_quiet_room` off (the default): the Arena spawns, and it rests there.
    let clock = Arc::new(wayfarer_brain::FixedClock(
        std::time::UNIX_EPOCH + Duration::from_secs(T0),
    ));
    let brain = wayfarer_brain::Brain::new(world(), clock, None);
    let (mut g, run) = Game::start_brain(SessionState::Realm, arena(&[], 35), brain).await;
    g.until(|m| matches!(m, ToGateway::MapView { .. }).then_some(()))
        .await;
    g.idle(Duration::from_secs(20)).await;
    start(&mut g, &[], 20).await;
    g.expect("rest", format!("You are now resting.\r\n{}", resting(20)));
    g.narrated("Recover: resting to 85% in Newhaven, Arena")
        .await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "rest"]);
}

#[tokio::test(start_paused = true)]
async fn poisoned_at_full_hp_it_fights_on_instead_of_resting() {
    // Penny on the live rig (2026-10-26): a forest spider's poison held her resting at full HP
    // for good. Poison lasts until a cure; only HP sends it to rest.
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &[], 35).await;
    g.narrated("Waiting here").await;
    g.output(&line(
        "Poison burns through your veins!\r\nYou feel ill.",
        34,
    ))
    .await;
    g.idle(Duration::from_secs(5)).await;
    g.expect("a rat", line(ENGAGED, 34));
    g.output(&line(
        "A large giant rat creeps into the room from nowhere.",
        34,
    ))
    .await;
    g.narrated("Fight: large giant rat").await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat"]);
    assert!(
        !notices(&seen).iter().any(|n| n.starts_with("Recover")),
        "{:?}",
        notices(&seen)
    );
}

#[tokio::test(start_paused = true)]
async fn low_hp_rests_in_a_quiet_room_then_walks_back() {
    let (mut g, run) = in_arena(&[]).await;
    // 20 of 35 is 57%: below 80. The Arena spawns; the Narrow Road, up the stairs, doesn't.
    start(&mut g, &[], 20).await;
    g.expect("u", at_hp(&room(NARROW_ROAD), 20));
    g.expect("rest", format!("You are now resting.\r\n{}", resting(20)));
    g.narrated("Recover: walking to Newhaven, Narrow Road to rest (Newhaven, Arena spawns)")
        .await;
    g.narrated("Recover: resting to 85% in Newhaven, Narrow Road")
        .await;
    // The resting prompt, redrawn as HP comes back; 31 of 35 is 89%, rested at 85%.
    for hp in [24, 28] {
        g.output(&resting(hp)).await;
        g.idle(Duration::from_secs(20)).await;
    }
    g.expect("d", arena(&[], 31));
    g.output(&resting(31)).await;
    g.narrated("Recover: rested; walking back to Newhaven, Arena")
        .await;
    g.narrated("Waiting here").await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u", "rest", "d"]);
    let said = notices(&seen);
    // The walks go through the walker, each step confirmed.
    assert!(
        said.contains(&"Arrived: Newhaven, Narrow Road".to_owned()),
        "{said:?}"
    );
    assert!(
        said.contains(&"Arrived: Newhaven, Arena".to_owned()),
        "{said:?}"
    );
    assert_eq!(as_ui_sees(&seen).position.unwrap().room, Some(ARENA.1));
}

#[tokio::test(start_paused = true)]
async fn rested_a_monster_in_the_room_is_fought_before_the_walk_home() {
    // Faye on the live rig (2026-10-26): rested, Recover walked her home past bandits her
    // party stopped to fight; the walker stopped for them and Recover walked on at once. The
    // rest is over: a monster it would attack comes before the walk back.
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &[], 20).await;
    g.expect("u", at_hp(&room(NARROW_ROAD), 20));
    g.expect("rest", format!("You are now resting.\r\n{}", resting(20)));
    g.narrated("Recover: resting to 85% in Newhaven, Narrow Road")
        .await;
    for hp in [24, 28] {
        g.output(&resting(hp)).await;
        g.idle(Duration::from_secs(20)).await;
    }
    // Rested, with a rat in the room that has not attacked.
    g.expect("a rat", line(ENGAGED, 31));
    g.output(&format!(
        "\x1b[79D\x1b[KA thin giant rat creeps into the room from nowhere.\r\n{}",
        resting(31)
    ))
    .await;
    g.narrated("Fight: thin giant rat").await;
    g.round("The thin giant rat lunges at you!", 31).await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u", "rest", "a rat"]);
}

#[tokio::test(start_paused = true)]
async fn started_where_the_position_is_unknown_home_is_where_the_resync_finds_it() {
    // Seen on the rig: a brain just attached, its history showing no room. Start re-syncs
    // and its `look` shows the Arena; home is the Arena, so after the rest up the stairs the
    // bot walks back down and fights there again.
    let (mut g, run) = Game::start_lost(SessionState::Realm, prompt(35)).await;
    g.idle(Duration::from_secs(20)).await;
    g.expect("st", status(20));
    g.expect("look", arena(&[], 20));
    g.bot(BotAction::Start).await;
    g.narrated("Starting in an unknown room: re-syncing").await;
    g.narrated("Playing from Newhaven, Arena").await;
    g.expect("u", at_hp(&room(NARROW_ROAD), 20));
    g.expect("rest", format!("You are now resting.\r\n{}", resting(20)));
    g.narrated("Recover: resting to 85% in Newhaven, Narrow Road")
        .await;
    for hp in [24, 28] {
        g.output(&resting(hp)).await;
        g.idle(Duration::from_secs(20)).await;
    }
    g.expect("d", arena(&["large giant rat"], 31));
    g.expect("a rat", line(ENGAGED, 31));
    g.output(&resting(31)).await;
    g.narrated("Recover: rested; walking back to Newhaven, Arena")
        .await;
    g.narrated("Fight: large giant rat").await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u", "rest", "d", "a rat"]);
    let said = notices(&seen);
    assert!(!said.contains(&"Waiting here".to_owned()), "{said:?}");
    for arrived in ["Arrived: Newhaven, Narrow Road", "Arrived: Newhaven, Arena"] {
        assert!(said.contains(&arrived.to_owned()), "{said:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn rest_is_sent_again_when_the_prompt_lacks_resting() {
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &[], 20).await;
    g.expect("u", at_hp(&room(NARROW_ROAD), 20));
    g.expect("rest", prompt(20));
    g.expect("rest", format!("You are now resting.\r\n{}", resting(20)));
    g.narrated("Recover: resting to 85% in Newhaven, Narrow Road")
        .await;
    g.idle(Duration::from_secs(10)).await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u", "rest", "rest"]);
}

#[tokio::test(start_paused = true)]
async fn a_monster_that_attacks_while_resting_wakes_fight() {
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &[], 20).await;
    g.expect("u", at_hp(&room(NARROW_ROAD), 20));
    g.expect("rest", format!("You are now resting.\r\n{}", resting(20)));
    g.narrated("Recover: resting to 85% in Newhaven, Narrow Road")
        .await;
    g.output(&resting(22)).await;
    g.idle(Duration::from_secs(5)).await;
    // It arrives: Recover keeps resting; it attacks: Fight takes the character.
    g.output(&format!(
        "\x1b[79D\x1b[KA thin giant rat creeps into the room from nowhere.\r\n{}",
        resting(22)
    ))
    .await;
    g.idle(Duration::from_secs(5)).await;
    g.expect("a rat", line(ENGAGED, 21));
    g.output(&line("The thin giant rat lunges at you!", 21))
        .await;
    g.narrated("Fight: thin giant rat").await;
    g.round("The thin giant rat lunges at you!", 21).await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u", "rest", "a rat"]);
}

#[tokio::test(start_paused = true)]
async fn a_rest_that_ended_beside_a_monster_is_not_taken_up_again_before_the_fight() {
    // John on the live rig (2026-10-26): Faye, resting, typed `rest` again and again beside a
    // warlock bandit her party was fighting ("Faye stops to rest."), her rest ending each time.
    // A rest under way goes on when a monster walks in; once it ends with the monster still
    // here, a new one waits for the fight, as any rest does.
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &[], 20).await;
    g.expect("u", at_hp(&room(NARROW_ROAD), 20));
    g.expect("rest", format!("You are now resting.\r\n{}", resting(20)));
    g.narrated("Recover: resting to 85% in Newhaven, Narrow Road")
        .await;
    g.output(&format!(
        "\x1b[79D\x1b[KA thin giant rat creeps into the room from nowhere.\r\n{}",
        resting(22)
    ))
    .await;
    g.idle(Duration::from_secs(5)).await;
    // The rest ends (the prompt lacks `(Resting)`), at 23 of 35, 65%: over the rest line,
    // under the rest-until line.
    g.expect("a rat", line(ENGAGED, 23));
    g.output(&prompt(23)).await;
    g.narrated("Fight: thin giant rat").await;
    g.round("The thin giant rat lunges at you!", 23).await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u", "rest", "a rat"]);
}

#[tokio::test(start_paused = true)]
async fn pause_with_nothing_to_go_on_with_turns_the_bot_off_and_start_resyncs() {
    let (mut g, run) = in_arena(&["large giant rat"]).await;
    start(&mut g, &["large giant rat"], 35).await;
    g.expect("a rat", line(ENGAGED, 35));
    g.narrated("Fight: large giant rat").await;
    // No loop or journey: pausing is turning the bot off.
    g.bot(BotAction::Pause).await;
    g.narrated("Stopped: asked to pause").await;
    // Off: the fight goes on by itself, and nothing is sent after the kill.
    g.round("The large giant rat lunges at you!", 33).await;
    g.output(&kill(33)).await;
    g.idle(Duration::from_secs(60)).await;
    // ►: on again where it stands, re-syncing (`st` ... `look`) first.
    g.expect("st", status(33));
    g.expect("look", arena(&[], 33));
    g.bot(BotAction::Start).await;
    g.narrated("Starting in Newhaven, Arena: re-syncing").await;
    g.narrated("Waiting here").await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat", "st", "look"]);
    assert_eq!(bot(&seen).state, BotState::Running);
}

#[tokio::test(start_paused = true)]
async fn stop_with_nothing_to_drop_turns_the_bot_off() {
    let (mut g, run) = in_arena(&["large giant rat"]).await;
    start(&mut g, &["large giant rat"], 35).await;
    g.expect("a rat", line(ENGAGED, 35));
    g.narrated("Fight: large giant rat").await;
    g.bot(BotAction::Stop).await;
    g.narrated("Stopped: asked to stop").await;
    g.output(&kill(35)).await;
    g.idle(Duration::from_secs(60)).await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat"]);
    let b = bot(&seen);
    assert_eq!(
        (b.state, b.reason.as_deref()),
        (BotState::Stopped, Some("asked to stop"))
    );
}

#[tokio::test(start_paused = true)]
async fn an_unknown_combat_state_counts_as_engaged_until_the_game_is_quiet() {
    // The brain attaches mid-fight: the character's blows, but no `*Combat Engaged*` it saw.
    // The guard takes the unknown state as engaged; only once its blows stop does the bot
    // take the fight to have lapsed and attack.
    let blow = "You whap large giant rat for 6 damage!";
    let history = format!("{}{}", arena(&["large giant rat"], 35), line(blow, 35));
    let (mut g, run) = Game::start_with(SessionState::Realm, history).await;
    g.expect("st", status(35));
    g.expect("look", arena(&["large giant rat"], 34));
    g.bot(BotAction::Start).await;
    // The blows go on through the re-sync (its `exp` and `i` wait out their answers) and
    // after it.
    for _ in 0..8 {
        g.round(blow, 34).await;
    }
    // Quiet: the fight lapsed (pitfall 42); now it attacks.
    g.expect("a rat", line(ENGAGED, 34));
    g.narrated("Fight: large giant rat").await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat"]);
    let said = notices(&seen);
    let waited = said.iter().position(|n| n == "Fight: in combat");
    let attacked = said.iter().position(|n| n == "Fight: large giant rat");
    assert!(waited.is_some() && waited < attacked, "{said:?}");
}

#[tokio::test(start_paused = true)]
async fn a_monster_attacking_a_character_that_is_not_fighting_is_fought() {
    // Its blows are not the character's: it is not engaged, so the bot engages at once
    // (seen live: a rat lunging at an idle character in the Arena).
    let (mut g, run) = in_arena(&["fat giant rat"]).await;
    g.output(&line("The fat giant rat lunges at you!", 35))
        .await;
    g.expect("st", status(35));
    g.expect("look", arena(&["fat giant rat"], 35));
    g.expect("a rat", line(ENGAGED, 35));
    g.bot(BotAction::Start).await;
    for _ in 0..3 {
        g.output(&line("The fat giant rat lunges at you!", 35))
            .await;
        g.idle(Duration::from_secs(2)).await;
    }
    let said = g.narrated("Fight: fat giant rat").await;
    assert!(!said.contains(&"Fight: in combat".to_owned()), "{said:?}");
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat"]);
}

#[tokio::test(start_paused = true)]
async fn a_refused_target_is_skipped_in_its_room_and_fought_again_elsewhere() {
    // C-094: in the room it was refused in, it is left alone; out and back, it is fought (a
    // skip for the session left Penny, blind once, ignoring every nomadic shaman after).
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &["large giant rat"], 35).await;
    g.expect("a rat", line("You do not see rat here!", 35));
    g.expect("look", arena(&["large giant rat"], 35));
    g.narrated("Fight: large giant rat").await;
    g.narrated("Waiting here").await;
    g.idle(Duration::from_secs(30)).await;
    g.expect("u", room(NARROW_ROAD));
    g.walk_to(NARROW_ROAD).await;
    g.narrated("Arrived: Newhaven, Narrow Road").await;
    g.expect("d", arena(&["large giant rat"], 35));
    g.expect("a rat", line(ENGAGED, 35));
    g.walk_to(ARENA).await;
    g.narrated("Arrived: Newhaven, Arena").await;
    g.idle(Duration::from_secs(10)).await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat", "look", "u", "d", "a rat"]);
}

#[tokio::test(start_paused = true)]
async fn a_blind_character_skips_nothing_and_attacks_by_name() {
    // C-094, Penny on 2026-11-11: a black curse blinds her; her `bash shaman` comes back as
    // speech and her `look` as "You are blind.". Nothing is skipped: blind, she attacks the
    // same monster by name, which goes when it is there (C-154).
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &["large giant rat"], 35).await;
    g.expect("a rat", line("You say \"a rat\"", 35));
    g.expect("look", line("You are blind.", 35));
    g.expect("a rat", line(ENGAGED, 35));
    // Until the second attack: it saw again and went for the same monster.
    let mut attacks = 0;
    g.until(|m| match m {
        ToGateway::InputLine { text, .. } if text == "a rat" => {
            attacks += 1;
            (attacks == 2).then_some(())
        }
        _ => None,
    })
    .await;
    g.freeze();
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat", "look", "a rat"]);
}

/// C-154: blinded by a monster's spell mid-fight ("You are blind." where the room was), once
/// the monster it was on dies it attacks the one still hitting it by name. Riley, 2026-12-14:
/// a saracen zealot cast blind on her, she killed it, and then only looked every 3 s while the
/// other zealot hit and held her. Blindness costs to-hit and defence; it does not stop an
/// attack by name, in any version of the game.
#[tokio::test(start_paused = true)]
async fn blinded_it_attacks_what_hits_it_by_name() {
    let both = ["large giant rat", "fat giant rat"];
    let (mut g, run) = in_arena(&both).await;
    start(&mut g, &both, 35).await;
    g.expect("a rat", line(ENGAGED, 35));
    g.narrated("Fight: large giant rat").await;
    g.expect("look", line("You are blind.", 33));
    g.output(&kill(33)).await;
    g.expect("a rat", line(ENGAGED, 33));
    g.output(&line("The fat giant rat lunges at you!", 33))
        .await;
    let mut attacks = 0;
    g.until(|m| match m {
        ToGateway::InputLine { text, .. } if text == "a rat" => {
            attacks += 1;
            (attacks == 2).then_some(())
        }
        _ => None,
    })
    .await;
    g.freeze();
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat", "look", "a rat"]);
}

/// C-133: in the dark (a globe of darkness: "The room is pitch black - you can't see anything"
/// in place of the room) it still attacks what hits it by name: the game engages when the
/// monster is there, so it does not wait out the darkness looking (silver-mirror, 2026-11-27:
/// `bash shadow` engaged in a globe of darkness, but the bot only looked for a minute). The
/// second `look` returns the darkness, not a room, and it attacks all the same.
#[tokio::test(start_paused = true)]
async fn in_the_dark_it_attacks_what_hits_it_by_name() {
    let dark = "The room is pitch black - you can't see anything";
    let (mut g, run) = in_arena(&["large giant rat"]).await;
    start(&mut g, &["large giant rat"], 35).await;
    // The first attack comes back as speech (the room cannot be seen); a look still shows only
    // the dark, and it attacks the rat it knows is here all the same.
    g.expect("a rat", line("You say \"a rat\"", 35));
    g.expect("look", line(dark, 35));
    g.expect("a rat", line(ENGAGED, 35));
    let mut attacks = 0;
    g.until(|m| match m {
        ToGateway::InputLine { text, .. } if text == "a rat" => {
            attacks += 1;
            (attacks == 2).then_some(())
        }
        _ => None,
    })
    .await;
    g.freeze();
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat", "look", "a rat"]);
}

/// C-133: in the dark, hit by a monster whose name keeps coming back as speech (nothing it can
/// name is here, so it is out of reach), the bot runs instead of looking until the darkness
/// lifts. Rocco and Sasha took a minute of a nanati sorceress's bolts each while looking and
/// died (2026-11-27). A `*Combat Off*` is not awaited: it leaves whatever the HP, as a
/// stalemate does.
#[tokio::test(start_paused = true)]
async fn blind_and_hit_by_what_it_cannot_reach_it_leaves() {
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &[], 35).await;
    g.narrated("Waiting here").await;
    // A nanati shadow bolts it from the dark: an attacker it cannot name (every `a shadow`
    // comes back as speech). Two tries, then it runs.
    g.output(&line(
        "Nanati shadow fires a darkbolt at you for 6 damage!",
        30,
    ))
    .await;
    g.expect("a shadow", line("You say \"a shadow\"", 30));
    g.expect("a shadow", line("You say \"a shadow\"", 30));
    g.expect("u", at_hp(&room(NARROW_ROAD), 30));
    g.narrated("Blind: nanati shadow hits me and I cannot reach it; leaving")
        .await;
    // Drive until it takes the exit (the flee's first hop), then stop.
    g.until(|m| match m {
        ToGateway::InputLine { text, .. } if text == "u" => Some(()),
        _ => None,
    })
    .await;
    g.freeze();
    let (_, played) = g.close(run).await;
    // Two tries at the shadow, then away through the exit, whatever the HP.
    assert_eq!(played.iter().filter(|c| *c == "a shadow").count(), 2);
    assert!(played.contains(&"u".to_owned()), "{played:?}");
}

/// C-133: a monster's spell that hurts the character (`Nanati shadow fires a darkbolt at you
/// for 6 damage!`) makes the caster an attacker, so it is fought by name even though no blow
/// of its ever landed. A nanati sorceress bolted Rocco and Sasha from the same room for a
/// minute and was never fought, because her spell lines were not read as attacks (2026-11-27).
#[tokio::test(start_paused = true)]
async fn a_monsters_damaging_spell_makes_the_caster_an_attacker() {
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &[], 35).await;
    g.narrated("Waiting here").await;
    g.expect("a shadow", line(ENGAGED, 29));
    g.output(&line(
        "Nanati shadow fires a darkbolt at you for 6 damage!",
        29,
    ))
    .await;
    g.narrated("Fight: nanati shadow").await;
    // Let the engage settle before the test tears down.
    g.idle(Duration::from_secs(1)).await;
    g.freeze();
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a shadow"]);
}

#[tokio::test(start_paused = true)]
async fn a_refusal_that_turns_out_to_be_blindness_skips_nothing() {
    // C-094, Lexi on 2026-11-11: "You do not see shaman here!", and only her `look` after says
    // "You are blind.". The skip goes with it, and blind she attacks by name (C-154).
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &["large giant rat"], 35).await;
    g.expect("a rat", line("You do not see rat here!", 35));
    g.expect("look", line("You are blind.", 35));
    g.expect("a rat", line(ENGAGED, 35));
    // Until the second attack: it saw again and went for the same monster.
    let mut attacks = 0;
    g.until(|m| match m {
        ToGateway::InputLine { text, .. } if text == "a rat" => {
            attacks += 1;
            (attacks == 2).then_some(())
        }
        _ => None,
    })
    .await;
    g.freeze();
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat", "look", "a rat"]);
}

#[tokio::test(start_paused = true)]
async fn a_refusal_the_game_words_otherwise_skips_the_target_too() {
    // `unbalanced`, one of the executor's other attack refusals: no `*Combat Engaged*` comes,
    // and the attack does not go again.
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &["large giant rat"], 35).await;
    g.expect(
        "a rat",
        line(
            "Such an attack would result in a very unbalanced combat round.",
            35,
        ),
    );
    g.expect("look", arena(&["large giant rat"], 35));
    g.narrated("Fight: large giant rat").await;
    g.narrated("Waiting here").await;
    g.idle(Duration::from_secs(60)).await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat", "look"]);
}

#[tokio::test(start_paused = true)]
async fn an_attack_never_answered_is_tried_again_then_left_alone() {
    // A bare prompt: neither engaged nor refused. Each try waits out the action's timeout.
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &["large giant rat"], 35).await;
    for _ in 0..ATTACK_TRIES {
        g.expect("a rat", prompt(35));
        g.expect("look", arena(&["large giant rat"], 35));
    }
    g.narrated("Fight: large giant rat").await;
    g.narrated("Waiting here").await;
    g.idle(Duration::from_secs(60)).await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat", "look", "a rat", "look"]);
}

#[test]
fn every_attack_refusal_line_refuses_the_attack() {
    // Each refusal's own example line (patterns.json), through the parser and the executor.
    let registry = world().registry;
    for name in ATTACK_REFUSALS {
        let pattern = registry
            .patterns()
            .iter()
            .find(|p| p.name == name && p.template.is_none())
            .unwrap_or_else(|| panic!("no pattern {name}"));
        let mut parser = Parser::new(registry.clone());
        let mut events = parser.feed(&format!("{}\n", pattern.example));
        events.extend(parser.finish());
        let mut ex = Executor::default();
        let now = tokio::time::Instant::now();
        ex.submit(Action::new("a rat", Expect::Engaged)).unwrap();
        ex.take_ready(now);
        for ev in &events {
            ex.event(&GameEvent::from_event(ev));
        }
        assert_eq!(
            ex.finished(true, now).map(|(_, o)| o),
            Some(Outcome::Refused(Refused::Target)),
            "{name}: {events:?}"
        );
    }
}

#[test]
fn an_attack_the_game_took_for_speech_is_refused_at_once() {
    // C-103, Riley on 2026-11-16: `bash wizard` came back as `You say "bash wizard"`, and the
    // attack waited out its 5 s with the player's typed lines held behind it.
    let registry = world().registry;
    let answer = |command: &str, said: &str| {
        let mut parser = Parser::new(registry.clone());
        let mut events = parser.feed(&format!("You say \"{said}\"\n"));
        events.extend(parser.finish());
        let mut ex = Executor::default();
        let now = tokio::time::Instant::now();
        ex.submit(Action::new(command, Expect::Engaged)).unwrap();
        ex.take_ready(now);
        for ev in &events {
            ex.event(&GameEvent::from_event(ev));
        }
        ex.finished(true, now).map(|(_, o)| o)
    };
    assert_eq!(
        answer("bash wizard", "bash wizard"),
        Some(Outcome::Refused(Refused::Target))
    );
    // Someone else's words, or the player's: not the attack's answer.
    assert_eq!(answer("bash wizard", "hello"), None);
}

#[tokio::test(start_paused = true)]
async fn a_go_to_keeps_the_bot_on_and_it_plays_where_it_arrives() {
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &[], 35).await;
    g.narrated("Waiting here").await;
    g.expect("u", room(NARROW_ROAD));
    g.walk_to(NARROW_ROAD).await;
    g.narrated("Arrived: Newhaven, Narrow Road").await;
    // On, and at home where it arrived: it does not walk back to the Arena.
    g.idle(Duration::from_secs(60)).await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u"]);
    let b = bot(&seen);
    assert_eq!((b.state, b.journey), (BotState::Running, None));
}

#[tokio::test(start_paused = true)]
async fn a_go_to_without_fighting_walks_past_a_monster() {
    let (mut g, run) = in_arena(&["large giant rat"]).await;
    g.expect("st", status(35));
    g.expect("look", arena(&["large giant rat"], 35));
    g.expect("u", room(NARROW_ROAD));
    g.walk_to_with(NARROW_ROAD, None, Some(false)).await;
    g.narrated("Going to Newhaven, Narrow Road, fighting nothing on the way: re-syncing")
        .await;
    g.narrated("Arrived: Newhaven, Narrow Road").await;
    g.idle(Duration::from_secs(30)).await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u"]);
    let b = bot(&seen);
    assert_eq!((b.state, b.journey), (BotState::Running, None));
}

#[tokio::test(start_paused = true)]
async fn a_go_to_without_fighting_does_not_fight_back() {
    let (mut g, run) = in_arena(&["large giant rat"]).await;
    g.expect("st", status(35));
    g.expect(
        "look",
        arena(&["large giant rat"], 35) + &line("The large giant rat lunges at you!", 33),
    );
    g.expect("u", room(NARROW_ROAD));
    g.walk_to_with(NARROW_ROAD, None, Some(false)).await;
    g.narrated("Arrived: Newhaven, Narrow Road").await;
    g.idle(Duration::from_secs(30)).await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u"]);
}

#[tokio::test(start_paused = true)]
async fn fighting_on_the_way_can_be_turned_on_mid_walk() {
    let (mut g, run) = in_arena(&["large giant rat"]).await;
    g.expect("st", status(35));
    g.expect("look", arena(&["large giant rat"], 35));
    g.after_cmd = Some((
        "st".into(),
        ToClient::JourneyFight {
            session: ID.into(),
            fight: true,
        },
    ));
    g.expect("a rat", line(ENGAGED, 35));
    g.walk_to_with(NARROW_ROAD, None, Some(false)).await;
    g.narrated("Going to Newhaven, Narrow Road: fighting on the way")
        .await;
    g.narrated("Fight: large giant rat").await;
    g.expect("look", arena(&[], 35));
    g.expect("u", room(NARROW_ROAD));
    g.output(&kill(35)).await;
    g.narrated("Arrived: Newhaven, Narrow Road").await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat", "look", "u"]);
}

#[tokio::test(start_paused = true)]
async fn fighting_on_the_way_turned_off_mid_fight_walks_on() {
    let (mut g, run) = in_arena(&["large giant rat"]).await;
    g.expect("st", status(35));
    g.expect("look", arena(&["large giant rat"], 35));
    g.expect("a rat", line(ENGAGED, 35));
    g.after_cmd = Some((
        "a rat".into(),
        ToClient::JourneyFight {
            session: ID.into(),
            fight: false,
        },
    ));
    g.expect("u", room(NARROW_ROAD));
    g.walk_to(NARROW_ROAD).await;
    g.narrated("Going to Newhaven, Narrow Road: fighting nothing on the way")
        .await;
    g.narrated("Arrived: Newhaven, Narrow Road").await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat", "u"]);
    assert_eq!(bot(&seen).journey, None);
}

#[tokio::test(start_paused = true)]
async fn walk_to_while_the_bots_look_is_in_flight_walks_once_it_is_answered() {
    // Seen live: the player asked for a walk while the bot's `look` after a kill was out. The
    // walk's first step waits for that answer (one action at a time), then goes.
    let (mut g, run) = in_arena(&["large giant rat"]).await;
    start(&mut g, &["large giant rat"], 35).await;
    g.expect("a rat", line(ENGAGED, 35));
    g.narrated("Fight: large giant rat").await;
    g.after_cmd = Some((
        "look".into(),
        ToClient::WalkTo {
            session: ID.into(),
            map: NARROW_ROAD.0,
            room: NARROW_ROAD.1,
            stop_short: None,
            fight: None,
        },
    ));
    g.expect("look", arena(&[], 35));
    g.expect("u", room(NARROW_ROAD));
    g.output(&kill(35)).await;
    g.narrated("Arrived: Newhaven, Narrow Road").await;
    g.idle(Duration::from_secs(30)).await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat", "look", "u"]);
    assert_eq!(bot(&seen).state, BotState::Running);
}

#[tokio::test(start_paused = true)]
async fn entering_the_realm_starts_the_bot_where_it_stands() {
    // C-054 (`bot.start_on_logon`, on by default): logged on into the Arena, the bot starts
    // at once, re-syncs and plays there; out of the realm again, it stops.
    let clock = Arc::new(wayfarer_brain::FixedClock(
        std::time::UNIX_EPOCH + Duration::from_secs(T0),
    ));
    let brain = wayfarer_brain::Brain::new(world(), clock, None);
    let (mut g, run) = Game::start_brain(SessionState::Logon, arena(&[], 35), brain).await;
    g.expect("st", status(35));
    g.expect("look", arena(&[], 35));
    g.set_state(SessionState::Realm).await;
    g.narrated("Entered the realm: starting the bot").await;
    g.narrated("Waiting here").await;
    g.set_state(SessionState::Menu).await;
    g.narrated("Stopped: the session left the realm").await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look"]);
    assert_eq!(bot(&seen).state, BotState::Stopped);
}

#[tokio::test(start_paused = true)]
async fn the_bot_needs_the_realm() {
    let (mut g, run) = Game::start_with(SessionState::Menu, arena(&[], 35)).await;
    g.bot(BotAction::Start).await;
    assert_eq!(
        g.narration().await,
        "bot: the character is not in the realm"
    );
    // Leaving the realm stops a running bot.
    g.set_state(SessionState::Realm).await;
    g.idle(Duration::from_secs(20)).await;
    start(&mut g, &[], 35).await;
    g.narrated("Waiting here").await;
    g.set_state(SessionState::Menu).await;
    g.narrated("Stopped: the session left the realm").await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look"]);
    assert_eq!(bot(&seen).state, BotState::Stopped);
}

// Log-off under attack (C-027) and the wave 3 follow-ups.

/// A move refused for combat (`exit_combat`): the walk ends where it is.
fn refused_in_combat(hp: i32) -> String {
    line("You may not enter that room while in combat.", hp)
}

#[tokio::test(start_paused = true)]
async fn logging_off_stops_the_bot_answers_ready_to_leave_and_sends_nothing_more() {
    // Nothing attacking: no flee (`flee.rs` has the log-off under attack).
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &[], 35).await;
    g.narrated("Waiting here").await;
    g.send(ToClient::LoggingOff { session: ID.into() }).await;
    g.narrated("Stopped: the gateway is logging off").await;
    let ready = g
        .until(|m| match m {
            ToGateway::ReadyToLeave { session, clean } => Some((session.clone(), *clean)),
            _ => None,
        })
        .await;
    // `bot.log_off` is `hangup` by default.
    assert_eq!(ready, (ID.into(), false));
    // The gateway's `x`, interrupted; a re-sync asked for; the fight going on: nothing goes.
    g.typed("x").await;
    g.output(&line(
        "Your meditation has been interrupted - you may not exit now!",
        33,
    ))
    .await;
    g.send(ToClient::Resync { session: ID.into() }).await;
    // A monster comes in and attacks: still nothing goes.
    for _ in 0..5 {
        g.round("The large giant rat lunges at you!", 31).await;
    }
    g.idle(Duration::from_secs(60)).await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look"]);
    assert_eq!(bot(&seen).state, BotState::Stopped);
    let ready = seen
        .iter()
        .position(|m| matches!(m, ToGateway::ReadyToLeave { .. }))
        .unwrap();
    let after: Vec<_> = seen[ready..]
        .iter()
        .filter(|m| matches!(m, ToGateway::InputLine { .. }))
        .collect();
    assert!(after.is_empty(), "{after:?}");
}

#[tokio::test(start_paused = true)]
async fn logging_off_is_answered_with_no_bot_and_for_an_unknown_session() {
    let (mut g, run) = in_arena(&[]).await;
    for session in [ID, "nobody"] {
        g.send(ToClient::LoggingOff {
            session: session.into(),
        })
        .await;
        let ready = g
            .until(|m| match m {
                ToGateway::ReadyToLeave { session, clean } => Some((session.clone(), *clean)),
                _ => None,
            })
            .await;
        assert_eq!(ready, (session.into(), false));
    }
    let (_, played) = g.close(run).await;
    assert!(played.is_empty());
}

#[tokio::test(start_paused = true)]
async fn after_two_failed_walks_home_it_says_it_could_not_walk_home() {
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &[], 20).await;
    g.expect("u", at_hp(&room(NARROW_ROAD), 20));
    g.expect("rest", format!("You are now resting.\r\n{}", resting(20)));
    g.narrated("Recover: resting to 85% in Newhaven, Narrow Road")
        .await;
    g.idle(Duration::from_secs(20)).await;
    g.expect("d", refused_in_combat(34));
    g.expect("d", refused_in_combat(34));
    g.output(&resting(34)).await;
    let said = g
        .narrated("Rested; could not walk home, waiting here")
        .await;
    assert_eq!(
        said.iter()
            .filter(|n| *n == "Walking to Newhaven, Arena: one step")
            .count(),
        2,
        "{said:?}"
    );
    // Bounded: no third walk.
    g.idle(Duration::from_secs(60)).await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u", "rest", "d", "d"]);
    let b = bot(&seen);
    assert_eq!(b.narration, "Rested; could not walk home, waiting here");
    assert!(
        seen.iter()
            .any(|m| matches!(m, ToGateway::Notice { text, .. }
            if text == "Rested; could not walk home, waiting here")),
        "a notice"
    );
}

#[tokio::test(start_paused = true)]
async fn after_two_interrupted_walks_out_it_warns_that_it_rests_in_a_spawning_room() {
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &[], 20).await;
    g.expect("u", refused_in_combat(20));
    g.expect("u", refused_in_combat(20));
    g.expect("rest", format!("You are now resting.\r\n{}", resting(20)));
    let warning = "Recover: resting in Newhaven, Arena though it spawns: 2 walks to a quiet room \
                   were stopped";
    g.narrated(warning).await;
    g.narrated("Recover: resting to 85% in Newhaven, Arena")
        .await;
    g.idle(Duration::from_secs(30)).await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u", "u", "rest"]);
    let warned: Vec<_> = seen
        .iter()
        .filter_map(|m| match m {
            ToGateway::Warning { text, .. } if text.starts_with("Recover") => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(warned, [warning], "once, as a warning");
}

#[tokio::test(start_paused = true)]
async fn knocked_down_is_not_quiet_time_and_the_quiet_clock_starts_again_when_it_rises() {
    let (mut g, run) = in_arena(&["large giant rat"]).await;
    start(&mut g, &["large giant rat"], 35).await;
    g.expect("a rat", line(ENGAGED, 35));
    g.narrated("Fight: large giant rat").await;
    g.round("You whap large giant rat for 6 damage!", 35).await;
    // Down: no blows of its own for 16 s, only the rat's. Not a lapse: no second attack.
    g.output(&line("You are smashed to the ground!", 33)).await;
    for _ in 0..4 {
        g.round("The large giant rat lunges at you!", 33).await;
    }
    g.output(&line("Slightly dazed you get back onto your feet.", 33))
        .await;
    let up = tokio::time::Instant::now();
    // Quiet from here: 12 s later the fight has lapsed, and it attacks again.
    g.expect("a rat", line(ENGAGED, 33));
    g.idle(Duration::from_secs(11)).await;
    assert_eq!(g.played, ["st", "look", "a rat"], "not yet");
    g.idle(Duration::from_secs(2)).await;
    assert_eq!(g.played, ["st", "look", "a rat", "a rat"]);
    let attacked = g
        .seen
        .iter()
        .filter(|m| matches!(m, ToGateway::InputLine { text, .. } if text == "a rat"))
        .count();
    assert_eq!(attacked, 2);
    assert!(up.elapsed() >= Duration::from_secs(12));
    g.close(run).await;
}

#[tokio::test(start_paused = true)]
async fn a_player_is_no_attacker_without_a_pvp_line_and_does_not_keep_recover_from_resting() {
    // Bob stands in the Arena. Lines of his read like a monster's blows (`mon_dodge_you`, and
    // `mon_miss_builtin`, which takes the verb into the name: `Bob swings`), and HP is low
    // now: Recover rests, out of the Arena as usual.
    let (mut g, run) = in_arena(&["Bob"]).await;
    start(&mut g, &["Bob"], 35).await;
    g.narrated("Waiting here").await;
    g.expect("u", at_hp(&room(NARROW_ROAD), 20));
    g.expect("rest", format!("You are now resting.\r\n{}", resting(20)));
    let blows = [
        "Bob lunges at you, but you dodge out of the way!",
        "Bob swings at you with club.",
    ];
    g.output(&blows.map(|b| line(b, 20)).concat()).await;
    g.narrated("Recover: walking to Newhaven, Narrow Road to rest (Newhaven, Arena spawns)")
        .await;
    g.narrated("Recover: resting to 85% in Newhaven, Narrow Road")
        .await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u", "rest"]);

    // A PvP line makes Bob an attacker: Recover waits for that fight to be over.
    let (mut g, run) = in_arena(&["Bob"]).await;
    start(&mut g, &["Bob"], 35).await;
    g.narrated("Waiting here").await;
    let blows = [
        "Bob moves to attack you!",
        "Bob lunges at you, but you dodge out of the way!",
    ];
    g.output(&blows.map(|b| line(b, 20)).concat()).await;
    g.idle(Duration::from_secs(5)).await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look"]);
}

#[tokio::test(start_paused = true)]
async fn in_combat_goes_false_in_the_snapshot_when_the_fight_lapses() {
    let blow = "You whap large giant rat for 6 damage!";
    let history = format!(
        "{}{}{}",
        arena(&["large giant rat"], 35),
        line(ENGAGED, 35),
        line(blow, 35)
    );
    let (mut g, run) = Game::start_with(SessionState::Realm, history).await;
    // The re-sync, then the fight goes on for a while.
    g.idle(Duration::from_secs(10)).await;
    for _ in 0..3 {
        g.round(blow, 34).await;
    }
    assert_eq!(as_ui_sees(&g.seen).in_combat, Some(true));
    // Then silence, no `*Combat Off*`: the last blow was 4 s ago.
    g.idle(Duration::from_secs(7)).await;
    assert_eq!(as_ui_sees(&g.seen).in_combat, Some(true), "not yet");
    g.idle(Duration::from_secs(2)).await;
    assert_eq!(as_ui_sees(&g.seen).in_combat, Some(false));
    // A new fight sets it again.
    g.output(&line(ENGAGED, 34)).await;
    g.idle(Duration::from_secs(1)).await;
    assert_eq!(as_ui_sees(&g.seen).in_combat, Some(true));
    g.close(run).await;
}

// The policies, on the world pack.

#[test]
fn the_arena_spawns_and_the_narrow_road_is_where_to_rest() {
    let a = atlas();
    let anyone = wayfarer_world::Traveller::anyone();
    assert!(policy::spawns_here(&a, Some(ARENA), true));
    assert!(!policy::spawns_here(&a, Some(NARROW_ROAD), true));
    // Not sure where it is: as if it spawned.
    assert!(policy::spawns_here(&a, Some(NARROW_ROAD), false));
    // With `health.rest_quiet_room` on.
    assert_eq!(
        policy::rest_at(&a, Some(ARENA), true, &anyone, true),
        RestAt::Walk(NARROW_ROAD)
    );
    assert_eq!(
        policy::rest_at(&a, Some(NARROW_ROAD), true, &anyone, true),
        RestAt::Here
    );
    assert_eq!(
        policy::rest_at(&a, None, false, &anyone, true),
        RestAt::HereAnyway
    );
    // Off (the default, C-053): where it stands, a lair or an arena too.
    assert_eq!(
        policy::rest_at(&a, Some(ARENA), true, &anyone, false),
        RestAt::Here
    );
}

#[test]
fn no_rest_is_walked_into_a_players_house() {
    // Slum Street, Bend (1:1096) spawns; north of it is a house (15:874) the pack has no name
    // for, which the graph leaves out (C-053): the quiet room is elsewhere, or none.
    let a = atlas();
    let anyone = wayfarer_world::Traveller::anyone();
    let bend = (1, 1096);
    let house = a
        .graph
        .edges(bend)
        .iter()
        .find(|e| e.to == (15, 874))
        .unwrap();
    assert!(!anyone.can_take(house));
    match policy::rest_at(&a, Some(bend), true, &anyone, true) {
        RestAt::Walk(k) => assert!(!a.graph.room(k).unwrap().name.is_empty(), "{k:?}"),
        RestAt::Here | RestAt::HereAnyway => {}
    }
}

#[test]
fn targets_are_hostile_attackers_first_and_never_skipped() {
    let ms = &atlas().monsters;
    assert!(policy::hostile(ms, "large giant rat", None));
    assert!(!policy::hostile(ms, "healer", None), "an NPC");
    assert!(!policy::hostile(ms, "Thornwyn", None), "no such monster");
    // C-129: a name two records share, one Neutral (the slums' crazed lunatic) and one Neutral
    // Evil (the Warped Asylum's), is settled by the colour the room view gave it.
    assert!(policy::ambiguous(ms, "crazed lunatic"));
    assert!(!policy::ambiguous(ms, "large giant rat"));
    assert!(!policy::hostile(ms, "crazed lunatic", None));
    assert!(policy::hostile(
        ms,
        "crazed lunatic",
        Some(NameColour::Evil)
    ));
    assert!(!policy::hostile(
        ms,
        "crazed lunatic",
        Some(NameColour::GoodOrNeutral)
    ));
    // A colour no record explains falls back to every record.
    assert!(!policy::hostile(
        ms,
        "crazed lunatic",
        Some(NameColour::Lawful)
    ));
    // One record, evil: a colour changes nothing.
    assert!(policy::hostile(
        ms,
        "large giant rat",
        Some(NameColour::Evil)
    ));
    assert!(policy::hostile(
        ms,
        "large giant rat",
        Some(NameColour::GoodOrNeutral)
    ));
    let colours = BTreeMap::new();
    let here: Vec<String> = ["healer", "large giant rat", "fat giant rat"]
        .map(String::from)
        .to_vec();
    let none = BTreeSet::new();
    let rules = wayfarer_world::MonsterRules::defaults();
    assert_eq!(
        policy::target(ms, &rules, &here, &[], &none, &colours),
        Some("large giant rat")
    );
    let attackers = vec!["fat giant rat".to_owned()];
    assert_eq!(
        policy::target(ms, &rules, &here, &attackers, &none, &colours),
        Some("fat giant rat")
    );
    let skip: BTreeSet<String> = ["fat giant rat".to_owned()].into();
    assert_eq!(
        policy::target(ms, &rules, &here, &attackers, &skip, &colours),
        Some("large giant rat")
    );
    assert!(policy::is_one_of(
        ms,
        "fat giant rat",
        &["giant rat".into()]
    ));
}

/// The bot says in a few words what it is doing, for the Parties panel (C-046).
#[tokio::test(start_paused = true)]
async fn the_bot_says_what_it_is_doing() {
    let (mut g, run) = in_arena(&["large giant rat"]).await;
    start(&mut g, &["large giant rat"], 35).await;
    g.expect("a rat", line(ENGAGED, 35));
    g.narrated("Fight: large giant rat").await;
    let (seen, _) = g.close(run).await;
    assert_eq!(
        bot(&seen).doing.as_deref(),
        Some("attacking large giant rat")
    );

    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &[], 20).await;
    g.expect("u", at_hp(&room(NARROW_ROAD), 20));
    g.narrated("Recover: walking to Newhaven, Narrow Road to rest (Newhaven, Arena spawns)")
        .await;
    let (seen, _) = g.close(run).await;
    assert_eq!(bot(&seen).doing.as_deref(), Some("walking to rest"));

    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &[], 20).await;
    g.expect("u", at_hp(&room(NARROW_ROAD), 20));
    g.expect("rest", format!("You are now resting.\r\n{}", resting(20)));
    g.narrated("Recover: resting to 85% in Newhaven, Narrow Road")
        .await;
    g.bot(BotAction::Pause).await;
    g.narrated("Stopped: asked to pause").await;
    let (seen, _) = g.close(run).await;
    // Off: nothing.
    assert_eq!(bot(&seen).doing, None);
}

/// From the Arena, a Go to the Village Entrance (`u`, `e`, `e`) paused once `u` has gone.
async fn paused_on_a_go_to(g: &mut Game) {
    start(g, &[], 35).await;
    g.narrated("Waiting here").await;
    g.expect("u", room(NARROW_ROAD));
    g.after_cmd = Some((
        "u".into(),
        ToClient::BotControl {
            session: ID.into(),
            action: BotAction::Pause,
        },
    ));
    g.walk_to(VILLAGE_ENTRANCE).await;
    g.narrated("Paused: asked to pause").await;
    // Paused: the walk stopped after its move in flight, and nothing more goes.
    g.idle(Duration::from_secs(30)).await;
}

#[tokio::test(start_paused = true)]
async fn pause_on_a_go_to_keeps_it_and_resume_walks_on() {
    let (mut g, run) = in_arena(&[]).await;
    paused_on_a_go_to(&mut g).await;
    // ►: re-sync, then on from where the walk stopped.
    g.expect("st", status(35));
    g.expect("look", room(NARROW_ROAD));
    g.expect("e", room(NARROW_PATH));
    g.expect("e", room(VILLAGE_ENTRANCE));
    g.bot(BotAction::Resume).await;
    g.narrated("Resuming: re-syncing").await;
    g.walk_narrated("Arrived: Newhaven, Village Entrance").await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u", "st", "look", "e", "e"]);
    let b = bot(&seen);
    assert_eq!((b.state, b.journey), (BotState::Running, None));
}

#[tokio::test(start_paused = true)]
async fn stop_while_paused_on_a_go_to_drops_it_and_the_bot_stays_off() {
    let (mut g, run) = in_arena(&[]).await;
    paused_on_a_go_to(&mut g).await;
    g.bot(BotAction::Stop).await;
    g.narrated("Stopped: asked to stop").await;
    g.idle(Duration::from_secs(30)).await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u"]);
    let b = bot(&seen);
    assert_eq!((b.state, b.journey), (BotState::Stopped, None));
}

#[tokio::test(start_paused = true)]
async fn a_go_to_with_the_bot_off_turns_it_on() {
    let (mut g, run) = in_arena(&[]).await;
    g.expect("st", status(35));
    g.expect("look", arena(&[], 35));
    g.expect("u", room(NARROW_ROAD));
    g.walk_to(NARROW_ROAD).await;
    g.narrated("Going to Newhaven, Narrow Road: re-syncing")
        .await;
    g.narrated("Arrived: Newhaven, Narrow Road").await;
    g.idle(Duration::from_secs(30)).await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u"]);
    let b = bot(&seen);
    assert_eq!((b.state, b.journey), (BotState::Running, None));
}

/// A line only a Quicksilver 1.20 server prints: the session knows it plays 1.20 (C-064).
const QS120_LINE: &str = "It requires 75 strength to wield well (you have 92).";

fn meditating(hp: i32) -> String {
    resting(hp).replace("(Resting)", "(Meditating)")
}

/// On 1.20 (C-067) the bot meditates where it would rest: Meditate gives rest's HP and five
/// times the standing mana.
#[tokio::test(start_paused = true)]
async fn on_1_20_it_meditates_where_it_would_rest() {
    let (mut g, run) = in_arena(&[]).await;
    g.output(&line(QS120_LINE, 35)).await;
    start(&mut g, &[], 20).await;
    g.expect("u", at_hp(&room(NARROW_ROAD), 20));
    g.expect(
        "meditate",
        format!("You are now meditating.\r\n{}", meditating(20)),
    );
    g.narrated("Recover: meditating to 85% in Newhaven, Narrow Road")
        .await;
    g.output(&meditating(26)).await;
    g.idle(Duration::from_secs(10)).await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u", "meditate"]);
}

/// A character without Meditate gets no answer to `meditate`: it rests from then on.
#[tokio::test(start_paused = true)]
async fn on_1_20_without_meditate_it_rests() {
    let (mut g, run) = in_arena(&[]).await;
    g.output(&line(QS120_LINE, 35)).await;
    start(&mut g, &[], 20).await;
    g.expect("u", at_hp(&room(NARROW_ROAD), 20));
    g.expect("meditate", prompt(20));
    g.expect("rest", format!("You are now resting.\r\n{}", resting(20)));
    g.narrated("Recover: resting to 85% in Newhaven, Narrow Road")
        .await;
    g.idle(Duration::from_secs(10)).await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u", "meditate", "rest"]);
}

/// Another player's line and its prompt between `meditate` going and its echo is not the
/// answer: the bot does not take the character for one without Meditate and rest (C-139).
#[tokio::test(start_paused = true)]
async fn on_1_20_a_prompt_before_the_echo_does_not_answer_meditate() {
    let (mut g, run) = in_arena(&[]).await;
    g.output(&line(QS120_LINE, 35)).await;
    start(&mut g, &[], 20).await;
    g.expect("u", at_hp(&room(NARROW_ROAD), 20));
    g.before_echo = Some(("meditate".into(), line("Lexi kneels to meditate.", 20)));
    g.expect(
        "meditate",
        format!("You are now meditating.\r\n{}", meditating(20)),
    );
    g.narrated("Recover: meditating to 85% in Newhaven, Narrow Road")
        .await;
    g.output(&meditating(26)).await;
    g.idle(Duration::from_secs(10)).await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u", "meditate"]);
}

/// On 1.20 a rest that ends by itself at full HP (the prompt loses its mark, no line) is
/// over, not interrupted: nothing is sent again. One that ends short of full is taken up again.
#[tokio::test(start_paused = true)]
async fn on_1_20_a_rest_that_ends_at_full_hp_is_not_sent_again() {
    let (mut g, run) = in_arena(&[]).await;
    g.output(&line(QS120_LINE, 35)).await;
    start(&mut g, &[], 20).await;
    g.expect("u", at_hp(&room(NARROW_ROAD), 20));
    g.expect("meditate", prompt(20));
    g.expect("rest", format!("You are now resting.\r\n{}", resting(20)));
    g.narrated("Recover: resting to 85% in Newhaven, Narrow Road")
        .await;
    g.idle(Duration::from_secs(5)).await;
    // Something ends it at 24 of 35: rest again.
    g.expect("rest", format!("You are now resting.\r\n{}", resting(24)));
    g.output(&prompt(24)).await;
    g.idle(Duration::from_secs(10)).await;
    // It ends by itself at 35 of 35: rested; it walks back down to the Arena.
    g.expect("d", arena(&[], 35));
    g.output(&prompt(35)).await;
    g.idle(Duration::from_secs(10)).await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u", "meditate", "rest", "rest", "d"]);
}

/// C-090, the ice golems in the Tower: monsters fighting the party in the room, none of them in
/// the character's room view, are fought all the same. Here a party member attacks a rat
/// the bot never saw come in.
#[tokio::test(start_paused = true)]
async fn a_monster_seen_fighting_someone_else_in_the_room_is_fought() {
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &[], 35).await;
    g.narrated("Waiting here").await;
    g.expect("a rat", line(ENGAGED, 35));
    g.output(&line("Rocco moves to attack fat giant rat.", 35))
        .await;
    g.narrated("Fight: fat giant rat").await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat"]);
}

/// C-095: an attack lost to confusion ("You fumble in confusion!", the spell's own text) goes
/// again, and is not taken for a refusal.
#[tokio::test(start_paused = true)]
async fn an_attack_lost_to_confusion_goes_again() {
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &["large giant rat"], 35).await;
    g.expect("a rat", line("You fumble in confusion!", 35));
    g.expect("a rat", line(ENGAGED, 35));
    g.narrated("Confused: \"a rat\" was lost, sending it again (1/5)")
        .await;
    let mut attacks = 1;
    g.until(|m| match m {
        ToGateway::InputLine { text, .. } if text == "a rat" => {
            attacks += 1;
            (attacks == 2).then_some(())
        }
        _ => None,
    })
    .await;
    g.freeze();
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat", "a rat"]);
}

/// C-108: afraid ("You are too afraid!", the Flee ability: no attack, no cast until it wears
/// off), the bot waits a round before it tries again, not at once over and over (Penny sent
/// 7,800 attacks in the 27 seconds a terror beast's shriek lasted).
#[tokio::test(start_paused = true)]
async fn afraid_the_bot_waits_a_round_before_it_attacks_again() {
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &["large giant rat"], 35).await;
    g.expect("a rat", line("You are too afraid!", 35));
    g.narrated("Fight: too afraid to attack, waiting for the fear to pass")
        .await;
    g.idle(Duration::from_secs(4)).await;
    let attacks = g
        .seen
        .iter()
        .filter(|m| matches!(m, ToGateway::InputLine { text, .. } if text == "a rat"))
        .count();
    assert_eq!(attacks, 1, "attacked again while afraid");
    g.expect("a rat", line(ENGAGED, 35));
    g.narrated("Fight: large giant rat").await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat", "a rat"]);
}

/// C-095: a move lost to confusion goes again, and the walk arrives.
#[tokio::test(start_paused = true)]
async fn a_move_lost_to_confusion_goes_again() {
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &[], 35).await;
    g.narrated("Waiting here").await;
    g.expect("u", line("You look around stupidly and do nothing!", 35));
    g.expect("u", room(NARROW_ROAD));
    g.walk_to(NARROW_ROAD).await;
    g.narrated("Arrived: Newhaven, Narrow Road").await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "u", "u"]);
}

/// C-095: lost five times in a row (asleep, say), the move is given up as held: the walk
/// stops without the exit marked refused.
#[tokio::test(start_paused = true)]
async fn a_move_lost_five_times_is_given_up_as_held() {
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &[], 35).await;
    g.narrated("Waiting here").await;
    for _ in 0..=wayfarer_brain::LOST_TRIES {
        g.expect("u", line("You are fast asleep.", 35));
    }
    g.walk_to(NARROW_ROAD).await;
    g.narrated("Confused: \"u\" was lost, sending it again (5/5)")
        .await;
    g.narrated("Stopped walking: `u` lost to confusion").await;
    // Held: the Go to waits a moment and goes again, as after a stun (C-082).
    g.narrated("Can't move for now: waiting a moment").await;
    g.freeze();
    let (seen, played) = g.close(run).await;
    assert_eq!(played.iter().filter(|c| *c == "u").count(), 6, "{played:?}");
    assert!(
        !seen
            .iter()
            .any(|m| matches!(m, ToGateway::Notice { text, .. } if text.contains("refused"))),
        "the exit is not marked refused"
    );
}

/// C-129: the Warped Asylum's crazed lunatic (Neutral Evil, 275 exp) shares its name with the
/// slums' (Neutral). The room view colours the name as the game does: bright magenta, the names
/// colour, is the evil one, and the bot fights it; cyan is good or neutral, and it does not; a
/// view with no colours at all cannot tell, and the bot says so once.
const WARPED_ASYLUM: Key = (9, 1183);

fn asylum(name_sgr: Option<&str>, hp: i32) -> String {
    let text = room(WARPED_ASYLUM);
    let title = "\x1b[1;36mWarped Asylum\r\n";
    let at = text.find(title).unwrap() + title.len();
    let also = match name_sgr {
        Some(sgr) => {
            format!("\x1b[0;35mAlso here: \x1b[{sgr}mcrazed lunatic\x1b[0m\x1b[0;35m.\r\n")
        }
        None => "Also here: crazed lunatic.\r\n".to_owned(),
    };
    at_hp(&format!("{}{also}{}", &text[..at], &text[at..]), hp)
}

async fn in_asylum(name_sgr: Option<&str>) -> (Game, Run) {
    let (mut g, run) = Game::start_with(SessionState::Realm, asylum(name_sgr, 35)).await;
    g.idle(Duration::from_secs(20)).await;
    g.expect("st", status(35));
    g.expect("look", asylum(name_sgr, 35));
    g.bot(BotAction::Start).await;
    g.narrated("Starting in Warped Asylum: re-syncing").await;
    (g, run)
}

#[tokio::test(start_paused = true)]
async fn a_monster_whose_colour_says_evil_is_fought_though_its_name_has_a_neutral_twin() {
    let (mut g, run) = in_asylum(Some("1;35")).await;
    g.expect("a lunatic", line(ENGAGED, 35));
    g.narrated("Fight: crazed lunatic").await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a lunatic"]);
}

#[tokio::test(start_paused = true)]
async fn a_monster_whose_colour_says_good_or_neutral_is_left_alone() {
    let (mut g, run) = in_asylum(Some("0;36")).await;
    g.narrated("Waiting here").await;
    g.idle(Duration::from_secs(30)).await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look"]);
    assert!(
        !notices(&seen).iter().any(|n| n.starts_with("Not fighting")),
        "{:?}",
        notices(&seen)
    );
}

#[tokio::test(start_paused = true)]
async fn a_shared_name_the_view_did_not_colour_is_not_fought_and_said_once() {
    let (mut g, run) = in_asylum(None).await;
    g.narrated(
        "Not fighting crazed lunatic: two monsters share the name and the room did not show which",
    )
    .await;
    g.idle(Duration::from_secs(30)).await;
    let (seen, played) = g.close(run).await;
    assert_eq!(played, ["st", "look"]);
    let all = notices(&seen);
    let said: Vec<&String> = all
        .iter()
        .filter(|n| n.starts_with("Not fighting"))
        .collect();
    assert_eq!(said.len(), 1, "{:?}", notices(&seen));
}

/// C-136, the Volcanic Chamber (silver-mirror, 2026-11-28): `a dragon` went to the adult red
/// dragon, listed first, whatever the bot meant; its "no effect" skipped every dragon in turn.
/// Here the weapon does nothing to the large giant rat, and the fat giant rat after it is
/// attacked by a word that is its own (`a fat`), not `a rat`, which is the large one's.
#[tokio::test(start_paused = true)]
async fn no_effect_on_the_first_does_not_skip_the_others() {
    let (mut g, run) = in_arena(&[]).await;
    let both = ["large giant rat", "fat giant rat"];
    start(&mut g, &both, 35).await;
    g.expect(
        "a rat",
        line("Your weapon has no effect against this monster!", 35),
    );
    g.expect("look", arena(&both, 35));
    g.expect("a fat", line(ENGAGED, 35));
    g.narrated("Fight: fat giant rat").await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat", "look", "a fat"]);
}

/// C-136: the bot's word picks out the monster in the room. Rocco's `bash dragon` at the young
/// red dragon was the adult's; with the fat giant rat listed first, the large one is `a large`.
#[tokio::test(start_paused = true)]
async fn the_attack_word_picks_out_the_target_from_those_listed_before_it() {
    let (mut g, run) = in_arena(&[]).await;
    let both = ["fat giant rat", "large giant rat"];
    start(&mut g, &both, 35).await;
    g.expect(
        "a rat",
        line("Your weapon has no effect against this monster!", 35),
    );
    g.expect("look", arena(&both, 35));
    g.expect("a large", line(ENGAGED, 35));
    g.narrated("Fight: large giant rat").await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat", "look", "a large"]);
}

/// C-136: Rocco lay down to rest in the Volcanic Chamber, nothing attacking him, while the
/// dragons his weapon could not hurt burned the rest of the party. With a monster here that
/// was seen fighting, no rest starts; once it is dead, the rest goes.
#[tokio::test(start_paused = true)]
async fn no_rest_starts_while_a_fight_goes_on_in_the_room() {
    let (mut g, run) = in_arena(&[]).await;
    start(&mut g, &["large giant rat"], 20).await;
    g.expect(
        "a rat",
        line("Your weapon has no effect against this monster!", 20),
    );
    g.expect("look", arena(&["large giant rat"], 20));
    g.output(&line("Rocco moves to attack large giant rat.", 20))
        .await;
    g.narrated("Recover: not resting while large giant rat fights here")
        .await;
    // Nor a walk away to rest (these settings rest in a quiet room).
    g.idle(Duration::from_secs(30)).await;
    // The party kills it: the fight is over, and Recover goes to rest.
    g.expect("u", room(NARROW_ROAD));
    g.output(&line(
        "The giant rat falls to the ground with a tortured squeak.",
        20,
    ))
    .await;
    g.narrated("Recover: walking to Newhaven, Narrow Road to rest (Newhaven, Arena spawns)")
        .await;
    let (_, played) = g.close(run).await;
    assert_eq!(played, ["st", "look", "a rat", "look", "u"]);
}
