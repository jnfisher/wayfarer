//! Recover (docs/brain.md "Fight here"): rest when HP is low, out of a room that spawns
//! monsters if a quiet one is near (`kb/pitfalls.md` 20, 24), until HP is back; then walk back
//! to where the bot was started. On a Quicksilver 1.20 server (C-067) it meditates instead of
//! resting when the character has Meditate (it gives HP as rest does and mana five times as
//! fast), and with HP and mana full it starts neither (both end at once there). A monster that attacks wakes it: Fight has the character until
//! that fight is over, then Recover carries on. It does not walk back into a room where a
//! monster to avoid was last seen (`rules.rs`): it waits until that is forgotten.

use std::time::Duration;

use tokio::time::Instant;
use wayfarer_parse::typed::{GameEvent, Rest};
use wayfarer_world::Key;

use crate::executor::{Action, Expect, Outcome};
use crate::modes::{Healed, Mode, Step, View};
use crate::policy::{REST_TRIES, REST_WAIT, RestAt, rest_at};

/// Walks to a quiet room, and walks back, tried before giving up on each (a fight can stop a
/// walk on the way).
const WALKS: u32 = 2;
/// How long Recover leaves healing alone after the game says the mana is short.
const NO_MANA_PAUSE: Duration = Duration::from_secs(30);
/// One general spell goes per 5-s round (`kb/spells.md`).
const HEAL_GAP: Duration = Duration::from_secs(5);

#[derive(Debug, Default)]
pub(crate) struct Recover {
    /// Where the bot was started: Fight happens there. Unknown at `start` when the position
    /// was (a brain just attached): the first room the bot then believes it is in.
    home: Option<Key>,
    /// Took control, and has not finished: rested to [`REST_UNTIL`] and back home.
    active: bool,
    walks_out: u32,
    walks_back: u32,
    /// `rest` sent since the last `(Resting)` prompt.
    rests: u32,
    /// Don't send `rest` before this (too sick, or it would not take).
    wait_until: Option<Instant>,
    /// Resting in a room that spawns after the walks out were stopped has been warned of.
    warned: bool,
    /// When the next heal may go (a round after the last, or after the mana ran short).
    heal_ready: Option<Instant>,
    /// The walk its last step asked for: out to rest (`true`) or back home.
    last_walk: Option<bool>,
    /// Whether the character has Meditate (1.20): `None` until a `meditate` shows. Kept for the
    /// session.
    meditate: Option<bool>,
    /// A `meditate` went and nothing has said it started, or why not.
    meditate_asked: bool,
}

impl Recover {
    pub fn new(home: Option<Key>) -> Recover {
        Recover {
            home,
            ..Recover::default()
        }
    }

    /// Home, if it was not known at `start` and is now: the believed room, unless a walk
    /// out to rest may have left it. Without a home Recover would never walk back.
    pub fn find_home(&mut self, v: &View) -> Option<Key> {
        if self.home.is_some() || v.room.is_none() || (self.active && self.walks_out > 0) {
            return None;
        }
        self.home = v.room;
        self.home
    }

    fn away(&self, v: &View) -> bool {
        self.home.is_some() && v.room != self.home
    }

    /// Poison neither starts a rest nor holds one: it lasts until a cure or death, resting
    /// does not end it, and its few HP a tick count against the HP lines like any other
    /// damage (John, 2026-10-26: Penny rested at full HP for good after a forest spider's bite).
    fn low(v: &View) -> bool {
        v.hp.is_some_and(|hp| hp < v.rest_below()) || v.mana_low()
    }

    fn rested(v: &View) -> bool {
        !v.hp.is_some_and(|hp| hp < v.rest_until()) && v.mana_restored()
    }

    /// A heal on the character, between fights: while HP is below the rest line, a heal
    /// spell and its mana are there, and not too many have gone. Resting waits for it.
    fn heal(&mut self, v: &View) -> Option<Step> {
        let below = v.own_heal_below();
        if below == 0 || v.hp? >= below {
            return None;
        }
        let spell = v.heal_spell()?;
        if !v.heal_pays(spell, Healed::Me) {
            return None;
        }
        // Between casts it rests (a cast ends a rest; the next prompt without `(Resting)` has
        // it rest again).
        if self.heal_ready.is_some_and(|t| v.now < t) {
            return None;
        }
        self.heal_ready = Some(v.now + HEAL_GAP);
        Some(
            Step::send(
                Action::new(spell.short.clone(), Expect::Prompt),
                format!("Recover: HP {}%, casting {}", v.hp?, spell.name),
            )
            .doing("healing itself"),
        )
    }

    fn done(&mut self) {
        let (home, meditate) = (self.home, self.meditate);
        *self = Recover::new(home);
        self.meditate = meditate;
    }

    /// Whether the character has Meditate, as far as it has found out.
    pub fn meditates(&self) -> Option<bool> {
        self.meditate
    }

    /// HP full, and mana full or none (1.20: a rest or a meditation ends at once then).
    fn full(v: &View) -> bool {
        v.hp_points.is_some_and(|(hp, max)| hp >= max)
            && v.mana.is_none_or(|(mana, max)| max <= 0 || mana >= max)
    }
}

impl Recover {
    /// A party member in the room is hurt and a heal is ready (C-043), between fights: with
    /// something to fight here the heals are Fight's, and taking control would only cast
    /// again in the round Fight just cast in.
    fn heal_due(&self, v: &View) -> bool {
        self.heal_ready.is_none_or(|t| v.now >= t)
            && crate::policy::quiet(
                &v.atlas.monsters,
                v.rules,
                &v.presence.here,
                &v.presence.colours,
            )
            && v.rest_party_heal().is_some()
    }

    /// Whether a blessing may go ahead of a rest: not before a heal for the party, nor while
    /// the character itself is under its rest line (it rests first). A cast ends the rest;
    /// Recover rests again after it.
    pub fn yields_to_bless(&self, v: &View) -> bool {
        !self.heal_due(v) && !Self::low(v)
    }

    /// Rested, and walking home.
    pub fn walking_home(&self) -> bool {
        self.active && self.last_walk == Some(false)
    }

    /// A rest under way, or the walk to one: took control and not rested yet. The walk home
    /// after it is not.
    pub fn resting(&self, v: &View) -> bool {
        self.active && !Self::rested(v)
    }
}

impl Mode for Recover {
    fn wants(&self, v: &View) -> Option<String> {
        // A fight comes first: Fight takes the character while engaged or attacked. An ignored
        // monster's blows end a rest, so none starts under them: the bot keeps going (C-073).
        if v.engaged || !v.presence.attackers.is_empty() || !v.presence.ignored.is_empty() {
            return None;
        }
        if self.heal_due(v) {
            return Some("healing the party".to_owned());
        }
        // Every member of a resting party rests with it (C-042, C-045).
        if let Some(why) = v.party.party_rest()
            && !Self::low(v)
        {
            return Some(why.to_owned());
        }
        if Self::low(v) {
            return Some(match v.hp {
                Some(hp) if hp < v.rest_below() => format!("HP {hp}%"),
                _ => format!("mana {}%", v.mana_percent().unwrap_or(0)),
            });
        }
        let back = self.away(v) && self.walks_back < WALKS && self.shunned(v).is_none();
        if self.active && (!Self::rested(v) || back) {
            return Some("not finished".to_owned());
        }
        None
    }

    fn step(&mut self, v: &View) -> Step {
        // Between rests, a heal for a hurt member of the party: it shortens a party rest, or
        // a member's own.
        if self.heal_due(v)
            && let Some((cast, why)) = v.rest_party_heal()
        {
            self.heal_ready = Some(v.now + HEAL_GAP);
            let mut step = crate::fight::cast_step(&cast, "Recover");
            step.narration.push_str(why);
            return step;
        }
        if self.walks_back > 0 && !Self::rested(v) {
            // Low again after giving up the walk home: a new rest, from here.
            self.done();
        }
        self.active = true;
        let here = v.room_name(v.room);
        // Over its own lines in a party rest but not full, it rests or meditates with the party
        // rather than stand by (C-146; Penny stood at 145 mana while Lexi meditated): the rest
        // below sends it. Full, resting already, or with a fight here, it waits.
        let top_up = v.party.party_rest().is_some()
            && !v.resting
            && !Self::full(v)
            && v.presence.fight_here().is_none();
        if Self::rested(v) && !top_up {
            // Rested itself, the leader holds the party where the quiet-room rule allows until
            // everyone is (the coordinator lifts it); then it walks back home as after any rest.
            if let Some(why) = v.party.party_rest() {
                if self.walks_out < WALKS
                    && v.party.following().is_none()
                    && let RestAt::Walk(quiet) = rest_at(
                        v.atlas,
                        v.room,
                        v.certain,
                        v.traveller,
                        v.settings.bool("health.rest_quiet_room") && !v.boss,
                    )
                {
                    self.walks_out += 1;
                    self.last_walk = Some(true);
                    return Step::walk(
                        quiet,
                        format!(
                            "Recover: walking the party to {} to rest ({here} spawns)",
                            v.room_name(Some(quiet))
                        ),
                    );
                }
                return Step::wait(format!("Recover: {why}")).doing("waiting for the party");
            }
            if let Some((home, name)) = self.shunned(v) {
                // Still active: it walks back once the sighting is forgotten.
                return Step::wait(format!(
                    "Recover: rested; not walking back to {}: {name} was last seen there",
                    v.room_name(Some(home))
                ));
            }
            // A follower rests where the leader is and goes where it goes.
            if self.away(v) && self.walks_back < WALKS && v.party.following().is_none() {
                self.walks_back += 1;
                self.last_walk = Some(false);
                let home = self.home.expect("away from home");
                return Step::walk(
                    home,
                    format!(
                        "Recover: rested; walking back to {}",
                        v.room_name(Some(home))
                    ),
                );
            }
            self.done();
            return Step::wait(format!("Recover: rested in {here}"));
        }
        if let Some(step) = self.heal(v) {
            return step;
        }
        if v.resting {
            self.rests = 0;
            return Step::wait(format!("Recover: resting to {}% in {here}", v.rest_until()));
        }
        // A fight is going on here, the party's or anyone's, though nothing attacks the
        // character: no rest starts, nor a walk away to one, until it is over (C-136; Rocco lay
        // down to rest in the Volcanic Chamber with four dragons burning his party).
        if let Some(m) = v.presence.fight_here() {
            return Step::wait(format!("Recover: not resting while {m} fights here"));
        }
        // Every walk out was stopped on the way (a fight) and a quiet room is still near:
        // resting here goes against the quiet-room rule (`kb/pitfalls.md` 20, 24). Said once.
        let against_the_rule = self.walks_out >= WALKS
            && !self.warned
            && matches!(
                rest_at(
                    v.atlas,
                    v.room,
                    v.certain,
                    v.traveller,
                    v.settings.bool("health.rest_quiet_room") && !v.boss
                ),
                RestAt::Walk(_)
            );
        if self.walks_out < WALKS && v.party.following().is_none() {
            match rest_at(
                v.atlas,
                v.room,
                v.certain,
                v.traveller,
                v.settings.bool("health.rest_quiet_room") && !v.boss,
            ) {
                RestAt::Walk(quiet) => {
                    self.walks_out += 1;
                    self.last_walk = Some(true);
                    return Step::walk(
                        quiet,
                        format!(
                            "Recover: walking to {} to rest ({here} spawns)",
                            v.room_name(Some(quiet))
                        ),
                    );
                }
                RestAt::HereAnyway => {
                    // Asked once: a later step rests here without asking again.
                    self.walks_out = WALKS;
                }
                RestAt::Here => {}
            }
        }
        if self.wait_until.is_some_and(|t| v.now < t) {
            return Step::wait(format!("Recover: can't rest in {here}; waiting"));
        }
        if self.rests >= REST_TRIES {
            self.rests = 0;
            self.wait_until = Some(v.now + REST_WAIT);
            return Step::wait(format!("Recover: can't rest in {here}; waiting"));
        }
        // 1.20: at full HP and mana a rest ends at once and meditate is refused, so a party
        // rest is waited out instead of sent again and again.
        if v.qs120 && Self::full(v) {
            return Step::wait(format!("Recover: full; waiting in {here}"))
                .doing("waiting for the party");
        }
        self.rests += 1;
        // 1.20: Meditate gives rest's HP and five times the standing mana (rest three): a
        // character with it meditates whatever is missing; until one has shown, it is tried.
        let word = if v.qs120 && self.meditate != Some(false) {
            self.meditate_asked = true;
            "meditate"
        } else {
            "rest"
        };
        let rest = Action::new(word, Expect::Prompt);
        if against_the_rule {
            self.warned = true;
            return Step::send(
                rest,
                format!(
                    "Recover: resting in {here} though it spawns: {WALKS} walks to a quiet \
                     room were stopped"
                ),
            )
            .warning();
        }
        let doing = if word == "meditate" {
            "meditating"
        } else {
            "resting"
        };
        let why = if v.party.party_rest().is_some() && !Self::low(v) {
            format!("Recover: {doing} with the party")
        } else {
            format!("Recover: {doing} to {}% in {here}", v.rest_until())
        };
        Step::send(rest, why)
    }

    fn on_event(&mut self, ev: &GameEvent, now: Instant) {
        match ev {
            // Out of mana: no more heals for a while; the rest brings it back.
            GameEvent::NoMana => self.heal_ready = Some(now + NO_MANA_PAUSE),
            GameEvent::TooSick => {
                self.rests = 0;
                self.wait_until = Some(now + REST_WAIT);
                self.meditate_asked = false;
            }
            GameEvent::Resting { meditating: true } => {
                self.rests = 0;
                self.meditate = Some(true);
                self.meditate_asked = false;
            }
            // `Meditation will not help at this time.`: the character has it; on 1.20 both bars
            // are full.
            GameEvent::Other(e) if e.name == "meditate_useless" => {
                self.meditate = Some(true);
                self.meditate_asked = false;
            }
            GameEvent::Prompt {
                resting: Some(Rest::Resting | Rest::Meditating),
                ..
            }
            | GameEvent::Resting { .. } => self.rests = 0,
            _ => {}
        }
    }

    fn outcome(&mut self, action: &Action, _outcome: Outcome) {
        // A `meditate` that came to its prompt with nothing said: a character without the
        // ability gets no answer at all. It rests from now on. One that has meditated has the
        // ability: a prompt that seemed to answer it was a stray one (C-139).
        if action.command == "meditate"
            && std::mem::take(&mut self.meditate_asked)
            && self.meditate.is_none()
        {
            tracing::info!("no answer to meditate: the character rests instead");
            self.meditate = Some(false);
        }
    }
}

impl Recover {
    /// Flee is over: rest to [`REST_UNTIL`] where it got to and walk back home, whatever the
    /// HP (a flee line above [`REST_BELOW`] leaves HP above it).
    pub fn after_flee(&mut self) {
        self.active = true;
    }

    /// The walk its last step asked for did not go (the bot sneaks first, C-048): it is not
    /// counted against [`WALKS`].
    pub fn walk_deferred(&mut self) {
        match self.last_walk.take() {
            Some(true) => self.walks_out = self.walks_out.saturating_sub(1),
            Some(false) => self.walks_back = self.walks_back.saturating_sub(1),
            None => {}
        }
    }

    /// Still recovering (it has not finished since it took control).
    pub fn busy(&self) -> bool {
        self.active
    }

    /// Rested, but away from home after [`WALKS`] walks back that did not get there: it
    /// waits where it is.
    pub fn stranded(&self, v: &View) -> bool {
        self.active && Self::rested(v) && self.away(v) && self.walks_back >= WALKS
    }

    /// Rested and away from home, and home is where a monster to avoid was last seen: the
    /// home and the monster.
    pub fn shunned<'a>(&self, v: &'a View) -> Option<(Key, &'a str)> {
        let home = self.home.filter(|_| self.active && self.away(v))?;
        v.shunned(home).map(|name| (home, name))
    }

    /// When a wait ends, for the clock to wake the bot.
    pub fn wake(&self, now: Instant) -> Option<Instant> {
        self.wait_until
            .into_iter()
            .chain(self.heal_ready.filter(|&t| t > now))
            .min()
    }

    /// Where the bot plays from, once known.
    pub fn home(&self) -> Option<Key> {
        self.home
    }

    /// Play from `home` from now on (Task mode: the stop it is at or walking to).
    pub fn set_home(&mut self, home: Key) {
        self.home = Some(home);
    }
}
