//! Wire messages between the gateway, the brain and the UIs (docs/plan/02-architecture.md,
//! "The wire protocol"). No I/O.
//!
//! Every message is a JSON object whose `"type"` field names it. The gateway sends
//! [`ToClient`] and receives [`ToGateway`]. `docs/protocol.md` lists them with an example
//! each; the TypeScript for the web UI is generated into `ui/src/proto/` ([`export_typescript`]).
//!
//! M0 has the hello, session, terminal and input families; M1 adds the brain's: events, state
//! and dev (brain → UIs), control (UI → brain) and `sent` (gateway → brain); M2 adds walking
//! and the map (`walk_to`, `walk_stop`, `map_request`, `map_view`, and the character's
//! `position` and `walking`), the bot's first slice (`bot_control`, the character's `bot`), and loops (`loops_request`,
//! `loops`, `walk_loop`); M3 adds Task mode (`run_loop`, the bot's `task`), the log-off handshake (`logging_off`, `ready_to_leave`) and
//! statistics (the character's `run`, `stats_request`, `stats`), and typing beside the bot
//! (`user_input`, `keys_sent`, `arbitrate`), and go to (`find`, `found`,
//! `walk_to`'s `stop_short`, `walking`'s `short_of`). [`Family`] says who may send what.
//! Adding a variant later bumps nothing; removing or changing one bumps [`PROTOCOL`].

use std::collections::BTreeMap;
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The protocol version both sides send in the handshake. A mismatch is refused.
pub const PROTOCOL: u32 = 2;

/// A session's id: a short string from the gateway's config (the character key, e.g.
/// `"kasimir"`), stable across restarts.
pub type SessionId = String;

/// What kind of client is attaching.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ClientKind {
    Ui,
    Brain,
}

/// A session's connection state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    /// Opening the connection to the game server.
    Connecting,
    /// Connected, with no logon script running: none is configured, or it stopped and the
    /// player has the session (character creation, say).
    Connected,
    /// Connected; the logon script is running.
    Logon,
    /// At the game's menus, outside the realm.
    Menu,
    /// In the realm.
    Realm,
    /// The connection dropped without a clean log-off.
    Lost,
    /// Logged off and disconnected on purpose.
    Closed,
}

/// What a UI needs to draw a session's tile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SessionInfo {
    pub id: SessionId,
    /// The character's display name.
    pub name: String,
    /// The game server, as configured (e.g. `"bbs.example.org:23"`).
    pub server: String,
    pub state: SessionState,
    /// The `seq` of the latest output chunk, 0 before any output.
    pub last_seq: u64,
}

/// The servers, characters and BBS logins in `wayfarer.toml` and `credentials.toml`, as the
/// Accounts panel shows and saves them (`accounts`, `accounts_save`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Accounts {
    pub servers: Vec<AccountServer>,
    pub characters: Vec<AccountCharacter>,
    /// The logon script presets a server may use (from the gateway; ignored in a save).
    #[serde(default)]
    pub presets: Vec<String>,
}

/// A game server (`[[server]]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AccountServer {
    pub id: String,
    pub host: String,
    pub port: u16,
    /// The logon script preset; left out, a server with no `[server.logon]` of its own has no
    /// script and the player logs on by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub preset: Option<String>,
    /// The server has its own `[server.logon]` script, which a save keeps as it is (from the
    /// gateway; ignored in a save).
    #[serde(default)]
    pub custom_logon: bool,
    /// Its logon script can make BBS accounts (from the gateway; ignored in a save).
    #[serde(default)]
    pub can_sign_up: bool,
}

/// A character (`[[character]]`) and its BBS login. An empty `user` saves no login: the
/// player logs on by hand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AccountCharacter {
    pub id: SessionId,
    pub name: String,
    /// A server's `id`.
    pub server: String,
    #[serde(default)]
    pub autostart: bool,
    pub user: String,
    pub password: String,
    /// In a save: the e-mail for the BBS sign-up, should the account have to be made (a new
    /// character, or a changed user). Never stored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub email: Option<String>,
    /// In a save: the gender (`M` or `F`) for the sign-up, like `email`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub gender: Option<String>,
    /// From the gateway: why the session is as it is, when there is more to say than its
    /// state ("bad credentials", a sign-up refused, "account made").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reason: Option<String>,
}

/// One piece of terminal output. `seq` starts at 1 per session and never resets for the life
/// of the session's log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Chunk {
    pub seq: u64,
    /// UTF-8 with ANSI escapes kept (CP437 already decoded by the gateway).
    pub text: String,
}

/// What the brain knows about one character: the wire's `character` snapshot, and the shape a
/// `character_patch` (a JSON merge patch, RFC 7386) applies to. Every field is left out until
/// it is known; in a patch, `null` clears one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields)]
pub struct CharacterState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub race: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    /// Hit points; below zero while dying.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hp: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hp_max: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mana: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mana_max: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exp: Option<u64>,
    /// Experience still needed for the next level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exp_next: Option<u64>,
    /// How far through the level, as the game shows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exp_percent: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lives: Option<u32>,
    /// Unspent character points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cp: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<Stats>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room_exits: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_combat: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resting: Option<bool>,
    /// `poisoned`, `blind`, `held`, `diseased`, ...
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub statuses: Option<Vec<String>>,
    /// Which form the character's last prompt had (`hp`, `hp_mana`, ...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_form: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parse: Option<ParseCounts>,
    /// When the last re-sync finished (RFC 3339).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub synced_at: Option<String>,
    /// The output `seq` this snapshot reflects.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_seq: Option<u64>,
    /// The coins carried, from the inventory (`i`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coins: Option<Coins>,
    /// The items carried, by name, as the inventory lists them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carrying: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encumbrance: Option<Encumbrance>,
    /// Monster deaths seen since the brain attached.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kills: Option<u64>,
    /// Where the brain believes the character is (M2; absent without a world pack).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Position>,
    /// The walk in progress; absent when not walking.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walking: Option<Walking>,
    /// What the map marks (C-163): where the character is on which sheet, the route, the
    /// loop's stops, the rooms visited and the exits barred to it; absent without a world pack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<MapMarks>,
    /// What is in the room with the character (C-164): its monsters, players, items and coins
    /// as the game last showed them; absent in the dark, with the position unknown, or
    /// without a world pack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub here: Option<RoomHere>,
    /// The bot (M2's "fight here"); absent without a world pack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot: Option<Bot>,
    /// The bot's current run, from Start to Stop or a death; absent when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<RunStats>,
    /// Where the character died, fled from and stopped, newest first (at most ten), whether
    /// or not the bot was running; absent without a world pack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub places: Option<Vec<Place>>,
    /// What the errand in progress is doing (`pick_up_all`, `equip_all`); absent when there is
    /// none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub errand: Option<String>,
    /// Which rules the server plays, as the brain found out (C-064).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_set: Option<RuleSetView>,
}

/// Which rules a session's server plays (docs/brain.md "Rule sets"): stock MajorMUD 1.11p or
/// Quicksilver 1.20, unknown until the brain knows (it then plays as 1.11p).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields)]
pub struct RuleSetView {
    /// `unknown`, `1.11p` or `1.20`.
    pub rules: String,
    /// Why: `the server answered help 1.20`, `no help 1.20 topic`, or the 1.20-only line seen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// What the server was found to play at an earlier login. Shown only: the brain finds
    /// out again at every login.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remembered: Option<String>,
    /// How many times `help 1.20` was asked this login.
    #[serde(default)]
    pub probes: u32,
    /// The server's `help 1.20` topic, line by line, when it answered with it (empty
    /// otherwise).
    #[serde(default)]
    pub help: Vec<String>,
}

/// A room the character is remembered to have been in, and why (`CharacterState::places`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Place {
    /// RFC 3339.
    pub at: String,
    /// `death` (its gear is in the room), `flee` or `stopped`.
    pub kind: String,
    pub map: i64,
    pub room: i64,
    /// The room's name; empty when the world pack does not know it.
    pub name: String,
    /// What happened: who it fled from, why the bot stopped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub detail: Option<String>,
}

/// A run's numbers so far (`docs/plan/03-engine.md` section 2): recomputed on each event and
/// every minute.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RunStats {
    /// When Start was pressed (RFC 3339).
    pub run_started_at: String,
    /// Exp gained over the wall time since Start (a minute at least).
    pub exp_per_hour: u64,
    pub kills: u64,
    pub deaths: u64,
    pub flees: u64,
    pub rests: u64,
    pub exp_gained: i64,
}

/// One of the last runs, in a `stats` message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RunSummary {
    /// RFC 3339.
    pub started_at: String,
    /// RFC 3339; absent while the run goes on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ended_at: Option<String>,
    /// The loop it ran (Task mode); absent for "fight here".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub loop_id: Option<String>,
    /// Whole minutes from start to end (to now, while it goes on).
    pub minutes: u64,
    pub exp_per_hour: u64,
    pub kills: u64,
    pub deaths: u64,
    pub flees: u64,
    pub rests: u64,
    pub exp_gained: i64,
}

/// The character's exp and HP at a moment of a run (every minute).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ExpSample {
    /// RFC 3339.
    pub at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub exp: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hp: Option<i32>,
}

/// Where the current run's time went, in whole seconds, in a `stats` message: what the
/// character was doing while the brain watched it. Time the brain was not running is in none
/// of them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TimeSpent {
    /// Fighting (Fight, or in combat).
    pub fight_secs: u64,
    pub flee_secs: u64,
    /// Resting, or Recover waiting to rest or healing.
    pub rest_secs: u64,
    /// Walking: loop legs, Go to, the walk to a rest and home.
    pub walk_secs: u64,
    /// Looting, casting blessings, sneaking.
    pub upkeep_secs: u64,
    /// The bot running with nothing to do: waiting for a monster or the party.
    pub wait_secs: u64,
    pub paused_secs: u64,
    /// Out of the realm, or the connection down, during the run.
    pub away_secs: u64,
}

/// The coins a run's stashes hid in one room (C-097), in a `stats` message: what the game
/// confirmed (`You hid 76 gold crowns.`). Platinum and runic are never stashed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Stashed {
    /// `map:room`, as the map shows it: `15:12`.
    pub room: String,
    pub gold: u64,
    pub silver: u64,
    pub copper: u64,
}

/// The character's combat numbers since the player last reset them (C-050), in a `stats`
/// message. Rates are in thousandths (`714` is 71.4%), averages in tenths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CombatStats {
    /// The last reset (RFC 3339).
    pub since: String,
    /// Every melee attempt: hits, crits, backstabs, glances and misses.
    pub swings: u64,
    /// Landed (hit, crit, backstab, glance) of the swings.
    pub accuracy_per_mille: u32,
    /// Critical blows (backstabs that crit among them) of those landed.
    pub crit_rate_per_mille: u32,
    /// `hit`, `crit`, `backstab` and `cast`, then on a Quicksilver 1.20 server `opening` and
    /// `weave` (their share is of normal hits, which they follow), those with a count.
    pub rows: Vec<DamageRow>,
    pub misses: u64,
    /// Misses the target dodged (counted in `misses`).
    pub dodged: u64,
    /// Blows that landed on armour and did nothing.
    pub glances: u64,
    /// `bs` / `backstab` commands sent, the bot's or typed.
    pub backstab_tries: u64,
    /// Backstabs that were also critical (counted in the `backstab` row).
    pub backstab_crits: u64,
    /// Attack casts that failed or were resisted, in a fight.
    pub cast_misses: u64,
    /// Damaging casts of all casts tried in a fight.
    pub cast_accuracy_per_mille: u32,
    /// The damage of a round, blows and spells: `kind` is `round`, `count` the rounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub round: Option<DamageRow>,
    pub kills: u64,
    pub flees: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub lowest_hp: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub lowest_mana: Option<i64>,
    /// Weaves the target resisted (1.20): no damage, not in the `weave` row.
    #[serde(default)]
    pub weaves_resisted: u64,
    /// Kills whose last own line was a spell, a cast or a weave (counted in `kills`).
    #[serde(default)]
    pub spell_kills: u64,
    /// Monster blows taken for the ward the character guards (1.20 `guard`).
    #[serde(default)]
    pub intercepts: u64,
    /// Monsters hit often and never woven into, by a character that weaves into others: likely
    /// immune to its spells (1.20).
    #[serde(default)]
    pub no_weave: Vec<String>,
    /// Each attack's outcomes (C-123): the swing, the backstab, and each attack spell by name,
    /// those tried at all.
    #[serde(default)]
    pub attacks: Vec<AttackRow>,
    /// Monster blows at the character (C-124); absent with none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub taken: Option<TakenRow>,
    /// Each kind of monster fought (C-124), by name.
    #[serde(default)]
    pub monsters: Vec<FoeRow>,
    /// The character's damage by element (C-159): its spells', its weapons' spells' and its
    /// shields' lines whose spell has an element (none is left out), most first.
    #[serde(default)]
    pub elements: Vec<ElementDamage>,
}

/// Damage of one element (C-159): `element` is the spell record's (0 cold, 1 fire, 2 stone,
/// 3 lightning, 5 water, 6 poison; 4, none, is never sent).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ElementDamage {
    pub element: u8,
    pub damage: i64,
}

/// Monster blows at the character (C-124), in [`CombatStats`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TakenRow {
    /// Every blow: hits, misses, dodged and deflected.
    pub blows: u64,
    pub hits: u64,
    pub misses: u64,
    /// The character dodged.
    pub dodged: u64,
    /// The armour took it all.
    pub deflected: u64,
    /// The damage of the hits.
    pub min: i64,
    pub max: i64,
    pub avg_tenths: i64,
    /// Monsters' spells on the character with an amount (C-159), not counted in the blows:
    /// how many and their damage.
    #[serde(default)]
    pub spell_hits: u64,
    #[serde(default)]
    pub spell_damage: i64,
    /// The spells' damage by element, those with one.
    #[serde(default)]
    pub elements: Vec<ElementDamage>,
}

/// One kind of monster the character fought (C-124), in [`CombatStats`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FoeRow {
    /// Without adjectives, lower case.
    pub name: String,
    /// Its deaths while the character fought it.
    pub kills: u64,
    /// The exp right after those deaths.
    pub exp: u64,
    /// The character's rounds with a blow or cast at it.
    pub rounds: u64,
    /// The character's damage to it.
    pub dealt: i64,
    /// Its damage to the character (blows and spells), its blows at it and the hits among
    /// them.
    pub taken: i64,
    pub blows: u64,
    pub hits: u64,
    /// The character's damage to it by element (C-159): where a resistance shows.
    #[serde(default)]
    pub elements: Vec<ElementDamage>,
}

/// The time a `combat_detail` covers (C-125).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum CombatWindow {
    /// Since the player last reset the combat numbers.
    #[default]
    Reset,
    /// The last hour.
    Hour,
    /// The last 24 hours.
    Day,
}

/// UI → brain: a character's combat numbers over a window, with their histograms (answered
/// with a `combat_detail`, C-125).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CombatDetailRequest {
    pub session: SessionId,
    #[serde(default)]
    pub window: CombatWindow,
}

/// How often each amount of damage came (C-125): `[damage, count]` pairs, smallest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HistRow {
    /// `round`, `all`, `taken`, or an attack's kind (`swing`, `backstab`, `cast`).
    pub kind: String,
    /// The spell's name, for a cast.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    pub values: Vec<(i64, u64)>,
}

/// Brain → UIs: the answer to a `combat_detail_request` (C-125).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CombatDetail {
    pub session: SessionId,
    pub window: CombatWindow,
    /// The numbers over the window, `since` its true start (later than asked when the numbers
    /// were reset in it, or kept for less time); absent when nothing was counted in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stats: Option<CombatStats>,
    /// Over the same window.
    pub hists: Vec<HistRow>,
}

/// UI → brain: the fights of a character, or of its party, from a time on (answered with
/// `fights`, C-160).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FightsRequest {
    pub session: SessionId,
    /// The fights of the party `session` is in (the members' rows joined into one fight each),
    /// rather than its own.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub party: bool,
    /// The window's start (RFC 3339): the fights that started at or after it. Absent: every
    /// fight kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub since: Option<String>,
}

/// How a fight ended (C-160).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FightResult {
    /// Nothing left in the room to fight.
    #[default]
    Cleared,
    Fled,
    Died,
    /// The character went elsewhere, left the realm, or stopped fighting what is still here.
    Left,
    /// Not over yet (in `under_way` only).
    UnderWay,
}

/// One source of a fighter's damage in a fight (C-160): `kind` as in [`AttackRow`] (`swing`,
/// `backstab`, `cast`, `proc`, `shield`), or `opening` and `weave` (1.20).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SourceDamage {
    pub kind: String,
    /// The spell, for a cast; `item: spell` for a weapon's spell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    pub damage: i64,
    /// Its lines: blows (misses among them), casts' and chains' lines.
    pub lines: u32,
    /// An area spell's (C-172): its damage with what its lines did not show, an estimate.
    /// Each area line shows the first monster's amount only; this counts it once for every
    /// monster the room held at the cast. Never in `damage` or any total; absent for a source
    /// with no area line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub about: Option<i64>,
}

/// One fighter's part of a fight (C-160): a session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MemberDamage {
    pub member: SessionId,
    pub damage: i64,
    pub taken: i64,
    /// Most damage first.
    pub sources: Vec<SourceDamage>,
}

/// One fight (C-160): a character's, or its party's, the members' rows joined.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FightRow {
    /// When it started (RFC 3339).
    pub started_at: String,
    /// What the room held: names with counts, `2 lava elemental, fire giant`.
    pub held: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub room: Option<RoomKey>,
    pub rounds: u32,
    /// Everybody's damage, and per round (rounded).
    pub damage: i64,
    pub per_round: i64,
    pub taken: i64,
    pub kills: u32,
    pub exp: u64,
    pub result: FightResult,
    /// The member that fled or died, for a party's fight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub who: Option<SessionId>,
    /// The HP (percent) of the one that fled or died, or of the character, at the end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hp_percent: Option<i32>,
    /// Damage of the killing lines beyond the hit points left, over the kills where the pack
    /// gives the monster's hit points and our lines account for all of them; absent when no
    /// kill does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub overkill: Option<i64>,
    /// Who struck first, with what, and that source's lines in its first round.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub opened_by: Option<FightOpener>,
    /// Each member's part, most damage first.
    pub members: Vec<MemberDamage>,
}

/// Who opened a fight (C-160): `2 swings`, `earthquake`, `elemental fury ×2`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FightOpener {
    pub member: SessionId,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    pub lines: u32,
}

/// The one-round fights against one kind of room (C-160): what it held, with the counts seen
/// (`3–4 magma worm`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FightGroup {
    pub held: String,
    pub times: u32,
    /// Per fight, rounded.
    pub damage: i64,
    /// Damage per kill, rounded; 0 with no kill.
    pub per_kill: i64,
    /// Overkill in thousandths of the damage, over the fights that have it; absent with none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub overkill_per_mille: Option<u32>,
    /// How many of the `times` fights the overkill is from (C-172): fewer than `times` makes
    /// it an estimate for the group.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    #[ts(as = "Option<u32>", optional)]
    pub overkill_of: u32,
    /// The commonest opener.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub opened_by: Option<FightOpener>,
    /// Exp per fight, rounded.
    pub exp_each: u64,
}

/// How many fights took so many rounds (C-160): `1`, `2`, `3-5`, `6+`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RoundsBin {
    pub rounds: String,
    pub fights: u32,
}

/// Brain → UIs: the answer to a `fights_request` (C-160).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FightStats {
    pub session: SessionId,
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub party: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub since: Option<String>,
    /// The members whose fights these are: the session alone, or its party.
    pub members: Vec<SessionId>,
    /// The fights over, in the window.
    pub fights: u32,
    /// The four bins, always.
    pub rounds: Vec<RoundsBin>,
    /// The one-round fights by what the room held, the most often first.
    pub one_round: Vec<FightGroup>,
    /// The fights of two rounds or more: how many and their rounds on average (tenths), and
    /// the newest [`FIGHT_ROWS`] of them, newest first.
    pub longer: u32,
    pub longer_rounds_tenths: u32,
    pub longer_rows: Vec<FightRow>,
    /// The fight going on, if one is: its numbers so far.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<FightRow>>", optional)]
    pub under_way: Vec<FightRow>,
    /// The game's round, in milliseconds (C-172): what turns damage per round into damage
    /// per second.
    #[serde(default = "round_ms")]
    pub round_ms: u32,
    /// The rounds of the fights over in the window (C-172), each fight once however many
    /// members were in it: what the party's damage per round is over.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    #[ts(as = "Option<u32>", optional)]
    pub fought_rounds: u32,
    /// Each member's damage and damage taken over the fights over in the window, by source
    /// (C-172): every member of `members` that fought, most damage first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<MemberDamage>>", optional)]
    pub totals: Vec<MemberDamage>,
    /// The newest fight over (C-172), one round or more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last: Option<FightRow>,
    /// The fights over by the step of `minute_step` minutes they started
    /// in (C-172), oldest first, at most [`FIGHT_POINTS`]; steps with no fight are left out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<FightMinute>>", optional)]
    pub minutes: Vec<FightMinute>,
    /// How many minutes each of `minutes` covers (C-172): 1, more when the fights span more
    /// than [`FIGHT_POINTS`] minutes. The steps count from the first fight's minute.
    #[serde(default = "one_u32", skip_serializing_if = "is_one_u32")]
    #[ts(as = "Option<u32>", optional)]
    pub minute_step: u32,
    /// What happened between the fights (C-172), oldest first: the party moved to another
    /// area, a member fled or died. The newest [`FIGHT_MARKS`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<FightMark>>", optional)]
    pub marks: Vec<FightMark>,
}

/// One step's fights (C-172), in a [`FightStats`]: a minute, or
/// [`FightStats::minute_step`] minutes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FightMinute {
    /// The step's start (RFC 3339), on a whole minute.
    pub at: String,
    /// The rounds of the fights that started in it.
    pub rounds: u32,
    /// Each member's damage in them, in the order of [`FightStats::members`].
    pub damage: Vec<i64>,
}

/// What a [`FightMark`] marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FightMarkKind {
    /// The first fight in another area than the fight before it.
    Moved,
    Fled,
    Died,
}

/// A moment on the fights' time line (C-172).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FightMark {
    /// RFC 3339: the fight's start for a move, its end for a flight or a death.
    pub at: String,
    pub kind: FightMarkKind,
    /// Who fled or died.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub who: Option<SessionId>,
    /// The area moved to: a room's name up to its first comma.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub area: Option<String>,
}

/// How many marks a [`FightStats`] carries.
pub const FIGHT_MARKS: usize = 100;

/// At most this many entries in [`FightStats::minutes`]: a longer span is summed into steps
/// of several minutes (the Damage view's chart has as many points).
pub const FIGHT_POINTS: usize = 120;

/// The game's round in milliseconds (`kb/combat.md` "The round").
pub const ROUND_MS: u32 = 5000;

fn round_ms() -> u32 {
    ROUND_MS
}

fn one_u32() -> u32 {
    1
}

fn is_one_u32(n: &u32) -> bool {
    *n == 1
}

fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}

/// How many longer fights a [`FightStats`] lists.
pub const FIGHT_ROWS: usize = 200;

/// One attack's tries and how they came out (C-123), in [`CombatStats`]. The rates are left to
/// the page: `tries` is `hits + misses + glances + resisted`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AttackRow {
    /// `swing`, `backstab`, `cast`, `proc` (a weapon's spell on a hit, C-159) or `shield` (a
    /// damage shield answering a blow).
    pub kind: String,
    /// The spell's name, for a cast; `<item>: <spell>` for a proc.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    pub tries: u64,
    /// Blows or casts that did damage, crits among them.
    pub hits: u64,
    pub crits: u64,
    /// Dodges among them.
    pub misses: u64,
    pub dodged: u64,
    /// Blows the armour took all of.
    pub glances: u64,
    /// Casts resisted or failed.
    pub resisted: u64,
    /// The damage of the hits.
    pub min: i64,
    pub max: i64,
    pub avg_tenths: i64,
    /// Mana spent on the casts, the `spells` screen's cost each; 0 for blows or not known.
    pub mana: u64,
    /// Damage per mana spent, in hundredths; 0 without mana.
    pub per_mana_hundredths: i64,
    /// A cast's or a proc's uses that did damage and its damage lines (C-159): the same for a
    /// plain spell (meteor swarm four times a round is four of each); a chain (elemental fury)
    /// is one cast and a line per link. 0 for blows and shields.
    #[serde(default)]
    pub casts: u64,
    #[serde(default)]
    pub lines: u64,
    /// The damage by element, those with one (none is left out): empty when all was none.
    #[serde(default)]
    pub elements: Vec<ElementDamage>,
    /// An area spell's: the monsters in the room at each cast, summed. Its line shows the
    /// first monster's amount only, so `about` = average × `area_seen` / `casts` is an
    /// estimate, never put in a total.
    #[serde(default)]
    pub area_seen: u64,
}

/// One kind of damage in [`CombatStats`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DamageRow {
    pub kind: String,
    pub count: u64,
    /// Of all swings; of normal hits for `opening` and `weave`; 0 for `round`.
    pub per_mille: u32,
    pub min: i64,
    pub max: i64,
    pub avg_tenths: i64,
}

/// Whether the bot is playing a character (`docs/plan/03-engine.md` section 5).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum BotState {
    /// Sends nothing; the player plays. The default.
    #[default]
    Stopped,
    Running,
    /// Sends nothing until resumed: the player took over, or asked for a pause.
    Paused,
}

/// The mode in control (`docs/plan/03-engine.md` section 4).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum BotMode {
    #[default]
    Idle,
    Fight,
    Recover,
    Flee,
    /// Picking up coins left in the room.
    Loot,
    /// Casting a lasting spell the player ticked that is off (C-047).
    Bless,
    /// Sneaking: before a move, or a follower after a fight (C-048).
    Sneak,
    /// Running a loop (`run_loop`): walking to its next stop, or waiting there for respawns.
    Task,
    /// Hiding the silver, gold and copper carried in a loop's first stop (C-092).
    Stash,
}

/// What the bot is doing for a character.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Bot {
    pub state: BotState,
    pub mode: BotMode,
    /// One line on what it is doing and why ("Fight: large giant rat").
    pub narration: String,
    /// A few words on what it is doing now, for the Parties panel: "attacking large giant
    /// rat", "healing Lauren", "resting", "fleeing". None while paused or stopped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub doing: Option<String>,
    /// Why it stopped or paused, when it did so by itself or for the player.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reason: Option<String>,
    /// The loop it runs (`run_loop`), while it runs one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub task: Option<Task>,
    /// The walk it was asked for (`walk_to`, `walk_loop`), while it is on one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub journey: Option<Journey>,
    /// The monster rules it plays by: the defaults, what this session learned (a stalemate)
    /// and what the player set (`set_monster_rule`). The longest pattern a name holds wins.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<MonsterRuleEntry>>", optional)]
    pub monster_rules: Vec<MonsterRuleEntry>,
    /// The attack spells the character knows, for the player to choose from (C-099). Left
    /// out when it knows none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<AttackSpellOption>>", optional)]
    pub attack_spells: Vec<AttackSpellOption>,
    /// The attack spell the player chose (`set_attack_spell`), by short name: Fight casts only
    /// it. Left out for auto, the strongest it can pay for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub attack_spell: Option<String>,
    /// Boss fight mode (`set_boss_mode`, C-100): it fights where it stands, never flees or
    /// walks, casts no blessings and hangs up at its own line. Left out when off.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub boss_mode: bool,
    /// Whether the bot may flee (`set_flee`, C-143): on with Start, a loop or a Go to, off on
    /// entering the realm, the player's to turn either way. Boss fight mode never flees,
    /// whatever this is. Left out when off.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub flee_on: bool,
    /// The Combat switch is off (`set_combat`, C-161): it attacks nothing, opens no fight and
    /// does not fight back. The player's, kept with the bot's record; also set while a Go to
    /// asked for without fighting holds it off. Left out when on.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub combat_off: bool,
    /// The items it picks up and how many of each it keeps carried (`set_collect_items`,
    /// C-102). Left out when none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<CollectItem>>", optional)]
    pub collect_items: Vec<CollectItem>,
    /// The area attack spells the character knows (fireball, swarm), for the player to
    /// choose from (C-105). Left out when it knows none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<AttackSpellOption>>", optional)]
    pub area_spells: Vec<AttackSpellOption>,
    /// The area spell the player chose (`set_area_spell`), by short name. Left out for auto,
    /// the strongest it can pay for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub area_spell: Option<String>,
}

/// An item the bot picks up off the floor until it carries `count` of it (C-102).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CollectItem {
    /// The game's name for it (`darkwood ring`).
    pub name: String,
    pub count: u32,
}

/// An attack spell a character knows (C-099).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AttackSpellOption {
    pub short: String,
    pub name: String,
    pub mana: u32,
}

/// What the bot does about a monster, by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MonsterRuleKind {
    /// Never attack it and never leave because of it; fight back if it attacks. The old
    /// `never_fight` and `flee_from` are read as this (C-073).
    Ignore,
    /// Keep out of the room it was last seen in when there is another way.
    Avoid,
    /// Attack it before anything else in the room, attackers included; every boss by default
    /// (C-075).
    First,
    /// The player switched a default or learned rule off for this pattern.
    Off,
}

// By hand, for the old names: `ts-rs` does not read serde's `alias`.
impl<'de> Deserialize<'de> for MonsterRuleKind {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Ok(match s.as_str() {
            "ignore" | "never_fight" | "flee_from" => MonsterRuleKind::Ignore,
            "avoid" => MonsterRuleKind::Avoid,
            "first" => MonsterRuleKind::First,
            "off" => MonsterRuleKind::Off,
            other => {
                return Err(serde::de::Error::unknown_variant(
                    other,
                    &["ignore", "avoid", "first", "off"],
                ));
            }
        })
    }
}

/// Where a monster rule comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RuleSource {
    /// wayfarer's own list.
    Default,
    /// The bot learned it this session: a fight that was a stalemate.
    Session,
    /// The player set it (`set_monster_rule`, or the brain's `--ignore`).
    Player,
}

/// One monster rule: a pattern matches a name that holds it, in any case.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MonsterRuleEntry {
    pub pattern: String,
    pub rule: MonsterRuleKind,
    pub source: RuleSource,
    /// Why wayfarer has it, for a default rule (the page's tooltip).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reason: Option<String>,
}

/// The loop the bot runs, and where it is on it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Task {
    /// The loop's id, as `loops` listed it.
    pub loop_id: String,
    pub loop_name: String,
    /// The stop it is at or walking to, from 0, an index into `stops`.
    pub stop: u32,
    /// The loop's stops, in walking order.
    pub stops: Vec<RoomKey>,
    /// The stops it passes by (unticked).
    #[serde(default)]
    pub skip: Vec<RoomKey>,
}

/// A walk the bot was asked for: a Go to (`walk_to`) or a loop walked once (`walk_loop`). It
/// fights on the way; at the end the journey is over and the bot plays where it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Journey {
    /// "Newhaven, Arena" for a Go to, "loop Newhaven" for a loop walk.
    pub name: String,
    /// Where it is walking to now.
    pub to: RoomKey,
    /// A Go to with `fight` off: it fights nothing on the way.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub passive: bool,
}

/// Which numbers a `stats_reset` zeroes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum StatsPart {
    /// The run: exp/hr, kills, deaths, flees and rests.
    Run,
    /// The combat numbers.
    Combat,
}

/// A `bot_control` request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum BotAction {
    /// Start playing in the current room.
    Start,
    /// Stop: the player plays.
    Stop,
    /// Hold after the action in flight.
    Pause,
    /// Re-sync, then carry on.
    Resume,
    /// An errand: pick up the coins and items in the room (with the bot stopped or paused).
    PickUpAll,
    /// An errand: wear and wield what is carried, into empty slots only.
    EquipAll,
    /// An errand: buy the spells the class lacks that the cash covers (the plan, `spell_plan`),
    /// drawing from the Bank of Godfrey when it falls short, and read the scrolls.
    BuySpells,
    /// An errand: walk to the right trainer and `train` until it will not; the character stays
    /// there (to train stats, which the bot never does).
    Train,
    /// An errand: walk to the room the character last died in, and pick up and equip what it
    /// dropped.
    RecoverPile,
    /// End the errand in progress.
    CancelErrand,
}

/// A room of the world pack: its map and room number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
pub struct RoomKey {
    pub map: i64,
    pub room: i64,
}

/// The position belief: the room the brain takes the character to be in (the lowest key among
/// the candidates), how many rooms it might be, and the last room title seen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields)]
pub struct Position {
    /// Absent when the position is unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room: Option<i64>,
    /// How many rooms fit what was seen: 1 is certain, 0 unknown.
    pub candidates: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// A walk the brain is making (`walk_to`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Walking {
    pub to: RoomKey,
    /// The destination's name.
    pub name: String,
    /// Steps of the route not yet confirmed, the one in progress included.
    pub steps_left: u32,
    /// The step in progress, from 1, counted over the whole walk (replans included).
    pub step: u32,
    /// What the walker will type for each step left, the one in progress first: `n`, or a
    /// text exit's phrase (`borrow skiff`). A closed door adds an `open` it does not list.
    #[serde(default)]
    pub commands: Vec<String>,
    /// The walk stops one room short of this boss lair (`walk_to`'s `stop_short`): `to` is the
    /// room before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub short_of: Option<BossLair>,
}

/// A boss lair: a room whose spawn pool holds a monster that spawns one at a time, or that a
/// MegaMud waypoint flags boss.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BossLair {
    pub map: i64,
    pub room: i64,
    pub name: String,
    /// Its bosses, by name (none when only a waypoint says so).
    pub bosses: Vec<String>,
}

/// What a `found` result names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FoundKind {
    /// Every room with this exact name.
    Rooms,
    /// Well-known places: a shop, bank or trainer by its room name, or a MegaMud waypoint
    /// (a boss's, or another).
    Shop,
    Bank,
    Trainer,
    Boss,
    Place,
    /// A monster, with the rooms it spawns in.
    Monster,
}

/// A room of a `found` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FoundRoom {
    pub map: i64,
    pub room: i64,
    pub name: String,
    /// Route length from the character, when within 200 steps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub steps: Option<u32>,
    /// No way there from the character's room. Neither this nor `steps`: far, or the
    /// character's room is unknown.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub no_route: bool,
    /// With `no_route`: why, as the brain sees it. The first exit the character may not take
    /// on the way an unrestricted traveller would go ("the exit north of Stone Hallway is for
    /// level 10 and up").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub why: Option<String>,
    /// A boss lair: `walk_to` stops one room short of it by default.
    pub boss: bool,
}

/// A lasting spell a character knows and can keep on itself or its party (C-047: bless,
/// barkskin, holy aura), and whether the player ticked it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BlessingSpell {
    pub short: String,
    pub name: String,
    pub mana: u32,
    /// The player ticked it: the bot keeps it on.
    pub chosen: bool,
    /// On the character now, as far as the brain knows.
    pub on: bool,
    /// The other characters of the gateway the spell can be kept on (C-131), for a spell the
    /// game lets go on another player (Self or Single: speed, bless); empty otherwise.
    #[serde(default)]
    pub others: Vec<BlessingTarget>,
}

/// Another character a blessing is kept on (C-131).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BlessingTarget {
    /// Its first name as the game shows it (`Riley`); the brain sends the cast at it in lower
    /// case (`sped riley`).
    pub name: String,
    /// The player ticked it: the bot keeps the spell on that character.
    pub chosen: bool,
    /// On that character now, as far as its own session or the caster knows.
    pub on: bool,
}

/// One character's blessings: the lasting spells it knows, ticked or not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Blessings {
    pub session: SessionId,
    pub spells: Vec<BlessingSpell>,
}

/// A party as the player defined it (`docs/plan/10-party-play.md`): its leader and one to five
/// followers, by session id. `id` is the brain's (empty in a `party_save` makes a new one).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PartyDef {
    pub id: String,
    pub leader: SessionId,
    pub followers: Vec<SessionId>,
    /// Who guards whom (Quicksilver 1.20 `guard`, C-068): the player's choice, members of
    /// this party. Left out when there are none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<GuardPair>>", optional)]
    pub guards: Vec<GuardPair>,
    /// The member that attacks last (C-132): the player's choice, a member of this party. When
    /// another member engages, it sends its own attack or cast again, which puts it behind
    /// them in the round. Left out when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub attack_last: Option<SessionId>,
}

/// One member of a party guarding another (Quicksilver 1.20): monster blows aimed at the ward
/// may hit the guard instead.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GuardPair {
    pub guard: SessionId,
    pub ward: SessionId,
}

/// Where one member of a party stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum MemberState {
    /// In the leader's party in the game.
    Joined,
    /// Not in it yet: forming up when it is in the leader's room.
    NotJoined,
    /// Logged off or its bot not running, or the leader not in the realm: not waited for.
    Away,
    /// Dropped out of the party in the game; the leader waits.
    Separated,
    /// Walking to the leader.
    Walking,
    /// The party is resting for it.
    Resting,
    /// It cannot get to the leader; `detail` says why.
    Unreachable,
}

/// A party member's place in the battle line (`party.rank`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum PartyRank {
    Front,
    Mid,
    Back,
}

/// One member's state in a `parties` message (the leader is a member too).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MemberStatus {
    pub session: SessionId,
    pub state: MemberState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub detail: Option<String>,
    /// Its rank as the leader's last `par` showed it, while it is in the party in the game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub rank: Option<PartyRank>,
    /// The member it is guarding, as the game said (1.20 `guard`): the ward's in-game name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub guarding: Option<String>,
    /// Who is guarding it, as the game said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub guarded_by: Option<String>,
}

/// A party and how each member stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PartyStatus {
    pub party: PartyDef,
    pub members: Vec<MemberStatus>,
}

/// One result of a `find`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Found {
    pub kind: FoundKind,
    pub name: String,
    /// The nearest of its rooms, at most 20.
    pub rooms: Vec<FoundRoom>,
    /// How many rooms it names in all.
    pub count: u32,
    /// The bosses of its boss lairs (for a monster, itself if it is one), by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub monsters: Option<Vec<String>>,
}

/// What kind of place a room is, for the map panel to mark: from the room's type and shop,
/// and from the MegaMud waypoint resolved to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RoomKind {
    Shop,
    Trainer,
    Bank,
    Arena,
    Lair,
}

/// One room of a `map_view`. `x` grows east, `y` south, `level` up; the center is (0, 0, 0).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MapRoom {
    pub map: i64,
    pub room: i64,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub level: i32,
    /// Monsters spawn here.
    pub spawns: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kind: Option<RoomKind>,
    /// The character has been here (certainly) since the brain started.
    pub visited: bool,
    /// One of the rooms the character may be in now.
    pub candidate: bool,
    /// Its cell was taken by another room: drawn there, nothing placed beyond it.
    pub collides: bool,
}

/// How an exit of a `map_view` is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ExitKind {
    Plain,
    Door,
    Hidden,
    /// Taken by typing a phrase (`borrow skiff`).
    Text,
}

/// An exit between two rooms of a `map_view`. A two-way pair is listed once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MapExit {
    pub from: RoomKey,
    pub to: RoomKey,
    /// `n`, `s`, ..., `u`, `d`.
    pub dir: String,
    pub kind: ExitKind,
    /// The far room has no exit back.
    pub one_way: bool,
}

/// UI → brain: one sheet of the map whole (answered with `map_sheet`, C-163).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MapSheetRequest {
    pub session: SessionId,
    /// The sheet's id (1 is the largest); left out, the sheet the character is believed on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sheet: Option<u32>,
}

/// A room of a [`MapSheet`]: `[map, room, x, y, level, kind, flags]`. `kind`: 0 none, 1 shop,
/// 2 trainer, 3 bank, 4 arena, 5 lair (the room's type, as [`RoomKind`]). `flags`: 1 monsters
/// spawn here ([`ROOM_SPAWNS`]), 2 a boss lair ([`ROOM_BOSS`]).
pub type SheetRoom = (i64, i64, i32, i32, i32, u8, u8);

/// An exit of a [`MapSheet`] that fits, drawn as a line: `[from, to, dir, type, mark,
/// one_way]`, `from` and `to` indexes into the sheet's `rooms`, `dir` 0-9 (N S E W NE NW SE SW
/// U D), `type` the game's exit type code (0 Normal, 2 Key, 6 Hidden, 7 Door, 10 Text, 11
/// Gate, 15 Level, ...), `mark` one of the `MARK_` codes, `one_way` 1 when the far room has no
/// exit back. A pair of exits that undo each other with the same type and mark is listed once.
pub type SheetExit = (u32, u32, u8, u8, u8, u8);

/// An exit of a [`MapSheet`] that does not fit, drawn as a marker at its room: `[from, dir,
/// to_map, to_room, to_sheet, type, mark]`, `to_sheet` 0 when the room it leads to has no
/// place.
pub type SheetMisfit = (u32, u8, i64, i64, u32, u8, u8);

/// [`SheetRoom`]'s flag: monsters spawn in the room.
pub const ROOM_SPAWNS: u8 = 1;
/// [`SheetRoom`]'s flag: a boss lair (its bosses in `map_room`).
pub const ROOM_BOSS: u8 = 2;

/// An exit's mark (C-163): a plain open exit has none.
pub const MARK_NONE: u8 = 0;
/// A door or gate the pack has shut but not locked.
pub const MARK_DOOR: u8 = 1;
/// A locked door or gate, or a Key exit.
pub const MARK_LOCKED: u8 = 2;
/// A hidden exit: searched for, opened by phrases, or opened from elsewhere.
pub const MARK_HIDDEN: u8 = 3;
/// Taken by typing a phrase (a Text exit).
pub const MARK_PHRASE: u8 = 4;
/// It asks something of who goes through: a level, class, race or alignment, an item, a toll,
/// a spell or an ability; or it is a trap.
pub const MARK_GATE: u8 = 5;

/// An area's rooms on one level of a sheet, for the names shown far out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SheetArea {
    pub name: String,
    pub level: i32,
    pub rooms: u32,
    /// The middle of its rooms, in tenths of a cell.
    pub x10: i32,
    pub y10: i32,
}

/// Brain → UIs: one sheet of the map (C-163), the answer to a `map_sheet_request`: its rooms
/// and exits, no names but its areas'. It depends on the world pack alone, so a page keeps it
/// for as long as the brain's pack (`brain_info`'s `world_pack`) is the same.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MapSheet {
    pub session: SessionId,
    /// 0 with `missing`.
    pub sheet: u32,
    /// Why there is no sheet: `no places` (the world pack was built before them), `no world
    /// pack`, `no such sheet`, `the position is unknown`. The rest is empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub missing: Option<String>,
    /// Its largest area's.
    pub name: String,
    pub min_x: i32,
    pub min_y: i32,
    pub max_x: i32,
    pub max_y: i32,
    pub min_level: i32,
    pub max_level: i32,
    /// In (map, room) order.
    pub rooms: Vec<SheetRoom>,
    pub exits: Vec<SheetExit>,
    pub misfits: Vec<SheetMisfit>,
    pub areas: Vec<SheetArea>,
}

/// What the map marks for one character (C-163), in its `character` as `map`: sent when it
/// changes, beside the sheets the page keeps.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MapMarks {
    /// The sheet of the room the brain believes the character is in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sheet: Option<u32>,
    /// That room; absent when the position is unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub at: Option<RoomKey>,
    /// The brain is sure of the room.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub sure: bool,
    /// While it is not: the rooms it may be (the first [`MARK_CANDIDATES`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<RoomKey>>", optional)]
    pub candidates: Vec<RoomKey>,
    /// The walk under way: the rooms still to pass, from the one the character is in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<RoomKey>>", optional)]
    pub route: Vec<RoomKey>,
    /// The stops of the loop the bot runs, in walking order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<RoomKey>>", optional)]
    pub stops: Vec<RoomKey>,
    /// The rooms of `sheet` the character has been in (certainly) since the brain started,
    /// by `"map/room"`: an object, so a patch carries only the rooms added.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(as = "Option<BTreeMap<String, bool>>", optional)]
    pub visited: BTreeMap<String, bool>,
    /// The exits of `sheet` this character cannot pass (a level, class, race or alignment it
    /// does not have, an item or key not held that no shop sells, a toll, a door beyond its
    /// strength): `[map, room, dir]`, `dir` as in [`SheetExit`]. Only exits that ask something
    /// are looked at: a plain exit given up on this session is not listed, though
    /// [`MapCardExit::barred`] counts it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<(i64, i64, u8)>>", optional)]
    pub barred: Vec<(i64, i64, u8)>,
}

/// What is in the room with the character (C-164), in its `character` as `here`: the room
/// view's `Also here:` with the arrivals, departures and deaths since, and the floor as last
/// seen. No health for a monster: the game does not say it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RoomHere {
    /// The monsters, a name once with how many have it, in the order the room listed them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<HereMonster>>", optional)]
    pub monsters: Vec<HereMonster>,
    /// The players, in the order the room listed them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<HerePlayer>>", optional)]
    pub players: Vec<HerePlayer>,
    /// The items on the floor, by name, as the room view listed them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<HereItem>>", optional)]
    pub items: Vec<HereItem>,
    /// The coins on the floor, by the game's name for them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<CoinCount>>", optional)]
    pub coins: Vec<CoinCount>,
}

/// Monsters of one name in the room (C-164).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HereMonster {
    /// As the room names it (`fat giant rat`).
    pub name: String,
    pub count: u32,
    /// The brain takes it for hostile: the bot would fight it (evil, not an NPC, by the world
    /// pack's records and the colour of its name), or it attacks the character.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub hostile: bool,
    /// A boss (one alive at a time, back hours after a kill).
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub boss: bool,
    /// The bot is fighting one of them.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub fought: bool,
}

/// A player in the room (C-164).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HerePlayer {
    /// As `Also here:` gives it: the first name.
    pub name: String,
    /// One of ours: a member of the character's party in this client.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub ours: bool,
}

/// Items of one name on the floor (C-164).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HereItem {
    pub name: String,
    pub count: u32,
}

/// How many candidate rooms [`MapMarks`] lists.
pub const MARK_CANDIDATES: usize = 50;

/// UI → brain: what a room's card on the map shows (answered with `map_room`, C-163).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MapRoomRequest {
    pub session: SessionId,
    pub map: i64,
    pub room: i64,
}

/// A shop, bank or trainer on a room's card, and what it offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MapShop {
    pub name: String,
    /// `shop`, `bank` or `trainer`.
    pub kind: String,
    /// What it sells, by name, in the game's order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub items: Vec<String>,
    /// A trainer's: the levels it trains to (`2 to 10`), and the class it trains when only one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub levels: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub class: Option<String>,
}

/// A boss of a lair on a room's card, with the character's last kill of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MapBoss {
    pub name: String,
    /// Hours it takes to come back after a kill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub regen_hours: Option<u32>,
    /// When the character last killed it (RFC 3339); absent if never.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_killed: Option<String>,
    /// Minutes until it should be up; absent both when it should be up now and when its regen
    /// time is not known (`regen_hours` absent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub up_in_minutes: Option<u32>,
}

/// An exit on a room's card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MapCardExit {
    /// `n` ... `d`, or the command the walker types for a room command (`go vortex`): what
    /// `map_exit_request` asks by.
    pub dir: String,
    pub to: RoomKey,
    /// Its kind in words: `an exit`, `a locked door`, `a hidden exit`.
    pub what: String,
    /// One of the `MARK_` codes.
    pub mark: u8,
    /// This character cannot pass it: the exit card's `passes` is false, which counts the exits
    /// given up on this session ([`MapMarks::barred`] leaves those out for a plain exit).
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub barred: bool,
}

/// Brain → UIs: a room's card on the map (C-163), the answer to a `map_room_request`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MapRoomCard {
    pub session: SessionId,
    pub map: i64,
    pub room: i64,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kind: Option<RoomKind>,
    /// Its place: sheet, x, y, level; absent with a pack built before places.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub place: Option<(u32, i32, i32, i32)>,
    /// The monsters that spawn here, by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub spawns: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub shop: Option<MapShop>,
    /// A boss lair, as `walking`'s `short_of` names one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub lair: Option<BossLair>,
    /// Its bosses, with when each was last killed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<MapBoss>>", optional)]
    pub bosses: Vec<MapBoss>,
    /// Steps of the route the bot would walk there from the character's room.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub steps: Option<u32>,
    /// No way there for this character; `why` says what stops it, as `found` does.
    #[serde(default, skip_serializing_if = "is_false")]
    #[ts(as = "Option<bool>", optional)]
    pub no_route: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub why: Option<String>,
    pub exits: Vec<MapCardExit>,
}

/// UI → brain: what a marked exit's card shows (answered with `map_exit`, C-163). `dir` as in
/// [`MapCardExit`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MapExitRequest {
    pub session: SessionId,
    pub map: i64,
    pub room: i64,
    pub dir: String,
}

/// Brain → UIs: an exit's card on the map (C-163), the answer to a `map_exit_request`: what it
/// is, what it needs, whether this character has it, and what the bot does there, in the words
/// of the code that walks it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MapExitCard {
    pub session: SessionId,
    pub map: i64,
    pub room: i64,
    pub dir: String,
    pub to: RoomKey,
    /// Its kind in words: `a door`, `a locked door`, `a locked gate`, `a hidden exit`, `a
    /// phrase`, `a room command`, `a lever elsewhere`, `a toll`, `a level gate`, `a class gate`,
    /// `a race gate`, `an item gate`, `a trap`, ...
    pub kind: String,
    /// One of the `MARK_` codes.
    pub mark: u8,
    /// What it needs, by name: `the obsidian key`, `level 30`, `a toll of 50`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub needs: Option<String>,
    /// Whether this character has what it needs; absent when nothing is needed or it is not
    /// known (the level not seen yet).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub meets: Option<bool>,
    /// How it has it: `carried`, `on the key ring`, `level 32`, `a Warrior`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub has: Option<String>,
    /// The bot may go through (routes take it).
    pub passes: bool,
    /// What the bot does there, in one line: `Unlocks it with the obsidian key, then opens it`,
    /// `Says \`rise\``, `Searches north up to 300 times`, `Cannot pass: level 30 needed`.
    pub does: String,
}

/// A stop of a generated loop: a room that spawns monsters worth hunting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LoopStop {
    pub map: i64,
    pub room: i64,
    pub name: String,
    /// The huntable monsters it spawns, by name.
    pub monsters: Vec<String>,
    /// An Arena: monsters come back with no wait after a kill.
    pub arena: bool,
    pub lair: bool,
    /// Minutes nothing spawns there after a kill (arenas exempt).
    pub regen: i64,
    /// The bosses that spawn there and whether each should be up now, from the character's own
    /// kills; empty when none does. Filled when the `loops` message is built, not cached.
    #[serde(default)]
    pub bosses: Vec<BossStatus>,
}

/// A boss of a stop, and whether it should be up: the character's last kill of it plus the
/// hours it takes to come back. A guess, not a sight: other players kill it too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BossStatus {
    pub name: String,
    /// Hours it takes to come back after a kill.
    pub regen_hours: u32,
    /// Minutes until it should be up; absent when it should be up now (the character never
    /// killed it, or its time has passed).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub up_in_minutes: Option<u32>,
}

/// A loop generated from the world data: a closed circuit through an area's hunt rooms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GeneratedLoop {
    /// What `walk_loop` names it by.
    pub id: String,
    pub name: String,
    /// The stops in walking order; the loop goes back to the first after the last.
    pub stops: Vec<LoopStop>,
    /// Every room it passes, from the first stop back to it.
    pub path: Vec<RoomKey>,
    pub steps: u32,
    /// Doors on the way (each opened, or bashed when locked).
    pub doors: u32,
    /// Steps from the character to the nearest room of the loop, when asked for from a
    /// position (`loops_request`); the list is in this order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub distance: Option<u32>,
}

/// One of MegaMud's loops through the area, only ever one whose verification walk reached the
/// end and closed in its start room. `walk_loop` and `run_loop` name it by its file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields)]
pub struct MegaMudLoop {
    /// The `.mp` file.
    pub file: String,
    pub description: String,
    pub author: String,
    /// The rooms its walk passed, from its start back to it.
    pub path: Vec<RoomKey>,
    /// Steps the walk checked, and of those how many matched MegaMud's room id exactly.
    pub steps: u32,
    pub exact: u32,
    /// The hunt rooms on its path, in path order, each once: what a task stops at.
    pub stops: Vec<LoopStop>,
    /// Whether `run_loop` runs it for this character; `reason` says why not ("nothing to hunt
    /// on it", or a leg between two stops no route takes).
    pub runnable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Steps from the character to the nearest room of the loop, as for [`GeneratedLoop`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance: Option<u32>,
}

/// A character's coins.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields)]
pub struct Coins {
    /// Their total value in copper farthings (the inventory's `Wealth:` line).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copper: Option<u64>,
    /// Each kind carried, as the inventory lists it (`silver nobles`, 3).
    #[serde(default)]
    pub carried: Vec<CoinCount>,
}

/// So many coins of one kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CoinCount {
    /// As the game names it: `runic coins`, `platinum pieces`, `gold crowns`, `silver nobles`,
    /// `copper farthings`.
    pub coin: String,
    pub count: u64,
}

/// What a character carries against what it can (`Encumbrance: 520/3792 - None [13%]`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields)]
pub struct Encumbrance {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<u32>,
    /// The game's word for it: `None`, `Light`, `Medium`, `Heavy`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
}

/// A settings value on the wire: a whole number, a switch or a word.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(untagged)]
pub enum SettingValue {
    Int(i64),
    Bool(bool),
    Text(String),
}

/// What a setting holds: a whole number in a range, a switch, or one of some words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SettingKind {
    Int { min: i64, max: i64 },
    Bool,
    Choice { options: Vec<String> },
}

/// One setting in a `settings` message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields)]
pub struct SettingRow {
    /// `group.name`, as in the TOML file.
    pub key: String,
    pub label: String,
    pub help: String,
    /// The group's table name: `health`, `movement`, `bot`, `spells`, `cash`, `combat`.
    pub group: String,
    /// The settings view's section: `staying_alive`, `fighting`, `healing`, `boss_fights`,
    /// `party`, `coins` or `travel` (empty from a brain older than the sections).
    #[serde(default)]
    pub section: String,
    /// `essential`, `standard` or `advanced`.
    pub tier: String,
    pub kind: SettingKind,
    /// The unit shown beside a number (`%`, `tries`); empty for a switch or words.
    pub unit: String,
    pub default: SettingValue,
    /// The value in force.
    pub value: SettingValue,
    /// Where it comes from: `default`, `preset`, `mine`, `server` or `character`.
    pub source: String,
    /// The value the asked-for layer's own file sets, if it sets one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<SettingValue>,
    /// MegaMud's name for it, if it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub megamud: Option<String>,
}

/// One settings file in a `settings` message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SettingsFile {
    /// `mine`, `server` or `character`.
    pub layer: String,
    pub path: String,
    pub exists: bool,
}

/// One change in a `settings_save`: set `key` to `value`, or take it out of the file when
/// `value` is left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields)]
pub struct SettingChange {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<SettingValue>,
}

/// A character's six stats.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields)]
pub struct Stats {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strength: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intellect: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub willpower: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agility: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charm: Option<u32>,
}

/// How the parser is doing on a character, counted since the brain attached.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ParseCounts {
    pub lines: u64,
    /// Lines nothing recognised (`unknown` events).
    pub unclassified: u64,
}

/// The world pack a brain loaded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WorldPackInfo {
    pub path: String,
    pub hash: String,
}

/// Who may send a [`ToGateway`] message, and what the gateway does with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Hello, input, history, subscribe and session control: from any client, handled by the
    /// gateway.
    Gateway,
    /// From a UI, relayed to the brain: `resync`, `state_request`.
    Control,
    /// From the brain, relayed to the UIs: events, state and dev (`event`, `character`,
    /// `character_patch`, `brain_info`, `notice`, `warning`).
    Brain,
    /// From the brain, handled by the gateway: `ready_to_leave`, `arbitrate`.
    BrainToGateway,
}

impl Family {
    /// Whether a client of this kind may send messages of this family.
    pub fn allowed_from(self, client: ClientKind) -> bool {
        match self {
            Self::Gateway => true,
            Self::Control => client == ClientKind::Ui,
            Self::Brain | Self::BrainToGateway => client == ClientKind::Brain,
        }
    }
}

/// A spell the character lacks and where to buy it (`spell_plan`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SpellPlanItem {
    pub spell: String,
    /// The character level the spell needs.
    pub spell_level: i64,
    /// The scroll's name.
    pub scroll: String,
    pub shop: String,
    /// The shop's room nearest the character.
    pub map: i64,
    pub room: i64,
    /// What it costs the character, in copper.
    pub price: u64,
    /// Steps to the shop; absent when there is no way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub steps: Option<u32>,
    /// The character's level is high enough to read it now.
    pub usable: bool,
    /// The cash on hand covers it, cheapest first, with those before it.
    pub affordable: bool,
}

/// The monsters a gear plan measures weapons against (`gear_plan_request`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum GearMonsters {
    /// The spawn pools of a loop's stops: a MegaMud loop's file, or a generated or saved
    /// loop's id.
    Loop(String),
    /// The spawn pools of the rooms of a name, or the name and a comma (`Slum Street` takes
    /// `Slum Street, Bend`).
    Area(String),
    /// Monsters by name.
    Names(Vec<String>),
}

/// Values a gear plan uses instead of the character's own (`gear_plan_request`'s `what_if`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields)]
pub struct GearWhatIf {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub str: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub int: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wil: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agi: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hea: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cha: Option<i64>,
    /// The load, per cent of what the character can carry: the weapon is not swapped in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load_percent: Option<i64>,
}

/// Which weapons a gear plan lists.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum GearFilter {
    /// Those usable at the level.
    Now,
    /// Those only a level or an alignment holds back.
    Later,
    /// Every weapon; the never-usable ones with their reasons, not scored.
    #[default]
    All,
}

/// UI → brain: a character's gear plan (answered with a `gear_plan`). Left out: `monsters` is
/// the loop the bot runs, else the area around the believed room; `what_if` the character's
/// own values; `buffs` none; `smash` false; `filter` all.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GearPlanRequest {
    pub session: SessionId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub monsters: Option<GearMonsters>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub what_if: Option<GearWhatIf>,
    /// The `name`s of the offered buffs ticked (`buffs_offered`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub buffs: Option<Vec<String>>,
    /// Score a smash as though the character had it (only for a class that may keep it, from
    /// the level it may).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub smash: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub filter: Option<GearFilter>,
}

/// UI → brain: one weapon against each monster of the set (answered with a `gear_detail`);
/// the other fields as in a `gear_plan_request`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GearDetailRequest {
    pub session: SessionId,
    /// The weapon's item number.
    pub item: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub monsters: Option<GearMonsters>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub what_if: Option<GearWhatIf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub buffs: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub smash: Option<bool>,
}

/// The values a gear plan used: the character's own or the what-if's.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(optional_fields)]
pub struct GearInputs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub race: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub str: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub int: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wil: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agi: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hea: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cha: Option<i64>,
    /// The load, per cent, before any weapon is swapped in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load_percent: Option<i64>,
    /// The readied weapon, whose weight each row's weapon takes the place of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub readied: Option<String>,
    /// The values that came from the what-if (`level`, `str`, ..., `load_percent`).
    #[serde(default)]
    pub what_if: Vec<String>,
    /// The buffs counted.
    #[serde(default)]
    pub buffs: Vec<String>,
    /// Smash is scored.
    #[serde(default)]
    pub smash: bool,
}

/// A monster of a gear plan's set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GearMonster {
    pub number: i64,
    pub name: String,
    pub hp: i64,
    /// AC with what its abilities, weapon and worn item add (its DV).
    pub ac: i64,
    /// DR likewise, in tenths (`dr` 5 is 50): a tenth of it comes off every blow.
    pub dr: i64,
    pub dodge: i64,
    /// How many of the set's rooms spawn it (0 for a set of names): its weight in the averages.
    pub rooms: u32,
    #[serde(default, skip_serializing_if = "is_false")]
    pub boss: bool,
}

/// A lasting spell a gear plan can count as cast on the character.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GearBuff {
    /// What a `gear_plan_request` names it by, unique in the plan: the spell's name, with the
    /// classes when two spells of that name do different things, and what it does as well when
    /// the same classes cast both.
    pub name: String,
    /// The classes that cast it.
    pub classes: Vec<String>,
    /// What it does: `song of valour: +5 AV`.
    pub effect: String,
}

/// Whether a character may use an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum GearStatus {
    Now,
    Later,
    Never,
}

/// One way to come by an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum GearSourceKind {
    /// A shop sells it.
    Shop,
    /// A monster carries it.
    Drop,
    /// A quest gives it.
    Quest,
    /// It is placed in a room.
    Placed,
}

/// Where a weapon comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GearSource {
    pub kind: GearSourceKind,
    /// The shop, the monster, or who or where gives the quest; empty for a placed item.
    pub name: String,
    /// A shop's price for the character's Charm, in copper.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub price: Option<u64>,
    /// The chance a monster drops it, per cent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub percent: Option<i64>,
    /// The shop's room nearest the character, the room it is placed in, or the quest's room.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub room: Option<RoomKey>,
    /// Steps to a shop; absent when there is no way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub steps: Option<u32>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub boss: bool,
    /// A limited monster that has never died: the first kill drops it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub first_kill: bool,
}

/// An attack move a gear plan scores.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum GearMove {
    Attack,
    Bash,
    Smash,
}

/// One move of one weapon against a gear plan's set: rates in thousandths (`714` is 71.4%),
/// damage in tenths, rounds in hundredths, each averaged over the set's monsters weighted by
/// their rooms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GearMoveScore {
    #[serde(rename = "move")]
    pub mv: GearMove,
    /// The energy one blow costs.
    pub energy: i64,
    /// The blows struck in rounds 1, 2 and 3.
    pub blows: Vec<u32>,
    /// The chance a blow lands, and that it crits.
    pub hit: u32,
    pub crit: u32,
    /// The damage expected in round 1.
    pub damage_round1: u32,
    /// The chance the monster is dead after round 1, and after round 2.
    pub kill_round1: u32,
    pub kill_round2: u32,
    /// The rounds expected to the kill, counting at most 20.
    pub rounds: u32,
    /// A fight against some monster of the set may well last past 20 rounds.
    #[serde(default, skip_serializing_if = "is_false")]
    pub rounds_capped: bool,
}

/// One weapon of a gear plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GearRow {
    pub item: i64,
    pub name: String,
    pub min_damage: i64,
    pub max_damage: i64,
    pub speed: i64,
    pub str_req: i64,
    /// How far the Str falls short of `str_req`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub str_short: Option<i64>,
    /// The level the weapon may be used from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub min_level: Option<i64>,
    pub two_handed: bool,
    pub status: GearStatus,
    /// Why it is not usable now: `class`, `race`, `weapon type`, `magical`, `level 15`,
    /// `max level 12`, `alignment good`, ...
    #[serde(default)]
    pub reasons: Vec<String>,
    #[serde(default)]
    pub sources: Vec<GearSource>,
    /// At most this many copies in play.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub limited: Option<i64>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub deleted_at_cleanup: bool,
    /// The load the row was scored at (the readied weapon's weight swapped for this one's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub load_percent: Option<i64>,
    /// The moves scored; none for a never-usable weapon.
    #[serde(default)]
    pub moves: Vec<GearMoveScore>,
    /// The move with the fewest expected rounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub best_move: Option<GearMove>,
    /// The best row of the plan.
    #[serde(default, skip_serializing_if = "is_false")]
    pub best: bool,
    /// A caveat on the scores (the Anti-Magic character resists the buffs some of the time).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub note: Option<String>,
}

/// Brain → UIs: the answer to a `gear_plan_request`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GearPlan {
    pub session: SessionId,
    pub inputs: GearInputs,
    pub monsters: Vec<GearMonster>,
    pub buffs_offered: Vec<GearBuff>,
    /// Usable now first, then later, then never; by name within each.
    pub rows: Vec<GearRow>,
    /// What the plan lacks to score anything: `class`, `race`, `level`, `stats`, `load`,
    /// `monsters`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub missing: Option<Vec<String>>,
    /// What else the player should know (names that match no monster, ...).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// The names a `{area}` set may give, for the planner's suggestions: the names, up to a
    /// comma, of the rooms that spawn monsters, sorted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub areas: Vec<String>,
}

/// One monster's numbers for a move in a `gear_detail`: rates in thousandths, damage in tenths,
/// rounds in hundredths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GearMonsterScore {
    pub monster: i64,
    pub hit: u32,
    pub crit: u32,
    pub dodge: u32,
    /// The damage a normal landed blow does, and a crit (absent when it cannot crit).
    pub damage: Vec<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub crit_damage: Option<Vec<i64>>,
    pub damage_per_blow: u32,
    pub damage_round1: u32,
    pub damage_round2: u32,
    /// The chance it is dead after each of rounds 1 to 8.
    pub kill_by_round: Vec<u32>,
    pub rounds: u32,
    #[serde(default, skip_serializing_if = "is_false")]
    pub rounds_capped: bool,
    /// A smash knocks it down.
    #[serde(default, skip_serializing_if = "is_false")]
    pub knocks_down: bool,
}

/// One move of a `gear_detail`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GearDetailMove {
    #[serde(rename = "move")]
    pub mv: GearMove,
    pub energy: i64,
    /// The blows struck in rounds 1 to 8.
    pub blows_per_round: Vec<u32>,
    pub monsters: Vec<GearMonsterScore>,
}

/// Brain → UIs: the answer to a `gear_detail_request`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GearDetail {
    pub session: SessionId,
    pub item: i64,
    pub name: String,
    pub inputs: GearInputs,
    pub monsters: Vec<GearMonster>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub load_percent: Option<i64>,
    pub moves: Vec<GearDetailMove>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub missing: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

/// What a `session_control` asks of a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum SessionAction {
    /// Open the connection and log on (nothing if it is open).
    Connect,
    /// Leave the realm and disconnect: never reconnected. The brain is asked to get ready
    /// first, and its `bot.log_off` says whether the gateway exits cleanly or hangs up.
    LogOff,
    /// Drop the connection at once, in the realm or not: the game may punish it.
    HangUp,
}

/// Gateway → client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToClient {
    /// The handshake succeeded.
    Welcome {
        protocol: u32,
        server_build: String,
        sessions: Vec<SessionInfo>,
    },
    /// The handshake failed; the gateway closes the connection after sending it.
    Refused {
        reason: String,
    },
    /// The full list of sessions, sent when it changes.
    SessionList {
        sessions: Vec<SessionInfo>,
    },
    /// A session's connection state changed.
    SessionState {
        session: SessionId,
        state: SessionState,
    },
    /// Live terminal output.
    Output {
        session: SessionId,
        seq: u64,
        text: String,
    },
    /// The answer to a `history_request`: contiguous chunks in ascending `seq`, at most
    /// `max_chunks`. `from_seq` is the `seq` of the first chunk; when `chunks` is empty it is
    /// where the range would have started. The gateway answers from today's log and the day
    /// before's (C-152): a first chunk past `after_seq + 1` means the chunks between are gone
    /// from there, and the asker carries on from it.
    History {
        session: SessionId,
        from_seq: u64,
        chunks: Vec<Chunk>,
    },
    /// This connection fell behind and `missed` chunks of the session's live output were not
    /// sent to it. Live output carries on after the gap; fetch the gap with a
    /// `history_request` `after_seq` the last `seq` seen.
    Lagged {
        session: SessionId,
        missed: u64,
    },
    /// Something the client sent could not be handled; the connection stays up.
    Error {
        message: String,
    },

    // From the brain, relayed to the UIs subscribed to `session` (to every UI when there is
    // none). `ToGateway` says what each one means.
    Event {
        session: SessionId,
        seq: u64,
        line_no: u64,
        name: String,
        cat: String,
        #[ts(type = "Record<string, unknown>")]
        fields: serde_json::Map<String, serde_json::Value>,
        line: String,
        /// The line's colours: `[offset, SGR parameters]`, the offset in UTF-16 code units of
        /// `line` (as JavaScript counts), the colour in force at its start first; left out
        /// when it has none (a prompt, an echo, a line sent uncoloured).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<(u32, String)>>", optional)]
        colours: Vec<(u32, String)>,
    },
    Character {
        session: SessionId,
        state: Box<CharacterState>,
    },
    CharacterPatch {
        session: SessionId,
        #[ts(type = "unknown")]
        patch: serde_json::Value,
    },
    BrainInfo {
        build: String,
        started_at: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        world_pack: Option<WorldPackInfo>,
    },
    Notice {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        session: Option<SessionId>,
        text: String,
    },
    Warning {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        session: Option<SessionId>,
        text: String,
    },
    MapView {
        session: SessionId,
        center: RoomKey,
        level: i32,
        rooms: Vec<MapRoom>,
        exits: Vec<MapExit>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        route: Option<Vec<RoomKey>>,
    },
    Loops {
        session: SessionId,
        anchor: RoomKey,
        radius: u32,
        doors: bool,
        generated: Vec<GeneratedLoop>,
        megamud: Vec<MegaMudLoop>,
        /// The loops the player made (`save_loop`), by name.
        #[serde(default)]
        custom: Vec<GeneratedLoop>,
        /// How many loops matched the request before it was cut to its `limit`.
        #[serde(default)]
        matches: u32,
    },
    Stats {
        session: SessionId,
        runs: Vec<RunSummary>,
        samples: Vec<ExpSample>,
        /// The combat numbers since the last reset; absent when nothing has been counted.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        combat: Option<CombatStats>,
        /// Where the current run's time went; absent with no run.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        time: Option<Box<TimeSpent>>,
        /// The coins the current run's stashes hid, by room (C-097); empty with none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<Stashed>>", optional)]
        stashed: Vec<Stashed>,
    },
    /// Brain → UIs: the answer to a `spell_plan_request`: the spells the character's class could
    /// learn that it does not know, each at its best shop: those it can read now first (the
    /// cheapest first), then those for a higher level. `cash` is the copper on hand.
    SpellPlan {
        session: SessionId,
        cash: u64,
        items: Vec<SpellPlanItem>,
    },
    /// Brain → UIs: the answer to a `gear_plan_request`: every weapon, those the character may
    /// use scored for an attack, a bash and a smash against a monster set (docs/brain.md "Gear
    /// plan").
    GearPlan(GearPlan),
    /// Brain → UIs: the answer to a `gear_detail_request`: one weapon against each monster.
    GearDetail(GearDetail),
    /// Brain → UIs: the answer to a `combat_detail_request`: the combat numbers over a window,
    /// with their histograms (C-125).
    CombatDetail(CombatDetail),
    /// Brain → UIs: the answer to a `fights_request`: a character's or its party's fights over
    /// a window (C-160).
    Fights(FightStats),
    /// Brain → UIs: the answer to a `map_sheet_request`: one sheet of the map whole (C-163).
    MapSheet(MapSheet),
    /// Brain → UIs: the answer to a `map_room_request`: a room's card (C-163).
    MapRoom(MapRoomCard),
    /// Brain → UIs: the answer to a `map_exit_request`: an exit's card (C-163).
    MapExit(MapExitCard),
    /// Brain → UIs: the character's settings, answering `settings_request` and `settings_save`
    /// (and sent again when the files change): every setting with its effective value, where
    /// the value comes from, and the value the `layer` file itself holds.
    Settings {
        session: SessionId,
        /// The layer whose own values `own` shows.
        layer: String,
        files: Vec<SettingsFile>,
        rows: Vec<SettingRow>,
    },
    Found {
        session: SessionId,
        query: String,
        results: Vec<Found>,
    },
    Parties {
        parties: Vec<PartyStatus>,
    },
    Blessings {
        characters: Vec<Blessings>,
    },

    // From a UI, relayed to the brain.
    Resync {
        session: SessionId,
    },
    StateRequest {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        session: Option<SessionId>,
    },
    WalkTo {
        session: SessionId,
        map: i64,
        room: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        stop_short: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        fight: Option<bool>,
    },
    WalkStop {
        session: SessionId,
    },
    SysGoto {
        session: SessionId,
        town: String,
    },
    RecoverTo {
        session: SessionId,
        town: String,
    },
    JourneyFight {
        session: SessionId,
        fight: bool,
    },
    MapRequest {
        session: SessionId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        radius: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        center: Option<RoomKey>,
    },
    BotControl {
        session: SessionId,
        action: BotAction,
    },
    LoopsRequest {
        session: SessionId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        anchor: Option<RoomKey>,
        radius: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        doors: Option<bool>,
        /// Only the loops whose name, file, description, author or a stop's room name holds
        /// every word of this (any case), from anywhere in the world.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        query: Option<String>,
        /// The most loops to send, the nearest first (12 if left out, 50 at most).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        limit: Option<u32>,
    },
    WalkLoop {
        session: SessionId,
        id: String,
    },
    RunLoop {
        session: SessionId,
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        skip: Option<Vec<RoomKey>>,
    },
    StatsRequest {
        session: SessionId,
    },
    /// UI → brain: the spells the character lacks and where to buy them (a `spell_plan`).
    SpellPlanRequest {
        session: SessionId,
    },
    /// UI → brain: a character's gear plan (a `gear_plan`).
    GearPlanRequest(GearPlanRequest),
    /// UI → brain: one weapon against each monster of the set (a `gear_detail`).
    GearDetailRequest(GearDetailRequest),
    /// UI → brain: the combat numbers over a window, with their histograms (a `combat_detail`,
    /// C-125).
    CombatDetailRequest(CombatDetailRequest),
    /// UI → brain: the fights of a character or its party from a time on (a `fights`, C-160).
    FightsRequest(FightsRequest),
    /// UI → brain: one sheet of the map whole (a `map_sheet`, C-163).
    MapSheetRequest(MapSheetRequest),
    /// UI → brain: a room's card (a `map_room`, C-163).
    MapRoomRequest(MapRoomRequest),
    /// UI → brain: an exit's card (a `map_exit`, C-163).
    MapExitRequest(MapExitRequest),
    StatsReset {
        session: SessionId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        only: Option<StatsPart>,
    },
    SettingsRequest {
        session: SessionId,
        /// The layer to show the player's own values of: `mine`, `server` or `character`
        /// (left out: `character`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        layer: Option<String>,
    },
    SettingsSave {
        session: SessionId,
        /// The layer to write: `mine`, `server` or `character`.
        layer: String,
        changes: Vec<SettingChange>,
    },
    SaveLoop {
        session: SessionId,
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        base: Option<String>,
        stops: Vec<RoomKey>,
    },
    DeleteLoop {
        session: SessionId,
        id: String,
    },
    Find {
        session: SessionId,
        query: String,
    },
    SetMonsterRule {
        session: SessionId,
        pattern: String,
        rule: Option<MonsterRuleKind>,
    },
    SetAttackSpell {
        session: SessionId,
        spell: Option<String>,
    },
    SetAreaSpell {
        session: SessionId,
        spell: Option<String>,
    },
    SetBossMode {
        session: SessionId,
        on: bool,
    },
    SetFlee {
        session: SessionId,
        on: bool,
    },
    SetCombat {
        session: SessionId,
        on: bool,
    },
    SetCollectItems {
        session: SessionId,
        items: Vec<CollectItem>,
    },
    PartiesRequest,
    PartySave {
        party: PartyDef,
    },
    PartyDelete {
        id: String,
    },
    PartyLeave {
        session: SessionId,
    },
    PartyJoin {
        session: SessionId,
        party: String,
    },
    PartyResync {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        party: Option<String>,
    },
    BlessingsRequest,
    BlessingsSave {
        session: SessionId,
        spells: Vec<String>,
        #[serde(default)]
        on_others: BTreeMap<String, Vec<String>>,
    },

    /// To the brain only: a line went to the game, typed by a client or sent by a logon or
    /// log-off step; `seq` is the session's latest output `seq` at that moment. A password is
    /// `********`.
    Sent {
        session: SessionId,
        seq: u64,
        text: String,
    },
    /// To UIs only: whether a brain is attached. Sent right after `welcome` and whenever it
    /// changes.
    BrainState {
        attached: bool,
    },
    /// To a UI only: it fell behind and `missed` relayed brain messages were dropped. Recover
    /// with a `state_request`.
    BrainLagged {
        missed: u64,
    },
    /// To the brain only: the gateway is about to log the session off (it is stopping). The
    /// brain stops playing the character and answers `ready_to_leave`; the gateway waits for
    /// that (30 s at most, or until the brain goes) before it sends the first log-off step.
    LoggingOff {
        session: SessionId,
    },
    /// To the brain only: a line a UI typed for a session the brain arbitrates (`arbitrate`),
    /// which the gateway did not send to the game. The brain decides when it goes, and what
    /// the bot does meanwhile. `from` names the UI connection (`ui-3`).
    UserInput {
        session: SessionId,
        text: String,
        from: String,
    },
    /// To the brain only: a UI's raw keys went to the game for a session the brain arbitrates
    /// (they always go straight through): the bot pauses.
    KeysSent {
        session: SessionId,
    },
    /// To a UI only: the servers, characters and logins (`accounts_request`, and after a save),
    /// passwords included.
    Accounts {
        accounts: Accounts,
    },
    /// To a UI only: how an `accounts_save` went. Without `error` the files are written and the
    /// sessions changed; a `session_list` follows.
    AccountsSaved {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        error: Option<String>,
    },
}

/// Client → gateway.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToGateway {
    /// The first message on a connection. `token` may be left out where the gateway does not
    /// check it (a loopback bind).
    Hello {
        protocol: u32,
        client: ClientKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        token: Option<String>,
    },
    /// A line of input; the gateway adds the line ending.
    InputLine {
        session: SessionId,
        text: String,
    },
    /// Raw key bytes, sent straight through and never line-buffered (the character editor,
    /// `Hit any key`).
    InputKeys {
        session: SessionId,
        bytes: Vec<u8>,
    },
    /// Ask for stored output. `after_seq`: the chunks after it (after a reconnect, the last
    /// `seq` seen). `before_seq`: the chunks just before it (scrolling back). Neither: the
    /// latest chunks.
    HistoryRequest {
        session: SessionId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        after_seq: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        before_seq: Option<u64>,
        max_chunks: u32,
    },
    /// Choose which sessions' output and state this connection receives, replacing the
    /// previous choice. Left out, or before any `subscribe`: all sessions.
    Subscribe {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        sessions: Option<Vec<SessionId>>,
    },
    /// Connect, log off or hang up one session: from a UI (the tile's button) or from the brain
    /// (`hang_up` at the player's HP line).
    SessionControl {
        session: SessionId,
        action: SessionAction,
    },
    /// UI only: ask for the servers, characters and logins (`accounts`).
    AccountsRequest,
    /// UI only: write `wayfarer.toml` and `credentials.toml` from `accounts` and apply them:
    /// new characters connect (making their BBS account if the BBS doesn't know the user),
    /// changed ones hang up and log on again, removed ones hang up and go, the rest are left
    /// alone. Answered with `accounts_saved`.
    AccountsSave {
        accounts: Accounts,
    },

    /// UI → brain: re-sync the character (`st`, `exp`, `i`, look).
    Resync {
        session: SessionId,
    },
    /// UI → brain: send a fresh `character` snapshot (of one session, or of all) and a
    /// `brain_info`.
    StateRequest {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        session: Option<SessionId>,
    },
    /// UI → brain: walk the character to this room, confirming each step; replaces a walk in
    /// progress. `stop_short`: stop in the room before it when it is a boss lair; left out,
    /// on for a boss lair (it changes nothing for another room). `fight`: fight on the way;
    /// off, the bot fights nothing until it arrives, not even what attacks it (left out: on).
    WalkTo {
        session: SessionId,
        map: i64,
        room: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        stop_short: Option<bool>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        fight: Option<bool>,
    },
    /// UI → brain: stop walking after the move in flight.
    WalkStop {
        session: SessionId,
    },
    /// UI → brain: teleport the character's party (or the character alone) to a town with
    /// `sysop goto` (C-080): `newhaven`, `silvermere`, `rhudaur`, `khazarad` or `lostcity`.
    SysGoto {
        session: SessionId,
        town: String,
    },
    /// UI → brain: get a character nearly killed out of danger (C-093): connect it if it is
    /// not, leave its bot stopped (so no hang-up at low HP), and `sysop goto` the town at the
    /// first prompt in the realm, before anything attacks it. This character alone.
    RecoverTo {
        session: SessionId,
        town: String,
    },
    /// UI → brain: whether the Go to under way fights on the way, from now (`walk_to`'s
    /// `fight`, changed on the way). Nothing happens without a Go to.
    JourneyFight {
        session: SessionId,
        fight: bool,
    },
    /// UI → brain: send a `map_view` now, of the rooms within `radius` steps (15 when left
    /// out; later automatic views use the same radius). With a `center`, the view is laid out
    /// around that room instead of the believed one, to look at a place far away: the
    /// automatic views go on following the character.
    MapRequest {
        session: SessionId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        radius: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        center: Option<RoomKey>,
    },
    /// UI → brain: start, stop, pause or resume the bot for the character.
    BotControl {
        session: SessionId,
        action: BotAction,
    },
    /// UI → brain: send the `loops` of the area within `radius` steps of `anchor` (the believed
    /// room when left out), through doors unless `doors` is false.
    LoopsRequest {
        session: SessionId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        anchor: Option<RoomKey>,
        radius: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        doors: Option<bool>,
        /// Only the loops whose name, file, description, author or a stop's room name holds
        /// every word of this (any case), from anywhere in the world.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        query: Option<String>,
        /// The most loops to send, the nearest first (12 if left out, 50 at most).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        limit: Option<u32>,
    },
    /// UI → brain: walk a loop once (a generated loop's id, or a MegaMud loop's file), from its stop nearest the character round to
    /// that stop again; `walk_stop` stops it, and `walk_to` replaces it.
    WalkLoop {
        session: SessionId,
        id: String,
    },
    /// UI → brain: run a loop (Task mode; `id` is a generated loop's id or a MegaMud loop's
    /// file, `Mwodloop.mp`): walk to its nearest stop, then round its
    /// stops in order, fighting at each, passing by those in `skip` and those whose respawn
    /// delay has not passed; it replaces a running "fight here". Sent again for the loop
    /// already running, it only changes `skip` (left out: none). `bot_control` stops, pauses
    /// and resumes it.
    RunLoop {
        session: SessionId,
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        skip: Option<Vec<RoomKey>>,
    },
    /// UI → brain: send a `stats` message with the character's last runs.
    StatsRequest {
        session: SessionId,
    },
    SpellPlanRequest {
        session: SessionId,
    },
    /// UI → brain: a character's gear plan (a `gear_plan`).
    GearPlanRequest(GearPlanRequest),
    /// UI → brain: one weapon against each monster of the set (a `gear_detail`).
    GearDetailRequest(GearDetailRequest),
    /// UI → brain: the combat numbers over a window, with their histograms (a `combat_detail`,
    /// C-125).
    CombatDetailRequest(CombatDetailRequest),
    /// UI → brain: the fights of a character or its party from a time on (a `fights`, C-160).
    FightsRequest(FightsRequest),
    /// UI → brain: one sheet of the map whole (a `map_sheet`, C-163).
    MapSheetRequest(MapSheetRequest),
    /// UI → brain: a room's card (a `map_room`, C-163).
    MapRoomRequest(MapRoomRequest),
    /// UI → brain: an exit's card (a `map_exit`, C-163).
    MapExitRequest(MapExitRequest),
    /// UI → brain: zero the character's numbers. `only: "run"` ends the current run and starts
    /// a new one now, with its numbers at zero (exp/hr, kills, deaths, flees, rests); the ended
    /// run stays in the history. `only: "combat"` zeroes the combat numbers. Left out, both. A
    /// notice says what was reset (with no run, that there was none), and a `stats` message
    /// follows.
    StatsReset {
        session: SessionId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        only: Option<StatsPart>,
    },
    /// UI → brain: send a `settings` message for the character, with the values of `layer`
    /// (`mine`, `server` or `character`; left out: `character`) as that layer's file holds them.
    SettingsRequest {
        session: SessionId,
        /// The layer to show the player's own values of: `mine`, `server` or `character`
        /// (left out: `character`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        layer: Option<String>,
    },
    /// UI → brain: change settings in the `layer` file: each change sets a value, or removes it
    /// (`value` left out) so the layer below shows through again. A value the settings refuse
    /// (out of range, not one of the words) changes nothing and a warning says why; otherwise the
    /// file is written, put in force at once, narrated, and a `settings` message follows.
    SettingsSave {
        session: SessionId,
        /// The layer to write: `mine`, `server` or `character`.
        layer: String,
        changes: Vec<SettingChange>,
    },
    /// UI → brain: make or change a custom loop: `name` and the `stops` in order (the loop it
    /// was made from, `base`, is kept for reference). The id is `custom:` and a slug of the name,
    /// so saving the same name again replaces the loop. The brain answers with a notice, and the
    /// loop is in the next `loops` message's `custom`. `run_loop` and `walk_loop` take its id.
    SaveLoop {
        session: SessionId,
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        base: Option<String>,
        stops: Vec<RoomKey>,
    },
    /// UI → brain: delete a custom loop (`custom:...`).
    DeleteLoop {
        session: SessionId,
        id: String,
    },
    /// UI → brain: find rooms, well-known places and monsters whose name holds `query` (two
    /// characters or more, any case); the brain answers with `found`.
    Find {
        session: SessionId,
        query: String,
    },
    /// UI → brain: set the player's rule for monsters whose name holds `pattern` (any case),
    /// or remove it (`rule` null). Stored with the bot's record; the bot's `monster_rules`
    /// shows the result.
    SetMonsterRule {
        session: SessionId,
        pattern: String,
        rule: Option<MonsterRuleKind>,
    },
    /// UI → brain: fight with this attack spell (a short name from the bot's
    /// `attack_spells`), or the strongest it can pay for (`spell` null), C-099. Stored with
    /// the bot's record; the bot's `attack_spell` shows the result.
    SetAttackSpell {
        session: SessionId,
        spell: Option<String>,
    },
    /// UI → brain: open on a room with this area spell (a short name from the bot's
    /// `area_spells`), or the strongest it can pay for (`spell` null), C-105. Stored with the
    /// bot's record; the bot's `area_spell` shows the result.
    SetAreaSpell {
        session: SessionId,
        spell: Option<String>,
    },
    /// UI → brain: boss fight mode on or off (C-100). On ends a loop or walk under way and
    /// starts a stopped bot where it stands; off plays on there. Stored with the bot's record;
    /// the bot's `boss_mode` shows it.
    SetBossMode {
        session: SessionId,
        on: bool,
    },
    /// UI → brain: whether the bot may flee (C-143). Start, a loop and a Go to turn it on,
    /// entering the realm turns it off; in boss fight mode it never flees. The bot's `flee_on`
    /// shows it.
    SetFlee {
        session: SessionId,
        on: bool,
    },
    /// UI → brain: the Combat switch (C-161). Off, the bot attacks nothing, opens no fight and
    /// does not fight back, in every state; a fight under way is broken off. Start, a loop and
    /// a Go to leave it as it is. Stored with the bot's record; the bot's `combat_off` shows it.
    SetCombat {
        session: SessionId,
        on: bool,
    },
    /// UI → brain: the items the bot picks up off the floor and how many of each it keeps
    /// carried, the whole list (empty: none) (C-102). A name that is no item a character can
    /// pick up is refused with a warning; the rest are kept. Stored with the bot's record; the
    /// bot's `collect_items` shows it.
    SetCollectItems {
        session: SessionId,
        items: Vec<CollectItem>,
    },
    /// UI → brain: ask for the parties; the brain answers with `parties`.
    PartiesRequest,
    /// UI → brain: make a party (`id` empty) or replace one. A member in another party is
    /// moved out of it. Refused with a warning when the leader is a follower, there are no
    /// followers or more than five, or a session is unknown.
    PartySave {
        party: PartyDef,
    },
    /// UI → brain: delete a party; its members play on their own.
    PartyDelete {
        id: String,
    },
    /// UI → brain: take `session` out of its party: it sends `leave` and plays on its own.
    PartyLeave {
        session: SessionId,
    },
    /// UI → brain: add `session` to the party `party` as a follower; it joins when it is in
    /// the leader's room.
    PartyJoin {
        session: SessionId,
        party: String,
    },
    /// UI → brain: form the party `party` (left out: every party) up again now, for one that
    /// is stuck: every member checks its party with `par` at once, and the invites and follows
    /// the screens call for go without their usual wait; a walk back that found no way is
    /// tried again and a leader's give-up timers start afresh.
    PartyResync {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        party: Option<String>,
    },
    /// UI → brain: ask for every character's blessings; the brain answers with `blessings`.
    BlessingsRequest,
    /// UI → brain: the lasting spells (by short name) `session` keeps on itself (C-047),
    /// replacing the ones it kept, and `on_others` the ones it keeps on other characters of the
    /// gateway (C-131): short name → their first names (`{"sped": ["Riley"]}`). Stored by the
    /// brain.
    BlessingsSave {
        session: SessionId,
        spells: Vec<String>,
        #[serde(default)]
        on_others: BTreeMap<String, Vec<String>>,
    },

    /// Brain → UIs: one parsed event, as `wayfarer-parse` produced it, with the output `seq`
    /// its line came from. The gateway never reads `fields`.
    Event {
        session: SessionId,
        seq: u64,
        line_no: u64,
        name: String,
        cat: String,
        #[ts(type = "Record<string, unknown>")]
        fields: serde_json::Map<String, serde_json::Value>,
        line: String,
        /// The line's colours: `[offset, SGR parameters]`, the offset in UTF-16 code units of
        /// `line` (as JavaScript counts), the colour in force at its start first; left out
        /// when it has none (a prompt, an echo, a line sent uncoloured).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<(u32, String)>>", optional)]
        colours: Vec<(u32, String)>,
    },
    /// Brain → UIs: the whole character snapshot.
    Character {
        session: SessionId,
        state: Box<CharacterState>,
    },
    /// Brain → UIs: a JSON merge patch (RFC 7386) to apply to the last snapshot. The gateway
    /// never reads it.
    CharacterPatch {
        session: SessionId,
        #[ts(type = "unknown")]
        patch: serde_json::Value,
    },
    /// Brain → UIs: who the brain is. `started_at` is RFC 3339.
    BrainInfo {
        build: String,
        started_at: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        world_pack: Option<WorldPackInfo>,
    },
    /// Brain → UIs: something the brain did or saw, worth a line in the dev panel.
    Notice {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        session: Option<SessionId>,
        text: String,
    },
    /// Brain → UIs: something wrong but not fatal.
    Warning {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        session: Option<SessionId>,
        text: String,
    },
    /// Brain → UIs: the rooms around the believed position, laid out on a grid with `center`
    /// at (0, 0) on `level` 0, and the walk's route (the rooms still to pass, from the one the
    /// character is in) while walking. Sent when the believed room changes, when a route
    /// starts, changes or ends, and on `map_request`.
    MapView {
        session: SessionId,
        center: RoomKey,
        /// The center's level: the floor the panel shows first.
        level: i32,
        rooms: Vec<MapRoom>,
        exits: Vec<MapExit>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        route: Option<Vec<RoomKey>>,
    },
    /// Brain → UIs: the answer to a `loops_request`: the loops generated over the area's hunt
    /// rooms, and MegaMud's verified loops through it.
    Loops {
        session: SessionId,
        anchor: RoomKey,
        radius: u32,
        doors: bool,
        generated: Vec<GeneratedLoop>,
        megamud: Vec<MegaMudLoop>,
        /// The loops the player made (`save_loop`), by name.
        #[serde(default)]
        custom: Vec<GeneratedLoop>,
        /// How many loops matched the request before it was cut to its `limit`.
        #[serde(default)]
        matches: u32,
    },
    /// Brain → UIs: the answer to a `stats_request`: the last ten runs, newest first, and the
    /// newest run's samples.
    Stats {
        session: SessionId,
        runs: Vec<RunSummary>,
        samples: Vec<ExpSample>,
        /// The combat numbers since the last reset; absent when nothing has been counted.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        combat: Option<CombatStats>,
        /// Where the current run's time went; absent with no run.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        time: Option<Box<TimeSpent>>,
        /// The coins the current run's stashes hid, by room (C-097); empty with none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(as = "Option<Vec<Stashed>>", optional)]
        stashed: Vec<Stashed>,
    },
    /// Brain → UIs: the answer to a `spell_plan_request`: the spells the character's class could
    /// learn that it does not know, each at its best shop: those it can read now first (the
    /// cheapest first), then those for a higher level. `cash` is the copper on hand.
    SpellPlan {
        session: SessionId,
        cash: u64,
        items: Vec<SpellPlanItem>,
    },
    /// Brain → UIs: the answer to a `gear_plan_request`: every weapon, those the character may
    /// use scored for an attack, a bash and a smash against a monster set (docs/brain.md "Gear
    /// plan").
    GearPlan(GearPlan),
    /// Brain → UIs: the answer to a `gear_detail_request`: one weapon against each monster.
    GearDetail(GearDetail),
    /// Brain → UIs: the answer to a `combat_detail_request`: the combat numbers over a window,
    /// with their histograms (C-125).
    CombatDetail(CombatDetail),
    /// Brain → UIs: the answer to a `fights_request`: a character's or its party's fights over
    /// a window (C-160).
    Fights(FightStats),
    /// Brain → UIs: the answer to a `map_sheet_request`: one sheet of the map whole (C-163).
    MapSheet(MapSheet),
    /// Brain → UIs: the answer to a `map_room_request`: a room's card (C-163).
    MapRoom(MapRoomCard),
    /// Brain → UIs: the answer to a `map_exit_request`: an exit's card (C-163).
    MapExit(MapExitCard),
    /// Brain → UIs: the character's settings, answering `settings_request` and `settings_save`
    /// (and sent again when the files change): every setting with its effective value, where
    /// the value comes from, and the value the `layer` file itself holds.
    Settings {
        session: SessionId,
        /// The layer whose own values `own` shows.
        layer: String,
        files: Vec<SettingsFile>,
        rows: Vec<SettingRow>,
    },
    /// Brain → UIs: the answer to a `find`, best first: those with no way there last, then the
    /// better match of the name, then the nearer; at most 30.
    Found {
        session: SessionId,
        query: String,
        results: Vec<Found>,
    },
    /// Brain → UIs: every party and how its members stand; sent when a UI asks, when a party
    /// changes and when a member's state does.
    Parties {
        parties: Vec<PartyStatus>,
    },
    /// Brain → UIs: each character's lasting spells, which are ticked and which are on; sent
    /// when a UI asks and when one changes.
    Blessings {
        characters: Vec<Blessings>,
    },

    /// Brain → gateway: the answer to `logging_off`: the brain sends the session nothing more,
    /// and the log-off may start. `clean`: exit with the logoff script (`bot.log_off` is
    /// `clean`); left out, the gateway hangs up.
    ReadyToLeave {
        session: SessionId,
        #[serde(default, skip_serializing_if = "is_false")]
        #[ts(as = "Option<bool>", optional)]
        clean: bool,
    },
    /// Brain → gateway: whether the brain arbitrates the session's input (its bot is running
    /// or paused): while it does, a UI's lines go to the brain as `user_input` and its keys are
    /// reported with `keys_sent`. Off for every session when a brain attaches, and again when
    /// it goes.
    Arbitrate {
        session: SessionId,
        on: bool,
    },
    /// Brain → gateway: one entry of the session's `position.log` (C-085): a room seen and how
    /// the position belief moved, a walk's plan, a surprise. The gateway adds `seq` and `ts`.
    /// Never relayed.
    PositionTrace {
        session: SessionId,
        #[ts(type = "unknown")]
        entry: serde_json::Value,
    },
}

/// Why a received message could not be decoded. The receiver reports it (an `error` reply)
/// and carries on.
#[derive(Debug, thiserror::Error)]
pub enum DecodeError {
    #[error("not a JSON message: {0}")]
    NotJson(serde_json::Error),
    #[error("message has no \"type\" field")]
    MissingType,
    #[error("unknown message type {0:?}")]
    UnknownType(String),
    #[error("bad {kind:?} message: {source}")]
    Invalid {
        kind: String,
        source: serde_json::Error,
    },
}

impl ToClient {
    /// Every `type` this enum knows, in declaration order.
    pub const TYPES: &[&str] = &[
        "welcome",
        "refused",
        "session_list",
        "session_state",
        "output",
        "history",
        "lagged",
        "error",
        "event",
        "character",
        "character_patch",
        "brain_info",
        "notice",
        "warning",
        "map_view",
        "loops",
        "stats",
        "spell_plan",
        "gear_plan",
        "gear_detail",
        "combat_detail",
        "fights",
        "map_sheet",
        "map_room",
        "map_exit",
        "settings",
        "found",
        "parties",
        "blessings",
        "resync",
        "state_request",
        "walk_to",
        "walk_stop",
        "sys_goto",
        "recover_to",
        "journey_fight",
        "map_request",
        "bot_control",
        "loops_request",
        "walk_loop",
        "run_loop",
        "stats_request",
        "spell_plan_request",
        "gear_plan_request",
        "gear_detail_request",
        "combat_detail_request",
        "fights_request",
        "map_sheet_request",
        "map_room_request",
        "map_exit_request",
        "stats_reset",
        "settings_request",
        "settings_save",
        "save_loop",
        "delete_loop",
        "find",
        "set_monster_rule",
        "set_attack_spell",
        "set_area_spell",
        "set_boss_mode",
        "set_flee",
        "set_combat",
        "set_collect_items",
        "parties_request",
        "party_save",
        "party_delete",
        "party_leave",
        "party_join",
        "party_resync",
        "blessings_request",
        "blessings_save",
        "sent",
        "brain_state",
        "brain_lagged",
        "logging_off",
        "user_input",
        "keys_sent",
        "accounts",
        "accounts_saved",
    ];

    /// This message's `type`.
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Welcome { .. } => "welcome",
            Self::Refused { .. } => "refused",
            Self::SessionList { .. } => "session_list",
            Self::SessionState { .. } => "session_state",
            Self::Output { .. } => "output",
            Self::History { .. } => "history",
            Self::Lagged { .. } => "lagged",
            Self::Error { .. } => "error",
            Self::Event { .. } => "event",
            Self::Character { .. } => "character",
            Self::CharacterPatch { .. } => "character_patch",
            Self::BrainInfo { .. } => "brain_info",
            Self::Notice { .. } => "notice",
            Self::Warning { .. } => "warning",
            Self::MapView { .. } => "map_view",
            Self::Loops { .. } => "loops",
            Self::Stats { .. } => "stats",
            Self::SpellPlan { .. } => "spell_plan",
            Self::GearPlan(_) => "gear_plan",
            Self::GearDetail(_) => "gear_detail",
            Self::CombatDetail(_) => "combat_detail",
            Self::Fights(_) => "fights",
            Self::MapSheet(_) => "map_sheet",
            Self::MapRoom(_) => "map_room",
            Self::MapExit(_) => "map_exit",
            Self::Settings { .. } => "settings",
            Self::Found { .. } => "found",
            Self::Parties { .. } => "parties",
            Self::Blessings { .. } => "blessings",
            Self::Resync { .. } => "resync",
            Self::StateRequest { .. } => "state_request",
            Self::WalkTo { .. } => "walk_to",
            Self::WalkStop { .. } => "walk_stop",
            Self::SysGoto { .. } => "sys_goto",
            Self::RecoverTo { .. } => "recover_to",
            Self::JourneyFight { .. } => "journey_fight",
            Self::MapRequest { .. } => "map_request",
            Self::BotControl { .. } => "bot_control",
            Self::LoopsRequest { .. } => "loops_request",
            Self::WalkLoop { .. } => "walk_loop",
            Self::RunLoop { .. } => "run_loop",
            Self::StatsRequest { .. } => "stats_request",
            Self::SpellPlanRequest { .. } => "spell_plan_request",
            Self::GearPlanRequest(_) => "gear_plan_request",
            Self::GearDetailRequest(_) => "gear_detail_request",
            Self::CombatDetailRequest(_) => "combat_detail_request",
            Self::FightsRequest(_) => "fights_request",
            Self::MapSheetRequest(_) => "map_sheet_request",
            Self::MapRoomRequest(_) => "map_room_request",
            Self::MapExitRequest(_) => "map_exit_request",
            Self::StatsReset { .. } => "stats_reset",
            Self::SettingsRequest { .. } => "settings_request",
            Self::SettingsSave { .. } => "settings_save",
            Self::SaveLoop { .. } => "save_loop",
            Self::DeleteLoop { .. } => "delete_loop",
            Self::Find { .. } => "find",
            Self::SetMonsterRule { .. } => "set_monster_rule",
            Self::SetAttackSpell { .. } => "set_attack_spell",
            Self::SetAreaSpell { .. } => "set_area_spell",
            Self::SetBossMode { .. } => "set_boss_mode",
            Self::SetFlee { .. } => "set_flee",
            Self::SetCombat { .. } => "set_combat",
            Self::SetCollectItems { .. } => "set_collect_items",
            Self::PartiesRequest => "parties_request",
            Self::PartySave { .. } => "party_save",
            Self::PartyDelete { .. } => "party_delete",
            Self::PartyLeave { .. } => "party_leave",
            Self::PartyJoin { .. } => "party_join",
            Self::PartyResync { .. } => "party_resync",
            Self::BlessingsRequest => "blessings_request",
            Self::BlessingsSave { .. } => "blessings_save",
            Self::Sent { .. } => "sent",
            Self::BrainState { .. } => "brain_state",
            Self::BrainLagged { .. } => "brain_lagged",
            Self::LoggingOff { .. } => "logging_off",
            Self::UserInput { .. } => "user_input",
            Self::KeysSent { .. } => "keys_sent",
            Self::Accounts { .. } => "accounts",
            Self::AccountsSaved { .. } => "accounts_saved",
        }
    }

    /// The session this message is about, if it names one.
    pub fn session(&self) -> Option<&str> {
        match self {
            Self::SessionState { session, .. }
            | Self::Output { session, .. }
            | Self::History { session, .. }
            | Self::Lagged { session, .. }
            | Self::Event { session, .. }
            | Self::Character { session, .. }
            | Self::CharacterPatch { session, .. }
            | Self::MapView { session, .. }
            | Self::Loops { session, .. }
            | Self::Stats { session, .. }
            | Self::SpellPlan { session, .. }
            | Self::Settings { session, .. }
            | Self::Found { session, .. }
            | Self::Find { session, .. }
            | Self::SetMonsterRule { session, .. }
            | Self::SetAttackSpell { session, .. }
            | Self::SetAreaSpell { session, .. }
            | Self::SetBossMode { session, .. }
            | Self::SetFlee { session, .. }
            | Self::SetCombat { session, .. }
            | Self::SetCollectItems { session, .. }
            | Self::PartyLeave { session }
            | Self::PartyJoin { session, .. }
            | Self::BlessingsSave { session, .. }
            | Self::Resync { session }
            | Self::WalkTo { session, .. }
            | Self::WalkStop { session }
            | Self::SysGoto { session, .. }
            | Self::RecoverTo { session, .. }
            | Self::JourneyFight { session, .. }
            | Self::MapRequest { session, .. }
            | Self::BotControl { session, .. }
            | Self::LoopsRequest { session, .. }
            | Self::WalkLoop { session, .. }
            | Self::RunLoop { session, .. }
            | Self::StatsRequest { session }
            | Self::SpellPlanRequest { session }
            | Self::StatsReset { session, .. }
            | Self::SettingsRequest { session, .. }
            | Self::SettingsSave { session, .. }
            | Self::SaveLoop { session, .. }
            | Self::DeleteLoop { session, .. }
            | Self::Sent { session, .. }
            | Self::LoggingOff { session }
            | Self::UserInput { session, .. }
            | Self::KeysSent { session } => Some(session),
            Self::GearPlan(GearPlan { session, .. })
            | Self::GearDetail(GearDetail { session, .. })
            | Self::GearPlanRequest(GearPlanRequest { session, .. })
            | Self::GearDetailRequest(GearDetailRequest { session, .. })
            | Self::CombatDetail(CombatDetail { session, .. })
            | Self::CombatDetailRequest(CombatDetailRequest { session, .. })
            | Self::Fights(FightStats { session, .. })
            | Self::FightsRequest(FightsRequest { session, .. })
            | Self::MapSheet(MapSheet { session, .. })
            | Self::MapSheetRequest(MapSheetRequest { session, .. })
            | Self::MapRoom(MapRoomCard { session, .. })
            | Self::MapRoomRequest(MapRoomRequest { session, .. })
            | Self::MapExit(MapExitCard { session, .. })
            | Self::MapExitRequest(MapExitRequest { session, .. }) => Some(session),
            Self::Notice { session, .. }
            | Self::Warning { session, .. }
            | Self::StateRequest { session } => session.as_deref(),
            Self::Welcome { .. }
            | Self::Refused { .. }
            | Self::SessionList { .. }
            | Self::Error { .. }
            | Self::BrainInfo { .. }
            | Self::BrainState { .. }
            | Self::BrainLagged { .. }
            | Self::Accounts { .. }
            | Self::AccountsSaved { .. }
            | Self::Parties { .. }
            | Self::Blessings { .. }
            | Self::PartiesRequest
            | Self::BlessingsRequest
            | Self::PartyResync { .. }
            | Self::PartySave { .. }
            | Self::PartyDelete { .. } => None,
        }
    }

    pub fn from_json(text: &str) -> Result<Self, DecodeError> {
        decode(text, Self::TYPES)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("wire messages always serialize")
    }
}

impl ToGateway {
    /// Every `type` this enum knows, in declaration order.
    pub const TYPES: &[&str] = &[
        "hello",
        "input_line",
        "input_keys",
        "history_request",
        "subscribe",
        "session_control",
        "accounts_request",
        "accounts_save",
        "resync",
        "state_request",
        "walk_to",
        "walk_stop",
        "sys_goto",
        "recover_to",
        "journey_fight",
        "map_request",
        "bot_control",
        "loops_request",
        "walk_loop",
        "run_loop",
        "stats_request",
        "spell_plan_request",
        "gear_plan_request",
        "gear_detail_request",
        "combat_detail_request",
        "fights_request",
        "map_sheet_request",
        "map_room_request",
        "map_exit_request",
        "stats_reset",
        "settings_request",
        "settings_save",
        "save_loop",
        "delete_loop",
        "find",
        "set_monster_rule",
        "set_attack_spell",
        "set_area_spell",
        "set_boss_mode",
        "set_flee",
        "set_combat",
        "set_collect_items",
        "parties_request",
        "party_save",
        "party_delete",
        "party_leave",
        "party_join",
        "party_resync",
        "blessings_request",
        "blessings_save",
        "event",
        "character",
        "character_patch",
        "brain_info",
        "notice",
        "warning",
        "map_view",
        "loops",
        "stats",
        "spell_plan",
        "gear_plan",
        "gear_detail",
        "combat_detail",
        "fights",
        "map_sheet",
        "map_room",
        "map_exit",
        "settings",
        "found",
        "parties",
        "blessings",
        "ready_to_leave",
        "arbitrate",
        "position_trace",
    ];

    /// This message's `type`.
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Hello { .. } => "hello",
            Self::InputLine { .. } => "input_line",
            Self::InputKeys { .. } => "input_keys",
            Self::HistoryRequest { .. } => "history_request",
            Self::Subscribe { .. } => "subscribe",
            Self::SessionControl { .. } => "session_control",
            Self::AccountsRequest => "accounts_request",
            Self::AccountsSave { .. } => "accounts_save",
            Self::Resync { .. } => "resync",
            Self::StateRequest { .. } => "state_request",
            Self::WalkTo { .. } => "walk_to",
            Self::WalkStop { .. } => "walk_stop",
            Self::SysGoto { .. } => "sys_goto",
            Self::RecoverTo { .. } => "recover_to",
            Self::JourneyFight { .. } => "journey_fight",
            Self::MapRequest { .. } => "map_request",
            Self::BotControl { .. } => "bot_control",
            Self::LoopsRequest { .. } => "loops_request",
            Self::WalkLoop { .. } => "walk_loop",
            Self::RunLoop { .. } => "run_loop",
            Self::StatsRequest { .. } => "stats_request",
            Self::SpellPlanRequest { .. } => "spell_plan_request",
            Self::GearPlanRequest(_) => "gear_plan_request",
            Self::GearDetailRequest(_) => "gear_detail_request",
            Self::CombatDetailRequest(_) => "combat_detail_request",
            Self::FightsRequest(_) => "fights_request",
            Self::MapSheetRequest(_) => "map_sheet_request",
            Self::MapRoomRequest(_) => "map_room_request",
            Self::MapExitRequest(_) => "map_exit_request",
            Self::StatsReset { .. } => "stats_reset",
            Self::SettingsRequest { .. } => "settings_request",
            Self::SettingsSave { .. } => "settings_save",
            Self::SaveLoop { .. } => "save_loop",
            Self::DeleteLoop { .. } => "delete_loop",
            Self::Find { .. } => "find",
            Self::SetMonsterRule { .. } => "set_monster_rule",
            Self::SetAttackSpell { .. } => "set_attack_spell",
            Self::SetAreaSpell { .. } => "set_area_spell",
            Self::SetBossMode { .. } => "set_boss_mode",
            Self::SetFlee { .. } => "set_flee",
            Self::SetCombat { .. } => "set_combat",
            Self::SetCollectItems { .. } => "set_collect_items",
            Self::PartiesRequest => "parties_request",
            Self::PartySave { .. } => "party_save",
            Self::PartyDelete { .. } => "party_delete",
            Self::PartyLeave { .. } => "party_leave",
            Self::PartyJoin { .. } => "party_join",
            Self::PartyResync { .. } => "party_resync",
            Self::BlessingsRequest => "blessings_request",
            Self::BlessingsSave { .. } => "blessings_save",
            Self::Event { .. } => "event",
            Self::Character { .. } => "character",
            Self::CharacterPatch { .. } => "character_patch",
            Self::BrainInfo { .. } => "brain_info",
            Self::Notice { .. } => "notice",
            Self::Warning { .. } => "warning",
            Self::MapView { .. } => "map_view",
            Self::Loops { .. } => "loops",
            Self::Stats { .. } => "stats",
            Self::SpellPlan { .. } => "spell_plan",
            Self::GearPlan(_) => "gear_plan",
            Self::GearDetail(_) => "gear_detail",
            Self::CombatDetail(_) => "combat_detail",
            Self::Fights(_) => "fights",
            Self::MapSheet(_) => "map_sheet",
            Self::MapRoom(_) => "map_room",
            Self::MapExit(_) => "map_exit",
            Self::Settings { .. } => "settings",
            Self::Found { .. } => "found",
            Self::Parties { .. } => "parties",
            Self::Blessings { .. } => "blessings",
            Self::ReadyToLeave { .. } => "ready_to_leave",
            Self::PositionTrace { .. } => "position_trace",
            Self::Arbitrate { .. } => "arbitrate",
        }
    }

    /// Who may send this message, and whether the gateway relays it.
    pub fn family(&self) -> Family {
        match self {
            Self::Hello { .. }
            | Self::InputLine { .. }
            | Self::InputKeys { .. }
            | Self::HistoryRequest { .. }
            | Self::SessionControl { .. }
            | Self::Subscribe { .. }
            | Self::AccountsRequest
            | Self::AccountsSave { .. } => Family::Gateway,
            Self::Resync { .. }
            | Self::StateRequest { .. }
            | Self::WalkTo { .. }
            | Self::WalkStop { .. }
            | Self::SysGoto { .. }
            | Self::RecoverTo { .. }
            | Self::JourneyFight { .. }
            | Self::MapRequest { .. }
            | Self::BotControl { .. }
            | Self::LoopsRequest { .. }
            | Self::WalkLoop { .. }
            | Self::RunLoop { .. }
            | Self::StatsRequest { .. }
            | Self::SpellPlanRequest { .. }
            | Self::GearPlanRequest(_)
            | Self::GearDetailRequest(_)
            | Self::CombatDetailRequest(_)
            | Self::FightsRequest(_)
            | Self::MapSheetRequest(_)
            | Self::MapRoomRequest(_)
            | Self::MapExitRequest(_)
            | Self::StatsReset { .. }
            | Self::SettingsRequest { .. }
            | Self::SettingsSave { .. }
            | Self::SaveLoop { .. }
            | Self::DeleteLoop { .. }
            | Self::Find { .. }
            | Self::SetMonsterRule { .. }
            | Self::SetAttackSpell { .. }
            | Self::SetAreaSpell { .. }
            | Self::SetBossMode { .. }
            | Self::SetFlee { .. }
            | Self::SetCombat { .. }
            | Self::SetCollectItems { .. }
            | Self::PartiesRequest
            | Self::PartySave { .. }
            | Self::PartyDelete { .. }
            | Self::PartyLeave { .. }
            | Self::PartyJoin { .. }
            | Self::PartyResync { .. }
            | Self::BlessingsRequest
            | Self::BlessingsSave { .. } => Family::Control,
            Self::Event { .. }
            | Self::Character { .. }
            | Self::CharacterPatch { .. }
            | Self::BrainInfo { .. }
            | Self::Notice { .. }
            | Self::Warning { .. }
            | Self::MapView { .. }
            | Self::Loops { .. }
            | Self::Stats { .. }
            | Self::SpellPlan { .. }
            | Self::GearPlan(_)
            | Self::GearDetail(_)
            | Self::CombatDetail(_)
            | Self::Fights(_)
            | Self::MapSheet(_)
            | Self::MapRoom(_)
            | Self::MapExit(_)
            | Self::Settings { .. }
            | Self::Found { .. }
            | Self::Parties { .. }
            | Self::Blessings { .. } => Family::Brain,
            Self::ReadyToLeave { .. } | Self::Arbitrate { .. } | Self::PositionTrace { .. } => {
                Family::BrainToGateway
            }
        }
    }

    /// A [`Family::Control`] or [`Family::Brain`] message as the gateway relays it, unchanged;
    /// `None` for a message the gateway handles itself ([`Family::Gateway`],
    /// [`Family::BrainToGateway`]).
    pub fn into_relayed(self) -> Option<ToClient> {
        Some(match self {
            Self::Resync { session } => ToClient::Resync { session },
            Self::StateRequest { session } => ToClient::StateRequest { session },
            Self::WalkTo {
                session,
                map,
                room,
                stop_short,
                fight,
            } => ToClient::WalkTo {
                session,
                map,
                room,
                stop_short,
                fight,
            },
            Self::WalkStop { session } => ToClient::WalkStop { session },
            Self::SysGoto { session, town } => ToClient::SysGoto { session, town },
            Self::RecoverTo { session, town } => ToClient::RecoverTo { session, town },
            Self::JourneyFight { session, fight } => ToClient::JourneyFight { session, fight },
            Self::MapRequest {
                session,
                radius,
                center,
            } => ToClient::MapRequest {
                session,
                radius,
                center,
            },
            Self::BotControl { session, action } => ToClient::BotControl { session, action },
            Self::LoopsRequest {
                session,
                anchor,
                radius,
                doors,
                query,
                limit,
            } => ToClient::LoopsRequest {
                session,
                anchor,
                radius,
                doors,
                query,
                limit,
            },
            Self::WalkLoop { session, id } => ToClient::WalkLoop { session, id },
            Self::RunLoop { session, id, skip } => ToClient::RunLoop { session, id, skip },
            Self::StatsRequest { session } => ToClient::StatsRequest { session },
            Self::SpellPlanRequest { session } => ToClient::SpellPlanRequest { session },
            Self::GearPlanRequest(r) => ToClient::GearPlanRequest(r),
            Self::GearDetailRequest(r) => ToClient::GearDetailRequest(r),
            Self::CombatDetailRequest(r) => ToClient::CombatDetailRequest(r),
            Self::FightsRequest(r) => ToClient::FightsRequest(r),
            Self::MapSheetRequest(r) => ToClient::MapSheetRequest(r),
            Self::MapRoomRequest(r) => ToClient::MapRoomRequest(r),
            Self::MapExitRequest(r) => ToClient::MapExitRequest(r),
            Self::StatsReset { session, only } => ToClient::StatsReset { session, only },
            Self::SettingsRequest { session, layer } => {
                ToClient::SettingsRequest { session, layer }
            }
            Self::SettingsSave {
                session,
                layer,
                changes,
            } => ToClient::SettingsSave {
                session,
                layer,
                changes,
            },
            Self::SaveLoop {
                session,
                name,
                base,
                stops,
            } => ToClient::SaveLoop {
                session,
                name,
                base,
                stops,
            },
            Self::DeleteLoop { session, id } => ToClient::DeleteLoop { session, id },
            Self::Find { session, query } => ToClient::Find { session, query },
            Self::SetMonsterRule {
                session,
                pattern,
                rule,
            } => ToClient::SetMonsterRule {
                session,
                pattern,
                rule,
            },
            Self::SetAttackSpell { session, spell } => ToClient::SetAttackSpell { session, spell },
            Self::SetAreaSpell { session, spell } => ToClient::SetAreaSpell { session, spell },
            Self::SetBossMode { session, on } => ToClient::SetBossMode { session, on },
            Self::SetFlee { session, on } => ToClient::SetFlee { session, on },
            Self::SetCombat { session, on } => ToClient::SetCombat { session, on },
            Self::SetCollectItems { session, items } => {
                ToClient::SetCollectItems { session, items }
            }
            Self::PartiesRequest => ToClient::PartiesRequest,
            Self::PartySave { party } => ToClient::PartySave { party },
            Self::PartyDelete { id } => ToClient::PartyDelete { id },
            Self::PartyLeave { session } => ToClient::PartyLeave { session },
            Self::PartyJoin { session, party } => ToClient::PartyJoin { session, party },
            Self::PartyResync { party } => ToClient::PartyResync { party },
            Self::BlessingsRequest => ToClient::BlessingsRequest,
            Self::BlessingsSave {
                session,
                spells,
                on_others,
            } => ToClient::BlessingsSave {
                session,
                spells,
                on_others,
            },
            Self::Event {
                session,
                seq,
                line_no,
                name,
                cat,
                fields,
                line,
                colours,
            } => ToClient::Event {
                session,
                seq,
                line_no,
                name,
                cat,
                fields,
                line,
                colours,
            },
            Self::Character { session, state } => ToClient::Character { session, state },
            Self::CharacterPatch { session, patch } => ToClient::CharacterPatch { session, patch },
            Self::BrainInfo {
                build,
                started_at,
                world_pack,
            } => ToClient::BrainInfo {
                build,
                started_at,
                world_pack,
            },
            Self::Notice { session, text } => ToClient::Notice { session, text },
            Self::Warning { session, text } => ToClient::Warning { session, text },
            Self::MapView {
                session,
                center,
                level,
                rooms,
                exits,
                route,
            } => ToClient::MapView {
                session,
                center,
                level,
                rooms,
                exits,
                route,
            },
            Self::Loops {
                session,
                anchor,
                radius,
                doors,
                generated,
                megamud,
                custom,
                matches,
            } => ToClient::Loops {
                session,
                anchor,
                radius,
                doors,
                generated,
                megamud,
                custom,
                matches,
            },
            Self::Stats {
                session,
                runs,
                samples,
                combat,
                time,
                stashed,
            } => ToClient::Stats {
                session,
                runs,
                samples,
                combat,
                time,
                stashed,
            },
            Self::SpellPlan {
                session,
                cash,
                items,
            } => ToClient::SpellPlan {
                session,
                cash,
                items,
            },
            Self::GearPlan(p) => ToClient::GearPlan(p),
            Self::GearDetail(d) => ToClient::GearDetail(d),
            Self::CombatDetail(d) => ToClient::CombatDetail(d),
            Self::Fights(f) => ToClient::Fights(f),
            Self::MapSheet(m) => ToClient::MapSheet(m),
            Self::MapRoom(m) => ToClient::MapRoom(m),
            Self::MapExit(m) => ToClient::MapExit(m),
            Self::Settings {
                session,
                layer,
                files,
                rows,
            } => ToClient::Settings {
                session,
                layer,
                files,
                rows,
            },
            Self::Found {
                session,
                query,
                results,
            } => ToClient::Found {
                session,
                query,
                results,
            },
            Self::Parties { parties } => ToClient::Parties { parties },
            Self::Blessings { characters } => ToClient::Blessings { characters },
            Self::Hello { .. }
            | Self::InputLine { .. }
            | Self::InputKeys { .. }
            | Self::HistoryRequest { .. }
            | Self::Subscribe { .. }
            | Self::SessionControl { .. }
            | Self::ReadyToLeave { .. }
            | Self::Arbitrate { .. }
            | Self::PositionTrace { .. }
            | Self::AccountsRequest
            | Self::AccountsSave { .. } => return None,
        })
    }

    pub fn from_json(text: &str) -> Result<Self, DecodeError> {
        decode(text, Self::TYPES)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("wire messages always serialize")
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// The `refused` reason for a client speaking another protocol version, or `None` when it
/// matches.
pub fn protocol_mismatch(client_protocol: u32) -> Option<String> {
    (client_protocol != PROTOCOL).then(|| {
        format!("protocol mismatch: client speaks {client_protocol}, gateway speaks {PROTOCOL}")
    })
}

fn decode<T: DeserializeOwned>(text: &str, types: &[&str]) -> Result<T, DecodeError> {
    let value: serde_json::Value = serde_json::from_str(text).map_err(DecodeError::NotJson)?;
    let kind = match value.get("type") {
        Some(serde_json::Value::String(kind)) => kind.clone(),
        Some(_) => return Err(DecodeError::UnknownType(value["type"].to_string())),
        None if value.is_object() => return Err(DecodeError::MissingType),
        None => {
            return Err(DecodeError::NotJson(serde::de::Error::custom(
                "expected a JSON object",
            )));
        }
    };
    if !types.contains(&kind.as_str()) {
        return Err(DecodeError::UnknownType(kind));
    }
    serde_json::from_value(value).map_err(|source| DecodeError::Invalid { kind, source })
}

/// Write the TypeScript for every wire type into `dir`, which should be empty: one file per
/// type, plus `index.ts` with [`PROTOCOL`] and a re-export of every other `.ts` file there.
pub fn export_typescript(dir: &Path) -> Result<(), ts_rs::ExportError> {
    // Sequence numbers stay far below 2^53, so plain JSON numbers are safe in JavaScript.
    let cfg = ts_rs::Config::new()
        .with_out_dir(dir)
        .with_large_int("number");
    ToClient::export_all(&cfg)?;
    ToGateway::export_all(&cfg)?;

    let mut names: Vec<String> = std::fs::read_dir(dir)?
        .filter_map(|entry| {
            let name = entry.ok()?.file_name().into_string().ok()?;
            let stem = name.strip_suffix(".ts")?;
            (stem != "index").then(|| stem.to_owned())
        })
        .collect();
    names.sort();
    let mut index = String::from(
        "// Generated by wayfarer-proto (`export_typescript`). Do not edit this file manually.\n\n",
    );
    index.push_str(&format!("export const PROTOCOL = {PROTOCOL};\n\n"));
    for name in names {
        index.push_str(&format!("export type {{ {name} }} from \"./{name}\";\n"));
    }
    std::fs::write(dir.join("index.ts"), index)?;
    Ok(())
}
