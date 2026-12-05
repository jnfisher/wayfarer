//! The bot's policies (docs/plan/03-engine.md section 4): pure functions of the state, the
//! world pack and the constants below, with no clock and nothing sent.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use wayfarer_parse::helpers::NameColour;
use wayfarer_world::{
    ExitType, Gate, Key, LockState, MonsterRule, MonsterRules, Monsters, Traveller, distances,
    huntable, is_evil,
};

use crate::brain::Atlas;

// The thresholds of docs/plan/04-settings.md section 3 at their defaults. The brain reads the
// settings `health.flee_below_hp`, `health.rest_below_hp` and `health.rest_until_hp`
// (`wayfarer-settings`); these are what it falls back to without a world pack, and the
// defaults those settings declare.

/// Recover takes control below this much HP (per cent of the maximum).
pub const REST_BELOW: i32 = 60;
/// Recover rests until this much HP.
pub const REST_UNTIL: i32 = 85;
/// Flee takes control below this much HP (per cent of the maximum). A plain percentage: the
/// plan's "twice the hardest hit this fight" was dropped (John, 2026-10-19). `wayfarer brain
/// --flee-below` overrides it for the live check only.
pub const FLEE_BELOW: i32 = 25;
/// Rooms Flee runs through while followed before it turns and fights: the default of
/// `health.flee_rooms`.
pub const FLEE_HOPS: u32 = 6;
/// How long Flee waits at the prompt after a hop for a monster to follow
/// (`kb/navigation.md` "Leaving a room": a follower comes in straight after).
pub const FLEE_WATCH: Duration = Duration::from_millis(1500);
/// How far Recover walks to rest out of a room that spawns monsters.
pub const QUIET_WITHIN: u32 = 5;
/// `rest` sent this many times without a `(Resting)` prompt: wait before trying again.
pub const REST_TRIES: u32 = 3;
/// How long Recover waits after `You are too sick to rest!` (a poison tick is 30 s) or a
/// `rest` that would not take.
pub const REST_WAIT: Duration = Duration::from_secs(30);
/// Auto-combat can end without `*Combat Off*` (`kb/pitfalls.md` 42): this long with no combat
/// line (two 5 s rounds and some) and the character counts as out of combat. The same goes for
/// a combat state the brain has not seen yet.
pub const COMBAT_QUIET: Duration = Duration::from_secs(12);

/// HP as a whole per cent of the maximum; `None` until both are known.
pub fn hp_percent(hp: Option<i32>, hp_max: Option<i32>) -> Option<i32> {
    match (hp, hp_max) {
        (Some(hp), Some(max)) if max > 0 => Some((i64::from(hp) * 100 / i64::from(max)) as i32),
        _ => None,
    }
}

/// A name's last word (`large giant rat` is `rat`): what the dark's ghosts are matched by
/// (C-133), and the word an attack sends when nothing before the monster shares it.
pub fn attack_word(name: &str) -> &str {
    name.split_whitespace().last().unwrap_or(name)
}

/// Whether the game takes `typed` for the monster `name` (`ljnsame`, `kb/combat.md` "Naming a
/// monster"): `typed` is the start of the name from one of its words on, case not counting.
/// So `young red` is `nasty young red dragon`, and `oung` is not.
pub fn names(typed: &str, name: &str) -> bool {
    let (typed, name) = (typed.trim().to_lowercase(), name.to_lowercase());
    if typed.is_empty() {
        return false;
    }
    let mut rest = name.as_str();
    loop {
        if rest.starts_with(&typed) {
            return true;
        }
        match rest.find(char::is_whitespace) {
            Some(i) => rest = rest[i..].trim_start(),
            None => return false,
        }
    }
}

/// The word an attack on `name` sends in `room` (C-136): the game gives an attack to the first
/// monster in the room its word fits, so `a dragon` beside an adult red dragon listed first is
/// the adult's, whatever the bot meant. The last word when no monster before it in the room
/// answers to that (`large giant rat` is `rat`, as it always was); else the shortest run of
/// whole words in the name that none before it answers to, on a tie the later one. When every
/// run fits one before it (the same name twice), the last word: the first of the two is as
/// good.
pub fn target_word(name: &str, room: &[String]) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let last = attack_word(name).to_owned();
    let before: &[String] = room
        .iter()
        .position(|n| n.eq_ignore_ascii_case(name))
        .map_or(room, |i| &room[..i]);
    if !before.iter().any(|n| names(&last, n)) {
        return last;
    }
    let mut best: Option<String> = None;
    for start in (0..words.len()).rev() {
        for end in (start + 1)..=words.len() {
            let run = words[start..end].join(" ");
            if before.iter().any(|n| names(&run, n)) {
                continue;
            }
            if best.as_ref().is_none_or(|b| run.len() < b.len()) {
                best = Some(run);
            }
        }
    }
    best.unwrap_or(last)
}

/// The alignments of `ALIGNMENTS`: Good, Evil, Chaotic Evil, Neutral, Lawful Good, Neutral
/// Evil, Lawful Evil.
const NEUTRAL: i64 = 3;
const LAWFUL_GOOD: i64 = 4;
const LAWFUL_EVIL: i64 = 6;

/// Whether a record of `alignment` can be the monster a name's colour showed (C-129): cyan is
/// Good or Neutral; grey is Lawful Good, or Lawful Evil to an outlaw viewer (40 evil points or
/// more); the names colour is every evil alignment but, to the viewer under 40, Lawful Good is
/// grey and so not it, while to an outlaw Lawful Evil is grey and Lawful Good takes its place.
pub fn fits(alignment: i64, colour: NameColour, outlaw: bool) -> bool {
    match colour {
        NameColour::GoodOrNeutral => alignment == 0 || alignment == NEUTRAL,
        NameColour::Lawful => alignment == if outlaw { LAWFUL_EVIL } else { LAWFUL_GOOD },
        NameColour::Evil => {
            if outlaw {
                alignment == LAWFUL_GOOD || (is_evil(alignment) && alignment != LAWFUL_EVIL)
            } else {
                is_evil(alignment)
            }
        }
    }
}

/// A monster the bot fights: the records its name finds (adjectives stripped) are all worth
/// hunting, evil and not an NPC (`kb/pitfalls.md` 1: skip a name any of whose records isn't).
/// With the colour its name had in the room view (C-129), only the records of an alignment
/// that colour shows count, when there are any: the asylum's crazed lunatic (Neutral Evil) in
/// magenta is fought though the slums' (Neutral) shares its name. The viewer is taken for one
/// under 40 evil points: the brain does not read them yet.
pub fn hostile(monsters: &Monsters, name: &str, hint: Option<NameColour>) -> bool {
    let records = monsters.by_name(name);
    if records.is_empty() {
        return false;
    }
    if let Some(colour) = hint {
        let shown: Vec<_> = records
            .iter()
            .copied()
            .filter(|m| fits(m.alignment, colour, false))
            .collect();
        if !shown.is_empty() {
            return shown.into_iter().all(huntable);
        }
    }
    records.into_iter().all(huntable)
}

/// A name two or more records share, some worth fighting and some not: hostile only when the
/// room view's colour settles it (C-129).
pub fn ambiguous(monsters: &Monsters, name: &str) -> bool {
    let records = monsters.by_name(name);
    records.iter().any(|m| huntable(m)) && !records.iter().all(|m| huntable(m))
}

/// Nothing in the room the bot would go for (`here` as the room showed it): between fights.
pub fn quiet(
    monsters: &Monsters,
    rules: &MonsterRules,
    here: &[String],
    colours: &BTreeMap<String, NameColour>,
) -> bool {
    target(monsters, rules, here, &[], &BTreeSet::new(), colours).is_none()
}

/// Whether the name seen (`fat giant rat`) is one of the monsters `names` (`giant rat`).
pub fn is_one_of(monsters: &Monsters, seen: &str, names: &[String]) -> bool {
    monsters
        .by_name(seen)
        .iter()
        .any(|m| names.iter().any(|n| n.eq_ignore_ascii_case(&m.name)))
}

/// A monster to attack first (C-075): a rule says *attack first*, or no rule names it and it
/// is a boss (one alive at a time, back hours after a kill). A boss the player ignores, or one
/// the player switched the default off for, is not.
pub fn is_first(monsters: &Monsters, rules: &MonsterRules, name: &str) -> bool {
    match rules.explicit(name) {
        Some(MonsterRule::First) => true,
        None => monsters.boss_named(name),
        Some(_) => false,
    }
}

/// What to attack: a hostile monster to attack first ([`is_first`]: a boss, by default), in the
/// order the room lists them, whatever else attacks; else one that is attacking the character;
/// else the first hostile one listed here. Never one on the skip list (the game refused it, or
/// its attacks went unanswered), and never one the rules *ignore*, even when it attacks
/// (C-073: the bot keeps going).
pub fn target<'a>(
    monsters: &Monsters,
    rules: &MonsterRules,
    here: &'a [String],
    attackers: &'a [String],
    skip: &BTreeSet<String>,
    colours: &BTreeMap<String, NameColour>,
) -> Option<&'a str> {
    let fightable = |n: &&str| {
        !skip.contains(*n)
            && hostile(monsters, n, colours.get(&n.to_lowercase()).copied())
            && rules.rule_for(n) != Some(MonsterRule::Ignore)
    };
    let first = here
        .iter()
        .chain(attackers)
        .map(String::as_str)
        .filter(fightable)
        .find(|n| is_first(monsters, rules, n));
    let attacker = || attackers.iter().map(String::as_str).find(fightable);
    first
        .or_else(attacker)
        .or_else(|| here.iter().map(String::as_str).find(fightable))
}

/// Monsters come to the room: the spawn pass makes some there, or it holds a monster worth
/// hunting. A room the belief is not sure of counts as one (docs/brain.md "Fight here").
pub fn spawns_here(atlas: &Atlas, room: Option<Key>, certain: bool) -> bool {
    let Some(node) = room.filter(|_| certain).and_then(|k| atlas.graph.node(k)) else {
        return true;
    };
    node.spawns || atlas.monsters.hunt_room(&node.room)
}

/// Where to rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestAt {
    Here,
    /// This room spawns; this one, within [`QUIET_WITHIN`] steps, does not.
    Walk(Key),
    /// This room spawns and no quiet room is near.
    HereAnyway,
}

/// Rest here if the room is quiet or `quiet_room` is off (`health.rest_quiet_room`), else in
/// the nearest quiet room within [`QUIET_WITHIN`] steps (the lowest key among the nearest;
/// never a room the pack has no name for, a player's house), else here anyway.
pub fn rest_at(
    atlas: &Atlas,
    room: Option<Key>,
    certain: bool,
    t: &Traveller,
    quiet_room: bool,
) -> RestAt {
    if !quiet_room || !spawns_here(atlas, room, certain) {
        return RestAt::Here;
    }
    let Some(from) = room else {
        return RestAt::HereAnyway;
    };
    let mut near: Vec<(u32, Key)> = distances(&atlas.graph, from, QUIET_WITHIN, t)
        .into_iter()
        .filter(|&(k, d)| {
            d > 0
                && !spawns_here(atlas, Some(k), true)
                && atlas
                    .graph
                    .room(k)
                    .is_some_and(|r| !r.name.trim().is_empty())
        })
        .map(|(k, d)| (d, k))
        .collect();
    near.sort_unstable();
    near.first()
        .map_or(RestAt::HereAnyway, |&(_, k)| RestAt::Walk(k))
}

/// `room.flags`: a protected room (`RF_PROTECTED`, MAJORMUD.H:60). Entering one is refused
/// while in combat ("You may not enter that room while in combat.", LJNUTIL.C:2575).
const PROTECTED: i64 = 0x01;

/// An exit Flee may leave by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    pub dir: u8,
    pub to: Key,
    /// A door or gate, with its state as last known (open or closed, never locked).
    pub door: Option<LockState>,
    /// Nothing spawns in the room it leads to.
    pub quiet: bool,
    /// The room it leads to is a dead end, or a pocket of one or two rooms: from there
    /// Flee could only come back this way ([`leads_on`]). A monster that follows in corners
    /// the character there.
    pub dead_end: bool,
}

/// How many steps beyond an exit's room Flee looks for a way on.
const WAY_ON_STEPS: u32 = 3;
/// The rooms Flee must reach within [`WAY_ON_STEPS`] beyond an exit's room, not back through
/// the room it leaves, for that exit to lead on.
const WAY_ON_ROOMS: usize = 3;

/// Whether Flee may take exit `e`, and the door's state if it has one: plain, or a door or
/// gate not known (or, unseen, packed) locked; never one in `blocked`, a gated exit, or a Text,
/// Hidden, Action or other exit that needs more than a direction.
fn flee_door(
    e: &wayfarer_world::Edge,
    blocked: &BTreeSet<(Key, u8)>,
    doors: &BTreeMap<(Key, u8), LockState>,
) -> Option<Option<LockState>> {
    if e.gate != Gate::None || blocked.contains(&(e.from, e.dir)) {
        return None;
    }
    match e.kind {
        ExitType::Normal
        | ExitType::BlockGuard
        | ExitType::MapChange
        | ExitType::Ticket
        | ExitType::UserCount
        | ExitType::Delay => Some(None),
        ExitType::Door | ExitType::Gate => match doors.get(&(e.from, e.dir)).copied().or(e.door) {
            Some(LockState::Locked) | None => None,
            state => Some(state),
        },
        _ => None,
    }
}

/// Whether room `to`, entered from `from`, leads on: within [`WAY_ON_STEPS`] steps of it,
/// by exits Flee could take and not back through `from`, there are at least
/// [`WAY_ON_ROOMS`] other rooms. A dead end does not (Dark Cave, Barracks, whose one exit is
/// the way in), nor does a pocket of two rooms off a corridor.
pub fn leads_on(
    atlas: &Atlas,
    from: Key,
    to: Key,
    blocked: &BTreeSet<(Key, u8)>,
    doors: &BTreeMap<(Key, u8), LockState>,
) -> bool {
    let mut seen = BTreeSet::from([from, to]);
    let mut edge = vec![to];
    for _ in 0..WAY_ON_STEPS {
        let mut next = Vec::new();
        for k in edge {
            for e in atlas.graph.edges(k) {
                if flee_door(e, blocked, doors).is_some()
                    && atlas.graph.contains(e.to)
                    && seen.insert(e.to)
                {
                    next.push(e.to);
                }
            }
        }
        // `seen` holds `from` and `to` besides the rooms beyond.
        if seen.len() - 2 >= WAY_ON_ROOMS {
            return true;
        }
        edge = next;
    }
    false
}

/// The exits to flee by from `room`, best first: plain exits that lead on ([`leads_on`]) to
/// rooms that spawn nothing, then those to rooms that spawn, then plain exits into a dead end
/// (quiet first), then doors and gates in the same order. Within each, a room that is not
/// protected comes first (a protected one refuses a character in combat), then the
/// direction's order. Never one in `blocked` (refused this session), a gated exit, a Text,
/// Hidden, Action or other exit that needs more than a direction, or a door known (or,
/// unseen, packed) locked: `doors` holds the states seen this session, over the pack's. Empty
/// when the belief is not sure of the room.
pub fn flee_exits(
    atlas: &Atlas,
    room: Option<Key>,
    certain: bool,
    blocked: &BTreeSet<(Key, u8)>,
    doors: &BTreeMap<(Key, u8), LockState>,
) -> Vec<Candidate> {
    let Some(from) = room.filter(|_| certain) else {
        return Vec::new();
    };
    // A door, a dead end, spawns, protected, the direction: the lowest first.
    type Rank = (bool, bool, bool, bool, u8);
    let mut ranked: Vec<(Rank, Candidate)> = atlas
        .graph
        .edges(from)
        .iter()
        .filter_map(|e| {
            let door = flee_door(e, blocked, doors)?;
            let to = atlas.graph.node(e.to)?;
            let quiet = !spawns_here(atlas, Some(e.to), true);
            let dead_end = !leads_on(atlas, from, e.to, blocked, doors);
            let protected = to.room.flags & PROTECTED != 0;
            let c = Candidate {
                dir: e.dir,
                to: e.to,
                door,
                quiet,
                dead_end,
            };
            Some(((door.is_some(), dead_end, !quiet, protected, e.dir), c))
        })
        .collect();
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().map(|(_, c)| c).collect()
}

/// The directions that are a way out ([`flee_exits`]) of every room in `rooms`: where a flee
/// can go when the belief is not sure which of them this is (C-142). Empty when they share
/// none, or `rooms` is empty.
pub fn shared_flee_dirs(
    atlas: &Atlas,
    rooms: &BTreeSet<Key>,
    blocked: &BTreeSet<(Key, u8)>,
    doors: &BTreeMap<(Key, u8), LockState>,
) -> BTreeSet<u8> {
    rooms
        .iter()
        .map(|&k| {
            flee_exits(atlas, Some(k), true, blocked, doors)
                .iter()
                .map(|c| c.dir)
                .collect::<BTreeSet<u8>>()
        })
        .reduce(|a, b| a.intersection(&b).copied().collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hp_percent_floors_and_needs_the_maximum() {
        assert_eq!(hp_percent(Some(28), Some(35)), Some(80));
        assert_eq!(hp_percent(Some(27), Some(35)), Some(77));
        assert_eq!(hp_percent(Some(-5), Some(35)), Some(-14));
        assert_eq!(hp_percent(Some(28), None), None);
        assert_eq!(hp_percent(None, Some(35)), None);
        assert_eq!(hp_percent(Some(1), Some(0)), None);
    }

    #[test]
    fn a_room_is_quiet_with_nothing_the_bot_would_fight() {
        let mk = |n: i64, name: &str| wayfarer_world::pack::Monster {
            number: n,
            name: name.into(),
            level: 1,
            exp: 9,
            max_hp: 5,
            mon_type: 6,
            gen_index: 1,
            alignment: 2,
            raw: String::new(),
        };
        let monsters = Monsters::new(vec![mk(1, "giant rat")]);
        let none = MonsterRules::default();
        let never = MonsterRules::new([("giant rat", MonsterRule::Ignore)]);
        let here = vec!["fat giant rat".to_owned()];
        assert!(quiet(&monsters, &none, &[], &BTreeMap::new()));
        assert!(!quiet(&monsters, &none, &here, &BTreeMap::new()));
        // A rat it ignores leaves the room quiet.
        assert!(quiet(&monsters, &never, &here, &BTreeMap::new()));
    }

    #[test]
    fn the_rules_keep_some_monsters_from_being_attacked() {
        let mk = |n: i64, name: &str| wayfarer_world::pack::Monster {
            number: n,
            name: name.into(),
            level: 1,
            exp: 9,
            max_hp: 5,
            mon_type: 6,
            gen_index: 1,
            alignment: 2,
            raw: String::new(),
        };
        let monsters = Monsters::new(vec![mk(1, "giant rat"), mk(2, "kobold"), mk(3, "orc")]);
        let rules = MonsterRules::new([
            ("giant rat", MonsterRule::Ignore),
            ("orc", MonsterRule::Ignore),
            ("kobold", MonsterRule::Avoid),
        ]);
        let none = BTreeSet::new();
        let s = |v: &[&str]| v.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
        let here = s(&["fat giant rat", "orc", "kobold"]);
        // Ignored monsters are passed over; avoid is fought.
        assert_eq!(
            target(&monsters, &rules, &here, &[], &none, &BTreeMap::new()),
            Some("kobold")
        );
        assert_eq!(
            target(&monsters, &rules, &here[..2], &[], &none, &BTreeMap::new()),
            None
        );
        // An ignored monster that attacks is not fought back; one it does fight is.
        let rat = s(&["fat giant rat"]);
        assert_eq!(
            target(&monsters, &rules, &here[..1], &rat, &none, &BTreeMap::new()),
            None
        );
        let both = s(&["orc", "kobold"]);
        assert_eq!(
            target(
                &monsters,
                &rules,
                &here[1..],
                &both,
                &none,
                &BTreeMap::new()
            ),
            Some("kobold")
        );
    }

    #[test]
    fn a_boss_is_attacked_first_whatever_else_attacks() {
        let mk = |n: i64, name: &str, raw: &str| wayfarer_world::pack::Monster {
            number: n,
            name: name.into(),
            level: 1,
            exp: 9,
            max_hp: 5,
            mon_type: 6,
            gen_index: 1,
            alignment: 2,
            raw: raw.into(),
        };
        let boss = r#"{"maxalive":1,"regenhrs":48}"#;
        let monsters = Monsters::new(vec![
            mk(1, "dire wolf", "{}"),
            mk(2, "Thrag", boss),
            mk(3, "Leo the Quick", boss),
        ]);
        let none = BTreeSet::new();
        let s = |v: &[&str]| v.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
        // Thrag's room on the run: the wolves attack, Thrag is listed last.
        let here = s(&["dire wolf", "large dire wolf", "Thrag"]);
        let wolves = s(&["dire wolf", "large dire wolf"]);
        let rules = MonsterRules::default();
        assert!(is_first(&monsters, &rules, "Thrag"));
        assert!(!is_first(&monsters, &rules, "dire wolf"));
        assert_eq!(
            target(&monsters, &rules, &here, &wolves, &none, &BTreeMap::new()),
            Some("Thrag")
        );
        // Two to attack first: the room's order.
        let both = s(&["Leo the Quick", "dire wolf", "Thrag"]);
        assert_eq!(
            target(&monsters, &rules, &both, &wolves, &none, &BTreeMap::new()),
            Some("Leo the Quick")
        );
        // One the game refused is skipped: the next first one, then the attackers.
        let refused: BTreeSet<String> = ["Thrag".to_owned()].into();
        assert_eq!(
            target(
                &monsters,
                &rules,
                &here,
                &wolves,
                &refused,
                &BTreeMap::new()
            ),
            Some("dire wolf")
        );
        // The player's rule wins over the default: ignored, or switched off.
        for rule in [MonsterRule::Ignore, MonsterRule::Off] {
            let rules = MonsterRules::new([("thrag", rule)]);
            assert!(!is_first(&monsters, &rules, "Thrag"), "{rule:?}");
            assert_eq!(
                target(&monsters, &rules, &here, &wolves, &none, &BTreeMap::new()),
                Some("dire wolf")
            );
        }
        // Any monster may be set to attack first.
        let rules = MonsterRules::new([("large dire wolf", MonsterRule::First)]);
        assert_eq!(
            target(
                &monsters,
                &rules,
                &s(&["dire wolf", "large dire wolf"]),
                &[],
                &none,
                &BTreeMap::new()
            ),
            Some("large dire wolf")
        );
    }

    #[test]
    fn the_attack_word_is_the_last() {
        assert_eq!(attack_word("large giant rat"), "rat");
        assert_eq!(attack_word("kobold"), "kobold");
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|n| (*n).to_owned()).collect()
    }

    /// The Volcanic Chamber (silver-mirror, 2026-11-28): `a dragon` was the adult's for every
    /// one of them.
    fn chamber() -> Vec<String> {
        s(&[
            "adult red dragon",
            "young red dragon",
            "red dragon hatchling",
            "fat baby red dragon",
            "nasty young red dragon",
        ])
    }

    #[test]
    fn the_word_picks_out_the_target_from_those_before_it() {
        let room = chamber();
        let words: Vec<String> = room.iter().map(|n| target_word(n, &room)).collect();
        assert_eq!(words, ["dragon", "young", "hatchling", "fat", "nasty"]);
        // Each reaches the one it was made for: the first in the room the game takes it for.
        for (n, w) in room.iter().zip(&words) {
            let first = room.iter().find(|m| names(w, m));
            assert_eq!(first, Some(n), "{w}");
        }
    }

    #[test]
    fn a_lone_name_keeps_its_last_word() {
        assert_eq!(
            target_word("large giant rat", &s(&["large giant rat"])),
            "rat"
        );
        assert_eq!(target_word("large giant rat", &[]), "rat");
        assert_eq!(
            target_word("large giant rat", &s(&["kobold", "large giant rat"])),
            "rat"
        );
        // The same name twice: the first of them is the one reached, and as good.
        let twins = s(&["young red dragon", "young red dragon"]);
        assert_eq!(target_word("young red dragon", &twins), "dragon");
        // An earlier name that only some words fit: a later run picks it out.
        let rats = s(&["giant rat", "large giant rat"]);
        assert_eq!(target_word("large giant rat", &rats), "large");
    }

    #[test]
    fn matching_is_from_any_word_start_like_the_game() {
        assert!(names("young red", "nasty young red dragon"));
        assert!(names("Dra", "adult red dragon"));
        assert!(names("dragon", "red dragon hatchling"));
        assert!(!names("oung", "young red dragon"));
        assert!(!names("red young", "nasty young red dragon"));
        assert!(!names("", "kobold"));
    }
}
