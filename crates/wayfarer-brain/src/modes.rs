//! The bot (docs/brain.md "Fight here", "Running a loop", docs/plan/03-engine.md sections 4 and
//! 5): running, paused or stopped, and the mode stack, highest first: Flee, Recover, Fight, Task
//! (with a loop to run), Idle. On every tick
//! the highest mode that wants control gets it and says what to do next; the session sends its
//! action through the executor (one in flight) or its walk through the walker, and hands the
//! outcome back. Every change of what it is doing is narrated. The monster rules (`rules.rs`)
//! are a policy input the modes read from the [`View`], not a mode.

use std::collections::{BTreeMap, BTreeSet};

use tokio::time::Instant;
use wayfarer_parse::helpers::NameColour;
use wayfarer_parse::typed::GameEvent;
use wayfarer_proto::{BotMode, BotState};
use wayfarer_store::BotRecord;
use wayfarer_world::{Key, LockState, MonsterRules, SpellDef, Traveller};

use crate::brain::Atlas;
use crate::executor::{Action, Expect, Outcome};
use crate::fight::Fight;
use crate::flee::Flee;
use crate::journey::Journey;
use crate::loot::Loot;
use crate::policy;
use crate::recover::Recover;
use crate::rules::Sightings;
use crate::spellcraft::{Hurt, PartyCast, Spellbook};
use crate::task::Task;
use crate::walker::Say;

/// How long a bot waits after a move refused because the character could not move (knocked
/// flat, held, stunned) before it walks again (C-083): about a round.
pub const HELD_PAUSE: std::time::Duration = std::time::Duration::from_secs(4);

/// Who is in the room, as the game has shown it: the monsters and players of the last `Also
/// here:`, with the arrivals, departures and deaths since; and those that attacked the
/// character since. A player is an attacker only once a PvP line says so (`pvp`).
#[derive(Debug, Default, Clone)]
pub(crate) struct Presence {
    pub here: Vec<String>,
    /// What the colour of each monster's name in the last `Also here:` said of its alignment
    /// (C-129), by the name in lower case; a name the view did not colour is absent.
    pub colours: BTreeMap<String, NameColour>,
    pub attackers: Vec<String>,
    /// Attackers the monster rules ignore, set aside by [`Presence::heeded`] for the modes;
    /// always empty in the session's own presence.
    pub ignored: Vec<String>,
    /// Monsters here seen fighting someone (`The young red dragon rips Lexi`, `Riley moves to
    /// attack adult red dragon`), whoever they fight: a fight is going on in the room while
    /// one of them is still here (C-136).
    fighting: Vec<String>,
    /// The players of the last `Also here:`.
    players: Vec<String>,
    /// Players a PvP line showed attacking the character.
    pvp: Vec<String>,
    /// The room being shown: its `Also here:` monsters and players until its exits come.
    shown: Option<(Vec<String>, Vec<String>)>,
    /// The coins on the floor as the last room view showed them, by the game's name for them
    /// (`gold crowns`), until they are picked up or the view changes.
    pub floor: std::collections::BTreeMap<String, u64>,
    /// The other things on the floor, as the last room view showed them.
    pub floor_items: Vec<wayfarer_parse::helpers::Carried>,
}

impl Presence {
    /// What the last room view's colour of `name` said of its alignment (C-129), if it was
    /// shown there.
    pub fn hint(&self, name: &str) -> Option<NameColour> {
        self.colours.get(&name.to_lowercase()).copied()
    }

    /// The players of the last `Also here:`, in its order.
    pub fn players(&self) -> &[String] {
        &self.players
    }

    /// The player `name` (its first name, as `Also here:` gives it) is in the room.
    pub fn sees_player(&self, name: &str) -> bool {
        let first = name.split_whitespace().next().unwrap_or(name);
        self.players.iter().any(|p| {
            p.split_whitespace()
                .next()
                .is_some_and(|q| q.eq_ignore_ascii_case(first))
        })
    }

    /// A move went to a room it could not see (dark, blind): what was in the room it left is
    /// not here (C-108). Who attacks may have followed; they say so with their next blow.
    pub fn moved_unseen(&mut self) {
        self.shown = None;
        self.here.clear();
        self.fighting.clear();
        self.colours.clear();
        self.players.clear();
        self.floor.clear();
        self.floor_items.clear();
    }

    /// Out of the realm (the line dropped, or logged off): nothing is attacking any more.
    pub fn left_the_realm(&mut self) {
        self.attackers.clear();
        self.pvp.clear();
    }

    pub fn event(&mut self, atlas: &Atlas, ev: &GameEvent) {
        match ev {
            GameEvent::RoomTitle { .. } => {
                self.shown = Some(Default::default());
                self.floor.clear();
                self.floor_items.clear();
            }
            GameEvent::RoomItems { coins, items, .. } => {
                self.floor.clone_from(coins);
                self.floor_items.clone_from(items);
            }
            GameEvent::ItemTaken { item } => {
                let item = item.to_lowercase();
                if let Some(i) = self
                    .floor_items
                    .iter()
                    .position(|c| c.name.to_lowercase() == item)
                {
                    if self.floor_items[i].count > 1 {
                        self.floor_items[i].count -= 1;
                    } else {
                        self.floor_items.remove(i);
                    }
                }
            }
            // Taken, or the game would not give it: not on the floor for the bot's purposes
            // (a pickup that took only part is not asked for the rest again).
            GameEvent::CoinsPicked { coin, .. } => {
                let word = crate::loot::coin_word(coin).to_owned();
                self.floor
                    .retain(|name, _| crate::loot::coin_word(name) != word);
            }
            GameEvent::AlsoHere {
                monsters,
                players,
                colours,
            } => {
                // What each name's colour says of its alignment (C-129), for `hostile`.
                self.colours = monsters
                    .iter()
                    .zip(colours)
                    .filter_map(|(n, c)| c.map(|c| (n.to_lowercase(), c)))
                    .collect();
                // A one-word, capitalised name reads as a player's; a monster's name (`Thrag`)
                // is a monster's.
                let (named, players): (Vec<String>, Vec<String>) = players
                    .iter()
                    .cloned()
                    .partition(|p| !atlas.monsters.by_name(p).is_empty());
                let monsters = [monsters.as_slice(), &named].concat();
                match &mut self.shown {
                    Some(shown) => *shown = (monsters, players),
                    None => {
                        self.here = monsters;
                        self.players = players;
                    }
                }
            }
            GameEvent::RoomExits { .. } | GameEvent::RoomDark | GameEvent::Prompt { .. } => {
                if let Some((here, players)) = self.shown.take() {
                    self.here = here;
                    self.players = players;
                    // A new room, or this one shown again: who attacked is here or gone.
                    let (here, players) = (&self.here, &self.players);
                    self.pvp.retain(|p| players.contains(p));
                    let pvp = &self.pvp;
                    self.attackers
                        .retain(|a| here.contains(a) || pvp.contains(a));
                    self.fighting.retain(|f| here.contains(f));
                }
            }
            // A player's blow can read like a monster's: not an attack without a PvP line.
            GameEvent::AttackedBy { name, .. }
                if self.is_player(atlas, name) && !self.pvp.contains(name) => {}
            GameEvent::MonsterArrives { name } => self.here.push(name.clone()),
            GameEvent::MonsterLeaves { name } => {
                remove_first(&mut self.here, |n| n == name);
                remove_first(&mut self.attackers, |n| n == name);
            }
            GameEvent::AttackedBy { name, .. } if !self.attackers.contains(name) => {
                self.attackers.push(name.clone());
            }
            GameEvent::MonsterDeath { monsters } => {
                let dead = |n: &String| policy::is_one_of(&atlas.monsters, n, monsters);
                // Who died is the one attacking, if one of them fits.
                if let Some(i) = self.attackers.iter().position(dead) {
                    let name = self.attackers.remove(i);
                    remove_first(&mut self.here, |n| *n == name);
                } else {
                    remove_first(&mut self.here, dead);
                }
            }
            GameEvent::YouKilled => {
                self.here.clear();
                self.attackers.clear();
            }
            // A fight in the room the character is not in: a monster the room view never
            // showed (it came in by a text the parser missed, or before the last look) is here
            // all the same (C-090).
            GameEvent::Intercept { monster, .. } => self.seen_fighting(atlas, monster),
            // A monster's spell that hurt the character (`Nanati sorceress fires a sunbolt at
            // you for 73 damage!`) is its attack (C-133): a caster that never claws was no
            // attacker before, and in the dark nothing else names it.
            GameEvent::Other(e)
                if e.name == "spell_cast_on_you" && e.text("dmg").is_some_and(|d| d != "0") =>
            {
                if let Some(name) = e.text("caster").and_then(|c| attacker_name(atlas, c))
                    && !self.is_player(atlas, &name)
                {
                    if !self.attackers.iter().any(|a| a.eq_ignore_ascii_case(&name)) {
                        self.attackers.push(name.clone());
                    }
                    self.seen_fighting(atlas, &name);
                }
            }
            GameEvent::Other(e) => {
                let field = match e.name.as_str() {
                    "mon_hits_other" | "mon_miss_other" => "mon",
                    "spell_cast_room" => "caster",
                    "attacks_other" | "other_hits" | "other_miss" => "target",
                    _ => return,
                };
                if let Some(name) = e.text(field) {
                    self.seen_fighting(atlas, name);
                }
            }
            _ => {}
        }
    }

    /// A monster seen fighting in the room (`The ice golem pounds Rocco`, `Rocco moves to
    /// attack ice golem`): here, if no monster here is already called that.
    fn seen_fighting(&mut self, atlas: &Atlas, name: &str) {
        let name = monster_named(name);
        if name.is_empty() || atlas.monsters.by_name(name).is_empty() || self.is_player(atlas, name)
        {
            return;
        }
        let known = |n: &String| {
            n.eq_ignore_ascii_case(name)
                || policy::is_one_of(&atlas.monsters, n, &[name.to_owned()])
        };
        let here = match self.here.iter().find(|n| known(n)) {
            Some(n) => n.clone(),
            None => {
                self.here.push(name.to_owned());
                name.to_owned()
            }
        };
        if !self.fighting.contains(&here) {
            self.fighting.push(here);
        }
    }

    /// A monster here that was seen fighting (C-136): the party, or anyone, is in a fight in
    /// this room though nothing attacks the character. None once they have all died or gone.
    pub fn fight_here(&self) -> Option<&str> {
        self.fighting
            .iter()
            .find(|f| self.here.contains(f))
            .map(String::as_str)
    }
}

/// A monster's name as a line gives it, without its article: `The ice golem` is the ice golem.
fn monster_named(name: &str) -> &str {
    let name = name.trim();
    ["The ", "the ", "An ", "an ", "A ", "a "]
        .iter()
        .find_map(|a| name.strip_prefix(a))
        .unwrap_or(name)
}

/// A monster's name as a spell line opens with it (`Nanati shadow fires a darkbolt at you`):
/// the game capitalises it there, the monsters' names do not, so it is given as the names have
/// it; `None` for a name no monster has (a player's).
fn attacker_name(atlas: &Atlas, raw: &str) -> Option<String> {
    let name = monster_named(raw);
    let known = atlas.monsters.by_name(name);
    if known.is_empty() {
        return None;
    }
    if known.iter().any(|m| m.name == name) {
        return Some(name.to_owned());
    }
    let mut chars = name.chars();
    let first = chars.next()?;
    Some(first.to_lowercase().chain(chars).collect())
}

impl Presence {
    /// The room as the modes see it (C-073): an attacker the rules ignore is not an attacker.
    /// Nothing fights it back, waits on it or ends a walk for it: the bot keeps going. It is
    /// moved to `ignored`, which Flee still counts under the flee line.
    pub fn heeded(&self, rules: &MonsterRules) -> std::borrow::Cow<'_, Presence> {
        let ignored = |a: &String| rules.rule_for(a) == Some(wayfarer_world::MonsterRule::Ignore);
        if !self.attackers.iter().any(ignored) {
            return std::borrow::Cow::Borrowed(self);
        }
        let mut p = self.clone();
        let (ignored, fought): (Vec<String>, Vec<String>) =
            p.attackers.drain(..).partition(|a| ignored(a));
        p.attackers = fought;
        p.ignored = ignored;
        std::borrow::Cow::Owned(p)
    }

    /// Who a monster's death text (`monsters`: every monster that dies with it) is about: the
    /// one attacking the character, if one of them fits, else the first here that does. Many
    /// monsters share a death text, so its list alone does not say.
    pub fn dead(&self, atlas: &Atlas, monsters: &[String]) -> Option<String> {
        let dead = |n: &&String| policy::is_one_of(&atlas.monsters, n, monsters);
        self.attackers
            .iter()
            .find(dead)
            .or_else(|| self.here.iter().find(dead))
            .cloned()
    }

    /// A PvP line showed `who` attacking the character (`attacks_you` from a player, or
    /// `pvp_attacked` naming the character).
    pub fn pvp(&mut self, who: &str) {
        if !self.pvp.iter().any(|p| p == who) {
            self.pvp.push(who.to_owned());
        }
    }

    /// Whether `name` is a player's: one listed as a player in the room (or that name and
    /// more: a blow's pattern can take the verb in, `Bob swings`), or a single capitalised
    /// word no monster is called; never a monster's name.
    pub fn is_player(&self, atlas: &Atlas, name: &str) -> bool {
        let listed = |p: &String| {
            name.strip_prefix(p.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
        };
        let looks = self.players.iter().any(listed)
            || (!name.contains(' ') && name.starts_with(|c: char| c.is_ascii_uppercase()));
        looks && atlas.monsters.by_name(name).is_empty()
    }
}

/// The game's line an event came from, for the texts only the world's data knows (a spell's
/// wear-off line): a line nothing recognised, or one a generated pattern did.
pub(crate) fn line_of(ev: &GameEvent) -> Option<&str> {
    match ev {
        GameEvent::Unknown { line } => Some(line),
        GameEvent::Other(e) => Some(&e.line),
        _ => None,
    }
}

fn remove_first(v: &mut Vec<String>, f: impl FnMut(&String) -> bool) {
    if let Some(i) = v.iter().position(f) {
        v.remove(i);
    }
}

/// What the modes see.
pub(crate) struct View<'a> {
    pub atlas: &'a Atlas,
    pub now: Instant,
    /// HP in per cent of the maximum, when both are known.
    pub hp: Option<i32>,
    /// In combat, or not known to be out of it.
    pub engaged: bool,
    pub resting: bool,
    /// The believed room, and whether the belief is sure of it.
    pub room: Option<Key>,
    pub certain: bool,
    /// Every room the belief holds (one when it is sure).
    pub rooms: &'a BTreeSet<Key>,
    /// Lost in the dark (C-128): a move was refused where it cannot see, the belief was given
    /// up, and no walk starts until the game shows a room.
    pub lost: bool,
    pub traveller: &'a Traveller,
    /// The doors as the game showed them this session.
    pub doors: &'a BTreeMap<(Key, u8), LockState>,
    pub presence: &'a Presence,
    /// What the character is in a party (`party.rs`).
    pub party: &'a crate::party::PartyRole,
    /// The monster rules.
    pub rules: &'a MonsterRules,
    /// Where the monsters to avoid were last seen.
    pub sightings: &'a Sightings,
    /// The session's settings.
    pub settings: &'a wayfarer_settings::Settings,
    /// Mana now and at most, and the character's level; the attack and heal spells it knows.
    pub mana: Option<(i64, i64)>,
    pub hp_missing: Option<i64>,
    /// HP now and at most, in points.
    pub hp_points: Option<(i64, i64)>,
    pub level: i64,
    pub book: &'a Spellbook,
    /// The attack spell the player chose (C-099), by short name; None is auto.
    pub attack_choice: Option<&'a str>,
    /// The area spell the player chose (C-105), by short name; None is auto.
    pub area_choice: Option<&'a str>,
    /// Boss fight mode (C-100): no flee, no walk, no blessing; its own casts limit, no mana
    /// floor for attack spells.
    pub boss: bool,
    /// What the character carries, in weight units now and at most (`i`'s `Encumbrance:`),
    /// and the coins it holds.
    pub load: Option<(u64, u64)>,
    pub coins: &'a [wayfarer_proto::CoinCount],
    /// What the last `i` showed it carrying and wearing, with what it took since.
    pub items: &'a [wayfarer_parse::helpers::Carried],
    /// The keys on its key ring, one entry a copy.
    pub keys: &'a [String],
    /// The items the player listed for it to collect (C-102): the game's name and how many
    /// to keep carried.
    pub collect: &'a [(String, u32)],
    /// How fast it gets HP and mana back (C-045).
    pub regen: crate::regen::Regen,
    /// The server is known to play Quicksilver 1.20 (docs/brain.md "Rule sets").
    pub qs120: bool,
}

/// Who a heal reaches, for [`View::heal_pays`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Healed<'a> {
    Me,
    /// A party member, by the name a heal is cast at.
    Mate(&'a str),
    /// The whole party in the room, the caster too.
    All,
}

impl View<'_> {
    /// Whether the settings want this coin picked up (`cash.silver`, ...).
    pub fn wants_coin(&self, word: &str) -> bool {
        match word {
            "silver" | "gold" | "platinum" | "runic" => self.settings.bool(&format!("cash.{word}")),
            _ => false,
        }
    }

    /// How many coins of this kind the character holds.
    pub fn carried(&self, word: &str) -> u64 {
        self.coins
            .iter()
            .find(|c| crate::loot::coin_word(&c.coin) == word)
            .map_or(0, |c| c.count)
    }

    /// How many of the item `name` the character carries, not counting the ones it wears or
    /// holds (C-102).
    pub fn items_carried(&self, name: &str) -> u32 {
        let items: u32 = self
            .items
            .iter()
            .filter(|c| c.slot.is_none() && c.name.eq_ignore_ascii_case(name))
            .map(|c| c.count)
            .sum();
        // A key is on the key ring, not among the items `i` lists.
        let keys = self
            .keys
            .iter()
            .filter(|k| k.eq_ignore_ascii_case(name))
            .count();
        items + u32::try_from(keys).unwrap_or(u32::MAX)
    }

    /// The command word that starts a fight (`combat.attack_command`).
    pub fn attack_command(&self) -> &'static str {
        self.settings.choice("combat.attack_command")
    }

    /// Rooms Flee runs through while followed (`health.flee_rooms`).
    pub fn flee_rooms(&self) -> u32 {
        u32::try_from(self.settings.int("health.flee_rooms")).unwrap_or(crate::policy::FLEE_HOPS)
    }

    /// Cast a heal while recovering below this per cent HP (`spells.heal_resting_below_hp`,
    /// 0 is off).
    pub fn rest_heal_below(&self) -> i32 {
        self.setting("spells.heal_resting_below_hp", 60)
    }

    /// The most attack casts at one monster before the weapon takes over (0: no limit).
    /// In boss fight mode, `spells.boss_max_casts_per_monster` (C-100).
    pub fn max_casts(&self) -> u32 {
        let key = if self.boss {
            "spells.boss_max_casts_per_monster"
        } else {
            "spells.max_casts_per_monster"
        };
        u32::try_from(self.settings.int(key)).unwrap_or(0)
    }

    /// Mana in per cent of the maximum, when both are known.
    pub fn mana_percent(&self) -> Option<i32> {
        self.mana
            .filter(|&(_, max)| max > 0)
            .map(|(m, max)| i32::try_from(m * 100 / max).unwrap_or(100))
    }

    pub fn casts_attacks(&self) -> bool {
        self.book.has_attack() && self.settings.choice("spells.attack") == "auto"
    }

    pub fn casts_heals(&self) -> bool {
        self.book.has_heal() && self.settings.choice("spells.heal") == "auto"
    }

    /// The attack spell for the next fight, if the mana allows one.
    pub fn attack_spell(&self) -> Option<&SpellDef> {
        let (mana, _) = self.mana?;
        self.mana_percent()?;
        if !self.casts_attacks() || self.attack_mana_short() {
            return None;
        }
        // The player's choice while the character knows it; short of mana for it, the weapon.
        if let Some(short) = self.attack_choice
            && let Ok(chosen) = self.book.chosen_attack(short, mana)
        {
            return chosen;
        }
        self.book.attack(self.level, mana)
    }

    /// The area spell to open a fight with now, if one is on (`spells.area`), the mana is
    /// above `spells.area_mana_above` (not in boss fight mode) and pays for it: the player's
    /// choice while the character knows it, else the strongest (C-105).
    pub fn area_spell(&self) -> Option<&SpellDef> {
        let (mana, _) = self.mana?;
        self.mana_percent()?;
        if !self.book.has_area()
            || self.settings.choice("spells.area") != "auto"
            || self.area_mana_short()
        {
            return None;
        }
        if let Some(short) = self.area_choice
            && let Ok(chosen) = self.book.chosen_area(short, mana)
        {
            return chosen;
        }
        self.book.area(self.level, mana)
    }

    /// Mana at or below `spells.area_mana_above` per cent; never in boss fight mode.
    pub fn area_mana_short(&self) -> bool {
        !self.boss
            && self
                .mana_percent()
                .is_some_and(|m| m <= self.setting("spells.area_mana_above", 30))
    }

    /// The fewest monsters to fight in the room for an area spell (`spells.area_min_monsters`).
    pub fn area_min(&self) -> usize {
        usize::try_from(self.setting("spells.area_min_monsters", 3)).unwrap_or(3)
    }

    /// The most area casts in one fight (0: no limit); in boss fight mode
    /// `spells.boss_area_max_casts`.
    pub fn max_area_casts(&self) -> u32 {
        let key = if self.boss {
            "spells.boss_area_max_casts"
        } else {
            "spells.area_max_casts"
        };
        u32::try_from(self.settings.int(key)).unwrap_or(0)
    }

    /// Mana at or below `spells.attack_mana_above` per cent: no attack spell, the weapon
    /// fights (a fight under way changes to it).
    /// Never in boss fight mode: the caster casts while the mana lasts (C-100).
    pub fn attack_mana_short(&self) -> bool {
        !self.boss
            && self
                .mana_percent()
                .is_some_and(|m| m <= self.setting("spells.attack_mana_above", 15))
    }

    /// The heal for the HP that are missing, if there is a spell and the mana for one.
    pub fn heal_spell(&self) -> Option<&SpellDef> {
        let (mana, _) = self.mana?;
        if !self.casts_heals() {
            return None;
        }
        self.book.heal(self.level, mana, self.hp_missing?)
    }

    /// The heal to cast for the party now (C-043), members healed below `member_line` and the
    /// character itself below `own_line` (counted for a party heal only; its own heal is its
    /// self-heal's): none when the line is 0 or healing spells are off.
    pub fn party_heal(&self, member_line: i32, own_line: i32) -> Option<PartyCast<'_>> {
        if member_line == 0 {
            return None;
        }
        self.heal_for(|_| member_line, own_line)
    }

    /// The party heal between fights (Recover), and why it goes beyond the heal-a-member line,
    /// for the narration. In a party rest (C-045) each member is healed up to its own
    /// rest-until line, the caster too, and only when the cast does not make the rest longer
    /// ([`View::heal_pays`]); out of one, below the heal-a-member line (C-043), and a member
    /// resting on its own up to its rest-until line ([`View::resting_member_heal`]).
    pub fn rest_party_heal(&self) -> Option<(PartyCast<'_>, &'static str)> {
        if self.party.party_rest().is_none() {
            return self
                .party_heal(self.member_heal_resting(), self.rest_heal_below())
                .map(|c| (c, ""))
                .or_else(|| self.resting_member_heal().map(|c| (c, " (resting)")));
        }
        if self.member_heal_resting() == 0 {
            return None;
        }
        let cast = self.heal_for(|m| m.until, self.rest_until())?;
        let who = match &cast {
            PartyCast::On(s, name) => (s, Healed::Mate(name)),
            PartyCast::Party(s) => (s, Healed::All),
        };
        self.heal_pays(who.0, who.1)
            .then_some((cast, " (party rest)"))
    }

    /// Out of a party rest, a member with the caster that rests on its own (its Recover's
    /// rest, or the player's `rest`) is healed up to its rest-until line, as in a party rest:
    /// the party waits for it all the same. Not while the caster rests itself (the cast would
    /// end its rest), and only when the caster's mana is back at its rest-until mana line no
    /// later than the members resting are rested ([`View::top_up_pays`]). A heal-a-member line
    /// of 0 turns it off.
    fn resting_member_heal(&self) -> Option<PartyCast<'_>> {
        let line = self.member_heal_resting();
        if line == 0 || self.resting || !self.party.mates().iter().any(|m| m.resting) {
            return None;
        }
        let cast = self.heal_for(
            |m| if m.resting { m.until.max(line) } else { line },
            self.rest_heal_below(),
        )?;
        let (spell, who) = match &cast {
            PartyCast::On(s, name) => (*s, Healed::Mate(name)),
            PartyCast::Party(s) => (*s, Healed::All),
        };
        self.top_up_pays(spell, who).then_some(cast)
    }

    /// Whether a heal for members resting on their own leaves the caster no worse off for
    /// mana: the caster is not resting, so its mana counts whatever its rest-for-mana line.
    /// The cast goes when the time until those members are rested and the caster's mana is
    /// back at its rest-until mana line (`health.rest_mana_until`) is no longer after it than
    /// before. With a rate not known, only mana above that line is spent.
    fn top_up_pays(&self, spell: &SpellDef, who: Healed) -> bool {
        let Some((mana, max)) = self.mana else {
            return false;
        };
        let after = mana - spell.mana;
        let line = max * i64::from(self.setting("health.rest_mana_until", 90)) / 100;
        let fallback = || after >= line;
        let Some(rate) = self.regen.mana else {
            return fallback();
        };
        let me = crate::regen::Waiting {
            // Not resting: its HP is nobody's wait.
            hp_short: 0,
            hp_rate: Some(0),
            mana_before: crate::regen::wait_secs(line - mana, rate),
            mana_after: crate::regen::wait_secs(line - after, rate),
            healed: false,
        };
        let mate = |m: &crate::party::Mate| crate::regen::Waiting {
            hp_short: m.short,
            hp_rate: m.hp_rate,
            mana_before: m.mana_wait,
            mana_after: m.mana_wait,
            healed: match who {
                Healed::All => true,
                Healed::Me => false,
                Healed::Mate(n) => n == m.name,
            },
        };
        let resting = self.party.mates().iter().filter(|m| m.resting);
        let waiting: Vec<_> = std::iter::once(me).chain(resting.map(mate)).collect();
        let heal = spell.average(self.level) as i64;
        crate::regen::shortens(&waiting, heal).unwrap_or_else(fallback)
    }

    /// The HP line below which Recover heals the character itself: its rest-until line in a
    /// party rest (C-045), else `spells.heal_resting_below_hp`.
    pub fn own_heal_below(&self) -> i32 {
        let line = self.rest_heal_below();
        if line > 0 && self.party.party_rest().is_some() {
            line.max(self.rest_until())
        } else {
            line
        }
    }

    /// Whether casting `spell` on `who` now shortens the party rest, or at least does not
    /// lengthen it: the rest lasts until every member with the caster has its HP (at the
    /// resting rate) and its mana back at its rest-until lines, and the cast spends the
    /// caster's mana to take HP off someone's wait. Out of a party rest, always. With a rate
    /// not known, the cast must leave the mana above the caster's rest line.
    pub fn heal_pays(&self, spell: &SpellDef, who: Healed) -> bool {
        if self.party.party_rest().is_none() {
            return true;
        }
        let Some((mana, max)) = self.mana else {
            return false;
        };
        let after = mana - spell.mana;
        let fallback = || after * 100 >= max * i64::from(self.setting("health.rest_mana_below", 0));
        let heal = spell.average(self.level) as i64;
        let mana_until = max * i64::from(self.setting("health.rest_mana_until", 90)) / 100;
        let (Some(mana_rate), Some((hp, hp_max))) = (self.regen.mana, self.hp_points) else {
            return fallback();
        };
        // A caster with no rest-for-mana line does not wait for its mana.
        let rests_for_mana = self.rest_mana_below() > 0;
        let mana_wait = |m: i64| {
            if rests_for_mana {
                crate::regen::wait_secs(mana_until - m, mana_rate)
            } else {
                Some(0)
            }
        };
        let me = crate::regen::Waiting {
            hp_short: (hp_max * i64::from(self.rest_until()) / 100 - hp).max(0),
            hp_rate: self.regen.hp,
            mana_before: mana_wait(mana),
            mana_after: mana_wait(after),
            healed: matches!(who, Healed::Me | Healed::All),
        };
        let party: Vec<crate::regen::Waiting> = std::iter::once(me)
            .chain(self.party.mates().iter().map(|m| crate::regen::Waiting {
                hp_short: m.short,
                hp_rate: m.hp_rate,
                mana_before: m.mana_wait,
                mana_after: m.mana_wait,
                healed: match who {
                    Healed::All => true,
                    Healed::Me => false,
                    Healed::Mate(n) => n == m.name,
                },
            }))
            .collect();
        crate::regen::shortens(&party, heal).unwrap_or_else(fallback)
    }

    /// The heal for the party with each member's line from `member_line`, the caster's
    /// `own_line` (C-043's choice, `Spellbook::for_party`).
    fn heal_for(
        &self,
        member_line: impl Fn(&crate::party::Mate) -> i32,
        own_line: i32,
    ) -> Option<PartyCast<'_>> {
        if self.settings.choice("spells.heal") != "auto"
            || !self.book.heals_others()
            || self.party.mates().is_empty()
        {
            return None;
        }
        let (mana, _) = self.mana?;
        let mut hurt: Vec<Hurt> = self
            .party
            .mates()
            .iter()
            .map(|m| Hurt {
                name: Some(&m.name),
                hp: m.hp,
                missing: m.missing,
                line: member_line(m),
                fleeing: m.flee,
            })
            .collect();
        if let (Some(hp), Some(missing)) = (self.hp, self.hp_missing) {
            hurt.push(Hurt {
                name: None,
                hp,
                missing,
                line: own_line,
                fleeing: false,
            });
        }
        self.book.for_party(
            self.level,
            mana,
            &hurt,
            self.settings.choice("party.heals") == "auto",
        )
    }

    /// `party.heal_member_in_combat_below_hp` and `party.heal_member_resting_below_hp`.
    pub fn member_heal_in_combat(&self) -> i32 {
        self.setting("party.heal_member_in_combat_below_hp", 50)
    }

    pub fn member_heal_resting(&self) -> i32 {
        self.setting("party.heal_member_resting_below_hp", 60)
    }

    /// Mana matters to this character: it casts what it knows.
    pub fn uses_mana(&self) -> bool {
        self.mana.is_some() && (self.casts_attacks() || self.casts_heals())
    }

    /// The mana line Recover rests below (`health.rest_mana_below`, per cent).
    pub fn rest_mana_below(&self) -> i32 {
        self.setting("health.rest_mana_below", 0)
    }

    /// The mana a blessing leaves at least (`spells.bless_mana_above`, per cent).
    pub fn bless_mana_above(&self) -> i32 {
        self.setting("spells.bless_mana_above", 20)
    }

    /// The character rests for mana: it uses mana and has a rest-for-mana line (0 is none).
    pub fn rests_for_mana(&self) -> bool {
        self.uses_mana() && self.rest_mana_below() > 0
    }

    /// Mana is low enough to rest for (`health.rest_mana_below`).
    pub fn mana_low(&self) -> bool {
        self.rests_for_mana()
            && self
                .mana_percent()
                .is_some_and(|m| m < self.rest_mana_below())
    }

    /// Mana is back to where resting for it stops (`health.rest_mana_until`); always, for a
    /// character that does not rest for mana.
    pub fn mana_restored(&self) -> bool {
        !self.rests_for_mana()
            || self
                .mana_percent()
                .is_none_or(|m| m >= self.setting("health.rest_mana_until", 90))
    }

    /// Cast a heal in a fight below this per cent of HP (`spells.heal_in_combat_below_hp`).
    pub fn heal_in_combat_below(&self) -> i32 {
        self.setting("spells.heal_in_combat_below_hp", 50)
    }

    /// Recover takes control below this much HP (`health.rest_below_hp`, per cent).
    pub fn rest_below(&self) -> i32 {
        self.setting("health.rest_below_hp", crate::policy::REST_BELOW)
    }

    /// Recover rests until this much HP (`health.rest_until_hp`, per cent).
    pub fn rest_until(&self) -> i32 {
        self.setting("health.rest_until_hp", crate::policy::REST_UNTIL)
    }

    fn setting(&self, key: &str, default: i32) -> i32 {
        i32::try_from(self.settings.int(key)).unwrap_or(default)
    }

    pub fn room_name(&self, k: Option<Key>) -> String {
        k.and_then(|k| self.atlas.graph.room(k))
            .map_or_else(|| "this room".to_owned(), |r| r.name.clone())
    }

    /// The monster to avoid last seen in room `k`, if one was: the bot keeps out.
    pub fn shunned(&self, k: Key) -> Option<&str> {
        self.sightings.at(k, self.now)
    }
}

/// What a mode wants done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Do {
    /// Through the executor.
    Send(Action),
    /// Through the walker, step by confirmed step; `true`: stop one room short of a boss lair.
    Walk(Key, bool),
}

/// A mode's decision: what to do (nothing, to wait), and the narration, said as a warning
/// when `warn`.
#[derive(Debug)]
pub(crate) struct Step {
    pub act: Option<Do>,
    pub narration: String,
    pub warn: bool,
    /// What it is doing, in a few words, when the mode's own default does not say it
    /// (C-046): a heal says whom.
    pub doing: Option<String>,
}

impl Step {
    pub fn wait(narration: impl Into<String>) -> Step {
        Step {
            act: None,
            narration: narration.into(),
            warn: false,
            doing: None,
        }
    }

    pub fn send(action: Action, narration: impl Into<String>) -> Step {
        Step {
            act: Some(Do::Send(action)),
            narration: narration.into(),
            warn: false,
            doing: None,
        }
    }

    pub fn walk(to: Key, narration: impl Into<String>) -> Step {
        Step {
            act: Some(Do::Walk(to, false)),
            narration: narration.into(),
            warn: false,
            doing: None,
        }
    }

    /// A walk to `to` that stops one room short of it when `short` and it is a boss lair.
    pub fn walk_short(to: Key, short: bool, narration: impl Into<String>) -> Step {
        Step {
            act: Some(Do::Walk(to, short)),
            ..Step::walk(to, narration)
        }
    }

    /// The narration is a warning: the mode is doing something its rules advise against.
    pub fn warning(self) -> Step {
        Step { warn: true, ..self }
    }

    /// Say what it is doing in a few words ("healing lauren").
    pub fn doing(self, doing: impl Into<String>) -> Step {
        Step {
            doing: Some(doing.into()),
            ..self
        }
    }
}

/// One mode of the stack.
pub(crate) trait Mode {
    /// Why it wants control, if it does.
    fn wants(&self, v: &View) -> Option<String>;
    /// It has control, nothing is in flight and the game is at a prompt: what next.
    fn step(&mut self, v: &View) -> Step;
    /// An event from the game, whether or not the mode has control.
    fn on_event(&mut self, ev: &GameEvent, now: Instant);
    /// The outcome of an action this mode asked for.
    fn outcome(&mut self, action: &Action, outcome: Outcome);
}

#[derive(Debug, Default)]
pub(crate) struct Bot {
    state: BotState,
    mode: BotMode,
    narration: String,
    /// What it is doing, in a few words (C-046).
    doing: Option<String>,
    reason: Option<String>,
    flee: Flee,
    fight: Fight,
    loot: Loot,
    recover: Recover,
    bless: crate::bless::Bless,
    sneak: crate::sneak::Sneak,
    /// Hiding the coins in a loop's first stop (C-092).
    stash: crate::stash::Stash,
    /// The times this bot's loop reached its first stop with `cash.stash_on_loop` on: its
    /// party's members hide their coins once for each (C-092).
    stash_round: u64,
    /// The leader's stash round this follower last hid its coins for.
    stash_followed: u64,
    /// The belief is sure the bot is at its loop's first stop: only then is the round passed
    /// on to the party (C-093).
    stash_sure: bool,
    /// A follower bashing the leader's door with it.
    bash_help: crate::bash_help::BashHelp,
    /// The gateway is logging the character off under attack: Flee alone runs, then the bot
    /// stops.
    leaving: bool,
    /// The mode whose action is in flight.
    acting: Option<BotMode>,
    /// Pause when the action in flight is done, and why.
    pausing: Option<String>,
    /// The loop it runs (Task mode).
    task: Option<Task>,
    /// The Go to or loop walk it is on (Task mode too); never with a loop.
    journey: Option<Journey>,
    /// The player's move by hand landed here: its home becomes this room (C-072).
    rehome: Option<Key>,
    /// A walk of the bot's was refused because the character could not move (knocked flat,
    /// held, stunned): no walk before this, unless something attacks (C-083).
    held_until: Option<Instant>,
    /// A follower in its leader's party: a stalemate does not make it leave (C-074).
    in_party: bool,
    /// Monsters a stalemate gave up, for the session to make *ignored*.
    learned: Vec<String>,
    /// Ignored monsters attacking it, said once each (C-073).
    ignoring: Vec<String>,
    /// Monsters here whose name two records share, one not worth fighting, that the room view
    /// did not colour: said once each while they stay (C-129).
    unsure: Vec<String>,
    /// Boss fight mode (C-100): it fights where it stands, never flees or walks, casts no
    /// blessings.
    boss: bool,
    /// The flee switch (C-143): Start, a loop and a Go to turn it on, entering the realm turns
    /// it off, and the player turns it either way. Off, it never moves the character to get
    /// away: it fights what attacks it and rests where it is.
    flee_on: bool,
    /// The Combat switch is off (C-161): the player's, kept with the bot's record. Off, it
    /// attacks nothing, opens no fight and does not fight back, in every state; Start, a loop
    /// and a Go to leave it as it is. A Go to that fights nothing on the way holds it off as
    /// well while it lasts ([`Bot::passive`]).
    combat_off: bool,
    /// Combat was turned off: a fight under way is broken off (`break`) at the next step.
    break_off: bool,
    /// Lost in the dark (C-128): when it last looked for a room it can see.
    lost_look: Option<Instant>,
}

impl Bot {
    /// A bot whose flee line is `flee_below` per cent (the live check's `--flee-below`).
    pub fn new(flee_below: i32) -> Bot {
        Bot {
            flee: Flee::new(flee_below),
            ..Bot::default()
        }
    }

    /// Flee below `percent` HP from now on (the settings changed: the class became known).
    pub fn set_flee_below(&mut self, percent: i32) {
        self.flee.set_below(percent);
    }

    /// How often the blessings are looked for on the status screen (`spells.bless_check_seconds`).
    pub fn set_bless_check(&mut self, every: std::time::Duration) {
        self.bless.set_check(every);
    }

    /// The mode that had control at the last step.
    pub fn mode(&self) -> BotMode {
        self.mode
    }

    pub fn running(&self) -> bool {
        self.state == BotState::Running
    }

    pub fn stopped(&self) -> bool {
        self.state == BotState::Stopped
    }

    /// Running, and not about to pause.
    pub fn active(&self) -> bool {
        self.running() && self.pausing.is_none()
    }

    /// The wire's `bot`.
    pub fn snapshot(&self) -> wayfarer_proto::Bot {
        wayfarer_proto::Bot {
            state: self.state,
            mode: self.mode,
            narration: self.narration.clone(),
            doing: self.doing.clone().filter(|_| self.running()),
            reason: self.reason.clone(),
            task: self.task.as_ref().map(Task::snapshot),
            journey: self.journey.as_ref().map(Journey::snapshot),
            // The session's: it keeps the rules and the attack spell.
            monster_rules: Vec::new(),
            attack_spells: Vec::new(),
            attack_spell: None,
            area_spells: Vec::new(),
            area_spell: None,
            boss_mode: self.boss,
            flee_on: self.flee_on,
            combat_off: self.passive(),
            collect_items: Vec::new(),
        }
    }

    fn narrate(&mut self, text: String, says: &mut Vec<Say>) {
        self.narrate_as(text, false, says);
    }

    fn narrate_as(&mut self, text: String, warn: bool, says: &mut Vec<Say>) {
        if text != self.narration {
            says.push(if warn {
                Say::Warning(text.clone())
            } else {
                Say::Notice(text.clone())
            });
            self.narration = text;
        }
    }

    /// `start`: play from `home`, the room the character is in. The session re-syncs first.
    pub fn start(&mut self, home: Option<Key>, room_name: &str) -> Vec<Say> {
        let mut says = Vec::new();
        self.state = BotState::Running;
        self.mode = BotMode::Idle;
        self.reason = None;
        self.pausing = None;
        self.leaving = false;
        self.flee.restart();
        self.flee_on = true;
        self.fight = Fight::default();
        self.recover = Recover::new(home);
        self.task = None;
        self.journey = None;
        let nothing = self.fighting_nothing();
        self.narrate(
            format!("Starting in {room_name}{nothing}: re-syncing"),
            &mut says,
        );
        says
    }

    /// `run_loop`: run `task`, from wherever the character is (replacing a "fight here"). The
    /// session re-syncs first.
    pub fn run_loop(&mut self, task: Task, loop_name: &str) -> Vec<Say> {
        let mut says = Vec::new();
        self.state = BotState::Running;
        self.mode = BotMode::Idle;
        self.reason = None;
        self.pausing = None;
        self.leaving = false;
        self.flee.restart();
        self.flee_on = true;
        self.fight = Fight::default();
        self.recover = Recover::new(Some(task.home()));
        self.task = Some(task);
        self.journey = None;
        let nothing = self.fighting_nothing();
        self.narrate(
            format!("Running loop {loop_name}{nothing}: re-syncing"),
            &mut says,
        );
        says
    }

    /// `walk_to` or `walk_loop`: go on `journey`, fighting on the way (a passive one: nothing),
    /// from any state (it replaces a loop). A bot that was not running starts
    /// afresh and the session re-syncs first (`resync`).
    pub fn go(&mut self, journey: Journey, resync: bool) -> Vec<Say> {
        let mut says = Vec::new();
        let name = if journey.is_passive() || self.combat_off {
            format!("{}, fighting nothing on the way", journey.name())
        } else {
            journey.name().to_owned()
        };
        if resync {
            self.state = BotState::Running;
            self.mode = BotMode::Idle;
            self.reason = None;
            self.leaving = false;
            self.flee.restart();
            self.fight = Fight::default();
            self.recover = Recover::new(Some(journey.to()));
        } else {
            self.recover.set_home(journey.to());
        }
        self.pausing = None;
        self.flee_on = true;
        self.task = None;
        self.journey = Some(journey);
        let text = if resync {
            format!("Going to {name}: re-syncing")
        } else {
            format!("Going to {name}")
        };
        self.narrate(text, &mut says);
        says
    }

    /// A loop or a journey to go on with (`stop` drops it; `pause` keeps it).
    pub fn has_route(&self) -> bool {
        self.task.is_some() || self.journey.is_some()
    }

    /// `stop` (■, the map's stop): the loop or journey is dropped. A running bot plays on where
    /// it is (`here` becomes its home); a paused one, or one with nothing to drop, stops.
    pub fn halt(&mut self, here: Option<Key>) -> Vec<Say> {
        let mut says = Vec::new();
        let dropped = match (self.task.take(), self.journey.take()) {
            (Some(t), _) => Some(format!("loop {}", t.snapshot().loop_name)),
            (_, Some(j)) => Some(j.name().to_owned()),
            _ => None,
        };
        match dropped {
            Some(what) if self.state == BotState::Running => {
                if let Some(here) = here {
                    self.recover.set_home(here);
                }
                self.narrate(format!("Stopped {what}: playing here"), &mut says);
            }
            _ => says.extend(self.stop("asked to stop", false)),
        }
        says
    }

    /// The player moved the character by hand while the bot runs: the loop or journey is
    /// dropped and the bot plays on where the character ends up.
    pub fn hand_move(&mut self) -> Vec<Say> {
        let mut says = Vec::new();
        if self.state != BotState::Running {
            return says;
        }
        if self.has_route() {
            let what = match (self.task.take(), self.journey.take()) {
                (Some(t), _) => format!("loop {}", t.snapshot().loop_name),
                (_, Some(j)) => j.name().to_owned(),
                _ => unreachable!(),
            };
            self.narrate(
                format!("You moved: stopped {what}; playing where you go"),
                &mut says,
            );
        }
        says
    }

    /// A move the player made by hand landed in `here`: a running bot plays there from now
    /// on, and a rest walks back there. Told when the room is seen, not when the move is typed:
    /// a typed move may wait behind the bot's own action, and the character is still in the
    /// old room until it goes (C-072).
    pub fn arrived_by_hand(&mut self, here: Key) {
        if self.state == BotState::Running {
            self.rehome = Some(here);
        }
    }

    /// The walker ended a leg of the bot's at `at`.
    pub fn walk_arrived(&mut self, at: Key) {
        if let Some(j) = &mut self.journey {
            j.arrived(at);
        }
    }

    /// A walk of the bot's stopped because the character could not move for now (C-083): the
    /// leg is not counted as a try, and no walk goes for [`HELD_PAUSE`].
    pub fn walk_held(&mut self, now: Instant) {
        self.held_until = Some(now + HELD_PAUSE);
        if let Some(j) = &mut self.journey {
            j.walk_deferred();
        }
        if let Some(t) = &mut self.task {
            t.walk_deferred();
        }
    }

    /// The walker could not start the bot's walk (no route).
    pub fn walk_failed(&mut self) {
        if self.acting == Some(BotMode::Task)
            && let Some(j) = &mut self.journey
        {
            j.walk_failed();
        }
    }

    /// Made a follower of `leader`'s party: the loop it runs, if any, stops (the bot runs on
    /// as "fight here"); the party goes where the leader takes it.
    pub fn join_party(&mut self, leader: &str) -> Vec<Say> {
        let mut says = Vec::new();
        if self.task.take().is_some() {
            self.narrate(format!("In {leader}'s party: the loop stops"), &mut says);
        }
        if self.journey.take().is_some() {
            self.narrate(format!("In {leader}'s party: the walk stops"), &mut says);
        }
        says
    }

    /// The lasting spells to keep on (C-047), each with whom it is for (C-131).
    pub fn set_blessings(&mut self, defs: Vec<(wayfarer_world::BuffDef, crate::bless::Target)>) {
        self.bless.set(defs);
    }

    /// Every lasting spell whose lines say what is on the character (C-131).
    pub fn watch_buffs(&mut self, defs: Vec<wayfarer_world::BuffDef>) {
        self.bless.watch(defs);
    }

    /// The lasting spells (short names) believed on the character from its own lines and
    /// status screen, whoever cast them (C-131).
    pub fn buffs_on(&self) -> &std::collections::BTreeSet<String> {
        self.bless.buffs_on()
    }

    /// Whether this character's casts have the spell `short` on the member `name` (C-131).
    pub fn blessed_member(&self, short: &str, name: &str, now: Instant) -> bool {
        self.bless.is_on_member(short, name, now)
    }

    /// The game said the character stopped sneaking since last asked (C-048): a walk in
    /// progress stops, so the bot sneaks again before the next move.
    pub fn sneak_broken(&mut self, settings: &wayfarer_settings::Settings) -> bool {
        self.sneak.take_broken() && settings.bool("movement.sneak")
    }

    /// A walk of the bot's own (never Flee's) that set off unsneaked stops here so the bot
    /// sneaks first: the room is clear and nothing holds the attempt (C-135).
    pub fn sneak_due(
        &self,
        settings: &wayfarer_settings::Settings,
        presence: &Presence,
        now: Instant,
    ) -> bool {
        settings.bool("movement.sneak")
            && self.acting != Some(BotMode::Flee)
            && self.sneak.due(presence, now)
    }

    /// The character took a move: a move with no `Sneaking...` shown ends the sneak (C-133).
    pub fn sneak_moved(&mut self) {
        self.sneak.moved();
    }

    /// Whether the lasting spell `short` is believed on.
    /// Whether the character has Meditate, as far as Recover has found out (1.20).
    pub fn meditates(&self) -> Option<bool> {
        self.recover.meditates()
    }

    /// The regen tier believed on now (1.20), what it adds to mana regeneration in per cent.
    pub fn regen_tier_on(&self, now: Instant) -> Option<i64> {
        self.bless.regen_on(now)
    }

    pub fn blessed(&self, short: &str, now: Instant) -> bool {
        self.bless.is_on(short, now)
    }

    /// The monster it fights, while it fights one.
    pub fn fight_target(&self) -> Option<&str> {
        (self.mode == BotMode::Fight)
            .then(|| self.fight.target())
            .flatten()
    }

    /// Recover has the character: a rest, or the walk to or from one, not finished.
    pub fn recovering(&self) -> bool {
        self.recover.busy()
    }

    /// Its flee line, per cent of the maximum HP.
    pub fn flee_below(&self) -> i32 {
        self.flee.below()
    }

    /// Boss fight mode is on (C-100).
    pub fn boss(&self) -> bool {
        self.boss
    }

    /// The flee switch is on (C-143), whatever boss fight mode says.
    pub fn flee_on(&self) -> bool {
        self.flee_on
    }

    /// It may flee now: the switch is on and it is not in boss fight mode.
    fn may_flee(&self) -> bool {
        self.flee_on && !self.boss
    }

    /// Into the realm (C-143): the flee switch goes off, unsaid (the session says it).
    pub fn entered_realm(&mut self) {
        if self.flee_on {
            self.flee_on = false;
            self.flee.restart();
        }
    }

    /// The flee switch on or off (C-143). Off ends a flee under way: the character stays
    /// where the move in flight takes it. Said only when it changes.
    pub fn set_flee(&mut self, on: bool) -> Vec<Say> {
        let mut says = Vec::new();
        if on == self.flee_on {
            return says;
        }
        self.flee_on = on;
        self.flee.restart();
        let text = if on {
            "Fleeing on: below the flee line it runs"
        } else {
            "Fleeing off: below the flee line it stays, fights what attacks it and rests here"
        };
        self.narrate(text.to_owned(), &mut says);
        says
    }

    /// Boss fight mode on or off (C-100). On drops the loop or walk it was on, and it plays
    /// where it stands; off plays on there without them. Said only when it changes.
    pub fn set_boss(&mut self, on: bool, here: Option<Key>) -> Vec<Say> {
        let mut says = Vec::new();
        if on == self.boss {
            return says;
        }
        self.boss = on;
        if let Some(here) = here {
            self.recover.set_home(here);
        }
        if on {
            let dropped = match (self.task.take(), self.journey.take()) {
                (Some(t), _) => format!("; stopped loop {}", t.snapshot().loop_name),
                (_, Some(j)) => format!("; stopped {}", j.name()),
                _ => String::new(),
            };
            let text = if self.combat_off {
                format!(
                    "Boss fight mode{dropped}: standing here, no fleeing or walking, fighting nothing (Combat is off)"
                )
            } else {
                format!("Boss fight mode{dropped}: fighting here, no fleeing or walking")
            };
            self.narrate(text, &mut says);
        } else {
            self.narrate("Boss fight mode off: playing here".to_owned(), &mut says);
        }
        says
    }

    /// The party's leader is to run now, for a member under its flee line (C-042). Not in
    /// boss fight mode.
    pub fn party_flee(&mut self, why: &str) {
        if !self.may_flee() {
            return;
        }
        self.flee.run_from(format!("Fleeing with the party: {why}"));
    }

    /// The party's leader gave up waiting for a member: the loop stops (the bot fights on
    /// where it is), said as a warning.
    pub fn stop_loop(&mut self, why: &str) -> Vec<Say> {
        let mut says = Vec::new();
        if self.task.take().is_some() {
            self.narrate_as(format!("Loop stopped: {why}"), true, &mut says);
        }
        says
    }

    /// Lost in the dark (C-128): a `look` every [`crate::fight::BLIND_LOOK`], so the first
    /// room the game shows places the character again; waiting between.
    fn lost_step(&mut self, v: &View) -> Step {
        if self
            .lost_look
            .is_none_or(|t| v.now >= t + crate::fight::BLIND_LOOK)
        {
            self.lost_look = Some(v.now);
            return Step::send(
                Action::new("look", Expect::RoomSeen),
                "Lost in the dark: looking for a room it can see",
            );
        }
        Step::wait("Waiting: lost in the dark")
    }

    /// The leader waited `party.wait_separated_minutes` for a member who did not catch up:
    /// its loop stops, and a Go to ends at the next tick ("Not going to …: why").
    pub fn party_gave_up(&mut self, why: &str) -> Vec<Say> {
        let journey = self.journey.is_some();
        if let Some(j) = &mut self.journey {
            j.give_up(why);
        }
        let mut says = self.stop_loop(why);
        if !journey && says.is_empty() {
            // Neither a loop nor a Go to to stop: the player is still told (C-128).
            self.narrate_as(why.to_owned(), true, &mut says);
        }
        says
    }

    /// For the party coordinator (C-093): the last leader's stash round this follower is done
    /// with.
    /// The room a stash under way hides coins in, once it has counted them there: sure of it
    /// (C-093), so a `You hid ...` now is the stash's.
    pub fn stashing(&self) -> Option<Key> {
        self.stash.hiding_in()
    }

    pub fn stash_done(&self) -> u64 {
        if self.stash.active() {
            self.stash_followed.saturating_sub(1)
        } else {
            self.stash_followed
        }
    }

    /// For the party coordinator (C-092): while its loop is at its first stop with the coins
    /// stashed there, the round its members hide theirs for, and the stop. Only while the
    /// belief is sure of the stop: the members hide theirs on the leader's word (C-093).
    pub fn stash_round(&self) -> Option<(u64, Key)> {
        let first = self.task.as_ref()?.first()?;
        (self.stash_round > 0 && self.stash_sure).then_some((self.stash_round, first))
    }

    /// The loop it runs, if it runs one.
    pub fn task_mut(&mut self) -> Option<&mut Task> {
        self.task.as_mut()
    }

    /// The walk in progress is a leg of Task's.
    /// The loop's leg stopped for a monster in `room` that a move sent ahead walked past.
    pub fn monster_behind(&mut self, room: Key) {
        if let Some(t) = &mut self.task {
            t.monster_behind(room);
        }
    }

    /// The walk in progress stops where Fight would take the character: a leg of the task's,
    /// or Recover's walk home after a rest.
    pub fn walk_stops_for_fight(&self) -> bool {
        self.task_walking()
            || (self.acting == Some(BotMode::Recover) && self.recover.walking_home())
    }

    pub fn task_walking(&self) -> bool {
        self.acting == Some(BotMode::Task)
    }

    /// The walk in progress is a leg of a loop's (not a journey's: those go a move at a time).
    pub fn loop_walking(&self) -> bool {
        self.task_walking() && self.journey.is_none()
    }

    /// Whether Fight would take the character here: a monster it would attack, or one
    /// attacking.
    pub fn would_fight(&self, atlas: &Atlas, rules: &MonsterRules, presence: &Presence) -> bool {
        !self.passive() && self.fight.would_fight(atlas, rules, presence)
    }

    /// It fights nothing: the Combat switch is off, or a Go to that fights nothing on the way
    /// holds it off (C-161).
    fn passive(&self) -> bool {
        self.combat_off || self.journey.as_ref().is_some_and(Journey::is_passive)
    }

    /// ", fighting nothing" while the Combat switch is off, for the narration (C-161).
    fn fighting_nothing(&self) -> &'static str {
        if self.combat_off {
            ", fighting nothing"
        } else {
            ""
        }
    }

    /// The Combat switch as the store kept it (C-161), unsaid.
    pub fn restore_combat(&mut self, off: bool) {
        self.combat_off = off;
        self.fight.set_passive(self.passive());
    }

    /// The Combat switch on or off (C-161). Off, it attacks nothing and does not fight back: a
    /// fight under way is broken off at the next step. On, it fights by its settings from the
    /// next look at the room; on during a Go to that fights nothing on the way, the Go to
    /// fights on the way too (`journey_fight`). Said only when it changes.
    pub fn set_combat(&mut self, on: bool) -> Vec<Say> {
        let mut says = Vec::new();
        let held = self
            .journey
            .as_ref()
            .is_some_and(|j| j.is_go_to() && j.is_passive());
        if on {
            if !self.combat_off && !held {
                return says;
            }
            self.combat_off = false;
            self.break_off = false;
            if let Some(j) = self.journey.as_mut().filter(|_| held) {
                j.set_passive(false);
            }
            self.fight.set_passive(false);
            self.narrate("Combat on".to_owned(), &mut says);
        } else {
            if self.combat_off {
                return says;
            }
            self.combat_off = true;
            // Only a running bot is fighting a fight of its own; a stale flag would cut off
            // the player's typed blow at the next Start.
            self.break_off = !held && self.state == BotState::Running;
            self.fight.set_passive(true);
            let text = if self.boss {
                "Combat off: it attacks nothing and does not fight back; boss fight mode: standing here, fighting nothing"
            } else {
                "Combat off: it attacks nothing and does not fight back"
            };
            self.narrate(text.to_owned(), &mut says);
        }
        says
    }

    /// `journey_fight`: whether the Go to under way fights on the way, from now. Nothing
    /// without a Go to (a loop walked once always fights) or when nothing changes.
    pub fn journey_fight(&mut self, fight: bool) -> Vec<Say> {
        let mut says = Vec::new();
        let Some(j) = self
            .journey
            .as_mut()
            .filter(|j| j.is_go_to() && j.is_passive() == fight)
        else {
            return says;
        };
        j.set_passive(!fight);
        let name = j.name().to_owned();
        self.fight.set_passive(self.passive());
        let text = if fight {
            format!("Going to {name}: fighting on the way")
        } else {
            format!("Going to {name}: fighting nothing on the way")
        };
        self.narrate(text, &mut says);
        says
    }

    /// A stalemate wants out, and Flee would take control now: what the bot has in flight
    /// gives way, as for the flee line.
    pub fn flee_urgent(&self) -> bool {
        self.may_flee()
            && self.active()
            && self.acting != Some(BotMode::Flee)
            && self.flee.forced_waiting()
    }

    /// The monsters stalemates gave up since last asked: the session makes them *never
    /// fight*.
    pub fn take_learned(&mut self) -> Vec<String> {
        std::mem::take(&mut self.learned)
    }

    /// A follower in its leader's party (`true`), or not: its own Flee is the party's then.
    pub fn set_in_party(&mut self, in_party: bool) {
        self.in_party = in_party;
    }

    /// Fight gave up `name`: say so, and leave as Flee does; a follower in a party gives it up
    /// and stays with the party, fighting what else attacks (C-074).
    fn stalemate(&mut self, name: String, says: &mut Vec<Say>) {
        if self.boss {
            self.narrate(
                format!("Stalemate: my swings do nothing to {name}; ignoring it (boss fight: not leaving)"),
                says,
            );
        } else if self.in_party {
            self.narrate(
                format!(
                    "Stalemate: my swings do nothing to {name}; ignoring it, staying with the party"
                ),
                says,
            );
        } else if !self.flee_on {
            self.narrate(
                format!("Stalemate: my swings do nothing to {name}; ignoring it (fleeing is off)"),
                says,
            );
        } else {
            self.narrate(
                format!("Stalemate: my swings do nothing to {name}; leaving"),
                says,
            );
            if self.running() {
                self.flee
                    .run_from(format!("Fleeing: stalemate with {name}"));
            }
        }
        self.learned.push(name);
    }

    /// Blind and hit by `name`, whose name the game refuses (C-133): the bot leaves as Flee
    /// does, whatever the HP; a follower in a party stays with it (C-074), a boss fight is
    /// never left (C-100).
    fn cornered(&mut self, name: String, says: &mut Vec<Say>) {
        if self.boss {
            self.narrate(
                format!("Blind: {name} hits me and I cannot reach it (boss fight: not leaving)"),
                says,
            );
        } else if self.in_party {
            self.narrate(
                format!("Blind: {name} hits me and I cannot reach it; staying with the party"),
                says,
            );
        } else if !self.flee_on {
            self.narrate(
                format!("Blind: {name} hits me and I cannot reach it (fleeing is off)"),
                says,
            );
        } else {
            self.narrate(
                format!("Blind: {name} hits me and I cannot reach it; leaving"),
                says,
            );
            if self.running() {
                self.flee.run_from(format!(
                    "Fleeing: blind, {name} hits me and I cannot reach it"
                ));
            }
        }
    }

    /// What the store keeps of the bot.
    pub fn record(&self) -> BotRecord {
        let state = match self.state {
            // The run ends with the log-off; a brain restarted meanwhile does not resume it.
            _ if self.leaving => wayfarer_store::BotState::Stopped,
            BotState::Stopped => wayfarer_store::BotState::Stopped,
            BotState::Running => wayfarer_store::BotState::Running,
            BotState::Paused => wayfarer_store::BotState::Paused,
        };
        let task = self.task.as_ref().map(Task::stored).unwrap_or_default();
        BotRecord {
            state,
            home: self.recover.home(),
            loop_id: self.task.as_ref().map(|t| t.id().to_owned()),
            loop_stops: task.stops,
            stop_index: task.index,
            skip: task.skip,
            paused_reason: self
                .reason
                .clone()
                .filter(|_| self.state == BotState::Paused),
            // The session's: it keeps the rules and the attack spell.
            monster_rules: Vec::new(),
            attack_spell: None,
            area_spell: None,
            on_entry: None,
            boss_mode: self.boss,
            collect_items: Vec::new(),
            combat_off: self.combat_off,
        }
    }

    /// A restarted brain puts the bot back as the store had it (`running` or `paused`), with
    /// its home and loop, narrating `narration`. The session re-syncs first.
    pub fn restore(&mut self, rec: &BotRecord, task: Option<Task>, narration: String) -> Vec<Say> {
        let mut says = Vec::new();
        self.state = match rec.state {
            wayfarer_store::BotState::Paused => BotState::Paused,
            _ => BotState::Running,
        };
        self.mode = BotMode::Idle;
        self.reason = rec
            .paused_reason
            .clone()
            .filter(|_| self.state == BotState::Paused);
        self.pausing = None;
        self.leaving = false;
        self.flee.restart();
        // Not stored: on, as a start is; the session turns it off when this is an entry.
        self.flee_on = true;
        self.fight = Fight::default();
        self.recover = Recover::new(task.as_ref().map(Task::home).or(rec.home));
        self.task = task;
        self.narrate(narration, &mut says);
        says
    }

    /// `stop`, or the bot stopping itself (`warning`).
    pub fn stop(&mut self, why: &str, warning: bool) -> Vec<Say> {
        let mut says = Vec::new();
        if self.state == BotState::Stopped {
            return says;
        }
        self.state = BotState::Stopped;
        self.mode = BotMode::Idle;
        self.pausing = None;
        self.task = None;
        self.journey = None;
        self.reason = Some(why.to_owned());
        // "Stopped at 24% HP: ...", "Stopped: asked to stop".
        let sep = if why.starts_with("at ") { " " } else { ": " };
        self.narration = format!("Stopped{sep}{why}");
        says.push(if warning {
            Say::Warning(self.narration.clone())
        } else {
            Say::Notice(self.narration.clone())
        });
        says
    }

    /// `logging_off` with the character attacked: Flee runs alone, whatever the HP and whether
    /// the bot was running, paused or stopped, to a room where nothing attacks; then the bot
    /// stops ("the gateway is logging off").
    pub fn leave(&mut self) -> Vec<Say> {
        let mut says = Vec::new();
        self.state = BotState::Running;
        self.mode = BotMode::Idle;
        self.reason = None;
        self.pausing = None;
        self.leaving = true;
        self.task = None;
        self.journey = None;
        self.flee.leave();
        self.narrate(
            "Logging off under attack: fleeing first".to_owned(),
            &mut says,
        );
        says
    }

    /// Fleeing before the gateway logs the character off.
    pub fn leaving(&self) -> bool {
        self.leaving && self.running()
    }

    /// The HP a flee started at, once it has: for the run's statistics.
    pub fn take_fled(&mut self) -> Option<i32> {
        self.flee.take_started()
    }

    /// Pause after the action in flight (`busy`), or now.
    pub fn pause(&mut self, why: &str, busy: bool) -> Vec<Say> {
        let mut says = Vec::new();
        if self.state != BotState::Running || self.pausing.is_some() {
            return says;
        }
        // With no loop or journey to go on with, pausing is turning the bot off.
        if !self.has_route() {
            return self.stop(why, false);
        }
        if busy {
            self.pausing = Some(why.to_owned());
        } else {
            self.paused(why, &mut says);
        }
        says
    }

    fn paused(&mut self, why: &str, says: &mut Vec<Say>) {
        self.state = BotState::Paused;
        self.pausing = None;
        self.reason = Some(why.to_owned());
        self.narrate(format!("Paused: {why}"), says);
    }

    /// `resume`: the session re-syncs first.
    pub fn resume(&mut self) -> Vec<Say> {
        let mut says = Vec::new();
        if self.state != BotState::Paused {
            return says;
        }
        self.state = BotState::Running;
        self.reason = None;
        self.narrate("Resuming: re-syncing".to_owned(), &mut says);
        says
    }

    /// An event from the game: the modes follow it whatever the state; a death stops the bot.
    pub fn event(&mut self, ev: &GameEvent, now: Instant) -> Vec<Say> {
        self.flee.on_event(ev, now);
        self.fight.on_event(ev, now);
        self.loot.on_event(ev, now);
        self.recover.on_event(ev, now);
        self.bless.on_event(ev, now);
        self.sneak.on_event(ev, now);
        if let Some(t) = &mut self.task {
            t.on_event(ev, now);
        }
        if let Some(j) = &mut self.journey {
            j.on_event(ev, now);
        }
        let mut says = Vec::new();
        if let Some(name) = self.fight.take_stalemate() {
            self.stalemate(name, &mut says);
        }
        if let GameEvent::YouKilled = ev {
            says.extend(self.stop("the character was killed", true));
        }
        says
    }

    /// A cast of the character's own, as the combat numbers took it (C-159): Fight counts an
    /// area spell's casts by it (C-105).
    pub fn own_cast(&mut self, spell: &str, strike: bool) {
        self.fight.own_cast(spell, strike);
    }

    /// A monster died (`name`, as the room showed it): Task counts it for the stop it is at.
    pub fn killed(&mut self, name: &str, now: Instant) {
        if let Some(t) = &mut self.task {
            t.killed(name, now);
        }
    }

    /// An HP value, wherever it came from (pitfall 27: every one is checked, mid-walk and
    /// mid-action too). Whether Flee takes control now: then what the bot has in flight gives
    /// way (its walk stops after the move in flight; an action not sent yet is dropped).
    pub fn hp(&mut self, hp: Option<i32>) -> bool {
        self.flee.hp(hp);
        self.may_flee()
            && self.active()
            && self.acting != Some(BotMode::Flee)
            && self.flee.urgent(hp)
    }

    /// The outcome of the bot's action: to the mode that asked for it. A pause asked for
    /// meanwhile takes effect now.
    pub fn outcome(&mut self, action: &Action, outcome: Outcome) -> Vec<Say> {
        match self.acting.take() {
            Some(BotMode::Flee) => self.flee.outcome(action, outcome),
            Some(BotMode::Fight) => self.fight.outcome(action, outcome),
            Some(BotMode::Recover) => self.recover.outcome(action, outcome),
            Some(BotMode::Loot) => self.loot.outcome(action, outcome),
            Some(BotMode::Bless) => self.bless.outcome(action, outcome),
            Some(BotMode::Sneak) => self.sneak.outcome(action, outcome),
            Some(BotMode::Stash) => self.stash.outcome(action, outcome),
            // Idle's only action: a follower's bash at its leader's door.
            Some(BotMode::Idle) => self.bash_help.outcome(&outcome),
            _ => {}
        }
        // Flee broke off the fight it could not run from.
        if let Some(why) = self.flee.take_give_up() {
            return self.stop(&why, true);
        }
        self.settle()
    }

    /// The action in flight is done (the bot's or another's): a pending pause takes effect.
    pub fn settle(&mut self) -> Vec<Say> {
        let mut says = Vec::new();
        if let Some(why) = self.pausing.take() {
            self.paused(&why, &mut says);
        }
        says
    }

    /// When a wait ends, for the clock to wake the bot.
    pub fn wake(&self, now: Instant) -> Option<Instant> {
        self.recover
            .wake(now)
            .into_iter()
            .chain(self.flee.wake())
            .chain(self.fight.wake(now))
            .chain(self.bless.wake(now))
            .chain(self.sneak.wake(now))
            .chain(self.task.as_ref().and_then(|t| t.wake(now)))
            .chain(self.held_until.filter(|&t| t > now))
            .min()
    }

    /// The bot's walk ended, or its action was dropped, with no outcome to hand on: the mode
    /// decides again at the next tick.
    pub fn forget(&mut self) {
        self.acting = None;
    }

    /// What a mode is doing when its step does not say (C-046).
    fn default_doing(&self, mode: BotMode, step: &Step, v: &View) -> String {
        let walking = matches!(step.act, Some(Do::Walk(..)));
        match mode {
            BotMode::Flee => "fleeing".to_owned(),
            BotMode::Fight => match self.fight.target() {
                Some(t) => format!("attacking {t}"),
                None => "looking for a fight".to_owned(),
            },
            BotMode::Recover if walking => "walking to rest".to_owned(),
            BotMode::Recover if v.party.party_rest().is_some() => {
                "resting with the party".to_owned()
            }
            BotMode::Recover => "resting".to_owned(),
            BotMode::Loot => "picking up".to_owned(),
            BotMode::Stash => "stashing coins".to_owned(),
            BotMode::Bless => "blessing".to_owned(),
            BotMode::Sneak => "sneaking".to_owned(),
            BotMode::Task if walking => match v.party.following() {
                Some(leader) if v.party.rejoin().is_some() => format!("walking back to {leader}"),
                _ => "walking".to_owned(),
            },
            BotMode::Task | BotMode::Idle => match (v.party.following(), v.party.hold()) {
                (Some(leader), _) => format!("following {leader}"),
                (None, Some(_)) => "waiting for the party".to_owned(),
                _ => "waiting".to_owned(),
            },
        }
    }

    /// The leg Task mode asked for was not walked (a party hold, a sneak first): the Go to,
    /// or else the loop, that asked for it takes back the try (C-089).
    fn walk_deferred(&mut self) {
        if let Some(j) = &mut self.journey {
            j.walk_deferred();
        } else if let Some(t) = &mut self.task {
            t.walk_deferred();
        }
    }

    /// Decide: nothing is in flight, nothing is walking, and the game is at a prompt.
    pub fn tick(&mut self, v: &View) -> (Option<Do>, Vec<Say>) {
        let mut says = Vec::new();
        if self.state != BotState::Running || self.pausing.is_some() {
            return (None, says);
        }
        // Down or held after a refused move (C-083): a moment before the next decision, unless
        // there is a fight to take part in; no walk goes before then either way (C-108).
        if let Some(t) = self.held_until {
            if v.now >= t {
                self.held_until = None;
            } else if !v.engaged && v.presence.attackers.is_empty() {
                self.narrate("Can't move for now: waiting a moment".to_owned(), &mut says);
                return (None, says);
            }
        }
        // An ignored monster attacking: not fought back, said once while it attacks.
        self.ignoring.retain(|n| v.presence.ignored.contains(n));
        for name in &v.presence.ignored {
            if !self.ignoring.contains(name) {
                self.ignoring.push(name.clone());
                self.narrate(format!("Ignoring {name}: not fighting back"), &mut says);
            }
        }
        // A name two records share that no colour settles (C-129): not fought, said once.
        self.unsure.retain(|n| v.presence.here.contains(n));
        for name in &v.presence.here {
            if !self.unsure.contains(name)
                && v.presence.hint(name).is_none()
                && policy::ambiguous(&v.atlas.monsters, name)
            {
                self.unsure.push(name.clone());
                self.narrate(
                    format!(
                        "Not fighting {name}: two monsters share the name and the room did not show which"
                    ),
                    &mut says,
                );
            }
        }
        // A round of swings that is over counts now: it may be the stalemate's last.
        self.fight.settle(v.now);
        // Skips last while it stays in the room they were made in (C-094).
        self.fight.in_room(v.room);
        if let Some(name) = self.fight.take_stalemate() {
            self.stalemate(name, &mut says);
        }
        // A sneaker opens with a backstab (C-048); not sneaking after all, `bs` is a plain
        // attack, which is fine.
        self.fight.set_backstab(
            crate::sneak::Sneak::enabled(v) && v.settings.bool("combat.backstab"),
            self.sneak.on(),
        );
        if let Some(t) = &mut self.task {
            t.set_fighting(!self.combat_off);
            t.observe(v);
            // At the loop's first stop: its coins are hidden there, the party's with them
            // (C-092).
            if t.take_at_first() && v.settings.bool("cash.stash_on_loop") {
                self.stash_round += 1;
                self.stash.begin(t.home());
            }
            // Published while the leader is in the first stop's room, sure of it, whatever its
            // loop does: its hold keeps it there while the members hide theirs (C-093).
            self.stash_sure = t
                .first()
                .is_some_and(|k| crate::stash::sure_of(k, v.room, v.certain));
            // Recover rests from, and walks back to, the stop Task is at or walking to; with no
            // stop in reach it plays where it is (C-156).
            self.recover
                .set_home(v.room.filter(|_| t.stuck()).unwrap_or(t.home()));
        }
        // Moved by hand: the bot plays where the player took it.
        if let Some(here) = self.rehome.take() {
            if self.recover.home() != Some(here) {
                self.narrate(
                    format!("You moved: playing in {}", v.room_name(Some(here))),
                    &mut says,
                );
            }
            self.recover.set_home(here);
        }
        // Boss fight mode: the room it is in is home, so nothing walks it back anywhere.
        if self.boss
            && v.certain
            && let Some(here) = v.room
        {
            self.recover.set_home(here);
        }
        // A follower with its leader at the leader's first stop: its coins are hidden too, once
        // a round (C-092).
        if let Some((round, room)) = v.party.stash()
            && round > self.stash_followed
        {
            self.stash_followed = round;
            self.stash.begin_following(room);
        }
        self.stash.observe(v);
        if let Some(j) = &mut self.journey {
            j.observe(v);
            let (notes, done, name, to) =
                (j.take_notes(), j.take_done(), j.name().to_owned(), j.to());
            for note in notes {
                self.narrate(note, &mut says);
            }
            match done {
                // Over: it plays where it is.
                Some(why) => {
                    self.journey = None;
                    if let Some(here) = v.room {
                        self.recover.set_home(here);
                    }
                    if let Some(why) = why {
                        self.narrate_as(
                            format!("Not going to {name}: {why}; playing here"),
                            true,
                            &mut says,
                        );
                    }
                }
                None => self.recover.set_home(to),
            }
        }
        self.fight.set_passive(self.passive());
        let low = v.hp.is_some_and(|hp| hp < self.flee.below());
        self.fight
            .set_defend_only(low && !self.flee_on && !self.boss);
        if !self.leaving
            && let Some(home) = self.recover.find_home(v)
        {
            let name = v.room_name(Some(home));
            self.narrate(format!("Playing from {name}"), &mut says);
        }
        // Combat turned off in a fight (C-161): broken off once, as Flee breaks off a fight it
        // cannot run from; then nothing. Flee, wanting control, goes first.
        if std::mem::take(&mut self.break_off)
            && v.engaged
            && !self.leaving
            && self.flee.wants(v).filter(|_| self.may_flee()).is_none()
        {
            self.acting = Some(BotMode::Fight);
            self.doing = Some("breaking off".to_owned());
            self.narrate("Combat off: breaking off the fight".to_owned(), &mut says);
            return (Some(Do::Send(Action::new("break", Expect::Prompt))), says);
        }
        // A mode that finishes in its step (safe, rested, back home) hands over at once: the
        // stack is asked again, once.
        let fighting = v.engaged || !v.presence.attackers.is_empty();
        for _ in 0..2 {
            let (mut mode, reason) = if let Some(r) = self.flee.wants(v).filter(|_| self.may_flee())
            {
                (BotMode::Flee, r)
            } else if self.leaving {
                says.extend(self.stop("the gateway is logging off", false));
                return (None, says);
            } else if let Some(r) = self.loot.wants(v) {
                (BotMode::Loot, r)
            } else if let Some(r) = self.bless.wants(v).filter(|_| {
                if self.boss {
                    // No blessings in boss fight mode (C-100).
                    false
                } else if fighting {
                    self.fight.may_bless(v)
                } else {
                    self.recover.yields_to_bless(v)
                }
            }) {
                // A blessing that wore off goes ahead of a rest, the party's too; in a fight
                // (C-056) after a heal, and the fight goes on after it.
                if fighting {
                    self.fight.cast_mid_fight(v.now);
                }
                (BotMode::Bless, r)
            } else if let Some(r) = self
                .recover
                .wants(v)
                // A rest starts when the fight is over: not while a monster it would attack is
                // here, or before the look after a kill. One under way goes on (a monster that
                // walks in wakes it only by attacking); under the flee line Flee goes first.
                // Under way is the game's word, the prompt's `(Resting)`: a rest Recover
                // took on and has not begun, or one a cast or an attack ended, waits for the
                // fight like a new one (after a flee, say, beside a monster the party fights).
                // Rested, the walk home waits for the fight too.
                .filter(|_| (v.resting && self.recover.resting(v)) || self.fight.wants(v).is_none())
            {
                (BotMode::Recover, r)
            } else if let Some(r) = self.sneak.wants(v) {
                (BotMode::Sneak, r)
            } else if let Some(r) = self.fight.wants(v) {
                (BotMode::Fight, r)
            } else if let Some(r) = self.stash.wants(v) {
                // Nothing to fight: the coins are hidden before the loop goes on (C-092).
                (BotMode::Stash, r)
            } else if v.lost && v.room.is_none() {
                // Lost in the dark (C-128): no walk, back to the party or anywhere, until a room
                // it is shown places it again; a look now and then asks for one.
                (BotMode::Idle, "lost in the dark".to_owned())
            } else if !self.boss && v.party.rejoin().is_some_and(|k| v.room != Some(k)) {
                // Out of its party: back to the leader, the one walk a follower makes.
                (BotMode::Task, "walking back to the party".to_owned())
            } else if let Some(r) = self.journey.as_ref().and_then(|j| j.wants(v)) {
                (BotMode::Task, r)
            } else if let Some(r) = self.task.as_ref().and_then(|t| t.wants(v)) {
                (BotMode::Task, r)
            } else {
                (BotMode::Idle, "nothing to do".to_owned())
            };
            if mode != self.mode {
                tracing::info!(?mode, %reason, "the bot's mode");
                self.mode = mode;
            }
            let step = match mode {
                BotMode::Flee => self.flee.step(v),
                BotMode::Recover => self.recover.step(v),
                BotMode::Loot => self.loot.step(v),
                BotMode::Stash => self.stash.step(v),
                BotMode::Bless => self.bless.step(v),
                BotMode::Sneak => self.sneak.step(v),
                BotMode::Fight => {
                    let step = self.fight.step(v);
                    if let Some(name) = self.fight.take_cornered() {
                        self.cornered(name, &mut says);
                    }
                    step
                }
                BotMode::Task if let Some(to) = v.party.rejoin().filter(|k| v.room != Some(*k)) => {
                    let leader = v.party.following().unwrap_or("the leader");
                    Step::walk(to, format!("Walking back to {leader}"))
                }
                BotMode::Task if let Some(j) = &mut self.journey => j.step(v),
                BotMode::Task => {
                    let task = self.task.as_mut().expect("Task has a loop");
                    let step = task.step(v);
                    let (notes, rest) = (task.take_notes(), task.take_rest());
                    for note in notes {
                        self.narrate(note, &mut says);
                    }
                    if rest {
                        self.recover.after_flee();
                    }
                    step
                }
                BotMode::Idle if v.lost && v.room.is_none() => self.lost_step(v),
                BotMode::Idle if let Some(step) = self.bash_help.step(v) => step,
                // Blind with nothing else to do: a look now and then to see whether it can.
                BotMode::Idle if let Some(step) = self.fight.blind_look(v) => step,
                BotMode::Idle if self.fight.blind() => {
                    Step::wait("Fight: blind, waiting to see again")
                }
                BotMode::Idle if self.recover.stranded(v) => {
                    Step::wait("Rested; could not walk home, waiting here")
                }
                BotMode::Idle if let Some((home, name)) = self.recover.shunned(v) => {
                    Step::wait(format!(
                        "Waiting here: {name} was last seen in {}",
                        v.room_name(Some(home))
                    ))
                }
                BotMode::Idle if self.combat_off && self.boss => {
                    Step::wait("Boss fight: standing here, fighting nothing (Combat is off)")
                }
                BotMode::Idle => Step::wait(format!("Waiting here{}", self.fighting_nothing())),
            };
            // A follower goes where its leader takes it: none of its own modes walks it, Flee
            // aside (docs/plan/10-party-play.md §5).
            let rejoining = v.party.rejoin().is_some() && mode == BotMode::Task;
            // A leg held back is not a leg walked: the Go to or loop that asked for it does
            // not count it among the walks that ended elsewhere (C-089).
            let held = self.held_until.is_some_and(|t| v.now < t);
            let step = match (&step.act, v.party.following(), v.party.hold()) {
                // Held after a refused move (C-108): a fight may go on, a walk may not; Flee's
                // too would only be refused again.
                (Some(Do::Walk(..)), _, _) if held => {
                    if mode == BotMode::Task {
                        self.walk_deferred();
                    }
                    Step::wait("Can't move for now: waiting a moment")
                }
                (Some(Do::Walk(..)), Some(leader), _) if mode != BotMode::Flee && !rejoining => {
                    if mode == BotMode::Task {
                        self.walk_deferred();
                    }
                    Step::wait(format!("Following {leader}: staying with the party"))
                        .doing(format!("following {leader}"))
                }
                // A leader holds its loop or Go to while a member walks back (C-041).
                (Some(Do::Walk(..)), _, Some(why)) if mode == BotMode::Task && !rejoining => {
                    self.walk_deferred();
                    Step::wait(why.to_owned()).doing("waiting for the party")
                }
                _ => step,
            };
            // Boss fight mode moves nothing (C-100): a walk any mode asks for waits here.
            let step = if self.boss && matches!(step.act, Some(Do::Walk(..))) {
                if mode == BotMode::Recover {
                    self.recover.walk_deferred();
                }
                Step::wait("Boss fight: staying here")
            } else {
                step
            };
            // A sneaker sneaks before a move it makes itself; Flee never waits (C-048).
            let step = if matches!(step.act, Some(Do::Walk(..))) && mode != BotMode::Flee {
                if self.sneak.before_move(v) {
                    match mode {
                        BotMode::Recover => self.recover.walk_deferred(),
                        BotMode::Task if !rejoining => self.walk_deferred(),
                        _ => {}
                    }
                    mode = BotMode::Sneak;
                    self.mode = mode;
                    self.sneak.step(v)
                } else {
                    if crate::sneak::Sneak::enabled(v)
                        && let Some(note) = self.sneak.unsneaked()
                    {
                        self.narrate_as(note, true, &mut says);
                    }
                    step
                }
            } else {
                step
            };
            let finished = step.act.is_none()
                && match mode {
                    BotMode::Flee => !self.flee.busy(),
                    BotMode::Recover => !self.recover.busy(),
                    _ => false,
                };
            if step.act.is_some() {
                self.acting = Some(mode);
            }
            self.doing = Some(
                step.doing
                    .clone()
                    .unwrap_or_else(|| self.default_doing(mode, &step, v)),
            );
            if finished && mode == BotMode::Flee && !self.leaving {
                self.recover.after_flee();
            }
            self.narrate_as(step.narration, step.warn, &mut says);
            // Away from (or cornered by) a monster it does not fight: the loop goes on from the
            // next stop, and Recover walks there, not back.
            if mode == BotMode::Flee
                && self.flee.take_forced_done()
                && let Some(t) = &mut self.task
            {
                t.move_on(v);
                self.recover.set_home(t.home());
                for note in t.take_notes() {
                    self.narrate(note, &mut says);
                }
            }
            if step.act.is_none()
                && let Some(why) = self.flee.take_give_up()
            {
                says.extend(self.stop(&why, true));
                return (None, says);
            }
            if !finished {
                return (step.act, says);
            }
        }
        (None, says)
    }
}
