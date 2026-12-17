//! Fight (docs/brain.md "Fight here"): attack what is here, once, and let auto-combat run. It
//! never leaves the room. One attack command per target; the fight ends with `*Combat Off*` or a kill, or lapses unannounced (pitfall 42, the session's
//! quiet rule); then it looks again and picks the next. The monster rules keep it off some
//! monsters ([`target`]).
//!
//! A fight can be a stalemate: the target's armour takes every blow (`glances off its
//! armour`) and it never dies. After [`STALEMATE_ROUNDS`] rounds of the character's swings with
//! no damage dealt, at least one of them a glance, Fight gives the target up: the bot leaves
//! as Flee does and the monster becomes *ignored* for the session.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use tokio::time::Instant;
use wayfarer_parse::typed::GameEvent;

use crate::brain::Atlas;
use crate::executor::{Action, Expect, Outcome, Refused};
use crate::modes::{Do, Mode, Presence, Step, View};
use crate::policy::{attack_word, hostile, is_first, target, target_word};
use crate::spellcraft::PartyCast;
use wayfarer_world::{MonsterRules, SpellDef};

/// How many attacks on one monster may go unanswered (no `*Combat Engaged*`, no refusal)
/// before it is left alone for the session: a missed line is tried again, a refusal the
/// executor does not know is not tried for ever.
pub const ATTACK_TRIES: u32 = 2;

/// While blind and out of combat, how often it looks to see whether it can see again.
pub const BLIND_LOOK: std::time::Duration = std::time::Duration::from_secs(10);
/// The same while something attacks it: back in the fight soon after it sees (C-108; Penny,
/// in a darkbolt's darkness, came back up to 10 s after it lifted).
pub const BLIND_LOOK_ATTACKED: std::time::Duration = std::time::Duration::from_secs(3);
/// Blind, how many times an attack on one monster may come back as speech (`You say "bash
/// shadow"`: nothing of that name is here) before the name is left alone until it sees again.
/// A monster that is here is attacked by name in the dark; one that keeps hitting it while
/// its name is refused is out of reach, and the character runs (C-133).
pub const BLIND_SAID_TRIES: u32 = 2;
/// Rounds of the character's own swings in a row that did no damage, one of them a glance at
/// least, with nobody else damaging the target meanwhile, before the fight is a stalemate:
/// 50 seconds (C-091; four rounds gave up high-AC monsters on a run of bad luck).
pub const STALEMATE_ROUNDS: u32 = 10;
/// The character's swings of one round come together (a prompt after each); a swing this long
/// after the round's first starts the next round. Rounds are 5 s apart (`kb/combat.md`).
pub const ROUND_GAP: Duration = Duration::from_secs(2);
/// One general spell goes per 5-s round (`kb/spells.md`); a heal in a fight is tried again
/// no sooner than this.
pub const HEAL_GAP: Duration = Duration::from_secs(5);
/// After the game refuses an attack spell (no mana, a spell already cast this round) the
/// fights are fought with weapons for this long.
pub const SPELL_HOLD: Duration = Duration::from_secs(12);
/// Afraid ("You are too afraid!"): no attack or cast is tried again for a round (C-108).
pub const AFRAID_WAIT: Duration = Duration::from_secs(5);

/// The character's swings at the target in the round going on.
#[derive(Debug, Clone, Copy)]
struct Round {
    started: Instant,
    damaged: bool,
    glanced: bool,
}

/// The rounds without damage against the target, so far.
#[derive(Debug, Default)]
struct Stall {
    round: Option<Round>,
    rounds: u32,
    glanced: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Fight {
    /// The monster attacked, until its fight ends.
    target: Option<String>,
    /// Look before choosing again: after a kill, `*Combat Off*` or a refused target.
    look: bool,
    /// Monsters the game refused as targets (not here, the weapon does nothing), or whose
    /// attacks went unanswered [`ATTACK_TRIES`] times: left alone while the character stays in
    /// `skip_room`. Never for the session: a name the bot grinds comes back in every room
    /// (Penny, 2026-11-11, blind, wrote off every "nomadic shaman" for the session).
    skip: BTreeSet<String>,
    /// The room the skips were made in; leaving it clears them.
    skip_room: Option<wayfarer_world::Key>,
    /// Monsters here the weapon has no effect on (`Your weapon has no effect against this
    /// monster!`): fought with the attack spell while there is one to cast, else left alone
    /// like a skip, while the character stays in `skip_room` (C-136).
    weapon_proof: BTreeSet<String>,
    /// The word the last attack named its monster by (C-136): what a reply taken for speech
    /// ends with.
    sent: Option<String>,
    /// The character is blind ("You are blind.", a black curse) or in the dark: it cannot
    /// see the room, but an attack by name on a monster that is there goes all the same; one
    /// that is not comes back as speech. Nothing is skipped for that; a room shown again means
    /// it sees (C-094, C-133, C-154).
    blind: bool,
    /// While blind and out of combat, when it last looked to see whether it can.
    blind_look: Option<Instant>,
    /// An attack came back as speech: look once, now, to learn whether it is blind, before
    /// attacking by name again.
    blind_check: bool,
    /// Blind, the monsters whose attack came back as speech, and how often: at
    /// [`BLIND_SAID_TRIES`] the name is left alone until it sees again (C-133).
    blind_said: BTreeMap<String, u32>,
    /// Blind and hit by a monster it cannot reach (its name refused that often): for the bot
    /// to run from, once per blindness.
    cornered: Option<String>,
    cornered_told: bool,
    /// The attacks on each monster that timed out.
    timeouts: BTreeMap<String, u32>,
    stall: Stall,
    /// A stalemate with this monster, for the bot to act on.
    stalemate: Option<String>,
    /// The monster to attack first it switched to mid-fight (C-075): once per arrival, so a
    /// round that shows it again sends nothing more.
    switched_to: Option<String>,
    /// The game refused an attack spell; the hold starts at the next step.
    spell_refused: bool,
    /// No attack spells until then.
    spell_hold: Option<Instant>,
    /// No heal in a fight before then.
    heal_ready: Option<Instant>,
    /// A heal was cast in this fight and the `*Combat Off*` it causes has not come yet.
    healed: bool,
    /// The fight with the target was started with an attack spell, which has been cast this
    /// many times at it.
    spell_fight: bool,
    casts: u32,
    /// The monster the casts are counted for: a heal in the middle of the fight does not
    /// start the count again.
    cast_target: Option<String>,
    /// The attack that changes a spell fight into a weapon fight was sent; the `*Combat Off*`
    /// the game may print for the restart has not come yet.
    switched: bool,
    /// The weapon, not the spell, for the rest of this monster's fight.
    weapon_only: bool,
    /// A sneaker with backstabs on: the next fight opens with `bs` (C-048), when sneaking.
    backstab: bool,
    /// Believed sneaking: the backstab goes, and before an attack spell. Not sneaking (the
    /// sneak failed and the bot knows it), the fight opens with the attack command (C-083).
    sneaking: bool,
    /// The fight opened with `bs`; its strike has not come yet.
    opened_bs: bool,
    /// The backstab struck (hit or missed): auto-combat goes on with the attack command, sent
    /// at the next step (C-083).
    bs_struck: bool,
    /// On a passive Go to: nothing is fought, not even what attacks the character.
    passive: bool,
    /// Under the flee line with fleeing off (C-143): it fights what attacks it and opens no
    /// fight of its own.
    defend_only: bool,
    /// The area spell auto-combat is casting at the room (C-105).
    area: Option<SpellDef>,
    /// The area casts in this fight, hit or failed: they count until the fight ends.
    area_casts: u32,
    /// This fight has had its area casts: one monster at a time until it ends.
    area_spent: bool,
    /// The game refused an area cast in this room ("To do this action, you must turn off your
    /// evil warnings.": it would hit a good monster): no area spell here, and no monster is
    /// skipped for it (C-142).
    area_refused: bool,
    /// Afraid ("You are too afraid!"): no attack or cast before then (C-108).
    afraid_until: Option<Instant>,
    /// A party member's engage line (`Riley moves to attack orc`, `Asa moves to cast meteor
    /// swarm upon orc`): who, and when it came. For the member that attacks last (C-132).
    mate_engaged: Option<(String, Instant)>,
    /// The attack or cast this fight runs on, as last sent, and when: what attacking last
    /// sends again.
    last_attack: Option<(String, Instant)>,
    /// The attack was sent again to attack last; the `*Combat Off*` the game prints for the
    /// restart has not come yet.
    restarted: bool,
    /// An attack of its own (a command that waits for `*Combat Engaged*`) is in flight: the
    /// fight as that attack set it, for the answer to put back (C-153).
    opened: Option<Opened>,
}

/// The fight as an attack of its own set it when it was sent. The game ends the auto-combat
/// it was in before it engages anew, so the answer to an attack may be `*Combat Off*`, then
/// `*Combat Engaged*`: the first reads as the fight's end and forgets all of this, and the
/// second is the fight this attack began (C-153).
#[derive(Debug)]
struct Opened {
    /// A `*Combat Off*` came since the attack was sent.
    off: bool,
    target: Option<String>,
    look: bool,
    spell_fight: bool,
    casts: u32,
    cast_target: Option<String>,
    weapon_only: bool,
    opened_bs: bool,
    last_attack: Option<(String, Instant)>,
    area: Option<SpellDef>,
    area_casts: u32,
    area_spent: bool,
}

/// How long a party member's engage line has the member that attacks last send its attack
/// again: within the round (5 s) it came in.
const MATE_ENGAGED_FOR: Duration = Duration::from_secs(4);

/// A name as the game shows it (`lauren` is Lauren).
fn capitalized(name: &str) -> String {
    let mut c = name.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// The command and narration for a party heal (`mihe lauren`, `rain`).
pub(crate) fn cast_step(cast: &PartyCast, mode: &str) -> Step {
    match cast {
        PartyCast::On(s, who) => Step::send(
            Action::new(format!("{} {who}", s.short), Expect::Prompt),
            format!("{mode}: casting {} on {who}", s.name),
        )
        .doing(format!("healing {}", capitalized(who))),
        PartyCast::Party(s) => Step::send(
            Action::new(s.short.clone(), Expect::Prompt),
            format!("{mode}: casting {} on the party", s.name),
        )
        .doing(format!("casting {}", s.name)),
    }
}

impl Fight {
    /// The word an attack on `t` sends (C-136): one no monster listed before it answers to, so
    /// the game gives the attack to `t` and not to the first that shares its name's last word.
    fn word(&mut self, v: &View, t: &str) -> String {
        let word = target_word(t, &v.presence.here);
        self.sent = Some(word.clone());
        word
    }

    /// Whether an attack spell would go now: one to cast, and no hold after a refusal.
    fn spell_ready(&self, v: &View) -> bool {
        !self.spell_hold.is_some_and(|t| v.now < t) && v.attack_spell().is_some()
    }

    /// Whether it believes the character blind (or in the dark): nothing to aim at.
    pub fn blind(&self) -> bool {
        self.blind
    }

    /// Blind and out of combat with nothing else to do: a look, when one is due, to see whether
    /// it can see again.
    pub fn blind_look(&mut self, v: &View) -> Option<Step> {
        if !self.blind || v.engaged || !self.blind_look_due(v) {
            return None;
        }
        self.blind_look = Some(v.now);
        Some(Step::send(
            Action::new("look", Expect::RoomSeen),
            "Fight: blind, looking whether it can see",
        ))
    }

    /// Blind, a monster whose attack kept coming back as speech (`You say "bash shadow"`) is a
    /// ghost: it died or left, but in the dark no fresh room view clears it (C-133). Matched by
    /// its attack word, so `nasty nanati bladesman` and `nanati bladesman` are the one ghost.
    fn is_ghost(&self, name: &str) -> bool {
        let word = attack_word(name);
        self.blind_said
            .iter()
            .any(|(n, &c)| c >= BLIND_SAID_TRIES && attack_word(n).eq_ignore_ascii_case(word))
    }

    /// Blind and out of combat: whether to look again now ([`BLIND_LOOK`], or
    /// [`BLIND_LOOK_ATTACKED`] while something attacks it).
    fn blind_look_due(&self, v: &View) -> bool {
        let gap = if v.presence.attackers.is_empty() {
            BLIND_LOOK
        } else {
            BLIND_LOOK_ATTACKED
        };
        self.blind_look.is_none_or(|t| v.now >= t + gap)
    }
}

impl Mode for Fight {
    fn wants(&self, v: &View) -> Option<String> {
        if self.passive {
            return None;
        }
        if v.engaged {
            return Some("in combat".to_owned());
        }
        if self.blind {
            // A fight going on in the room (something attacks it, or a blow heard put a monster
            // here): it stays with it, looking now and then, ready when it sees again. Quiet:
            // the loop goes on blind (a move that goes shows where it is), and with nothing else
            // to do it looks now and then ([`Fight::blind_look`]) (C-108). A monster that kept
            // coming back as speech is a ghost (it died or moved; in the dark no fresh room view
            // clears it): a ghost in the room does not count, so once only ghosts are left the
            // room is quiet and the loop or Go to walks on instead of standing there (C-133;
            // Rocco waited out a whole globe of darkness over a dead nanati, 2026-11-27). An
            // attacker always counts, ghost or not: something hitting it must be dealt with,
            // fought if it can be named, fled from if not (the cornered flee).
            let real_here = |n: &String| !self.is_ghost(n);
            let fight_here =
                !v.presence.attackers.is_empty() || v.presence.here.iter().any(real_here);
            return fight_here.then(|| "blind, a fight here".to_owned());
        }
        if self.look {
            return Some("looking for the next".to_owned());
        }
        let opens = !self.defend_only || !v.presence.attackers.is_empty();
        if opens && let Some(t) = self.choose(v) {
            return Some(format!("{t} is here"));
        }
        // Nothing here it can hurt, but the party is fighting here: its heals are still the
        // fight's (C-136; Sasha stood by while dragons burned Lexi and Asa).
        self.heal_by(v)
            .map(|who| format!("a fight here, {who} hurt"))
    }

    fn step(&mut self, v: &View) -> Step {
        let step = self.decide(v);
        // A step is asked for with nothing in flight, so what was sent before has its answer.
        let attack = matches!(&step.act, Some(Do::Send(a)) if matches!(a.expect, Expect::Engaged));
        self.opened = attack.then(|| Opened {
            off: false,
            target: self.target.clone(),
            look: self.look,
            spell_fight: self.spell_fight,
            casts: self.casts,
            cast_target: self.cast_target.clone(),
            weapon_only: self.weapon_only,
            opened_bs: self.opened_bs,
            last_attack: self.last_attack.clone(),
            area: self.area.clone(),
            area_casts: self.area_casts,
            area_spent: self.area_spent,
        });
        step
    }

    fn on_event(&mut self, ev: &GameEvent, now: Instant) {
        match ev {
            // A kill before the answer to its attack: what the answer begins is not known to
            // be the fight that attack set (the monster it named may be the one that died).
            GameEvent::ExpGain { .. } | GameEvent::YouKilled => self.opened = None,
            // The answer to its attack, after a `*Combat Off*`: the fight is the one the attack
            // began, whatever that `*Combat Off*` took for its end. Lexi's `stne master`, sent
            // with the game still in an area spell's auto-combat, came back `*Combat Off*`,
            // `*Combat Engaged*`, and with no target the bot "switched" to the boss in the room
            // with her staff (C-153).
            GameEvent::CombatOff => {
                if let Some(o) = &mut self.opened {
                    o.off = true;
                }
            }
            GameEvent::CombatEngaged => {
                if let Some(o) = self.opened.take().filter(|o| o.off) {
                    self.target = o.target;
                    self.look = o.look;
                    self.spell_fight = o.spell_fight;
                    self.casts = o.casts;
                    self.cast_target = o.cast_target;
                    self.weapon_only = o.weapon_only;
                    self.opened_bs = o.opened_bs;
                    self.last_attack = o.last_attack;
                    self.area = o.area;
                    self.area_casts = o.area_casts;
                    self.area_spent = o.area_spent;
                }
            }
            _ => {}
        }
        match ev {
            GameEvent::Other(e) if e.name == "too_afraid" => {
                self.afraid_until = Some(now + AFRAID_WAIT);
            }
            // Someone engaged a monster here: a party member's, for attacking last (C-132).
            GameEvent::Other(e) if matches!(e.name.as_str(), "attacks_other" | "casts_upon") => {
                if let Some(who) = e.text("who") {
                    self.mate_engaged = Some((who.trim().to_owned(), now));
                }
            }
            // The end of the fight our own heal caused: the monster is still there, so no
            // `look`; the next step attacks it again, before the next round's swings.
            GameEvent::CombatOff if std::mem::take(&mut self.healed) => {
                self.target = None;
                self.stall = Stall::default();
            }
            // The same for the restart when the weapon takes over from the spell.
            GameEvent::CombatOff if std::mem::take(&mut self.switched) => {
                self.target = None;
                self.stall = Stall::default();
            }
            // And for the attack sent again to attack last (C-132): the fight goes on.
            GameEvent::CombatOff if std::mem::take(&mut self.restarted) => {}
            // A kill in an area fight: auto-combat goes on casting at the rest.
            GameEvent::ExpGain { .. } if self.area.is_some() => {
                self.target = None;
                self.stall = Stall::default();
            }
            GameEvent::CombatOff | GameEvent::ExpGain { .. } => {
                if matches!(ev, GameEvent::CombatOff) {
                    self.area = None;
                    self.area_casts = 0;
                    self.area_spent = false;
                }
                self.opened_bs = false;
                self.bs_struck = false;
                self.healed = false;
                self.switched = false;
                self.weapon_only = false;
                self.spell_fight = false;
                self.casts = 0;
                self.cast_target = None;
                self.target = None;
                self.look = true;
                self.stall = Stall::default();
                self.mate_engaged = None;
                self.last_attack = None;
                self.restarted = false;
            }
            GameEvent::YouDoNotSee { .. } => self.refused(false),
            GameEvent::NoEffect => self.refused(true),
            // Blind: the refusals that came before it knew (Lexi, 2026-11-11: "You do not see
            // shaman here!", then "You are blind.") were the blindness too.
            GameEvent::Blind { .. } => {
                if !self.blind {
                    tracing::info!(unskipped = ?self.skip, "blind: nothing is skipped until it sees again");
                }
                self.blind = true;
                self.blind_check = false;
                self.skip.clear();
                self.timeouts.clear();
            }
            // A room shown: it sees again.
            GameEvent::RoomTitle { .. } | GameEvent::AlsoHere { .. } => {
                self.blind = false;
                self.blind_check = false;
                self.blind_look = None;
                self.blind_said.clear();
                self.cornered_told = false;
            }
            // A cast at the target, hit or missed: counted for the limit.
            GameEvent::SpellCast { .. } | GameEvent::CastFailed { .. } if self.spell_fight => {
                self.casts += 1;
            }
            // An area cast that failed; one that went is counted by its line ([`Fight::line`]).
            GameEvent::CastFailed { .. } if self.area.is_some() => self.area_casts += 1,
            GameEvent::YouKilled => {
                self.area = None;
                self.area_casts = 0;
                self.area_spent = false;
                self.opened_bs = false;
                self.bs_struck = false;
                self.weapon_only = false;
                self.spell_fight = false;
                self.cast_target = None;
                self.target = None;
                self.look = false;
                self.stall = Stall::default();
                self.mate_engaged = None;
                self.last_attack = None;
                self.restarted = false;
            }
            GameEvent::YouHit { target, .. } => {
                self.bs_struck |= self.opened_bs;
                self.swing(target, true, false, now);
            }
            // 1.20: an opening or a weave that did damage is damage dealt in the round.
            GameEvent::Opening {
                who: None,
                target: Some(target),
                damage,
                ..
            }
            | GameEvent::Weave {
                who: None,
                target: Some(target),
                damage,
                resisted: false,
                ..
            } if *damage > 0 => self.swing(target, true, false, now),
            GameEvent::YouMiss { target, .. } => {
                self.bs_struck |= self.opened_bs;
                self.swing(target, false, false, now);
            }
            GameEvent::SwingGlanced { target } => self.swing(target, false, true, now),
            // Someone else damaged the target (a party member's blow or spell): the monster can
            // be hurt, so no stalemate yet (C-091).
            // An attack the game took for speech (`You say "bash shaman"`): a blind character's
            // command that names what it cannot see.
            GameEvent::Other(e)
                if e.name == "you_say"
                    && self.target.as_deref().is_some_and(|t| {
                        let msg = e.text("msg").unwrap_or_default().to_lowercase();
                        // The word the attack went with (C-136), else the name's last.
                        let word = self.sent.as_deref().unwrap_or_else(|| attack_word(t));
                        msg.ends_with(&word.to_lowercase())
                    }) =>
            {
                if let Some(t) = self.target.take() {
                    *self.blind_said.entry(t).or_default() += 1;
                }
                self.blind_check = !self.blind;
                self.blind = true;
                self.look = false;
            }
            // A spell's strike that names no caster (C-157): ours or another's, the target can be
            // hurt.
            GameEvent::SpellStrike {
                target: Some(hurt),
                damage,
                ..
            } if *damage > 0 => {
                if let Some(t) = &self.target {
                    let (a, b) = (hurt.to_lowercase(), t.to_lowercase());
                    if a == b || a.contains(&b) || b.contains(&a) {
                        self.stall = Stall::default();
                    }
                }
            }
            GameEvent::Other(e) => {
                let hurt = match e.name.as_str() {
                    "other_hits" => e.text("target"),
                    "spell_cast_room" if e.text("dmg").is_some_and(|d| d != "0") => {
                        e.text("target")
                    }
                    _ => None,
                };
                if let (Some(hurt), Some(t)) = (hurt, &self.target) {
                    let (a, b) = (hurt.to_lowercase(), t.to_lowercase());
                    if a == b || a.contains(&b) || b.contains(&a) {
                        self.stall = Stall::default();
                    }
                }
            }
            _ => {}
        }
    }

    fn outcome(&mut self, action: &Action, outcome: Outcome) {
        // Refused or unanswered: no fight began. (Confirmed, the answer took it already.)
        if matches!(action.expect, Expect::Engaged) {
            self.opened = None;
        }
        match (action.expect, outcome) {
            (Expect::RoomSeen, _) => self.look = false,
            (Expect::Engaged, Outcome::Confirmed(_)) => {
                self.healed = false;
                self.switched = false;
            }
            // An area cast names no monster: its refusal is the room's, not the target's.
            (Expect::Engaged, Outcome::Refused(Refused::Target))
                if self
                    .area
                    .as_ref()
                    .is_some_and(|a| a.short == action.command) =>
            {
                tracing::info!(spell = %action.command, "area cast refused: none in this room");
                self.area = None;
                self.area_refused = true;
                self.sent = None;
                self.look = true;
            }
            (Expect::Engaged, Outcome::Refused(Refused::Target)) => self.refused(false),
            (Expect::Engaged, Outcome::Refused(Refused::Spell)) => {
                self.spell_refused = true;
                self.area = None;
            }
            // Blind: the attack went nowhere because it cannot see; that says nothing about
            // the monster.
            (Expect::Engaged, Outcome::TimedOut) if self.blind => {
                self.target = None;
                self.stall = Stall::default();
            }
            (Expect::Engaged, Outcome::TimedOut) => {
                if let Some(t) = self.target.take() {
                    let n = self.timeouts.entry(t.clone()).or_default();
                    *n += 1;
                    if *n >= ATTACK_TRIES {
                        tracing::info!(target = %t, "unanswered: skipped in this room");
                        self.skip.insert(t);
                    }
                }
                self.look = true;
            }
            _ => {}
        }
    }
}

/// Whether a fight fought with a spell has had its casts: `max` casts at the monster are set
/// (0 is no limit), the fight is a spell's, `casts` have been made, and the attack that changes
/// it into a weapon fight has not been sent yet.
fn spell_fight_is_over(max: u32, spell_fight: bool, casts: u32, switched: bool) -> bool {
    max > 0 && spell_fight && casts >= max && !switched
}

impl Fight {
    /// What to do now ([`Mode::step`]).
    fn decide(&mut self, v: &View) -> Step {
        // Afraid: the game refuses every attack and cast until the fear wears off.
        if self.afraid_until.is_some_and(|t| v.now < t) {
            return Step::wait("Fight: too afraid to attack, waiting for the fear to pass");
        }
        if v.engaged {
            if let Some(step) = self.heal(v) {
                return step;
            }
            if let Some(step) = self.heal_mates(v) {
                return step;
            }
            if let Some(step) = self.attack_last_now(v) {
                return step;
            }
            if let Some(step) = self.after_backstab(v) {
                return step;
            }
            if let Some(step) = self.area_now(v) {
                return step;
            }
            if let Some(step) = self.weapon_now(v) {
                return step;
            }
            if let Some(step) = self.switch_to_first(v) {
                return step;
            }
            if self.blind {
                return Step::wait("Fight: blind, swinging at what attacks");
            }
            let t = self.target.as_deref().unwrap_or("in combat");
            return Step::wait(format!("Fight: {t}"));
        }
        if self.blind {
            // Blind, it still knows what hits it and what came in: the game takes an attack by
            // name in a room it cannot see when the monster is there (silver-mirror,
            // 2026-11-27: `bash shadow` engaged in a globe of darkness; the one that came back
            // as speech named a shadow already dead). So it attacks what it can name, and
            // looks only when it has nothing to go for (C-133). Blind by a curse ("You are
            // blind.") the same: an attack by name goes in every version of the game, blindness
            // costs only to-hit and defence (Riley, 2026-12-14, blinded by a saracen zealot,
            // killed the one she was on and then only looked while the other hit her) (C-154).
            if self.blind_check || self.choose(v).is_none() {
                // Hit by what it cannot reach: the attacker's name came back as speech that
                // often, so nothing it can name is here, yet it is still being hit. The bot
                // runs; a minute of bolts is not waited out (Rocco and Sasha, 2026-11-27).
                if !self.cornered_told
                    && !self.blind_check
                    && let Some(who) = v.presence.attackers.first()
                    && self
                        .blind_said
                        .get(who)
                        .is_some_and(|&n| n >= BLIND_SAID_TRIES)
                {
                    self.cornered_told = true;
                    self.cornered = Some(who.clone());
                }
                if std::mem::take(&mut self.blind_check) || self.blind_look_due(v) {
                    self.blind_look = Some(v.now);
                    return Step::send(
                        Action::new("look", Expect::RoomSeen),
                        "Fight: blind, looking whether it can see",
                    );
                }
                return Step::wait("Fight: blind, waiting to see again");
            }
        } else if self.look {
            // `look`, not an empty line: an empty line shows the room only in statline FULL
            // modes (`kb/screen-parsing.md`).
            return Step::send(
                Action::new("look", Expect::RoomSeen),
                "Fight: looking for the next",
            );
        } else if self.choose(v).is_none() && self.heal_by(v).is_some() {
            // The party's fight goes on here without the character: a heal, between rounds.
            // Not engaged, so no `*Combat Off*` of ours follows the cast.
            let step = match self.heal(v) {
                Some(step) => Some(step),
                None => self.heal_mates(v),
            };
            if let Some(step) = step {
                self.healed = false;
                return step;
            }
        }
        match self.choose(v) {
            Some(t) => {
                let t = t.to_owned();
                self.target = Some(t.clone());
                self.stall = Stall::default();
                if std::mem::take(&mut self.spell_refused) {
                    self.spell_hold = Some(v.now + SPELL_HOLD);
                }
                if let Some((s, n)) = self.area_open(v) {
                    return self.open_area(&s, n, "Fight", v.now);
                }
                self.gone_for(v, &t);
                if self.cast_target.as_deref() != Some(t.as_str()) {
                    self.casts = 0;
                    self.weapon_only = false;
                    self.cast_target = Some(t.clone());
                }
                // The weapon does nothing to it: the spell, backstab or not (C-136).
                let proof = self.weapon_proof.contains(&t);
                let spell = if self.spell_hold.is_some_and(|t| v.now < t)
                    || (!proof && ((self.backstab && self.sneaking) || self.weapon_only))
                {
                    None
                } else {
                    v.attack_spell()
                };
                self.spell_fight = spell.is_some();
                match spell {
                    // Cast out of combat, the spell engages and auto-combat casts it every
                    // round while the mana lasts (`kb/spells.md`).
                    Some(s) => {
                        let line = format!("{} {}", s.short, self.word(v, &t));
                        self.last_attack = Some((line.clone(), v.now));
                        let why = if proof {
                            format!("Fight: {t} with {} (the weapon has no effect)", s.name)
                        } else {
                            format!("Fight: {t} with {}", s.name)
                        };
                        Step::send(Action::new(line, Expect::Engaged), why)
                    }
                    // Any sneaker may try it: only a backstab weapon or bare hands backstab,
                    // any other weapon strikes a normal blow (`kb/classes/ninja.md`).
                    // Only while believed sneaking: a sneak that failed opens with the attack
                    // command (C-083).
                    None if self.backstab && self.sneaking => {
                        self.opened_bs = true;
                        self.bs_struck = false;
                        Step::send(
                            Action::new(format!("bs {}", self.word(v, &t)), Expect::Engaged),
                            format!("Fight: {t} (backstab)"),
                        )
                    }
                    None => {
                        let line = format!("{} {}", v.attack_command(), self.word(v, &t));
                        self.last_attack = Some((line.clone(), v.now));
                        Step::send(Action::new(line, Expect::Engaged), format!("Fight: {t}"))
                    }
                }
            }
            None => Step::wait("Fight: nothing to fight"),
        }
    }

    /// A fight is going on in the room though the character is out of it (C-136), and a heal
    /// is due: who for (`itself`, or a member's name).
    fn heal_by(&self, v: &View) -> Option<String> {
        v.presence.fight_here()?;
        if self.heal_ready.is_some_and(|t| v.now < t) {
            return None;
        }
        if v.hp.is_some_and(|hp| hp < v.heal_in_combat_below()) && v.heal_spell().is_some() {
            return Some("itself".to_owned());
        }
        match v.party_heal(v.member_heal_in_combat(), v.heal_in_combat_below())? {
            PartyCast::On(_, who) => Some(capitalized(&who)),
            PartyCast::Party(_) => Some("the party".to_owned()),
        }
    }

    /// A heal on the character in a fight, when HP is below the line and a spell and the
    /// mana for one are there. The cast ends auto-combat (`kb/spells.md`); Fight looks and
    /// engages again.
    fn heal(&mut self, v: &View) -> Option<Step> {
        if v.hp? >= v.heal_in_combat_below() || self.heal_ready.is_some_and(|t| v.now < t) {
            return None;
        }
        let spell = v.heal_spell()?;
        self.heal_ready = Some(v.now + HEAL_GAP);
        self.healed = true;
        Some(
            Step::send(
                Action::new(spell.short.clone(), Expect::Prompt),
                format!("Fight: HP {}%, casting {}", v.hp?, spell.name),
            )
            .doing("healing itself"),
        )
    }

    /// Whether a blessing may be cast in this fight now (C-056): no heal is due, its own or a
    /// party member's, and no spell of ours went this round (one general spell a round).
    pub fn may_bless(&self, v: &View) -> bool {
        if self.heal_ready.is_some_and(|t| v.now < t) {
            return false;
        }
        let own =
            v.hp.is_some_and(|hp| hp < v.heal_in_combat_below() && v.heal_spell().is_some());
        let mates = v
            .party_heal(v.member_heal_in_combat(), v.heal_in_combat_below())
            .is_some();
        !own && !mates
    }

    /// A blessing is cast in the fight: the `*Combat Off*` it causes is ours, as after a heal
    /// (the same monster is attacked again at once), and no heal goes this round.
    pub fn cast_mid_fight(&mut self, now: Instant) {
        self.healed = true;
        self.heal_ready = Some(now + HEAL_GAP);
    }

    /// Its own attack names `t`: when `t` is a monster to attack first, that is the going for
    /// it [`Fight::switch_to_first`] would do, so no switch comes on top (C-153). The target
    /// alone does not say so: the party's kill of another monster, or the `*Combat Off*` a
    /// change of attack brings, forgets it while the fight goes on. Penny's `bs master` after
    /// an area fight was followed 10 ms later by a second one, "switching to it".
    fn gone_for(&mut self, v: &View, t: &str) {
        if is_first(&v.atlas.monsters, v.rules, t) {
            self.switched_to = Some(t.to_owned());
        }
    }

    /// A monster to attack first (a boss, by default) is here while the character fights
    /// another: go for it at once, once for each time it comes (C-075). Thrag's wolves came
    /// first on the Thrag run, attacking, and the party fought them with Thrag in the room.
    /// It goes with what a fight on it opens with: the attack spell while there is one to
    /// cast, else the attack command (C-153; the switch was always the weapon's, so a caster
    /// set to cast at a boss hit it with a staff).
    fn switch_to_first(&mut self, v: &View) -> Option<Step> {
        // An area spell hits it too.
        if self.area.is_some() {
            return None;
        }
        if self
            .target
            .as_deref()
            .is_some_and(|t| is_first(&v.atlas.monsters, v.rules, t))
        {
            return None;
        }
        let first = v
            .presence
            .here
            .iter()
            .chain(&v.presence.attackers)
            .map(String::as_str)
            .filter(|n| {
                !self.skip.contains(*n)
                    && !self.weapon_proof.contains(*n)
                    && hostile(&v.atlas.monsters, n, v.presence.hint(n))
            })
            .find(|n| is_first(&v.atlas.monsters, v.rules, n));
        let Some(first) = first else {
            self.switched_to = None;
            return None;
        };
        if self.switched_to.as_deref() == Some(first) {
            return None;
        }
        let first = first.to_owned();
        let from = self.target.replace(first.clone());
        self.switched_to = Some(first.clone());
        self.stall = Stall::default();
        self.switched = false;
        if self.cast_target.as_deref() != Some(first.as_str()) {
            self.casts = 0;
            self.weapon_only = false;
            self.cast_target = Some(first.clone());
        }
        let spell = if self.spell_hold.is_some_and(|h| v.now < h) || self.weapon_only {
            None
        } else {
            v.attack_spell()
        };
        self.spell_fight = spell.is_some();
        let word = self.word(v, &first);
        let (attack, with) = match spell {
            Some(s) => (
                format!("{} {word}", s.short),
                format!(", casting {}", s.name),
            ),
            None => (format!("{} {word}", v.attack_command()), String::new()),
        };
        self.last_attack = Some((attack.clone(), v.now));
        let why = match from {
            Some(from) => format!("Fight: {first} is here: switching from {from}{with}"),
            None => format!("Fight: {first} is here: switching to it{with}"),
        };
        Some(Step::send(Action::new(attack, Expect::Engaged), why))
    }

    /// A heal for another member of the party in the room, or the party heal (C-043); the fight
    /// goes on at once after the cast, as after its own heal.
    fn heal_mates(&mut self, v: &View) -> Option<Step> {
        if self.heal_ready.is_some_and(|t| v.now < t) {
            return None;
        }
        let cast = v.party_heal(v.member_heal_in_combat(), v.heal_in_combat_below())?;
        self.heal_ready = Some(v.now + HEAL_GAP);
        self.healed = true;
        Some(cast_step(&cast, "Fight"))
    }

    /// The spell fight is over: the spell has been cast as often as
    /// `spells.max_casts_per_monster` allows at this monster, or the mana has come down to
    /// `spells.attack_mana_above` (the game casts the spell every round on its own, so the line
    /// checked when the fight opened is not enough). The attack command is sent at it, which
    /// carries on the fight with the weapon.
    /// The backstab's round is over (C-083): auto-combat repeats a backstab only while hidden,
    /// so the fight goes on with the attack command (`bash`, `smash`, `a` …), sent once.
    fn after_backstab(&mut self, v: &View) -> Option<Step> {
        if !(self.opened_bs && self.bs_struck) {
            return None;
        }
        self.opened_bs = false;
        self.bs_struck = false;
        let t = self.target.clone()?;
        let attack = format!("{} {}", v.attack_command(), self.word(v, &t));
        self.last_attack = Some((attack.clone(), v.now));
        Some(Step::send(
            Action::new(attack, Expect::Engaged),
            format!("Fight: backstab done, now {}", v.attack_command()),
        ))
    }

    fn weapon_now(&mut self, v: &View) -> Option<Step> {
        let t = self.target.clone().unwrap_or_else(|| "it".to_owned());
        // The weapon does nothing to it: the spell goes on, casts or no casts (C-136).
        if self.weapon_proof.contains(&t) {
            return None;
        }
        let why = if spell_fight_is_over(v.max_casts(), self.spell_fight, self.casts, self.switched)
        {
            format!("{} casts at {t}", self.casts)
        } else if self.spell_fight && !self.switched && v.attack_mana_short() {
            format!("mana {}%", v.mana_percent().unwrap_or(0))
        } else {
            return None;
        };
        self.switched = true;
        self.weapon_only = true;
        self.spell_fight = false;
        let attack = format!("{} {}", v.attack_command(), self.word(v, &t));
        self.last_attack = Some((attack.clone(), v.now));
        Some(Step::send(
            Action::new(attack, Expect::Engaged),
            format!("Fight: {why}, now the weapon"),
        ))
    }

    /// Attacking last (C-132): a party member engaged after this fight's attack went, so the
    /// attack goes again. The game frees the character's slot in its auto-combat ring and
    /// queues it anew, behind everyone already queued (`kb/combat.md` "How a fight runs"), so
    /// it acts after that member in the round: a meteor swarm then lands only what the monster
    /// has left. Nothing goes again for a line older than the round, for one that came before
    /// the attack, or for a member the party has not got.
    fn attack_last_now(&mut self, v: &View) -> Option<Step> {
        let (who, at) = self.mate_engaged.clone()?;
        let Some(others) = v.party.attack_last() else {
            self.mate_engaged = None;
            return None;
        };
        if !others.iter().any(|n| n.eq_ignore_ascii_case(&who)) {
            self.mate_engaged = None;
            return None;
        }
        let (line, sent) = self.last_attack.clone()?;
        self.mate_engaged = None;
        if sent > at || v.now > at + MATE_ENGAGED_FOR {
            return None;
        }
        self.last_attack = Some((line.clone(), v.now));
        self.restarted = true;
        Some(Step::send(
            Action::new(line, Expect::Engaged),
            format!("Fight: {who} engaged, attacking last"),
        ))
    }

    /// The monsters in the room the area spell would hit, when every one of them is one the
    /// bot would fight (C-105): hostile, not ignored, not skipped. None when the room holds
    /// one it would not (good, neutral, an NPC, ignored), since the spell hits it too.
    fn area_count(&self, v: &View) -> Option<usize> {
        let p = v.presence;
        let fightable = |n: &String| {
            !self.skip.contains(n)
                && hostile(&v.atlas.monsters, n, v.presence.hint(n))
                && v.rules.rule_for(n) != Some(wayfarer_world::MonsterRule::Ignore)
        };
        let others = p.attackers.iter().chain(&p.ignored);
        if !p.here.iter().chain(others).all(fightable) {
            return None;
        }
        Some(p.here.len())
    }

    /// The area spell to cast now and the monsters it would hit: area spells on and paid for,
    /// at least `spells.area_min_monsters` to fight and nothing else in the room, the fight's
    /// area casts not spent, no backstab opening and no hold after a refused spell.
    fn area_open(&self, v: &View) -> Option<(SpellDef, usize)> {
        if self.area_spent
            || self.area_refused
            || (self.backstab && self.sneaking)
            || self.spell_hold.is_some_and(|t| v.now < t)
        {
            return None;
        }
        let n = self.area_count(v).filter(|&n| n >= v.area_min())?;
        Some((v.area_spell()?.clone(), n))
    }

    /// Cast `spell` at the room: out of combat it engages everything there and auto-combat
    /// casts it every round (`kb/aoe-grinding.md` §2).
    fn open_area(&mut self, spell: &SpellDef, n: usize, mode: &str, now: Instant) -> Step {
        self.area = Some(spell.clone());
        self.spell_fight = false;
        self.last_attack = Some((spell.short.clone(), now));
        Step::send(
            Action::new(spell.short.clone(), Expect::Engaged),
            format!("{mode}: {n} monsters, casting {}", spell.name),
        )
    }

    /// In a fight: an area fight that has had its casts (`spells.area_max_casts`), whose mana
    /// came down to `spells.area_mana_above`, or whose room has fewer monsters than the
    /// least or one it would not fight, changes to one monster at a time; a fight of one
    /// monster at a time whose room fills up changes to the area spell.
    fn area_now(&mut self, v: &View) -> Option<Step> {
        if self.switched || self.healed {
            return None;
        }
        let Some(area) = self.area.as_ref().map(|a| a.name.clone()) else {
            let (s, n) = self.area_open(v)?;
            self.switched = true;
            return Some(self.open_area(&s, n, "Fight", v.now));
        };
        let max = v.max_area_casts();
        let why = if max > 0 && self.area_casts >= max {
            self.area_spent = true;
            format!("{} casts of {area}", self.area_casts)
        } else if v.area_mana_short() {
            format!("mana {}%", v.mana_percent().unwrap_or(0))
        } else if self.area_count(v).is_none_or(|n| n < v.area_min()) {
            "too few to cast at".to_owned()
        } else {
            return None;
        };
        self.area = None;
        let t = self.choose(v)?.to_owned();
        self.target = Some(t.clone());
        self.gone_for(v, &t);
        self.stall = Stall::default();
        self.switched = true;
        let proof = self.weapon_proof.contains(&t);
        let spell = if self.spell_hold.is_some_and(|h| v.now < h) || (self.weapon_only && !proof) {
            None
        } else {
            v.attack_spell()
        };
        if self.cast_target.as_deref() != Some(t.as_str()) {
            self.casts = 0;
            self.cast_target = Some(t.clone());
        }
        self.spell_fight = spell.is_some();
        let (line, how) = match spell {
            Some(s) => (format!("{} {}", s.short, self.word(v, &t)), s.name.clone()),
            None => (
                format!("{} {}", v.attack_command(), self.word(v, &t)),
                v.attack_command().to_owned(),
            ),
        };
        self.last_attack = Some((line.clone(), v.now));
        Some(Step::send(
            Action::new(line, Expect::Engaged),
            format!("Fight: {why}, now {t} with {how}"),
        ))
    }

    /// A cast of the character's own as the combat numbers took it (C-159): one of the area
    /// spell auto-combat is casting counts towards its limit.
    pub fn own_cast(&mut self, spell: &str, strike: bool) {
        if self
            .area
            .as_ref()
            .is_some_and(|a| a.name.eq_ignore_ascii_case(spell))
        {
            self.area_casts += 1;
        } else if strike && self.spell_fight {
            // A strike names no caster, so the event alone did not count it (a `SpellCast`
            // does).
            self.casts += 1;
        }
    }

    /// The monster to go for: one to attack first, if one is here; else the party leader's, when
    /// this follower is with it and nothing attacks it (exp is shared only among those fighting the monster that dies,
    /// `kb/grouping.md` §9) and its own rules would fight it; else its own pick.
    fn choose<'a>(&self, v: &View<'a>) -> Option<&'a str> {
        // A monster to attack first (a boss) comes before the leader's target too (C-075).
        let spell = self.spell_ready(v);
        if let Some(own) = self.pick(v.atlas, v.rules, v.presence, spell)
            && is_first(&v.atlas.monsters, v.rules, own)
        {
            return Some(own);
        }
        if v.presence.attackers.is_empty()
            && let Some(lead) = v.party.assist()
            && let Some(name) = v
                .presence
                .here
                .iter()
                .find(|n| n.eq_ignore_ascii_case(lead))
            && target(
                &v.atlas.monsters,
                v.rules,
                std::slice::from_ref(name),
                &[],
                &self.skip,
                &v.presence.colours,
            )
            .is_some()
            && (spell || !self.weapon_proof.contains(name))
        {
            return Some(name);
        }
        self.pick(v.atlas, v.rules, v.presence, spell)
    }

    fn pick<'a>(
        &self,
        atlas: &Atlas,
        rules: &MonsterRules,
        presence: &'a Presence,
        spell: bool,
    ) -> Option<&'a str> {
        // Blind, a name refused as speech that often is not here (C-133). One the weapon does
        // nothing to, with no spell to cast at it (C-136).
        let said: BTreeSet<String> = self
            .blind_said
            .iter()
            .filter(|(_, n)| **n >= BLIND_SAID_TRIES)
            .map(|(name, _)| name.clone())
            .chain(self.weapon_proof.iter().filter(|_| !spell).cloned())
            .collect();
        let skip = if said.is_empty() {
            std::borrow::Cow::Borrowed(&self.skip)
        } else {
            std::borrow::Cow::Owned(self.skip.union(&said).cloned().collect())
        };
        target(
            &atlas.monsters,
            rules,
            &presence.here,
            &presence.attackers,
            &skip,
            &presence.colours,
        )
    }

    /// Blind and hit by a monster whose name the game refuses (C-133), once per blindness: the
    /// bot runs from it.
    pub fn take_cornered(&mut self) -> Option<String> {
        self.cornered.take()
    }

    /// Whether it would take the character with `presence` in the room: a monster it would
    /// attack, or anything attacking.
    pub fn would_fight(&self, atlas: &Atlas, rules: &MonsterRules, presence: &Presence) -> bool {
        !presence.attackers.is_empty() || self.pick(atlas, rules, presence, true).is_some()
    }

    /// The bot's tick: in another room than the skips were made in, they go (a monster
    /// refused here is fought in the next room).
    pub fn in_room(&mut self, room: Option<wayfarer_world::Key>) {
        if room != self.skip_room {
            if !self.skip.is_empty() {
                tracing::info!(skipped = ?self.skip, "left the room: the skips go");
            }
            self.skip.clear();
            self.weapon_proof.clear();
            self.timeouts.clear();
            self.blind_said.clear();
            self.cornered_told = false;
            self.area_refused = false;
            self.skip_room = room;
        }
    }

    /// On a passive Go to (`true`): fight nothing, not even what attacks the character.
    pub fn set_passive(&mut self, passive: bool) {
        self.passive = passive;
    }

    /// Under the flee line with fleeing off (`true`, C-143): fight only what attacks it.
    pub fn set_defend_only(&mut self, defend_only: bool) {
        self.defend_only = defend_only;
    }

    /// The monster it fights or last went for.
    pub fn target(&self) -> Option<&str> {
        self.target.as_deref()
    }

    /// Open the next fight with `bs` (a sneaker, C-048); `sneaking`, it goes before a spell.
    pub fn set_backstab(&mut self, backstab: bool, sneaking: bool) {
        self.backstab = backstab;
        self.sneaking = sneaking;
    }

    /// The game refused the target: leave it alone in this room, and look again. Blind, the
    /// refusal is the blindness, not the monster: nothing is skipped. `no_effect`: the weapon
    /// does nothing to it (C-136), so it is fought with the attack spell if there is one, else
    /// left alone; a second "no effect" leaves it alone. The word the attack went with picks
    /// out the target in the room ([`target_word`]), so the refusal is the target's.
    fn refused(&mut self, no_effect: bool) {
        self.sent = None;
        if let Some(t) = self.target.take()
            && !self.blind
        {
            if no_effect && !self.weapon_proof.contains(&t) {
                tracing::info!(target = %t, "the weapon has no effect: the spell, or skipped");
                self.weapon_proof.insert(t);
            } else {
                tracing::info!(target = %t, "refused: skipped in this room");
                self.skip.insert(t);
            }
        }
        self.look = true;
        self.stall = Stall::default();
    }

    /// One of the character's swings at `at`: counted if it is at the target.
    fn swing(&mut self, at: &str, damaged: bool, glanced: bool, now: Instant) {
        let Some(t) = &self.target else {
            return;
        };
        let (a, b) = (at.to_lowercase(), t.to_lowercase());
        if !(a == b || a.contains(&b) || b.contains(&a)) {
            return;
        }
        if self
            .stall
            .round
            .is_some_and(|r| now >= r.started + ROUND_GAP)
        {
            self.close_round();
        }
        let round = self.stall.round.get_or_insert(Round {
            started: now,
            damaged: false,
            glanced: false,
        });
        round.damaged |= damaged;
        round.glanced |= glanced;
    }

    /// The round is over: count it, and call the stalemate when it is the last one needed.
    fn close_round(&mut self) {
        let Some(round) = self.stall.round.take() else {
            return;
        };
        if round.damaged {
            self.stall = Stall::default();
            return;
        }
        self.stall.rounds += 1;
        self.stall.glanced |= round.glanced;
        if self.stall.rounds >= STALEMATE_ROUNDS && self.stall.glanced {
            let t = self.target.take().expect("swings at a target");
            tracing::info!(target = %t, rounds = self.stall.rounds, "stalemate");
            self.stall = Stall::default();
            // Left alone while it stays in this room; no rule (C-096): the player makes one.
            self.skip.insert(t.clone());
            self.stalemate = Some(t);
        }
    }

    /// The bot's tick: a round whose swings are all in is counted now, not at the next one.
    pub fn settle(&mut self, now: Instant) {
        if self
            .stall
            .round
            .is_some_and(|r| now >= r.started + ROUND_GAP)
        {
            self.close_round();
        }
    }

    /// When the round going on is over, the next look while blind (soonest: an attack may
    /// come meanwhile) or the end of the fear hold, for the clock to wake the bot.
    pub fn wake(&self, now: Instant) -> Option<Instant> {
        let blind = self
            .blind_look
            .filter(|_| self.blind)
            .map(|t| t + BLIND_LOOK_ATTACKED)
            .filter(|&t| t > now);
        self.stall
            .round
            .map(|r| r.started + ROUND_GAP)
            .into_iter()
            .chain(blind)
            .chain(self.afraid_until.filter(|&t| t > now))
            .min()
    }

    /// The monster a stalemate gave up, once.
    pub fn take_stalemate(&mut self) -> Option<String> {
        self.stalemate.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wayfarer_world::{SpellDef, SpellKind};

    #[test]
    fn a_heal_says_whom_it_heals() {
        let mihe = SpellDef::flat("mihe", "minor healing", SpellKind::Heal, 2, 3, 8);
        let step = cast_step(&PartyCast::On(&mihe, "lauren".into()), "Recover");
        assert_eq!(step.doing.as_deref(), Some("healing Lauren"));
        let rain = SpellDef::flat("rain", "healing rain", SpellKind::PartyHeal, 5, 7, 11);
        let step = cast_step(&PartyCast::Party(&rain), "Fight");
        assert_eq!(step.doing.as_deref(), Some("casting healing rain"));
    }

    #[test]
    fn a_spell_fight_is_over_after_the_most_casts_and_only_once() {
        // No limit (0): never.
        assert!(!spell_fight_is_over(0, true, 99, false));
        // Under the limit: not yet; at it: over; the attack sent: not again.
        assert!(!spell_fight_is_over(2, true, 1, false));
        assert!(spell_fight_is_over(2, true, 2, false));
        assert!(spell_fight_is_over(2, true, 5, false));
        assert!(!spell_fight_is_over(2, true, 2, true));
        // A fight fought with the weapon has no casts to count.
        assert!(!spell_fight_is_over(2, false, 9, false));
    }
}
