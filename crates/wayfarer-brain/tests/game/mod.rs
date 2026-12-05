//! The fake gateway, and behind it the game, that the walking and fighting tests run against
//! (`walk.rs`, `fight.rs`): its session answers each command the brain sends like the game,
//! from a script: rooms cut from the `room-walk` capture where it has them, rooms made from the
//! world pack where it doesn't, and the game's texts. On a paused clock.
//!
//! The world is the pack built from `tests/fixtures/world` (shared with wayfarer-world's tests,
//! `common::pack_path`); each test process loads it once (about half a second: the game
//! texts' patterns and the room graph).

#![allow(dead_code)]

pub mod arena;
#[path = "../../../wayfarer-world/tests/common/mod.rs"]
pub mod common;

use std::collections::VecDeque;
pub use std::sync::Arc;
use std::sync::OnceLock;
pub use std::time::Duration;
use std::time::UNIX_EPOCH;

use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use wayfarer_brain::{Brain, BrainError, ChannelLink, FixedClock, RESYNC_COMMANDS, World};
pub use wayfarer_proto::{
    CharacterState, Chunk, RoomKey, SessionInfo, SessionState, ToClient, ToGateway,
};
pub use wayfarer_world::{Key, WorldPack};

/// The brain tests' settings: `text` (a character file) over "my defaults" of
/// `health.rest_quiet_room` on and `bot.start_on_logon` off. The scripts were written for
/// walking to a quiet room to rest, the default before C-053, and for a bot that starts only
/// when asked, before C-054; a test of either default turns it back.
pub fn test_settings(text: &str) -> wayfarer_settings::Settings {
    use wayfarer_settings::{Layer, Overrides, Settings};
    // The blessings' status-screen check is off: the scripts would have to answer its `st`.
    let quiet = Overrides::parse(
        "[health]\nrest_quiet_room = true\n[bot]\nstart_on_logon = false\n\
         [spells]\nbless_check_seconds = 0\n",
    )
    .unwrap();
    let over = Overrides::parse(text).unwrap();
    Settings::resolve(&[(Layer::Mine, &quiet), (Layer::Character, &over)]).unwrap()
}

pub const ID: &str = "aldric";
/// How long a wait for a message may run on the paused clock before the test fails (C-088): an
/// hour of game time. The longest wait of a passing test is over ten minutes (`task.rs`, an
/// arena's delay three times); reaching the limit takes a second or two of real time.
pub const WAIT_LIMIT: Duration = Duration::from_secs(3600);
/// The wall clock's start in the tests: 2026-10-19T12:00:00Z.
pub const T0: u64 = 1_792_411_200;
/// A script answer that sends no output: the command's answer came with an earlier one.
pub const NOTHING: &str = "\0";
pub const PROMPT: &str = "\x1b[79D\x1b[K\x1b[0;37m[HP=35\x1b[0;37m]:";

pub const VILLAGE_ENTRANCE: Key = (1, 2140);
pub const WEAPONS_SHOP: Key = (1, 2141);
pub const NARROW_PATH: Key = (1, 2143);
pub const NARROW_ROAD: Key = (1, 2146);
pub const ARENA: Key = (1, 2150);
/// North of the Arena, through its door.
pub const BEYOND_ARENA: Key = (1, 2152);

pub fn world() -> World {
    static WORLD: OnceLock<World> = OnceLock::new();
    WORLD
        .get_or_init(|| {
            let pack = WorldPack::open(common::pack_path()).unwrap();
            World::from_pack(pack).unwrap()
        })
        .clone()
}

pub fn atlas() -> Arc<wayfarer_brain::Atlas> {
    world().atlas.unwrap()
}

pub fn capture() -> &'static str {
    static RAW: OnceLock<String> = OnceLock::new();
    RAW.get_or_init(|| {
        let raw = std::fs::read(common::repo("tests/fixtures/captures/room-walk/raw.bin")).unwrap();
        wayfarer_world::cp437::decode(&raw)
    })
}

/// The rooms taken from the capture (each shown there under a name no other room there has).
pub const CAPTURED: [Key; 5] = [
    VILLAGE_ENTRANCE,
    WEAPONS_SHOP,
    NARROW_PATH,
    NARROW_ROAD,
    ARENA,
];

/// A room as the game shows it after a move: from the capture for the Newhaven rooms it
/// walks through, else made from the pack (title, a line of description, the exits it lists).
pub fn room(k: Key) -> String {
    let a = atlas();
    let name = &a.graph.room(k).unwrap().name;
    let raw = capture();
    let title = format!("\x1b[1;36m{name}\r\n");
    if CAPTURED.contains(&k) {
        let at = raw.find(&title).unwrap();
        let rest = &raw[at..];
        let end = rest.find("]:").unwrap() + 2;
        return format!("\x1b[0;37;40m\x1b[79D\x1b[K{}", &rest[..end]);
    }
    let (always, _) = a.graph.listed_exits(k);
    const LONG: [&str; 10] = [
        "north",
        "south",
        "east",
        "west",
        "northeast",
        "northwest",
        "southeast",
        "southwest",
        "up",
        "down",
    ];
    let exits: Vec<&str> = always.iter().map(|d| LONG[usize::from(d)]).collect();
    format!(
        "\x1b[0;37;40m\x1b[79D\x1b[K{title}\x1b[79D\x1b[K\x1b[0;37;40m    Somewhere in the realm.\r\n\
         \x1b[0;32mObvious exits: {}\r\n{PROMPT}",
        exits.join(", ")
    )
}

/// An inventory screen with `items`, as the game lists them ("padded vest (Torso), 3 potion of
/// levitation"), then the prompt: what the character carries, for the exits that ask for an item.
pub fn inventory(items: &str) -> String {
    format!(
        "\x1b[0;37;40m\x1b[79D\x1b[KYou are carrying {items}\r\nYou have no keys.\r\n\
         Wealth: 0 copper farthings\r\nEncumbrance: 500/2400 - Light [20%]\r\n{PROMPT}"
    )
}

/// A line of the game's, then the prompt.
pub fn says(line: &str) -> String {
    format!("\x1b[1;31;40m{line}\r\n{PROMPT}")
}

pub fn info(state: SessionState, last_seq: u64) -> SessionInfo {
    SessionInfo {
        id: ID.into(),
        name: "Aldric".into(),
        server: "bbs.example.org:23".into(),
        state,
        last_seq,
    }
}

pub type Run = JoinHandle<(Brain, Result<(), BrainError>)>;

/// The gateway, and behind it the game: each command the brain sends is checked against the
/// script and answered with the script's text.
pub struct Game {
    pub tx: Option<mpsc::Sender<ToClient>>,
    pub rx: mpsc::Receiver<ToGateway>,
    pub log: Vec<Chunk>,
    /// Everything the brain sent, in order.
    pub seen: Vec<ToGateway>,
    /// (command, answer) in the order the brain must send them.
    pub script: VecDeque<(String, String)>,
    /// What the gateway says right after the brain's next command goes, before its answer: a
    /// line the player typed (`sent`), a session state.
    pub after_next: Option<ToClient>,
    /// The same, after the brain's command `.0` (the first one to go).
    pub after_cmd: Option<(String, ToClient)>,
    /// Text the game shows after the brain's command `.0` goes and before its echo: another
    /// player's line with its prompt (`Lexi kneels to meditate.`).
    pub before_echo: Option<(String, String)>,
    /// The brain's messages read while a command was in flight, still to be acted on.
    pub pending: VecDeque<ToGateway>,
    pub state: SessionState,
    /// The commands the script answered, in order: the walker's (the re-sync's are answered
    /// with a bare prompt and left out).
    pub played: Vec<String>,
    /// A move may go while another is in flight (Task's pipelined legs): one at most, and only
    /// a direction.
    pub pipelining: bool,
    /// The game has stopped answering (see [`Game::freeze`]): lines the brain sends are kept in
    /// `seen` and nothing more.
    pub frozen: bool,
    /// The last prompt the game showed, for answers that end in the prompt as it stands.
    last_prompt: String,
    /// The moves that went while another was in flight.
    pub ahead: Vec<String>,
    /// The game walks the map (C-084): a direction the script has no line for moves the
    /// character from this room along the pack's exit and answers with the room it reaches.
    pub map_at: Option<Key>,
}

/// A direction command, as a pipelined move is.
pub fn is_direction(text: &str) -> bool {
    [
        "n",
        "s",
        "e",
        "w",
        "ne",
        "nw",
        "se",
        "sw",
        "u",
        "d",
        "north",
        "south",
        "east",
        "west",
        "northeast",
        "northwest",
        "southeast",
        "southwest",
        "up",
        "down",
    ]
    .contains(&text)
}

impl Game {
    /// A brain attached to a session whose history shows `start` and a prompt.
    pub async fn start(state: SessionState, start: Key) -> (Game, Run) {
        Game::start_with(state, room(start)).await
    }

    /// A brain attached to a session whose history is `history` (ending in a prompt).
    pub async fn start_with(state: SessionState, history: String) -> (Game, Run) {
        let (mut g, run) = Game::start_lost(state, history).await;
        g.until(|m| matches!(m, ToGateway::MapView { .. }).then_some(()))
            .await;
        (g, run)
    }

    /// The same, for a history that need not show a room: no map view is waited for.
    pub async fn start_lost(state: SessionState, history: String) -> (Game, Run) {
        let clock = FixedClock(UNIX_EPOCH + Duration::from_secs(T0));
        let brain = Brain::new(world(), Arc::new(clock), None).with_settings(test_settings(""));
        Game::start_brain(state, history, brain).await
    }

    /// `brain` attached to a session whose history is `history`, once the catch-up's whole
    /// snapshot is out.
    pub async fn start_brain(state: SessionState, history: String, brain: Brain) -> (Game, Run) {
        Game::start_brain_with(state, history, brain, None).await
    }

    /// The same, with `early` sent right after the welcome: before the catch-up is answered,
    /// as a UI's `state_request` can be.
    pub async fn start_brain_with(
        state: SessionState,
        history: String,
        mut brain: Brain,
        early: Option<ToClient>,
    ) -> (Game, Run) {
        let (to_gateway, rx) = mpsc::channel(4096);
        let (tx, from_gateway) = mpsc::channel(4096);
        let run = tokio::spawn(async move {
            let mut link = ChannelLink::new(to_gateway, from_gateway);
            let result = brain.run(&mut link).await;
            (brain, result)
        });
        let mut g = Game {
            tx: Some(tx),
            rx,
            log: Vec::new(),
            seen: Vec::new(),
            script: VecDeque::new(),
            after_next: None,
            after_cmd: None,
            before_echo: None,
            pending: VecDeque::new(),
            state,
            played: Vec::new(),
            pipelining: false,
            frozen: false,
            last_prompt: PROMPT.to_owned(),
            ahead: Vec::new(),
            map_at: None,
        };
        g.log.push(Chunk {
            seq: 1,
            text: history,
        });
        let hello = g.rx.recv().await;
        assert!(matches!(hello, Some(ToGateway::Hello { .. })), "{hello:?}");
        g.send(ToClient::Welcome {
            protocol: wayfarer_proto::PROTOCOL,
            server_build: "test".into(),
            sessions: vec![info(state, 1)],
        })
        .await;
        if let Some(msg) = early {
            g.send(msg).await;
        }
        // The catch-up's whole snapshot.
        g.until(|m| matches!(m, ToGateway::Character { .. }).then_some(()))
            .await;
        (g, run)
    }

    pub async fn send(&self, msg: ToClient) {
        if let Some(tx) = &self.tx {
            tx.send(msg).await.unwrap();
        }
    }

    pub async fn output(&mut self, text: &str) {
        let tail = text.rsplit("\r\n").next().unwrap_or(text);
        if tail.contains("[HP=") {
            self.last_prompt = tail.to_owned();
        }
        let seq = self.log.len() as u64 + 1;
        self.log.push(Chunk {
            seq,
            text: text.into(),
        });
        self.send(ToClient::Output {
            session: ID.into(),
            seq,
            text: text.into(),
        })
        .await;
    }

    /// What the player typed: the gateway's `sent`, then the echo.
    pub async fn typed(&mut self, text: &str) {
        self.send(ToClient::Sent {
            session: ID.into(),
            seq: self.log.len() as u64,
            text: text.into(),
        })
        .await;
    }

    pub fn expect(&mut self, command: &str, answer: impl Into<String>) {
        self.script.push_back((command.into(), answer.into()));
    }

    pub async fn walk_to(&self, to: Key) {
        self.walk_to_short(to, None).await;
    }

    /// `walk_to` with its `stop_short`.
    pub async fn walk_to_short(&self, to: Key, stop_short: Option<bool>) {
        self.walk_to_with(to, stop_short, None).await;
    }

    /// `walk_to` with its `stop_short` and `fight`.
    pub async fn walk_to_with(&self, to: Key, stop_short: Option<bool>, fight: Option<bool>) {
        self.send(ToClient::WalkTo {
            session: ID.into(),
            map: to.0,
            room: to.1,
            stop_short,
            fight,
        })
        .await;
    }

    pub async fn set_state(&mut self, state: SessionState) {
        self.state = state;
        self.send(ToClient::SessionState {
            session: ID.into(),
            state,
        })
        .await;
    }

    /// Act on the brain's next message as the gateway and the game would; `None` once the
    /// brain has gone.
    pub async fn next(&mut self) -> Option<ToGateway> {
        let msg = match self.pending.pop_front() {
            Some(m) => m,
            None => self.rx.recv().await?,
        };
        self.seen.push(msg.clone());
        match &msg {
            ToGateway::HistoryRequest { after_seq, .. } => {
                let after = after_seq.unwrap_or(0);
                let chunks: Vec<Chunk> =
                    self.log.iter().filter(|c| c.seq > after).cloned().collect();
                let from_seq = chunks.first().map_or(self.log.len() as u64 + 1, |c| c.seq);
                self.send(ToClient::History {
                    session: ID.into(),
                    from_seq,
                    chunks,
                })
                .await;
            }
            ToGateway::InputLine { text, .. } => {
                assert_eq!(
                    self.state,
                    SessionState::Realm,
                    "{text:?} sent outside the realm"
                );
                self.send(ToClient::Sent {
                    session: ID.into(),
                    seq: self.log.len() as u64,
                    text: text.clone(),
                })
                .await;
                let after = match &self.after_cmd {
                    Some((cmd, _)) if cmd == text => self.after_cmd.take().map(|(_, m)| m),
                    _ => self.after_next.take(),
                };
                if let Some(msg) = after {
                    if let ToClient::SessionState { state, .. } = msg {
                        self.state = state;
                    }
                    self.send(msg).await;
                }
                if let Some((_, stray)) = self.before_echo.take_if(|(cmd, _)| cmd == text) {
                    self.output(&stray).await;
                }
                // Let the brain do all it would before the answer: a second line now would be
                // two in flight.
                tokio::time::sleep(Duration::from_millis(10)).await;
                while let Ok(m) = self.rx.try_recv() {
                    if let ToGateway::InputLine { text: next, .. } = &m {
                        let waiting = self
                            .pending
                            .iter()
                            .any(|p| matches!(p, ToGateway::InputLine { .. }));
                        assert!(
                            self.pipelining && !waiting && is_direction(text) && is_direction(next),
                            "{m:?} sent while {text:?} was in flight"
                        );
                        self.ahead.push(next.clone());
                    }
                    self.pending.push_back(m);
                }
                if self.frozen {
                    return Some(msg.clone());
                }
                let answer = match self.script.front() {
                    Some((cmd, _)) if cmd == text => {
                        self.played.push(text.clone());
                        self.script.pop_front().unwrap().1
                    }
                    _ if RESYNC_COMMANDS.contains(&text.as_str()) => PROMPT.to_owned(),
                    // Walking the map: the pack's exit, and the room it reaches.
                    _ if self.map_at.is_some()
                        && is_direction(text)
                        && let Some(e) = atlas()
                            .graph
                            .edges(self.map_at.unwrap())
                            .iter()
                            .find(|e| e.taken_by(text)) =>
                    {
                        self.played.push(text.clone());
                        self.map_at = Some(e.to);
                        room(e.to)
                    }
                    // The rule-set probe (C-064), answered as a stock 1.11p server answers it.
                    _ if text == "help 1.20" => format!(
                        "Sorry, no help is available for that topic!\r\n{}",
                        self.last_prompt
                    ),
                    other => {
                        let said: Vec<_> = self
                            .seen
                            .iter()
                            .filter_map(|m| match m {
                                ToGateway::Notice { text, .. }
                                | ToGateway::Warning { text, .. } => Some(text.as_str()),
                                _ => None,
                            })
                            .collect();
                        let sent: Vec<_> = self
                            .seen
                            .iter()
                            .filter_map(|m| match m {
                                ToGateway::InputLine { text, .. } => Some(text.as_str()),
                                _ => None,
                            })
                            .collect();
                        panic!(
                            "the brain sent {text:?}; the script wants {other:?}; it said {said:?}; \
                             it sent {sent:?}"
                        )
                    }
                };
                // `NOTHING`: its answer came with the one before (as two pipelined moves'
                // rooms can, in one chunk).
                if answer != NOTHING {
                    self.output(&format!("{text}\r\n{answer}")).await;
                }
            }
            _ => {}
        }
        Some(msg)
    }

    /// The loop never rests (no respawn clock), so a test that has seen what it came for stops
    /// the game answering: what the brain sends from here on is only recorded in `seen`, not
    /// in `played`, and its walks time out until the brain is closed.
    pub fn freeze(&mut self) {
        self.frozen = true;
    }

    /// Read until `want` takes a message; it. Fails the test after [`WAIT_LIMIT`] of the paused
    /// clock: the brain's own timers keep it talking ("Waiting here"), so a wait for something
    /// that never comes would otherwise run on forever instead of failing (C-088).
    pub async fn until<T>(&mut self, want: impl FnMut(&ToGateway) -> Option<T>) -> T {
        let by = tokio::time::Instant::now() + WAIT_LIMIT;
        self.until_by(by, "the message the test waits for", want)
            .await
    }

    async fn until_by<T>(
        &mut self,
        by: tokio::time::Instant,
        what: &str,
        mut want: impl FnMut(&ToGateway) -> Option<T>,
    ) -> T {
        loop {
            let msg = tokio::select! {
                msg = self.next() => msg.expect("the brain went away"),
                () = tokio::time::sleep_until(by) => self.gave_up(what),
            };
            if let Some(t) = want(&msg) {
                return t;
            }
            if tokio::time::Instant::now() >= by {
                self.gave_up(what);
            }
        }
    }

    /// Fail the test: what it waited for never came. With what the brain said and sent last.
    fn gave_up(&self, what: &str) -> ! {
        const LAST: usize = 30;
        let said: Vec<&str> = self
            .seen
            .iter()
            .filter_map(|m| match m {
                ToGateway::Notice { text, .. } | ToGateway::Warning { text, .. } => {
                    Some(text.as_str())
                }
                _ => None,
            })
            .collect();
        let sent: Vec<&str> = self
            .seen
            .iter()
            .filter_map(|m| match m {
                ToGateway::InputLine { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        panic!(
            "waited {WAIT_LIMIT:?} of the paused clock for {what}; it never came. The brain's \
             last words: {:?}; its last lines sent: {:?}",
            &said[said.len().saturating_sub(LAST)..],
            &sent[sent.len().saturating_sub(LAST)..],
        )
    }

    fn narration_of(m: &ToGateway) -> Option<String> {
        match m {
            ToGateway::Notice { text, .. } | ToGateway::Warning { text, .. } => Some(text.clone()),
            _ => None,
        }
    }

    /// The next notice or warning for the session.
    pub async fn narration(&mut self) -> String {
        self.until(Self::narration_of).await
    }

    /// Read until the narration is `text`; every narration on the way.
    pub async fn narrated(&mut self, text: &str) -> Vec<String> {
        let by = tokio::time::Instant::now() + WAIT_LIMIT;
        let what = format!("the narration {text:?}");
        let mut all = Vec::new();
        loop {
            let n = self.until_by(by, &what, Self::narration_of).await;
            all.push(n.clone());
            if n == text {
                return all;
            }
        }
    }

    /// The next narration that is not the bot's own about a journey (a Go to turns the bot on:
    /// it re-syncs, says where it goes, and plays where it ends up): the walker's lines.
    pub async fn walk_narration(&mut self) -> String {
        let by = tokio::time::Instant::now() + WAIT_LIMIT;
        self.walk_narration_by(by, "the walker's next line").await
    }

    async fn walk_narration_by(&mut self, by: tokio::time::Instant, what: &str) -> String {
        loop {
            let n = self.until_by(by, what, Self::narration_of).await;
            if !is_bots_own(&n) {
                return n;
            }
        }
    }

    /// Read until the walker's narration is `text`; the walker's lines on the way.
    pub async fn walk_narrated(&mut self, text: &str) -> Vec<String> {
        let by = tokio::time::Instant::now() + WAIT_LIMIT;
        let what = format!("the walker's line {text:?}");
        let mut all = Vec::new();
        loop {
            let n = self.walk_narration_by(by, &what).await;
            all.push(n.clone());
            if n == text {
                return all;
            }
        }
    }

    /// Let the clock run (the paused clock jumps), answering what the brain sends meanwhile.
    pub async fn idle(&mut self, d: Duration) {
        let end = tokio::time::Instant::now() + d;
        loop {
            tokio::select! {
                msg = self.next() => if msg.is_none() { return },
                () = tokio::time::sleep_until(end) => return,
            }
        }
    }

    /// Hang up; everything the brain sent, and the walker's commands.
    pub async fn close(mut self, run: Run) -> (Vec<ToGateway>, Vec<String>) {
        self.tx.take();
        while self.next().await.is_some() {}
        let (_, result) = run.await.unwrap();
        result.unwrap();
        assert!(self.script.is_empty(), "never sent: {:?}", self.script);
        (self.seen, self.played)
    }
}

pub fn key(k: Key) -> RoomKey {
    RoomKey {
        map: k.0,
        room: k.1,
    }
}

/// The snapshot UIs end up with: the last whole one with every later patch applied.
pub fn as_ui_sees(seen: &[ToGateway]) -> CharacterState {
    let mut ui = serde_json::Value::Null;
    for msg in seen {
        match msg {
            ToGateway::Character { state, .. } => ui = serde_json::to_value(state).unwrap(),
            ToGateway::CharacterPatch { patch, .. } => wayfarer_brain::apply_patch(&mut ui, patch),
            _ => {}
        }
    }
    serde_json::from_value(ui).unwrap()
}

/// Every `map_view`: (center, route).
pub fn views(seen: &[ToGateway]) -> Vec<(RoomKey, Option<Vec<RoomKey>>)> {
    seen.iter()
        .filter_map(|m| match m {
            ToGateway::MapView { center, route, .. } => Some((*center, route.clone())),
            _ => None,
        })
        .collect()
}

impl Game {
    /// The brain's snapshot's position, by a `state_request`.
    pub async fn position(&mut self) -> wayfarer_proto::Position {
        self.send(ToClient::StateRequest {
            session: Some(ID.into()),
        })
        .await;
        self.until(|m| match m {
            ToGateway::Character { state, .. } => state.position.clone(),
            _ => None,
        })
        .await
    }
}

/// A line of the bot's own on a journey, not the walker's: "Going to ...", "...: re-syncing",
/// "re-synced", "Waiting here", "Not going to ...", "Playing from ...".
pub fn is_bots_own(line: &str) -> bool {
    line.starts_with("Going to ")
        || line.starts_with("Not going to ")
        || line.starts_with("Playing from ")
        || line.ends_with(": re-syncing")
        || line == "re-synced"
        || line == "Waiting here"
}

/// The `bash` commands the walker sends at the Arena's locked north door before it gives up
/// (C-091): from the door's odds when the character's strength (50, the status screen's) is
/// known, else [`wayfarer_brain::BASHES_UNKNOWN`].
#[allow(dead_code)]
pub fn arena_door_bashes(strength_known: bool) -> u32 {
    if !strength_known {
        return wayfarer_brain::BASHES_UNKNOWN;
    }
    let atlas = atlas();
    let e = atlas
        .graph
        .edges(ARENA)
        .iter()
        .find(|e| e.to == BEYOND_ARENA)
        .expect("the Arena's door north");
    let odds = u32::try_from((50 + e.params[1]).clamp(0, 100)).unwrap();
    wayfarer_brain::bash_limit(Some(odds))
}
