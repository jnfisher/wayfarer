//! Typed events: the events the character model reads, with numbers as numbers and lists split
//! (docs/plan/03-engine.md section 2). A thin layer over [`Event`]: `Parser::feed` is unchanged,
//! and [`GameEvent::from_event`] never fails; anything it does not type is [`GameEvent::Other`]
//! with the event kept.
//!
//! The status-screen variants are named after their patterns (`st_name` is `StatusName`).
//! Several patterns capture some values in unnamed groups (`st_str`, `st_int`, `st_wil`,
//! `st_picklocks`, `st_traps`, and the skill at the end of `st_race`, `st_class`, `st_hits` and
//! `st_mana`), so `Event.fields` lacks them; those are read from `Event.line` here.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use regex::Regex;

use crate::event::{Event, Value};
use crate::helpers::{
    Carried, Exit, NameColour, parse_also_here_coloured, parse_carrying, parse_exits,
};

/// Which prompt form a prompt was read in (`set statline`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromptForm {
    /// `[HP=../MA=..]:` (statline ON or FULL).
    Std,
    /// The player's `set statline custom` template.
    Custom,
    /// Any bracketed `[...hp=...]:`.
    Generic,
    /// Statline OFF: `>`.
    Off,
}

/// The resting mark of a prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rest {
    Awake,
    Resting,
    Meditating,
}

/// Mana or Kai (a Mystic's or Ninja's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManaKind {
    Mana,
    Kai,
}

/// Why the game refused a move (`kb/screen-patterns.md` "Movement results").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// `There is no exit in that direction!`: for an exit the data has, the believed position
    /// is wrong (`kb/pitfalls.md` 34).
    NoExit,
    /// `You have progressed too far ...`.
    LevelHigh,
    /// `You have not progressed far enough ...`.
    LevelLow,
    /// `You are not permitted in that room!`.
    NotPermitted,
    /// `You may not go through this exit!` (class and race exits among others).
    Forbidden,
    /// `You are too good/evil to go through this exit!`.
    Alignment,
    NeedSpell,
    NeedItem,
    /// `You do not have enough to cover the toll ...`.
    TollShort,
    /// `You may not pass through that exit at this point in time.`
    Timed,
    /// `You may not enter that room while in combat.` (or during a retaliation period).
    Combat,
    /// `You are not healthy enough to enter that room.`
    Unhealthy,
    /// `... must purchase the ... before you may move through this exit.`
    Purchase,
    /// `There is a closed door in that direction!` (a shut Key exit, or while dragging).
    ClosedDoor,
    /// `You can't seem to move anywhere!` (knocked flat, held, entangled) or `You are too
    /// stunned to move anywhere!`: the character can't move for now (`kb/grouping.md` "Can't
    /// move", LJNUTIL.C:2792-2800).
    CantMove,
}

impl Refusal {
    /// The refusal a movement event names, if it is one.
    pub fn of(name: &str) -> Option<Refusal> {
        Some(match name {
            "no_exit" => Refusal::NoExit,
            "exit_level_high" => Refusal::LevelHigh,
            "exit_level_low" => Refusal::LevelLow,
            "not_permitted" => Refusal::NotPermitted,
            "exit_forbidden" => Refusal::Forbidden,
            "exit_alignment" => Refusal::Alignment,
            "need_spell" => Refusal::NeedSpell,
            "need_item" => Refusal::NeedItem,
            "toll_short" => Refusal::TollShort,
            "exit_timed" => Refusal::Timed,
            "exit_combat" => Refusal::Combat,
            "exit_unhealthy" => Refusal::Unhealthy,
            "exit_purchase" => Refusal::Purchase,
            "door_closed_drag" => Refusal::ClosedDoor,
            "cant_move" | "stunned" => Refusal::CantMove,
            _ => return None,
        })
    }

    /// A few words for a narration: "no exit", "level too high", ...
    pub fn describe(self) -> &'static str {
        match self {
            Refusal::NoExit => "no exit",
            Refusal::LevelHigh => "level too high",
            Refusal::LevelLow => "level too low",
            Refusal::NotPermitted => "not permitted",
            Refusal::Forbidden => "forbidden",
            Refusal::Alignment => "wrong alignment",
            Refusal::NeedSpell => "needs a spell",
            Refusal::NeedItem => "needs an item",
            Refusal::TollShort => "toll not covered",
            Refusal::Timed => "closed at this time",
            Refusal::Combat => "not while in combat",
            Refusal::Unhealthy => "not healthy enough",
            Refusal::Purchase => "not purchased",
            Refusal::ClosedDoor => "a closed door",
            Refusal::CantMove => "can't move for now (knocked down, held or stunned)",
        }
    }
}

/// A party member's battle line, as `par` shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rank {
    Front,
    Mid,
    Back,
}

/// A monster's blow at the character (C-124): its damage, or how it did none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blow {
    /// `mon_hits_you`: damage done.
    Hit(i64),
    /// `mon_miss_you`: it missed.
    Miss,
    /// `mon_dodge_you`: the character dodged.
    Dodged,
    /// `mon_deflect_you`: the armour took it all.
    Deflected,
}

/// The events the character model needs, typed; `Other` for the rest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GameEvent {
    /// Every value is optional: the standard prompt has no maxima (they come from `st` or a
    /// custom statline), statline OFF has nothing, and a custom template has what it names.
    /// `resting` is `None` when the form does not show it.
    Prompt {
        hp: Option<i64>,
        hp_max: Option<i64>,
        mana: Option<i64>,
        mana_max: Option<i64>,
        mana_kind: Option<ManaKind>,
        resting: Option<Rest>,
        form: PromptForm,
        /// Custom statlines (`%x`, `%c`) and generic `exp=`/`cash=` forms.
        exp: Option<i64>,
        wealth: Option<i64>,
    },

    /// `st_name`: `Name: Kasimir Drakemoor   Lives/CP:  9/12`.
    StatusName {
        name: String,
        lives: Option<i64>,
        cp: Option<i64>,
    },
    /// `st_race`: `Race: Kang   Exp: 1712   Perception: 33`.
    StatusRace {
        race: String,
        exp: Option<i64>,
        perception: Option<i64>,
    },
    /// `st_class`: `Class: Witchunter Level: 2   Stealth: 0`.
    StatusClass {
        class: String,
        level: Option<i64>,
        stealth: Option<i64>,
    },
    /// `st_hits`: `Hits: 48/56   Armour Class: 19/1   Thievery: 0`.
    StatusHits {
        hp: Option<i64>,
        hp_max: Option<i64>,
        ac: Option<i64>,
        dr: Option<i64>,
        thievery: Option<i64>,
    },
    /// `st_mana`: `Mana: * 9/9   Spellcasting: 40   Traps: 0`.
    StatusMana {
        kind: Option<ManaKind>,
        mana: Option<i64>,
        mana_max: Option<i64>,
        spellcasting: Option<i64>,
        traps: Option<i64>,
    },
    /// `st_str`, `st_int`, `st_wil`, `st_picklocks`, `st_traps`: the line's stats and skills as
    /// labelled (`Strength`, `Agility`, `Tracking`, `Martial Arts`, `MagicRes`, ...).
    StatusStat {
        stats: Vec<(String, i64)>,
    },
    /// `health`: `Health: 48/56 [85%]   Mana: 9/9 [100%]`.
    Health {
        hp: Option<i64>,
        hp_max: Option<i64>,
        mana: Option<i64>,
        mana_max: Option<i64>,
    },
    /// `exp`: `Exp: 346 Level: 1 Exp needed for next level: 1304 (1650) [21%]`.
    ExpScreen {
        exp: Option<i64>,
        level: Option<i64>,
        needed: Option<i64>,
        next_total: Option<i64>,
        percent: Option<i64>,
    },

    RoomTitle {
        title: String,
    },
    RoomExits {
        exits: Vec<Exit>,
    },
    /// `The room is very dark - you can't see anything` (or pitch black).
    RoomDark,

    /// A move the game did not take (the refusals of `kb/screen-patterns.md` "Movement
    /// results").
    MoveRefused {
        reason: Refusal,
    },
    /// `door_closed`: a move into a shut door or gate. `The door is Closed!` (capital C) is
    /// shut and unlocked, `The door is closed!` locked (`kb/navigation.md`).
    DoorClosed {
        locked: bool,
    },
    /// `door_opened` (`The door is now open.`) and `door_already_open`.
    DoorOpened,
    /// `door_locked`: `open` on a locked door (`The door is locked.`).
    OpenRefused,
    /// `bash_ok` (`You bashed the door open.`) or `bash_fail`.
    BashResult {
        ok: bool,
    },
    /// The answer to `search <dir>`: `search_found_exit` (`You found an exit to the north!`)
    /// or `search_nothing_dir` (`You notice nothing different to the north.`). `dir` as the
    /// game names it: `north`, ..., `up` (`upwards`, `above you`), `down`.
    SearchResult {
        found: bool,
        dir: String,
    },

    /// `room_also_here`: who else is in the room, as listed. `players` are the capitalised
    /// single words (a named monster looks the same: check the monster names); `monsters` the
    /// rest, with their adjectives (`large giant rat`).
    AlsoHere {
        players: Vec<String>,
        monsters: Vec<String>,
        /// What each monster's colour says of its alignment, one for one with `monsters`
        /// (C-129); `None` when the line's colours were not kept.
        colours: Vec<Option<NameColour>>,
    },
    /// `monster_arrives` (the monster's own text) or `monster_arrives_generic`: a monster came
    /// in. `name` as shown, without its article (`thin giant rat`).
    MonsterArrives {
        name: String,
    },
    /// `monster_leaves` or `monster_leaves_generic`.
    MonsterLeaves {
        name: String,
    },
    /// Someone attacked this character: `attacks_you` (`moves to attack you!`), or a monster's
    /// blow, miss, dodge or deflect at it (`mon_hits_you`, `mon_miss_you`, ... and the built-in
    /// forms). `name` without its article.
    AttackedBy {
        name: String,
        /// How a monster's blow at the character came out (C-124); None for `attacks_you`.
        blow: Option<Blow>,
    },
    /// `target_missing`: `You do not see rat here!` (`target` empty for `You don't see your
    /// target here!`).
    YouDoNotSee {
        target: String,
    },
    /// `no_effect_weapon`: `Your weapon has no effect against this monster!`.
    NoEffect,
    /// `rest_sick`: `You are too sick to rest!` (poisoned; or to meditate).
    TooSick,

    CombatEngaged,
    CombatOff,
    /// `you_hit`: the character's own blow did damage (`You smack giant rat for 4 damage!`).
    /// `target` as shown, without an article. `crit`: `You critically smack …`; `backstab`:
    /// `You surprise smack …`, a backstab that landed.
    YouHit {
        target: String,
        damage: i64,
        crit: bool,
        backstab: bool,
    },
    /// `you_miss` (`You swipe at thin carrion beast!`) or `you_dodged` (`You swing at orc who
    /// dodges your attack!`, `dodged`): the character's own swing did nothing.
    YouMiss {
        target: String,
        dodged: bool,
    },
    /// `you_glance`: the character's own swing hit, but the target's armour took all the
    /// damage (`Your swing at gigantic black ooze hits, but glances off its armour.`).
    SwingGlanced {
        target: String,
    },
    /// `monster_death`: a monster's death text, with the monsters that text belongs to (one
    /// text can be several monsters'; the line does not say which).
    MonsterDeath {
        monsters: Vec<String>,
    },
    ExpGain {
        amount: i64,
    },
    /// `took_damage`: `You took 3 damage.` (blows from monsters are `mon_hits_you`, in `Other`).
    TookDamage {
        amount: i64,
    },
    /// `healed_paid`: a healer healed every wound.
    Healed,
    /// `rest_start`, `meditate_start`.
    Resting {
        meditating: bool,
    },
    /// `meditate_done`. The game prints nothing when plain resting ends; the prompt's resting
    /// mark going away is the sign.
    RestEnd,

    /// `drops_unconscious`: someone (this character or another) dropped to the ground.
    Unconscious {
        who: String,
    },
    /// `you_killed`: `You have been killed!`.
    YouKilled,
    /// `lives_left` (`You have 8 lives left.`) and `no_lives`.
    Dead {
        lives_left: Option<i64>,
    },
    /// `st_poisoned`: `You are Poisoned!` on the status screen.
    Poisoned,
    /// `cured_paid`: a healer cured the poisoning.
    Cured,
    /// `poison_tick`: `You feel ill.`
    PoisonTick,
    /// `blind`: `You are blind.` in place of a room (a move, a `look`), or `You are blind!` as
    /// the blindness lands on the character (`landed`), which says nothing of a room (C-155).
    Blind {
        landed: bool,
    },
    Stunned,

    /// `room_items`: `You notice 9 copper farthings, torch here.`: the coins on the floor, by
    /// the name the game gives them (`gold crowns`).
    RoomItems {
        coins: BTreeMap<String, u64>,
        /// The other things lying there, counted.
        items: Vec<Carried>,
        /// The corpses lying there (Quicksilver 1.20.7: `Kasimir's corpse`, at the end of the
        /// line), by their owner's first name. Not items: `get` takes nothing of them; `loot`
        /// does.
        corpses: Vec<String>,
    },
    /// `took_item`: `You took torch.`
    ItemTaken {
        item: String,
    },
    /// `wear_ok`: `You are now wearing padded vest.`
    Worn {
        item: String,
    },
    /// `wield_ok`: `You are now holding quarterstaff.`
    Wielded {
        item: String,
    },
    /// `bought`: `You just bought torch for 2 silver nobles, 5 copper farthings.`, the price in
    /// copper.
    Bought {
        item: String,
        copper: u64,
    },
    /// `buy_not_here`, `buy_unknown` or `buy_poor`: the shop would not sell it (`not_here`: out of
    /// stock or not sold, `unknown`: no such item, `poor`: cannot afford it).
    BuyRefused {
        why: &'static str,
    },
    /// `learn_scroll`: `You read scroll of mend and learn the spell mend.`
    Learned {
        spell: String,
    },
    /// `already_known`: `You realize that you already know this scroll!`
    AlreadyKnown,
    /// `learn_spell_refused`: `You don't know what to do with this!`
    LearnRefused,
    /// `bank_balance`, its `On deposit:` line: the balance, in copper.
    Deposit {
        copper: u64,
    },
    /// `bank_withdraw`: `You withdrew 500 copper farthings.`
    Withdrew {
        copper: u64,
    },
    /// `trained`: `You hand over 5 silver nobles and you receive training to attain level 2.`,
    /// the fee in copper.
    Trained {
        copper: u64,
    },
    /// The trainer would not train: `no_exp` (`You do not have the required experience to train
    /// yet!`), `no_money`, `wrong_room` (not a trainer, or another class's), `band` (the next
    /// level is outside what the trainer teaches) or `capped`.
    TrainRefused {
        why: &'static str,
    },
    /// `inv_keys` / `inv_no_keys`: the keys carried, by name, one entry a copy (`You have the
    /// following keys: brass key, 3 bone keys.` is a brass key and three bone keys).
    Keys {
        keys: Vec<String>,
    },
    /// `wear_fail`: `You may not wear that item!`, `You have no more room to wear that item!`
    /// or `<item> may not be worn!`.
    WearFailed,
    /// `weapon_forbidden`: `You may not use that weapon.` or `<item> is not a weapon!`.
    NotWielded,
    /// `picked_up_coins`: `You picked up 9 copper farthings`.
    CoinsPicked {
        n: u64,
        coin: String,
    },
    /// `hid_item` with coins: `You hid 76 gold crowns.` (a hidden item is `Other`).
    CoinsHidden {
        n: u64,
        coin: String,
    },
    /// `too_much`: `You cannot carry that much!`
    CannotCarry,
    /// `spells_columns`: the header of the `spells` list, whose rows follow.
    SpellsHeader,
    /// `spell_row`: `  1   2    vine  vine strike`.
    SpellRow {
        level: i64,
        mana: i64,
        short: String,
        name: String,
    },
    /// `spells_none`: `You have no spells.`
    SpellsNone,
    /// `spell_cast_you` or `you_cast_generic` with damage: `You cast vine strike at acid slime for 7 damage!`
    SpellCast {
        spell: String,
        target: Option<String>,
        damage: i64,
    },
    /// `spell_strike`: a spell's damage line whose caster's text is, letter for letter, its
    /// room's text (`Forked lightning streaks out and fries orc for 31 damage!`), so the line
    /// cannot say whose cast it was: the character's or another's. `spells` are every spell
    /// that prints this text; the brain settles whose it was from the lines before (C-159).
    /// `target` is `None` for an area spell's line.
    SpellStrike {
        spells: Vec<String>,
        target: Option<String>,
        damage: i64,
    },
    /// `spell_start`: a spell's starting line to its caster (`You call down forked
    /// lightning!`, ability 120), printed before its strikes. `spells` are every spell that
    /// starts with this text.
    SpellStart {
        spells: Vec<String>,
    },
    /// `shield_hit`: the character's damage shield answering a blow (`The flames about you
    /// burn orc for 6 damage!`, ability 137's first text). The damage another's shield does
    /// to the character (its second text) is `TookDamage`.
    ShieldHit {
        target: String,
        damage: i64,
    },
    /// The character's own cast that did no damage: a blessing or a heal, by the spell's own
    /// message (`You cast ethereal shield, and a shimmering field forms about you.`) or the
    /// generic one (`You cast blur on Penny!`, message 17, which reads as `mon_hits_you`).
    YouCast {
        spell: String,
    },
    /// `no_mana`: `You do not have enough mana to cast that spell.`
    NoMana,
    /// `already_this_round`: one general spell per round.
    AlreadyCast,
    /// `cast_resisted`: `You attempt to cast mmis at orc, but the spell is resisted.`
    CastResisted,
    /// `cast_fail`: `You attempt to cast vine strike, but fail.`
    CastFailed {
        spell: String,
    },

    /// `sneak_attempt`: `Attempting to sneak...`, with `You don't think you're sneaking.` on
    /// the same line when the character's perception caught a failure (`failed`). A failure
    /// can also go unnoticed and print nothing more (LJNCMDA.C:2900-2921).
    SneakAttempt {
        failed: bool,
    },
    /// The character is not sneaking: `sneak_fail` (`You don't think you're sneaking.` on a
    /// line of its own), `sneak_off` (`You are no longer sneaking.`) or `made_sound` (`You make
    /// a sound as you enter the room!`, a sneaking move that was noticed).
    NotSneaking,
    /// `sneak_not_now` (`You may not sneak right now!`, just attacked) or `must_wait` (`You
    /// must wait before you may do that!`, a command delay running).
    SneakRefused,
    /// `sneaking`: `Sneaking...`, a sneaking follower moved by its leader.
    StillSneaking,

    /// `invited_follow`: `Penny has invited you to follow her.` (silvermere names the leader by
    /// first name and the rest by pronoun).
    PartyInvited {
        leader: String,
    },
    /// `you_invited`: `You have invited Lauren to follow you.`
    PartyInviteSent {
        name: String,
    },
    /// `following`: `You are now following Penny` (silvermere sends no full stop).
    PartyFollowing {
        leader: String,
    },
    /// `follower_joined`: `Lauren started to follow you.`
    PartyFollowerJoined {
        name: String,
    },
    /// `unfollowed`: `You are no longer following Penny.`
    PartyLeft {
        leader: String,
    },
    /// `follower_removed`: `Faye has been removed from your followers.`
    PartyFollowerRemoved {
        name: String,
    },
    /// `invite_needed`: `You must be invited first!`
    PartyMustBeInvited,
    /// `rank_moved`, the character's own: `You have moved to the front ranks of your group.`
    RankMoved {
        rank: Rank,
    },
    /// `rank_moved`, another member's: `Lauren just moved to the back rank in your group.`
    PartyMemberRanked {
        name: String,
    },
    /// `rank_refused`: `You are the only one in the front rank.  You may not leave.`, `You may
    /// not enter the backrank of your own party.` (the leader), or not enough left in front.
    RankRefused,
    /// `follow_leader`: ` -- Following your Party leader north --`: the game moved a follower.
    PartyMoved {
        dir: String,
    },
    /// `following` on the `par` screen: `You are following Penny.`
    ParFollowing {
        leader: String,
    },
    /// `party_header`: `The following people are in your travel party:`; the rows follow.
    ParHeader,
    /// `party_none`: `You are not in a party at the present time.`; the character's own row
    /// follows.
    ParNone,
    /// `party_row`: `  Lauren Phillips   (Cleric)   [M:100%] [H: 81%] R - Midrank`, or
    /// `  Manuel Ferrera   (Bard)   [Invited]`. `mana` and `hp` in per cent (`-10` is -100% or
    /// worse: the game prints three characters); `resting` is the `R`.
    ParRow {
        name: String,
        class: Option<String>,
        mana: Option<i64>,
        hp: Option<i64>,
        resting: bool,
        rank: Option<Rank>,
        invited: bool,
        /// Quicksilver 1.20.7: the ward this member guards, from `Brannoc Stone guards Mirelle`
        /// in the name column.
        guards: Option<String>,
    },

    /// `inv_carrying` (and `inv_nothing`, empty): coins by name and items.
    Inventory {
        coins: BTreeMap<String, u64>,
        items: Vec<Carried>,
    },
    /// `inv_wealth`: the total, in copper farthings.
    Wealth {
        coins: i64,
    },
    /// `inv_encumbrance`: `Encumbrance: 520/3792 - None [13%]`.
    Encumbrance {
        current: Option<i64>,
        max: Option<i64>,
        level: String,
        percent: Option<i64>,
    },

    /// Quicksilver 1.20 (`docs/kb/quicksilver-1.20.md` "Lines"). Each has a prefix no stock
    /// line has, so these come only from a 1.20 server. `None` for a person is the character.
    ///
    /// `opportunist_you`/`_room`/`_victim`: a Thief's normal hit found an opening, for `damage`
    /// more on top of the hit line just before it. Not a blow: no hit, swing or crit of its own.
    /// `target` `None` is the character (PvP).
    Opening {
        who: Option<String>,
        target: Option<String>,
        verb: String,
        damage: i64,
    },
    /// `weave_*` (1.20): a hybrid's normal hit wove its best attack spell into the target as a
    /// free volley, `damage` summed (0 possible: resistance zeroed it). `resisted`: the
    /// `weave_resisted_*` forms, one resist roll for the whole proc, no damage. Spell damage,
    /// never a blow. `target` `None` is the character.
    Weave {
        who: Option<String>,
        target: Option<String>,
        spell: String,
        damage: i64,
        resisted: bool,
    },
    /// `guard_intercept_*` (1.20): a guard took a monster's melee blow meant for its ward; the
    /// stock hit or miss line that follows names the guard. `guard` `None`: the character
    /// intercepted; `ward` `None`: the blow was meant for the character.
    Intercept {
        guard: Option<String>,
        monster: String,
        ward: Option<String>,
    },
    /// `guard_start_*` and `guard_stop_*` (1.20): `on` started or stopped guarding. `guard`
    /// `None`: the character guards `ward`; `ward` `None`: someone guards the character.
    Guarding {
        guard: Option<String>,
        ward: Option<String>,
        on: bool,
    },
    /// The game would not take `guard` (1.20): `not_guarding` (`guard` alone with no ward),
    /// `not_here`, `not_party` (`<Name> is not in your party.`) or `self` (1.20.0 also refused
    /// `resting`; a guard lasts through rests since 1.20.7).
    GuardRefused {
        why: &'static str,
    },
    /// `loot_you` (1.20.7): `You loot Kasimir's corpse.`, the owner's first name. What was taken
    /// follows as `took_item` (`You took 3 gold crowns, quarterstaff.`).
    Looted {
        owner: String,
    },
    /// `loot_dropped` / `loot_kept` (1.20.7): what the looter could not carry, `floor` when it
    /// fell to the floor (`Too heavy to carry, left on the floor: platemail armour.`), else
    /// still on the corpse (`No room on the floor, still on the corpse: ...`).
    LootLeft {
        items: Vec<String>,
        floor: bool,
    },
    /// `loot_no_corpse` (1.20.7): `There is no corpse here to loot.`
    NoCorpse,
    /// `look_weapon_strreq` (1.20): `It requires 75 strength to wield well (you have 92).`
    StrRequirement {
        required: i64,
        have: i64,
    },
    /// `regen_<family>_<kind>` (1.20): a regen-line spell's line. `family`: `attunement`,
    /// `devotion`, `communion` or `song`; `kind`: `cast` (the caster's own), `room` (`who`
    /// cast one), `ends` (the caster's wore off) or `status` (the status screen shows it on).
    RegenLine {
        family: String,
        kind: String,
        who: Option<String>,
    },

    /// A line nothing recognised (category `unclassified`).
    Unknown {
        line: String,
    },
    /// Every other event, as the parser gave it.
    Other(Event),
}

/// A number from a field: an integer, or text such as `"48"` or `"1,304"`.
/// One entry of the key list as the keys it stands for: the game counts copies of a key
/// together and writes " 3 Iron Keys", the count first and an "s" added to the name whatever it
/// ends in (LJNDISP.C `display_users_keys`).
fn key_copies(entry: &str) -> Vec<String> {
    let entry = entry.trim();
    if entry.is_empty() {
        return Vec::new();
    }
    if let Some((n, name)) = entry.split_once(' ')
        && let Ok(n) = n.parse::<usize>()
        && n >= 2
    {
        let name = name.strip_suffix('s').unwrap_or(name);
        return vec![name.to_owned(); n];
    }
    vec![entry.to_owned()]
}

fn int(ev: &Event, name: &str) -> Option<i64> {
    match ev.field(name)? {
        Value::Int(n) => Some(*n),
        Value::Text(s) => parse_int(s),
        _ => None,
    }
}

fn parse_int(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.contains(',') {
        s.replace(',', "").parse().ok()
    } else {
        s.parse().ok()
    }
}

/// Coins by the game's name (`gold crowns`) in copper.
fn coins_copper(coins: &BTreeMap<String, u64>) -> u64 {
    coins
        .iter()
        .map(|(name, n)| {
            let unit = match name.split_whitespace().next().unwrap_or_default() {
                "runic" => 1_000_000,
                "platinum" => 10_000,
                "gold" => 100,
                "silver" => 10,
                _ => 1,
            };
            n * unit
        })
        .sum()
}

/// `76 gold crowns`, the item of a `You hid ...` line, as a count and the coin's name; `None`
/// for an item (`torch`) or a coin the game does not hide by count.
fn hidden_coins(item: &str) -> Option<(u64, String)> {
    const COINS: [&str; 5] = [
        "runic coin",
        "platinum piece",
        "gold crown",
        "silver noble",
        "copper farthing",
    ];
    let (n, coin) = item.trim().split_once(' ')?;
    let n = n.parse::<u64>().ok()?;
    COINS
        .iter()
        .any(|c| coin.starts_with(c))
        .then(|| (n, coin.to_owned()))
}

/// A list field, empty when there is none.
fn list(ev: &Event, name: &str) -> Vec<String> {
    match ev.field(name) {
        Some(Value::List(v)) => v.clone(),
        _ => Vec::new(),
    }
}

fn text(ev: &Event, name: &str) -> String {
    ev.text(name).unwrap_or_default().to_owned()
}

/// `Label: 79`, `Label: * 9`, `Martial Arts:   0`: every labelled number on a status line.
fn labelled_rx() -> &'static Regex {
    static RX: OnceLock<Regex> = OnceLock::new();
    RX.get_or_init(|| {
        Regex::new(r"(?P<label>[A-Z][A-Za-z]*(?: [A-Z][A-Za-z]*)?):\s*\*?\s*(?P<n>-?\d[\d,]*)")
            .expect("compiles")
    })
}

fn labelled(line: &str) -> Vec<(String, i64)> {
    labelled_rx()
        .captures_iter(line)
        .filter_map(|c| Some((c["label"].to_owned(), parse_int(&c["n"])?)))
        .collect()
}

/// The number labelled `label` on the line.
fn skill(ev: &Event, label: &str) -> Option<i64> {
    labelled(&ev.line)
        .into_iter()
        .find_map(|(l, n)| (l == label).then_some(n))
}

fn mana_kind(s: Option<&str>) -> Option<ManaKind> {
    match s? {
        "MA" | "Mana" => Some(ManaKind::Mana),
        "KAI" | "Kai" => Some(ManaKind::Kai),
        _ => None,
    }
}

/// A player named in a field, `None` when the line has no such field (the character itself).
fn person(ev: &Event, field: &str) -> Option<String> {
    ev.text(field)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// A monster's name as a line shows it, without the article a sentence starts with (`The
/// large giant rat`, `A thin giant rat`).
fn monster_name(ev: &Event, field: &str) -> String {
    let name = ev.text(field).unwrap_or_default().trim();
    ["The ", "the ", "An ", "an ", "A ", "a "]
        .iter()
        .find_map(|a| name.strip_prefix(a))
        .unwrap_or(name)
        .to_owned()
}

fn prompt(ev: &Event) -> GameEvent {
    let form = match ev.text("form") {
        Some("custom") => PromptForm::Custom,
        Some("generic") => PromptForm::Generic,
        Some("off") => PromptForm::Off,
        _ => PromptForm::Std,
    };
    let resting = match ev.field("state") {
        Some(Value::Text(s)) if s == "Meditating" => Some(Rest::Meditating),
        Some(Value::Text(s)) if s == "Resting" => Some(Rest::Resting),
        Some(_) => Some(Rest::Awake),
        None => None,
    };
    GameEvent::Prompt {
        hp: int(ev, "hp"),
        hp_max: int(ev, "maxhp"),
        mana: int(ev, "mana"),
        mana_max: int(ev, "maxmana"),
        mana_kind: mana_kind(ev.text("mtype")),
        resting,
        form,
        exp: int(ev, "exp"),
        wealth: int(ev, "wealth"),
    }
}

impl GameEvent {
    /// Type an event. Total: anything not typed here is `Other`, with the event.
    pub fn from_event(ev: &Event) -> GameEvent {
        use GameEvent as G;
        if ev.cat == "unclassified" {
            return G::Unknown {
                line: ev.line.clone(),
            };
        }
        match ev.name.as_str() {
            "prompt" => prompt(ev),
            "st_name" => G::StatusName {
                name: text(ev, "name"),
                lives: int(ev, "lives"),
                cp: int(ev, "cp"),
            },
            "st_race" => G::StatusRace {
                race: text(ev, "race"),
                exp: int(ev, "exp"),
                perception: skill(ev, "Perception"),
            },
            "st_class" => G::StatusClass {
                class: text(ev, "cls"),
                level: int(ev, "level"),
                stealth: skill(ev, "Stealth"),
            },
            "st_hits" => G::StatusHits {
                hp: int(ev, "hp"),
                hp_max: int(ev, "maxhp"),
                ac: int(ev, "ac"),
                dr: int(ev, "dr"),
                thievery: skill(ev, "Thievery"),
            },
            "st_mana" => G::StatusMana {
                kind: mana_kind(ev.text("mtype")),
                mana: int(ev, "mana"),
                mana_max: int(ev, "maxmana"),
                spellcasting: skill(ev, "Spellcasting"),
                traps: skill(ev, "Traps"),
            },
            "st_str" | "st_int" | "st_wil" | "st_picklocks" | "st_traps" => G::StatusStat {
                stats: labelled(&ev.line),
            },
            "health" => G::Health {
                hp: int(ev, "hp"),
                hp_max: int(ev, "maxhp"),
                mana: int(ev, "mana"),
                mana_max: int(ev, "maxmana"),
            },
            "exp" => G::ExpScreen {
                exp: int(ev, "exp"),
                level: int(ev, "level"),
                needed: int(ev, "left"),
                next_total: int(ev, "total"),
                percent: int(ev, "pct"),
            },
            "room_title" => G::RoomTitle {
                title: text(ev, "name"),
            },
            "room_exits" => G::RoomExits {
                exits: parse_exits(ev.text("exits").unwrap_or_default()),
            },
            "room_dark" => G::RoomDark,
            "door_closed" => G::DoorClosed {
                locked: !ev.line.contains("is Closed!"),
            },
            "door_opened" | "door_already_open" => G::DoorOpened,
            "door_locked" => G::OpenRefused,
            "bash_ok" => G::BashResult { ok: true },
            "bash_fail" => G::BashResult { ok: false },
            "search_found_exit" | "search_nothing_dir" => G::SearchResult {
                found: ev.name == "search_found_exit",
                dir: match ev.text("dir") {
                    Some(d) if !d.is_empty() => d.to_ascii_lowercase(),
                    _ if ev.line.contains("upwards") || ev.line.contains("above you") => {
                        "up".to_owned()
                    }
                    _ => "down".to_owned(),
                },
            },
            name if Refusal::of(name).is_some() => G::MoveRefused {
                reason: Refusal::of(name).expect("a refusal"),
            },
            "room_also_here" => {
                let who = ev.text("who").unwrap_or_default();
                // The line's colours, at offsets into the list (C-129).
                let at = ev.line.find(who).unwrap_or(0);
                let mut colours: Vec<(usize, String)> = Vec::new();
                for (o, p) in &ev.colours {
                    if *o <= at {
                        colours.clear();
                        colours.push((0, p.clone()));
                    } else {
                        colours.push((o - at, p.clone()));
                    }
                }
                let (players, monsters) = parse_also_here_coloured(who, &colours)
                    .into_iter()
                    .partition::<Vec<_>, _>(|p| p.player);
                G::AlsoHere {
                    players: players.into_iter().map(|p| p.name).collect(),
                    colours: monsters.iter().map(|p| p.colour).collect(),
                    monsters: monsters.into_iter().map(|p| p.name).collect(),
                }
            }
            "monster_arrives" | "monster_arrives_generic" => G::MonsterArrives {
                name: monster_name(ev, "mon"),
            },
            "monster_leaves" | "monster_leaves_generic" => G::MonsterLeaves {
                name: monster_name(ev, "mon"),
            },
            "attacks_you" => G::AttackedBy {
                name: monster_name(ev, "who"),
                blow: None,
            },
            // A spellcasting monster's attack slot names a spell message (17 for the dark
            // priest, 18 for an attack spell), whose first text is the caster's own line: "You
            // cast bless on Aldric!" is the character's cast, not a blow, and "You cast
            // stonestrike on giant bat for 22 damage!" its attack spell landing.
            "mon_hits_you" if ev.line.trim_start().starts_with("You cast ") => {
                match int(ev, "dmg") {
                    Some(damage) => G::SpellCast {
                        spell: text(ev, "mon"),
                        target: ev.text("s2").map(str::to_owned).filter(|t| !t.is_empty()),
                        damage,
                    },
                    None => G::YouCast {
                        spell: text(ev, "mon"),
                    },
                }
            }
            "mon_hits_you"
            | "mon_hits_you_generic"
            | "mon_miss_you"
            | "mon_dodge_you"
            | "mon_deflect_you"
            | "mon_miss_builtin"
            | "mon_dodge_builtin"
            | "mon_deflect_builtin" => G::AttackedBy {
                name: monster_name(ev, "mon"),
                blow: match ev.name.as_str() {
                    "mon_hits_you" | "mon_hits_you_generic" => int(ev, "dmg").map(Blow::Hit),
                    "mon_dodge_you" | "mon_dodge_builtin" => Some(Blow::Dodged),
                    "mon_deflect_you" | "mon_deflect_builtin" => Some(Blow::Deflected),
                    _ => Some(Blow::Miss),
                },
            },
            "target_missing" => G::YouDoNotSee {
                target: text(ev, "target"),
            },
            "no_effect_weapon" => G::NoEffect,
            "rest_sick" => G::TooSick,
            "combat_engaged" => G::CombatEngaged,
            "combat_off" => G::CombatOff,
            "you_hit" => match int(ev, "dmg") {
                Some(damage) => G::YouHit {
                    target: monster_name(ev, "target"),
                    damage,
                    crit: !text(ev, "crit").is_empty(),
                    backstab: !text(ev, "surprise").is_empty(),
                },
                None => G::Other(ev.clone()),
            },
            "opportunist_you" | "opportunist_room" | "opportunist_victim" => match int(ev, "dmg") {
                Some(damage) => G::Opening {
                    who: person(ev, "who"),
                    target: (ev.name != "opportunist_victim").then(|| monster_name(ev, "target")),
                    verb: text(ev, "verb"),
                    damage,
                },
                None => G::Other(ev.clone()),
            },
            name @ ("weave_you"
            | "weave_room"
            | "weave_victim"
            | "weave_resisted_you"
            | "weave_resisted_room"
            | "weave_resisted_victim") => {
                let resisted = name.starts_with("weave_resisted");
                let damage = if resisted { Some(0) } else { int(ev, "dmg") };
                // The pattern's lazy spell group stops at the first ` into `; a spell whose name
                // has ` into ` in it splits on the last (`docs/kb/quicksilver-1.20.md`).
                let (spell, target) = match ev.text("target") {
                    Some(t) => match t.rsplit_once(" into ") {
                        Some((more, t)) => (
                            format!("{} into {more}", text(ev, "spell")),
                            Some(t.to_owned()),
                        ),
                        None => (text(ev, "spell"), Some(t.to_owned())),
                    },
                    None => (text(ev, "spell"), None),
                };
                let target = target.map(|t| {
                    ["The ", "the ", "An ", "an ", "A ", "a "]
                        .iter()
                        .find_map(|a| t.trim().strip_prefix(a))
                        .unwrap_or(t.trim())
                        .to_owned()
                });
                match damage {
                    Some(damage) => G::Weave {
                        who: person(ev, "who"),
                        target,
                        spell,
                        damage,
                        resisted,
                    },
                    None => G::Other(ev.clone()),
                }
            }
            "guard_intercept_you" | "guard_intercept_ward" | "guard_intercept_room" => {
                G::Intercept {
                    guard: person(ev, "guard"),
                    monster: monster_name(ev, "mon"),
                    ward: person(ev, "ward"),
                }
            }
            "guard_start_you" | "guard_start_ward" | "guard_stop_you" | "guard_stop_ward" => {
                G::Guarding {
                    guard: person(ev, "guard"),
                    ward: person(ev, "ward"),
                    on: ev.name.starts_with("guard_start"),
                }
            }
            "guard_not_guarding" => G::GuardRefused {
                why: "not_guarding",
            },
            "guard_not_here" => G::GuardRefused { why: "not_here" },
            "guard_not_party" => G::GuardRefused { why: "not_party" },
            "guard_self" => G::GuardRefused { why: "self" },
            "loot_you" => G::Looted {
                owner: text(ev, "owner"),
            },
            "loot_dropped" | "loot_kept" => G::LootLeft {
                items: text(ev, "items")
                    .split(", ")
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect(),
                floor: ev.name == "loot_dropped",
            },
            "loot_no_corpse" => G::NoCorpse,
            name if name.starts_with("regen_") => match name[6..].split_once('_') {
                Some((family, kind)) => G::RegenLine {
                    family: family.to_owned(),
                    kind: kind.to_owned(),
                    who: person(ev, "who"),
                },
                None => G::Other(ev.clone()),
            },
            "look_weapon_strreq" => match (int(ev, "str"), int(ev, "have")) {
                (Some(required), Some(have)) => G::StrRequirement { required, have },
                _ => G::Other(ev.clone()),
            },
            "you_miss" | "you_dodged" => G::YouMiss {
                target: monster_name(ev, "target"),
                dodged: ev.name == "you_dodged",
            },
            "you_glance" => G::SwingGlanced {
                target: monster_name(ev, "target"),
            },
            "monster_death" => G::MonsterDeath {
                monsters: list(ev, "monsters"),
            },
            "spell_strike" => match int(ev, "dmg") {
                Some(damage) => G::SpellStrike {
                    spells: list(ev, "spells"),
                    target: ev
                        .text("target")
                        .map(str::to_owned)
                        .filter(|t| !t.is_empty()),
                    damage,
                },
                None => G::Other(ev.clone()),
            },
            "spell_start" => G::SpellStart {
                spells: list(ev, "spells"),
            },
            "shield_hit" => match int(ev, "dmg") {
                Some(damage) => G::ShieldHit {
                    target: text(ev, "target"),
                    damage,
                },
                None => G::Other(ev.clone()),
            },
            "shield_stings_you" => match int(ev, "dmg") {
                Some(amount) => G::TookDamage { amount },
                None => G::Other(ev.clone()),
            },
            "exp_gain" => match int(ev, "exp") {
                Some(amount) => G::ExpGain { amount },
                None => G::Other(ev.clone()),
            },
            "took_damage" => match int(ev, "dmg") {
                Some(amount) => G::TookDamage { amount },
                None => G::Other(ev.clone()),
            },
            "healed_paid" => G::Healed,
            "rest_start" => G::Resting { meditating: false },
            "meditate_start" => G::Resting { meditating: true },
            "meditate_done" => G::RestEnd,
            "drops_unconscious" => G::Unconscious {
                who: text(ev, "who"),
            },
            "you_killed" => G::YouKilled,
            "lives_left" => G::Dead {
                lives_left: int(ev, "lives"),
            },
            "no_lives" => G::Dead {
                lives_left: Some(0),
            },
            "st_poisoned" => G::Poisoned,
            "cured_paid" => G::Cured,
            "poison_tick" => G::PoisonTick,
            "blind" => G::Blind {
                landed: ev.line.trim_end().ends_with('!'),
            },
            "room_items" => {
                let (coins, items) = parse_carrying(ev.text("items").unwrap_or_default());
                // A corpse (1.20.7) lies among the items as `Kasimir's corpse`: not a thing to
                // `get`.
                let (corpses, items): (Vec<Carried>, Vec<Carried>) = items
                    .into_iter()
                    .partition(|c| c.name.ends_with("'s corpse"));
                let corpses = corpses
                    .into_iter()
                    .map(|c| c.name.trim_end_matches("'s corpse").to_owned())
                    .collect();
                G::RoomItems {
                    coins,
                    items,
                    corpses,
                }
            }
            "took_item" => G::ItemTaken {
                item: text(ev, "item"),
            },
            "wear_ok" => G::Worn {
                item: text(ev, "item"),
            },
            "wield_ok" => G::Wielded {
                item: text(ev, "item"),
            },
            "bought" => G::Bought {
                item: text(ev, "item"),
                copper: coins_copper(&parse_carrying(ev.text("price").unwrap_or_default()).0),
            },
            "buy_not_here" => G::BuyRefused { why: "not_here" },
            "buy_unknown" => G::BuyRefused { why: "unknown" },
            "buy_poor" => G::BuyRefused { why: "poor" },
            "learn_scroll" => G::Learned {
                spell: text(ev, "spell"),
            },
            "already_known" => G::AlreadyKnown,
            "learn_spell_refused" | "use_unknown" => G::LearnRefused,
            "bank_balance" => match ev.text("dep") {
                Some(dep) => G::Deposit {
                    copper: coins_copper(&parse_carrying(dep).0),
                },
                None => G::Other(ev.clone()),
            },
            "bank_withdraw" => G::Withdrew {
                copper: int(ev, "n").map_or(0, |n| u64::try_from(n).unwrap_or(0)),
            },
            "trained" => G::Trained {
                copper: coins_copper(&parse_carrying(ev.text("paid").unwrap_or_default()).0),
            },
            "train_no_exp" => G::TrainRefused { why: "no_exp" },
            "train_no_money" => G::TrainRefused { why: "no_money" },
            "train_wrong_room" => G::TrainRefused { why: "wrong_room" },
            "train_level_band" => G::TrainRefused { why: "band" },
            "train_capped" => G::TrainRefused { why: "capped" },
            "inv_keys" => G::Keys {
                keys: ev
                    .text("keys")
                    .unwrap_or_default()
                    .split(", ")
                    .flat_map(key_copies)
                    .collect(),
            },
            "inv_no_keys" => G::Keys { keys: Vec::new() },
            "wear_fail" => G::WearFailed,
            "weapon_forbidden" => G::NotWielded,
            "picked_up_coins" => match int(ev, "n") {
                Some(n) => G::CoinsPicked {
                    n: u64::try_from(n).unwrap_or(0),
                    coin: text(ev, "coin"),
                },
                None => G::Other(ev.clone()),
            },
            "hid_item" => match hidden_coins(&text(ev, "item")) {
                Some((n, coin)) => G::CoinsHidden { n, coin },
                None => G::Other(ev.clone()),
            },
            "too_much" => G::CannotCarry,
            "spells_columns" => G::SpellsHeader,
            "spell_row" => match (int(ev, "level"), int(ev, "mana")) {
                (Some(level), Some(mana)) => G::SpellRow {
                    level,
                    mana,
                    short: text(ev, "short"),
                    name: text(ev, "name"),
                },
                _ => G::Other(ev.clone()),
            },
            "spells_none" => G::SpellsNone,
            // The spell's own message (`spell_cast_you`, from the spell records' texts) or the
            // generic one.
            "you_cast_generic" | "spell_cast_you" => match int(ev, "dmg") {
                Some(damage) => G::SpellCast {
                    spell: text(ev, "spell"),
                    target: ev
                        .text("target")
                        .map(str::to_owned)
                        .filter(|t| !t.is_empty()),
                    damage,
                },
                None => G::YouCast {
                    spell: text(ev, "spell"),
                },
            },
            "no_mana" => G::NoMana,
            "already_this_round" => G::AlreadyCast,
            "cast_fail" => G::CastFailed {
                spell: text(ev, "spell"),
            },
            "cast_resisted" => G::CastResisted,
            "sneak_attempt" => G::SneakAttempt {
                failed: ev
                    .text("rest")
                    .is_some_and(|r| r.contains("don't think you're sneaking")),
            },
            "sneak_fail" | "sneak_off" | "made_sound" => G::NotSneaking,
            "sneak_not_now" | "must_wait" => G::SneakRefused,
            "sneaking" => G::StillSneaking,
            "inv_carrying" => {
                let (coins, items) = parse_carrying(ev.text("items").unwrap_or_default());
                G::Inventory { coins, items }
            }
            "inv_nothing" => G::Inventory {
                coins: BTreeMap::new(),
                items: Vec::new(),
            },
            "inv_wealth" => match int(ev, "copper") {
                Some(coins) => G::Wealth { coins },
                None => G::Other(ev.clone()),
            },
            "inv_encumbrance" => G::Encumbrance {
                current: int(ev, "cur"),
                max: int(ev, "max"),
                level: text(ev, "level"),
                percent: int(ev, "pct"),
            },
            "invited_follow" if ev.text("what") == Some("follow") => G::PartyInvited {
                leader: text(ev, "who"),
            },
            "you_invited" if ev.line.ends_with("to follow you.") => G::PartyInviteSent {
                name: text(ev, "who"),
            },
            "following" if ev.line.starts_with("You are now") => G::PartyFollowing {
                leader: text(ev, "who"),
            },
            "following" => G::ParFollowing {
                leader: text(ev, "who"),
            },
            "follower_joined" => G::PartyFollowerJoined {
                name: text(ev, "who"),
            },
            "unfollowed" => G::PartyLeft {
                leader: text(ev, "who"),
            },
            "follower_removed" => G::PartyFollowerRemoved {
                name: text(ev, "who"),
            },
            "invite_needed" => G::PartyMustBeInvited,
            "rank_moved" => match ev.text("rank") {
                Some(r) => G::RankMoved {
                    rank: match r {
                        "front" => Rank::Front,
                        "back" => Rank::Back,
                        _ => Rank::Mid,
                    },
                },
                None => G::PartyMemberRanked {
                    name: text(ev, "who"),
                },
            },
            "rank_refused" => G::RankRefused,
            "follow_leader" => G::PartyMoved {
                dir: text(ev, "dir").to_ascii_lowercase(),
            },
            "party_header" => G::ParHeader,
            "party_none" => G::ParNone,
            "party_row" => par_row(ev),
            _ => G::Other(ev.clone()),
        }
    }
}

/// A `par` row: a member with its class, mana, HP, rest mark and rank, or an invitation.
fn par_row(ev: &Event) -> GameEvent {
    if let Some(invited) = ev.text("invited") {
        // `Manuel Ferrera   (Bard)`: the name, then the class in brackets.
        let (name, class) = match invited.rsplit_once('(') {
            Some((name, class)) => (name, Some(class.trim_end_matches(')').trim().to_owned())),
            None => (invited, None),
        };
        return GameEvent::ParRow {
            name: name.trim().to_owned(),
            class,
            mana: None,
            hp: None,
            resting: false,
            rank: None,
            invited: true,
            guards: None,
        };
    }
    // ` R - Frontrank`: the rest mark before the dash, the rank after it.
    let flags = ev.text("flags").unwrap_or_default();
    let (mark, rank) = flags.split_once('-').unwrap_or((flags, ""));
    // 1.20.7: a guard's name column reads `Brannoc Stone guards Mirelle`.
    let name = text(ev, "name");
    let (name, guards) = match name.split_once(" guards ") {
        Some((n, ward)) if !ward.trim().is_empty() => {
            (n.trim().to_owned(), Some(ward.trim().to_owned()))
        }
        _ => (name, None),
    };
    GameEvent::ParRow {
        name,
        class: ev.text("cls").map(str::to_owned),
        mana: int(ev, "mpct"),
        hp: int(ev, "hpct"),
        resting: mark.trim() == "R",
        rank: match rank.trim() {
            "Frontrank" => Some(Rank::Front),
            "Midrank" => Some(Rank::Mid),
            "Backrank" => Some(Rank::Back),
            _ => None,
        },
        invited: false,
        guards,
    }
}

impl From<&Event> for GameEvent {
    fn from(ev: &Event) -> Self {
        GameEvent::from_event(ev)
    }
}
