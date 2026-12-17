# wayfarer-proto

The messages the gateway, the brain and the UIs exchange over WebSocket
(`docs/plan/02-architecture.md`, "The wire protocol"): Rust types with serde JSON, and the
TypeScript for the web UI generated from them. No I/O. The full list with what each message
means is in [`docs/protocol.md`](../../docs/protocol.md).

- `PROTOCOL` is the version both sides send in the handshake; a mismatch is refused with both
  numbers in the reason (`protocol_mismatch`). Adding a message bumps nothing; removing or
  changing one bumps `PROTOCOL`.
- `ToClient` (gateway → client) and `ToGateway` (client → gateway) are enums tagged by a
  `"type"` field. The brain's messages and the UIs' control messages are in both, since the
  gateway relays them: `ToGateway::family()` says who may send one (`Family::Gateway`: anyone;
  `Control`: a UI; `Brain` and `BrainToGateway`: the brain) and `into_relayed()` turns it into the `ToClient` the
  gateway passes on. `ToClient::session()` names the session a message is about, for
  subscription filtering.
- `CharacterState` is the brain's snapshot of a character: flat, every field optional and left
  out of the JSON until known. `character_patch` carries a JSON merge patch (RFC 7386) over
  its shape; `event.fields` and `patch` are plain `serde_json` values the gateway never reads. `from_json` returns a `DecodeError` (`NotJson`, `MissingType`,
  `UnknownType`, `Invalid`) for anything it can't read; the receiver reports it and carries on.

## TypeScript

The generated files are committed in `ui/src/proto/` (`index.ts` re-exports them all and
holds `PROTOCOL`). A test fails when they drift from the Rust types; regenerate with

```sh
cargo test -p wayfarer-proto -- --ignored regenerate
```

## Examples

One of each message, exactly as serialized (a test checks they match).

Gateway → client:

```json
{"type":"welcome","protocol":1,"server_build":"0.1.0","sessions":[{"id":"kasimir","name":"Kasimir","server":"bbs.example.org:23","state":"realm","last_seq":42}]}
{"type":"refused","reason":"protocol mismatch: client speaks 2, gateway speaks 1"}
{"type":"session_list","sessions":[{"id":"kasimir","name":"Kasimir","server":"bbs.example.org:23","state":"connecting","last_seq":0}]}
{"type":"session_state","session":"kasimir","state":"lost"}
{"type":"output","session":"kasimir","seq":43,"text":"\u001b[1;32mObvious exits: north, south\u001b[0m\r\n"}
{"type":"history","session":"kasimir","from_seq":41,"chunks":[{"seq":41,"text":"You notice nothing here.\r\n"},{"seq":42,"text":"[HP=30/30]: "}]}
{"type":"lagged","session":"kasimir","missed":120}
{"type":"error","message":"unknown session \"nobody\""}
{"type":"sent","session":"kasimir","seq":42,"text":"********"}
{"type":"brain_state","attached":true}
{"type":"brain_lagged","missed":17}
{"type":"logging_off","session":"kasimir"}
{"type":"user_input","session":"kasimir","text":"a rat","from":"ui-3"}
{"type":"keys_sent","session":"kasimir"}
{"type":"accounts","accounts":{"servers":[],"characters":[{"id":"kasimir","name":"Kasimir","server":"home","autostart":false,"user":"ACCOUNT","password":"PASSWORD","reason":"bad credentials"}],"presets":["mbbsemu","silvermere"]}}
{"type":"accounts_saved"}
```

Client → gateway:

```json
{"type":"hello","protocol":1,"client":"ui","token":"TOKEN"}
{"type":"input_line","session":"kasimir","text":"look north"}
{"type":"input_keys","session":"kasimir","bytes":[13]}
{"type":"history_request","session":"kasimir","after_seq":42,"max_chunks":2000}
{"type":"subscribe","sessions":["kasimir"]}
{"type":"session_control","session":"kasimir","action":"log_off"}
{"type":"accounts_request"}
{"type":"accounts_save","accounts":{"servers":[{"id":"home","host":"bbs.example.org","port":23,"preset":"mbbsemu","custom_logon":false,"can_sign_up":true}],"characters":[{"id":"kasimir","name":"Kasimir","server":"home","autostart":true,"user":"ACCOUNT","password":"PASSWORD","email":"h@h.com","gender":"F"}],"presets":[]}}
{"type":"resync","session":"kasimir"}
{"type":"state_request","session":"kasimir"}
{"type":"walk_to","session":"kasimir","map":1,"room":2150}
{"type":"walk_stop","session":"kasimir"}
{"type":"sys_goto","session":"kasimir","town":"rhudaur"}
{"type":"recover_to","session":"kasimir","town":"silvermere"}
{"type":"journey_fight","session":"kasimir","fight":false}
{"type":"map_request","session":"kasimir","radius":15,"center":{"map":1,"room":1865}}
{"type":"bot_control","session":"kasimir","action":"start"}
{"type":"loops_request","session":"kasimir","radius":8}
{"type":"loops_request","session":"kasimir","radius":15,"doors":true,"query":"keep courtyard","limit":12}
{"type":"walk_loop","session":"kasimir","id":"1:2140:8:doors:0"}
{"type":"run_loop","session":"kasimir","id":"1:2140:8:doors:0","skip":[{"map":1,"room":2156}]}
{"type":"stats_request","session":"kasimir"}
{"type":"spell_plan_request","session":"kasimir"}
{"type":"gear_plan_request","session":"kasimir","monsters":{"names":["minotaur","minotaur champion"]},"what_if":{"level":20,"str":97,"load_percent":54},"buffs":["song of valour"],"smash":true,"filter":"now"}
{"type":"gear_detail_request","session":"kasimir","item":646,"monsters":{"loop":"Mwodloop.mp"}}
{"type":"combat_detail_request","session":"kasimir","window":"hour"}
{"type":"fights_request","session":"kasimir","party":true,"since":"2026-10-17T12:00:00Z"}
{"type":"map_sheet_request","session":"kasimir","sheet":1}
{"type":"map_room_request","session":"kasimir","map":1,"room":1865}
{"type":"map_exit_request","session":"kasimir","map":1,"room":1864,"dir":"s"}
{"type":"stats_reset","session":"kasimir"}
{"type":"settings_request","session":"kasimir","layer":"server"}
{"type":"settings_save","session":"kasimir","layer":"character","changes":[{"key":"health.flee_below_hp","value":35},{"key":"spells.heal"}]}
{"type":"save_loop","session":"kasimir","name":"Hidden Keep with Leo the Quick","base":"HKEPLOOP.mp","stops":[{"map":9,"room":749},{"map":9,"room":870}]}
{"type":"delete_loop","session":"kasimir","id":"custom:hidden-keep-with-leo-the-quick"}
{"type":"find","session":"kasimir","query":"chief"}
{"type":"set_monster_rule","session":"kasimir","pattern":"giant rat","rule":"ignore"}
{"type":"set_attack_spell","session":"kasimir","spell":"mmis"}
{"type":"set_area_spell","session":"kasimir","spell":"fbal"}
{"type":"set_boss_mode","session":"kasimir","on":true}
{"type":"set_flee","session":"kasimir","on":false}
{"type":"set_combat","session":"kasimir","on":false}
{"type":"set_collect_items","session":"kasimir","items":[{"name":"darkwood ring","count":4}]}
{"type":"parties_request"}
{"type":"party_save","party":{"id":"","leader":"kasimir","followers":["isolde","brynja"]}}
{"type":"party_delete","id":"party-1"}
{"type":"party_leave","session":"isolde"}
{"type":"party_join","session":"isolde","party":"party-1"}
{"type":"party_resync"}
{"type":"blessings_request"}
{"type":"blessings_save","session":"isolde","spells":["bles","aura"],"on_others":{"bles":["Kasimir"]}}
```

Brain → gateway → UIs (the same JSON both ways):

```json
{"type":"event","session":"kasimir","seq":43,"line_no":88,"name":"you_hit","cat":"combat","fields":{"dmg":"1","target":"fat giant rat","verb":"punch"},"line":"You punch fat giant rat for 1 damage!","colours":[[0,"0;33"]]}
{"type":"character","session":"kasimir","state":{"name":"Kasimir","race":"Human","class":"Warrior","level":3,"hp":30,"hp_max":35,"exp":1520,"stats":{"strength":60,"agility":50},"room_title":"Newhaven, Village Entrance","room_exits":["north","south"],"in_combat":false,"statuses":[],"prompt_form":"hp","parse":{"lines":412,"unclassified":3},"synced_at":"2026-10-19T12:00:05Z","updated_seq":43,"coins":{"copper":320,"carried":[{"coin":"silver nobles","count":32}]},"carrying":["padded vest","dagger"],"encumbrance":{"current":520,"max":3792,"level":"None"},"kills":4,"position":{"map":1,"room":2140,"candidates":1,"title":"Newhaven, Village Entrance"},"walking":{"to":{"map":1,"room":2150},"name":"Newhaven, Arena","steps_left":3,"step":1,"commands":["w","w","d"]},"bot":{"state":"running","mode":"fight","narration":"Fight: large giant rat","doing":"attacking large giant rat","journey":{"name":"Newhaven, Arena","to":{"map":1,"room":2150}},"monster_rules":[{"pattern":"gigantic black ooze","rule":"ignore","source":"default"}],"attack_spells":[{"short":"mmis","name":"magic missile","mana":3}],"attack_spell":"mmis","boss_mode":true,"combat_off":true,"collect_items":[{"name":"darkwood ring","count":4}],"area_spells":[{"short":"fbal","name":"fireball","mana":34}]}}}
{"type":"character_patch","session":"kasimir","patch":{"hp":23,"in_combat":true,"room_title":null}}
{"type":"brain_info","build":"0.1.0 (3f2a9c1)","started_at":"2026-10-19T12:00:00Z","world_pack":{"path":"worlds/stock-1.11p.sqlite","hash":"sha256:5d41402abc4b2a76"}}
{"type":"notice","session":"kasimir","text":"re-synced"}
{"type":"warning","text":"world pack not found; walking blind"}
{"type":"map_view","session":"kasimir","center":{"map":1,"room":2140},"level":0,"rooms":[{"map":1,"room":2140,"name":"Newhaven, Village Entrance","x":0,"y":0,"level":0,"spawns":false,"visited":true,"candidate":true,"collides":false},{"map":1,"room":2141,"name":"Newhaven, Weapons Shop","x":0,"y":-1,"level":0,"spawns":false,"kind":"shop","visited":false,"candidate":false,"collides":false}],"exits":[{"from":{"map":1,"room":2140},"to":{"map":1,"room":2141},"dir":"n","kind":"plain","one_way":false}],"route":[{"map":1,"room":2140},{"map":1,"room":2141}]}
{"type":"loops","session":"kasimir","anchor":{"map":1,"room":2140},"radius":8,"doors":true,"generated":[{"id":"1:2140:8:doors:0","name":"Newhaven","stops":[{"map":1,"room":2150,"name":"Newhaven, Arena","monsters":["giant rat"],"arena":true,"lair":false,"regen":0,"bosses":[]},{"map":1,"room":2152,"name":"Dungeon, Entrance","monsters":["giant rat"],"arena":false,"lair":true,"regen":1,"bosses":[]}],"path":[{"map":1,"room":2150},{"map":1,"room":2152},{"map":1,"room":2150}],"steps":2,"doors":1,"distance":1}],"megamud":[{"file":"NARNLOO2.mp","description":"Newhaven Arena","author":"Spork ZSpoon","path":[{"map":1,"room":2150},{"map":1,"room":2152},{"map":1,"room":2150}],"steps":2,"exact":2,"stops":[{"map":1,"room":2150,"name":"Newhaven, Arena","monsters":["giant rat"],"arena":true,"lair":false,"regen":0,"bosses":[]},{"map":1,"room":2152,"name":"Dungeon, Entrance","monsters":["giant rat"],"arena":false,"lair":true,"regen":1,"bosses":[]}],"runnable":true,"distance":1}],"custom":[],"matches":2}
{"type":"stats","session":"kasimir","runs":[{"started_at":"2026-10-19T12:00:00Z","minutes":2,"exp_per_hour":540,"kills":2,"deaths":0,"flees":0,"rests":1,"exp_gained":18}],"samples":[{"at":"2026-10-19T12:01:00Z","exp":355,"hp":30}],"combat":{"since":"2026-10-24T12:00:00Z","swings":4,"accuracy_per_mille":750,"crit_rate_per_mille":333,"rows":[{"kind":"hit","count":2,"per_mille":500,"min":21,"max":84,"avg_tenths":525}],"misses":1,"dodged":0,"glances":0,"backstab_tries":0,"backstab_crits":0,"cast_misses":0,"cast_accuracy_per_mille":0,"kills":1,"flees":0,"lowest_hp":50,"weaves_resisted":0,"spell_kills":0,"intercepts":0,"no_weave":[],"attacks":[{"kind":"cast","name":"god's wrath","tries":4,"hits":3,"crits":0,"misses":0,"dodged":0,"glances":0,"resisted":1,"min":21,"max":40,"avg_tenths":300,"mana":56,"per_mana_hundredths":160,"casts":3,"lines":3,"elements":[{"element":1,"damage":90}],"area_seen":0}],"taken":{"blows":10,"hits":6,"misses":2,"dodged":1,"deflected":1,"min":4,"max":30,"avg_tenths":145,"spell_hits":1,"spell_damage":14,"elements":[{"element":1,"damage":14}]},"monsters":[{"name":"salamander","kills":1,"exp":1500,"rounds":3,"dealt":225,"taken":87,"blows":10,"hits":6,"elements":[]}],"elements":[{"element":1,"damage":90}]},"time":{"fight_secs":52,"flee_secs":0,"rest_secs":30,"walk_secs":25,"upkeep_secs":3,"wait_secs":10,"paused_secs":0,"away_secs":0},"stashed":[{"room":"15:12","gold":76,"silver":9,"copper":6}]}
{"type":"spell_plan","session":"kasimir","cash":520,"items":[{"spell":"mend","spell_level":3,"scroll":"scroll of mend","shop":"Newhaven Spell Shop","map":1,"room":2144,"price":800,"steps":12,"usable":true,"affordable":false}]}
{"type":"gear_plan","session":"kasimir","inputs":{"class":"Witchunter","race":"Kang","level":15,"str":95,"int":30,"wil":45,"agi":56,"hea":91,"cha":41,"load_percent":51,"what_if":["level"],"buffs":["song of valour"],"smash":false},"monsters":[{"number":60,"name":"minotaur champion","hp":200,"ac":40,"dr":50,"dodge":0,"rooms":1,"boss":true}],"buffs_offered":[{"name":"song of valour","classes":["Bard"],"effect":"song of valour: +5 AV"}],"rows":[{"item":646,"name":"Magebane sword","min_damage":10,"max_damage":24,"speed":1600,"str_req":60,"min_level":15,"two_handed":false,"status":"now","reasons":[],"sources":[{"kind":"quest","name":"huge dwarven witchunter"}],"load_percent":51,"moves":[{"move":"bash","energy":620,"blows":[1,2,1],"hit":745,"crit":0,"damage_round1":364,"kill_round1":52,"kill_round2":458,"rounds":376}],"best_move":"bash","best":true,"note":"Anti-Magic resists friendly buffs some of the time: a ticked buff may not take"}],"areas":["Dwarven Mines","Newhaven"]}
{"type":"gear_detail","session":"kasimir","item":646,"name":"Magebane sword","inputs":{"class":"Witchunter","race":"Kang","level":15,"str":95,"int":30,"wil":45,"agi":56,"hea":91,"cha":41,"load_percent":51,"what_if":[],"buffs":[],"smash":false},"monsters":[{"number":405,"name":"kobold warrior","hp":50,"ac":35,"dr":20,"dodge":0,"rooms":0}],"load_percent":51,"moves":[{"move":"attack","energy":310,"blows_per_round":[3,3,3,3,3,4,3,3],"monsters":[{"monster":405,"hit":819,"crit":8,"dodge":0,"damage":[17,33],"crit_damage":[64,130],"damage_per_blow":209,"damage_round1":627,"damage_round2":627,"kill_by_round":[530,960,999,1000,1000,1000,1000,1000],"rounds":151}]}]}
{"type":"combat_detail","session":"kasimir","window":"hour","hists":[{"kind":"round","values":[[0,3],[21,1],[84,2]]},{"kind":"cast","name":"god's wrath","values":[[30,1]]}]}
{"type":"fights","session":"kasimir","since":"2026-10-17T12:00:00Z","members":["kasimir"],"fights":2,"rounds":[{"rounds":"1","fights":1},{"rounds":"2","fights":0},{"rounds":"3-5","fights":0},{"rounds":"6+","fights":1}],"one_round":[{"held":"3 magma worm","times":1,"damage":160,"per_kill":53,"opened_by":{"member":"kasimir","kind":"cast","name":"earthquake","lines":1},"exp_each":900}],"longer":1,"longer_rounds_tenths":100,"longer_rows":[{"started_at":"2026-10-17T12:03:00Z","held":"fire giant","room":{"map":1,"room":2150},"rounds":10,"damage":120,"per_round":12,"taken":200,"kills":0,"exp":0,"result":"fled","hp_percent":27,"members":[{"member":"kasimir","damage":120,"taken":200,"sources":[{"kind":"swing","damage":120,"lines":20}]}]}],"round_ms":5000,"fought_rounds":11,"totals":[{"member":"kasimir","damage":280,"taken":200,"sources":[{"kind":"cast","name":"earthquake","damage":160,"lines":1,"about":480},{"kind":"swing","damage":120,"lines":20}]}],"minutes":[{"at":"2026-10-17T12:01:00Z","rounds":1,"damage":[160]}],"marks":[{"at":"2026-10-17T12:03:50Z","kind":"fled","who":"kasimir"}]}
{"type":"map_sheet","session":"kasimir","sheet":1,"name":"Newhaven","min_x":-2,"min_y":-1,"max_x":0,"max_y":0,"min_level":-1,"max_level":0,"rooms":[[1,2140,0,0,0,0,0],[1,2141,0,-1,0,1,0],[1,2150,-2,0,-1,4,3]],"exits":[[0,1,0,0,0,0]],"misfits":[[2,0,1,2152,3,7,2]],"areas":[{"name":"Newhaven","level":0,"rooms":2,"x10":0,"y10":-5}]}
{"type":"map_room","session":"kasimir","map":1,"room":1865,"name":"Large Wooden Room","kind":"lair","place":[1,40,-12,0],"spawns":["minotaur chieftain"],"lair":{"map":1,"room":1865,"name":"Large Wooden Room","bosses":["minotaur chieftain"]},"bosses":[{"name":"minotaur chieftain","regen_hours":2,"last_killed":"2026-10-17T11:30:00Z","up_in_minutes":90}],"steps":46,"exits":[{"dir":"n","to":{"map":1,"room":1864},"what":"a locked door","mark":2,"barred":true}]}
{"type":"map_exit","session":"kasimir","map":1,"room":1864,"dir":"s","to":{"map":1,"room":1865},"kind":"a locked door","mark":2,"needs":"the obsidian key","meets":true,"has":"on the key ring","passes":true,"does":"Unlocks it with the obsidian key, then opens it"}
{"type":"settings","session":"kasimir","layer":"character","files":[{"layer":"mine","path":"/data/settings.toml","exists":false},{"layer":"character","path":"/data/characters/kasimir.toml","exists":true}],"rows":[{"key":"health.flee_below_hp","label":"Flee below","help":"Leave the fight and run when HP falls below this.","group":"health","section":"staying_alive","tier":"essential","kind":{"kind":"int","min":0,"max":90},"unit":"%","default":25,"value":35,"source":"character","own":35,"megamud":"HP Run If Below"}]}
{"type":"found","session":"kasimir","query":"chief","results":[{"kind":"monster","name":"minotaur chieftain","rooms":[{"map":1,"room":1865,"name":"Large Wooden Room","steps":46,"boss":true}],"count":1,"monsters":["minotaur chieftain"]}]}
{"type":"parties","parties":[{"party":{"id":"party-1","leader":"kasimir","followers":["isolde","brynja"]},"members":[{"session":"kasimir","state":"joined","rank":"front"},{"session":"isolde","state":"joined","rank":"back"},{"session":"brynja","state":"not_joined","detail":"in another room"}]}]}
{"type":"blessings","characters":[{"session":"isolde","spells":[{"short":"bles","name":"bless","mana":4,"chosen":true,"on":true,"others":[{"name":"Kasimir","chosen":true,"on":false}]},{"short":"aura","name":"holy aura","mana":15,"chosen":false,"on":false,"others":[]}]}]}
```

The control messages above are relayed to the brain the same way.

Brain → gateway (the answer to `logging_off`, which sessions' input the brain
arbitrates, and the entries of a session's `position.log`; never relayed):

```json
{"type":"ready_to_leave","session":"kasimir","clean":true}
{"type":"arbitrate","session":"kasimir","on":true}
{"type":"position_trace","session":"kasimir","entry":{"count":1,"how":"followed","kind":"room"}}
```
