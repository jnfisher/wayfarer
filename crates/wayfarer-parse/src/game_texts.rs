//! The game texts the generated patterns are built from.
//!
//! A customised world has its own messages, monsters and rooms, so these come from the world's
//! data rather than being compiled in: `GameTexts::from_export` reads the stock-world export
//! (`tests/fixtures/world/`), and `wayfarer_world::WorldPack::game_texts` fills the same struct
//! from the world pack through `GameTexts::from_records`.

use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::Path;

use flate2::read::GzDecoder;
use serde::Deserialize;
use serde::de::DeserializeOwned;

/// A WCCMSG record: three texts (to you, to the target, to the room, depending on the role).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Message {
    pub number: i32,
    #[serde(rename = "msgs")]
    pub texts: [String; 3],
}

/// One attack slot of a known monster (struct monster, MAJORMUD.H:1530-1546).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonsterAttack {
    /// `atktypes`: 0 means the slot is unused, 1 a melee blow, 2 a spell (C-158 reads blow
    /// texts from the melee slots only).
    pub kind: u8,
    pub hit_msg: i32,
    pub defend_msg: i32,
    pub miss_msg: i32,
}

/// The texts a known monster (WCCKNMSR) refers to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MonsterTexts {
    pub name: String,
    pub arrive_msg: i32,
    pub death_msg: i32,
    pub attacks: Vec<MonsterAttack>,
}

/// The texts an item (WCCITEMS) refers to: weapon hit and miss verbs, the destroyed text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemTexts {
    pub hit_msg: i32,
    pub miss_msg: i32,
    pub destroy_msg: i32,
}

/// A spell record (WCCSPELS) as the spell texts need it (C-157).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpellTexts {
    pub number: i32,
    pub name: String,
    /// The cast message (WCCMSG): the caster's, the target's and the room's text, in that
    /// order.
    pub msg: i32,
    /// `SPF_ALTMSG` (flags & 1): the caster's and the room's texts are filled with (target,
    /// amount) and the target's with (amount), not (spell, target, amount), (caster, spell,
    /// target, amount) and (caster, spell, amount).
    pub alt: bool,
    /// The starting message (ability 120), 0 for none: "You call down forked lightning!" before
    /// the strikes.
    pub start_msg: i32,
    /// The target kind prints no name (3, 9, 10, 11, 12, 13: the room, every monster, ...):
    /// the line has an empty name where the target goes.
    pub area: bool,
    /// The spell does damage (ability 1, 8 or 17): the amount in its texts is damage. A heal's
    /// ("You cast mend on Aldric, regenerating 5 damage!") is not (C-158).
    pub damage: bool,
}

/// The Starting Message ability: its value is the WCCMSG record printed before the cast.
pub const ABL_STARTMSG: i64 = 120;
/// The Damage Shield message ability (on items and spells): its value is the WCCMSG record
/// of the shield's texts.
pub const ABL_SHIELDMSG: i64 = 137;
/// The abilities that make a spell do damage: Damage Ignoring Armour (1), drain (8), Damage
/// (17).
pub const DAMAGE_ABILITIES: [i64; 3] = [1, 8, 17];
/// The target kinds whose cast line names nobody.
pub const AREA_TARGETS: [i64; 6] = [3, 9, 10, 11, 12, 13];

/// The value of `abl` in a record with these `abilities` and `abilvals`, when it is not 0.
pub fn ability_value(abilities: &[i64], abilvals: &[i64], abl: i64) -> Option<i32> {
    let i = abilities.iter().position(|&a| a == abl)?;
    abilvals
        .get(i)
        .and_then(|&v| i32::try_from(v).ok())
        .filter(|&v| v != 0)
}

/// A spell record's texts from its fields.
pub fn spell_texts(
    number: i64,
    name: &str,
    msg: i64,
    flags: i64,
    target: i64,
    abilities: &[i64],
    abilvals: &[i64],
) -> SpellTexts {
    SpellTexts {
        number: i32::try_from(number).unwrap_or(0),
        name: name.to_owned(),
        msg: i32::try_from(msg).unwrap_or(0),
        alt: flags & 1 != 0,
        start_msg: ability_value(abilities, abilvals, ABL_STARTMSG).unwrap_or(0),
        area: AREA_TARGETS.contains(&target),
        damage: abilities.iter().any(|a| DAMAGE_ABILITIES.contains(a)),
    }
}

/// Everything the generated patterns are built from, in record order (order decides between
/// equally good patterns, as in the prototype).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameTexts {
    /// WCCMSG, every record.
    pub messages: Vec<Message>,
    /// WCCKNMSR: names and message numbers.
    pub monsters: Vec<MonsterTexts>,
    /// WCCITEMS: message numbers.
    pub items: Vec<ItemTexts>,
    /// WCCSPELS: each spell's cast-text message number.
    pub spell_msgs: Vec<i32>,
    /// WCCMP001 room names: a line equal to one is a room title.
    pub room_names: Vec<String>,
    /// The "Confuse Message" (ability 101) of each spell and item with the Confusion ability
    /// (71): its first text is what a confused character sees when it loses an action
    /// ("You fumble in confusion!"; `LJNUTIL.C` `check_confusion`, C-095).
    pub confuse_msgs: Vec<i32>,
    /// WCCSPELS, every record, for reading a spell's texts by their place (C-157). Empty for
    /// texts from a source that has none: the registry then reads the spell texts by their
    /// wording, as before.
    pub spells: Vec<SpellTexts>,
    /// The Damage Shield messages (ability 137) of the spells, then the items, that have one.
    pub shield_msgs: Vec<i32>,
}

/// The Confusion ability.
pub const ABL_CONFUSION: i64 = 71;
/// The Confuse Message ability: its value is the WCCMSG record of the texts.
pub const ABL_CONFUSEMSG: i64 = 101;

/// The Confuse Message of a record with these `abilities` and `abilvals`, when it has the
/// Confusion ability and one.
pub fn confuse_msg(abilities: &[i64], abilvals: &[i64]) -> Option<i32> {
    if !abilities.contains(&ABL_CONFUSION) {
        return None;
    }
    let i = abilities.iter().position(|&a| a == ABL_CONFUSEMSG)?;
    abilvals
        .get(i)
        .and_then(|&v| i32::try_from(v).ok())
        .filter(|&v| v != 0)
}

#[derive(Deserialize)]
struct MonsterRow {
    name: String,
    arrivemsg: i32,
    deathmsg: i32,
    atktypes: Vec<u8>,
    hitmsgs: Vec<i32>,
    defmsgs: Vec<i32>,
    missmsgs: Vec<i32>,
}

#[derive(Deserialize)]
struct ItemRow {
    hitmsg: i32,
    missmsg: i32,
    destroymsg: i32,
}

#[derive(Deserialize)]
struct SpellRow {
    #[serde(default)]
    number: i64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    flags: i64,
    #[serde(default)]
    target: i64,
    msgnum: i32,
    #[serde(default)]
    abilities: Vec<i64>,
    #[serde(default)]
    abilvals: Vec<i64>,
}

/// An item's abilities, for its Confuse Message.
#[derive(Deserialize)]
struct ItemAbilities {
    #[serde(default)]
    abilities: Vec<i64>,
    #[serde(default)]
    abilvals: Vec<i64>,
}

#[derive(Deserialize)]
struct RoomRow {
    name: String,
}

fn read_table<T: DeserializeOwned>(dir: &Path, table: &str) -> io::Result<Vec<T>> {
    let (path, rd) = open_table(dir, table)?;
    let mut out = Vec::new();
    for (i, line) in rd.lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        out.push(serde_json::from_str(&line).map_err(|e| bad_row(&path, i + 1, e))?);
    }
    Ok(out)
}

fn open_table(dir: &Path, table: &str) -> io::Result<(std::path::PathBuf, impl BufRead)> {
    let path = dir.join(format!("{table}.jsonl.gz"));
    let file = File::open(&path)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))?;
    Ok((
        path,
        BufReader::with_capacity(
            1 << 16,
            GzDecoder::new(BufReader::with_capacity(1 << 16, file)),
        ),
    ))
}

fn bad_row(path: &Path, line: usize, e: impl std::fmt::Display) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("{}:{line}: {e}", path.display()),
    )
}

/// Room names only. A room row is 1.5 kB of JSON and only its name is needed, so read the
/// `name` string where the exporter writes it (after the four key fields) and parse the whole
/// row only if it is not there.
fn read_room_names(dir: &Path) -> io::Result<Vec<String>> {
    const KEY: &str = r#","name":"#;
    let (path, mut rd) = open_table(dir, "WCCMP001")?;
    let mut out = Vec::new();
    let mut line = String::new();
    let mut n = 0;
    while {
        line.clear();
        rd.read_line(&mut line)? > 0
    } {
        n += 1;
        if line.trim().is_empty() {
            continue;
        }
        let fast = line.find(KEY).filter(|&i| i < 80).and_then(|i| {
            let mut de = serde_json::Deserializer::from_str(&line[i + KEY.len()..]);
            String::deserialize(&mut de).ok()
        });
        match fast {
            Some(name) => out.push(name),
            None => out.push(
                serde_json::from_str::<RoomRow>(&line)
                    .map_err(|e| bad_row(&path, n, e))?
                    .name,
            ),
        }
    }
    Ok(out)
}

impl GameTexts {
    /// Read the world export written by `mmud_data.py export` (one `<TABLE>.jsonl.gz` per
    /// table): WCCMSG, WCCKNMSR, WCCITEMS, WCCSPELS and WCCMP001.
    pub fn from_export(dir: impl AsRef<Path>) -> io::Result<GameTexts> {
        let dir = dir.as_ref();
        let messages = read_table::<Message>(dir, "WCCMSG")?;
        let monsters = read_table::<MonsterRow>(dir, "WCCKNMSR")?
            .into_iter()
            .map(|m| MonsterTexts {
                attacks: (0..m.atktypes.len())
                    .map(|i| MonsterAttack {
                        kind: m.atktypes[i],
                        hit_msg: m.hitmsgs.get(i).copied().unwrap_or(0),
                        defend_msg: m.defmsgs.get(i).copied().unwrap_or(0),
                        miss_msg: m.missmsgs.get(i).copied().unwrap_or(0),
                    })
                    .collect(),
                name: m.name,
                arrive_msg: m.arrivemsg,
                death_msg: m.deathmsg,
            });
        let items = read_table::<ItemRow>(dir, "WCCITEMS")?
            .into_iter()
            .map(|i| ItemTexts {
                hit_msg: i.hitmsg,
                miss_msg: i.missmsg,
                destroy_msg: i.destroymsg,
            });
        let spells = read_table::<SpellRow>(dir, "WCCSPELS")?;
        let item_abls = read_table::<ItemAbilities>(dir, "WCCITEMS")?;
        let mut confuse_msgs: Vec<i32> = spells
            .iter()
            .filter_map(|s| confuse_msg(&s.abilities, &s.abilvals))
            .collect();
        confuse_msgs.extend(
            item_abls
                .iter()
                .filter_map(|i| confuse_msg(&i.abilities, &i.abilvals)),
        );
        let shield_msgs: Vec<i32> = spells
            .iter()
            .map(|s| (&s.abilities, &s.abilvals))
            .chain(item_abls.iter().map(|i| (&i.abilities, &i.abilvals)))
            .filter_map(|(a, v)| ability_value(a, v, ABL_SHIELDMSG))
            .collect();
        let spell_texts: Vec<SpellTexts> = spells
            .iter()
            .map(|s| {
                spell_texts(
                    s.number,
                    &s.name,
                    s.msgnum.into(),
                    s.flags,
                    s.target,
                    &s.abilities,
                    &s.abilvals,
                )
            })
            .collect();
        let spell_msgs = spells.into_iter().map(|s| s.msgnum);
        let room_names = read_room_names(dir)?;
        let mut texts = GameTexts::from_records(messages, monsters, items, spell_msgs, room_names);
        texts.confuse_msgs = confuse_msgs;
        texts.spells = spell_texts;
        texts.shield_msgs = shield_msgs;
        Ok(texts)
    }

    /// The texts from plain records, each table in its record order (the export's file order),
    /// which decides between equally good patterns.
    pub fn from_records(
        messages: impl IntoIterator<Item = Message>,
        monsters: impl IntoIterator<Item = MonsterTexts>,
        items: impl IntoIterator<Item = ItemTexts>,
        spell_msgs: impl IntoIterator<Item = i32>,
        room_names: impl IntoIterator<Item = String>,
    ) -> GameTexts {
        GameTexts {
            messages: messages.into_iter().collect(),
            monsters: monsters.into_iter().collect(),
            items: items.into_iter().collect(),
            spell_msgs: spell_msgs.into_iter().collect(),
            room_names: room_names.into_iter().collect(),
            confuse_msgs: Vec::new(),
            spells: Vec::new(),
            shield_msgs: Vec::new(),
        }
    }
}
