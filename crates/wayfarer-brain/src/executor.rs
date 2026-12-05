//! The executor (docs/plan/03-engine.md section 3): an action is a command plus the events
//! that confirm it and a timeout. One action is in flight per session; it goes at a prompt
//! boundary in the realm (the session decides when that is), and it is done at the first
//! prompt after its answer, or when its time runs out. The one exception is a move along a
//! known route: a second move may go *ahead* of the move in flight (pipelining), and each is
//! answered by the rooms in the order they went; nothing but a move ever goes ahead of a move,
//! so two non-move actions never overlap. The hard guards live here, so no mode can get round
//! them.

use std::time::Duration;

use tokio::time::Instant;
use wayfarer_parse::typed::{GameEvent, Refusal};
use wayfarer_world::Belief;

/// How long an action waits for its answer. A direction command waits a tick before the game
/// takes it (`kb/navigation.md`), well within this.
pub const ACTION_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a command's prompt waits for the game's echo of its line on a connection that
/// echoes (C-139); past it, the next prompt answers it as on one that does not.
pub const ECHO_WAIT: Duration = Duration::from_secs(1);

/// What confirms an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expect {
    /// A room is shown: a move, or a look. The movement refusals and a shut door fail it.
    RoomSeen,
    /// `open <dir>`: the door is open now (or was). `The door is locked.` fails it.
    DoorOpened,
    /// `bash <dir>`: bashed open, or the attempt failed.
    BashResult,
    /// `search <dir>`: an exit found there, or nothing.
    SearchResult,
    /// `disarm trap <dir>`: disarmed, or failed (C-117).
    DisarmResult,
    /// Anything: the next prompt.
    Prompt,
    /// An attack: `*Combat Engaged*`. `You do not see <x> here!`, `Your weapon has no
    /// effect` and the other [`ATTACK_REFUSALS`] refuse it.
    Engaged,
    /// `sneak`: `Attempting to sneak...`, with or without the failure the character noticed;
    /// `You may not sneak right now!` and `You must wait ...` refuse it.
    Sneak,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    pub command: String,
    pub expect: Expect,
    pub timeout: Duration,
    /// How long after it is queued it may go: a `look` after a phrase whose script waits
    /// (`adddelay`) has nothing to see before then. Zero for every other action.
    pub after: Duration,
}

impl Action {
    pub fn new(command: impl Into<String>, expect: Expect) -> Action {
        Action {
            command: command.into(),
            expect,
            timeout: ACTION_TIMEOUT,
            after: Duration::ZERO,
        }
    }

    /// This action, not to go before `after` has passed since it was queued.
    pub fn after(mut self, after: Duration) -> Action {
        self.after = after;
        self
    }
}

/// A rule the game punishes breaking (docs/plan/01-goals.md "Rules"): the executor refuses
/// the action before it goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Guard {
    /// The bot never trains stats; the player spends CP.
    TrainStats,
}

impl Guard {
    pub fn describe(self) -> &'static str {
        match self {
            Guard::TrainStats => "the bot never trains stats",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirmed {
    Room,
    DoorOpened,
    Bash {
        ok: bool,
    },
    Search {
        found: bool,
    },
    Disarm {
        ok: bool,
    },
    Prompt,
    Engaged,
    /// The attempt went; `ok` unless the character noticed it failed (a failure can be
    /// silent).
    Sneak {
        ok: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    Move(Refusal),
    /// The move ran into a shut door: `locked` when the game said `closed!` in lower case.
    DoorClosed {
        locked: bool,
    },
    /// `open` on a locked door.
    Locked,
    /// `search` in a room too dark to see: `The room is very dark - you can't see anything`.
    TooDark,
    /// The game would not start the attack: the target is not here, the weapon does nothing
    /// to it, or another of the [`ATTACK_REFUSALS`].
    Target,
    /// The attack spell did not go: not enough mana, or a spell already cast this round.
    Spell,
    /// Not now: just attacked, or a command delay running.
    NotNow,
    /// The game lost the line to confusion, a stun, sleep and the like ("You fumble in
    /// confusion!", "You look around stupidly and do nothing!"; `check_confusion`, C-095): it
    /// did nothing, and the same command may go again.
    Lost,
    /// Afraid ("You are too afraid!", the Flee ability): no attack and no cast goes until it
    /// wears off, so the command does not go again at once (C-108).
    Afraid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Confirmed(Confirmed),
    Refused(Refused),
    TimedOut,
}

/// The game's other answers to an attack that start no fight (`kb/screen-patterns.md`, the
/// How many times in a row a command lost to confusion goes again before its owner is told it
/// was refused: confusion's chance is often 5-25%, but sleep, paralysis or petrification lose
/// every line while they last (C-095).
pub const LOST_TRIES: u32 = 5;

/// registry's names): unmapped, the attack would only time out, and go again.
pub const ATTACK_REFUSALS: [&str; 7] = [
    "evil_warning",
    "wrong_weapon",
    "unbalanced",
    "need_rest_attack",
    "lawful_block",
    "guilt",
    "ambiguous",
];

fn abbreviates(word: &str, full: &str, shortest: usize) -> bool {
    word.len() >= shortest && full.starts_with(word)
}

/// Whether `command` is `train stats` (or an abbreviation of it).
pub fn is_train_stats(command: &str) -> bool {
    let lower = command.trim().to_ascii_lowercase();
    let mut words = lower.split_whitespace();
    matches!(
        (words.next(), words.next()),
        (Some(t), Some(s)) if abbreviates(t, "train", 3) && abbreviates(s, "stats", 2)
    )
}

/// Refuse what a guard forbids.
pub fn guard(command: &str) -> Result<(), Guard> {
    if is_train_stats(command) {
        return Err(Guard::TrainStats);
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
enum State {
    Idle,
    /// Waiting for a prompt boundary.
    Queued(Action),
    InFlight(Flight),
}

#[derive(Debug, Clone, PartialEq)]
struct Flight {
    action: Action,
    deadline: Instant,
    answer: Option<Outcome>,
    /// The position belief as the room that answered it left it: with a move ahead, the
    /// belief may have moved on with that move's room before this one is handed on.
    belief: Option<Belief>,
    /// When it went, for [`ECHO_WAIT`].
    sent: Instant,
    /// How far the game has echoed its line.
    echo: Echo,
}

impl Flight {
    fn new(action: Action, now: Instant) -> Flight {
        Flight {
            deadline: now + action.timeout,
            action,
            answer: None,
            belief: None,
            sent: now,
            echo: Echo::Waiting,
        }
    }
}

/// The game's echo of a command's line: its text after the prompt, then the newline of its
/// Enter. A line the game shows meanwhile (`Lexi kneels to meditate.`) comes before the
/// Enter's newline with a prompt of its own, which is not the command's answer (C-139).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Echo {
    Waiting,
    Text,
    Done,
}

/// Where `command`'s echo is in `text`, if it is there: at the start or right after a prompt
/// (`]:`, `]: (Resting) `), then the end of the text or its Enter. Whether the Enter came too.
fn echoed(text: &str, command: &str) -> Option<bool> {
    if command.is_empty() {
        return None;
    }
    text.match_indices(command).find_map(|(i, _)| {
        let before = &text[..i];
        let after = &text[i + command.len()..];
        let at_prompt = before.is_empty() || before.ends_with(':') || before.ends_with(") ");
        let line_ends = after.is_empty() || after.starts_with(['\r', '\n']);
        (at_prompt && line_ends).then_some(!after.is_empty())
    })
}

/// A move sent ahead of the move in flight.
#[derive(Debug, Clone, PartialEq)]
enum Ahead {
    /// To go as soon as the one before it has.
    Queued(Action),
    InFlight(Flight),
}

#[derive(Debug)]
pub struct Executor {
    state: State,
    ahead: Option<Ahead>,
    /// The times in a row the action queued now was lost to confusion and queued again.
    lost: u32,
    /// Lost and queued again since the caller last asked: the command and the try.
    relost: Option<(String, u32)>,
    /// When the queued action with an `after` may go, once the caller first asked for it.
    ready_at: Option<Instant>,
    /// The belief the last finished action's room left ([`Executor::take_belief`]).
    finished_belief: Option<Belief>,
    /// The game has echoed a command's line: from then on a prompt answers a command only
    /// after the echo (C-139).
    echoes: bool,
}

impl Default for Executor {
    fn default() -> Self {
        Executor {
            state: State::Idle,
            ahead: None,
            lost: 0,
            relost: None,
            finished_belief: None,
            ready_at: None,
            echoes: false,
        }
    }
}

/// The answer `ev` gives an action expecting `expect`, if it is one.
fn answer(expect: Expect, ev: &GameEvent) -> Option<Outcome> {
    match (expect, ev) {
        // Lost to confusion: whatever it was, it did nothing (C-095).
        (_, GameEvent::Other(e)) if e.name == "confused" => Some(Outcome::Refused(Refused::Lost)),
        // Afraid: no attack or cast goes until the fear wears off (C-108).
        (_, GameEvent::Other(e)) if e.name == "too_afraid" => {
            Some(Outcome::Refused(Refused::Afraid))
        }
        (Expect::RoomSeen, GameEvent::MoveRefused { reason }) => {
            Some(Outcome::Refused(Refused::Move(*reason)))
        }
        (Expect::RoomSeen, GameEvent::DoorClosed { locked }) => {
            Some(Outcome::Refused(Refused::DoorClosed { locked: *locked }))
        }
        (Expect::DoorOpened, GameEvent::DoorOpened) => {
            Some(Outcome::Confirmed(Confirmed::DoorOpened))
        }
        (Expect::DoorOpened, GameEvent::OpenRefused) => Some(Outcome::Refused(Refused::Locked)),
        (Expect::BashResult, GameEvent::BashResult { ok }) => {
            Some(Outcome::Confirmed(Confirmed::Bash { ok: *ok }))
        }
        (Expect::BashResult, GameEvent::DoorOpened) => {
            Some(Outcome::Confirmed(Confirmed::Bash { ok: true }))
        }
        (Expect::SearchResult, GameEvent::SearchResult { found, .. }) => {
            Some(Outcome::Confirmed(Confirmed::Search { found: *found }))
        }
        (Expect::SearchResult, GameEvent::RoomDark) => Some(Outcome::Refused(Refused::TooDark)),
        (Expect::DisarmResult, GameEvent::Other(e)) if e.name == "trap_disarmed" => {
            Some(Outcome::Confirmed(Confirmed::Disarm { ok: true }))
        }
        (Expect::DisarmResult, GameEvent::Other(e)) if e.name == "trap_disarm_fail" => {
            Some(Outcome::Confirmed(Confirmed::Disarm { ok: false }))
        }
        (Expect::Prompt, GameEvent::Prompt { .. }) => Some(Outcome::Confirmed(Confirmed::Prompt)),
        (Expect::Engaged, GameEvent::CombatEngaged) => Some(Outcome::Confirmed(Confirmed::Engaged)),
        (Expect::Engaged, GameEvent::YouDoNotSee { .. } | GameEvent::NoEffect) => {
            Some(Outcome::Refused(Refused::Target))
        }
        (Expect::Engaged, GameEvent::NoMana | GameEvent::AlreadyCast) => {
            Some(Outcome::Refused(Refused::Spell))
        }
        (Expect::Engaged, GameEvent::Other(e)) if ATTACK_REFUSALS.contains(&e.name.as_str()) => {
            Some(Outcome::Refused(Refused::Target))
        }
        (Expect::Sneak, GameEvent::SneakAttempt { failed }) => {
            Some(Outcome::Confirmed(Confirmed::Sneak { ok: !failed }))
        }
        (Expect::Sneak, GameEvent::SneakRefused) => Some(Outcome::Refused(Refused::NotNow)),
        _ => None,
    }
}

/// An attack the game took for speech (`You say "bash wizard"`): the monster it names is not
/// where the character can see it. Refused at once, as `You do not see wizard here!` is, not
/// after [`ACTION_TIMEOUT`] (C-103).
fn said(action: &Action, ev: &GameEvent) -> Option<Outcome> {
    match ev {
        GameEvent::Other(e)
            if action.expect == Expect::Engaged
                && e.name == "you_say"
                && e.text("msg")
                    .is_some_and(|m| m.trim().eq_ignore_ascii_case(action.command.trim())) =>
        {
            Some(Outcome::Refused(Refused::Target))
        }
        _ => None,
    }
}

impl Executor {
    /// Queue an action to go at the next prompt boundary. A guard refuses it; so does a busy
    /// executor (one action at a time), which is a caller's bug.
    pub fn submit(&mut self, action: Action) -> Result<(), Guard> {
        guard(&action.command)?;
        debug_assert_eq!(self.state, State::Idle, "one action at a time");
        self.state = State::Queued(action);
        Ok(())
    }

    /// Queue a move to go ahead of the move queued or in flight, without waiting for its
    /// answer or a prompt (pipelining). Only a move ([`Expect::RoomSeen`]) goes ahead, only of
    /// a move, and one at a time: whether it was taken.
    pub fn submit_ahead(&mut self, action: Action) -> bool {
        let first_moves = match &self.state {
            State::Queued(a) => a.expect == Expect::RoomSeen,
            State::InFlight(f) => f.action.expect == Expect::RoomSeen,
            State::Idle => false,
        };
        if !first_moves
            || self.ahead.is_some()
            || action.expect != Expect::RoomSeen
            || guard(&action.command).is_err()
        {
            return false;
        }
        self.ahead = Some(Ahead::Queued(action));
        true
    }

    /// An action is queued or in flight.
    pub fn busy(&self) -> bool {
        self.state != State::Idle
    }

    pub fn in_flight(&self) -> Option<&Action> {
        match &self.state {
            State::InFlight(f) => Some(&f.action),
            _ => None,
        }
    }

    /// A move is queued or in flight ahead of the one in flight.
    pub fn ahead(&self) -> bool {
        self.ahead.is_some()
    }

    /// The queued action's command, now in flight: the caller sends it. Only at a prompt
    /// boundary in the realm, which the caller checks; and not before the action's `after`
    /// has passed since it was first ready to go.
    pub fn take_ready(&mut self, now: Instant) -> Option<String> {
        let State::Queued(action) = &self.state else {
            self.ready_at = None;
            return None;
        };
        if action.after > Duration::ZERO {
            let at = *self.ready_at.get_or_insert(now + action.after);
            if now < at {
                return None;
            }
        }
        self.ready_at = None;
        let action = action.clone();
        let command = action.command.clone();
        self.state = State::InFlight(Flight::new(action, now));
        Some(command)
    }

    /// The move queued ahead, now in flight behind the one already in flight: the caller sends
    /// it at once, prompt or not.
    pub fn take_ahead(&mut self, now: Instant) -> Option<String> {
        if !matches!(self.state, State::InFlight(_)) {
            return None;
        }
        let Some(Ahead::Queued(action)) = &self.ahead else {
            return None;
        };
        let action = action.clone();
        let command = action.command.clone();
        self.ahead = Some(Ahead::InFlight(Flight::new(action, now)));
        Some(command)
    }

    /// The flight the game's next answer is for: the one in flight until it has its answer,
    /// then the move ahead of it.
    fn answering(&mut self) -> Option<&mut Flight> {
        match (&mut self.state, &mut self.ahead) {
            (State::InFlight(f), _) if f.answer.is_none() => Some(f),
            (State::InFlight(_), Some(Ahead::InFlight(f))) if f.answer.is_none() => Some(f),
            _ => None,
        }
    }

    /// An event from the game: the answer to the action in flight, if it is one. The first
    /// answer counts; once it has one, the next is the answer of the move ahead.
    pub fn event(&mut self, ev: &GameEvent) {
        let echoes = self.echoes;
        if let Some(f) = self.answering() {
            // A prompt before the command's echo came after another line the game showed.
            if matches!(ev, GameEvent::Prompt { .. }) && echoes && f.echo != Echo::Done {
                return;
            }
            f.answer = answer(f.action.expect, ev).or_else(|| said(&f.action, ev));
        }
    }

    /// A chunk of the game's text, before its events: how far it echoes the line of the
    /// action in flight. The first echo seen says the connection echoes.
    pub fn chunk(&mut self, text: &str, now: Instant) {
        let State::InFlight(f) = &mut self.state else {
            return;
        };
        match f.echo {
            Echo::Waiting => match echoed(text, &f.action.command) {
                Some(enter) => {
                    self.echoes = true;
                    f.echo = if enter { Echo::Done } else { Echo::Text };
                }
                None if now >= f.sent + ECHO_WAIT => f.echo = Echo::Done,
                None => {}
            },
            Echo::Text if text.starts_with(['\r', '\n']) || now >= f.sent + ECHO_WAIT => {
                f.echo = Echo::Done;
            }
            _ => {}
        }
    }

    /// A room was shown.
    pub fn room_seen(&mut self) {
        self.room_seen_in(None);
    }

    /// A room was shown, and `belief` is the position belief it left.
    pub fn room_seen_in(&mut self, belief: Option<Belief>) {
        if let Some(f) = self.answering()
            && f.action.expect == Expect::RoomSeen
        {
            f.answer = Some(Outcome::Confirmed(Confirmed::Room));
            f.belief = belief;
        }
    }

    /// The belief the room of the action [`Executor::finished`] last handed on left, if one
    /// was given ([`Executor::room_seen_in`]).
    pub fn take_belief(&mut self) -> Option<Belief> {
        self.finished_belief.take()
    }

    /// The action in flight is done: answered, and the prompt after the answer came; or its
    /// time ran out. The move ahead of it, if any, is the one in flight now.
    pub fn finished(&mut self, at_prompt: bool, now: Instant) -> Option<(Action, Outcome)> {
        let State::InFlight(f) = &self.state else {
            return None;
        };
        // With the move ahead answered too, the prompt after the first answer has gone by.
        let ahead_answered = matches!(&self.ahead, Some(Ahead::InFlight(a)) if a.answer.is_some());
        let outcome = match f.answer {
            Some(a) if at_prompt || ahead_answered => a,
            _ if now >= f.deadline => f.answer.unwrap_or(Outcome::TimedOut),
            _ => return None,
        };
        let action = f.action.clone();
        // Lost to confusion with nothing ahead of it: the same command again, at the next
        // prompt, up to [`LOST_TRIES`] in a row (C-095). With a move ahead in flight, that move
        // went from the wrong room: the caller is told, and the walker plans again.
        if outcome == Outcome::Refused(Refused::Lost)
            && self.ahead.is_none()
            && self.lost < LOST_TRIES
        {
            self.lost += 1;
            self.relost = Some((action.command.clone(), self.lost));
            self.state = State::Queued(action);
            return None;
        }
        self.lost = 0;
        self.finished_belief = f.belief.clone();
        self.state = match self.ahead.take() {
            Some(Ahead::InFlight(f)) => State::InFlight(f),
            Some(Ahead::Queued(a)) => State::Queued(a),
            None => State::Idle,
        };
        Some((action, outcome))
    }

    /// A command lost to confusion and queued again since the last call: the command and
    /// which try this is, for the narration.
    pub fn take_relost(&mut self) -> Option<(String, u32)> {
        self.relost.take()
    }

    /// When the action in flight times out.
    pub fn deadline(&self) -> Option<Instant> {
        match &self.state {
            State::InFlight(f) => Some(f.deadline),
            _ => None,
        }
    }

    /// Forget the action (the session left the realm, the brain re-attached), and the move
    /// ahead of it.
    pub fn cancel(&mut self) {
        self.state = State::Idle;
        self.ahead = None;
    }

    /// Drop the move queued ahead if it has not gone yet: whether one was dropped.
    pub fn drop_ahead(&mut self) -> bool {
        if matches!(self.ahead, Some(Ahead::Queued(_))) {
            self.ahead = None;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_action_with_an_after_waits_from_when_it_is_first_asked_for() {
        // A `look` after a vortex's `go vortex`: the script fires five seconds on.
        let mut ex = Executor::default();
        let t0 = Instant::now();
        ex.submit(Action::new("look", Expect::RoomSeen).after(Duration::from_secs(5)))
            .unwrap();
        assert_eq!(ex.take_ready(t0), None);
        assert_eq!(ex.take_ready(t0 + Duration::from_secs(4)), None);
        assert_eq!(
            ex.take_ready(t0 + Duration::from_secs(5)),
            Some("look".to_owned())
        );
        assert!(ex.in_flight().is_some());
        // One with none goes at once.
        let mut ex = Executor::default();
        ex.submit(Action::new("look", Expect::RoomSeen)).unwrap();
        assert_eq!(ex.take_ready(t0), Some("look".to_owned()));
    }

    fn at_prompt() -> GameEvent {
        GameEvent::Prompt {
            hp: Some(35),
            hp_max: None,
            mana: None,
            mana_max: None,
            mana_kind: None,
            resting: None,
            form: wayfarer_parse::typed::PromptForm::Std,
            exp: None,
            wealth: None,
        }
    }

    #[test]
    fn the_echo_is_the_line_after_a_prompt_then_its_enter() {
        assert_eq!(echoed("meditate", "meditate"), Some(false));
        assert_eq!(echoed("\r\n", "meditate"), None);
        assert_eq!(
            echoed("[HP=5]: (Meditating) rest\r\nYou are", "rest"),
            Some(true)
        );
        assert_eq!(echoed("[HP=5]:get 15 gold\r\n", "get 15 gold"), Some(true));
        // Not the command's line: words inside the game's text.
        assert_eq!(echoed("You rest here.\r\n", "rest"), None);
        assert_eq!(echoed("Lexi kneels to meditate.\r\n", "meditate"), None);
    }

    #[test]
    fn a_prompt_before_the_echo_does_not_answer_on_a_connection_that_echoes() {
        // Penny (C-139): `Lexi kneels to meditate.` and its prompt came between her
        // `meditate` and its echo.
        let t0 = Instant::now();
        let mut ex = Executor::default();
        ex.submit(Action::new("look", Expect::Prompt)).unwrap();
        ex.take_ready(t0);
        ex.chunk("look\r\n", t0);
        ex.event(&at_prompt());
        assert!(ex.finished(true, t0).is_some());
        ex.submit(Action::new("meditate", Expect::Prompt)).unwrap();
        ex.take_ready(t0);
        ex.chunk("\x1b[79D\x1b[KLexi kneels to meditate.\r\n[HP=35]:", t0);
        ex.event(&at_prompt());
        assert_eq!(ex.finished(true, t0), None, "the stray prompt");
        ex.chunk("meditate", t0);
        ex.chunk("\r\nYou are now meditating.\r\n[HP=35]:", t0);
        ex.event(&at_prompt());
        assert!(ex.finished(true, t0).is_some());
        // No echo within ECHO_WAIT: the next prompt answers it.
        ex.submit(Action::new("rest", Expect::Prompt)).unwrap();
        ex.take_ready(t0);
        ex.chunk("[HP=35]:", t0 + ECHO_WAIT);
        ex.event(&at_prompt());
        assert!(ex.finished(true, t0 + ECHO_WAIT).is_some());
    }

    #[test]
    fn a_prompt_answers_at_once_on_a_connection_never_seen_to_echo() {
        let t0 = Instant::now();
        let mut ex = Executor::default();
        ex.submit(Action::new("rest", Expect::Prompt)).unwrap();
        ex.take_ready(t0);
        ex.chunk("You are now resting.\r\n[HP=35]:", t0);
        ex.event(&at_prompt());
        assert!(ex.finished(true, t0).is_some());
    }

    #[test]
    fn an_attack_goes_whether_or_not_combat_is_engaged() {
        let mut ex = Executor::default();
        for cmd in ["a rat", "bash rat", "bs thug"] {
            assert_eq!(guard(cmd), Ok(()), "{cmd}");
        }
        assert_eq!(ex.submit(Action::new("a rat", Expect::Engaged)), Ok(()));
        assert!(ex.busy());
    }

    #[test]
    fn train_stats_is_refused_always() {
        for cmd in ["train stats", "TRAIN STATS", "tra st", "train  stat"] {
            assert_eq!(guard(cmd), Err(Guard::TrainStats), "{cmd}");
        }
        assert_eq!(guard("train"), Ok(()));
        let mut ex = Executor::default();
        assert_eq!(
            ex.submit(Action::new("train stats", Expect::Prompt)),
            Err(Guard::TrainStats)
        );
        assert!(!ex.busy());
    }

    #[tokio::test(start_paused = true)]
    async fn one_action_answered_then_the_prompt() {
        let mut ex = Executor::default();
        let now = Instant::now();
        ex.submit(Action::new("n", Expect::RoomSeen)).unwrap();
        assert!(ex.busy() && ex.in_flight().is_none());
        assert_eq!(ex.take_ready(now).as_deref(), Some("n"));
        assert_eq!(ex.take_ready(now), None);
        assert_eq!(ex.finished(true, now), None, "a prompt before the answer");
        ex.room_seen();
        assert_eq!(ex.finished(false, now), None, "the answer, no prompt yet");
        let (action, outcome) = ex.finished(true, now).unwrap();
        assert_eq!(action.command, "n");
        assert_eq!(outcome, Outcome::Confirmed(Confirmed::Room));
        assert!(!ex.busy());

        ex.submit(Action::new("n", Expect::RoomSeen)).unwrap();
        ex.take_ready(now);
        ex.event(&GameEvent::DoorClosed { locked: false });
        ex.room_seen();
        assert_eq!(
            ex.finished(true, now).unwrap().1,
            Outcome::Refused(Refused::DoorClosed { locked: false })
        );

        ex.submit(Action::new("bash n", Expect::BashResult))
            .unwrap();
        ex.take_ready(now);
        assert_eq!(ex.deadline(), Some(now + ACTION_TIMEOUT));
        assert_eq!(
            ex.finished(true, now + ACTION_TIMEOUT).unwrap().1,
            Outcome::TimedOut
        );
    }

    #[tokio::test(start_paused = true)]
    async fn an_attack_is_engaged_or_refused() {
        let mut ex = Executor::default();
        let now = Instant::now();
        ex.submit(Action::new("a rat", Expect::Engaged)).unwrap();
        ex.take_ready(now);
        ex.event(&GameEvent::CombatEngaged);
        assert_eq!(
            ex.finished(true, now).unwrap().1,
            Outcome::Confirmed(Confirmed::Engaged)
        );
        for refusal in [
            GameEvent::YouDoNotSee {
                target: "rat".into(),
            },
            GameEvent::NoEffect,
        ] {
            ex.submit(Action::new("a rat", Expect::Engaged)).unwrap();
            ex.take_ready(now);
            ex.event(&refusal);
            assert_eq!(
                ex.finished(true, now).unwrap().1,
                Outcome::Refused(Refused::Target)
            );
        }
    }
}
