# The wire protocol

The gateway, the brain and the UIs talk over one WebSocket per client, in JSON text frames.
Every message is an object whose `"type"` field names it. The types are defined in
`crates/wayfarer-proto`; the web UI's TypeScript in `ui/src/proto/` is generated from them.
There are two kinds of client: UIs (the browser, the desktop app, the terminal UI) and at
most one brain, which parses the game and keeps each character's state. The gateway handles
sessions, terminal output and input itself, and relays the brain's events, state and dev
messages to the UIs and the UIs' control messages to the brain.

## Handshake

The client's first message is `hello`. The gateway answers `welcome` and starts sending, or
`refused` and closes the connection. `protocol` is an integer (currently **1**); when the two
sides' numbers differ the gateway refuses, naming both. `client` is `ui` or `brain`. `token`
may be left out where the gateway doesn't check it (it listens on localhost only); otherwise a
wrong or missing token is refused.

Only one brain may be attached at a time: another `hello` with `client: brain` while one is attached
gets `refused` with the reason `a brain is already attached`. A UI's `welcome` is followed at once
by `brain_state` (below).

```json
{"type":"hello","protocol":1,"client":"ui","token":"TOKEN"}
{"type":"welcome","protocol":1,"server_build":"0.1.0","sessions":[{"id":"kasimir","name":"Kasimir","server":"bbs.example.org:23","state":"realm","last_seq":42}]}
{"type":"refused","reason":"protocol mismatch: client speaks 2, gateway speaks 1"}
```

## Sessions

A session is one character's connection to a game server. Its `id` is a short string from the
gateway's config (the character key), stable across restarts; `last_seq` is the `seq` of its
latest output, 0 before any. `state` is one of:

| State | Meaning |
|---|---|
| `connecting` | Opening the connection |
| `connected` | Connected, with no logon script running (none configured, or it stopped and the player has the session) |
| `logon` | Connected; the logon script is running |
| `menu` | At the game's menus, outside the realm |
| `realm` | In the realm |
| `lost` | The connection dropped without a clean log-off |
| `closed` | Logged off and disconnected on purpose |

Gateway → client:

| Message | When |
|---|---|
| `session_list {sessions}` | The list of sessions changed (the whole list) |
| `session_state {session, state}` | One session's state changed |

```json
{"type":"session_list","sessions":[{"id":"kasimir","name":"Kasimir","server":"bbs.example.org:23","state":"connecting","last_seq":0}]}
{"type":"session_state","session":"kasimir","state":"lost"}
```

Client → gateway: `subscribe {sessions}` chooses which sessions' output and state this
connection receives, replacing the previous choice. Before any `subscribe`, or with
`sessions` left out, it receives all of them.

```json
{"type":"subscribe","sessions":["kasimir"]}
```

## Terminal output

`output {session, seq, text}` is live output, sent as it arrives. `text` is UTF-8 with the
game's ANSI escapes kept (the gateway has already decoded CP437). `seq` starts at 1 for each
session and never resets for the life of the session's log, so a client knows exactly what it
has seen.

```json
{"type":"output","session":"kasimir","seq":43,"text":"\u001b[1;32mObvious exits: north, south\u001b[0m\r\n"}
```

`history_request {session, after_seq?, before_seq?, max_chunks}` asks for stored output:

- `after_seq`: the chunks after it. After a reconnect, the last `seq` the client saw; repeat
  until the answer comes back empty. The gateway answers from today's log and the day
  before's ([gateway.md](gateway.md#by-day)): when the chunks just after `after_seq` are
  older than that, the answer starts at the oldest it still reads, so a first chunk whose
  `seq` is past `after_seq + 1` means the ones between are gone, not that they should be
  asked for again.
- `before_seq`: the chunks just before it, when scrolling back past the oldest chunk held.
- Neither: the latest chunks.

The answer is `history {session, from_seq, chunks}`: contiguous chunks in ascending `seq`, at
most `max_chunks`. `from_seq` is the first chunk's `seq` (where the range would have started,
if `chunks` is empty), so `from_seq` 1 means the start of the log. A `before_seq` that
reaches back past the day before gets what is left of the range, or nothing.

```json
{"type":"history_request","session":"kasimir","after_seq":42,"max_chunks":2000}
{"type":"history","session":"kasimir","from_seq":41,"chunks":[{"seq":41,"text":"You notice nothing here.\r\n"},{"seq":42,"text":"[HP=30/30]: "}]}
```

A client that reads too slowly does not hold the session up: the gateway drops the live output
it could not take and tells it with `lagged {session, missed}`, the number of chunks it did not
send. Live output carries on after the gap; the client fetches the gap with `history_request`
`after_seq` the last `seq` it saw, as after a reconnect.

```json
{"type":"lagged","session":"kasimir","missed":120}
```

## Connecting and logging off

| Message | What it does |
|---|---|
| `session_control {session, action}` | From a UI (the tile's button) or from the brain. `action` `connect` opens the connection and runs the logon (nothing if it is open); `log_off` logs the character off cleanly (a session in the realm has the brain told first, `logging_off`, and waited for, up to 30 s) and disconnects: it is not reconnected until a `connect`; `hang_up` drops the connection at once, in the realm or not, which the game may punish. The brain sends `hang_up` when the character's HP falls under the `health.hangup_below_hp` line |

```json
{"type":"session_control","session":"kasimir","action":"log_off"}
```

## Accounts

The web UI's Accounts panel reads and writes the servers, characters and BBS logins in
`wayfarer.toml` and `credentials.toml` ([web-ui.md](web-ui.md) "The accounts"). Only a UI may send
these; the brain gets an `error`.

| Message | Direction | Meaning |
|---|---|---|
| `accounts_request` | UI → gateway | Ask for `accounts` |
| `accounts {accounts}` | gateway → UI | Every server (`id`, `host`, `port`, `preset?`, `custom_logon`: it has its own `[server.logon]`, kept as it is; `can_sign_up`: its logon script can make BBS accounts), every character (`id`, `name`, `server`, `autostart`, `user`, `password`, `reason?`: why its session is as it is), and the logon `presets` there are. Passwords are sent as they are |
| `accounts_save {accounts}` | UI → gateway | Write both files from `accounts` and apply them: a new character connects, a character whose server or login changed hangs up and, if it was open, logs on again, a removed one hangs up and its session goes (its logs stay), and the rest are left alone. A character with an empty `user` has no login. `email` and `gender` (default `h@h.com` and `F`) are used, never stored, when a new character's or a changed user's logon finds the BBS doesn't know the user: the gateway makes the account (`NEW`) and stops at the MajorMUD menu. At most six characters |
| `accounts_saved {error?}` | gateway → UI | The save is done (`session_list` goes to every client, then `accounts` to this UI), or why nothing changed |

```json
{"type":"accounts_request"}
{"type":"accounts_save","accounts":{"servers":[{"id":"home","host":"bbs.example.org","port":23,"preset":"mbbsemu","custom_logon":false,"can_sign_up":true}],"characters":[{"id":"kasimir","name":"Kasimir","server":"home","autostart":true,"user":"ACCOUNT","password":"PASSWORD","email":"h@h.com","gender":"F"}],"presets":[]}}
{"type":"accounts","accounts":{"servers":[],"characters":[{"id":"kasimir","name":"Kasimir","server":"home","autostart":false,"user":"ACCOUNT","password":"PASSWORD","reason":"bad credentials"}],"presets":["mbbsemu","silvermere"]}}
{"type":"accounts_saved"}
```

## Input

| Message | What it does |
|---|---|
| `input_line {session, text}` | A line of input; the gateway adds the line ending |
| `input_keys {session, bytes}` | Raw bytes (an array of 0–255), sent straight through and never line-buffered: the character editor, `Hit any key` |

```json
{"type":"input_line","session":"kasimir","text":"look north"}
{"type":"input_keys","session":"kasimir","bytes":[13]}
```

Any client may send input, the brain included. It goes straight to the game, except a UI's
line for a session the brain **arbitrates** (its bot is running or paused, and it said so with
`arbitrate`): that goes to the brain as `user_input`, and the brain decides when it goes and
what the bot does meanwhile ([brain.md](brain.md) "Typing beside the bot"). Keys always go
straight through; for an arbitrated session the brain is told (`keys_sent`) and takes them for a move: a running bot drops its loop or journey.
When the brain goes, every session's input goes straight through again at once; a new brain
arbitrates nothing until it says so.

## The brain

A brain connection receives everything a UI does (output, session states, history, for every
session unless it subscribes), and also `sent`: each line that went to the game, whoever sent
it. A session's `sent` and `output` reach the brain in the order they happened: a brain that
receives `sent {seq: n}` has received every chunk up to `n` and none after, so the echo of a
typed line always comes after its `sent`. UIs never get `sent`.

| Message | Direction | Meaning |
|---|---|---|
| `sent {session, seq, text}` | gateway → brain | A line went to the game: typed by any client (`input_line`; not `input_keys`), or sent by a logon or log-off step, after it was written to the socket. `seq` is the session's latest output `seq` at that moment. A password, or a typed line equal to it, is `********` |
| `brain_state {attached}` | gateway → UIs | Whether a brain is attached: right after `welcome`, then whenever one attaches or leaves |
| `brain_lagged {missed}` | gateway → UI | The UI read too slowly and `missed` relayed brain messages were dropped for it. Recover with `state_request` |
| `logging_off {session}` | gateway → brain | The gateway is about to log this session off: it is stopping, or a UI asked (`session_control log_off`); sent only for a session in the realm. The brain stops playing the character and answers `ready_to_leave` |
| `ready_to_leave {session, clean?}` | brain → gateway | The brain sends the session nothing more: the log-off may start. `clean` (the character's `bot.log_off`): exit with the logoff script; left out, the gateway hangs up. The gateway waits for it up to 30 s after `logging_off`, or until the brain goes, and hangs up when none came; never relayed, and refused from a UI |
| `arbitrate {session, on}` | brain → gateway | Whether the brain arbitrates the session's input: on while its bot runs or is paused, off when it stops. Never relayed, and refused from a UI |
| `position_trace {session, entry}` | brain → gateway | One entry for the session's `position.log` (C-085): a room seen and how the position belief moved, a walk's plan, a surprise (`docs/brain.md` "The position log"). The gateway writes it with the session's latest `seq` and `ts`. Never relayed, and refused from a UI |
| `user_input {session, text, from}` | gateway → brain | A line a UI typed (`input_line`) for a session the brain arbitrates; the gateway sent nothing to the game. `from` names the UI's connection (`ui-3`). The brain's own `input_line` is never turned into one |
| `keys_sent {session}` | gateway → brain | A UI's `input_keys` went to the game for a session the brain arbitrates |

```json
{"type":"sent","session":"kasimir","seq":42,"text":"********"}
{"type":"brain_state","attached":true}
{"type":"brain_lagged","missed":17}
{"type":"logging_off","session":"kasimir"}
{"type":"ready_to_leave","session":"kasimir","clean":true}
{"type":"arbitrate","session":"kasimir","on":true}
{"type":"position_trace","session":"kasimir","entry":{"count":1,"how":"followed","kind":"room"}}
{"type":"user_input","session":"kasimir","text":"a rat","from":"ui-3"}
{"type":"keys_sent","session":"kasimir"}
```

When the gateway stops, the brain's connection (and every UI's) stays open until every
log-off has finished or given up; only then does the gateway close it.

### Events, state and dev (brain → UIs)

The gateway relays each to every UI subscribed to its `session`; one without a `session` goes
to every UI. It relays by message type and never reads `fields` or `patch`.

| Message | Meaning |
|---|---|
| `event {session, seq, line_no, name, cat, fields, line, colours?}` | One parsed event, as the parser produced it: `name` (`you_hit`, `room_title`, `prompt`, ...), category `cat`, the named `fields`, the `line` it was read from, its `line_no` in the session's text and the output `seq` it came from. `colours`: the line's colours as `[offset, SGR parameters]` (`[[0,"1;33"]]`), the offset in UTF-16 units of `line`, the colour in force at its start first; left out for a prompt, an echo and a line sent with none (C-169). One event is the brain's own: `screen` (cat `screen`, `fields.what` `clear` or `cursor`, `line` empty), when the game cleared the screen (`ESC[2J`) or placed the cursor (`ESC[row;colH`), sent before the first event of the line it was in (or at the end of its chunk while that line is unfinished): a full-screen display, which the page's Reader leaves to the terminal until the next prompt |
| `character {session, state}` | The whole character snapshot (below) |
| `character_patch {session, patch}` | A JSON merge patch (RFC 7386) to apply to the last snapshot; `null` clears a field |
| `brain_info {build, started_at, world_pack?}` | Who the brain is: version and build id, start time (RFC 3339), the world pack's `path` and `hash` |
| `notice {session?, text}` | Something the brain did or saw worth a line in the dev panel ("re-synced", "parser reset") |
| `warning {session?, text}` | Something wrong but not fatal |
| `map_view {session, center, level, rooms, exits, route?}` | The rooms around the believed position, for the map panel (below) |
| `loops {session, anchor, radius, doors, generated, megamud, custom, matches}` | The answer to a `loops_request`: the nearest loops (below); `matches` how many matched before the `limit` cut the list |
| `settings {session, layer, files, rows}` | The character's settings, answering `settings_request` and `settings_save`: `files` the settings files of the character (`layer`: `mine`, `server`, `character`; `path`; `exists`), and `rows` every setting: `key`, `label`, `help`, `group`, `section` (the settings view's: `staying_alive`, `fighting`, `healing`, `boss_fights`, `party`, `coins`, `travel`), `tier` (`essential`, `standard`, `advanced`), `kind` (`{kind: "int", min, max}`, `{kind: "bool"}` or `{kind: "choice", options}`), `unit`, `default`, `value` (in force), `source` (`default`, `preset`, `mine`, `server`, `character`), `own` (what the asked-for layer's file sets, if it does) and `megamud` |
| `stats {session, runs, samples, combat?, time?, stashed?}` | The answer to a `stats_request`: the character's last ten runs, newest first, the newest run's samples, and the combat numbers since the player last reset them (below; absent when nothing has been counted). `stashed`: the coins the current run's stashes hid, `{room, gold, silver, copper}` by room (`room` is `map:room`), as the game confirmed them; absent when none |
| `spell_plan {session, cash, items}` | The answer to a `spell_plan_request`: the spells the character's class could learn and it does not know, each at its best shop, those it can read now first (cheapest first) and then those for a higher level. `cash` is the copper on hand; an item is `{spell, spell_level, scroll, shop, map, room, price, steps?, usable, affordable}`: `price` in copper with the Charm discount, `room` the shop's room nearest the character, `steps` the way there (absent when there is none), `affordable` whether the cash covers it with the cheaper ones before it ([brain.md](brain.md) "Buying spells") |
| `gear_plan {session, inputs, monsters, buffs_offered, rows, missing?, notes?, areas?}` | The answer to a `gear_plan_request` ([brain.md](brain.md) "Gear plan"). `inputs`: the values used (`class`, `race`, `level`, `str`, `int`, `wil`, `agi`, `hea`, `cha`, `load_percent`; `readied`, the weapon whose weight each row's weapon takes the place of; `what_if`, the names of the values from the what-if; `buffs` counted; `smash` scored). `monsters`: `{number, name, hp, ac, dr, dodge, rooms, boss?}`, `ac` and `dr` with what the monster's abilities, weapon and worn item add, `dr` in tenths, `rooms` how many of the set's rooms spawn it (its weight in the averages; 0 for a set of names, which counts as 1). `buffs_offered`: `{name, classes, effect}`, every lasting spell of a class that raises AV, damage, the critical chance, Str or Agi or lowers what a blow costs. `rows`, one per weapon, usable now first, then later, then never: `{item, name, min_damage, max_damage, speed, str_req, str_short?, min_level?, two_handed, status, reasons, sources, limited?, deleted_at_cleanup?, load_percent?, moves, best_move?, best?, note?}`; `status` `now`, `later` or `never`, `reasons` in words (`class`, `weapon type`, `magical`, `level 15`, ...); a source is `{kind, name, price?, percent?, room?, steps?, boss?, first_kill?}` (`kind` `shop`, `drop`, `quest` or `placed`; `price` in copper for the character's Charm). A never-usable row has no `moves`; the others have `{move, energy, blows, hit, crit, damage_round1, kill_round1, kill_round2, rounds, rounds_capped?}` for `attack`, `bash` and `smash` when scored: `energy` a blow's cost, `blows` in rounds 1 to 3, and, averaged over the set by the monsters' weights, the hit and crit chances and the kill chances by rounds 1 and 2 in thousandths, the damage in round 1 in tenths and the expected rounds to the kill in hundredths (counting at most 20; `rounds_capped` when a fight may well run longer). `best_move`: the fewest expected rounds, ties to the higher round-1 kill chance; `best` marks the row whose best move is best. `note`: the Anti-Magic character resists the ticked buffs some of the time. `missing` (nothing is scored): `stats` (the status screen: class, race, level and stats), `load` (the inventory's encumbrance) or `monsters`; `notes`: names that match nothing. `areas`: the names an `{area}` set may give, for the planner's suggestions (the names, up to a comma, of the rooms that spawn monsters, sorted) |
| `gear_detail {session, item, name, inputs, monsters, load_percent?, moves, missing?, notes?}` | The answer to a `gear_detail_request`: for each move, `{move, energy, blows_per_round, monsters}`, `blows_per_round` in rounds 1 to 8 and per monster `{monster, hit, crit, dodge, damage, crit_damage?, damage_per_blow, damage_round1, damage_round2, kill_by_round, rounds, rounds_capped?, knocks_down?}`: `damage` and `crit_damage` the `[low, high]` of a landed blow after the monster's DR, `kill_by_round` the chance it is dead after each of rounds 1 to 8, units as in `gear_plan` |
| `combat_detail {session, window, stats?, hists}` | The answer to a `combat_detail_request` (C-125): the combat numbers over `window` as a `stats` message's `combat` (`since` the window's true start: later than asked when the numbers were reset in it or kept for less time; left out when nothing was counted in it), and `hists`: `[{kind, name?, values}]`, how often each amount of damage came as `[damage, count]` pairs, smallest first, for `round`, `all` (every hit), `taken` (monster blows that hit), `swing`, `backstab`, each `cast` and `proc` by `name`, and `shield`, those with any. A window other than `reset` is the numbers now less those the brain kept when it starts: it keeps them every ten minutes for 25 hours (`combat_snapshots` in the store), so its start is within ten minutes of the asked. The smallest and largest damage of a kind with no histogram (`rows`) are the whole count's, and `lowest_hp` and `lowest_mana` are left out |
| `fights {session, party?, since?, members, fights, rounds, one_round, longer, longer_rounds_tenths, longer_rows, under_way?, round_ms, fought_rounds?, totals?, last?, minutes?, minute_step?, marks?}` | The answer to a `fights_request` (C-160, [brain.md](brain.md) "The fights record"): the fights over that started at or after `since`, the session's own or (`party`) its party's, each party fight the `members`' rows joined. `fights` how many; `rounds` the four bins `1`, `2`, `3-5`, `6+` (`{rounds, fights}`); `one_round` the one-round fights grouped by what the room held, the most often first: `{held, times, damage, per_kill, overkill_per_mille?, overkill_of?, opened_by?, exp_each}` (`held` names with the counts seen, `3–4 magma worm`; `damage` and `exp_each` per fight, `per_kill` damage per kill, `overkill_per_mille` of the damage over the fights that have an overkill, `overkill_of` how many of the `times` those are, `opened_by` the commonest opener); `longer` and `longer_rounds_tenths` how many fights took two rounds or more and their average rounds in tenths, `longer_rows` the newest 200 of them, newest first. A row is `{started_at, held, room?, rounds, damage, per_round, taken, kills, exp, result, who?, hp_percent?, overkill?, opened_by?, members}`: `result` `cleared`, `fled`, `died` or `left` (`under_way` in `under_way`), `who` the member that fled or died, `hp_percent` its HP at the end, `overkill` the killing lines' damage beyond the hit points left (absent when no kill's is known), `opened_by` `{member, kind, name?, lines}` (who struck first, with what, and that source's lines in its first round: `2` swings), `members` `[{member, damage, taken, sources}]` with `sources` `[{kind, name?, damage, lines, about?}]` (`kind` as in `attacks`, or `opening` and `weave`; `about`, for an area spell, its damage with what its lines did not show, each area line counted once per monster the room held at the cast: an estimate, never in a total, C-172). `under_way`: the fight going on, its numbers so far. For the Damage view (C-172): `round_ms` the game's round (5000), what turns per round into per second; `fought_rounds` the rounds of the fights over, each fight once however many members were in it; `totals` each member's damage, damage taken and sources over them (`[{member, damage, taken, sources}]`, most damage first); `last` the newest fight over, as a row; `minutes` the fights by the step they started in, oldest first, steps with none left out: `{at, rounds, damage}` with `at` the step's start and `damage` each member's in the order of `members`; `minute_step` the step in minutes (1 when left out): a minute, or as many as keep `minutes` at 120 entries or fewer counting from the first fight's minute, so a long run comes summed; `marks` the newest 100 of `{at, kind, who?, area?}`, oldest first: `kind` `moved` (the first fight in another area than the one before, `area` the room's name up to its first comma, `at` its start), `fled` or `died` (`who`, `at` the fight's end) |
| `map_sheet {session, sheet, missing?, name, min_x, min_y, max_x, max_y, min_level, max_level, rooms, exits, misfits, areas}` | The answer to a `map_sheet_request` (C-163, [brain.md](brain.md) "The map on the wire"): one sheet of the map whole, no room names. It depends on the world pack alone, so the page keeps it while `brain_info`'s `world_pack` is the same. Compact arrays, not objects: `rooms` `[map, room, x, y, level, kind, flags]` in (map, room) order (`x` east, `y` south, `level` up; `kind` 0 none, 1 shop, 2 trainer, 3 bank, 4 arena, 5 lair; `flags` 1 monsters spawn, 2 a boss lair); `exits`, those that fit and are drawn as lines, `[from, to, dir, type, mark, one_way]` with `from` and `to` indexes into `rooms`, `dir` 0-9 (N S E W NE NW SE SW U D), `type` the game's exit type code, `mark` 0 none, 1 door, 2 locked (a locked door or gate, a Key exit), 3 hidden, 4 phrase, 5 gate (a level, class, race or alignment gate, an item, a toll, a spell, a trap), `one_way` 1 when the far room has no exit back; a pair that undo each other alike is listed once. `misfits`, drawn as markers: `[from, dir, to_map, to_room, to_sheet, type, mark]` (`to_sheet` 0 when the far room has no place). `areas` `[{name, level, rooms, x10, y10}]`, the middle in tenths of a cell. `missing` with nothing else: `no places` (a pack built before them: rebuild it with `import-world`), `no world pack`, `no such sheet`, `the position is unknown`. The stock world's largest sheet, 16,925 rooms, is about 880 KB of JSON before compression |
| `map_room {session, map, room, name, kind?, place?, spawns?, shop?, lair?, bosses?, steps?, no_route?, why?, exits}` | The answer to a `map_room_request` (C-163): what a room's card shows. `place` `[sheet, x, y, level]`; `spawns` the monsters of its pool by name; `shop` `{name, kind, items?, levels?, class?}` (`kind` `shop`, `bank` or `trainer`; `items` what a shop sells; a trainer's `levels`, `2 to 10`, and `class` when it trains one); `lair` `{map, room, name, bosses}` as `walking`'s `short_of`; `bosses` `[{name, regen_hours?, last_killed?, up_in_minutes?}]`, `last_killed` this character's last kill (RFC 3339); `steps` the route from the believed room, or `no_route` and `why` as a `found` room has them; `exits` `[{dir, to, what, mark, barred?}]`, `dir` `n` ... `d` or the command a room command types (what `map_exit_request` takes back), `what` its kind in words, `barred` this character cannot pass (as `map_exit`'s `passes`: it counts the exits given up on this session, which the marks' `barred` leaves out for a plain exit). A boss's `up_in_minutes` is absent both when it should be up now and when its regen time is not known |
| `map_exit {session, map, room, dir, to, kind, mark, needs?, meets?, has?, passes, does}` | The answer to a `map_exit_request` (C-163): what an exit's card shows. `kind` in words (`a door`, `a locked door`, `a locked gate`, `a hidden exit`, `a hidden exit opened by a lever elsewhere`, `a phrase`, `a room command`, `a toll`, `a level gate`, `a class gate`, `an item gate`, `a trap`, ...); `needs` by name (`the obsidian key`, `level 30`, `a toll of 50`); `meets` whether this character has it (absent when nothing is needed or it is not known yet) and `has` how (`carried`, `on the key ring`, `level 32`, `a Warrior`); `passes` whether routes take it; `does` what the bot does there in one line (`Unlocks it with the obsidian key, then opens it`, ``Says `rise` ``, `Searches north up to 300 times (12% a search), then goes through`, `Cannot pass: level 30 needed`), from the code that walks it ([brain.md](brain.md) "The map on the wire") |
| `found {session, query, results}` | The answer to a `find`: rooms, well-known places and monsters by name, best first (below) |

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

The character snapshot: every field is optional and left out until the brain knows it.

| Field | What |
|---|---|
| `name`, `race`, `class` | Strings |
| `level`, `lives`, `cp` | Numbers (`cp`: unspent character points) |
| `hp`, `hp_max`, `mana`, `mana_max` | Numbers; `hp` goes below zero while dying |
| `exp`, `exp_next`, `exp_percent` | Experience, what the next level still needs, and how far through the level |
| `stats` | `{strength, intellect, willpower, agility, health, charm}`, each optional |
| `room_title`, `room_exits` | The room as last seen: its title and its exits |
| `in_combat`, `resting` | Booleans |
| `statuses` | A list: `poisoned`, `blind`, `held`, `diseased`, ... |
| `prompt_form` | Which form the last prompt had |
| `parse` | `{lines, unclassified}`: lines parsed and lines nothing recognised, since the brain attached |
| `synced_at` | When the last re-sync finished (RFC 3339) |
| `updated_seq` | The output `seq` the snapshot reflects |
| `coins` | `{copper?, carried}`: the total value in copper farthings (the inventory's `Wealth:` line) and each kind carried, `[{coin, count}]` (`silver nobles`, 32) |
| `carrying` | The items carried, by name, as the last inventory listed them |
| `encumbrance` | `{current?, max?, level?}`: weight carried, what the character can carry, and the game's word for it (`None`, `Light`, ...) |
| `kills` | Monster deaths seen since the brain attached |
| `position` | `{map?, room?, candidates, title?}`: the room the brain believes the character is in (the lowest key among the candidates; absent when unknown), how many rooms fit what was seen (1 is certain), and the last room title seen. Absent without a world pack |
| `bot` | `{state, mode, narration, doing?, reason?, task?, journey?, monster_rules, attack_spells?, attack_spell?, boss_mode?, flee_on?, combat_off?, collect_items?, area_spells?, area_spell?}`, with a world pack: `state` is `stopped` (the default), `running` or `paused` (only with a loop or journey to go on with: [brain.md](brain.md) "The bot's states"); `mode` is `idle`, `fight`, `loot`, `recover`, `bless` (casting a blessing that is off), `sneak`, `flee` or `task`; `task`, while it runs a loop (`run_loop`), is `{loop_id, loop_name, stop, stops, skip}`: `stop` the index into `stops` (`[{map, room}]`, in loop order) of the stop it is at or walking to, `skip` the stops it passes by; `journey`, while it is on a Go to (`walk_to`) or a loop walked once (`walk_loop`), is `{name, to, passive?}`: `name` the room's name or `loop <name>`, `to` the room it walks to now, `passive` (only when true) a Go to with `fight` off, which fights nothing on the way; `narration` is what it is doing ("Fight: large giant rat", "Recover: resting to 95% in Newhaven, Narrow Road", "Paused: asked to pause"); `doing`, while it runs, the same in a few words for the Parties panel (`attacking large giant rat`, `healing Lauren`, `casting healing rain`, `resting`, `resting with the party`, `walking to rest`, `casting bless`, `sneaking`, `fleeing`, `picking up`, `walking`, `walking back to Penny`, `following Penny`, `waiting for the party`, `waiting`); `reason` why it stopped or paused, when it did so itself or for the player ([brain.md](brain.md) "Fight here"); `monster_rules` the rules it plays by, `[{pattern, rule, source, reason?}]` (`reason`: why, for a default): `rule` is `ignore`, `avoid`, `first` (attack first; every boss seen, by default) or `off` (the player switched a default or learned rule off), `source` is `default` (wayfarer's own list), `session` (learned this session: a stalemate) or `player` (`set_monster_rule`, the brain's `--ignore`) ([brain.md](brain.md) "Monster rules"); `attack_spells` the attack spells the character knows, `[{short, name, mana}]` (left out when none), and `attack_spell` the short name the player chose (`set_attack_spell`; left out for auto) ([brain.md](brain.md) "Spells", C-099); `boss_mode` true while boss fight mode is on (`set_boss_mode`; left out when off) ([brain.md](brain.md) "Boss fight mode", C-100); `flee_on` true while the bot may flee (`set_flee`; left out when off; boss fight mode never flees, whatever it says) ([brain.md](brain.md) "Flee", C-143); `combat_off` true while the Combat switch is off (`set_combat`), or a Go to without fighting holds it off; left out when on ([brain.md](brain.md) "The bot's states", C-161); `collect_items` the items it picks up and how many of each it keeps carried, `[{name, count}]` (`set_collect_items`; left out when none) ([brain.md](brain.md) "Collecting items", C-102); `area_spells` the area attack spells it knows, `[{short, name, mana}]` (left out when none), and `area_spell` the short name the player chose (`set_area_spell`; left out for auto) ([brain.md](brain.md) "Spells", C-105) |
| `run` | `{run_started_at, exp_per_hour, kills, deaths, flees, rests, exp_gained}` while the bot has a run (from Start to Stop or a death; [brain.md](brain.md) "Statistics"): when it started (RFC 3339), exp gained over the wall time since then (a minute at least), and what the run has counted. Absent when there is none |
| `places` | The last ten places the character died in (its gear is there), fled from or was stopped in, newest first, whether or not the bot was running: `[{at, kind, map, room, name, detail?}]` with `kind` `death`, `flee` or `stopped`, `at` RFC 3339, `name` the room's name and `detail` who it fled from or why the bot stopped. Absent without a world pack |
| `errand` | What the errand in progress is doing, a line of narration (`Equip: wearing padded vest`); absent when there is none |
| `walking` | `{to, name, steps_left, step, commands, short_of?}` while a walk is in progress: the destination (`{map, room}`) and its name, the steps not yet confirmed, the step in progress from 1 (counted over the whole walk, replans included), and what the walker will type for each step left, the one in progress first (`n`, or a text exit's phrase such as `borrow skiff`; a closed door adds an `open` not listed). `short_of`, when the walk stops one room short of a boss lair (`walk_to`'s `stop_short`): `{map, room, name, bosses}`, the lair, with `to` the room before it. Absent when not walking |
| `map` | What the map marks (C-163), with a world pack: `{sheet?, at?, sure?, candidates?, route?, stops?, visited?, barred?}`: the sheet and room (`{map, room}`) the brain believes the character is in, `sure` when it is certain, else the first 50 `candidates`; the walk's `route` (the rooms still to pass); the `stops` of the loop the bot runs; `visited`, the rooms of that sheet the character has certainly been in since the brain started, an object keyed `"map/room"` so that a patch carries only the rooms added; `barred`, the exits of the sheet that ask something (a gate, item, key, toll or door) and this character cannot pass, `[map, room, dir]` (an Item or Key exit whose item a shop sells is not barred: the walk buys it on the way; a plain exit given up on this session is not listed, though `map_room` calls it barred). A move changes this and sends no sheet |
| `here` | What is in the room with the character (C-164), with a world pack: `{monsters?, players?, items?, coins?}`, from what the brain keeps to fight (the room view's `Also here:` and `You notice`, with the arrivals, departures, deaths and pickups since). `monsters` `[{name, count, hostile?, boss?, fought?}]`, a name once with how many have it, in the order the room listed them: `hostile` the bot would fight it (evil and not an NPC by the world pack's records and its name's colour) or it is attacking the character, `boss` a boss, `fought` the bot is fighting one of that name. `players` `[{name, ours?}]`, `ours` a member of the character's party in this client. `items` `[{name, count}]` and `coins` `[{coin, count}]`, the floor as last seen. No health for a monster: the game does not say it. Absent out of the realm, with the position unknown or in a room too dark to see (not sent empty); `{}` in a room with nothing in it |

`hp` follows the prompt. Between prompts the brain also applies `You took 3 damage.` (lowered),
a healer's `all your wounds are healed` (to `hp_max`) and the character's own `drops to the
ground!` (at most 0, `in_combat` false); the next prompt confirms or corrects them.
`poisoned` comes from `You feel ill.` and the status screen and goes with a cure, death or a
status screen without it; `blind` likewise, without the cure.

The map view: the rooms within `radius` steps of the believed room (15 unless a
`map_request` asked for another), laid out on a grid with the believed room at `center`,
(0, 0) on level 0. It goes out when the believed room changes, when a walk's route starts,
changes or ends, and on `map_request`. A `map_request` with a `center` gets a view laid out
around that room instead (to look at a place far away): `center` is then that room, the
believed rooms are `candidate` where they fall in it, and the automatic views go on following
the character.

| Field | What |
|---|---|
| `center`, `level` | The believed room (`{map, room}`), and its level: the floor to show first |
| `rooms` | `[{map, room, name, x, y, level, spawns, kind?, visited, candidate, collides}]`: `x` grows east, `y` south, `level` up. `spawns`: monsters come here on their own. `kind`: `shop`, `trainer`, `bank`, `arena` or `lair`, from the room's type and shop and the MegaMud waypoint resolved to it. `visited`: the character was certainly here since the brain started. `candidate`: one of the rooms the character may be in. `collides`: its cell was already taken; drawn there, nothing placed beyond it |
| `exits` | `[{from, to, dir, kind, one_way}]` between rooms of the view, a two-way pair once. `dir` is `n` ... `d`; `kind` is `plain`, `door`, `hidden` or `text` (a phrase such as `borrow skiff`) |
| `route` | While walking: the rooms still to pass, from the one the character is in to the destination |

The loops of a request ([brain.md](brain.md) "Loops"): each has a `distance`, the steps from
`anchor` to the nearest room of its walk by exits the character may take (through doors unless
`doors` is false), and each list is in that order, nearest first. A loop the character cannot
walk to at all is left out.

| Field | What |
|---|---|
| `generated` | `[{id, name, stops, path, steps, doors, distance?}]`: closed circuits through the area's hunt rooms. `id` is what `walk_loop` takes. `stops` in walking order, each `{map, room, name, monsters, arena, lair, regen, bosses}` (the huntable monsters it spawns by name; `regen`: minutes nothing spawns after a kill, arenas exempt; `bosses`: `[{name, regen_hours, up_in_minutes?}]`, the bosses spawning there and whether each should be up, from this character's own kills: `up_in_minutes` is absent when it should be up now, never killed by this character or its time passed; a guess, other players kill bosses too). `path`: every room passed, from the first stop back to it; `steps` and `doors` along it |
| `megamud` | `[{file, description, author, path, steps, exact, stops, runnable, reason?, distance?}]`: MegaMud's loops the character can walk to, only those that walked to the end and closed in their start room. `file` is what `walk_loop` and `run_loop` take. `path`: the rooms the walk passed; `steps` it checked, `exact` of them matching MegaMud's room id exactly. `stops`: the hunt rooms on the path, in path order and each once, shaped as a generated loop's. `runnable`: whether `run_loop` runs it for this character; when not, `reason` says why ("nothing to hunt on it", or "no way from A to B: ..." for a leg between two stops no route takes) ([brain.md](brain.md) "Loops"). Empty unless the world pack was built with MegaMud's paths |
| `custom` | `[{id, name, stops, path, steps, doors, distance?}]`: the loops the player made (`save_loop`), shaped as a generated loop's; `id` is `custom:` and a slug of the name. `run_loop` and `walk_loop` take it ([brain.md](brain.md) "Custom loops") |

What a `find` found ([brain.md](brain.md) "Go to"): at most 30 results, those with no way there
last, then the better match of the name (the whole name, its start, the start of a word,
anywhere), then the nearer, then places before monsters before room names.

| Field | What |
|---|---|
| `kind` | `rooms` (every room with this exact name), `shop`, `bank`, `trainer` (a shop room by its name, or a MegaMud waypoint), `boss` or `place` (another MegaMud waypoint), or `monster` (with the rooms it spawns in) |
| `name` | The room name, the place's name or the monster's |
| `rooms` | `[{map, room, name, steps?, no_route?, why?, boss}]`, the nearest 20 first: `steps` the route length from the character's room when within 200 steps, `no_route` when there is no way there, with `why` the brain's reason (the first exit the character may not take on the way an unrestricted traveller would go: "the exit north of Stone Hallway is for level 10 and up", "the door east of Cellar needs the rusty iron key and cannot be bashed open", "the hidden exit south of Crypt is not known"; "no route known" when even that traveller has no way); neither `steps` nor `no_route`: farther, or the character's room is unknown. `boss`: a boss lair, which `walk_to` stops one room short of by default |
| `count` | How many rooms it names in all |
| `monsters` | The bosses of its boss lairs (for a monster, itself if it is one), by name; absent when none |

The parties ([brain.md](brain.md) "Parties"), sent to every UI when one changes and when a
member's state does: `parties` is `[{party, members}]`, `party` as `party_save` takes it (with
its `id`), `members` the leader first and then each follower, `{session, state, detail?, rank?,
guarding?, guarded_by?}`. `rank` (`front`, `mid` or `back`) is where the leader's last `par`
showed it, while it is in the party in the game. `guarding` and `guarded_by` are the in-game
names the game's `guard` lines gave (Quicksilver 1.20 only).
`state` is `joined` (in the leader's party in the game), `not_joined` (forming up when in the
leader's room), `away` (logged off or its bot not running, or the leader not in the realm: not waited for),
`separated`, `walking` (to the leader), `resting` or `unreachable` (`detail` says why).

The statistics of a character ([brain.md](brain.md) "Statistics"), from the brain's store:

| Field | What |
|---|---|
| `runs` | `[{started_at, ended_at?, loop_id?, minutes, exp_per_hour, kills, deaths, flees, rests, exp_gained}]`: the last ten runs, newest first. `ended_at` is absent while the run goes on; `loop_id` names the loop it ran (absent for "fight here"); `minutes` are whole minutes from start to end (or to now) |
| `samples` | `[{at, exp?, hp?}]`: the newest run's samples of the character's exp and HP, one a minute, oldest first |
| `combat` | The character's own combat numbers since the player last pressed reset, across runs, stops and restarts ([brain.md](brain.md) "Combat statistics"): `since` (RFC 3339); `swings` (every melee attempt); `accuracy_per_mille` (landed of swings) and `crit_rate_per_mille` (crits of landed), in thousandths; `rows`: `[{kind, count, per_mille, min, max, avg_tenths}]` for `hit`, `crit`, `backstab` and `cast`, those counted, `per_mille` of the swings, the average in tenths; `misses` (`dodged` among them), `glances`, `backstab_tries` (`bs` sent) and `backstab_crits`, `cast_misses` and `cast_accuracy_per_mille`; `round?` (a row: the damage per round, `count` the rounds); `kills`, `flees`, `lowest_hp?`, `lowest_mana?`. On a Quicksilver 1.20 server also the rows `opening` and `weave` (`per_mille` of normal hits, which they follow), `weaves_resisted`, `spell_kills` (kills whose last own line was a spell, among `kills`), `intercepts` (blows taken for a ward) and `no_weave` (monsters hit often and never woven into: likely immune to the character's spells); 0 and `[]` elsewhere. `attacks` (C-123): `[{kind, name?, tries, hits, crits, misses, dodged, glances, resisted, min, max, avg_tenths, mana, per_mana_hundredths, casts, lines, elements, area_seen}]`, `kind` `swing`, `backstab`, `cast` (with the spell's `name`), `proc` (a weapon's spell on a hit, `name` `<item>: <spell>`; C-159) or `shield` (a damage shield answering a blow), those tried, in that order; `tries` is hits, misses, glances and resisted; min, max and average are of the damage lines; `mana` spent on a spell's casts (a failed or resisted one half, rounded down; a chain's links each their own) and the damage per mana in hundredths, 0 for blows, procs and shields. `casts` and `lines` (C-159, a `cast` or `proc` only, 0 elsewhere): the uses that did damage and their damage lines, the same for a plain spell, one cast with a line per link for a chain (elemental fury); `elements`: `[{element, damage}]`, the damage by the spell's element (0 cold, 1 fire, 2 stone, 3 lightning, 5 water, 6 poison; none, 4, is left out), most first, `[]` with none; `area_seen`: an area spell's monsters in the room at each cast, summed: its lines show the first monster's amount only, so average × `area_seen` / `casts` is an estimate, never in a total. `taken?` (C-124): monster blows at the character, `{blows, hits, misses, dodged, deflected, min, max, avg_tenths, spell_hits, spell_damage, elements}`, the damage of the hits; `spell_hits` and `spell_damage` its monsters' spells on it with an amount (C-159), not among the blows, and `elements` their damage by element. `monsters` (C-124): `[{name, kills, exp, rounds, dealt, taken, blows, hits, elements}]`, each kind of monster fought by its name without adjectives: its deaths in the character's fight, the exp after them, the rounds the character struck it, the damage each way (`taken` blows and spells), its blows at the character with the hits among them, and `elements` the character's damage to it by element (where a resistance shows). `elements` (C-159): the character's damage by element. Absent when nothing has been counted |
| `time` | Where the current run's time went, in whole seconds ([brain.md](brain.md) "Where the time goes"): `fight_secs`, `flee_secs`, `rest_secs`, `walk_secs`, `upkeep_secs` (looting, blessings, sneaking), `wait_secs` (the bot with nothing to do), `paused_secs`, `away_secs` (out of the realm or the connection down). Time the brain was not running is in none of them. Absent with no run |

### Control (UI → brain)

Relayed to the brain. With no brain attached the gateway answers `error` `no brain attached`.

| Message | Meaning |
|---|---|
| `resync {session}` | Re-sync that character (`st`, `exp`, `i`, look) |
| `state_request {session?}` | Send a fresh `character` snapshot (of one session, or of all when `session` is left out) and a `brain_info` |
| `walk_to {session, map, room, stop_short?, fight?}` | Go to that room: the bot turns on with a journey there, confirming each step and fighting on the way, and plays there once it arrives ([brain.md](brain.md) "Go to", "The bot's states"); replaces a walk, loop or journey in progress. `stop_short`: stop in the room before it when it is a boss lair ([brain.md](brain.md) "Go to"); left out, on for a boss lair; it changes nothing for another room. `fight`: `false` fights nothing on the way, not even what attacks the character, until it arrives (`journey_fight` changes it on the way); left out, on |
| `journey_fight {session, fight}` | Whether the Go to under way fights on the way, from now on: `walk_to`'s `fight`, changed mid-walk. Off, a fight it is in is left for the walk; on, it fights from the next room. A notice says which; nothing happens without a Go to (a loop walked once always fights) |
| `walk_stop {session}` | Stop walking after the move in flight. When the bot has a loop or journey, it is dropped as `bot_control` `stop` drops it: a running bot plays on where it is ([brain.md](brain.md) "The bot's states") |
| `sys_goto {session, town}` | Teleport with `sysop goto` (C-080): the character's whole party when it is in one, else the character alone. `town` is `newhaven`, `silvermere`, `rhudaur`, `khazarad` or `lostcity`. Each member drops its loop, Go to and errand (a running bot keeps running), waits out a fight, sends `sysop goto <town>`, takes the town's room as where it is and re-syncs; the party forms up again there ([brain.md](brain.md) "Sysop goto") |
| `recover_to {session, town}` | Get a character nearly killed out to a town (C-093): the character alone. Its bot stops (a stopped bot never hangs up at low HP); if it is not connected the brain asks the gateway to connect it, and on entering the realm the bot is left stopped and `sysop goto <town>` goes at the first prompt, ahead of the re-sync and without waiting for a fight ([brain.md](brain.md) "Recovering a character nearly killed") |
| `map_request {session, radius?, center?}` | Send a `map_view` now, of the rooms within `radius` steps (15 when left out); later views use the same radius. With a `center` (`{map, room}`), the view is laid out around that room instead of the believed one, once; a room the world pack lacks gets a `warning` |
| `bot_control {session, action}` | The bot ([brain.md](brain.md) "Fight here"): `start` (fight here: re-sync, then fight what comes and rest when low), `stop` (drop the loop or journey, and a running bot plays on where it is; with neither, off), `pause` (with a loop or journey, pause it after the action in flight; with neither, off) or `resume` (re-sync, then on with the loop or journey) ([brain.md](brain.md) "The bot's states"); and the errands, run only with the bot stopped or paused: `pick_up_all` (the coins and items in the room), `equip_all` (wear and wield what is carried into empty slots), `buy_spells` (the spell shopping: [brain.md](brain.md) "Buying spells"), `train` (walk to the right trainer and train levels), `recover_pile` (walk to where the character last died, on a 1.20 server `loot` the corpse, then pick up and equip) and `cancel_errand` ([brain.md](brain.md) "Errands") |
| `loops_request {session, anchor?, radius, doors?, query?, limit?}` | Send the `loops` nearest `anchor` (`{map, room}`; the believed room when left out), nearest first, at most `limit` (12; 50 at most), through doors unless `doors` is false. The loops generated over the hunt rooms come from the area within `radius` steps (30 at most), with a `query` too; MegaMud's verified loops and the player's own come from anywhere the character can walk to. With a `query`, only the loops whose name, file, description, author or a stop's room name holds every word of it (any case) |
| `walk_loop {session, id}` | Walk a loop once (`id`: a generated loop's id, or a MegaMud loop's file) ([brain.md](brain.md) "Loops"): to its stop nearest the character, round every other stop and back to that one, a journey as `walk_to`'s; `walk_stop` stops it and a `walk_to` replaces it |
| `run_loop {session, id, skip?}` | Run a loop (`id`: a generated loop's id, or a MegaMud loop's file, `Mwodloop.mp`; one listed not `runnable` is refused with its reason) ([brain.md](brain.md) "Running a loop"), replacing a running "fight here" or a journey: the bot re-syncs, walks to the loop's ticked stop nearest the character, then round its stops in loop order, fighting at each, passing by the stops in `skip` (`[{map, room}]`) and those whose respawn delay has not passed. Sent again for the loop the bot already runs, it only changes `skip` (left out: none). `bot_control` `stop`, `pause` and `resume` apply |
| `save_loop {session, name, base?, stops}` | Make or change a custom loop: `name` (1 to 60 characters, with a letter or a digit) and its `stops` (`[{map, room}]`, 1 to 300, in order; every room must exist), made from the loop `base` (an id or a MegaMud file, kept for reference). The id is `custom:` and a slug of the name, so the same name again replaces the loop. The brain answers with a notice ("Saved loop X (N stops): custom:x" or "Changed loop ...") or a warning, and the loop is in the next `loops` message ([brain.md](brain.md) "Custom loops") |
| `delete_loop {session, id}` | Delete a custom loop (`custom:...`) |
| `stats_request {session}` | Send a `stats` message: the character's last runs and the newest run's samples |
| `spell_plan_request {session}` | Send a `spell_plan`: what spells the character lacks and where to buy them |
| `gear_plan_request {session, monsters?, what_if?, buffs?, smash?, filter?}` | Send a `gear_plan`: every weapon, those the character may use scored against a monster set ([brain.md](brain.md) "Gear plan"). `monsters`: `{loop: <file or id>}`, `{area: <name>}` (the rooms of the name, or the name and a comma) or `{names: [..]}`; left out, the loop the bot runs, else the area around the believed room. `what_if`: any of `level`, `str`, `int`, `wil`, `agi`, `hea`, `cha`, `load_percent`, used instead of the character's own. `buffs`: the `name`s of the offered buffs ticked. `smash`: score a smash as though the character had it (only for the classes that may keep it, from their level: Warrior 22, Witchunter 20, Paladin 25, Cleric 27, Warlock 27, Ranger 22). `filter`: `now`, `later` or `all` (the default) |
| `gear_detail_request {session, item, monsters?, what_if?, buffs?, smash?}` | Send a `gear_detail`: weapon `item` (its number) against each monster of the set, the other fields as `gear_plan_request`'s |
| `combat_detail_request {session, window?}` | Send a `combat_detail` (C-125): the combat numbers over `window`, `reset` (since the last reset, the default), `hour` (the last hour) or `day` (the last 24 hours), with their histograms |
| `fights_request {session, party?, since?}` | Send a `fights` (C-160): the session's fights, or its party's with `party`, that started at or after `since` (RFC 3339; left out, every fight kept). The page asks for the fight under way, the last ten minutes, hour or day, or the run, with the start it wants |
| `map_sheet_request {session, sheet?}` | Send a `map_sheet` (C-163): sheet `sheet` whole (1 is the largest), or the one the character is believed on |
| `map_room_request {session, map, room}` | Send a `map_room`: the room's card |
| `map_exit_request {session, map, room, dir}` | Send a `map_exit`: the card of the exit `dir` (`n` ... `d`, or a room command's command or one of its phrases) of the room; an exit the room lacks gets a `warning` |
| `settings_request {session, layer?}` | Send a `settings` message: every setting with the value in force and where it comes from, and the values the file of `layer` (`mine`, `server` or `character`; default `character`) holds itself |
| `settings_save {session, layer, changes}` | Change settings in the `layer` file: `changes` is `[{key, value?}]`; a `value` sets the setting, none takes it out of the file so the layer below shows through. Values are checked against the settings' ranges and words; a refused change writes nothing and a warning says why. Otherwise the file is written, the settings are put in force at once (the tile says what changed) and a `settings` message follows ([brain.md](brain.md) "Settings") |
| `stats_reset {session, only?}` | Zero the combat numbers, and end the current run and start a new one now, its numbers (exp/hr, kills, deaths, flees, rests) at zero; the ended run stays in the history. With no run (the bot stopped) only the combat numbers are zeroed. `only`: `run` resets the run alone, `combat` the combat numbers alone (the stats panel's two **reset** buttons). A notice says which, and a `stats` message follows |
| `find {session, query}` | Send a `found` message: the rooms, well-known places and monsters whose name holds `query` (two characters or more, any case) |
| `parties_request` | Send a `parties` message |
| `party_save {party}` | Make a party (`party.id` empty; the brain picks one, `party-1` and on) or replace one: `{id, leader, followers, guards?}`, by session id, one to five followers, the leader not among them; `guards`, on a Quicksilver 1.20 server, `[{guard, ward}]`: two different members, one ward a guard (left out when none); `attack_last`, the session id of the one member that attacks last (C-132; left out when none) ([brain.md](brain.md) "Parties"). A member already in another party is moved out of it (a leader takes its party with it); a party left with no followers is deleted. Refused with a warning otherwise; a `parties` message follows |
| `party_delete {id}` | Delete a party; its members play on their own |
| `party_leave {session}` | Take a follower out of its party: it sends `leave` in the game and plays on its own |
| `party_join {session, party}` | Add `session` to party `party` as a follower; it joins in the game when it is in the leader's room |
| `party_resync {party?}` | Form party `party` (left out: every party) up again now, for one that is stuck: each member in the realm sends `par` at once, then the `invite`s and `follow`s those screens call for go without their 10-second wait; a follower's walk back that found no way is tried again and the leader's wait for a separated member starts afresh ([brain.md](brain.md) "Parties"). A notice says so; a warning names a party that does not exist |
| `blessings_request` | Send a `blessings` message |
| `blessings_save {session, spells, on_others}` | The lasting spells, by short name, that `session` keeps on itself from now on, replacing the ones it kept, and `on_others` (short name → the other characters' first names, `{"sped": ["Riley"]}`) the ones it keeps on other characters of the gateway (C-131) ([brain.md](brain.md) "Blessings"); stored by the brain; a `blessings` message follows |
| `set_monster_rule {session, pattern, rule}` | Set the player's monster rule for names that hold `pattern` (any case): `ignore`, `avoid` or `first` ([brain.md](brain.md) "Monster rules"; the old `never_fight` and `flee_from` are read as `ignore`). `null` removes the top rule for the pattern: the player's own, else a learned one, else it switches the default off (a player `off`); `null` on a player `off` puts the default back. Stored with the bot's record; the bot's `monster_rules` shows the result |
| `set_boss_mode {session, on}` | Boss fight mode on or off: fight where it stands, never flee or walk, no blessings, its own casts limit and hang-up line. On ends a loop or walk under way and starts a stopped bot where it stands; off plays on there. Stored with the bot's record; the bot's `boss_mode` shows it ([brain.md](brain.md) "Boss fight mode", C-100) |
| `set_flee {session, on}` | Whether the bot may flee. Start, a loop and a Go to turn it on; entering the realm (a logon or a reconnect) turns it off; off, below the flee line it stays where it is, fights what attacks it and rests there, and a flee under way ends where the move in flight takes it. Not stored; the bot's `flee_on` shows it ([brain.md](brain.md) "Flee", C-143) |
| `set_combat {session, on}` | The Combat switch. Off, the bot attacks nothing, opens no fight and does not fight back, in every state, and breaks off a fight under way (`break`); on, it fights by its settings again. Start, a loop and a Go to leave it as it is; on during a Go to without fighting, the Go to fights on the way. Stored with the bot's record; the bot's `combat_off` shows it ([brain.md](brain.md) "The bot's states", C-161) |
| `set_collect_items {session, items}` | The items the bot picks up off the floor, `[{name, count}]`, the whole list (empty: none): it takes one where it stands, out of a fight, until it carries `count` (worn ones do not count). A name that is no item a character can pick up is refused with a warning; the rest are kept. Stored with the bot's record; the bot's `collect_items` shows it ([brain.md](brain.md) "Collecting items", C-102) |
| `set_attack_spell {session, spell}` | Fight with this attack spell, a short name from the bot's `attack_spells`, in every mode; `null` goes back to auto, the strongest the character can pay for. A spell it does not know is refused with a warning. Stored with the bot's record; the bot's `attack_spell` shows the result (C-099) |
| `set_area_spell {session, spell}` | Open on a room of enough monsters with this area spell, a short name from the bot's `area_spells`; `null` goes back to auto, the strongest the character can pay for. A spell it does not know is refused with a warning. Stored with the bot's record; the bot's `area_spell` shows the result (C-105) |

```json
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
{"type":"parties_request"}
{"type":"party_save","party":{"id":"","leader":"kasimir","followers":["isolde","brynja"]}}
{"type":"party_delete","id":"party-1"}
{"type":"party_leave","session":"isolde"}
{"type":"party_join","session":"isolde","party":"party-1"}
{"type":"party_resync"}
{"type":"blessings_request"}
{"type":"blessings_save","session":"isolde","spells":["bles","aura"],"on_others":{"bles":["Kasimir"]}}
{"type":"set_monster_rule","session":"kasimir","pattern":"giant rat","rule":null}
{"type":"set_attack_spell","session":"kasimir","spell":"mmis"}
{"type":"set_area_spell","session":"kasimir","spell":"fbal"}
{"type":"set_boss_mode","session":"kasimir","on":true}
{"type":"set_flee","session":"kasimir","on":false}
{"type":"set_combat","session":"kasimir","on":false}
{"type":"set_collect_items","session":"kasimir","items":[{"name":"darkwood ring","count":4}]}
{"type":"set_attack_spell","session":"kasimir","spell":null}
{"type":"walk_to","session":"kasimir","map":1,"room":1865,"stop_short":false}
{"type":"walk_to","session":"kasimir","map":1,"room":2150,"fight":false}
{"type":"stats_reset","session":"kasimir","only":"run"}
{"type":"stats_reset","session":"kasimir","only":"combat"}
{"type":"party_resync","party":"party-1"}
```

A UI that sends a brain message (`event`, `character`, ...), or a brain that sends a control
message, gets an `error`; the message is dropped and the connection stays up.

## Errors

A message the gateway can't read (not JSON, no `type`, an unknown `type`, a missing field) or
can't act on (an unknown session) gets an `error` reply; the connection stays up.

```json
{"type":"error","message":"unknown session \"nobody\""}
```

## Versioning

Adding a message type changes nothing: receivers report types they don't know. Removing or
changing a message bumps the protocol number.
