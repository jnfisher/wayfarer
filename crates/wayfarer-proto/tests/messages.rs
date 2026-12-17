//! Every message: a fixed JSON string (so a field rename is caught), the round trip, and the
//! examples in the README and `docs/protocol.md`.

use std::collections::BTreeMap;
use wayfarer_proto::{
    AccountCharacter, AccountServer, Accounts, AttackRow, AttackSpellOption, BlessingSpell,
    BlessingTarget, Blessings, Bot, BotAction, BotMode, BotState, CharacterState, Chunk,
    ClientKind, CoinCount, Coins, CollectItem, CombatStats, DamageRow, DecodeError, ElementDamage,
    Encumbrance, ExitKind, ExpSample, Family, FoeRow, Found, FoundKind, FoundRoom, GearBuff,
    GearDetail, GearDetailMove, GearDetailRequest, GearFilter, GearInputs, GearMonster,
    GearMonsterScore, GearMonsters, GearMove, GearMoveScore, GearPlan, GearPlanRequest, GearRow,
    GearSource, GearSourceKind, GearStatus, GearWhatIf, GeneratedLoop, Journey, LoopStop, MapExit,
    MapRoom, MegaMudLoop, MemberState, MemberStatus, MonsterRuleEntry, MonsterRuleKind, PROTOCOL,
    ParseCounts, PartyDef, PartyRank, PartyStatus, Position, RoomKey, RoomKind, RuleSource,
    RunSummary, SessionAction, SessionInfo, SessionState, SettingChange, SettingKind, SettingRow,
    SettingValue, SettingsFile, SpellPlanItem, Stashed, Stats, StatsPart, TakenRow, TimeSpent,
    ToClient, ToGateway, Walking, WorldPackInfo, protocol_mismatch,
};
use wayfarer_proto::{
    BossLair, MapBoss, MapCardExit, MapExitCard, MapExitRequest, MapRoomCard, MapRoomRequest,
    MapSheet, MapSheetRequest, SheetArea,
};
use wayfarer_proto::{CombatDetail, CombatDetailRequest, CombatWindow, HistRow};
use wayfarer_proto::{
    FightGroup, FightMark, FightMarkKind, FightMinute, FightOpener, FightResult, FightRow,
    FightStats, FightsRequest, MemberDamage, RoundsBin, SourceDamage,
};

fn kasimir(state: SessionState, last_seq: u64) -> SessionInfo {
    SessionInfo {
        id: "kasimir".into(),
        name: "Kasimir".into(),
        server: "bbs.example.org:23".into(),
        state,
        last_seq,
    }
}

/// The brain's messages (the same JSON whichever way they go), in `ToGateway` order.
fn brain_messages() -> Vec<(ToGateway, &'static str)> {
    let fields = serde_json::json!({"dmg": "1", "target": "fat giant rat", "verb": "punch"});
    vec![
        (
            ToGateway::Event {
                session: "kasimir".into(),
                seq: 43,
                line_no: 88,
                name: "you_hit".into(),
                cat: "combat".into(),
                fields: fields.as_object().unwrap().clone(),
                line: "You punch fat giant rat for 1 damage!".into(),
                colours: vec![(0, "0;33".into())],
            },
            r#"{"type":"event","session":"kasimir","seq":43,"line_no":88,"name":"you_hit","cat":"combat","fields":{"dmg":"1","target":"fat giant rat","verb":"punch"},"line":"You punch fat giant rat for 1 damage!","colours":[[0,"0;33"]]}"#,
        ),
        (
            ToGateway::Character {
                session: "kasimir".into(),
                state: Box::new(CharacterState {
                    name: Some("Kasimir".into()),
                    race: Some("Human".into()),
                    class: Some("Warrior".into()),
                    level: Some(3),
                    hp: Some(30),
                    hp_max: Some(35),
                    exp: Some(1520),
                    stats: Some(Stats {
                        strength: Some(60),
                        agility: Some(50),
                        ..Stats::default()
                    }),
                    room_title: Some("Newhaven, Village Entrance".into()),
                    room_exits: Some(vec!["north".into(), "south".into()]),
                    in_combat: Some(false),
                    statuses: Some(vec![]),
                    prompt_form: Some("hp".into()),
                    parse: Some(ParseCounts {
                        lines: 412,
                        unclassified: 3,
                    }),
                    synced_at: Some("2026-10-19T12:00:05Z".into()),
                    updated_seq: Some(43),
                    coins: Some(Coins {
                        copper: Some(320),
                        carried: vec![CoinCount {
                            coin: "silver nobles".into(),
                            count: 32,
                        }],
                    }),
                    carrying: Some(vec!["padded vest".into(), "dagger".into()]),
                    encumbrance: Some(Encumbrance {
                        current: Some(520),
                        max: Some(3792),
                        level: Some("None".into()),
                    }),
                    kills: Some(4),
                    position: Some(Position {
                        map: Some(1),
                        room: Some(2140),
                        candidates: 1,
                        title: Some("Newhaven, Village Entrance".into()),
                    }),
                    walking: Some(Walking {
                        to: RoomKey { map: 1, room: 2150 },
                        name: "Newhaven, Arena".into(),
                        steps_left: 3,
                        step: 1,
                        commands: vec!["w".into(), "w".into(), "d".into()],
                        short_of: None,
                    }),
                    bot: Some(Bot {
                        state: BotState::Running,
                        mode: BotMode::Fight,
                        narration: "Fight: large giant rat".into(),
                        doing: Some("attacking large giant rat".into()),
                        reason: None,
                        task: None,
                        journey: Some(Journey {
                            name: "Newhaven, Arena".into(),
                            to: RoomKey { map: 1, room: 2150 },
                            passive: false,
                        }),
                        monster_rules: vec![MonsterRuleEntry {
                            pattern: "gigantic black ooze".into(),
                            rule: MonsterRuleKind::Ignore,
                            source: RuleSource::Default,
                            reason: None,
                        }],
                        attack_spells: vec![AttackSpellOption {
                            short: "mmis".into(),
                            name: "magic missile".into(),
                            mana: 3,
                        }],
                        attack_spell: Some("mmis".into()),
                        boss_mode: true,
                        flee_on: false,
                        combat_off: true,
                        collect_items: vec![CollectItem {
                            name: "darkwood ring".into(),
                            count: 4,
                        }],
                        area_spells: vec![AttackSpellOption {
                            short: "fbal".into(),
                            name: "fireball".into(),
                            mana: 34,
                        }],
                        area_spell: None,
                    }),
                    ..CharacterState::default()
                }),
            },
            r#"{"type":"character","session":"kasimir","state":{"name":"Kasimir","race":"Human","class":"Warrior","level":3,"hp":30,"hp_max":35,"exp":1520,"stats":{"strength":60,"agility":50},"room_title":"Newhaven, Village Entrance","room_exits":["north","south"],"in_combat":false,"statuses":[],"prompt_form":"hp","parse":{"lines":412,"unclassified":3},"synced_at":"2026-10-19T12:00:05Z","updated_seq":43,"coins":{"copper":320,"carried":[{"coin":"silver nobles","count":32}]},"carrying":["padded vest","dagger"],"encumbrance":{"current":520,"max":3792,"level":"None"},"kills":4,"position":{"map":1,"room":2140,"candidates":1,"title":"Newhaven, Village Entrance"},"walking":{"to":{"map":1,"room":2150},"name":"Newhaven, Arena","steps_left":3,"step":1,"commands":["w","w","d"]},"bot":{"state":"running","mode":"fight","narration":"Fight: large giant rat","doing":"attacking large giant rat","journey":{"name":"Newhaven, Arena","to":{"map":1,"room":2150}},"monster_rules":[{"pattern":"gigantic black ooze","rule":"ignore","source":"default"}],"attack_spells":[{"short":"mmis","name":"magic missile","mana":3}],"attack_spell":"mmis","boss_mode":true,"combat_off":true,"collect_items":[{"name":"darkwood ring","count":4}],"area_spells":[{"short":"fbal","name":"fireball","mana":34}]}}}"#,
        ),
        (
            ToGateway::CharacterPatch {
                session: "kasimir".into(),
                patch: serde_json::json!({"hp": 23, "in_combat": true, "room_title": null}),
            },
            r#"{"type":"character_patch","session":"kasimir","patch":{"hp":23,"in_combat":true,"room_title":null}}"#,
        ),
        (
            ToGateway::BrainInfo {
                build: "0.1.0 (3f2a9c1)".into(),
                started_at: "2026-10-19T12:00:00Z".into(),
                world_pack: Some(WorldPackInfo {
                    path: "worlds/stock-1.11p.sqlite".into(),
                    hash: "sha256:5d41402abc4b2a76".into(),
                }),
            },
            r#"{"type":"brain_info","build":"0.1.0 (3f2a9c1)","started_at":"2026-10-19T12:00:00Z","world_pack":{"path":"worlds/stock-1.11p.sqlite","hash":"sha256:5d41402abc4b2a76"}}"#,
        ),
        (
            ToGateway::Notice {
                session: Some("kasimir".into()),
                text: "re-synced".into(),
            },
            r#"{"type":"notice","session":"kasimir","text":"re-synced"}"#,
        ),
        (
            ToGateway::Warning {
                session: None,
                text: "world pack not found; walking blind".into(),
            },
            r#"{"type":"warning","text":"world pack not found; walking blind"}"#,
        ),
        (
            ToGateway::MapView {
                session: "kasimir".into(),
                center: RoomKey { map: 1, room: 2140 },
                level: 0,
                rooms: vec![
                    MapRoom {
                        map: 1,
                        room: 2140,
                        name: "Newhaven, Village Entrance".into(),
                        x: 0,
                        y: 0,
                        level: 0,
                        spawns: false,
                        kind: None,
                        visited: true,
                        candidate: true,
                        collides: false,
                    },
                    MapRoom {
                        map: 1,
                        room: 2141,
                        name: "Newhaven, Weapons Shop".into(),
                        x: 0,
                        y: -1,
                        level: 0,
                        spawns: false,
                        kind: Some(RoomKind::Shop),
                        visited: false,
                        candidate: false,
                        collides: false,
                    },
                ],
                exits: vec![MapExit {
                    from: RoomKey { map: 1, room: 2140 },
                    to: RoomKey { map: 1, room: 2141 },
                    dir: "n".into(),
                    kind: ExitKind::Plain,
                    one_way: false,
                }],
                route: Some(vec![
                    RoomKey { map: 1, room: 2140 },
                    RoomKey { map: 1, room: 2141 },
                ]),
            },
            r#"{"type":"map_view","session":"kasimir","center":{"map":1,"room":2140},"level":0,"rooms":[{"map":1,"room":2140,"name":"Newhaven, Village Entrance","x":0,"y":0,"level":0,"spawns":false,"visited":true,"candidate":true,"collides":false},{"map":1,"room":2141,"name":"Newhaven, Weapons Shop","x":0,"y":-1,"level":0,"spawns":false,"kind":"shop","visited":false,"candidate":false,"collides":false}],"exits":[{"from":{"map":1,"room":2140},"to":{"map":1,"room":2141},"dir":"n","kind":"plain","one_way":false}],"route":[{"map":1,"room":2140},{"map":1,"room":2141}]}"#,
        ),
        (
            ToGateway::Loops {
                session: "kasimir".into(),
                anchor: RoomKey { map: 1, room: 2140 },
                radius: 8,
                doors: true,
                generated: vec![GeneratedLoop {
                    id: "1:2140:8:doors:0".into(),
                    name: "Newhaven".into(),
                    stops: vec![
                        LoopStop {
                            map: 1,
                            room: 2150,
                            name: "Newhaven, Arena".into(),
                            monsters: vec!["giant rat".into()],
                            arena: true,
                            lair: false,
                            regen: 0,
                            bosses: vec![],
                        },
                        LoopStop {
                            map: 1,
                            room: 2152,
                            name: "Dungeon, Entrance".into(),
                            monsters: vec!["giant rat".into()],
                            arena: false,
                            lair: true,
                            regen: 1,
                            bosses: vec![],
                        },
                    ],
                    path: vec![
                        RoomKey { map: 1, room: 2150 },
                        RoomKey { map: 1, room: 2152 },
                        RoomKey { map: 1, room: 2150 },
                    ],
                    steps: 2,
                    doors: 1,
                    distance: Some(1),
                }],
                megamud: vec![MegaMudLoop {
                    file: "NARNLOO2.mp".into(),
                    description: "Newhaven Arena".into(),
                    author: "Spork ZSpoon".into(),
                    path: vec![
                        RoomKey { map: 1, room: 2150 },
                        RoomKey { map: 1, room: 2152 },
                        RoomKey { map: 1, room: 2150 },
                    ],
                    steps: 2,
                    exact: 2,
                    stops: vec![
                        LoopStop {
                            map: 1,
                            room: 2150,
                            name: "Newhaven, Arena".into(),
                            monsters: vec!["giant rat".into()],
                            arena: true,
                            lair: false,
                            regen: 0,
                            bosses: vec![],
                        },
                        LoopStop {
                            map: 1,
                            room: 2152,
                            name: "Dungeon, Entrance".into(),
                            monsters: vec!["giant rat".into()],
                            arena: false,
                            lair: true,
                            regen: 1,
                            bosses: vec![],
                        },
                    ],
                    runnable: true,
                    reason: None,
                    distance: Some(1),
                }],
                custom: vec![],
                matches: 2,
            },
            r#"{"type":"loops","session":"kasimir","anchor":{"map":1,"room":2140},"radius":8,"doors":true,"generated":[{"id":"1:2140:8:doors:0","name":"Newhaven","stops":[{"map":1,"room":2150,"name":"Newhaven, Arena","monsters":["giant rat"],"arena":true,"lair":false,"regen":0,"bosses":[]},{"map":1,"room":2152,"name":"Dungeon, Entrance","monsters":["giant rat"],"arena":false,"lair":true,"regen":1,"bosses":[]}],"path":[{"map":1,"room":2150},{"map":1,"room":2152},{"map":1,"room":2150}],"steps":2,"doors":1,"distance":1}],"megamud":[{"file":"NARNLOO2.mp","description":"Newhaven Arena","author":"Spork ZSpoon","path":[{"map":1,"room":2150},{"map":1,"room":2152},{"map":1,"room":2150}],"steps":2,"exact":2,"stops":[{"map":1,"room":2150,"name":"Newhaven, Arena","monsters":["giant rat"],"arena":true,"lair":false,"regen":0,"bosses":[]},{"map":1,"room":2152,"name":"Dungeon, Entrance","monsters":["giant rat"],"arena":false,"lair":true,"regen":1,"bosses":[]}],"runnable":true,"distance":1}],"custom":[],"matches":2}"#,
        ),
        (
            ToGateway::Stats {
                session: "kasimir".into(),
                runs: vec![RunSummary {
                    started_at: "2026-10-19T12:00:00Z".into(),
                    ended_at: None,
                    loop_id: None,
                    minutes: 2,
                    exp_per_hour: 540,
                    kills: 2,
                    deaths: 0,
                    flees: 0,
                    rests: 1,
                    exp_gained: 18,
                }],
                samples: vec![ExpSample {
                    at: "2026-10-19T12:01:00Z".into(),
                    exp: Some(355),
                    hp: Some(30),
                }],
                combat: Some(CombatStats {
                    since: "2026-10-24T12:00:00Z".into(),
                    swings: 4,
                    accuracy_per_mille: 750,
                    crit_rate_per_mille: 333,
                    rows: vec![DamageRow {
                        kind: "hit".into(),
                        count: 2,
                        per_mille: 500,
                        min: 21,
                        max: 84,
                        avg_tenths: 525,
                    }],
                    misses: 1,
                    dodged: 0,
                    glances: 0,
                    backstab_tries: 0,
                    backstab_crits: 0,
                    cast_misses: 0,
                    cast_accuracy_per_mille: 0,
                    round: None,
                    kills: 1,
                    flees: 0,
                    lowest_hp: Some(50),
                    lowest_mana: None,
                    weaves_resisted: 0,
                    spell_kills: 0,
                    intercepts: 0,
                    no_weave: Vec::new(),
                    attacks: vec![AttackRow {
                        kind: "cast".into(),
                        name: Some("god's wrath".into()),
                        tries: 4,
                        hits: 3,
                        crits: 0,
                        misses: 0,
                        dodged: 0,
                        glances: 0,
                        resisted: 1,
                        min: 21,
                        max: 40,
                        avg_tenths: 300,
                        mana: 56,
                        per_mana_hundredths: 160,
                        casts: 3,
                        lines: 3,
                        elements: vec![ElementDamage {
                            element: 1,
                            damage: 90,
                        }],
                        area_seen: 0,
                    }],
                    taken: Some(TakenRow {
                        blows: 10,
                        hits: 6,
                        misses: 2,
                        dodged: 1,
                        deflected: 1,
                        min: 4,
                        max: 30,
                        avg_tenths: 145,
                        spell_hits: 1,
                        spell_damage: 14,
                        elements: vec![ElementDamage {
                            element: 1,
                            damage: 14,
                        }],
                    }),
                    monsters: vec![FoeRow {
                        name: "salamander".into(),
                        kills: 1,
                        exp: 1500,
                        rounds: 3,
                        dealt: 225,
                        taken: 87,
                        blows: 10,
                        hits: 6,
                        elements: Vec::new(),
                    }],
                    elements: vec![ElementDamage {
                        element: 1,
                        damage: 90,
                    }],
                }),
                time: Some(Box::new(TimeSpent {
                    fight_secs: 52,
                    flee_secs: 0,
                    rest_secs: 30,
                    walk_secs: 25,
                    upkeep_secs: 3,
                    wait_secs: 10,
                    paused_secs: 0,
                    away_secs: 0,
                })),
                stashed: vec![Stashed {
                    room: "15:12".into(),
                    gold: 76,
                    silver: 9,
                    copper: 6,
                }],
            },
            r#"{"type":"stats","session":"kasimir","runs":[{"started_at":"2026-10-19T12:00:00Z","minutes":2,"exp_per_hour":540,"kills":2,"deaths":0,"flees":0,"rests":1,"exp_gained":18}],"samples":[{"at":"2026-10-19T12:01:00Z","exp":355,"hp":30}],"combat":{"since":"2026-10-24T12:00:00Z","swings":4,"accuracy_per_mille":750,"crit_rate_per_mille":333,"rows":[{"kind":"hit","count":2,"per_mille":500,"min":21,"max":84,"avg_tenths":525}],"misses":1,"dodged":0,"glances":0,"backstab_tries":0,"backstab_crits":0,"cast_misses":0,"cast_accuracy_per_mille":0,"kills":1,"flees":0,"lowest_hp":50,"weaves_resisted":0,"spell_kills":0,"intercepts":0,"no_weave":[],"attacks":[{"kind":"cast","name":"god's wrath","tries":4,"hits":3,"crits":0,"misses":0,"dodged":0,"glances":0,"resisted":1,"min":21,"max":40,"avg_tenths":300,"mana":56,"per_mana_hundredths":160,"casts":3,"lines":3,"elements":[{"element":1,"damage":90}],"area_seen":0}],"taken":{"blows":10,"hits":6,"misses":2,"dodged":1,"deflected":1,"min":4,"max":30,"avg_tenths":145,"spell_hits":1,"spell_damage":14,"elements":[{"element":1,"damage":14}]},"monsters":[{"name":"salamander","kills":1,"exp":1500,"rounds":3,"dealt":225,"taken":87,"blows":10,"hits":6,"elements":[]}],"elements":[{"element":1,"damage":90}]},"time":{"fight_secs":52,"flee_secs":0,"rest_secs":30,"walk_secs":25,"upkeep_secs":3,"wait_secs":10,"paused_secs":0,"away_secs":0},"stashed":[{"room":"15:12","gold":76,"silver":9,"copper":6}]}"#,
        ),
        (
            ToGateway::SpellPlan {
                session: "kasimir".into(),
                cash: 520,
                items: vec![SpellPlanItem {
                    spell: "mend".into(),
                    spell_level: 3,
                    scroll: "scroll of mend".into(),
                    shop: "Newhaven Spell Shop".into(),
                    map: 1,
                    room: 2144,
                    price: 800,
                    steps: Some(12),
                    usable: true,
                    affordable: false,
                }],
            },
            r#"{"type":"spell_plan","session":"kasimir","cash":520,"items":[{"spell":"mend","spell_level":3,"scroll":"scroll of mend","shop":"Newhaven Spell Shop","map":1,"room":2144,"price":800,"steps":12,"usable":true,"affordable":false}]}"#,
        ),
        (
            ToGateway::GearPlan(GearPlan {
                session: "kasimir".into(),
                inputs: GearInputs {
                    class: Some("Witchunter".into()),
                    race: Some("Kang".into()),
                    level: Some(15),
                    str: Some(95),
                    int: Some(30),
                    wil: Some(45),
                    agi: Some(56),
                    hea: Some(91),
                    cha: Some(41),
                    load_percent: Some(51),
                    readied: None,
                    what_if: vec!["level".into()],
                    buffs: vec!["song of valour".into()],
                    smash: false,
                },
                monsters: vec![GearMonster {
                    number: 60,
                    name: "minotaur champion".into(),
                    hp: 200,
                    ac: 40,
                    dr: 50,
                    dodge: 0,
                    rooms: 1,
                    boss: true,
                }],
                buffs_offered: vec![GearBuff {
                    name: "song of valour".into(),
                    classes: vec!["Bard".into()],
                    effect: "song of valour: +5 AV".into(),
                }],
                rows: vec![GearRow {
                    item: 646,
                    name: "Magebane sword".into(),
                    min_damage: 10,
                    max_damage: 24,
                    speed: 1600,
                    str_req: 60,
                    str_short: None,
                    min_level: Some(15),
                    two_handed: false,
                    status: GearStatus::Now,
                    reasons: vec![],
                    sources: vec![GearSource {
                        kind: GearSourceKind::Quest,
                        name: "huge dwarven witchunter".into(),
                        price: None,
                        percent: None,
                        room: None,
                        steps: None,
                        boss: false,
                        first_kill: false,
                    }],
                    limited: None,
                    deleted_at_cleanup: false,
                    load_percent: Some(51),
                    moves: vec![GearMoveScore {
                        mv: GearMove::Bash,
                        energy: 620,
                        blows: vec![1, 2, 1],
                        hit: 745,
                        crit: 0,
                        damage_round1: 364,
                        kill_round1: 52,
                        kill_round2: 458,
                        rounds: 376,
                        rounds_capped: false,
                    }],
                    best_move: Some(GearMove::Bash),
                    best: true,
                    note: Some("Anti-Magic resists friendly buffs some of the time: a ticked buff may not take".into()),
                }],
                missing: None,
                notes: vec![],
                areas: vec!["Dwarven Mines".into(), "Newhaven".into()],
            }),
            r#"{"type":"gear_plan","session":"kasimir","inputs":{"class":"Witchunter","race":"Kang","level":15,"str":95,"int":30,"wil":45,"agi":56,"hea":91,"cha":41,"load_percent":51,"what_if":["level"],"buffs":["song of valour"],"smash":false},"monsters":[{"number":60,"name":"minotaur champion","hp":200,"ac":40,"dr":50,"dodge":0,"rooms":1,"boss":true}],"buffs_offered":[{"name":"song of valour","classes":["Bard"],"effect":"song of valour: +5 AV"}],"rows":[{"item":646,"name":"Magebane sword","min_damage":10,"max_damage":24,"speed":1600,"str_req":60,"min_level":15,"two_handed":false,"status":"now","reasons":[],"sources":[{"kind":"quest","name":"huge dwarven witchunter"}],"load_percent":51,"moves":[{"move":"bash","energy":620,"blows":[1,2,1],"hit":745,"crit":0,"damage_round1":364,"kill_round1":52,"kill_round2":458,"rounds":376}],"best_move":"bash","best":true,"note":"Anti-Magic resists friendly buffs some of the time: a ticked buff may not take"}],"areas":["Dwarven Mines","Newhaven"]}"#,
        ),
        (
            ToGateway::GearDetail(GearDetail {
                session: "kasimir".into(),
                item: 646,
                name: "Magebane sword".into(),
                inputs: GearInputs {
                    class: Some("Witchunter".into()),
                    race: Some("Kang".into()),
                    level: Some(15),
                    str: Some(95),
                    int: Some(30),
                    wil: Some(45),
                    agi: Some(56),
                    hea: Some(91),
                    cha: Some(41),
                    load_percent: Some(51),
                    readied: None,
                    what_if: vec![],
                    buffs: vec![],
                    smash: false,
                },
                monsters: vec![GearMonster {
                    number: 405,
                    name: "kobold warrior".into(),
                    hp: 50,
                    ac: 35,
                    dr: 20,
                    dodge: 0,
                    rooms: 0,
                    boss: false,
                }],
                load_percent: Some(51),
                moves: vec![GearDetailMove {
                    mv: GearMove::Attack,
                    energy: 310,
                    blows_per_round: vec![3, 3, 3, 3, 3, 4, 3, 3],
                    monsters: vec![GearMonsterScore {
                        monster: 405,
                        hit: 819,
                        crit: 8,
                        dodge: 0,
                        damage: vec![17, 33],
                        crit_damage: Some(vec![64, 130]),
                        damage_per_blow: 209,
                        damage_round1: 627,
                        damage_round2: 627,
                        kill_by_round: vec![530, 960, 999, 1000, 1000, 1000, 1000, 1000],
                        rounds: 151,
                        rounds_capped: false,
                        knocks_down: false,
                    }],
                }],
                missing: None,
                notes: vec![],
            }),
            r#"{"type":"gear_detail","session":"kasimir","item":646,"name":"Magebane sword","inputs":{"class":"Witchunter","race":"Kang","level":15,"str":95,"int":30,"wil":45,"agi":56,"hea":91,"cha":41,"load_percent":51,"what_if":[],"buffs":[],"smash":false},"monsters":[{"number":405,"name":"kobold warrior","hp":50,"ac":35,"dr":20,"dodge":0,"rooms":0}],"load_percent":51,"moves":[{"move":"attack","energy":310,"blows_per_round":[3,3,3,3,3,4,3,3],"monsters":[{"monster":405,"hit":819,"crit":8,"dodge":0,"damage":[17,33],"crit_damage":[64,130],"damage_per_blow":209,"damage_round1":627,"damage_round2":627,"kill_by_round":[530,960,999,1000,1000,1000,1000,1000],"rounds":151}]}]}"#,
        ),
        (
            ToGateway::CombatDetail(CombatDetail {
                session: "kasimir".into(),
                window: CombatWindow::Hour,
                stats: None,
                hists: vec![
                    HistRow {
                        kind: "round".into(),
                        name: None,
                        values: vec![(0, 3), (21, 1), (84, 2)],
                    },
                    HistRow {
                        kind: "cast".into(),
                        name: Some("god's wrath".into()),
                        values: vec![(30, 1)],
                    },
                ],
            }),
            r#"{"type":"combat_detail","session":"kasimir","window":"hour","hists":[{"kind":"round","values":[[0,3],[21,1],[84,2]]},{"kind":"cast","name":"god's wrath","values":[[30,1]]}]}"#,
        ),
        (
            ToGateway::Fights(FightStats {
                session: "kasimir".into(),
                party: false,
                since: Some("2026-10-17T12:00:00Z".into()),
                members: vec!["kasimir".into()],
                fights: 2,
                rounds: ["1", "2", "3-5", "6+"]
                    .iter()
                    .zip([1, 0, 0, 1])
                    .map(|(r, n)| RoundsBin {
                        rounds: (*r).into(),
                        fights: n,
                    })
                    .collect(),
                one_round: vec![FightGroup {
                    held: "3 magma worm".into(),
                    times: 1,
                    damage: 160,
                    per_kill: 53,
                    overkill_per_mille: None,
                    overkill_of: 0,
                    opened_by: Some(FightOpener {
                        member: "kasimir".into(),
                        kind: "cast".into(),
                        name: Some("earthquake".into()),
                        lines: 1,
                    }),
                    exp_each: 900,
                }],
                longer: 1,
                longer_rounds_tenths: 100,
                longer_rows: vec![FightRow {
                    started_at: "2026-10-17T12:03:00Z".into(),
                    held: "fire giant".into(),
                    room: Some(RoomKey { map: 1, room: 2150 }),
                    rounds: 10,
                    damage: 120,
                    per_round: 12,
                    taken: 200,
                    kills: 0,
                    exp: 0,
                    result: FightResult::Fled,
                    who: None,
                    hp_percent: Some(27),
                    overkill: None,
                    opened_by: None,
                    members: vec![MemberDamage {
                        member: "kasimir".into(),
                        damage: 120,
                        taken: 200,
                        sources: vec![SourceDamage {
                            kind: "swing".into(),
                            name: None,
                            damage: 120,
                            lines: 20,
                            about: None,
                        }],
                    }],
                }],
                under_way: vec![],
                round_ms: 5000,
                fought_rounds: 11,
                totals: vec![MemberDamage {
                    member: "kasimir".into(),
                    damage: 280,
                    taken: 200,
                    sources: vec![
                        SourceDamage {
                            kind: "cast".into(),
                            name: Some("earthquake".into()),
                            damage: 160,
                            lines: 1,
                            about: Some(480),
                        },
                        SourceDamage {
                            kind: "swing".into(),
                            name: None,
                            damage: 120,
                            lines: 20,
                            about: None,
                        },
                    ],
                }],
                last: None,
                minute_step: 1,
                minutes: vec![FightMinute {
                    at: "2026-10-17T12:01:00Z".into(),
                    rounds: 1,
                    damage: vec![160],
                }],
                marks: vec![FightMark {
                    at: "2026-10-17T12:03:50Z".into(),
                    kind: FightMarkKind::Fled,
                    who: Some("kasimir".into()),
                    area: None,
                }],
            }),
            r#"{"type":"fights","session":"kasimir","since":"2026-10-17T12:00:00Z","members":["kasimir"],"fights":2,"rounds":[{"rounds":"1","fights":1},{"rounds":"2","fights":0},{"rounds":"3-5","fights":0},{"rounds":"6+","fights":1}],"one_round":[{"held":"3 magma worm","times":1,"damage":160,"per_kill":53,"opened_by":{"member":"kasimir","kind":"cast","name":"earthquake","lines":1},"exp_each":900}],"longer":1,"longer_rounds_tenths":100,"longer_rows":[{"started_at":"2026-10-17T12:03:00Z","held":"fire giant","room":{"map":1,"room":2150},"rounds":10,"damage":120,"per_round":12,"taken":200,"kills":0,"exp":0,"result":"fled","hp_percent":27,"members":[{"member":"kasimir","damage":120,"taken":200,"sources":[{"kind":"swing","damage":120,"lines":20}]}]}],"round_ms":5000,"fought_rounds":11,"totals":[{"member":"kasimir","damage":280,"taken":200,"sources":[{"kind":"cast","name":"earthquake","damage":160,"lines":1,"about":480},{"kind":"swing","damage":120,"lines":20}]}],"minutes":[{"at":"2026-10-17T12:01:00Z","rounds":1,"damage":[160]}],"marks":[{"at":"2026-10-17T12:03:50Z","kind":"fled","who":"kasimir"}]}"#,
        ),
        (
            ToGateway::MapSheet(MapSheet {
                session: "kasimir".into(),
                sheet: 1,
                missing: None,
                name: "Newhaven".into(),
                min_x: -2,
                min_y: -1,
                max_x: 0,
                max_y: 0,
                min_level: -1,
                max_level: 0,
                rooms: vec![
                    (1, 2140, 0, 0, 0, 0, 0),
                    (1, 2141, 0, -1, 0, 1, 0),
                    (1, 2150, -2, 0, -1, 4, 3),
                ],
                exits: vec![(0, 1, 0, 0, 0, 0)],
                misfits: vec![(2, 0, 1, 2152, 3, 7, 2)],
                areas: vec![SheetArea {
                    name: "Newhaven".into(),
                    level: 0,
                    rooms: 2,
                    x10: 0,
                    y10: -5,
                }],
            }),
            r#"{"type":"map_sheet","session":"kasimir","sheet":1,"name":"Newhaven","min_x":-2,"min_y":-1,"max_x":0,"max_y":0,"min_level":-1,"max_level":0,"rooms":[[1,2140,0,0,0,0,0],[1,2141,0,-1,0,1,0],[1,2150,-2,0,-1,4,3]],"exits":[[0,1,0,0,0,0]],"misfits":[[2,0,1,2152,3,7,2]],"areas":[{"name":"Newhaven","level":0,"rooms":2,"x10":0,"y10":-5}]}"#,
        ),
        (
            ToGateway::MapRoom(MapRoomCard {
                session: "kasimir".into(),
                map: 1,
                room: 1865,
                name: "Large Wooden Room".into(),
                kind: Some(RoomKind::Lair),
                place: Some((1, 40, -12, 0)),
                spawns: vec!["minotaur chieftain".into()],
                shop: None,
                lair: Some(BossLair {
                    map: 1,
                    room: 1865,
                    name: "Large Wooden Room".into(),
                    bosses: vec!["minotaur chieftain".into()],
                }),
                bosses: vec![MapBoss {
                    name: "minotaur chieftain".into(),
                    regen_hours: Some(2),
                    last_killed: Some("2026-10-17T11:30:00Z".into()),
                    up_in_minutes: Some(90),
                }],
                steps: Some(46),
                no_route: false,
                why: None,
                exits: vec![MapCardExit {
                    dir: "n".into(),
                    to: RoomKey { map: 1, room: 1864 },
                    what: "a locked door".into(),
                    mark: 2,
                    barred: true,
                }],
            }),
            r#"{"type":"map_room","session":"kasimir","map":1,"room":1865,"name":"Large Wooden Room","kind":"lair","place":[1,40,-12,0],"spawns":["minotaur chieftain"],"lair":{"map":1,"room":1865,"name":"Large Wooden Room","bosses":["minotaur chieftain"]},"bosses":[{"name":"minotaur chieftain","regen_hours":2,"last_killed":"2026-10-17T11:30:00Z","up_in_minutes":90}],"steps":46,"exits":[{"dir":"n","to":{"map":1,"room":1864},"what":"a locked door","mark":2,"barred":true}]}"#,
        ),
        (
            ToGateway::MapExit(MapExitCard {
                session: "kasimir".into(),
                map: 1,
                room: 1864,
                dir: "s".into(),
                to: RoomKey { map: 1, room: 1865 },
                kind: "a locked door".into(),
                mark: 2,
                needs: Some("the obsidian key".into()),
                meets: Some(true),
                has: Some("on the key ring".into()),
                passes: true,
                does: "Unlocks it with the obsidian key, then opens it".into(),
            }),
            r#"{"type":"map_exit","session":"kasimir","map":1,"room":1864,"dir":"s","to":{"map":1,"room":1865},"kind":"a locked door","mark":2,"needs":"the obsidian key","meets":true,"has":"on the key ring","passes":true,"does":"Unlocks it with the obsidian key, then opens it"}"#,
        ),
        (
            ToGateway::Settings {
                session: "kasimir".into(),
                layer: "character".into(),
                files: vec![
                    SettingsFile {
                        layer: "mine".into(),
                        path: "/data/settings.toml".into(),
                        exists: false,
                    },
                    SettingsFile {
                        layer: "character".into(),
                        path: "/data/characters/kasimir.toml".into(),
                        exists: true,
                    },
                ],
                rows: vec![SettingRow {
                    key: "health.flee_below_hp".into(),
                    label: "Flee below".into(),
                    help: "Leave the fight and run when HP falls below this.".into(),
                    group: "health".into(),
                    section: "staying_alive".into(),
                    tier: "essential".into(),
                    kind: SettingKind::Int { min: 0, max: 90 },
                    unit: "%".into(),
                    default: SettingValue::Int(25),
                    value: SettingValue::Int(35),
                    source: "character".into(),
                    own: Some(SettingValue::Int(35)),
                    megamud: Some("HP Run If Below".into()),
                }],
            },
            r#"{"type":"settings","session":"kasimir","layer":"character","files":[{"layer":"mine","path":"/data/settings.toml","exists":false},{"layer":"character","path":"/data/characters/kasimir.toml","exists":true}],"rows":[{"key":"health.flee_below_hp","label":"Flee below","help":"Leave the fight and run when HP falls below this.","group":"health","section":"staying_alive","tier":"essential","kind":{"kind":"int","min":0,"max":90},"unit":"%","default":25,"value":35,"source":"character","own":35,"megamud":"HP Run If Below"}]}"#,
        ),
        (
            ToGateway::Found {
                session: "kasimir".into(),
                query: "chief".into(),
                results: vec![Found {
                    kind: FoundKind::Monster,
                    name: "minotaur chieftain".into(),
                    rooms: vec![FoundRoom {
                        map: 1,
                        room: 1865,
                        name: "Large Wooden Room".into(),
                        steps: Some(46),
                        no_route: false,
                        why: None,
                        boss: true,
                    }],
                    count: 1,
                    monsters: Some(vec!["minotaur chieftain".into()]),
                }],
            },
            r#"{"type":"found","session":"kasimir","query":"chief","results":[{"kind":"monster","name":"minotaur chieftain","rooms":[{"map":1,"room":1865,"name":"Large Wooden Room","steps":46,"boss":true}],"count":1,"monsters":["minotaur chieftain"]}]}"#,
        ),
        (
            ToGateway::Parties {
                parties: vec![PartyStatus {
                    party: PartyDef {
                        id: "party-1".into(),
                        leader: "kasimir".into(),
                        followers: vec!["isolde".into(), "brynja".into()],
                        guards: Vec::new(),
                        attack_last: None,
                    },
                    members: vec![
                        MemberStatus {
                            session: "kasimir".into(),
                            state: MemberState::Joined,
                            detail: None,
                            rank: Some(PartyRank::Front),
                            guarding: None,
                            guarded_by: None,
                        },
                        MemberStatus {
                            session: "isolde".into(),
                            state: MemberState::Joined,
                            detail: None,
                            rank: Some(PartyRank::Back),
                            guarding: None,
                            guarded_by: None,
                        },
                        MemberStatus {
                            session: "brynja".into(),
                            state: MemberState::NotJoined,
                            detail: Some("in another room".into()),
                            rank: None,
                            guarding: None,
                            guarded_by: None,
                        },
                    ],
                }],
            },
            r#"{"type":"parties","parties":[{"party":{"id":"party-1","leader":"kasimir","followers":["isolde","brynja"]},"members":[{"session":"kasimir","state":"joined","rank":"front"},{"session":"isolde","state":"joined","rank":"back"},{"session":"brynja","state":"not_joined","detail":"in another room"}]}]}"#,
        ),
        (
            ToGateway::Blessings {
                characters: vec![Blessings {
                    session: "isolde".into(),
                    spells: vec![
                        BlessingSpell {
                            short: "bles".into(),
                            name: "bless".into(),
                            mana: 4,
                            chosen: true,
                            on: true,
                            others: vec![BlessingTarget {
                                name: "Kasimir".into(),
                                chosen: true,
                                on: false,
                            }],
                        },
                        BlessingSpell {
                            short: "aura".into(),
                            name: "holy aura".into(),
                            mana: 15,
                            chosen: false,
                            on: false,
                            others: Vec::new(),
                        },
                    ],
                }],
            },
            r#"{"type":"blessings","characters":[{"session":"isolde","spells":[{"short":"bles","name":"bless","mana":4,"chosen":true,"on":true,"others":[{"name":"Kasimir","chosen":true,"on":false}]},{"short":"aura","name":"holy aura","mana":15,"chosen":false,"on":false,"others":[]}]}]}"#,
        ),
    ]
}

/// The control messages, in `ToGateway` order.
fn control_messages() -> Vec<(ToGateway, &'static str)> {
    vec![
        (
            ToGateway::Resync {
                session: "kasimir".into(),
            },
            r#"{"type":"resync","session":"kasimir"}"#,
        ),
        (
            ToGateway::StateRequest {
                session: Some("kasimir".into()),
            },
            r#"{"type":"state_request","session":"kasimir"}"#,
        ),
        (
            ToGateway::WalkTo {
                session: "kasimir".into(),
                map: 1,
                room: 2150,
                stop_short: None,
                fight: None,
            },
            r#"{"type":"walk_to","session":"kasimir","map":1,"room":2150}"#,
        ),
        (
            ToGateway::WalkStop {
                session: "kasimir".into(),
            },
            r#"{"type":"walk_stop","session":"kasimir"}"#,
        ),
        (
            ToGateway::SysGoto {
                session: "kasimir".into(),
                town: "rhudaur".into(),
            },
            r#"{"type":"sys_goto","session":"kasimir","town":"rhudaur"}"#,
        ),
        (
            ToGateway::RecoverTo {
                session: "kasimir".into(),
                town: "silvermere".into(),
            },
            r#"{"type":"recover_to","session":"kasimir","town":"silvermere"}"#,
        ),
        (
            ToGateway::JourneyFight {
                session: "kasimir".into(),
                fight: false,
            },
            r#"{"type":"journey_fight","session":"kasimir","fight":false}"#,
        ),
        (
            ToGateway::MapRequest {
                session: "kasimir".into(),
                radius: Some(15),
                center: Some(RoomKey { map: 1, room: 1865 }),
            },
            r#"{"type":"map_request","session":"kasimir","radius":15,"center":{"map":1,"room":1865}}"#,
        ),
        (
            ToGateway::BotControl {
                session: "kasimir".into(),
                action: BotAction::Start,
            },
            r#"{"type":"bot_control","session":"kasimir","action":"start"}"#,
        ),
        (
            ToGateway::LoopsRequest {
                session: "kasimir".into(),
                anchor: None,
                radius: 15,
                doors: Some(true),
                query: Some("keep courtyard".into()),
                limit: Some(12),
            },
            r#"{"type":"loops_request","session":"kasimir","radius":15,"doors":true,"query":"keep courtyard","limit":12}"#,
        ),
        (
            ToGateway::WalkLoop {
                session: "kasimir".into(),
                id: "1:2140:8:doors:0".into(),
            },
            r#"{"type":"walk_loop","session":"kasimir","id":"1:2140:8:doors:0"}"#,
        ),
        (
            ToGateway::RunLoop {
                session: "kasimir".into(),
                id: "1:2140:8:doors:0".into(),
                skip: Some(vec![RoomKey { map: 1, room: 2156 }]),
            },
            r#"{"type":"run_loop","session":"kasimir","id":"1:2140:8:doors:0","skip":[{"map":1,"room":2156}]}"#,
        ),
        (
            ToGateway::StatsRequest {
                session: "kasimir".into(),
            },
            r#"{"type":"stats_request","session":"kasimir"}"#,
        ),
        (
            ToGateway::SpellPlanRequest {
                session: "kasimir".into(),
            },
            r#"{"type":"spell_plan_request","session":"kasimir"}"#,
        ),
        (
            ToGateway::GearPlanRequest(GearPlanRequest {
                session: "kasimir".into(),
                monsters: Some(GearMonsters::Names(vec![
                    "minotaur".into(),
                    "minotaur champion".into(),
                ])),
                what_if: Some(GearWhatIf {
                    level: Some(20),
                    str: Some(97),
                    load_percent: Some(54),
                    ..GearWhatIf::default()
                }),
                buffs: Some(vec!["song of valour".into()]),
                smash: Some(true),
                filter: Some(GearFilter::Now),
            }),
            r#"{"type":"gear_plan_request","session":"kasimir","monsters":{"names":["minotaur","minotaur champion"]},"what_if":{"level":20,"str":97,"load_percent":54},"buffs":["song of valour"],"smash":true,"filter":"now"}"#,
        ),
        (
            ToGateway::GearDetailRequest(GearDetailRequest {
                session: "kasimir".into(),
                item: 646,
                monsters: Some(GearMonsters::Loop("Mwodloop.mp".into())),
                what_if: None,
                buffs: None,
                smash: None,
            }),
            r#"{"type":"gear_detail_request","session":"kasimir","item":646,"monsters":{"loop":"Mwodloop.mp"}}"#,
        ),
        (
            ToGateway::CombatDetailRequest(CombatDetailRequest {
                session: "kasimir".into(),
                window: CombatWindow::Hour,
            }),
            r#"{"type":"combat_detail_request","session":"kasimir","window":"hour"}"#,
        ),
        (
            ToGateway::FightsRequest(FightsRequest {
                session: "kasimir".into(),
                party: true,
                since: Some("2026-10-17T12:00:00Z".into()),
            }),
            r#"{"type":"fights_request","session":"kasimir","party":true,"since":"2026-10-17T12:00:00Z"}"#,
        ),
        (
            ToGateway::MapSheetRequest(MapSheetRequest {
                session: "kasimir".into(),
                sheet: Some(1),
            }),
            r#"{"type":"map_sheet_request","session":"kasimir","sheet":1}"#,
        ),
        (
            ToGateway::MapRoomRequest(MapRoomRequest {
                session: "kasimir".into(),
                map: 1,
                room: 1865,
            }),
            r#"{"type":"map_room_request","session":"kasimir","map":1,"room":1865}"#,
        ),
        (
            ToGateway::MapExitRequest(MapExitRequest {
                session: "kasimir".into(),
                map: 1,
                room: 1864,
                dir: "s".into(),
            }),
            r#"{"type":"map_exit_request","session":"kasimir","map":1,"room":1864,"dir":"s"}"#,
        ),
        (
            ToGateway::StatsReset {
                session: "kasimir".into(),
                only: None,
            },
            r#"{"type":"stats_reset","session":"kasimir"}"#,
        ),
        (
            ToGateway::SettingsRequest {
                session: "kasimir".into(),
                layer: Some("server".into()),
            },
            r#"{"type":"settings_request","session":"kasimir","layer":"server"}"#,
        ),
        (
            ToGateway::SettingsSave {
                session: "kasimir".into(),
                layer: "character".into(),
                changes: vec![
                    SettingChange {
                        key: "health.flee_below_hp".into(),
                        value: Some(SettingValue::Int(35)),
                    },
                    SettingChange {
                        key: "spells.heal".into(),
                        value: None,
                    },
                ],
            },
            r#"{"type":"settings_save","session":"kasimir","layer":"character","changes":[{"key":"health.flee_below_hp","value":35},{"key":"spells.heal"}]}"#,
        ),
        (
            ToGateway::SaveLoop {
                session: "kasimir".into(),
                name: "Hidden Keep with Leo the Quick".into(),
                base: Some("HKEPLOOP.mp".into()),
                stops: vec![RoomKey { map: 9, room: 749 }, RoomKey { map: 9, room: 870 }],
            },
            r#"{"type":"save_loop","session":"kasimir","name":"Hidden Keep with Leo the Quick","base":"HKEPLOOP.mp","stops":[{"map":9,"room":749},{"map":9,"room":870}]}"#,
        ),
        (
            ToGateway::DeleteLoop {
                session: "kasimir".into(),
                id: "custom:hidden-keep-with-leo-the-quick".into(),
            },
            r#"{"type":"delete_loop","session":"kasimir","id":"custom:hidden-keep-with-leo-the-quick"}"#,
        ),
        (
            ToGateway::Find {
                session: "kasimir".into(),
                query: "chief".into(),
            },
            r#"{"type":"find","session":"kasimir","query":"chief"}"#,
        ),
        (
            ToGateway::SetMonsterRule {
                session: "kasimir".into(),
                pattern: "giant rat".into(),
                rule: Some(MonsterRuleKind::Ignore),
            },
            r#"{"type":"set_monster_rule","session":"kasimir","pattern":"giant rat","rule":"ignore"}"#,
        ),
        (
            ToGateway::SetAttackSpell {
                session: "kasimir".into(),
                spell: Some("mmis".into()),
            },
            r#"{"type":"set_attack_spell","session":"kasimir","spell":"mmis"}"#,
        ),
        (
            ToGateway::SetAreaSpell {
                session: "kasimir".into(),
                spell: Some("fbal".into()),
            },
            r#"{"type":"set_area_spell","session":"kasimir","spell":"fbal"}"#,
        ),
        (
            ToGateway::SetBossMode {
                session: "kasimir".into(),
                on: true,
            },
            r#"{"type":"set_boss_mode","session":"kasimir","on":true}"#,
        ),
        (
            ToGateway::SetFlee {
                session: "kasimir".into(),
                on: false,
            },
            r#"{"type":"set_flee","session":"kasimir","on":false}"#,
        ),
        (
            ToGateway::SetCombat {
                session: "kasimir".into(),
                on: false,
            },
            r#"{"type":"set_combat","session":"kasimir","on":false}"#,
        ),
        (
            ToGateway::SetCollectItems {
                session: "kasimir".into(),
                items: vec![CollectItem {
                    name: "darkwood ring".into(),
                    count: 4,
                }],
            },
            r#"{"type":"set_collect_items","session":"kasimir","items":[{"name":"darkwood ring","count":4}]}"#,
        ),
        (ToGateway::PartiesRequest, r#"{"type":"parties_request"}"#),
        (
            ToGateway::PartySave {
                party: PartyDef {
                    id: String::new(),
                    leader: "kasimir".into(),
                    followers: vec!["isolde".into(), "brynja".into()],
                    guards: Vec::new(),
                    attack_last: None,
                },
            },
            r#"{"type":"party_save","party":{"id":"","leader":"kasimir","followers":["isolde","brynja"]}}"#,
        ),
        (
            ToGateway::PartyDelete {
                id: "party-1".into(),
            },
            r#"{"type":"party_delete","id":"party-1"}"#,
        ),
        (
            ToGateway::PartyLeave {
                session: "isolde".into(),
            },
            r#"{"type":"party_leave","session":"isolde"}"#,
        ),
        (
            ToGateway::PartyJoin {
                session: "isolde".into(),
                party: "party-1".into(),
            },
            r#"{"type":"party_join","session":"isolde","party":"party-1"}"#,
        ),
        (
            ToGateway::PartyResync { party: None },
            r#"{"type":"party_resync"}"#,
        ),
        (
            ToGateway::BlessingsRequest,
            r#"{"type":"blessings_request"}"#,
        ),
        (
            ToGateway::BlessingsSave {
                session: "isolde".into(),
                spells: vec!["bles".into(), "aura".into()],
                on_others: BTreeMap::from([("bles".to_owned(), vec!["Kasimir".to_owned()])]),
            },
            r#"{"type":"blessings_save","session":"isolde","spells":["bles","aura"],"on_others":{"bles":["Kasimir"]}}"#,
        ),
    ]
}

fn relayed(messages: Vec<(ToGateway, &'static str)>) -> Vec<(ToClient, &'static str)> {
    messages
        .into_iter()
        .map(|(msg, json)| (msg.into_relayed().unwrap(), json))
        .collect()
}

fn to_client() -> Vec<(ToClient, &'static str)> {
    vec![
        (
            ToClient::Welcome {
                protocol: 1,
                server_build: "0.1.0".into(),
                sessions: vec![kasimir(SessionState::Realm, 42)],
            },
            r#"{"type":"welcome","protocol":1,"server_build":"0.1.0","sessions":[{"id":"kasimir","name":"Kasimir","server":"bbs.example.org:23","state":"realm","last_seq":42}]}"#,
        ),
        (
            ToClient::Refused {
                reason: "protocol mismatch: client speaks 2, gateway speaks 1".into(),
            },
            r#"{"type":"refused","reason":"protocol mismatch: client speaks 2, gateway speaks 1"}"#,
        ),
        (
            ToClient::SessionList {
                sessions: vec![kasimir(SessionState::Connecting, 0)],
            },
            r#"{"type":"session_list","sessions":[{"id":"kasimir","name":"Kasimir","server":"bbs.example.org:23","state":"connecting","last_seq":0}]}"#,
        ),
        (
            ToClient::SessionState {
                session: "kasimir".into(),
                state: SessionState::Lost,
            },
            r#"{"type":"session_state","session":"kasimir","state":"lost"}"#,
        ),
        (
            ToClient::Output {
                session: "kasimir".into(),
                seq: 43,
                text: "\u{1b}[1;32mObvious exits: north, south\u{1b}[0m\r\n".into(),
            },
            r#"{"type":"output","session":"kasimir","seq":43,"text":"\u001b[1;32mObvious exits: north, south\u001b[0m\r\n"}"#,
        ),
        (
            ToClient::History {
                session: "kasimir".into(),
                from_seq: 41,
                chunks: vec![
                    Chunk {
                        seq: 41,
                        text: "You notice nothing here.\r\n".into(),
                    },
                    Chunk {
                        seq: 42,
                        text: "[HP=30/30]: ".into(),
                    },
                ],
            },
            r#"{"type":"history","session":"kasimir","from_seq":41,"chunks":[{"seq":41,"text":"You notice nothing here.\r\n"},{"seq":42,"text":"[HP=30/30]: "}]}"#,
        ),
        (
            ToClient::Lagged {
                session: "kasimir".into(),
                missed: 120,
            },
            r#"{"type":"lagged","session":"kasimir","missed":120}"#,
        ),
        (
            ToClient::Error {
                message: "unknown session \"nobody\"".into(),
            },
            r#"{"type":"error","message":"unknown session \"nobody\""}"#,
        ),
    ]
    .into_iter()
    .chain(relayed(brain_messages()))
    .chain(relayed(control_messages()))
    .chain([
        (
            ToClient::Sent {
                session: "kasimir".into(),
                seq: 42,
                text: "********".into(),
            },
            r#"{"type":"sent","session":"kasimir","seq":42,"text":"********"}"#,
        ),
        (
            ToClient::BrainState { attached: true },
            r#"{"type":"brain_state","attached":true}"#,
        ),
        (
            ToClient::BrainLagged { missed: 17 },
            r#"{"type":"brain_lagged","missed":17}"#,
        ),
        (
            ToClient::LoggingOff {
                session: "kasimir".into(),
            },
            r#"{"type":"logging_off","session":"kasimir"}"#,
        ),
        (
            ToClient::UserInput {
                session: "kasimir".into(),
                text: "a rat".into(),
                from: "ui-3".into(),
            },
            r#"{"type":"user_input","session":"kasimir","text":"a rat","from":"ui-3"}"#,
        ),
        (
            ToClient::KeysSent {
                session: "kasimir".into(),
            },
            r#"{"type":"keys_sent","session":"kasimir"}"#,
        ),
        (
            ToClient::Accounts {
                accounts: Accounts {
                    servers: Vec::new(),
                    characters: vec![AccountCharacter {
                        id: "kasimir".into(),
                        name: "Kasimir".into(),
                        server: "home".into(),
                        autostart: false,
                        user: "ACCOUNT".into(),
                        password: "PASSWORD".into(),
                        email: None,
                        gender: None,
                        reason: Some("bad credentials".into()),
                    }],
                    presets: vec!["mbbsemu".into(), "silvermere".into()],
                },
            },
            r#"{"type":"accounts","accounts":{"servers":[],"characters":[{"id":"kasimir","name":"Kasimir","server":"home","autostart":false,"user":"ACCOUNT","password":"PASSWORD","reason":"bad credentials"}],"presets":["mbbsemu","silvermere"]}}"#,
        ),
        (
            ToClient::AccountsSaved { error: None },
            r#"{"type":"accounts_saved"}"#,
        ),
    ])
    .collect()
}

fn to_gateway() -> Vec<(ToGateway, &'static str)> {
    vec![
        (
            ToGateway::Hello {
                protocol: 1,
                client: ClientKind::Ui,
                token: Some("TOKEN".into()),
            },
            r#"{"type":"hello","protocol":1,"client":"ui","token":"TOKEN"}"#,
        ),
        (
            ToGateway::InputLine {
                session: "kasimir".into(),
                text: "look north".into(),
            },
            r#"{"type":"input_line","session":"kasimir","text":"look north"}"#,
        ),
        (
            ToGateway::InputKeys {
                session: "kasimir".into(),
                bytes: vec![13],
            },
            r#"{"type":"input_keys","session":"kasimir","bytes":[13]}"#,
        ),
        (
            ToGateway::HistoryRequest {
                session: "kasimir".into(),
                after_seq: Some(42),
                before_seq: None,
                max_chunks: 2000,
            },
            r#"{"type":"history_request","session":"kasimir","after_seq":42,"max_chunks":2000}"#,
        ),
        (
            ToGateway::Subscribe {
                sessions: Some(vec!["kasimir".into()]),
            },
            r#"{"type":"subscribe","sessions":["kasimir"]}"#,
        ),
        (
            ToGateway::SessionControl {
                session: "kasimir".into(),
                action: SessionAction::LogOff,
            },
            r#"{"type":"session_control","session":"kasimir","action":"log_off"}"#,
        ),
        (
            ToGateway::AccountsRequest,
            r#"{"type":"accounts_request"}"#,
        ),
        (
            ToGateway::AccountsSave {
                accounts: Accounts {
                    servers: vec![AccountServer {
                        id: "home".into(),
                        host: "bbs.example.org".into(),
                        port: 23,
                        preset: Some("mbbsemu".into()),
                        custom_logon: false,
                        can_sign_up: true,
                    }],
                    characters: vec![AccountCharacter {
                        id: "kasimir".into(),
                        name: "Kasimir".into(),
                        server: "home".into(),
                        autostart: true,
                        user: "ACCOUNT".into(),
                        password: "PASSWORD".into(),
                        email: Some("h@h.com".into()),
                        gender: Some("F".into()),
                        reason: None,
                    }],
                    presets: Vec::new(),
                },
            },
            r#"{"type":"accounts_save","accounts":{"servers":[{"id":"home","host":"bbs.example.org","port":23,"preset":"mbbsemu","custom_logon":false,"can_sign_up":true}],"characters":[{"id":"kasimir","name":"Kasimir","server":"home","autostart":true,"user":"ACCOUNT","password":"PASSWORD","email":"h@h.com","gender":"F"}],"presets":[]}}"#,
        ),
    ]
    .into_iter()
    .chain(control_messages())
    .chain(brain_messages())
    .chain([
        (
            ToGateway::ReadyToLeave {
                session: "kasimir".into(),
                clean: true,
            },
            r#"{"type":"ready_to_leave","session":"kasimir","clean":true}"#,
        ),
        (
            ToGateway::Arbitrate {
                session: "kasimir".into(),
                on: true,
            },
            r#"{"type":"arbitrate","session":"kasimir","on":true}"#,
        ),
        (
            ToGateway::PositionTrace {
                session: "kasimir".into(),
                entry: serde_json::json!({"kind": "room", "how": "followed", "count": 1}),
            },
            r#"{"type":"position_trace","session":"kasimir","entry":{"count":1,"how":"followed","kind":"room"}}"#,
        ),
    ])
    .collect()
}

#[test]
fn walk_to_may_say_whether_to_stop_short() {
    let msg = ToGateway::WalkTo {
        session: "kasimir".into(),
        map: 1,
        room: 1865,
        stop_short: Some(false),
        fight: None,
    };
    let json = r#"{"type":"walk_to","session":"kasimir","map":1,"room":1865,"stop_short":false}"#;
    assert_eq!(msg.to_json(), json);
    assert_eq!(ToGateway::from_json(json).unwrap(), msg);
    assert!(include_str!("../../../docs/protocol.md").contains(json));
}

#[test]
fn walk_to_may_say_not_to_fight_on_the_way() {
    let msg = ToGateway::WalkTo {
        session: "kasimir".into(),
        map: 1,
        room: 2150,
        stop_short: None,
        fight: Some(false),
    };
    let json = r#"{"type":"walk_to","session":"kasimir","map":1,"room":2150,"fight":false}"#;
    assert_eq!(msg.to_json(), json);
    assert_eq!(ToGateway::from_json(json).unwrap(), msg);
    assert!(include_str!("../../../docs/protocol.md").contains(json));
}

#[test]
fn stats_reset_may_zero_only_the_run_or_the_combat_numbers() {
    for (only, json) in [
        (
            StatsPart::Run,
            r#"{"type":"stats_reset","session":"kasimir","only":"run"}"#,
        ),
        (
            StatsPart::Combat,
            r#"{"type":"stats_reset","session":"kasimir","only":"combat"}"#,
        ),
    ] {
        let msg = ToGateway::StatsReset {
            session: "kasimir".into(),
            only: Some(only),
        };
        assert_eq!(msg.to_json(), json);
        assert_eq!(ToGateway::from_json(json).unwrap(), msg);
        assert!(include_str!("../../../docs/protocol.md").contains(json));
    }
}

#[test]
fn party_resync_may_name_one_party() {
    let msg = ToGateway::PartyResync {
        party: Some("party-1".into()),
    };
    let json = r#"{"type":"party_resync","party":"party-1"}"#;
    assert_eq!(msg.to_json(), json);
    assert_eq!(ToGateway::from_json(json).unwrap(), msg);
    assert!(include_str!("../../../docs/protocol.md").contains(json));
}

#[test]
fn to_client_fixed_json_and_round_trip() {
    let cases = to_client();
    let types: Vec<_> = cases.iter().map(|(msg, _)| msg.type_name()).collect();
    assert_eq!(types, ToClient::TYPES, "one case per variant, in order");
    for (msg, json) in cases {
        assert_eq!(msg.to_json(), json);
        assert_eq!(ToClient::from_json(json).unwrap(), msg);
        assert_eq!(ToClient::from_json(&msg.to_json()).unwrap(), msg);
    }
}

#[test]
fn to_gateway_fixed_json_and_round_trip() {
    let cases = to_gateway();
    let types: Vec<_> = cases.iter().map(|(msg, _)| msg.type_name()).collect();
    assert_eq!(types, ToGateway::TYPES, "one case per variant, in order");
    for (msg, json) in cases {
        assert_eq!(msg.to_json(), json);
        assert_eq!(ToGateway::from_json(json).unwrap(), msg);
        assert_eq!(ToGateway::from_json(&msg.to_json()).unwrap(), msg);
    }
}

#[test]
fn optional_fields_may_be_left_out() {
    let cases = [
        (
            ToGateway::Hello {
                protocol: 1,
                client: ClientKind::Brain,
                token: None,
            },
            r#"{"type":"hello","protocol":1,"client":"brain"}"#,
        ),
        (
            ToGateway::HistoryRequest {
                session: "kasimir".into(),
                after_seq: None,
                before_seq: Some(43),
                max_chunks: 2000,
            },
            r#"{"type":"history_request","session":"kasimir","before_seq":43,"max_chunks":2000}"#,
        ),
        (
            ToGateway::HistoryRequest {
                session: "kasimir".into(),
                after_seq: None,
                before_seq: None,
                max_chunks: 100,
            },
            r#"{"type":"history_request","session":"kasimir","max_chunks":100}"#,
        ),
        (
            ToGateway::Subscribe { sessions: None },
            r#"{"type":"subscribe"}"#,
        ),
        (
            ToGateway::StateRequest { session: None },
            r#"{"type":"state_request"}"#,
        ),
        (
            ToGateway::BrainInfo {
                build: "0.1.0".into(),
                started_at: "2026-10-19T12:00:00Z".into(),
                world_pack: None,
            },
            r#"{"type":"brain_info","build":"0.1.0","started_at":"2026-10-19T12:00:00Z"}"#,
        ),
        (
            ToGateway::Character {
                session: "kasimir".into(),
                state: Box::default(),
            },
            r#"{"type":"character","session":"kasimir","state":{}}"#,
        ),
    ];
    for (msg, json) in cases {
        assert_eq!(msg.to_json(), json);
        assert_eq!(ToGateway::from_json(json).unwrap(), msg);
    }
    // A loops request with only a radius: no query, no limit, the character's room.
    assert_eq!(
        ToGateway::from_json(r#"{"type":"loops_request","session":"kasimir","radius":8}"#).unwrap(),
        ToGateway::LoopsRequest {
            session: "kasimir".into(),
            anchor: None,
            radius: 8,
            doors: None,
            query: None,
            limit: None,
        }
    );
    // An explicit null reads the same as a missing field.
    assert_eq!(
        ToGateway::from_json(r#"{"type":"subscribe","sessions":null}"#).unwrap(),
        ToGateway::Subscribe { sessions: None }
    );
}

#[test]
fn unknown_type_is_a_typed_error() {
    assert!(matches!(
        ToGateway::from_json(r#"{"type":"teleport","session":"kasimir"}"#),
        Err(DecodeError::UnknownType(kind)) if kind == "teleport"
    ));
    // A gateway → client type sent the wrong way is unknown too.
    assert!(matches!(
        ToGateway::from_json(r#"{"type":"output","session":"kasimir","seq":1,"text":""}"#),
        Err(DecodeError::UnknownType(kind)) if kind == "output"
    ));
    assert!(matches!(
        ToClient::from_json(r#"{"type":"hello","protocol":1,"client":"ui"}"#),
        Err(DecodeError::UnknownType(kind)) if kind == "hello"
    ));
    assert!(matches!(
        ToClient::from_json(r#"{"type":7}"#),
        Err(DecodeError::UnknownType(kind)) if kind == "7"
    ));
}

#[test]
fn malformed_messages_are_typed_errors() {
    assert!(matches!(
        ToGateway::from_json("not json"),
        Err(DecodeError::NotJson(_))
    ));
    assert!(matches!(
        ToGateway::from_json("[1, 2]"),
        Err(DecodeError::NotJson(_))
    ));
    assert!(matches!(
        ToGateway::from_json(r#"{"session":"kasimir"}"#),
        Err(DecodeError::MissingType)
    ));
    // A known type with a missing or wrongly typed field.
    assert!(matches!(
        ToGateway::from_json(r#"{"type":"input_line","session":"kasimir"}"#),
        Err(DecodeError::Invalid { kind, .. }) if kind == "input_line"
    ));
    assert!(matches!(
        ToGateway::from_json(r#"{"type":"input_keys","session":"kasimir","bytes":[256]}"#),
        Err(DecodeError::Invalid { kind, .. }) if kind == "input_keys"
    ));
    assert!(matches!(
        ToClient::from_json(r#"{"type":"session_state","session":"kasimir","state":"asleep"}"#),
        Err(DecodeError::Invalid { kind, .. }) if kind == "session_state"
    ));
}

#[test]
fn protocol_mismatch_names_both_numbers() {
    assert_eq!(protocol_mismatch(PROTOCOL), None);
    assert_eq!(
        protocol_mismatch(PROTOCOL + 1).unwrap(),
        format!(
            "protocol mismatch: client speaks {}, gateway speaks {PROTOCOL}",
            PROTOCOL + 1
        )
    );
}

#[test]
fn a_monster_rule_is_removed_with_a_null() {
    let json =
        r#"{"type":"set_monster_rule","session":"kasimir","pattern":"giant rat","rule":null}"#;
    let msg = ToGateway::SetMonsterRule {
        session: "kasimir".into(),
        pattern: "giant rat".into(),
        rule: None,
    };
    assert_eq!(msg.to_json(), json);
    assert_eq!(ToGateway::from_json(json).unwrap(), msg);
    assert!(include_str!("../../../docs/protocol.md").contains(json));
}

#[test]
fn an_attack_spell_goes_back_to_auto_with_a_null() {
    let json = r#"{"type":"set_attack_spell","session":"kasimir","spell":null}"#;
    let msg = ToGateway::SetAttackSpell {
        session: "kasimir".into(),
        spell: None,
    };
    assert_eq!(msg.to_json(), json);
    assert_eq!(ToGateway::from_json(json).unwrap(), msg);
    assert!(include_str!("../../../docs/protocol.md").contains(json));
}

#[test]
fn every_example_is_in_the_docs() {
    let readme = include_str!("../README.md");
    let protocol = include_str!("../../../docs/protocol.md");
    let examples = to_client()
        .into_iter()
        .map(|(_, json)| json)
        .chain(to_gateway().into_iter().map(|(_, json)| json));
    for json in examples {
        assert!(readme.contains(json), "README.md lacks {json}");
        assert!(protocol.contains(json), "docs/protocol.md lacks {json}");
    }
}

#[test]
fn families_say_who_may_send_what() {
    for (msg, _) in to_gateway() {
        let family = msg.family();
        let want = match msg.type_name() {
            "resync"
            | "state_request"
            | "walk_to"
            | "walk_stop"
            | "sys_goto"
            | "recover_to"
            | "journey_fight"
            | "map_request"
            | "bot_control"
            | "loops_request"
            | "walk_loop"
            | "run_loop"
            | "stats_request"
            | "spell_plan_request"
            | "gear_plan_request"
            | "gear_detail_request"
            | "combat_detail_request"
            | "fights_request"
            | "map_sheet_request"
            | "map_room_request"
            | "map_exit_request"
            | "stats_reset"
            | "settings_request"
            | "settings_save"
            | "save_loop"
            | "delete_loop"
            | "find"
            | "set_monster_rule"
            | "set_attack_spell"
            | "set_area_spell"
            | "set_boss_mode"
            | "set_flee"
            | "set_combat"
            | "set_collect_items"
            | "parties_request"
            | "party_save"
            | "party_delete"
            | "party_leave"
            | "party_join"
            | "party_resync"
            | "blessings_request"
            | "blessings_save" => Family::Control,
            "event" | "character" | "character_patch" | "brain_info" | "notice" | "warning"
            | "map_view" | "loops" | "stats" | "spell_plan" | "gear_plan" | "gear_detail"
            | "combat_detail" | "fights" | "map_sheet" | "map_room" | "map_exit" | "settings"
            | "found" | "parties" | "blessings" => Family::Brain,
            "ready_to_leave" | "arbitrate" | "position_trace" => Family::BrainToGateway,
            _ => Family::Gateway,
        };
        assert_eq!(family, want, "{}", msg.type_name());
        // Relayed messages keep their type; the gateway's own are not relayed.
        let name = msg.type_name();
        match msg.into_relayed() {
            Some(relayed) => {
                assert_ne!(family, Family::Gateway);
                assert_eq!(relayed.type_name(), name);
            }
            None => assert!(
                matches!(family, Family::Gateway | Family::BrainToGateway),
                "{name}"
            ),
        }
    }
    assert!(Family::Gateway.allowed_from(ClientKind::Ui));
    assert!(Family::Gateway.allowed_from(ClientKind::Brain));
    assert!(Family::Control.allowed_from(ClientKind::Ui));
    assert!(!Family::Control.allowed_from(ClientKind::Brain));
    assert!(Family::Brain.allowed_from(ClientKind::Brain));
    assert!(!Family::Brain.allowed_from(ClientKind::Ui));
    assert!(Family::BrainToGateway.allowed_from(ClientKind::Brain));
    assert!(!Family::BrainToGateway.allowed_from(ClientKind::Ui));
}

#[test]
fn a_message_names_its_session_when_it_has_one() {
    for (msg, json) in to_client() {
        let value: serde_json::Value = serde_json::from_str(json).unwrap();
        assert_eq!(
            msg.session(),
            value.get("session").and_then(|s| s.as_str()),
            "{json}"
        );
    }
}

#[test]
fn a_patch_and_fields_pass_through_as_any_json() {
    let json = r#"{"type":"character_patch","session":"kasimir","patch":[1,"two",{"three":null}]}"#;
    let msg = ToGateway::from_json(json).unwrap();
    assert_eq!(msg.to_json(), json);
    // A snapshot with fields the struct doesn't know yet still reads.
    let json = r#"{"type":"character","session":"kasimir","state":{"hp":3,"mood":"grim"}}"#;
    let ToClient::Character { state, .. } = ToClient::from_json(json).unwrap() else {
        panic!("expected a character");
    };
    assert_eq!(state.hp, Some(3));
}

#[test]
fn the_old_rule_names_are_read_as_ignore() {
    // `never_fight` and `flee_from` became `ignore` (C-073): a UI or store from before still
    // speaks them.
    for old in ["never_fight", "flee_from", "ignore"] {
        let kind: MonsterRuleKind = serde_json::from_str(&format!("\"{old}\"")).unwrap();
        assert_eq!(kind, MonsterRuleKind::Ignore, "{old}");
    }
    assert_eq!(
        serde_json::to_string(&MonsterRuleKind::Off).unwrap(),
        "\"off\""
    );
}

/// What is in the room (C-164): an empty room is `{}`, not left out, and a flag that is false
/// is left out of a monster or a player.
#[test]
fn room_here_leaves_out_what_is_empty_or_false() {
    use wayfarer_proto::{CoinCount, HereItem, HereMonster, HerePlayer, RoomHere};
    let empty = CharacterState {
        here: Some(RoomHere::default()),
        ..CharacterState::default()
    };
    assert_eq!(serde_json::to_string(&empty).unwrap(), r#"{"here":{}}"#);
    let here = RoomHere {
        monsters: vec![HereMonster {
            name: "orc rogue".into(),
            count: 2,
            hostile: true,
            boss: false,
            fought: true,
        }],
        players: vec![HerePlayer {
            name: "Lexi".into(),
            ours: false,
        }],
        items: vec![HereItem {
            name: "darkwood ring".into(),
            count: 1,
        }],
        coins: vec![CoinCount {
            coin: "gold crowns".into(),
            count: 5,
        }],
    };
    let json = serde_json::to_string(&here).unwrap();
    assert_eq!(
        json,
        r#"{"monsters":[{"name":"orc rogue","count":2,"hostile":true,"fought":true}],"players":[{"name":"Lexi"}],"items":[{"name":"darkwood ring","count":1}],"coins":[{"coin":"gold crowns","count":5}]}"#
    );
    assert_eq!(serde_json::from_str::<RoomHere>(&json).unwrap(), here);
}

#[test]
fn a_setting_row_from_a_brain_older_than_the_sections_has_none() {
    let row: SettingRow = serde_json::from_str(
        r#"{"key":"health.flee_below_hp","label":"Flee below","help":"h.","group":"health","tier":"essential","kind":{"kind":"bool"},"unit":"","default":true,"value":true,"source":"default"}"#,
    )
    .unwrap();
    assert_eq!(row.section, "");
}
