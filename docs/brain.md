# The brain

The brain is the part of wayfarer that understands the game. It attaches to a running gateway
as its one brain client, parses every session's output, keeps a model of each character and
sends the UIs events and snapshots of it. With a world pack it also knows where each character
is, serves the map panel, walks a character to a room when a UI asks ("Walking", below), and
plays a character where it stands when the player presses Start ("Fight here"). Otherwise it
plays nothing: the lines it sends to the game are a re-sync's, a walk's and the bot's. It can
be stopped and started at any time; the gateway keeps the characters logged in meanwhile.

## Running it

```sh
# once: the world pack, from the stock-world export in this repository
wayfarer import-world --export tests/fixtures/world --out "$WAYFARER_DATA_DIR/world.sqlite"

# with the gateway already running (scripts/dev/gateway.sh)
wayfarer brain
```

In a release, one process runs both: `wayfarer serve` takes the gateway's flags plus `--world`
and attaches the brain to the gateway over in-process channels, with no socket. The UIs see
the same `brain_state` and messages as with two processes, and stopping `serve` logs everyone
off as `gateway` does. With no world pack at `--world` (default: `world.sqlite` in the data
directory) it warns, prints the `import-world` command and runs the gateway alone. In
development the two stay apart (`scripts/dev/brain.sh`, [dev-rig.md](dev-rig.md)) so the
brain restarts without the characters.

`wayfarer brain` takes:

| Flag | Default | What |
|---|---|---|
| `--gateway URL` | `ws://127.0.0.1:7373/ws` | The gateway's WebSocket |
| `--world PATH` | `world.sqlite` in the data directory | The world pack. Missing, the brain stops at once and prints the `import-world` command that builds it |
| `--token TOKEN` | the `gateway-token` file in the data directory | The gateway's token, as `wayfarer gateway --new-token` made it. A gateway on a loopback address checks none |
| `--config PATH` | the user's data directory | The gateway's `wayfarer.toml`; its directory is the data directory |
| `--store PATH` | `store.sqlite` in the data directory | The brain's store: each bot's state and the statistics ("What it keeps", below). `wayfarer serve` takes it too |
| `--ignore NAME` | none | Repeatable: every bot ignores monsters whose name holds NAME (any case), as if the player had set *ignore* for it ("Monster rules", below). Use the full name. `--flee-from` is its old name, still read |

The data directory is the gateway's: on macOS `~/Library/Application Support/wayfarer/`
(`WAYFARER_DATA_DIR` in the dev scripts). Logs go to stderr (`RUST_LOG` sets the level): one
line when it starts and attaches, one per re-sync. Nothing the player types is logged.

## What it does

- **Attach.** It says `hello` as the brain and sends `brain_info` (its build, start time and
  world pack). For each session it fetches the last 2,000 chunks of output and feeds them to a
  fresh parser *silently*: the character model is filled (so the last prompt's HP and mana are
  known) but no `event` goes out for that old text. Then it sends the whole `character` and
  follows the live output. A session that appears later gets the same.
- **Parse.** Every line of live output goes out as an `event` (with its output `seq` and
  `line_no`). Each line the gateway reports as `sent` is told to the parser, so the game's echo
  of it is read as an echo; the gateway sends a line's `sent` before the output that echoes it.
  The brain's own re-sync lines are told to the parser when they go; their `sent` is matched
  off and not told twice, and one whose `sent` has not come within 10 s (or after a `lagged`,
  or once the re-sync is done) is forgotten, so a line the player types later is never taken
  for the brain's. A line nothing recognises is counted (`parse.unclassified`), never an error.
  If the gateway's output log started again (its `last_seq` is below what the brain fed), the
  parser and the line count start afresh and events go out again from the new log's live
  output.
- **Model.** The character applies each typed event: the prompt's HP, mana and resting mark;
  the status screen (name, lives and CP, race, class, level, HP and mana with their maxima,
  stats, poison); the `exp` screen; the room's title and exits (a dark room has neither); combat
  on and off; exp gained; damage taken and a healer's healing (HP until the next prompt); the
  character's own collapse (HP at most 0, out of combat); monster deaths (`kills`); death and
  lives; poison (until a cure or death) and blindness (until death); inventory, wealth and
  encumbrance (`coins`, `carrying`, `encumbrance`). After each chunk that changed anything it
  sends a `character_patch`, the merge patch from the last snapshot sent.
- **Fell behind.** On `lagged`, or a gap in the live `seq`s, it fetches the missed chunks with
  `history_request` and holds live output until they are in.
- **Control.** `resync` starts a re-sync; `state_request` gets the whole `character` (one
  session's or all) and `brain_info` again; `walk_to` and `walk_stop` walk ("Walking");
  `bot_control` starts, stops, pauses and resumes the bot ("Fight here"); `run_loop` runs a
  loop ("Running a loop").
- **Closed sessions** keep their last snapshot; the UI shows the session's state beside it.

## The re-sync

A re-sync asks the game for what the model may lack: `st`, `exp`, `i`, then `look` (not an
empty line, which redisplays the room only in statline FULL modes, `kb/screen-parsing.md`),
and for a character that casts, `spells` ("Spells", below).
They are the "talk and look" kind of command (`docs/plan/03-engine.md` section 6).

- **When**: for a session in the realm that has not been re-synced since the brain attached;
  when a session enters the realm; when a UI sends `resync`.
- **Only at an idle prompt** for the first command: the last chunk ended in a prompt and
  nothing went to the game for 2 s. Each later command goes at the prompt after the previous
  one's answer (the status screen, the exp line, the inventory, the room), or after 5 s
  without one.
- **The player comes first**: if they type during a re-sync, the rest waits for the next idle
  prompt.
- **Never outside the realm**: nothing is sent while a session is `logon`, `menu`,
  `connected`, `connecting`, `lost` or `closed`. A re-sync asked for then waits for the realm;
  one cut short by leaving the realm starts again from `st`.
- **Done**: a whole `character` with `synced_at`, and a `notice` "re-synced".

## Rule sets

Each session knows which rules its server plays (C-064, `docs/kb/quicksilver-1.20.md`
"Detection"): stock MajorMUD **1.11p**, **Quicksilver 1.20** (a server that plays 1.11p with
rule changes), or **unknown** until the brain finds out. While it is unknown the bot plays as
1.11p: guessing 1.11p on a 1.20 server only plays a little worse, guessing 1.20 on a 1.11p
server would send commands the server reads as speech.

- **Asking.** At the first quiet prompt after the re-sync (in the realm, out of combat and not
  resting, nothing in flight, not walking, no typed line waiting), the brain sends `help 1.20`.
  A 1.20 server answers with its topic, `Quicksilver 1.20: how the rules differ from 1.11p`
  and the rest: the session is 1.20, with the notice "The server plays Quicksilver 1.20 (the
  server answered help 1.20)". A 1.11p server answers `Sorry, no help is available for that
  topic!`: the session is 1.11p, quietly. Anything else, or nothing in 5 s, leaves it unknown;
  it asks again a minute later, three times a login at most, then stays unknown.
  `bot.ask_rules` (on by default) turns the asking off.
- **The topic is not game events.** From its first line to the next prompt its lines are kept
  as text (the dev panel shows them) and nothing else reads them.
- **Lines only 1.20 prints** make an unknown or 1.11p session 1.20 whenever they come: an
  opening, a weave, an intercept, a guard start or stop, a weapon's Str requirement, a guard
  refusal within 10 s of a `guard` (two of those lines read like stock ones), a critical backstab
  (`critically surprise`), a 1.20 spell or scroll in the spell list, a learned spell, an item
  bought, carried or on the floor (`protective aura`, `dark binding`, the regen line), and
  `You are now meditating.` with full mana and HP missing. 1.20 is never turned back to 1.11p
  in a login.
- **Every login asks again** (a server can be rebuilt). What the server was found to play is
  kept in the store by server and shown beside the rule set, never acted on by itself.
- **`guard`** is only ever sent once the session is 1.20 (on 1.11p it is said aloud).
- **On the wire**: the snapshot's `rule_set` (`rules`, `reason`, `remembered`, `probes`,
  `help`). The tile header shows `1.20` after the class once 1.20 is detected, and nothing otherwise.

## Position and the map

With a world pack the brain keeps, per character, a **position belief**: the rooms the
character may be in (`kb/navigation.md` "Position tracking"). Every room the game shows narrows
it (the title, when it was not lost behind a prompt, and the `Obvious exits`); every move that
goes to the game, the brain's or one the player typed (a direction, or the phrase of a text
exit such as `borrow skiff`), carries it through the exit first. So the map follows a character
played by hand as well as one the brain walks. The game's own move of a follower behind its
party's leader (` -- Following your Party leader west --`) is a move like one it typed (C-127),
so a follower dragged through rooms too dark to see steps along with its leader on the map (a
dark room shows nothing to narrow the belief, and before C-127 a follower's belief stayed at
the tunnel mouth; Sasha was taken for left behind in the Redstone Tunnels and walked off on her
own, 2026-11-21). A move the character typed that the game answered with the follow line is the
one move. The snapshot's `position` is the believed room (the lowest key when several fit), how
many fit, and the last title seen.

The map panel gets a `map_view`: the rooms within 15 steps (or what `map_request` asked for)
laid out on a grid with the believed room at (0, 0), each with its name, whether it spawns
monsters, its kind (shop, trainer, bank, arena, lair; from the room data and MegaMud's
waypoints), whether the character has certainly been there and whether it is a candidate; the
exits between them; and the walk's route. One goes out when the believed room changes, when a
route starts, changes or ends, and on `map_request` (`docs/protocol.md`); a `map_request` with
a `center` gets one view laid out around that room instead, for the go box's look at a place far
away, and the automatic views go on following the character.

### The map on the wire

The new map (C-163, `docs/plan/11-modern-ui.md` "The map") draws whole sheets of fixed places
(C-162) and keeps them, so the brain sends a sheet once and then only what moves.

- **`map_sheet`**, on `map_sheet_request`: one sheet's rooms (place, kind, whether it spawns,
  whether it is a boss lair), the exits that fit (a pair that undo each other once), the
  misfits (where each leads: sheet and room) and the areas, as compact arrays with no room
  names. It depends on the world pack alone. The stock world's largest sheet, 16,925 rooms,
  is about 880 KB of JSON before compression. A pack built before places answers `missing`
  `no places`, and everything else works as before.
- **The marks**, `map` in the character's state, sent in the patches like the rest of it: the
  sheet and room the brain believes, whether it is sure (and the first 50 candidates while it
  is not), the walk's route, the loop's stops, the rooms visited on that sheet (an object keyed
  `"map/room"`, so a patch carries only the rooms added) and the exits there this character
  cannot pass (`barred`: over the sheet's gated exits and doors, found once when the pack is
  loaded, those `walker.rs` `passes_buying` says no to: `Traveller::can_take`, or an Item or
  Key exit whose item a shop sells, which the walk buys on the way, as the exit's card says).
  A plain exit given up on this session is not marked, though the room's card calls it
  barred. A move changes the marks and sends no sheet.
- **Every exit's mark** in the sheet, from the pack: door, locked (a locked door or gate, a
  Key exit), hidden, phrase (a Text exit), gate (a level, class, race or alignment gate, an
  item, a toll, a spell, a trap). "Barred" is the character's, so it comes with the marks.
- **`map_room`**: the room's name, kind and place, what spawns there, the shop, bank or
  trainer and what it offers, a boss lair's bosses (as `walking`'s `short_of` names them) with
  this character's last kill of each and when each should be up (`boss.rs`), the steps of the
  route a Go to would walk (`route_buying`, as the walker plans) or, with none, why (the go
  box's `?`, `why_unreachable`), and its exits with their kind in words and whether each is
  barred (the exit card's `passes`, so it counts the exits given up on this session too).
  A boss's `up_in_minutes` is absent both when it should be up and when its regen time is not
  known.
- **`map_exit`**: an exit's kind in words, what it needs by name, whether this character has
  it (carried, on the key ring, its level, class or race), whether routes take it, and what
  the bot does there in one line. The words come from `walker.rs` `exit_words`, beside the
  walker's own steps, and from the checks the walker and router make: `Traveller::can_take`
  (whether a route goes through at all), the lock state and odds with `bash_limit` (`Bashes it
  open: 40% a try, up to 10 tries`, `Cannot pass: a bash needs more than 250 strength`), the key
  held, as the walker types `use <key> <dir>` (`Unlocks it with the large iron key, then opens
  it`), the lever path walked when a door refuses, the search limit and odds (`Searches north
  up to 300 times (12% a search), then goes through`), a blocked exit's phrases and their
  retries, the room command typed and its wait, a trap disarmed first, an item bought on the
  way (`Buys a room ticket at The Homely Hearth, Common Room on the way`, naming the shop when
  one sells it, else `at the nearest shop that sells it`, the one `route_buying` picks), and the exits given up on this session. Where
  the bot has no way through it says so (`Cannot pass: level 10 needed`). "Go through" on the
  page is a Go to the room beyond.

### What is in the room

The character's state carries `here` (C-164, [protocol.md](protocol.md)): the monsters, players,
items and coins in its room, for the Command view and the Reader. It is what the brain already
keeps to fight, with nothing tracked for it alone: the room view's `Also here:` and `You notice`,
then each arrival, departure, death and pickup. Monsters of one name are counted together and
marked hostile (as the bot judges it, or attacking), a boss, and the one fought; a player of
the character's party is marked as ours. A move into a room too dark to see empties it, and
in the dark, or with the position unknown, it is left out rather than sent empty. No monster's
health: the game does not show it.

## Walking

`walk_to {session, map, room}` from a UI walks the character there; it replaces a walk in
progress (after the move in flight).

- **The route**: the cheapest from the believed room for the character's level, class and race
  (as the model knows them): the shortest route, through rooms that spawn monsters as readily
  as any other (a setting later), avoiding the exits given up on in the last 10 minutes
  (`BLOCKED_FOR`; a Go to or loop the player starts clears them, C-091) and the locked doors
  the character cannot open. Narrated: "Walking to Newhaven,
  Arena: 3 steps" (", one door" when there are doors). No route, or an unknown position: a
  warning, and nothing is sent.
- **Traps** (C-117): an armed Trap or Spell Trap (`exitpar2` kind 0 or 3: it goes off on
  every crossing) costs 10 steps to a character without the disarm-traps skill, so a trap-free
  way round of a few more steps wins. A character with the skill (the status screen's `Traps`
  above 0) disarms it first, `disarm trap <dir>`, which costs a step: "Disarming the trap west",
  then the move. A failure (`You failed to disarm any trap to the west.`) is tried again, three
  tries in all, then the walk goes through ("Could not disarm the trap west: going through"). A
  disarmed trap stays safe for one exit step (up to about 5 minutes), so a party led by the
  disarmer follows through unharmed. Only the walker disarms: a leader, a character playing
  alone, or a follower walking back on its own.
- **Levers elsewhere** (C-118): a sealed Hidden exit (blocked, not searched for) whose blocks
  the Remote Actions of other rooms take off is a way through for a walk, a Go to or a walk
  back, costing 1000 steps so it is taken only when there is no other way (a MegaMud path window
  through the same levers is one). The route goes from the exit's room to each lever, types its
  phrase there ("Typing `pull lever` to open the way ahead") and comes back, then goes straight
  through. The levers go in the order the game asks for, highest block first; in any order, the
  one nearest the exit goes last, as the passage closes again one exit step (up to about five
  minutes) after its last block comes off. A lever pull that leaves blocks on lasts until the
  passage opens (`LJNSUPP.C`). Loops never take these exits. The Darkened Tunnels' passage
  north of 15:477 opens with `pull lever` in 15:730 and 15:604.
- **Rooms that must be empty** (C-119): a room command with `nomonsters` before its teleport
  (the Dark Chamber's `push panel` into the Darkened Tunnels, 7:1283) goes only while no monster
  is in the room. Walking with fighting on the way, the bot clears the room first; when the game
  still will not take it (the look after it shows the same room), the walk stops: "Stopped
  walking: `push panel` works only with no monster in Dark Chamber".
- **Leading a party** (C-113): the followers go through every exit the leader takes, so a
  leader's routes and generated loops take a level, class, race or alignment gate only if it
  lets each follower in the realm through too. The vortexes of the Ironwood Forest and around
  (`go vortex`, minlevel 20) are never in a route that leads a level 12 follower: it would be
  left behind on the near side. With no other way, the reason says so: "the exit `go vortex`
  of Mossy Tunnel is for level 20 and up, and not everyone in the party is".
- **Locked doors and the character**: a door or gate counts as the game last showed it this
  session, else as the pack has it. A locked one is in a route only if the character can open
  it: a bash opens it on `Str + exitpar2` out of 100, a pick on `picklocks + exitpar2` (with
  picklocks above 0), `kb/navigation.md` "Door / Gate"; with both nil it is left out (the Hidden
  Keep's courtyard door, `exitpar2` -250, needs a strength over 250). A **keyed door** (C-130),
  a door or gate whose `exitpar4` names a key (the slums' Western Door and the rusty iron key,
  the Rancid Sewer gate before the Shadow Fist Temple and the skeleton key, 93 in the stock
  data), is certain when the character holds the key, whatever its bash odds, and bashed or
  picked as any other without it; with neither it is left out and the reason names the key:
  "the gate east of Rancid Sewer needs the skeleton key and cannot be bashed open". Strength
  and picklocks come from the status screen (`st`); unknown, a locked door is not checked. A shut door that is not
  locked opens with `open` and is always passable. A locked door costs one extra step per
  expected try, `ceil(100 / odds)`: two at 90 %, five at 20 %, so a sure way round of a few
  more steps wins. Another character with more strength may get through the same door. A door
  or gate a lever in another room opens is taken whatever the odds, and the walker goes to the
  lever when the door refuses; the way to the lever may run through a hidden exit, searched for
  on the way (C-120: the Grand Stair's gate, 7/150, is opened from the Guard Room 7/152, three
  steps off behind a hidden exit; the Black Fortress gatehouse's gate the same). **A monster's
  answer is a lever too**: when what a monster says to a question runs a script with a
  `remoteaction` on an exit (`kb/navigation.md` "ASK and GREET"), the question is a Remote
  Action from every room the monster spawns in (`WorldPack::monster_asks`,
  `RoomGraph::load`): the shadow guards of the Ancient Darkwood Tree (9/1423) open the door
  west to Morukai at `ask shadow guard morukai` ("The door west is opened by a lever: ask
  shadow guard morukai"), the Great Pyramid's sphinxes the blocked way up of their room at the
  riddle's answer (`ask stone sphinx fire`). A condition on the answer (a quest's ability) is
  the game's to judge: the lever is only pulled when the door refuses, and a refusal costs the
  walk nothing but the question. An answer that only teleports is a way through from the
  monster's room (`ExitType::AskCommand`: `ask Balthazar journey` from the Fine Mansion's
  Study to the Silver River); one behind conditions is left out, as a room command's is.
- **One step at a time**: each move goes at a prompt, in the realm, and only once the room the
  last one led to has been seen and is the one the route expected. One line is in flight at a
  time: a re-sync waits for the walk's action and the walk for a re-sync command. A room that is
  not the one expected replans from the belief once; a second time stops the walk.
- **Doors**: `The door is Closed!` (shut) sends `open <dir>`, then the move again. `The door is
  closed!` (locked), or `The door is locked.` after `open`, sends `bash <dir>` until failing
  that often in a row would be under one chance in a hundred at the door's odds (Str +
  `exitpar2` per cent a bash): 7 at 50%, 13 at 30%, 44 at 10%, between 3 and 50, and 15 while
  the character's strength is not known (`bash_limit`, C-091). Then the exit is marked refused
  for 10 minutes and the route planned again. A locked door whose odds
  are nil for the character is given up at once, with no `bash`: "The door east is beyond my
  strength (needs more than 999)", the exit marked refused, the route planned again.
- **Keys and items**: a Key exit (exit type 2, `exitpar1` the key's item number) is routed through
  only when the character holds that key (the `You have the following keys:` line of `i`), and an
  Item exit (`exitpar1` the item, a rope and grapple, a room ticket) only when the item is carried
  (the `i` list). At a Key exit's shut door, or a keyed door's or gate's (C-130), the walker
  sends `use <key name> <dir>` (twice at most), then `open <dir>` and the move; the game
  unlocks both sides, and relocks them `exitpar3` steps later, one at least (`kb/navigation.md`
  "Door / Gate"), so the way back takes the key again. An Item exit just works while the item
  is carried. Without them the exit is not
  taken, and the reason names it: "the exit east of Stone Passageway, Guardroom needs the large iron
  key" (Thrag's cavern, 1:1810, is in by that key and nothing else).
- **Items a shop sells**: when the item an Item or Key exit asks for is sold in a shop (a room
  ticket for the Homely Hearth's stairs in Silvermere, a rope and grapple, a wooden skiff, a mine
  pass), the exit is not a wall: the walk also plans the way through the nearest shop selling it,
  from here to the shop and on from there holding it, and takes it when it is the only way or
  shorter than the plain one ("Walking to Bard's Room: 6 steps, one door, buying a room ticket at
  The Homely Hearth, Common Room"). In the shop it sends `buy <item>`: "You just bought ..." and
  it goes on; a refusal stops the walk ("Stopped walking: could not buy a room ticket: cannot
  afford it"). An item with one charge (the room ticket) is used up by its exit (`kb/navigation.md`
  "Item"), so the walker stops counting it as carried and the next walk up buys another. One
  item is bought per plan; a second is found when the walk plans again. Moves don't go ahead of
  the buy. The pack's items, shops and charges are read once (`wayfarer_world::exit_items`).
- **Hidden exits are searched for when that is the short way** (C-120): a walk the player
  asked for (`walk_to`, the go box, an errand) plans over the pack's Hidden exits too
  (`route_or_search`), each priced by the searches it is expected to take: `search` finds an
  exit on `max(3, perception - 15)` percent of tries, so the route charges `2 * ceil(100 /
  that)` steps for one not found yet (four for a character who finds it one try in two, 68 at
  the 3 % floor; two while the perception has not been seen on the status screen). A way
  through a hidden exit the character has not found is taken when it is shorter, searches
  included, than any way round, as a player who knows the map would take it: the dark bishop's
  Black Fortress is some 240 steps from the Temple under the Black House and up the Grand Stair,
  whose gate a lever behind one hidden exit opens, against some 290 by the Western Road and the
  Dragon's Teeth tunnels, and a Go to now takes the Black House. `find` counts a room only
  hidden exits lead to as reachable (`distances_any`). A loop's legs and the loop list keep to
  the exits its path knows. (Until C-120 the hidden exits were a last resort, used only when
  no route by known exits existed, which sent Riley the long way west.)
- **Passable hidden exits**: most Hidden exits (993 of 1,383, nearly all in the wilderness
  of maps 17 and 7) are marked passable: the game never lists them but lets anyone walk
  through without a search. A route takes them as it takes any exit, at no extra cost, and the
  walker moves through without searching. What follows is about the others.
- **Hidden exits**: a route takes a Hidden exit the character knows of: one it found this
  session (a `search` of its own or the player's), one an exits line showed (`secret passage
  south`: found lately by anyone), one a loop's path names, or, when the character is shut
  in a pocket (60 rooms or fewer reachable, say a room entered by a hidden way that was not
  remembered), the hidden exits out of the pocket: without that a restart in such a room
  left every loop "unreachable". Arriving in the room, if the
  exit is not in the room's `Obvious exits` and was not found in the last five minutes, it
  sends `search <dir>` ("Searching for the hidden exit north") and waits for the answer: "You
  found an exit to the north!" and it moves; "You notice nothing different to the north." and
  it sends `look` (an exit found lately by someone else needs no search, so a search for it
  finds nothing), moves if the exit shows, else searches again. A search is a dice roll
  (`max(3, perception - 15)` percent, perception being `(Int*5 + Will*2 + Cha)/8` plus race,
  class and item bonuses), so it keeps searching until the exit is found: a `look` after the
  first empty search and every fifth after, and "Still searching for the hidden exit north (10
  tries)" every tenth. Only after `MAX_SEARCHES` (300) empty searches does it mark the exit
  refused (for 10 minutes) and plan again. A fight, a flee or a stop ends the walk and so the
  search; the next walk starts counting again. A search needs light: in a room too dark to see the game answers
  "The room is very dark - you can't see anything" and the walk stops ("too dark to search
  for the hidden exit north"; the bot does not light a torch yet). A found exit hides again after about five minutes (one step of 300
  fast ticks, `kb/navigation.md` "Hidden"), so the brain forgets it showing then and searches
  again next time. A search costs two extra steps in the route. Moves are not pipelined through
  a hidden exit.
- **Blocked hidden exits**: some Hidden exits are not searched for but blocked, and no search
  ever finds them; a phrase typed in the room takes the blocks off (a Remote Action exit of
  the room, `kb/navigation.md` "Hidden"). The pack says which: the Slimy Tunnel's stone door
  west in the sewers opens at `push switch`, the Dark Sanctum's at `press d`, `press e`,
  `press a`, `press t`, `press h`, typed in that order. Arriving at one that is not showing,
  the walker types its phrases ("Opening the hidden exit west: push switch"), then `look`s: it
  moves if the exit shows (`secret passage west`), else marks the exit refused for 10 minutes
  and plans again ("the hidden exit west did not open"). A phrase may ask for an item
  (`exitpar4` of the Remote Action; `Edge::needs`): the Catacombs' passages open at `aim fork
  east` and the like with the titanium fork carried (as the inventory says, by name). Without
  it the exit is no way through, and the go box's `?` says "the hidden exit east of Catacombs,
  Broken Stairwell opens with the titanium fork, not carried". The phrase typed is the first of
  the message's three texts that the game does not read as one of its commands: the game parses
  a line as a command before it hears the room's exits, so `use fork east` is the USE command
  and does nothing, and the brain types `aim fork east` (`RoomGraph::load_with`).
- **Room commands that open an exit** (C-145; Asa, 2026-12-06, "no way there from Dirt Path"):
  a room's command line that runs `remoteaction` is a lever in that room, as a Remote Action
  exit is: the Crumbling Ruin's entrance (9:1012) opens north at `clear rubble`. Only lines with
  nothing else but `message`, `text`, `testskill` and `nomonsters`: one that needs or spends an
  item, checks a quest ability or acts after a delay is left to the player (`kb/navigation.md`
  "Text blocks"). A line that tests a skill (`testskill`: the rubble is a test of strength) is
  typed again when the look shows the exit still shut, up to 5 rounds (`UNBLOCK_TRIES`), then
  the walk plans round it as for any phrase that did not open; a phrase that does not roll is
  typed once. The doors and gates such a line opens get it as their lever (the Royal Throne
  Room's `push button`, the Ornate Tomb's `sit throne`, the Golden Spire library's `turn stand`).
- **Items whose script teleports** (`ExitType::ItemCommand`): an item used (`ABL_ONETIMECAST`)
  that casts a spell that runs a text block (`ABL_TEXTBLOCK`) whose script is `roomitem
  <fixture> <msg>` and `teleport <room> <map>` is a way through from every room holding the
  fixture: the potion of levitation, used at Mossy Cave, Waterfall (3:1, where the waterfall
  is), lands the character on Waterfall, Dirt Path (9:1009) above the Catacombs, which no exit
  of the pack reaches. The walker types `use potion of levitation` (then `look`), with the
  potion carried for a gate (`Gate::Item`); without it the `?` says "needs the potion of
  levitation".
- **Sealed hidden exits and path windows**: a blocked exit whose phrases are typed in other
  rooms is *sealed* (`Edge::sealed`): it is never searched for,
  whatever the character knows, and a route takes it only while an exits line shows it (opened
  by someone else; it counts as found until a line of its room no longer shows it). Where a
  verified MegaMud path opens one, the stretch of the path from the first phrase that opens it
  to the exit is a **path window** (`PathKnowledge::windows`, `RoomGraph::learn_windows`): one
  way through from the room of that first phrase to the room past the exit, costing its steps.
  A route through it has the path's steps in place; the walker types each phrase ("Typing `pull
  lever` to open the way ahead"), waits for its prompt, and walks the sealed exit without a
  search. The Crypt's Stone Hallway (1/1056) north is one: `Cry1cry2.mp` pulls the levers at
  1/1044 and 1/1038, then walks 13 rooms to it. The stock path set has 20 windows. Doors and
  gates a path opens with a lever, and phrases the pack knows nothing about, are not windows
  yet.
- **Refusals** (level, alignment, class or race, not permitted, a spell or item needed, a toll
  not covered, a timed exit): the exit is marked refused for 10 minutes and the route planned
  again, at most five times a walk.
- **"There is no exit in that direction!"** means the belief is wrong (`kb/pitfalls.md` 34):
  the brain sends `look`, relocates from the room shown, and plans again. A second one in the
  same walk, or from the same believed room over walks begun again from it (a walk a fight or a
  sneak stopped does not start the count over, C-128), stops it: "Stopped walking: no exit `w`
  twice: lost". **In a room too dark to see** no look can put the belief right, so the first
  refusal stops the walk as lost ("Stopped walking: lost in the dark: `n` from Redstone Tunnel
  (6/1408) was refused"), the position is unknown, and nothing walks (not a loop, a Go to or
  the walk back to a party's leader) until the game shows a room the character can see; it
  looks for one every 10 s ("Lost in the dark: looking for a room it can see", else "Waiting:
  lost in the dark") and still fights back, heals and rests. The player can walk it by hand.
  Sasha sent `n` from the wrong Redstone Tunnel once a second for two minutes (2026-11-21).
  Unsure which of several rooms it is in, the refusal only rules out those with that exit, and
  the walk is planned again from the rest ("Replanned (no exit `d`: not where it was
  thought)"); it is lost when none is left (C-155).
- **A move never answered** (C-155): no room, darkness or refusal within the 5 s. It is
  forgotten, so nothing shown later completes it. Whether it went is not known: the belief
  holds both the room it was sent from and the room it leads to, leaning to the first, until a
  room seen, a move or a refusal tells them apart. The same goes for a step of Flee's.
- **Blind**: "You are blind." in place of a room completes the move, as a dark room does
  (C-108). "You are blind!" is the blindness landing and says nothing of a room: it completes
  no move (C-155), and only makes the character blind.
- **A room the map lacks** (C-053). A room shown whole (title and `Obvious exits`) whose title
  no room of the pack has, a player's house ("Shop White House Room"), leaves the position
  unknown: the walk stops ("…; in Shop White House Room, a room not on the map") and the next
  room the pack knows relocates it, from the rooms around where it was. A title seen alone (a
  line misread as one) changes nothing. The doors of players' houses (map 15, 34 of them) are in
  the graph, so `Obvious exits` still fit, but no route, rest or flee takes them.
- **Stops**: `walk_stop`, `*Combat Engaged*`, a line the player typed, or no answer to a move
  within 5 s stop the walk after the move in flight (the walker never fights); leaving the realm
  or the brain re-attaching stop it at once. Narrated: "Stopped walking: combat started".
- **Arrival**: "Arrived: Newhaven, Arena"; `walking` leaves the snapshot.
- **A boss lair** is walked to one room short unless `walk_to` says `stop_short: false`
  ("Go to", below).

## Look-alike rooms

Where many rooms share a name and their exits (the Dragon's Teeth Hills: 931 rooms of one name,
54 exit layouts between them), one room seen leaves the belief with many candidates, and only the
moves after it tell them apart (C-084).

- **Where a walk plans again from**: when the belief is certain, its room.
  - If the room the step went from is still a candidate (the move was refused, or a phrase was
    only speech), the walk is still there and plans from it.
  - Otherwise the walker routes from each of up to 16 candidates and plans from the one whose
    first step most of them share, so the next move is right for most of them. Before, it
    planned from the lowest-numbered candidate, which was right for one of them.
  - A walk's first plan is still from the believed room (the lowest-numbered candidate).
- **A surprise while unsure**: a move that reaches a room the route didn't expect, with the
  belief still holding several candidates, is not being lost. The candidates have narrowed, and
  the walker plans again from what is left ("Replanned (not sure which Dragon's Teeth Hills)").
  This happens up to `MAX_UNSURE_MOVES` (20) times a walk, and doesn't count against
  `MAX_REPLANS`. With the belief certain, the old rule holds: a second surprise is "lost the
  way".
- **A guessed plan** (C-085): a route planned while the belief held several candidates starts
  from a guess. A surprise on it is an unsure move too, however sure the belief is after the
  move: the move told which candidate it was not. Only a surprise on a route planned from a
  certain belief counts toward "lost the way".
- **Sure of the wrong copy** (C-085): parts of the hills repeat, room for room, in more than one
  place (2/191 → 192 → 193 has the same layout as 2/482 → 483 → 484). A belief sure of the
  wrong copy follows every move until the copies part. Then:
  - a room that fits none of the candidates, its exits seen, places the belief among every
    room in the world of that name and exits, not the nearest ones (that is the wrong copy's
    neighbourhood). Without its exits (a title behind a prompt) the old widening stands: near
    the candidates by name, then anywhere by name;
  - the re-sync's `look` places its room afresh, among every room of its name and exits, so a
    guess from the output before it can't stay certain only because the room fits. The belief
    stands until that room comes.

## The position log

The brain sends `position_trace` entries, and the gateway writes them to the character's
`position.log` with `seq` and `ts` (`docs/gateway.md`). One JSON object each, by `kind`:

- `room`: a room seen. `move` (the move it was carried through, or null), `follow` (true when
  that move was the game's, behind the party's leader; absent otherwise), `title`, `exits`
  (`n,sw`), `how` the belief moved (`followed`, `relocated`, `anywhere`, `near`,
  `near_by_name`, `anywhere_by_name`, `exits`, `dark`, `not_a_title`, `not_on_map`), `count`
  of candidates, and the first 8 `cands` (`2/190`).
- `unanswered`: a move the game never answered was forgotten (C-155): `move`, and the belief's
  `count` and `cands` with both rooms in it.
- `no_exit`: a refusal where the character cannot see ruled out some of several candidates
  (C-155): `move`, and the `count` and `cands` left.
- `lost`: the belief was given up (`why`: a move was refused in the dark, C-128).
- `afresh`: the next room is placed afresh (`why`: `re-sync`).
- `plan`: a walk's route: `why` (`start`, or the replan's reason), `from`, `to`, `steps`,
  `guessed`, `count`, `cands`.
- `surprise`: a move reached a room the route didn't expect: `move`, `expected`, the belief's
  `count` and `cands` after it, `guessed`, `unsure`, and how it `counted` (`unsure` or
  `drift`).

## Afraid

"You are too afraid!" (the Flee ability, `kb/combat.md` "Afraid") answers every attack and cast
until the fear wears off. It is not a line lost to confusion: the command does not go again,
and Fight holds attacks and casts for `AFRAID_WAIT` (5 s, a round), "Fight: too afraid to
attack, waiting for the fear to pass", then tries once more (C-108). A blessing refused for it
counts as failed. Moving is not blocked, so Flee and the walk go on.

## Knocked down, held or stunned

A move refused with "You can't seem to move anywhere!" (knocked flat by an ankheg's charge or a
dark monk's sweep, held, entangled) or "You are too stunned to move anywhere!" stops the walk
without marking the exit refused (C-082). With the bot running, the bot then waits
`HELD_PAUSE` (4 s, about a round) before it walks again, and the refused leg does not count
as one of a Go to's or a loop's tries (C-083). Something attacking lets a fight go on in the
meantime, but no walk goes before the wait is over, a Go to that fights nothing included
(C-108). These wear off, so a
character down for several rounds keeps trying every few seconds and never gives the walk up for
it. The same goes for every walk of the bot's, a follower's walk back to its leader too: a
follower knocked down as the leader moves on is left behind by the game, and its walk back waits
the same way.

## Go to

`find {session, query}` answers with `found`: the rooms, well-known places and monsters whose
name holds the query (two characters or more, any case, anywhere in the name), at most 30,
for the map panel's go box (`docs/web-ui.md`, "The map").

- **What it finds**: room names, one result per exact name with how many rooms have it and
  the nearest 20 ("Wooden Passage, 63 rooms, nearest 43 steps"); shops, banks and trainers
  by their room name, and MegaMud's named rooms (waypoints) when the world pack has them;
  monsters by name, with the rooms they spawn in. A query that names no monster but ends in
  one ("thin giant rat") finds it as the parser does, leading words stripped.
- **Best first**: results the character has no way to come last; then the better match (the
  whole name, its start, the start of a word, anywhere); then the nearer; then places before
  monsters before room names. Route lengths come from one breadth-first pass from the
  believed room by the exits the character may take (some milliseconds over the whole
  world); a room beyond 200 steps is "far", one not reached at all "no route", with why: the
  first exit the character may not take on the way a traveller with no restrictions would go,
  as a loop that cannot run says it ("the exit north of Stone Hallway is for level 10 and up",
  "the door east of Cellar needs the rusty iron key and cannot be bashed open"; "no route
  known" when even that traveller has no way, as to an island). With the position unknown,
  nothing has steps.
- **Boss lairs**: a room whose spawn pool (its `genmonster`, its group's monsters, or its
  `specmon`) holds a boss, or that a MegaMud waypoint flags boss. A boss is a monster that
  spawns one at a time and comes back hours after its kill (`maxalive` 1, `regenhrs` set,
  `kb/progression.md`), is not an NPC and is worth experience: the Minotaur Chieftain's Large
  Wooden Room (1/1865) and the champion's cavern (1/2124) are lairs; a Wooden Passage room of
  plain minotaurs, the Newhaven Arena and the Dungeon Entrance (a Lair room, not a boss's)
  are not, and neither is the healer's room. Only boss lairs, not every Lair room (John,
  2026-10-20).
- **Stopping short**: `walk_to` a boss lair stops in the room before it, as MegaMud's "Stop
  Before Entering Room" does (`kb/megamud-manual.md`), so the player can look first;
  `stop_short: false` walks in, and it changes nothing for any other room. It is a route cut,
  not a mode: the walk goes to the second-last room of the route, plans again around the lair
  if it has to, and says so: "Walking to Large Wooden Room: 5 steps, stopping one room short",
  then "Stopped one room short of Large Wooden Room (boss: minotaur chieftain)". `walking`
  carries `short_of` (the lair and its bosses) meanwhile. Already next to the lair, it stops
  at once with the same narration. Looking into a dead boss's room brings it back
  (`kb/pitfalls.md` 51): stopping short does not look in.

- **The bot walks it.** `walk_to` gives the bot a *journey* there and turns it on, whatever it
  was doing (it replaces a loop or another journey; a bot that was off re-syncs first: "Going
  to Newhaven, Arena: re-syncing"). The journey is in Task's place in the mode stack, so the
  bot fights on the way and walks on from wherever the fight left it; a journey's moves go one
  at a time. At the end the journey is over and the bot plays there, that room its home. A
  walk the walker cannot start (no route) or gives up by itself (lost, a door that will not
  open) ends the journey: "Not going to Burning Valley: the walk stopped; playing here". A walk
  stopped for anything else (a fight, a rest, a pickup) is begun again from where the
  character is; three such legs in a row that got no closer and had no fight between end it
  ("3 walks to Burning Valley ended elsewhere"). A leg that got closer is progress, not a try
  (C-091). The `bot.journey` says where it goes (`{name, to}`). See "The bot's states".
- **Passing monsters by.** `walk_to` with `fight: false` (the map panel's *fight on the way*
  unticked) makes the journey *passive*: on the way the bot fights nothing, not even a monster
  that attacks the character; it walks on, and the walk does not stop for one. Flee still runs
  under the flee line, and Recover does not rest while the
  character is attacked. Narrated "Going to Newhaven, Arena, fighting nothing on the way";
  `bot.journey.passive` is set. `journey_fight` changes it on the way: off in the middle of a
  fight, the bot walks out of it; on, it fights from the next room (or here, once it looks).
  A loop walked once always fights. Once it arrives the journey is over and the bot plays
  there, fighting, as after any Go to.

**The guard** lives in the executor every action goes through, so nothing the bot ever does can
break it: never `train stats` (`docs/plan/01-goals.md` "Rules").

## Loops

The first of the three loop sources (`docs/plan/03-engine.md` section 4): loops generated from
the world data, beside MegaMud's verified loops. A UI lists them, walks one once so the player
can watch the route, and runs one ("Running a loop", below).

`loops_request {session, anchor?, radius, doors?, query?, limit?}` answers with `loops`
(`docs/protocol.md`). The answer is the **nearest** loops, nearest first, at most `limit`
(12; 50 at most): each loop's `distance` is the steps from the believed room (or `anchor`) to the
nearest room of its walk, by a breadth-first walk over the whole world by exits the character
may take. The generated loops come from the area (below); MegaMud's verified loops and the
player's own come from anywhere the character can walk to, so a search finds a loop however far
it is, and `matches` says how many matched before the cut. A `query` keeps the loops whose
name, file, description, author or any stop's room name holds every word of it (any case),
among the loops already generated over the area: a search never generates over a wider one.
A loop the character cannot
walk to at all is left out.

- **The area** of the generated loops: the rooms within `radius` steps (at most 30) of
  `anchor`, the believed room by default, by exits the character may take: a gated exit outside its level, class or race (or a
  follower's, when it leads a party),
  or a locked door it cannot open ("Walking"), leaves what is behind it out, and with
  `doors: false` so does every door.
- **Hunt rooms**: the area's rooms whose spawn pool (`genmonster`, or the room's `mongroup`
  within its `minlevel`..`maxlevel`, plus its `specmon`; only Normal, Arena and Lair rooms
  spawn) holds a monster worth hunting (evil, not an NPC, worth exp). A shop whose pool is its
  shopkeeper is none. Each stop says its huntable monsters, whether it is an Arena (monsters
  back at once after a kill) or a Lair, and its `regendelay`.
- **Generated loops**: a closed circuit through the hunt rooms, nearest neighbour from the stop
  nearest the anchor, then 2-opt; each leg the character's cheapest route between two stops
  inside the area. One loop over every hunt room; when the area splits (stops that can't
  reach each other inside it: the river off Newhaven is one-way above level 3) one more per
  part of two or more stops, and the loop over all of them may leave the area between parts,
  or is left out when it can't close. Named after the anchor's place ("Newhaven"; a part adds
  its first stop: "Newhaven: The Silver River, Silvermere Docks"). Within 8 steps of Newhaven,
  Village Entrance: the Arena, the Dungeon Entrance behind its locked door and the Small Cavern
  north of that, 4 steps; without doors, the Arena alone.
- **MegaMud's loops** through the area: those whose verification walk passes one of its rooms,
  only ever ones that walked to the end and closed in their start room. None unless the world
  pack was built with MegaMud's paths. Each lists its **stops**: the rooms of its walk, in path
  order and each once, that are hunt rooms as above (`MmLoop::stops`; the format has no step
  that waits or attacks, so no other room is a stop; a Wooden Passages loop passes many corridor
  rooms twice, its stops once each). `runnable` says whether `run_loop` runs it for this
  character, with a `reason` when not: "nothing to hunt on it" (7 of the 183 verified loops:
  the Oasis, both Lost City loops, both Storm Giant Fortress loops, the Small Pyramid, the
  White Forest), or "no way from Crypt, Stone Hallway to Crypt, Sealed Tomb: the exit north of
  Crypt, Stone Hallway is for level 10 only" for a leg between two stops (in loop order, the
  last back to the first) that no route takes. For a strong, high-level character 12 of the
  183 have such a leg: Item exits (BHB1LOOP, BHB2LOOP, BHMPLOOP, BHRQLOO2, RP18LOOP, SHEHLOOP,
  SHNELOOP), a Cast exit (LCSSLOOP), a level 10-only exit (CRSTLOOP), and doors or gates no
  bash opens, which the path opens with a lever or a ring (DUELLOO2, SLSTLOO3, Vdtsloop).
- **What the paths know** (`PathKnowledge`, built once from the pack): for every step of a path
  whose walk reached its end, the room it is typed in and the exit it takes: a direction, with
  the actions written before it (`n[search n]`), or a phrase that takes a Text exit (`climb
  tree`). The Hidden exits of every verified path become ones the character knows are there
  when a MegaMud loop is walked or run (`Traveller::searchable`, `all_hidden_exits`): routes may
  take them, and the walker searches before each ("Walking"). Not the sealed ones: no search
  finds them, and a path window goes through them instead. A way into an area is usually
  another path's: the Bandit Keep's (`Ftrehkep.mp`: search north at the Hidden Keep, `climb
  tree` on the Keep Wall) is not `HKEPLOOP.mp`'s own, and `HKEPLOOP.mp` run from the Hidden
  Keep searches north first. A Text exit whose message has no text takes the phrase a path
  types for it.
- **Ways through that are not exits** (C-052). A room's command text that teleports is a way
  through when the line does nothing else that matters: the first line with its pattern, a
  plain pattern (no wildcard), and only `message`, `adddelay`, `minlevel`, `maxlevel`,
  `nomonsters` and one `teleport <room> <map>` (`minlevel` and `maxlevel` gate it as a Level
  exit). `ring chime` on Slum Street (1:1182) puts the character in the Strange Mansion's
  Entrance (1:65), the only way in for most: the front door is -800, beyond any bash. A check
  of a quest's ability (`checkability`, `testability`, `failability`) is the game's to judge:
  the brain cannot see those abilities, so the line is a way, and a character the game turns
  away lands where the next line says and plans again from there. The Ancient Darkwood Tree's
  portal (9:1291, west of the Darkwood Forest's tree 7:1360) is one: `go portal` takes a
  character with quest ability 133 at 5 up to 9:1424, beside the shadow guards' door to
  Morukai, and anyone else into the Caves of Chaos; without it the whole tree is "no route
  known" (live, 2026-11-25). A line with a `cast` of anything but a teleport, a `random`, a
  skill test, an item taken or checked, or an alignment check is left out (120 of the 552
  teleport lines of the stock data were ways through before the quest checks counted). The
  game reads a room's command text only once its command parser has found no command in the
  line, so the brain gives each one the first phrase its command table does not claim (`ring
  chime`, not `use chime`); one with none is not taken. And a step of a verified MegaMud path
  that types a phrase where the pack has no Text exit or room command to the room the next step
  starts in is a way through too, with MegaMud's phrase (`go arch`, `pull bone`; `@party `
  dropped). Both cost a step, never show in `Obvious exits` or on the map, and Flee never takes
  them; Go to finds what is behind them. The walker types the phrase and waits for its prompt,
  then sends `look` (C-055): a teleport prints no room ("You find yourself...elsewhere."), and a
  phrase where the room has no such script is only speech (`You say "ring chime"`). The room
  the look shows is checked as a move's: the one it was going to, or a drift and a new plan.
- **A spell that only teleports** (C-086). A `cast` of a spell whose only abilities are
  Teleport Room (140) and Teleport Map (141) is a line's teleport too: the Dragon's Teeth holes
  (`go hole` at 2/487 casts *fall* into Stone Tunnel, Hole Up, 2/1306; 2/630 into 2/1617; Western
  Road, Avalanche 2/115 into 2/1123) and the organic chambers' `go hole` (2/2366, 2/2367). A
  `text` clause (a text block shown) is as harmless as a `message`.
- **A MegaMud phrase in the wrong look-alike** (C-086). MegaMud tells rooms apart by a room id
  many rooms can share (22 rooms of the hills have 2/193's); a path's walk places each step in
  one of them. A crossing whose room has a look-alike that already has a way through to the same
  room taking the phrase is that look-alike's, and is not added (`Dthhstt1.mp`'s `@party go
  hole` was placed in 2/193; the hole is 2/487's).
- **Only speech** (C-086). When the game answers the phrase in flight with `You say
  "<phrase>"`, the character did not move: the position drops that move (the room after it is
  the same room, not the way through's other side). For a MegaMud crossing the walker bars it for
  the session, says "`go hole` is only speech in Dragon's Teeth Hills: going round" and plans
  again from where it is; it never types that phrase there again this session. A room command
  is the game's own, so speech there means the position is wrong: the `look` after it tells where
  the character is, as before (C-055).
  A stop that comes while the phrase is in flight (a party leader's hold for a follower the
  teleport left behind, a fight, the player) still waits for that look: without it the
  character's room is unknown, and the followers have nowhere to walk back to. A teleport
  ends the party (`kb/grouping.md` §2), so the followers walk back by the same phrase, and
  the leader invites them again.
- Made once per anchor, radius, level, strength, picklocks and doors for the session, so asking
  again is cheap.
- **Boss status.** A stop that is a boss's lair (a unique monster, `maxalive` 1, back `regenhrs`
  hours after its kill: the Minotaur Chieftain 24, Leo the Quick 2) lists the boss with whether
  it should be up: `bosses: [{name, regen_hours, up_in_minutes?}]`, filled each time the list
  is asked for (the loops themselves stay cached). The brain keeps each boss the character
  kills, bot running or not (the `boss_kills` table, schema version 3), and the status is that
  kill plus the hours; a boss it never saw die "should be up". It is a guess, since other
  players kill bosses too, and information only: a loop does not wait for a boss or plan
  around one, it walks through the room and fights what is there.
- **Custom loops.** A loop the player makes from another: a name and the stops in order, kept in
  the store (`custom_loops`, schema version 4) and listed in `loops` as `custom` for the
  areas they have a stop in. `save_loop {name, base?, stops}` makes or changes one (the id is
  `custom:` and a slug of the name, so the same name again replaces it; every room must exist,
  1 to 300 stops); `delete_loop {id}` forgets one. `run_loop` and `walk_loop` take its id like
  any other, and run it like a generated loop: the nearest ticked stop first, then round the
  stops in the order saved, legs routed by the router. The hidden exits of every verified
  MegaMud path are ones the loop's traveller searches for, so a stop behind one is reached (a
  stop no route reaches is passed by each round, as in "Running a loop"). A stop need not
  spawn anything; a boss's lair shows `bosses` ("Boss status" above). The path in the list is the
  route the loop would take, stop to stop and back. The web UI makes one from the picked loop
  (a name, and rooms found in the go box put in after a stop), and the live check does the
  same (`--save-as NAME --add-stop MAP:ROOM@N`, `tests/live/README.md`). Example: Bandit Keep's
  stops with Leo the Quick's Elaborate Bedroom (9:870, 15 steps and seven doors beyond the
  Living Quarters, behind the hidden exit west of 9:819 that `Hkepleoq.mp` searches) put in
  after the last Living Quarters stop: "Hidden Keep with Leo the Quick".

`walk_loop {session, id}` walks a loop once (a generated loop's id, or a MegaMud loop's file):
a journey ("Go to", above) to its stop nearest the character, then to each stop in turn, and
back to that first one. Narrated: "Walking loop Newhaven: 3 stops, 4 steps, from Newhaven,
Arena", the walker's own lines for each leg, "Loop stop 2/3: Dungeon, Entrance" at each stop,
and "Loop Newhaven done: back at Newhaven, Arena"; then the bot plays there. A fight on the way
stops the leg and the walk goes on after it; `■` ends it, and a `walk_to` replaces it. A generated loop's `id` says the area and the loop
(`map:room:radius:doors|nodoors:index`), so a restarted brain walks the same one; a MegaMud
loop's is its file (`Mwodloop.mp`, any case).

## The bot's states

The bot is **on or off**, and it may have a **route**: a loop it runs ("Running a loop") or a
journey (a Go to or a loop walked once, "Go to" and "Loops"). Each control changes one of the
two (John, 2026-10-23: "both go to and loop are initialized by me, so different behavior
doesn't make sense"):

| State | `bot.state` | `pause` (║) / `resume`, `start` (►) | `stop` (■, the map's `stop`) |
|---|---|---|---|
| On, with a route: walking it, fighting what comes | `running` | Paused, the route kept | The route dropped: it plays where it is ("Stopped loop Newhaven: playing here") |
| On, no route: it plays where it stands ("Fight here") | `running` | Off ("Stopped: asked to pause") | Off ("Stopped: asked to stop") |
| Off, with a route (paused) | `paused` | `resume`: re-sync, then on with the route from wherever the character is | Off, the route dropped |
| Off, no route | `stopped` | `start`: on where it stands | (nothing to do) |

- **Entering the realm starts it** (C-054, `bot.start_on_logon`, on by default): a session
  that goes into the realm (logged on, or back after a dropped connection) gets `start`, "Entered
  the realm: starting the bot", so it fights back, heals and rests at once. It does not flee:
  every entry turns the flee switch off ("Flee", C-143). A bot a brain before this one left is
  resumed instead, as it was: one stopped by hand stays stopped across a brain restart.
- **Back in the realm, the bot goes back on as it was** (C-107): a bot running or paused when
  the session left the realm (a dropped connection, the server restarting) or the gateway
  logged it off (an update) is kept, its home, loop and stop with it, in the store too
  (`on_entry`). At the next entry it is put back in that state ("Entered the realm: putting
  the bot back as it was", then "Resumed: running loop Orc Barracks at stop 53/104 (back in
  the realm)"), the re-sync first, in place of a fresh start; with `bot.start_on_logon` off
  it stays off. One stopped before it left (by hand, a death, a hang-up) stays stopped, and
  ■ while out of the realm forgets it. Put back at an entry, it does not flee either until the
  player turns the flee switch on (C-143). An entry while a new brain still reads the session's
  old output (its catch-up) puts the bot back, or starts it, when the catch-up ends, the old
  output's fights forgotten; the hang-up line is never checked on that old output (C-112:
  after the 2026-11-17 update a fight in it hung Penny up at "2%" with 311/357 HP). The gateway
  often has the character back in the realm before the new brain attaches, so no entry is seen:
  a bot kept for the next entry is put back when that catch-up ends all the same (C-148; after
  the 2026-12-09 update every bot but Penny's stayed off). A bot still kept when the player
  turns the bot on by hand (Start, a loop, a Go to) is forgotten, so the next log-off keeps
  the one on then (C-150; Rocco came back from the second of two updates on the loop kept at
  the first).
- **A Go to or a loop** (`walk_to`, `walk_loop`, `run_loop`) gives the bot that route and turns
  it on, from any state.
- **A Go to arriving** ends the journey: the bot stays on and plays there, that room its home.
- **A move the player makes** (a typed move, keys) while the bot is on drops the route, and the
  bot plays on wherever the player takes the character; any other typed line pauses nothing
  ("Typing beside the bot"). The room the move lands in becomes its home ("You moved: playing
  in Newhaven, Narrow Road"), so a rest there walks nowhere afterwards. That happens when the
  room shows, not when the move is typed: a typed move waits behind the bot's action in flight,
  and until it goes the character is still in the old room. A refused move leaves home where it
  was; a follower taken along by its leader is not moved by hand.
- **A death, a hang-up, the realm left, logging off** turn it off and drop the route, as
  before; the realm left and logging off keep it for the next entry (above).
- A journey is not stored: a brain restarted on one puts the bot back on (or paused) with no
  route.
- **The Combat switch** (C-161; John, 2026-12-16: "off is off"): `set_combat {session, on}`,
  the tile's `[⚔]`, lit while on; `bot.combat_off` in the snapshot. Off, in every state, the
  bot sends no attack, cast or backstab at anything, opens no fight and does not answer a
  monster that attacks it (Fight never takes control, so a follower does not join its leader's
  fight and a leader does not stop its walk for a room's monsters). It does everything else
  its state asks: walks its loop or Go to through rooms with monsters in them (a loop's stop
  is "Stop 2/3: passing through, fighting nothing", with no wait for the stop to go quiet),
  rests (Recover still waits while something attacks it), heals, blesses, picks up, follows,
  and flees or hangs up at its lines when those are on. A line the player types (`a rat`, an
  attack spell) is the player's and goes. Turned off in a fight, the bot sends `break` once
  ("Combat off: breaking off the fight"), unless Flee wants control, and goes on with what it
  was doing; turned on, it fights by its settings from its next look at the room. Said
  "Combat off: it attacks nothing and does not fight back" and "Combat on"; while off, Start,
  a loop, a Go to and standing read "Starting in Newhaven, Arena, fighting nothing:
  re-syncing", "Running loop Newhaven, fighting nothing: re-syncing", "Going to Newhaven,
  Arena, fighting nothing on the way", "Waiting here, fighting nothing"; in boss fight mode
  it stands and attacks nothing ("Boss fight: standing here, fighting nothing (Combat is
  off)"). The switch is the character's: stored with the bot's record (`combat_off`), so a
  brain restart, an update and an entry into the realm leave it as it was, and Start, a loop
  and a Go to do not change it. A Go to asked for without fighting holds it off until it
  arrives or is dropped (`bot.combat_off` shows that too); `set_combat` on during it is
  `journey_fight` on, and once arrived the character's own setting is back. `defend_only`
  (fleeing off under the line) is another thing: with Combat on it still fights what attacks
  it.

## Fight here

The first slice of the bot (`docs/plan/03-engine.md` sections 4 and 5). With the character
standing in a room the player chose, **Start** (`F10` or the tile's `[►]`, `bot_control
start`) makes it fight what comes there, rest when low, and flee when HP is dangerously low
("Flee", below). Every character starts **stopped**; the snapshot's `bot` says `{state, mode,
narration, reason?}`, and every change of what the bot is doing is a `notice` (its narration).
It needs a world pack (who is worth fighting, which rooms spawn) and the realm.

- **Start** re-syncs first (`st` for the HP maximum, `look` for who is here), remembers the room
  as *home*, then decides at every prompt with nothing in flight. If the room is not known at
  Start (a brain just attached, its history showing none), home is the first room the bot
  believes it is in after that, narrated "Playing from <room>".
- **The modes**, highest first; the first that wants control has it:

  | Mode | Wants control when | Does |
  |---|---|---|
  | Flee | HP below 25% (`health.flee_below_hp`) while running, whether or not engaged, with something to run from (a fight, an attacker, or a room that spawns); a stalemate, whatever the HP; until it is done | Leaves by a confirmed exit toward a room that spawns nothing, keeps running if followed, then hands over to Recover ("Flee", below) |
  | Recover | HP below 60% (`health.rest_below_hp`) and not fighting (poison alone is no reason: it lasts until a cure, resting does not end it, and its damage counts against the HP lines); or a rest it began is not finished. A rest starts only when the fight is over: not while a monster Fight would attack is in the room (one the party still fights, say), nor before the `look` after a kill, nor again after the walk to a quiet room, a flee, a cast or anything else ended it with such a monster here (a rest Recover took on but the prompt does not show as `(Resting)` waits for the fight like a new one: Faye kept typing `rest` beside a bandit her party fought, 2026-10-26); a rest under way (`(Resting)`) is woken only by an attack, and under the flee line Flee goes first. Nor does a rest start, or a walk out to one, while a monster here was seen fighting anyone (`The young red dragon rips Lexi`, `Riley moves to attack adult red dragon`), though nothing attacks the character and it has nothing it can hurt: "Recover: not resting while adult red dragon fights here" until the monster dies or leaves (C-136: Rocco lay down to rest in the Volcanic Chamber with four dragons burning his party, 2026-11-28) | Rests where it stands (a lair or an arena too: spawns are slow enough, John, 2026-10-24). With `health.rest_quiet_room` on: in this room if nothing spawns here; else walks (through the walker, each step confirmed) to the nearest room within 5 steps where nothing spawns, never a player's house (a room the pack has no name for), and rests there; else rests here anyway. `rest` again when the next prompt lacks `(Resting)` (three times, then a 30 s wait; `You are too sick to rest!` waits 30 s too). Rested at 95%, it walks back home. Each walk is tried twice (a fight can stop one): after two walks out that were stopped it rests where it is, against the quiet-room rule, and says so with a warning ("Recover: resting in Newhaven, Arena though it spawns: 2 walks to a quiet room were stopped"); after two walks home that were stopped it waits where it rested: "Rested; could not walk home, waiting here" |
  | Fight | Engaged; or a monster worth fighting is here | Picks one that is attacking the character first, else the first listed, by the monster rules ("Monster rules", below: one to *attack first*, a boss by default, before anything, attackers included; never one it *ignores*, even one attacking it); sends `a <word>` once and lets auto-combat run. The word is the name's last (`a rat`) unless a monster listed before it in the room answers to that too: the game gives an attack to the first monster in the room its word fits (`kb/combat.md` "Naming a monster"), so then it is the shortest run of the name's words that none before it answers to (`a young` for the young red dragon behind the adult; C-136: `a dragon` was the adult's for every dragon in the Volcanic Chamber, and its "no effect" skipped them all, 2026-11-28). Spells and `bs` use the same word. After `*Combat Off*` or a kill it looks (`look`) and picks the next. A target the game refuses (`You do not see rat here!`), or whose attack goes unanswered twice, is left alone while the character stays in that room. One the weapon does nothing to (`Your weapon has no effect against this monster!`) is fought with the attack spell while there is one to cast, whatever the casts limit or a backstab opening, else left alone the same way (C-136). Out of the fight with nothing here it can hurt, while a monster here is seen fighting, it still heals: itself under the heal-in-a-fight line, a member under the heal-a-member line, as in a fight (C-136: Sasha stood by while the adult red dragon burned Lexi and Asa); leaving the room clears it (C-094; a skip for the session left Penny ignoring every nomadic shaman after one blind moment). **Blind** (`You are blind.`, a black curse, or an attack the game takes for speech: `You say "bash shaman"`) nothing is skipped, and a skip made just before the blindness showed goes too; out of combat, with a fight going on in the room (something attacks it, or a blow it hears puts a monster here) it stays with it and attacks what it can name, as in the dark (C-154: a blind attack by name goes in every version of the game; Riley, blinded by a saracen zealot, only looked while the other zealot hit her, 2026-12-14); with the room quiet Fight wants nothing, so a loop or a Go to walks on blind (C-108: a move the game did not refuse went, and "You are blind." or the darkness line in place of the room counts as that room, nothing seen in it); with nothing else to do it waits ("Fight: blind, waiting to see again") and looks every 10 s, every 3 s while something attacks it; the first room it is shown ends the blindness. **In the dark** (a globe of darkness: "pitch black" in place of the room) or blind, it is not helpless: the game takes an attack by name when the monster is there, so it attacks what it can name and only looks when it has nothing to go for (C-133, C-154). **Hit by what it cannot reach** (in the dark or blind, an attacker whose name keeps coming back as speech, so nothing it can name is here): the bot runs, as a stalemate does, whatever the HP, rather than stand and be killed (Rocco and Sasha took a minute of a nanati sorceress's bolts each while looking and died, 2026-11-27); a follower in a party stays with it, a boss fight is never left. A monster's damaging spell (`Nanati shadow fires a darkbolt at you for 6 damage!`) makes the caster an attacker, so one that only casts and never claws is fought and fled from like any other (the sorceress was never fought before, C-133). Four rounds of the character's swings with no damage dealt, one of them glancing off the target's armour at least, are a stalemate: it gives the target up and the bot leaves ("Monster rules"). Never leaves the room itself |
  | Idle | Otherwise | Sends nothing: "Waiting here" |

- **Worth fighting**: every record the name finds (adjectives stripped: `fat giant rat` is a
  giant rat) is evil, not an NPC and worth experience (`kb/pitfalls.md` 1). **The name's
  colour** (C-129): the game colours each name of `Also here:` by the monster's alignment
  (`kb/combat.md`: cyan good or neutral, grey lawful, the player's "here names" colour, or
  none of its own, for the evil ones), and the parser keeps it; when a name finds records of
  more than one alignment, only those its colour shows count, if any do: the Warped Asylum's
  crazed lunatic (Neutral Evil) in magenta is fought though the slums' (Neutral) shares the
  name, and the giant roc in cyan is left alone. The colour comes with the room view only (a
  monster that walks in has none until the next `look`); a shared name no colour settles is not
  fought, and the bot says once while it stays "Not fighting crazed lunatic: two monsters share
  the name and the room did not show which". The character is taken for one under 40 evil
  points (the outlaw sees lawful good in the names colour and lawful evil grey). **Who is here**:
  the last room view's `Also here:`, then the arrivals, departures and deaths since, and any
  monster seen fighting in the room though no view showed it: hitting or missing a party
  member, casting at someone, a member attacking it, a guard intercepting it (C-090). A
  monster that joins the party's fight is fought at once, without waiting for a `look`. An NPC is a
  `montype` 2 monster, except an evil one that comes back after its kill: the ice sorceress,
  the adult red dragon and the chess pieces are bosses to fight, not NPCs (C-090). **A room spawns**
  when the spawn pass makes monsters there or it holds one worth fighting; a room the position
  is not sure of counts as spawning. A shopkeeper's room is quiet.
- **Confusion** (C-095): a confused character loses each typed line with the effect's chance,
  whatever it was (`kb/spells.md`), and sees the effect's own text: "You fumble in
  confusion!", "You look around stupidly and do nothing!", "You are fast asleep." and about 20
  more, taken from the world's spells and items, plus "You are too afraid!" for an attack. The
  executor sends the same command again at the next prompt ("Confused: "u" was lost, sending
  it again (1/5)"), up to 5 times in a row, for whoever sent it: a move, an attack, a cast, a
  `look`. Lost a sixth time, or with a pipelined move ahead (which went from the wrong room),
  its owner hears it was lost: a walk stops as when held ("Can't move for now"), not marking
  the exit refused, and a Go to or loop goes on after a moment. A lost attack is never a
  refused target.
- **Engaged** comes from `*Combat Engaged*` and `*Combat Off*`. Auto-combat can also end without
  a word (pitfall 42): 12 s with none of the character's own blows and it counts as over, and
  the snapshot's `in_combat` turns `false`. Knocked down (`You are smashed to the ground!`)
  the character has no blows until it rises (`Slightly dazed you get back onto your feet.`):
  that is not quiet time, and the 12 s start again when it rises. A monster's blows are not
  the character's: one attacking a character that is not fighting back is fought at once.
  Before the brain has seen either, the character counts as engaged until 12 s pass without
  its blows.
- **Players** are never fought, and a player in the room is not an attacker, even when a line
  of theirs reads like a monster's blow, unless a PvP line says so (`Bob moves to attack
  you!`, `Bob just attacked <the character>!`). So a player standing in the room does not
  keep Recover from resting.
- **A monster that attacks while resting** wakes the bot: Fight takes the character (in the
  quiet room, if it is there), then Recover carries on and walks home when rested. One that
  arrives and doesn't attack leaves the rest alone.
- **On a Quicksilver 1.20 server** (C-067, "Rule sets"; `docs/kb/quicksilver-1.20.md` "Rest and
  meditate") a rest also gives three times the standing mana, Meditate gives rest's HP and five
  times the standing mana, and both end by themselves once HP and mana are full (a rest with no
  line, the prompt just loses `(Resting)`; Meditate with `You awake from deep meditation feeling
  stronger!`). So Recover sends `meditate` where it would send `rest`, whatever is missing; a
  character without the ability gets no answer at all, and it rests from then on (for the
  session). One that has meditated once is never taken for one without it (C-139). With HP and mana full it starts neither (a party's rest is waited out: "Recover:
  full; waiting"). A rest that ended at full HP is over, not interrupted, and is not sent again;
  one that ended short of the line is taken up again, as on 1.11p. The party's rest estimates
  count the mana as 1.20 gives it: three times the standing rate resting, five meditating, the
  regen tier on added first.
- **The regen line** (1.20, `spells.keep_regen_buff`, on by default): a caster keeps the best
  tier of its mana-regeneration line it knows on, as a blessing it chooses itself ("Blessings"),
  and no other tier of the line, ticked or not (each removes the others). Moving up a tier takes
  two casts: when the family's end line comes during the cast, the cast only removed the old
  tier, and the new one is cast again at once. When it wears off it is cast again.
- **The bot stops itself** when the character dies (`You have been killed!`) and when the
  session leaves the realm, with a warning (and when a log-off under attack finds no way out,
  "Flee", below). Auto-combat goes on in
  the game: the fight is the player's.
- **Off and the player**: with no loop or journey, `pause` (`F9`, `[║]`) and `stop` (`F10`)
  both turn the bot off ("The bot's states"): it sends nothing more, and a walk of the bot's
  stops after the move in flight. A line the player types pauses nothing; a move typed (or
  keys) makes the room the character goes to its home ("Typing beside the bot", below). A
  `walk_to` from the map gives it a journey there, and it plays where it arrives.
- **Constants** in this slice, settings in M4 (`docs/plan/04-settings.md` section 3): rest
  below 60%, rest until 85%, flee below 25%, a 1.5 s watch for a follower, a quiet room within
  5 steps (`crates/wayfarer-brain/src/policy.rs`).

Not in this slice: coins and loot, healers (spells are in "Spells", below), bash and the other attacks,
"guard while paused" (paused means nothing is sent, Flee included), and a fight the bot thinks
it cannot win.

## Flee

Below the flee line (25% of the maximum HP; a plain percentage, John dropped "twice the
hardest hit this fight" on 2026-10-19) the bot leaves the fight. Every HP value is checked,
whatever is in flight: a walk of the bot's stops after the move in flight, an action of its not
sent yet is dropped, and Flee acts at the next prompt.

- **The flee switch** (C-143; John, 2026-12-06: "once I reconnect I never want the brain moving
  the character for me in a flee mode"): `set_flee {session, on}`, the `[»]` beside the skull
  on the tile, lit while on; `bot.flee_on` in the snapshot. Start, a loop and a Go to turn it
  on; entering the realm, a logon or a reconnect, turns it off ("Entered the realm: fleeing is
  off until you turn it on"), whatever start or put-back came with the entry; the player turns
  it either way at any time. Not stored: a brain restart puts a bot back with it on, as a
  start does. Boss fight mode never flees, whatever the switch says, and the tile shows it off
  there. Off, the bot never moves the character to get away: no flee under the line, for a
  stalemate, blind, or with the party (a leader with it off does not run for a member); under
  the line it fights only what attacks it (Fight opens no fight of its own) and rests where it
  is; the hang-up line is still the way out. Turned off mid-flee, the flee ends where the move
  in flight takes it. A log-off under attack does not flee first either.
- **Something to run from**: a monster attacking it, a fight it is in, or a hostile monster in
  the room. A room that only spawns is not one (C-143: Penny, back from a hang-up at 11% in an
  Orc Barracks room whose fight Lexi had won, fled it because it spawns, ran into an orc
  captain and hung up again at 7%, twice): with nothing here it rests where it is.
- **The exit**, from the room the position is sure of, best first: plain exits that lead on,
  then plain exits into a dead end, then doors and gates in the same order. An exit leads on
  when at least 3 other rooms are within 3 steps of the room it goes to, by exits Flee could
  take and not back through the room it leaves; a dead end (Dark Cave, Barracks, whose one
  exit is the way in) or a pocket of two or three rooms off a corridor does not, and a monster
  that follows the character in corners it there (C-098: Lexi ran into one Barracks, then the
  Large Cavern, then the Barracks again, followed each time, until she hung up at 8%). Within
  each, a room not on this flee's trail comes first: the trail is every room fled from or
  through, and every room cornered in, since HP was last at or above the line, the rooms the
  monsters it ran from are in. Then a room that spawns nothing, then a room that is not
  protected (a protected room, the shops and the Guild in Newhaven, refuses a character in
  combat: `You may not enter that room while in combat.`), then the direction's order. Never an exit the
  game refused this session, a gated exit (level, class, race, alignment, item, toll, spell,
  key), a Text, Hidden, Action or Remote Action exit, or a door that is locked: a door counts
  as the game last showed it this session (`open door north` in the exits, `The door is
  closed!`, `The door is locked.`, `The door is now open.`), else as the pack has it, and a cold
  start locks every door. A door is opened (`open <dir>`) then walked through, never bashed.
- **A hop**: the direction through the executor, confirmed by the room it shows (as a walker's
  step is). A refusal or a locked door tries the next exit at once; a shut door that is not
  locked (`The door is Closed!`) is opened first. Then it waits up to 1.5 s at the prompt for a
  follower: the monster's follow text (`The giant rat creeps in after you!`), a hostile monster
  arriving, or an attack. Followed, it hops again; not followed, and nothing spawns here, it is
  **safe**; not followed but in a room that spawns, it hops on toward a quiet one. At most
  `health.flee_rooms` hops (6) while HP stays under the line.
- **After**: Recover takes over, whatever the HP: it rests where Flee got to (walking to a quiet
  room within 5 steps if it must) to 85%, healing as it rests if it has a heal and the mana
  (`spells.heal_resting_below_hp`, "Spells"), then walks back home, and Fight carries on there.
  A monster that comes in and attacks while HP is still under the line sets off another flee,
  with all its rooms again. Not sure which of up to 8 rooms it is in, it goes by a way out
  every one of them has (C-142: after a reconnect Lexi was in one of two Orc Barracks alike,
  south and east out of each, and stood cornered while Penny fell to 23%).
- **Cornered**: with no exit to take (the position not sure of the room and the rooms it may
  be sharing no way out, every exit refused, locked or gated), or still followed after the last hop, the character turns and fights what
  attacks it, healing in the fight as the settings allow (`spells.heal_in_combat_below_hp`), and
  the bot goes on, with a warning: "Flee: followed by large giant rat through 6 rooms; fighting
  back". Flee does not take control again in that room until HP is over the line. Only a
  log-off under attack that finds no way out still ends in `break` and a stopped bot, so that
  the log-off can go on.
- **Whatever the HP**: a stalemate sets a flee off at full HP too ("Monster rules", below):
  "Fleeing: stalemate with gigantic black ooze: ...". Such a flee is over at the first room
  nothing follows into, quiet or not. Cornered, it does not stop the bot: it breaks off a
  fight, stays, and fights only what attacks it ("Flee: cornered: not sure which room this is;
  fighting only what attacks"). No monster is fled from on sight: the *flee from* rule that
  did that became *ignore* (C-073), after the gigantic black ooze sent a party's four members
  fleeing four ways.
- Narrated as it goes: "Fleeing: HP 22%: up to Newhaven, Narrow Road", "Followed by large giant
  rat: east to Newhaven, Narrow Path", "Flee: in Newhaven, Narrow Path, watching for
  followers", "Safe in Newhaven, Narrow Path". The snapshot's `bot.mode` is `flee` meanwhile.
- **Hang up** (`health.hangup`, on by default, under `health.hangup_below_hp`, 10%): the last
  resort. A clean log-off (`x`) takes six quiet seconds and any blow interrupts it, so under attack
  it cannot finish; a character that lies at 0 HP is killed. With the bot running (not stopped),
  HP under the line and something hitting the character, the brain stops the bot ("Stopped: hung up
  at 8% HP (under 10%): something was hitting it"), warns, and sends the gateway
  `session_control` `hang_up`: the connection is dropped at once, the session shows `closed`
  and stays so until **connect** on its tile, a restart of the gateway included: it leaves a
  `hung-up` mark in the session's log directory, and at start-up it does not log on a session
  so marked (`autostart` or not), since logged on it would be hit and hung up again at once,
  each time punished. Any connect clears the mark; to get it out, use **Connect and recover in
  Silvermere** ("Recovering a character nearly killed"). The game ends the fight but may punish a hang-up in
  the realm: with `PUNHUP HIGH` it costs 25–50% of the maximum HP and half the inventory, which
  can kill (`kb/recovery.md`, "Hanging up"), so on such a server turn it off. The place shows in
  the recent places as "stopped". It is the one exception to "log off cleanly".
- **Mortally wounded** (HP 0 or below): the game refuses every move, attack, cast, rest and `x`
  ("You may not do that while you are mortally wounded!") while monsters go on hitting, and
  nothing a script can send helps (only another player's help, or rebirth at -200). The brain
  sends nothing for the bot or a walk then (a walk is dropped, not counted as a failed leg
  of a loop), warns once, "Mortally wounded (HP -36): nothing can be done until it is helped
  or reborn; waiting", and acts again when HP is above 0. What the player types still goes.
- **Paused or stopped**, nothing is sent: Flee does not act either (until "guard while paused",
  M4).
- **The live check's flee line**: `wayfarer brain --flee-below 100` (hidden, test only) raises
  the line so the first blow sets a flee off (`tests/live/README.md` "flee"). The settings give
  the player the line in M4.

## Boss fight mode

For a boss the player fights at the keys (C-100; John, 2026-11-12, for the Champion of Blood
and the greater hellion it turns into): the player walks the party into the room, and each
bot with the mode on fights there and keeps the party healed. It moves only when the player
moves it, and a follower only where the game's party follow takes it. `set_boss_mode {session,
on}`, the skull on the tile; `bot.boss_mode` in the snapshot; kept with the bot's record (store
migration 13), so it stays on across a restart until turned off.

- **On** drops a loop or Go to under way (the walk stops after the move in flight) and plays
  where it stands: "Boss fight mode; stopped loop Newhaven: fighting here, no fleeing or
  walking". A stopped bot starts there (re-syncing first), a paused one resumes.
- **No flee**: not under the flee line, not for a stalemate (it says so and leaves the monster
  alone: "...; ignoring it (boss fight: not leaving)"), not for a member's flee line, and not
  before a log-off (the bot stops and the log-off goes on). Nothing in flight gives way for
  one either.
- **No walk**: the room it is in is its home, so Recover rests there (a room that spawns too,
  whatever `health.rest_quiet_room` says) and walks nowhere after; a follower out of its party
  does not walk back. Any walk a mode asks for waits: "Boss fight: staying here".
- **Attack spells**: the chosen one (C-099) or auto's, up to
  `spells.boss_max_casts_per_monster` (10; 0 is no limit) at one monster in place of
  `spells.max_casts_per_monster`, and with no mana floor: `spells.attack_mana_above` does not
  hold, so a caster casts while the mana lasts.
- **Area spells** (C-105): up to `spells.boss_area_max_casts` (10) in a fight, with no mana
  floor either.
- **Heals** as always, its own and the party's, in a fight and out of one.
- **No blessing**, in a fight or out of one.
- **Hang-up**: below `health.boss_hangup_below_hp` (10%) in place of `health.hangup_below_hp`,
  with something hitting it, when `health.hangup` is on: the one way out it takes by itself.
- **Off** plays on where it stands ("Boss fight mode off: playing here"): the loop or Go to it
  was on is not taken up again.

## Monster rules

Per monster name, from `docs/plan/04-settings.md` "Monsters and players" (brought forward
from M4 by C-035, after the M3 soak's bot fought the gigantic black ooze for as long as it
stayed):

| Rule | The bot |
|---|---|
| *ignore* | never attacks it, even when it attacks the character, and never leaves because of it: the bot keeps going. Its blows do not count as a fight: no rest starts under them (the game would end it), but a walk, a loop or an errand goes on, and the bot says once per attacker "Ignoring NAME: not fighting back". The flee line still applies: under it Flee runs from it as from any attacker. A stop where only ignored monsters are left is cleared once the bot's own combat has been quiet `bot.stop_quiet_seconds` |
| *avoid* | does not walk through the room it was last seen in when there is another way |
| *attack first* | attacks it before anything else in the room, attackers included, in the order the room lists them; switches to it at once when it comes in mid-fight ("Fight: Thrag is here: switching from dire wolf", once each time it comes), with what a fight on it opens with: the attack spell while there is one to cast ("…, casting lightning bolt"), else the attack command; its own attack on it counts as the switch (C-153). Not one the game refused or a stalemate gave up. Every **boss** (one alive at a time, back hours after a kill) is this by default, unless a rule names it (C-075) |
| *off* | the player's only: switches a default or learned rule off for the pattern |

*Never fight* and *flee from* (C-035) became *ignore* on 2026-11-04 (C-073): a stored rule of
either kind, a `set_monster_rule` with either name and `--flee-from` are read as *ignore*.

- **Matching** as MegaMud's monster lists: a pattern matches a name that holds it, in any case,
  and the longest matching pattern wins. So `ooze` would match the glittering ooze too (monster
  172, fightable): use the full name.
- **Two layers**, later over earlier for the same pattern: wayfarer's **defaults** (in code,
  `DEFAULT_RULES` in `crates/wayfarer-world/src/monsters.rs`, each with why) and the
  **player**'s (`set_monster_rule` from the stats tab, or `wayfarer brain --ignore NAME`,
  repeatable). **The bot makes no rule itself** (C-096; a stalemate made one until then). The
  defaults *ignore* the *gigantic black ooze* (2,500 HP, 500 regenerated a round, damage
  reduction 40), the *huge gruesome creation* (32,000 HP for 50 exp) and the ten gem
  guardians (amber, amethyst, diamond, emerald, gold, onyx, ruby, sapphire, silver, topaz: 1
  exp for 350 HP). Those last eleven come from MegaMud's shipped monster list
  (`kb/megamud-formats.md`): of its 1,128 records, 803 are *enemy* (attack), the rest
  *friend*, *avoid* or *flee*; wayfarer's own test (evil, not an NPC, worth experience) already
  leaves all but about twenty of those alone, and of those the bosses (the giant roc, the Kai
  Master) are left to the player. The player's are kept with the bot's record (the store's
  `monster_rules`) and survive a brain restart; a learned rule an older brain kept is dropped
  when the record is read (C-091). The snapshot's `bot.monster_rules` lists both, a default
  with its reason. The bosses' defaults (*attack first*) are not a list of their own: a boss
  no rule names is *attack first*, matched by the game data's names (not as a pattern, so
  `dark mage` does not catch a dark mage apprentice); one is listed once the character has seen
  it this session, so the page can switch it off.
- **Removing** (the stats tab's `x`, `set_monster_rule` with `null`) takes off the top rule for
  the pattern: the player's own; else a learned one, forgotten; else the default, switched off
  for this character by a player *off* (kept, shown struck through with **put back**, which
  removes the *off*).
- **A stalemate**: the character's own swings at its target are counted by round (a round's
  swings come within 2 s; rounds are 5 s apart). Ten rounds in a row (50 s) with no damage
  dealt by the character or by anyone else on the target (a party member's blow or damage
  spell starts the count again, C-091), one of them a glance at least (`Your swing at <name> hits, but glances off its armour.`):
  "Stalemate: my swings do nothing to gigantic black ooze; leaving". Fight gives the target
  up while the character stays in that room, the room is kept out of for 30 minutes
  ("Sightings", below), and the bot leaves as Flee does (in a party it stays, ignoring it). No
  rule is made (C-096): "Stalemate with gigantic black ooze: its room is kept out of for 30
  minutes; a monster rule can ignore it for good", unless a rule already ignores it.
- **Sightings**: where a monster to avoid (or one a stalemate gave up) was last
  seen this session, for 30 minutes. The router treats those rooms as costly (1,000 a step,
  not impassable: another way wins when there is one, the only way is still taken). Recover
  does not walk back home into such a room ("Waiting here: large giant rat was last seen in
  Newhaven, Arena") until the sighting is forgotten; a loop stop in one is passed by this time
  round ("Skipping stop 2/3 ...: gigantic black ooze was last seen there").
- **Mid-walk**: a stalemate's flee waiting in the room the bot's walk ends in stops the walk,
  as the flee line does; one in a room the walk only passes through does not (the next step
  leaves it anyway, and a flee would turn the walk back).
- **In Task mode** a stalemate's flee ends that stop for this time round, not cleared ("Stop
  1/3 Newhaven, Arena: leaving it for now"), and the loop goes on from the next stop.

## Running a loop

Task mode (`docs/plan/03-engine.md` section 4): the bot hunts round a loop the player chose,
generated or MegaMud's. `run_loop {session, id, skip?}` (the map panel's **run**; `id` a
generated loop's id or a MegaMud loop's file) starts it, replacing a running
"fight here" or a journey; `pause` keeps it and `resume` goes on with it, `stop` drops it and
the bot plays where it is ("The bot's states"). The snapshot's
`bot.mode` is `task` while it walks between stops or waits, and `bot.task` says the loop, the
stop it is at or walking to, and the stops it passes by.

- **Start**: the bot re-syncs, then walks (each step confirmed, through the walker) to the
  loop's ticked stop nearest the character by route, the first of equals in loop order:
  "Loop Newhaven: to stop 1/3 Newhaven, Arena (3 steps)". With none reachable it does not
  start, and says why for the nearest by any way at all: "Not running loop Bandit Keep: no way
  to any of its ticked stops (the nearest, Courtyard, Entrance Door: the door east of
  Darkwood Forest, Hidden Keep cannot be opened)", so the player can walk there by hand or
  with go to.
- **A MegaMud loop** runs like a generated one: its name is its description (its file when
  that is blank), its stops are its hunt rooms in path order, and the laps, waits, rests and
  statistics below are the same. Legs between stops are routed by the router, not replayed
  from the file's commands: the path's rooms are a known way, so a leg along them costs no more
  than the router's own, and one that leaves the path (a shortcut through a door) is taken
  when the router finds it. The path's hidden exits are known for its legs ("Loops", above). A
  loop listed not runnable is refused with its reason: "Not running loop Oasis Loop: nothing
  to hunt on it".
- **The mode stack** is Flee, Recover, Fight, then **Task**, then Idle: Task has control only
  when nothing above wants it. The stop it is at or walking to is *home*, so Recover rests from
  it and walks back to it, and Fight fights there, as in "fight here".
- **At a stop**: the room shown on arrival (or Fight's `look` after a kill) says who is there.
  When nothing is left that Fight would attack, the stop is **cleared**: "Stop 1/3 cleared: 1
  large giant rat" (what died there since it arrived), or "nothing there". A stop where hostile
  monsters Fight will not attack are left (refused targets) is cleared once the character's own
  combat has been quiet there for 20 s.
- **On** to the next stop in loop order that is ticked and ready, passing by the others with a
  word each: "Skipping Small Cavern (unticked)", "Stop 3/3 not ready (1 m)". **Ready**: every
  stop, except one the bot passed by in the last five minutes (below). There is no respawn
  clock: the bot walks the loop in order and fights whatever it finds, in a stop or on the way.
  A stop that spawns at once or on entering (an instant-spawn lair, an arena) gives its monster
  when the character steps out and in again; a boss on a long timer costs a walk through its
  room. Two 30-minute Bandit Keep soaks (2026-10-20, Normal rooms under an area spawner) gave
  31.4k exp/hr with a five-minute clock on every stop and 31.6k without it, with no rests and
  no idle waits in the second: what limits exp there is the supply of monsters, not the walk.
  (`task::passed_left`, `PASSED_FOR`.)
- **None ready** (every stop unticked, unreachable or passed by lately): with HP under 85% it
  rests first ("Waiting for respawns: resting first": Recover rests, in a quiet room if this one
  spawns, and walks back); then it waits where it is, "Waiting for respawns: next in 1 m", and
  goes when the next stop is ready. An Arena the bot stands in waits there and Fight takes what
  comes (its monsters come back at once). Any other stop that is the only one ready, the
  character in it, is stepped out of and back into ("Loop X: stepping out of Y and back in"):
  an instant-spawn lair (the cave worm in the sewers, the slime beast in the goblin caves)
  spawns when a player enters, so a one-room loop is a walk out to a plain exit beside it (no
  door, not a boss lair, a room that is no Lair first) and back. With no such exit it waits.
  Until it has been out, it has not arrived: a step out held back (a fight, the party's hold
  for a member's stash) is not a new arrival, so the stop is not cleared again and no new stash
  round begins (C-104: a one-stop loop held for Asa's stash cleared its stop and began a round
  many times a second).
- **On the way**: a monster Fight would attack in a room on the way, or one attacking, stops the
  leg after the moves in flight; Fight takes the character, and then Task walks on to the same
  stop from wherever it is. `*Combat Engaged*` stops it the same way. Flee and Recover work as in
  "fight here"; after a flee Recover rests and walks back to the stop. After a leg that ends
  elsewhere the next waits 5 s (`LEG_PAUSE`, "Loop Newhaven: did not get to stop 2/3; trying
  again in a moment"), so a walk that keeps failing at once never floods the game (C-053). A leg
  that ends elsewhere three times with no fight between, none of them ending closer to the stop
  than it began (a leg that got closer is progress whatever stopped it, C-091), is given up: the stop is passed by this time round, with a
  warning-like notice ("Stop 2/3 Dungeon, Entrance: could not get there; passing it by this time
  round"). A stop passed by (a leg that would not get there, a monster to keep away from, a
  stalemate) is left alone for five minutes (`PASSED_FOR`) before the bot tries it again.
  Three stops passed by in a row (`bot.give_ups`), with no stop reached and nothing killed
  between, and the bot doubts its position: it sends one `look`, which places the room afresh,
  with a warning ("Loop Newhaven: 3 stops passed by in a row; looking to check where it is"),
  and goes on round; the count starts again.
- **Stops it cannot reach**: a ticked stop no route reaches from where the character is (behind
  a door it cannot open or that would not bash open, past a hidden exit it does not know) is
  passed by this round with no leg, and does not count towards the three above: those are
  for walks that keep failing. It is tried again next round (a door seen open, an exit found).
  The first round that skips them says how many and why, once while that stays the same:
  "Skipping 2 stops it cannot reach this round: the door north of Newhaven, Arena would not
  open" (or "... cannot be opened", "the hidden exit north of ... is not known").
- **A loop never stops itself** (C-156; John, 2026-12-15: a bot in a loop should "continue to try
  to move and figure out where it is"; Riley's stopped over a guess and stood eight hours among
  zealots with the bot off). Sure of its room and with no ticked stop in reach, the bot stays on:
  it says why once, as a warning ("Loop Newhaven: no stop can be reached from here: the door
  north of Newhaven, Arena would not open; waiting"), fights, rests and blesses where it is, and
  checks again every minute and whenever the game shows something (a door, a key, another room).
  What ends a loop is the player, a hang-up or log-off, death, and a party leader's stop when a
  member is lost or does not catch up. (`run_loop` itself still refuses a loop with no way to
  any ticked stop: "Not running loop ...".)
- **Unsure of its room** (several rooms fit what it saw): a stop counts as out of reach only when
  none of the rooms it may be has a route to it (the first 16 are asked), and nothing is said of
  it. The leg's first step is the one most of them share ("Loop Hall: to stop 1/2 Plaster Hallway
  (unsure which of 9 rooms this is)"), and the rooms on the way narrow them down. When no leg
  would tell (no way to a stop from any, or the only stop is one it may already be in), it takes
  one step at a time by a plain exit most of them have, 5 s apart ("Loop Hall: going south to
  find out which of 9 rooms this is").
- **Pipelining**: on a leg, with the belief sure of the room and the character known to be out of
  combat, the next plain move (a direction, no door on it or on the move in flight) goes ahead
  of the move in flight, as MegaMud ran paths: two moves in flight at most, each confirmed by
  its room in order. Nothing but a move ever goes ahead, so two other actions never overlap, and
  the guards are the executor's as before. When the first move goes wrong (a room that is not
  the one expected, a refusal, a door) the second has gone already: its confirmation is void,
  and once its answer is in the walker plans again from wherever the belief puts the character
  ("Replanned (a move went ahead of a wrong step): one step"). `*Combat Engaged*` drops a move
  ahead that has not gone yet, and stops the leg after those in flight. A room on the way
  with a monster Fight would attack stops the leg too; when the move ahead has gone already,
  the character ends a room on, and the loop's next leg goes back to the monster's room first
  ("Loop Bandit Keep: back to Inner Keep Entrance (a monster there)"), once. Only Task's legs
  pipeline; a `walk_to`, `walk_loop` or Recover's walks go one move at a time. Recover's walk
  home after a rest stops for a monster on the way as a leg does, and once rested, a monster
  in the room comes before the walk home.
- **Ticks**: `run_loop` again for the loop the bot runs changes only the stops it passes by
  ("Loop Newhaven: passing by Small Cavern"); a leg to a stop just unticked stops after the
  move in flight. An unticked stop is not avoided as a room on the way to another (a loop's
  stops are rarely on each other's routes; a dead end such as the Minotaur Chieftain's room
  never is).
- **Pause and resume**: `pause` pauses it after the action in flight (a leg stops after its
  moves in flight); resume re-syncs and goes on to the same stop. `stop` drops the loop and
  the bot plays where it is; a move the player types or a `walk_to` drops it too, and typed
  lines that are no move go between its actions ("Typing beside the bot", "The bot's states").
- **Restarts**: the loop's id, its stops, the stop it is at or walking to and the stops it passes
  by are saved on every change ("Restarts", below), so a restarted brain goes on to the same
  stop: "Resumed: running loop Newhaven at stop 2/3 (brain restarted)". When the stops were
  cleared is not kept: after a restart every stop counts as ready. A MegaMud loop is resumed by
  its file under its own name, its path's hidden exits known again.
- **Statistics**: the run's kills, flees, deaths and rests are recorded with the room they
  happened in ("Statistics", below), so a run on a loop has them per stop. A kill is named by the
  monster the room showed (`large giant rat`), not the first of every monster that shares its
  death text.

## Typing beside the bot

While a character's bot is running or paused, the brain **arbitrates** its input
(`docs/plan/03-engine.md` section 6): it tells the gateway so (`arbitrate`), and every line a
UI types for that character comes to the brain (`user_input`) instead of going to the game.
The brain reads the line's first word with the game's own command table
(`crates/wayfarer-brain/src/commands.rs`: every abbreviation the game's parser accepts, checked
against silvermere's oracle, `tests/fixtures/command-words/`) and sends it as its kind says:

| Kind | Commands | What happens |
|---|---|---|
| Talk and look | `gossip`, `broadcast` (`br`, `'`, `-`), `auction`, `whisper` (`/`), `>`, `broadgang`; `look` (not at a direction), `st`, `exp`, `i`, `health`, `who`/`scan`, `help`/`?`, `wealth`, `spells`, `exits`, `keys`, `topten`, `version`; `set`; an empty line | Goes at the next prompt with nothing in flight, between the bot's actions: the bot's next action waits for the prompt after it. The bot keeps going, unpaused. Its output is parsed like any (a `st` refreshes HP), and confirms none of the bot's actions, which only go once it is answered |
| Moves | a direction (`n`, `u`, `nw`), an exit's word or a Text exit's phrase the position may take | Goes the same way. A running bot drops its loop or journey ("You moved: stopped loop Newhaven; playing where you go"), a walk of the bot's stops after its move in flight, and the bot plays on where the character goes: the room it is in becomes its home once the move's room shows. A paused bot keeps its route |
| Acts | `cast`, `rest`, `get`, `drop`, `buy`, `sell`, `wear`, `wield`, `open`, `search`, `look <dir>` (it shows the next room), `bash <dir>`, `x`, ... | Goes the same way, between the bot's actions; the bot keeps going, unpaused (John, 2026-10-23: only a move changes what the bot does). The room a `look <dir>` shows goes to the screen only: the position, the fight and the rest of the brain never see it, so the bot neither believes it moved nor attacks a monster there (C-103) |
| Attacks | `a`/`attack`/`au`, `bash` (`aa`, `allout`, `force`), `backstab` (`bs`), `killblow` (`kil`), `punch` (`pu`, `purg`) | As an act: the line goes, and the bot keeps going |
| No command | `borrow skiff`, `hello there`, `say hi`, `heya` (MajorMUD has no SAY: talking is a line the parser does not take) | A text exit's phrase moves the character, so it is a move if it may be one: if the position is in doubt, or the line is a Text exit's phrase of a room the character may be in. Otherwise (the position is sure and no exit of the room takes the line) it is talk |

- **Keys** (`input_keys`) always go straight to the game; the gateway tells the brain
  (`keys_sent`), and since they may be a move they count as one: a walk stops, and a running
  bot drops its route and plays where the character ends up.
- **One line at a time**: a typed line goes only at a prompt with nothing in flight and no
  re-sync command waiting for its answer, so it never interleaves with the bot's exchange;
  several typed lines go one per prompt, in order. When the game has answered the last line
  sent with a prompt and then shows whole lines with no prompt after them (a party member's
  `frontrank`, someone arriving), a typed line goes once it has been quiet 300 ms (C-101).
  A prompt answers the line even when such lines follow it in the same chunk (C-138).
  Otherwise one that has waited 5 s for a prompt goes anyway (the game showed text, perhaps
  half a line, and no prompt after it). An attack of the bot's that the game takes for speech
  (`You say "bash wizard"`: the monster is not where the character can see it) is refused at
  once, like `You do not see wizard here!`, so the typed lines behind it are not held (C-103).
- **The bot's own commands wait for their echo** (C-139). Another player's line comes with a
  prompt of its own (`Lexi kneels to meditate.`); one that lands after the bot's command went
  but before the game echoed it is not that command's answer. Once the connection has echoed a
  command's line (its text after the prompt, then the newline of its Enter), a prompt answers
  the command in flight only after that echo; with no echo within a second
  (`executor::ECHO_WAIT`), the next prompt answers it as before.
- **A line with no prompt after it** (C-140, C-141). Some lines come with no prompt after
  them: an area spell's repeat that finds the room empty (`Your spell has no effect in this
  room!`), a party member's rank change (`Penny just moved to the front rank in your
  group.`). The game's next prompt came only with its next tick, up to 10 s later, and
  whatever waited for one waited too. Whenever something waits for a prompt (the bot is
  running, an action is queued, such as the party's `par`, or a line was typed), nothing is in
  flight and the last line sent was answered, the brain sends an empty line once the game
  has been quiet half a second after such a line (`session::NUDGE_QUIET`). Resting or
  meditating too: an empty line ends neither (`kb/recovery.md`).
- **Stopped**, the brain arbitrates nothing (`arbitrate` off): the gateway sends lines straight
  to the game, and a typed line pauses nothing (it still stops a walk from the map). A line
  that reaches the brain after its bot stopped, or out of the realm, goes at once. While the
  gateway logs the character off, a typed line is not sent (a warning says so).
- **When the brain goes**, the gateway sends every session's input straight through at once; a
  brain that attaches again says which sessions it arbitrates.
- The plan's "after this fight, `sell sword`" is the same queue with one entry; the UI has no
  control for it yet.

## Stopping, restarting, the gateway going away

- **The gateway stops** (it logs every character off), or a UI logs one off: before each
  log-off it sends `logging_off`. With `bot.log_off` at its default, `hangup`, the brain stops
  the bot at once, attacked or not, and answers `ready_to_leave` without `clean`: the gateway
  drops the line. With `clean`, if the character is under attack (a monster or a player attacked it in this
  room, or its own auto-combat is going on), the brain flees first, whatever the bot was doing
  and whatever the HP, since every attack cancels the exit (`kb/recovery.md`): "Logging off
  under attack: fleeing first", the same hops as Flee, to a room where nothing follows (or
  cornered: `break`). Then, and at once when it was not attacked, it stops that character's bot
  ("Stopped: the gateway is logging off"), stops a walk after the move in flight, sends nothing
  more to it (no re-sync either) and answers `ready_to_leave` with `clean`. The gateway waits 30 s for that
  answer at most. The brain stays attached while the gateway logs off (the retried `x`s come as
  `sent`), then the gateway closes the connection.
- **Ctrl-C or SIGTERM** closes the WebSocket and exits. Nothing is sent to the game; the
  characters stay where they are. The UIs see `brain_state false`.
- **Starting it again** attaches afresh: catch-up, a whole snapshot, a re-sync for every
  session in the realm. The UIs see `brain_state true`. A bot the store has running or paused
  is put back as it was, with its home and loop, once the catch-up is done ("Restarts",
  below).
- **A second brain** is refused by the gateway (`a brain is already attached`) and exits
  non-zero with that reason, as it does for a wrong token or another protocol version.
- **The gateway goes away**: the brain retries with the web UI's backoff (half a second,
  doubling up to ten) and, when it is back, catches up from the last `seq` it saw (those
  chunks' events do go out: they are new to the UIs) and sends a whole snapshot. It re-syncs
  only a session whose realm state was lost meanwhile: one not in the realm any more, one
  that left and came back, or one whose output went by unseen.

## Settings

The values the bot used to have as constants are settings (`wayfarer-settings`,
`docs/plan/04-settings.md`, "Status"). They come from files in the data directory (beside
`wayfarer.toml`), each holding only what differs from the layer below it. **Starter files**: when
a session's settings are first read the brain writes `settings.toml` and
`characters/<id>.toml` if they are not there: every setting with its help and default, all
commented out, so the file changes nothing until a line is uncommented. `wayfarer settings
--write [--character ID] [--server HOST:PORT] [--force]` writes one by hand (an existing file is
kept unless `--force`).

**Saved changes apply by themselves.** Every 3 s the brain looks at the modification time and
size of each character's files; when one changed it reads them again and puts them in force
without a restart or a pause of the bot: the flee line and the search limit at once, the rest at
the bot's next decision (an action in flight finishes as it was sent). The tile says what
changed (`Settings reloaded: health.flee_below_hp 25 → 30, spells.heal "auto" → "off"`). A file
that is not valid (a bad word, a number out of range) changes nothing: the earlier settings stay
and a warning says why (`Settings changed but not used, the earlier settings stay: ...`); mend
the file and it is read again. The first look after a session starts only notes the files, and
a settings change by the character's class (below) still applies when the class is known.

| Layer, least specific first | File |
|---|---|
| The default | built in |
| The class and style presets | the HP lines of the character's class, moved by `bot.style` (below) |
| My defaults, all characters | `settings.toml` |
| This server | `servers/<host>_<port>.toml` (`servers/127.0.0.1_2323.toml` for `127.0.0.1:2323`) |
| This character | `characters/<character id>.toml` (the id in `wayfarer.toml`) |

A missing file is an empty layer. `settings.toml` is checked when the brain starts, and a bad one
stops it, saying what is wrong (an unknown key, a number out of its range, a word that is not
one of the options, the HP lines out of order). A server's or a character's file is read when
that session is first seen; if it is not valid, that session runs on the defaults and its tile
shows "Settings not used, the defaults apply: ..." with the file and the reason. A change to a
file needs a restart of the brain (the bot resumes). `wayfarer settings [--character ID]
[--server HOST:PORT]` prints the files read and every setting with its value, the layer it
came from and its label, and checks the files.

```toml
# characters/thorgrim.toml
[bot]
style = "bold"
[health]
rest_until_hp = 92
```

| Key | Default | Range | What |
|---|---|---|---|
| `bot.style` | `"balanced"` | careful, balanced, bold | How far to move the three HP lines (flee below / rest below / rest until) from the class's: Careful adds 5 / 10 / 5, Bold takes them off, Balanced leaves them. A line set in a file beats the preset |
| `health.flee_below_hp` | 25 | 0–90 | Flee takes control below this per cent of the maximum HP |
| `health.flee_rooms` | 6 | 1–30 | Rooms Flee runs through while a monster keeps following, before the character turns and fights |
| `health.rest_below_hp` | 60 | 10–99 | Recover takes control below this per cent |
| `health.rest_until_hp` | 85 | 20–100 | Recover rests until this per cent |
| `health.hangup` | on | on, off | Hang up when nearly dead (below): drop the connection when the bot is running, HP is under the line and something is hitting the character. Turn it off on a server that punishes a hang-up in the realm |
| `health.hangup_below_hp` | 10 | 1–30 | The per cent of the maximum HP under which it hangs up. Keep it under the flee line, so fleeing is tried first |
| `movement.search_limit` | 300 | 1–1000 | Searches for a hidden exit before the walker gives it up |
| `bot.passed_by_minutes` | 5 | 1–120 | How long a loop stop the bot passed by is left alone |
| `bot.leg_tries` | 3 | 1–10 | Walks to one loop stop that end elsewhere before it is passed by |
| `bot.give_ups` | 3 | 1–20 | Stops passed by in a row before the bot checks where it is with a `look` |
| `bot.stop_quiet_seconds` | 20 | 5–120 | Quiet time that clears a stop where only monsters it will not attack are left |

**Class presets.** The HP lines (flee below / rest below / rest until) start from the
character's class, which the status screen names, so a class that needs a bigger cushion leaves
earlier. Until the first `st` the class is not known and a Fighter's lines apply; when it is,
the settings are resolved again, the flee line and the search limit take effect at once and the
tile says so ("Settings for a Mage: flee below 45%, rest below 70% to 90%"). Fixed settings
(a test's) are not moved by the class.

| Kind | Classes | Balanced lines | Careful | Bold |
|---|---|---|---|---|
| Fighter | Warrior, Witchunter, Paladin, Ranger, Cleric | 25 / 60 / 85 | 30 / 70 / 90 | 20 / 50 / 80 |
| Skirmisher | Ninja, Thief, Mystic, Warlock, Missionary, Gypsy, Bard | 35 / 65 / 85 | 40 / 75 / 90 | 30 / 55 / 80 |
| Caster | Mage, Priest, Druid | 45 / 70 / 90 | 50 / 80 / 95 | 40 / 60 / 85 |

The gaps between the kinds are an inference from the plan ("flee below 30 melee, 50 casters"),
not measured; the defaults (a Fighter's) are John's. `wayfarer settings --class Mage` shows a
class's lines before the character exists.

The HP lines must run flee below < rest below <= rest until. `wayfarer brain --flee-below` (a
test knob) overrides the flee line whatever the files say.

## What it keeps

The character itself is rebuilt from the gateway's history and a re-sync. What the game cannot
tell it is kept in the **store**, `store.sqlite` beside `wayfarer.toml` (`--store` to put it
elsewhere): SQLite, one file, written as things change. It holds nothing the logs do not
already show. A missing store is made; one that cannot be read (not SQLite, damaged, tables
missing) is moved to `store.sqlite.corrupt` and made afresh, with a warning in the log; one
written by a newer wayfarer is left alone and the brain runs without a store (and so resumes
nothing after a restart).

| Table | What |
|---|---|
| `bot_state` | Per session: the bot's state (`stopped`, `running`, `paused`), its home room, the loop it runs (`loop_id`, the stops as they were when it started, the stop it is at, the stops to skip; Task mode fills these), why it is paused, when it was saved, and the state it goes back to at the next entry into the realm (`on_entry`, schema version 16, C-107) |
| `monster_rules` | Per session: the monster rules the session learned and the player set, each with its pattern, rule, source and when it was made (schema version 2) |
| `boss_kills` | Per session and boss: when the character last killed it (schema version 3), for "should be up" |
| `custom_loops` | The loops the player made: id, name, the stops in order, the loop it was made from (schema version 4) |
| `runs` | Per session: each run, from Start to Stop or a death, and its loop |
| `events` | Per run: kills (the monster and the exp it gave), exp gained with no kill, deaths, flees, rests and level-ups, each with the time and the room |
| `samples` | Per run: the character's exp and HP, once a minute |
| `rule_sets` | Per server (as the gateway names it): the rules it was last found to play (`1.11p` or `1.20`), why, and when (schema version 10; "Rule sets") |

### Restarts

The bot's state is saved on every change: start, stop, pause, resume, its home found, a loop
stop reached. A brain that starts (the watcher, a crash, `scripts/dev/brain.sh`) reads it for
each session as it first sees it and, once that session's catch-up is done:

- **running** or **paused**: puts the bot back in that state with its home and loop, narrating
  "Resumed: fighting in Newhaven, Arena (brain restarted)", "Resumed paused (asked to pause):
  ..." or "Resumed: running loop Newhaven at stop 2/3 (brain restarted)"; the attach's re-sync
  goes first, then a running bot decides as usual. Its run goes on (the same row: the run's
  wall time includes the restart).
- **stopped**: nothing; the bot stays stopped.
- A session **not in the realm**: not resumed ("Not resuming the bot: the character is not in
  the realm; it goes back on at the next entry"); the bot is saved stopped and its run ends,
  and it goes back on at the next entry as one the realm took off does (C-107).

A generated loop's id resolves against the character's level, so after a level-up it may make
another loop or none. The stored stops win: the narration then names the loop by its id, with a
warning that the id no longer makes the stored stops.

### Statistics

A run starts at Start and ends at Stop, a death, the session leaving the realm or the gateway
logging it off; pauses and brain restarts are inside it. While a run is open the brain records
what the game shows (not the catch-up's history, which a brain before it saw): a monster's
death text is a kill, the `You gain N experience.` after it its exp; `You have been killed!` a
death; `rest` starting a rest; the level going up a level-up; each flee a flee (the HP per
cent it started at, the first attacker, the room it left), a flee before a log-off included,
counted before the log-off ends the run; the coins the bot's stash hid, as the game confirmed
them ("You hid 76 gold crowns."), with the stash's room (C-097; a hide the player types is not
counted). `stats` sums them by room as `stashed`.
Every minute it samples the character's exp and HP. Times come from the brain's clock, so a
replay can run on a throwaway store and its recorded clock.

The snapshot's `run` has the current run's numbers, recomputed on each event and sample:
`exp_per_hour` is the exp gained over the wall time since Start (a minute at least, so a first
kill is not thousands an hour), not since the last kill. `stats_request` answers with the last
ten runs and the newest one's samples ([protocol.md](protocol.md)); the web UI's stats tab
shows them ([web-ui.md](web-ui.md) "The stats"). `stats_reset` zeroes the combat numbers
(below), and ends the current run and starts another at once with its numbers at zero (the old
run stays in the list, its loop carried over): the way to measure a stretch of play without
stopping the bot. With no run it zeroes the combat numbers alone, and the notice says so.
`only: "run"` resets the run and keeps the combat numbers ("Reset: no run to reset" with
none), `only: "combat"` zeroes the combat numbers and lets the run go on: the stats tab's two
**reset** buttons.

### Where the time goes

Each run also keeps where its time went, so the player can see how efficiently the bot plays.
After every message and timer the session says what the character is doing, and the time
since it last said goes to what it was doing then: **fighting** (Fight has control, or the
character is in combat), **fleeing**, **resting** (resting, or Recover waiting to rest or
healing), **walking** (the walker moving it: a loop's legs, a Go to, the walk to a rest and
back), **upkeep** (looting, casting a blessing, sneaking), **waiting** (the bot running with
nothing to do: no monster here, or holding for the party), **paused**, and **away** (out of
the realm or the connection down while the run is open). A follower the game moves after its
leader is waiting by this count: its own walker is not moving it. Time the brain was not
running is counted nowhere, so the parts can add up to less than the run's wall time.

It is kept with the run in the store (`run_time`, as JSON), saved every 30 s while it changes,
when the run ends and when the session goes; a restarted brain goes on counting the open run.
The run's reset (and Stop) starts a new count. `stats` carries it as `time`.

### Combat statistics

C-050, in the shape of MegaMud's Combat tab. Every one of the character's own attack lines
counts, whether the bot or the player is driving (a party member's blows count on its own
numbers): `You smack rat for 9 damage!` a hit, with `critically` a crit, with `surprise` a
backstab (one that also crits counts as a backstab, and among the backstab crits); `You swing
at rat!` a miss, `… who dodges your attack!` a miss the target dodged; `… glances off its
armour` a glance (landed, no damage); a cast with damage a cast, and `cast_fail` or
`cast_resisted` in a fight (the character's auto-combat not quiet, or engaged) a cast that
missed. A `bs` or `backstab` line sent, the bot's or typed, is a backstab try. Accuracy is
landed (hit, crit, backstab, glance) of swings; the crit rate is crits (backstabs that crit
among them) of landed. A **round** is the character's own attack lines within 2.5 s of the
first (half the game's 5 s round; one round's lines arrive together): its damage, blows and
spells, is one round's, 0 for a round of misses. Kills, flees and the lowest HP and mana seen
are counted too.

On a Quicksilver 1.20 server (C-065, `docs/kb/quicksilver-1.20.md` "Lines") there is more:

- **Openings**: a Thief's `You find an opening and slash rat for 31 damage!` after a normal hit.
  Its damage counts in the round, but it is no blow: not a swing, a hit or a crit. Its share is
  of normal hits (hits and crits), which it follows.
- **Weaves**: a hybrid's `You weave meteor swarm into rat for 75 damage!` after a normal hit,
  spell damage, `for 0 damage!` included (a landed weave resistance zeroed). `… but it is
  resisted!` is one resisted weave, no damage, never a miss or a failed cast. Its share is of
  normal hits too.
- **Spell kills**: a kill whose last own line was a spell, a cast or a weave.
- **Intercepts**: `You intercept the orc's attack on Mirelle!`, a blow taken for the ward the
  character guards. The monster's hit or miss line after it names the guard; the ward's own
  numbers never see it.
- **Never woven into**: a monster the character has hit 10 times or more with normal blows and
  never woven into, once it has woven into something else, is listed: a weave never picks a
  spell the target is immune to, so the monster likely is. Nothing acts on the list yet.
- **The round goes on after a stab**: the blows after a `surprise` line in the same round are
  normal hits and crits.
- Fight's stalemate counts an opening or a weave that did damage as damage dealt.
- Another player's openings and weaves count on that player's own numbers, if wayfarer plays it.

**By attack** (C-123): each attack's tries and how they came out, the swing, the backstab and
each attack spell by name. A blow that did damage says whether it was a backstab (`surprise`);
a miss or a glance does not, so it is the backstab's when a `bs` sent in the last 10 s is still
waiting for its first blow (the game strikes the stab first in its round). A plain hit while a
`bs` waits means the stab became a plain attack (the monster was already fighting): a swing,
and the `bs` no longer waits. A cast with damage is a hit of its spell; `cast_fail` in a fight a
miss of the spell it names, when the `spells` screen lists that spell as an attack (a heal's or
a blessing's failure is not); `cast_resisted`, which names no spell, a miss of the attack spell
sent in the last 10 s (`a spell` when none). Each spell's mana is the `spells` screen's: every
hit costs it and every miss half of it, rounded down (the game's price of a failed or resisted
cast, `kb/spells.md`), and its damage per mana is the hits' damage over that. Every value of
the round's damage, of every hit's damage and of each attack's hits is counted too, for
histograms.

**Whose strike, chains, weapons' spells, shields and elements** (C-159,
`docs/plan/12-combat-numbers.md`, `docs/kb/spells.md` "Damage lines a client must
attribute"). Many spells' caster's line names nobody and is, letter for letter, the room's
line (`Forked lightning streaks out and fries orc for 31 damage!`): the parser reads it as a
strike that lists every spell printing it, and the numbers settle whose it was from the lines
before. A strike is the character's when, since the last line of somebody else's act (a
monster's blow or spell on anyone, another player's blow, cast or spell's start, a party
member's opening or weave) and within the round (2.5 s), the character has had one of:

- its own starting line of one of the strike's spells (`You raise your hands and utter a word
  of power!`); the start counts only for a spell on its `spells` screen (with no screen yet, a
  class spell of the pack), so a monster's or an item's start, or a druid's in the room, is
  somebody else's act; for a spell with no starting line, its own `cast` of it in the last
  10 s;
- its own hit while it wields a weapon whose on-hit spell (Auto Use 114, then One Time Cast 43)
  is one of them;
- a strike already taken as its own whose spell chains (ability 151) to one of them;
- for a strike whose text is also a damage shield's (`%s is scorched for %d damage!` is
  sunsword's and a shield's), a blow that landed on it on the line just before (or its
  shield's answer to that blow): that is its shield answering. Any other line in between,
  even another's blow, ends it; a prompt does not.

The chain is tried first, then the start (of two spells that fit, the one on the screen), then
the weapon, then the shield. Otherwise the strike is not the character's and changes none of
its numbers; it is somebody else's act in turn. A party member of ours counts its own strikes
on its own session's numbers; nothing moves between sessions.

- **A cast and its lines.** A spell's row counts `casts` (the uses that did damage, its `hits`)
  and `lines` (its damage lines). A plain spell's every line is a cast (meteor swarm four times
  a round is four). A chain's first spell is the cast; the strikes of the spells it chains to
  are lines of that cast, in the starter's row with their own elements, never rows of their
  own: elemental fury a round is one cast, a line per link in the order stone, lightning, fire,
  ice, each after a prompt of its own, and fewer when the monster dies first (the remaining
  links neither print nor cost). Mana is the screen's (else the record's) per cast, and each
  link's record cost per link line: fury's 5 a line. A failed fury ("You attempt to cast
  elemental fury, but fail.") is a miss of the row with half its mana and no lines; the game
  may try again in the same round, and a landed try is a cast as any other.
- **Sources.** A weapon's spell is a `proc` row, `<weapon>: <spell>`: no mana, no tries beyond
  its lines, and not in the `cast` damage row (its kill is a spell kill all the same). A
  damage shield's line (`The collar spikes stab orc for 9 damage!`, or a shared text as above)
  is a `shield` row when it comes straight after a blow that landed on the character, as
  above; its kill is no spell kill. Most shields print the same text to their owner and the
  room, so the line anywhere else is a party member's shield and counts nothing.
- **Element.** Each own spell line's damage is kept by its spell's element, on its row, on the
  monster it hit, and in the character's total (none, 4, is not sent).
- **Area.** An area cast is one cast and one line with the amount seen; the row also keeps the
  monsters in the room at each cast (the session's presence), so the page can show an "about"
  figure that no total includes.
- **Taken.** A monster's spell on the character with an amount (`A tower of flame engulfs you
  for 14 damage!`) is damage taken: in `taken` apart from the blows, by element (its spell's,
  or that of every spell printing the text when they agree), and from the caster it names or
  else the monster the character fought or was hit by last, if the character struck it in the
  last 60 s (as a death's); otherwise from no monster, in `taken` alone.
- Fight counts an area spell's casts (its limit, C-105) from the same attribution: the casts
  of the area spell the numbers took as the character's; a strike of the attack spell counts
  towards a spell fight's casts too.
- A pack without spell records counts no strike, as before, and says so once. A tally saved
  before loads as it was: the new fields start empty.

**Blows taken and each monster** (C-124): every monster blow at the character counts as a hit
(with its damage), a miss, a dodge, or deflected (the armour took it all: the monster's
defence text, `ATK_NODAMAGE`, LJNCOMBT.C:3738). Each kind of monster the character fights is
counted by its name without adjectives (the monsters' list finds `small salamander` as
`salamander`): the character's damage to it, the rounds with a blow or cast at it, its blows at
the character and their damage, its deaths, and the exp after them. A death text names every
monster it belongs to; the death is the character's fight's when one of them is a monster it
struck in the last 60 s, and the exp line within 5 s after goes to that monster. A death of a
monster it never struck is no kill of its own (the total kills count every death, as before).

The numbers are kept per session in the store (`combat_stats`, as JSON), saved within 5 s of
a change and when the session goes, so a brain restart loses a few seconds at most (and a
round still going). Stop, Start, a death, a level-up and restarts leave them; only
`stats_reset` zeroes them (not with `only: "run"`). `stats` carries them as `combat`.

**Windows** (C-125): before the numbers change, when the last were kept ten minutes ago or more,
the brain keeps them as they stand (`combat_snapshots` in the store, for 25 hours), at the time
they last changed: they stood so since then, so a quiet hour before a fight leaves the hour's
start findable. `combat_detail_request` with `window` `hour` or `day` answers the numbers now
less those kept at or before the window's start (or the oldest kept after it, the window then
shorter); counts and sums are exact, the smallest and largest damage exact where there is a
histogram. A reset forgets the kept numbers, and a window reaching back past it is the numbers
since the reset. With the answer go the histograms of the round, every hit, the blows taken and
each attack.

### The fights record

C-160 (`docs/plan/12-combat-numbers.md` "Fights, and units"): many fights end in a single
round, so the Damage view counts in rounds and fights, and the brain keeps a row for every
fight each character was in, whoever drove it.

- **A fight** starts at the character's `*Combat Engaged*`, a monster's blow at it (hit or
  miss), or its own first attack line, and ends when the room has nothing left to fight
  (`cleared`: a death leaves none of the monsters the bot would go for, or any attacker, in
  the room as the session sees it), when the character flees (`fled`), is killed (`died`), or
  goes to another room or out of the realm (`left`). A fight with no line of the character's
  and no blow at it for 15 s (three rounds) is over too: cleared with nothing left to fight,
  else left (the character stopped fighting what is still there). One where nothing happened
  (engaged, then gone) is not kept.
- **Its row**: the run it was in (none with the bot stopped), when it started and ended, the
  room, what it held (each name without adjectives, the most of it seen at once: `3 magma
  worm`), its rounds (the character's lines and the blows at it, a new round 2.5 s after the
  round's first, as the combat numbers' round), the character's damage and lines by source
  (the C-159 kinds: `swing`, `backstab`, each spell by name, a weapon's spell, `shield`, and
  `opening` and `weave` on 1.20), the damage taken (blows and monsters' spells), the deaths
  and the exp within 5 s of them, how it ended and the character's HP then, and who opened it:
  the source of the character's first line and that source's lines in its round (`2` swings,
  elemental fury `×2`).
- **Overkill**: at each death, the character's damage to that monster since the last death of
  its name (its lines that named it) and its last line on it. The overkill is the damage beyond
  the monster's hit points, where the pack's records of its name agree on them and those lines
  add up: they reach the hit points and did not before the last line. Otherwise nothing is
  recorded for that death, not zero. A line that names nobody (an area spell's) leaves every
  monster in the room then unknown, since what each took is not printed; so does a line on a
  monster while more than one of its name is here, since which of them took it is unknown. Hit points in the pack
  are a monster's maximum: one that regenerated or was hurt before the fight (by a player not
  of ours, say) makes the overkill wrong by that much.
- **A party's fights** are the members' rows joined: rows of different members that started
  in the same room within a round (5 s) of the first are one fight. Its damage and taken are
  the members' summed, its rounds the most, its kills the most any member saw, its exp
  summed. Who opened it is the member whose first line came first. The overkill of each death
  comes from every member's damage to that monster summed (the deaths matched by name and
  order), the killing line the last struck; a monster also hurt by a player who is not one of
  ours makes it unknown or wrong, as above. A member that died or fled says how it ended
  (`who`), else cleared if any member cleared it.
- **Kept** in the store (`fights`, a row per fight and character, the record as JSON),
  written when the fight is over (after the 5 s its exp may take), not per round. Nothing
  prunes the table yet: the store's `delete_run` takes a run's fights with it, but no UI
  calls it, and fights kept with no run cannot be deleted that way. Without a store the last
  5000 are kept in memory. A fight still going when the brain stops is not kept.
- **Asked for**: `fights_request {session, party?, since?}` ([protocol.md](protocol.md))
  answers `fights` over the fights that started at or after `since`: the four bins of rounds
  (1, 2, 3 to 5, 6 and more), the one-round fights grouped by what the room held (each name's
  count binned 1, 2, 3–4, 5–8, more, the group showing the counts seen: `3–4 magma worm`) with
  the times, the damage and exp per fight, the damage per kill, the overkill as a share of the
  damage and the commonest opener, and the longer fights as rows, newest first, 200 at most.
  The fight going on comes as `under_way`, its numbers so far, counted in none of the rest.
  Where the time goes is the run's `time` in `stats`, as it is.
- **For the Damage view** (C-172) the answer also carries the round's length (`round_ms`,
  5000), the rounds of the fights over (each party fight once), each member's damage, damage
  taken and sources summed over them (`totals`), the newest fight over (`last`), the fights by
  the minute they started in with each member's damage (`minutes`; over a span longer than
  120 minutes, by steps of as many minutes as keep it to 120 entries, `minute_step`, the
  chart's limit, so a run's poll every 15 s stays small), and the marks between
  them (`marks`): a fight in another area than the one before it (the area is a room's name
  up to its first comma, as on the map), a member that fled or died.
- **Area lines.** A line of an area spell (one whose record hits the room) shows the first
  monster's amount only. The row keeps, per source, how many of its lines were an area
  spell's, their damage, and their damage counted once for each monster the room held at the
  cast (as `area_seen` in the combat numbers); the answer's `about` for that source is its
  damage with the unseen part estimated so, marked as an estimate and never in a total.

## Errands

An errand is a one-shot job the player starts from the `[▼]` menu on a tile
([web-ui.md](web-ui.md)): `bot_control` `pick_up_all`, `equip_all` and `cancel_errand`. It runs one
at a time, in the realm. Like the bot it sends a command only when nothing is in flight and the game
is at a prompt, and the snapshot's `errand` carries its narration (`Pick up: get torch`).

- **With the bot stopped or paused** the player is playing: anything attacking the character ends
  the errand with a warning ("Pick up stopped: something is attacking"). Flee and Fight do not
  apply.
- **With the bot running** (C-079) the errand runs beside it. Starting it drops the bot's loop or
  Go to ("Stopped loop Wooden Passage: playing here"; a walk of the bot's stops after the move in
  flight), and the bot keeps running where the character is. The bot comes first: while something
  attacks, the errand sends nothing and the bot fights (and rests, and flees, as always); a walk
  of the errand's stops for the fight and is walked again after it. Where an errand's walk ends,
  the bot plays from (as after a move by hand). Starting the bot while an errand runs is allowed
  too, and the errand goes on.

- **Pick up all** sends `look`, then `get N <coin>` for each coin on the floor, runic down to
  copper (copper too, unlike the bot's loot, but under the same `cash.max_encumbrance` load
  limit), then `get <item>` once for each copy of each thing lying there (ten at most). "You
  cannot carry that much!" ends the pickups: the rest are left and the summary says so ("Pick
  up done: 5 gold, torch; left: anvil (the load is too much)").
- **Equip all** sends `i`, then `wear <item>` for each carried item that is not already worn or
  held, leaving torches, lanterns, scrolls, potions, elixirs, flasks, keys and bread alone. A
  `wear` the game refuses ("may not be worn", "no more room") is tried as `wield <item>` when no
  weapon is readied, and only for the first; a taken slot is never emptied. "Equip done: wearing
  padded vest, holding short sword; left: iron helm".

### Training and recovering the death pile

Two errands go somewhere first (`trip.rs`), walking with the player's walker; one that cannot get
there says so and stops ("Train stopped: could not get to Training Room").

- **Train** (`bot_control` `train`): the trainer is a shop of type Training whose `trainclass` is
  0 (any) or the character's class and whose `minlevel..maxlevel` holds the character's *next*
  level (`kb/progression.md` "Training"), the cheapest by its markup, then the nearest by route:
  the universal Training Room (no markup) for levels 1 to 10 over a class trainer's 4x, the
  "Super <class>" trainer at 11, then the High Level and city trainers. The sysop's is left out. It
  sends `train` there until the trainer will not ("not enough experience for the next level", "not
  enough money", "this trainer does not teach the next level", ...), at most 20 levels, and says
  what it paid ("Train done: 2 levels, paid 6 gold; stopped: not enough experience for the next
  level. At Training Room: train stats here when ready"). **The character stays in the trainer's
  room**: the bot never `train stats`, the guard refuses it, so the player spends the character
  points there.
- **Recover death pile** (`bot_control` `recover_pile`): walks to the room of the character's last
  death (the recent places, kept whether or not a run was going), then runs Pick up all and Equip
  all there ("Pick up done: ...; Equip done: ..."). With no death on record it says so. On a
  Quicksilver 1.20 server (1.20.7) a death leaves a corpse, not a pile: `Kasimir's corpse` at the
  end of the room's item line, which `get` cannot take, so the trip runs **Loot** first: one
  `loot`, which takes the character's own corpse (else the oldest there), everything that fits;
  what is too heavy falls to the floor for the Pick up all after ("Loot done: took 3 gold
  crowns, quarterstaff; too heavy, on the floor: platemail armour"; "Loot done: no corpse
  here"). The room's corpses are kept apart from its items (`RoomItems.corpses`): Pick up all
  never sends `get` for one.

An errand in progress is asked again every half second even when the game says nothing, so a walk
or a re-sync that ends quietly does not leave it waiting.

## Sysop goto

`sys_goto {session, town}` (C-080; the Parties panel's **sysop goto** list, or **Sysop goto ▸** in a
tile's `[▼]` menu) teleports with `sysop goto <town>` to one of the five towns of
`kb/navigation.md` "SYSOP GOTO" (`newhaven`, `silvermere`, `rhudaur`, `khazarad`, `lostcity`); by
policy never a room number. It needs a sysop account; without one the game says the line instead,
and the re-sync below puts the position right.

- **The whole party goes**: when the character is in a party, every member, leader and followers,
  teleports; out of one, the character alone.
- **Each member** drops its errand (cancelled) and its loop or Go to (a running bot keeps running,
  as after ■), stops any walk after the move in flight, and waits out a fight ("Sysop goto Rhudaur:
  after the fight": the game refuses the command in combat). Then, before the bot's next action,
  it sends `sysop goto <town>`.
- **Landing**: the game shows no room, only the prompt, so the brain takes the town's room as where
  the character is ("Sysop goto: in Rhudaur, Massive Doors"), a running bot plays there from now
  on, and a re-sync checks it with a `look`. With every member's position in the same room, a
  follower never sets off to walk back to a leader it believes is far away; the party forms up
  again where they land (the game breaks the follows).
- Typing `sysop goto` (or `sys goto`) into the tiles or the party's send box is not this: the brain
  does not know where the character went until it sees a room, so followers may try to walk to the
  leader from where they were.

### Recovering a character nearly killed

`recover_to` (C-093; the tile's **[connect] ▾ → Connect and recover in Silvermere**): for a
character the bot hung up at low HP, with monsters likely still in the room it left. A plain
connect would start the bot (`bot.start_on_logon`), which would see its HP under the hang-up line
and something hitting it, and hang up again at once. Instead the brain asks the gateway to
connect, stops the bot if it runs, and on entering the realm leaves it stopped (a stopped bot
never hangs up) and sends `sysop goto <town>` at the first prompt, ahead of the re-sync and
without waiting for a fight to end: the game refuses it under attack (`kb/navigation.md`
"SYSOP GOTO"), and right after logon nothing has attacked yet. Silvermere lands in the Temple,
Halls of the Dead, with a healer. Already in the realm, it stops the bot and goes at once. The
character alone, not its party.

## Buying spells

`spell_plan_request` is answered with a `spell_plan`: the spells the character's class could learn
that it does not know, each at its best shop, and what they would cost. It only reads: nothing
is bought or walked (the errand that does comes after the plan). On a Quicksilver 1.20 server it
plans with 1.20's spells and also offers the regen line's scrolls at their shops and prices
(a Paladin or a Ranger gets none; a scroll a shop has sold out of is left with "not sold here
now", and the errand goes on).

- **Where the spells are**: a scroll is an item of type 9 with ability 42 ("Link to Spell"),
  whose value is the spell's number (`kb/spells.md` "Learning"). A shop sells it when the slot's
  `maxqty` is above 0 (a 0 slot only resells what players sold). The pack's scrolls are read
  once, with each shop's room (`wayfarer_world::spellshop`).
- **What a class can learn**: the spell's magery is the class's, its magery level is at most the
  class's, and its level is at most the character's. Those above the character's level are listed
  after, marked "needs level N". Alignment is not checked.
- **What it lacks**: not in the `spells` screen's rows (the re-sync reads them): the plan waits
  for the class and the spellbook ("spell plan: the spellbook is not known yet").
- **The best shop** for a spell: the cheapest it can be reached at, then the nearest by route
  from the believed room; a shop with no way there is listed with no steps. A shop behind an exit
  whose item a shop sells (the Bard Song Store, up the Homely Hearth's ticket stairs) counts as
  reachable, in steps as if the item were held: the walk buys it on the way ("Walking").
- **Prices** are in copper: the item's cost in its currency, plus the shop's markup, then the
  Charm discount (`kb/economy.md` "Prices"; a Charm not known counts as 50). `cash` is the coins
  carried, in copper (the bank is not counted: its balance is read at the bank).
- **Affordable**: the usable spells in price order, each marked while the cash still covers it
  with the cheaper ones before it ("buy what the money covers").

**The shopping errand** (`bot_control` `buy_spells`, the plan's **buy spells** button) does it, with
the bot stopped, paused or running beside it like the other errands ("Errands"), and `cancel_errand`
ends it:

1. Scrolls at a shop with no way there are left at once ("song of lore (no way to Bard Song
   Store)"), with no walk, and don't count towards the bank.
2. When the cash on hand is less than all the reachable usable scrolls cost, it walks to the **Bank of
   Godfrey in Silvermere** (the room of that name; never another bank, John 2026-10-22), sends
   `bankbook`, reads the `On deposit:` line, and `withdraw`s the most the balance and the need
   allow. A bank it cannot reach, or an empty balance, is noted and the shopping goes on with the
   cash on hand.
3. It picks the scrolls the cash now covers, the cheapest first ("if there is not enough cash, buy
   what we can"; the others are listed as left with their price), groups them by shop and walks to
   each shop, the nearest first, with the player's walker.
4. In a shop it sends `buy <scroll>` and, on "You just bought ...", `read <scroll>`: "You read ...
   and learn the spell ..." counts it learned. A refusal (cannot afford, not sold now, unknown),
   "you already know this scroll" and an unreadable scroll are noted, not retried. A shop it cannot
   reach is left and the next goes on.
5. It says what it did: "Spells done: learned illuminate (spent 4 gold 1 silver 6 copper); left:
   mend (8 gold)". Something attacking, or the bot starting, ends it ("Spells stopped: something is
   attacking"), keeping what was bought.

## Gear plan

`gear_plan_request` is answered with a `gear_plan` (card C-059; the planner panel is C-060): every
weapon the character's class and race could ever use, and the rest greyed with their reasons,
each scored for a plain attack, a bash and a smash against a set of monsters. It only reads:
nothing is bought or walked, and the brain sends a plan only when asked. Solo play only.

On a Quicksilver 1.20 server (C-069, "Rule sets"; `docs/kb/quicksilver-1.20.md` "Models") the
blows are scored with 1.20's rules: the class's `class_melee_pct` at the character's level on the
min and max damage of every move (a Witchunter 114%, a Ranger 60%, a Ninja 77% up to 40 rising to
96% at 60), and a crit counting a third past 50 instead of 40. The plan's notes say so ("Quicksilver
1.20 rules: Witchunter blows at 114% of their range, crits count a third past 50; openings and
weaves not counted"): a Thief's openings and a hybrid's weaves need the stealth, the backstab
bonus and the spells, which the plan does not have, so they are left out of the scores. The
numbers and formulas are `wayfarer_world::balance`, from `crates/wayfarer-world/data/quicksilver-1.20/`
(`balance.toml`, `class.toml`). The party's rest estimates on 1.20 add the race's regeneration
(a Human +15% healing and mana, a Dwarf +15% healing, an Elf +15% mana, a Gaunt One +25% mana).

- **The numbers** are the combat model's (`wayfarer_world::combat`, `crates/wayfarer-world`
  README "The combat model"): per weapon, move and monster a `Fight`, then averaged over the set
  with each monster weighted by how many of the set's rooms spawn it (a set of names weighs each
  1). A row's `moves` carry, for each move, a blow's energy, the blows in rounds 1 to 3, the hit and
  crit chances, the damage expected in round 1, the chance of a kill by round 1 and by round 2,
  and the expected rounds to the kill (at most 20 counted; `rounds_capped` when a fight may well
  run longer). The best move of a row has the fewest expected rounds (ties to the higher round-1
  kill chance), and the row whose best move is best of all is marked `best`, among the weapons
  that can be had: one with no source (a monster's own weapon it never drops, like the marble
  archer's bow of silver) is scored but never `best`. `gear_detail_request`
  gives one weapon's numbers per monster, with the blows of 8 rounds.
- **The weapons** are the gear catalogue's (`wayfarer_world::gear`): who may use each (now, later
  for a level or an alignment, never and why) and where it comes from (shops with the price for
  the character's Charm and the steps from the believed room, monsters that drop it, quests,
  rooms it is placed in). The catalogue is built once per class and race (about 0.1 s) and kept
  for the brain's life; the records, the class and race and the buffs offered are read from the
  pack the first time a plan is asked for. `filter` keeps the rows usable `now`, `later`, or
  `all` (the default); never-usable rows are listed but not scored.
- **The character**: class, race, level and stats from the status screen; with none of it yet,
  `missing: ["stats"]` and nothing is scored. A `what_if` (`level`, `str`, `int`, `wil`, `agi`,
  `hea`, `cha`, `load_percent`) replaces any of them, and `inputs` says which values were used
  and where from. The worn items (from the inventory) count, as the game counts them, for
  accuracy and their abilities.
- **The load**: a what-if `load_percent` as it is; else the inventory's encumbrance with the
  readied weapon's weight swapped for each row's weapon, or as it is when no weapon is readied
  or it is not known (`missing: ["load"]` before the first `i`). An off-hand item is not added:
  a what-if load says "with a shield".
- **The monsters**: `{loop}` the stops of a loop (a MegaMud file, a generated or a saved loop's
  id), `{area}` the rooms of a name or of the name and a comma, `{names}` by name. Left out: the
  loop the bot runs, else the area around the believed room (its name up to a comma), else
  `missing: ["monsters"]`. Names that match nothing are in `notes`. Every plan carries `areas`,
  the names an `{area}` may give (those, up to a comma, of the rooms that spawn monsters, worked
  out with the records), for the planner's suggestions (C-060).
- **Buffs** are checkboxes (John, 2026-10-26): `buffs_offered` lists every lasting spell of a
  class's magery (level above 0), cast on the caster, a player or the party, that raises AV
  (abilities 22, 105, 106), Alter Damage (4), Alter Critical (58), Str (46) or Agi (48), or lowers
  Alter Energy Usage (87), with the classes that cast it and what it does ("song of valour: +5
  AV"). A slot whose value is 0 takes the spell's strength at the level it is learned (the middle
  of `minval`..`maxval`, `kb/spells.md`). Two spells of one name that do different things are told
  apart by their classes ("frenzy (Mage)"), and by what they do when the same classes cast both
  ("frenzy (Gypsy/Mage/Warlock: +5 AV, +2 max damage, blows cost 85%)"): every name offered is
  its own, since a ticked buff comes back by name. The ticked ones count as cast; an Anti-Magic
  character's rows carry a note that it resists them some of the time (the roll is not modelled).
- **Smash** is scored only with `smash` set, and only for the classes that may keep it, from the
  level they may (`kb/combat.md`: Warrior 22, Witchunter 20, Paladin 25, Cleric 27, Warlock 27,
  Ranger 22): the planner cannot see whether the character has it.
- **Speed**: a plan for about 180 weapons × 3 moves × 10 monsters takes 40 to 50 ms on 4 cores
  in a test build, the fights shared among a thread per core (the card's limit is 100 ms);
  nothing but the catalogue is cached.

## Sneaking

With *Sneak* on (`movement.sneak`, Movement, off by default; C-048) the bot keeps the
character sneaking. An `Attempting to sneak...` that did not say it failed is only a hope: a
failure the character's perception does not catch prints nothing. A move tells more, about the
move before it: a move made while sneaking, the character's own or its leader's, prints
`Sneaking...` before the game rolls for it, and a failed roll ends the sneak silently. So
`Sneaking...` means the character was still sneaking when the move began (this move may still
have been seen), and a move without it means the sneak had already ended: the move before it
failed, or something else ended it. Only Perfect Stealth makes a move sure. This hangs on the
move itself, not on knowing the room it reached, so it still works where the belief does not
know the room (terse corridors, a maze): before, the check keyed on a change of room, so a
character walking lost believed itself sneaking for ever and stopped trying (C-133; Penny, a
Gypsy, walked a long way unsneaked in the sewers until a teleport put her back on a known room). The bot believes the
character sneaking after an attempt with no failure and after each `Sneaking...`, and stops
believing it on a move without one, the failure the character noticed (`You don't think
you're sneaking.` on the same line), `You are no longer sneaking.`, `You make a sound as you
enter the room!`, a fight, a cast (a blessing's too, C-135), a rest or a death. It never tries to sneak with a monster
in the room (`kb/classes/ninja.md`: the chance falls by one for every other player and monster
there; a fight comes first anyway).

- **Before a move the bot makes itself** (a leader's or a solo character's loop, Recover's
  walks to a quiet room and back; never Flee), it sends `sneak` until an attempt does not say it
  failed, narrated "Sneak: sneaking (attempt 2)". `You may not sneak right now!` is the game
  still counting an attacker, or a monster in the room that could attack (its `can_sneak`),
  which a kill clears within a round or two: it and `You must wait before you may do that!`
  hold the next attempt two seconds, or only until the next room (C-122; before, five seconds,
  and a follower refused right after a kill went five rooms unsneaked behind its leader). A
  walk in progress stops
  when a move shows no `Sneaking...` or the game says the sneak ended, and the bot sneaks again
  before going on; a sneaker's moves are not pipelined, so no move has gone ahead by then. A
  walk that set off unsneaked (a monster in the room, or the wait after `You may not sneak
  right now!`) keeps going through rooms with monsters in them, where an attempt would fail,
  and stops in the first room with none and nothing attacking, narrated "Stopped walking:
  clear to sneak"; the bot sneaks there and walks on (C-135; before, such a walk went
  unsneaked to its end: Penny walked 46 rooms back from a rest after one refusal). A
  failure found by a move counts as a failed attempt. After five failures in a row it moves on
  unsneaked, with a warning, until the next fight.
- **A follower**, which the game moves with its leader, sneaks whenever it is with the party
  and not sneaking, not fighting, not resting and with no monster in the room: after each
  fight (two seconds after a refusal, or in the next room), after a failure it noticed, and
  after a party move that showed no `Sneaking...`.
- **Backstab.** With *Open with a backstab* on (`combat.backstab`, Combat, on by default),
  Fight opens each fight of a sneaker it believes sneaking with `bs <monster>` instead of its
  attack command or attack spell. When it knows the sneak failed (the move showed no
  `Sneaking...`, or the game said so), it opens with the attack command (C-083). Once the
  backstab has struck (hit or missed), it sends the attack command (`bash rat`, `a rat` …) once:
  auto-combat repeats a backstab only while the character is still hidden, so in practice the
  backstab is the opener and the attack command does the rest. Any sneaker may try it: a one-handed weapon made for backstabbing,
  or bare hands, backstabs; any other weapon prints `You cannot backstab with this weapon.` and
  strikes a normal blow, and the fight goes on as any other.
- On the local server the attempt's line (with or without the failure) ends with CR LF and the
  prompt follows once the command delay is over, about half a second to a second later; the
  executor takes the attempt's line as the answer and is done at that prompt.

## Coins and the attack command

**Loot** is a mode between Flee and Recover: when nothing is attacking and the bot is not
engaged, and the last room view (`You notice 12 gold crowns, torch here.`) showed coins of a
kind the settings want, it sends `get <n> <coin>` (`kb/economy.md`: `get` takes one to 99,998)
and the character's coins and load are updated from `You picked up ...` (the next `i` makes
them exact). After a kill Fight looks, and that look is what shows the coins, so they are
picked up straight after the fight, before the bot rests or goes on. Coins seen while walking
between stops are not stopped for: Loot acts only when the bot stands still.

- **Which coins**: `cash.silver`, `cash.gold`, `cash.platinum` and `cash.runic`; platinum and
  runic are on by default, silver and gold off. Copper is never taken.
- **How many**: `cash.max_encumbrance` (`light`, `medium` default, `heavy`) is the heaviest load
  coins may bring the character to, in the game's words for it (Light up to 33%, Medium up to
  66%, Heavy over that). Three coins of a type weigh one unit, each type on its own, so the
  bot takes as many as fit under the limit (`get 59 gold` of 100) and none when none fit, not
  all or nothing. The capacity is the game's own from `i` (`Encumbrance: 650/1200`), and it
  already holds a dwarf's +20% (and any other Alter Encumbrance), so no race rule is needed:
  the same load is a smaller share of a bigger capacity. Without a known load (before the
  first `i`) it takes everything and the game's own limit stands (`You cannot carry that much!`
  ends the tries).
- A `get` that is not answered by `You picked up` is tried twice at most for a room view.
- **The attack command**: `combat.attack_command` is the verb Fight sends before the monster's
  name: `a` (default), `attack`, `bash` (`allout`, `force`), `bs` (`backstab`; the character
  must be sneaking), `kil` (`kill`: killblow) or `pu` (`punch`). The list is the settings' choices,
  and a test checks every one is an attack in the game's command table, so the executor's
  rule (no attack while engaged) covers whichever is chosen. MegaMud's free text allows
  anything its table knows; this list is the attacks silvermere's table has (there is no
  `smash`).

### Collecting items

The player lists items for a character to collect (`set_collect_items`, the settings tab's
**Collect items**, C-102): a name and a count each, kept with the bot's record, in every mode.
Loot takes them before coins: when the last room view showed one on the floor and the
character carries fewer than the count, it sends `get <name>` ("Loot: picking up darkwood ring
(2/4)"), one at a time.

- **What counts**: the items `i` showed it carrying, plus each `You took <item>.` since; the
  ones it wears or holds do not count (spares to hand out). One given away counts until the
  next `i`.
- **Names**: the game's, checked against the items a character can pick up (`gettable`); a
  name that is none is refused with a warning and up to three names holding its words
  ("did you mean darkwood ring?"), and the rest of the list is kept. A count of 0 drops one.
- **Weight**: one more must fit under `cash.max_encumbrance`, by the item's weight; without a
  known load it is taken and the game's own limit stands. `You cannot carry that much!` ends
  the tries, items and coins, for the room view; a `get` not answered is tried twice.
- **Where**: only the room the bot stands in, as with coins: it never walks for an item, and
  items that need a `search` to show are not looked for.

### Stash currency

`cash.stash_on_loop` (Cash, on by default; C-092): each time a loop gets to its **first stop**,
the bot hides the silver, gold and copper it carries there, one `hide <n> <coin>` each
(`kb/economy.md`: a hidden coin is in the room's hidden list, and `get` finds it only after a
search reveals it), then `i` to read its coins again. Platinum and runic are never hidden. The
round's coins collect in that room out of sight, and Loot never takes them back, since no room
view shows them; the player takes them later (`search`, then `get`). It hides only with
nothing to fight there (mode `stash`, below Fight, above Task: "Stash: hiding 7 gold in
Newhaven, Arena (1/2150)": the room's key too, to find the right copy of a look-alike).

- **What is carried now** (C-093): it starts with `i` and hides what that shows, so coins given
  or shared since the last `i` are counted. A coin still carried after its `hide` ("You don't
  have 1859 gold crowns to hide!": the count changed under it) is read again and hidden once
  more. With nothing to hide by the last count, no `i` is sent.
- **Only where it is sure** (C-093): coins hidden in the wrong one of a maze of look-alike rooms
  are lost to the player, so it hides only when the belief is sure it is in the first stop. If
  not, it looks once, and if still not sure it says "Stash: not sure this is …, not hiding" and
  skips this time round.
- **A party**: a leader with it on has each member with it hide its own coins too, once each
  time the leader's loop reaches its first stop, whatever the member's own setting. The
  coordinator passes the leader's *stash round* and the stop on to the followers, only while the
  leader is sure it is in that room. A follower's own belief need not be sure (a follower often
  is not, among look-alikes): it borrows the leader's, and hides only if its belief allows the
  leader's room and the room's `Also here:` shows the leader. The leader holds at the first stop
  ("Waiting for Lauren to hide their coins", at most a minute) until its members have done, since
  the game takes a follower along when the leader moves.

## Spells

A character whose class has magery (the pack's class record: Paladin, Cleric, Priest, Missionary,
Bard, Gypsy, Warlock, Mage, Druid, Ranger, Mystic) gets one more re-sync command, `spells`, after
`look`. Its rows (level, mana, short name, name) are matched to the pack's spells for the class
(same magery, magery level at or below the class's): single-target attacks (type 0, target 0, 4
or 8, ability 17), area attacks (type 0, target 12, ability 17: fireball, swarm) and
self-castable heals (type 3, target 1, 2 or 6, ability 18) are the spellbook; buffs, light and
the area spells that hurt over time (ice storm, acid rain) are left out, and a Warrior's
re-sync is unchanged. An instant spell must have an amount at the level it is first cast
(`maxval + maxinc*level/maxlvls` above 0): 1.20's maelstrom and comet grow from a base of 0 and
ember from below it, so the base alone does not tell; restoration (level 0, a resurrection) and
an item's spell have none and stay out. The
mana cost is the game's own, from the screen. The list is read again at every re-sync, so a
scroll read since is found the next time.

On a Quicksilver 1.20 server (C-066, "Rule sets"; `docs/kb/quicksilver-1.20.md` "Spells") the
spells are 1.20's: the Mage, Priest and Druid spells with Spell Mod v2.1's numbers, protective
aura and dark binding for detect magic and dark plague, the caps at 65, mana flux at 35, and the
regen line (6000-6020, a family of mana-regeneration self-buffs per caster line). The monsters'
own copies (5000-5999) are never a player's. Until the server is known to play 1.20, the stock
spells are used; the spellbook and the blessings are learned again when it is (the `spells`
screen usually comes first). The data is `crates/wayfarer-world/data/quicksilver-1.20/`.

- **Attacks.** Fight sends `<short> <word>` instead of `a <word>` when `spells.attack` is `auto`,
  the mana is above `spells.attack_mana_above` (15%) and an attack is affordable: the one with the
  highest average damage at the character's level (`minval + mininc*L/minlvls` to `maxval +
  maxinc*L/maxlvls`, `L` held to the level cap), the cheaper of two equal. Out of combat the
  spell engages and auto-combat casts it every round (`kb/spells.md`); when the mana runs short
  the game falls back to melee itself. The mana line holds in the fight too: when a round's
  prompt shows the mana at `spells.attack_mana_above` or below, Fight sends the attack command
  at the same monster ("Fight: mana 40%, now the weapon"), as after the casts per monster. A cast the game refuses (`You do not have enough mana`,
  `You have already cast a spell this round!`) is not the target's fault: the fight uses the
  weapon for 12 s.
- **The attack spell the player chose** (C-099). `set_attack_spell` names one of the attack
  spells the character knows (`bot.attack_spells`, from the `spells` screen), and Fight casts
  only that one in every mode, in place of the strongest. Short of mana for it, the weapon
  fights. `spells.attack` off, `spells.attack_mana_above` and `spells.max_casts_per_monster`
  still hold. `null` goes back to auto. The choice is kept with the bot's record, not in a
  settings file, since a character's spells are its own; a chosen spell it no longer knows
  falls back to auto. It is for a monster that resists the strongest: the greater hellion
  takes nothing from fire.
- **Casts per monster.** `spells.max_casts_per_monster` (0, the default, is no limit) caps the
  casts of the attack spell at one monster to spend a little mana on each fight: auto-combat
  casts the spell every round on its own, so after that many casts (counted from the game's
  own cast lines, a failed cast too; a spell that lands several times a round, as meteor swarm
  does up to four times, counts each landing; the party member that attacks last, "Parties",
  spends such a spell only on what the monster has left) Fight sends the attack command at the same monster
  (`a rat`), which carries the fight on with the weapon, for the rest of that monster's
  fight, whatever the mana. A heal in the middle does not start the count again; a new
  monster does. A cast line counts as the character's own combat, so a
  fight fought with a spell does not lapse after 12 s of "no blows" and start over.
- **Area spells** (C-105). With `spells.area` `auto`, a fight opens with the area spell
  (`fbal`, no target word) when the room holds at least `spells.area_min_monsters` (3) monsters
  and every monster there is one the bot would fight: hostile, not ignored by a monster rule,
  not skipped. A good or neutral monster, an NPC or an ignored one holds it back, since the
  spell hits everything in the room (and a neutral one hit joins the fight,
  `kb/aoe-grinding.md` §5). The spell is the player's choice (`set_area_spell`, kept with the
  bot as the attack spell is) or the strongest it can pay for, and only while the mana is
  above `spells.area_mana_above` (30%). Cast out of combat it engages the whole room and
  auto-combat casts it every round. Its casts are counted from the spell's own line for the
  caster (the pack's message up to its first `%`: "The fireball explodes,"; "You cast swarm
  on"), a failed cast too, over the whole fight (a kill does not start the count again). The
  fight changes to one monster at a time (the attack spell or the weapon, sent at the monster
  Fight would pick: "Fight: 2 casts of fireball, now large giant rat with magic missile")
  after `spells.area_max_casts` casts (0 is no limit; for the rest of the fight), when the mana
  comes down to the area line, or when the room has fewer monsters than the least or one it
  would not fight. A fight of one monster at a time whose room fills up changes to the area
  spell. In boss fight mode `spells.boss_area_max_casts` (10) holds in place of
  `spells.area_max_casts`, with no mana floor; a monster to attack first does not take the
  fight off the area spell, which hits it too. An area cast the game refuses ("To do this
  action, you must turn off your evil warnings.": it would hit a good monster, the warnings
  being on) is the room's answer, not the first monster's: no area spell while in that room,
  and nothing is skipped for it (C-142: after a reconnect Lexi's earthquake was refused so,
  the fierce ogre gladiator listed first was skipped, and she left Penny to fight it alone).
- **Heals while recovering.** Recover casts the cheapest heal that covers the HP that are
  missing (else the strongest it can pay for) while HP is below `spells.heal_resting_below_hp`
  (60%; 0 turns it off), one per round (5 s), before it walks to a quiet room, and again while
  it rests: a cast ends the rest and it rests again at once, so the heals come between the
  rest's regeneration, as long as the mana lasts (`You do not have enough mana` stops them for
  30 s). A Cleric at 57% heals itself instead of waiting several minutes. Resting is still how
  it reaches `health.rest_until_hp`. `spells.heal` `off` makes it only rest.
- **Heals in a fight.** Below `spells.heal_in_combat_below_hp` (50%) Fight casts a heal instead
  of waiting, once per 5 s (a round). Heals cost no energy (`energy` 0 in the pack), so the
  point is to heal between rounds and be engaged again before the next one: the cast ends
  auto-combat (`*Combat Off*`) and Fight attacks the same monster at once, with no `look`.
  The heal line is how far HP may fall before it heals each round. The flee line wins when it
  is higher (Flee is the higher mode), so the setting only matters above it. Only instant heals
  count: a heal that comes with a buff (righteousness, blood ritual), one over time
  (regeneration, way of the troll) and a resurrection are left out.
- **Mana rests.** Off by default (C-051): `health.rest_mana_below` is 0, and then mana plays
  no part in resting, solo or in a party: a rest is for HP and ends at the HP line whatever
  the mana. With a line set, a character that casts what it has rests when mana is below it,
  to `health.rest_mana_until` (90%), on the same rules as an HP rest (a quiet room if one is
  near, a rest started is finished), and every rest waits for the mana too. With both spell
  settings `off` mana is ignored.
- **Blessings** (C-047). The lasting spells the player ticks for a character in the
  Blessings panel (`blessings_save`, kept in the store) are kept on. They are the general
  spells (type 3) with a duration that the character's `spells` screen lists and that are cast
  on the caster (target 1, 2 or 6) or its party (10 or 13): bless, barkskin, holy aura. A Bless
  mode, ahead of Recover's rests in the stack, casts one (`bles`, no target word) when the
  spell is not believed on and the cast leaves the mana at or above `spells.bless_mana_above`
  (20%); narrated "Blessing: casting bless". Between fights it waits for no party heal to be
  due and for the character to be over its own rest line (it rests first). In a fight
  (`spells.bless_in_combat`, on by default, C-056) it comes after a heal, its own or a
  member's, and not in a round a spell of ours already went: the cast ends auto-combat, and
  that `*Combat Off*` is the bot's own, as after a heal, so the same monster is attacked again
  at once with no `look`. A cast ends a rest, the party's too, and Recover rests
  again after it: a blessing that wore off is not left off for a whole party rest. A cast is on from its prompt for as long as the spell
  lasts at the character's level (`duration + durinc*(L/durlvls)` 5-s rounds, the level held to
  the cap, at least `durlvl*L`), or until its wear-off line (the spell's Descriptive Message,
  `kb/spells.md`: "The effects of bless wear off!"); the line its target sees ("You feel
  lucky!") turns it on too, whoever cast it; a death ends them all. A failed cast ("You
  attempt to cast bless, but fail.", or no mana) is tried again after a round; three in a row
  hold the spell for five minutes, since one already on may not renew. One spell goes per
  round, so a blessing waits a round after any cast of the character's, a heal of Recover's
  or a fight's too, and "You have already cast a spell this round!" is no failure, only tried
  again a round on (C-140: Lexi's `star` after each `mend` of a party rest was refused every
  round, then held). A cast is done at the
  first prompt after it, and another player's line can bring one before the cast's own reply
  (Manuel, 2026-10-25): a failure line naming the spell that comes within the round after a
  cast taken as on still counts as its failure. Between fights, while a ticked spell is
  believed on, the bot looks at the status screen every `spells.bless_check_seconds` (60; 0
  never; any `st` screen, a re-sync's or the player's, counts), narrated "Blessing: looking at
  the status screen". The screen shows, after its last row, the line its target sees for every
  spell on the character, whoever cast it (`kb/screen-patterns.md` "Status screens"); one
  believed on whose line is not there is off, and is cast again ("Blessing: bless is not on
  the status screen; casting it"). A spell with no such line, or a sysop's debug list in place
  of the lines, is left as believed. `st` ends no rest (`kb/recovery.md`). The panel shows which
  are on (`blessings`).
- **Blessings on party members** (C-131). A spell the game lets go on another player (Self or
  Single, target 2: speed, blur, frenzy, bless, divine favour, the Bard's songs of might and
  quickness) lists the other characters of the gateway under it in the panel, each ticked on
  its own (`blessings_save`'s `on_others`, kept with the blessings as `sped riley` entries).
  Bless casts it at a ticked character by its first name (`sped riley`, "Blessing: casting
  speed on Riley") when that character is one of the caster's mates (in its party and in the
  room, HP known), the spell is not on it, and the mana line holds; the caster's own spells go
  first, and a member elsewhere is passed over without a word. What is on the member is its
  own session's word: every session watches the lines of every lasting spell for its character
  ("You feel fast!" on, "You slow down." off, a death off, the status screen the whole list)
  and the party coordinator carries that set to the caster as its mate's `buffs`; the caster's
  own belief in its cast lasts two rounds, until that word arrives, so a brain restart does not
  cast again what the member still feels, and two casters ticked for one member cast once. A
  spell with no line of its own is believed on for its rounds, as the caster's own are. "You
  attempt to cast speed, but fail." is a failure as for the caster's own (it is also what a copy
  already on the member brings): a round's retry, three in a row a five-minute hold. "You do
  not see riley here!" is not a failure: the member was not there after all, and the cast
  waits a round for the mates list. "You may not cast that spell on a user!" (a Self-only
  spell, which the data should keep from being offered) drops that spell's member targets for
  the session and says once "Blessing: speed cannot be cast on another player". Buff items and
  the regen tier stay the caster's own. The panel's ● beside a member comes from the member's
  own word or the caster's two rounds.
- **Buff items** (C-109). An item of unlimited charges, weapon or worn, whose `use` casts a
  lasting spell on its user or its party (its first One Time Cast, 43, before any Auto Use,
  114: shimmering greatsword, large silvery cross, emerald-tipped crozier, cosmic staff) is
  offered in the Blessings panel while the character carries it and may use it (its class
  list, its Minimum Level, and the spell's magery at the class's magery level): "sword major
  bless (shimmering greatsword)", keyed by the item's name. Ticked, Bless keeps it on between
  fights only. The game uses a weapon only wielded and a worn item only worn (LJNCMDB.C:191-214),
  so the bot looks at its inventory (`i`), wields or wears the item if it is not in place,
  `use`s it, puts back what it replaced (the weapon that was in hand; what the wear took off,
  "You have removed copper cross."), and looks again; narrated "Blessing: using the
  shimmering greatsword". A two-handed buff weapon with an off-hand item worn, or an off-hand
  buff item with a two-handed weapon in hand, is held five minutes, saying why. A refused
  wield, wear or use (`use_forbidden`, no mana) is a failed cast, and the put-back still
  goes. It is on from its use for the spell's rounds, off at its wear-off line or a death,
  never from the line its target sees nor checked on the status screen: sword major bless
  shows bless's lines, which chant and bless from the party bring too. A fight during the
  swap goes first; the swap goes on after. The put-back is held in memory: a brain restart in
  the middle of it leaves the item in hand.
- **Not done.** Buffs on a stranger in the game's party (no word comes back from it; the name
  list would have to come from `par`), light, area spells, cures, spells
  that need a target the bot does not pick (a Thief's backstab is not a spell), and the
  Witchunter's no-cast rule are later slices. The average damage is the KB's formula; whether
  one spell beats another against resistances is not modelled.

## Parties

Party play (`docs/plan/10-party-play.md`, cards C-038 to C-043). A party is a
leader and one to five followers, by session id, made, changed and deleted with `party_save`,
`party_delete`, `party_leave` and `party_join` ([protocol.md](protocol.md)) and kept in the
store, so it survives a restart. A character is in one party at most: saving it into another
moves it.

**Guarding** (Quicksilver 1.20, C-068; `docs/kb/quicksilver-1.20.md` "GUARD"). A party
definition may say who guards whom (`guards`, `[{guard, ward}]`, two members, one ward a
guard): the player's choice, nothing is picked for them. The coordinator then has the guard
send `guard <ward's first name>` once both are joined and in one room and the guard's bot is
running, resting, meditating or fighting as it may be (on 1.20.7 `guard` leaves a rest be, C-149,
and a fight too: a guard that goes from each fight into the next walk takes a party line only
while it fights, C-151), and only when its session is known to play 1.20 ("Rule
sets"; on 1.11p `guard` is said aloud, so it is never sent). The game ends a guard by itself
with its stop lines when the two part, either rests, meditates, leaves the party, logs off or
dies, and nothing survives a reconnect: so after a move or a rest the guard is sent again, at
most every 10 s, until the game says it guards. Its refusals (`You don't see that player
here.`, `<Name> is not in your party.`, `You cannot guard while resting or meditating.`) count;
three in a row hold it for five minutes and its tile is told once. A pair the player takes
away (or a member leaving the party, or the party deleted) sends a plain `guard` once to stop;
a `guard` the player typed with no pair is left alone. Each member's status carries what it
guards and who guards it, as the game said. On 1.20.7 the PARTY screen names each guard's ward;
once a screen since the login has shown one, a member's row without a ward means it guards no
one, so a guard the game dropped without a word to the guard (training stats) is sent again
after the next `par` (C-147).

**Attacking last** (C-132). A party definition may name one member that attacks last
(`attack_last`, a session id; the Parties panel's "attacks last" pick). The game runs a round's
players in the order they engaged, and an attack or cast typed into a running fight frees the
player's slot and queues it anew at the end (`kb/combat.md` "How a fight runs"). So while that
member fights, each engage line of another member's that comes after its own attack went
(`Riley moves to attack orc.`, `Asa moves to cast meteor swarm upon orc.`, within 4 s) has its
Fight send the fight's attack or cast again, once per line ("Fight: Riley engaged, attacking
last"), and the `*Combat Off*` the game prints for the restart is taken for what it is. The
point is a spell that lands several times a round: a meteor swarm that goes after the melee
spends four mana on the one strike that finishes the monster instead of all four. Nothing goes
again for a backstab opening, for a line older than the round, or for a member the party has
not got; a member moved out of the party or leaving it stops being the one. One a party: a
second such member would only make the two chase each other to the end of the ring. The
player's choice, as the guards are; nothing is picked for them.

**The game's party.** Each session keeps its party as the game last showed it: whom it
follows, the last whole `par` screen's rows (name, class, mana and HP per cent, the rest mark,
the rank, or an invitation), when that screen came, the last invitation, and when the game
last moved it after its leader. The invite, follow, drop and removal lines between two `par`
screens only mark it out of date, since the game drops a follower an exit refuses without a
word (`kb/grouping.md` §2a); a `par` screen cut off before the character's own row (always
last) is not taken.

**The coordinator** runs every second while there are parties, after the sessions' own steps.
It sends its lines through each session's executor between the bot's actions, as the bot's
own, one at a time:

- **Who counts.** A follower in the realm with its bot running; the leader whenever it is in
  the realm, whatever moves it (its bot, Go to, or the player typing). The others are `away`
  and not formed up.
- **Forming up.** A follower not in the leader's party in the game, in the leader's room,
  sends `follow <leader>`; a follower the game dropped at an exit is still on the leader's
  list, and `follow` alone takes it back. On `You must be invited first!` the leader sends
  `invite <follower>`, and on the invitation the follower follows. Names are the in-game first
  names, never the config's. The same `follow` or `invite` waits 10 s before it goes again.
- **Checking.** The leader sends `par` when it has none yet (a fresh brain: it forms nothing
  before), after any join, drop or removal line, when a joined follower has been out of its
  room for 3 s, and every 30 s while the party has members; at most one every 5 s. A follower
  the leader's `par` does not list is not joined, whatever its own lines said. "Out of its
  room" is by both beliefs: on a street of many rooms of one name each may be unsure, and two
  that hold a room in common are taken as together (C-053; before, the lowest of each one's
  rooms was compared, and a party in the slums sent `par` every 5 s).
- **Room commands** (C-121). The game's follow moves a follower through directions only: a
  Text exit or a room command the leader takes (`go vortex` in the Royal Palace kitchen, the
  skiff at Newhaven's docks) took the leader alone and left the followers where they stood
  (Riley's party wandered the Black Wasteland on their own, 2026-11-19). Now a phrase the
  leader types that takes such an exit out of its believed room, its walk's or the player's,
  is typed at once by every follower in its party in the game and in that room, as its own
  line between its bot's actions, then a `look` where it took it; the leader's tile says who
  went ("`go vortex` with the party: Asa, Rocco"). The phrase is noted as it goes out, not
  when the walker queues it: noted at both, a fight that held the leader's own line back for
  three seconds made two commands of one, and the followers went through twice and came back
  (Sasha's party, 2026-11-26). The game drops a follower the moment its leader teleports, so
  one that was in the party is sent after it even if the game has already dropped it. A
  script may hold the character (`adddelay`: quicksilver teleports at once, shows no room,
  and holds the character's next lines for five seconds; `Edge::delay_secs`), so the look
  after such a phrase, the leader's and the followers', waits that long. A follower sent after
  the phrase is *crossing* until it has seen a room after the wait (its look, or any line of
  its own the game answers once it lets it type), or for ten seconds after the wait:
  whatever the beliefs and the game's party say meanwhile (the beliefs move one at a time), it
  is not left behind, not separated, not walked back and not formed up, its tile says "going
  through `go vortex`", and the leader waits for it ("Waiting for Lauren to catch up"; a Go
  to in progress stops where it is and goes on once the party has formed up again; the look
  after its own phrase still goes, or its belief would stay in the room it left). Once it has
  looked it forms up where it landed, or, still on the near side (a level gate refused it),
  is separated as below and walks back. Before this, a follower seen in the old room with the
  leader already across was walked back through the vortex, one whose belief lagged typed the
  phrase twice and came out alone in the Darkwood Forest (2026-11-25), and the leader, not
  held for a crossing follower, walked four rooms on alone and formed the party up again only
  when the followers caught up (2026-11-26).
- **A crossing is the party's** (C-137). The crossing above ends for every member at once:
  when every one that went, the leader too, has had a room screen after the script's wait
  (lit or too dark to see), or ten seconds after its wait. Until then each follower that went
  is "going through", whatever its own look showed: before this, a follower's crossing ended
  on its own look, and Asa, across while Sasha's look waited on a fight, was walked back
  through the vortex to the room Sasha's belief still had (2026-11-29). Fighting, casting
  and healing go on meanwhile. Once every member has landed, one not where the leader is
  walks back to her and she waits for it, as for any member the game dropped.
- **Followers don't walk.** A follower's own `run_loop`, `walk_loop` and `walk_to` are refused
  with a warning ("following Penny: it goes where the party goes"). Its errands run: pick up all
  and equip all where it stands, in the party; one that walks (train, recover the pile, buy
  spells) takes it out of the party first, as `party_leave` does ("Left the party for the
  errand"). Made a follower,
  a bot running a loop stops the loop and fights where it is ("In Penny's party: the loop
  stops"). Its modes never walk it, Flee aside: Recover rests where it stands and does not
  walk home. Play and pause work as for any bot.
- **Re-sync.** `party_resync` (the panel's **re-sync**, one party or all) is for a party that
  is stuck: the game broke it without a word and the next routine `par` is half a minute off,
  or a follower gave up on a walk back. Every member in the realm sends `par` at once (a
  follower's tells it whom it follows), what each knows of its party counts as out of date
  until those screens come, and the `invite`s and `follow`s they call for go without their
  10-s wait. A follower's walk back that found no way is tried again, and the leader's wait for
  a separated member starts afresh (a loop it stopped stays stopped). Ranks are checked
  again too: the screens show where each member stands, ranks the game refused are asked for
  again, and the members are put in their ranks in the order below. A notice says "Re-sync:
  the parties are forming up again".
- **Ranks.** Each character's *Party rank* (`party.rank`, Party: front, mid or back; front by
  default, set per character) is where it stands in the party's battle line. Rank does not
  change whom monsters attack; in this game Front gives +5 to attack and to defence (a
  missing `break` in the source makes it take Back's bonus as well), Mid nothing, and Back
  -10 attack for +15 defence, which suits a caster or healer that seldom swings
  (`kb/grouping.md`). MegaMud's default is Mid; wayfarer's is Front, since it beats Mid. Once a
  follower has joined, and whenever the leader's `par` shows a member in another rank than its
  own setting, that member sends `frontrank`, `midrank` or `backrank`, never while it rests
  (a rank command ends a rest); a fight does not hold it up (C-151). The game's rules decide
  the order: everyone going to
  the front moves first, together; then one member at a time to the middle and then to the
  back, each after a `par` that shows the last. A rank the game forbids is not asked for (the
  leader never goes back, someone stays in front, the back never outnumbers the front), and a
  refusal from the game stops the asking too: either way the member's tile says so once
  ("Penny stays in the front rank: a party's leader cannot go to the back rank"), until its
  setting changes or the party is re-synced. The `parties` message gives each member's rank as
  the leader's `par` last showed it.
- **Leaving.** `party_leave` takes a follower out (a party with no followers left is deleted;
  the leader's, the whole party): it sends `leave` while the game has it following, and plays
  on its own. A follower dropped from a party by `party_save` or `party_delete` does the same.
- **Separation.** A follower that was in the party in the game and no longer is (the
  leader's `par` leaves it out: an exit refused it, a flee, a stun) is `separated`. Its bot
  walks it to the leader's believed room, the one walk a follower makes, fighting what attacks
  it on the way (`walking`, with the rooms left), and re-targets when the leader moves; there
  it forms up again. A follower added with `party_join` walks in the same way; one saved with
  the party but never in it does not. After a restart of wayfarer every follower of a stored
  party counts as one that was in it (C-111): a relog drops a character from its party in the
  game ("Last time you were on, you disconnected while playing"), and its `follow` is refused
  until the leader invites it ("You must be invited first!"), so the leader holds, invites it
  while they share a room, and the follower walks back if the leader has gone on (Lexi went on
  alone after the 2026-11-17 update and was nearly killed by bugbears). A follower the game
  did not move stays on the leader's list without a word (`kb/grouping.md` §2a), so the `par`
  is no test of it (C-116): one the `par` lists that is out of the leader's room for 10 s
  (`LEFT_BEHIND`), and has seen a room since they parted, is separated too; with no room seen
  since, its belief may only lag, so it sends `look` (every 10 s at most). A room too dark to
  see is no room seen (C-127): it tells nothing of where the follower is, so in the dark the
  follower keeps looking and never walks off on a belief the darkness cannot check. One
  fighting or resting is left where it is until it is done. Back in the leader's room it sends
  `follow` again. A follower **lost in the dark** (its belief given up after a refused move
  where it cannot see, "Walking", C-128) is `separated` with "lost in the dark" and cannot
  walk back; the leader's loop stops at once with the warning "Lauren is lost in the dark:
  walk it to a lit room, or the party to it" (a Go to ends the same way), rather than holding
  out `party.wait_separated_minutes` for a walk that will not come. (Lexi and Sasha, after a relog put the party in the Steel Chamber, followed Riley,
  who went on by the hidden exit without them; the healers stood rooms away while Riley fell
  to 18%.) Meanwhile the leader **holds**: its loop's next leg (and
  a leg already walking) waits, narrated "Waiting for Lauren to catch up" (all who are out, by
  name); it still fights and flees, and moves the player types are not held. A Go to is held
  the same way and walks on when they are back. A leg held back, like one a sneak goes before,
  is not one of the Go to's or the loop's tries (C-089). With
  no way to the leader's room known, the follower is `unreachable` ("no way to Penny's room is
  known", a warning on its tile) and tries again after 30 s or when the leader moves. After
  `party.wait_separated_minutes` (Party, 5 by default) the leader's loop stops with a warning
  ("Loop stopped: Lauren did not catch up in 5 minutes"), and so does a Go to ("Not going to
  Newhaven, Narrow Road: Lauren did not catch up in 5 minutes; playing here"); it never walks on without the
  member, and the follower keeps trying. While the leader is out of the realm its followers
  stand where they are.
- **Party rests.** The leader and the followers with it (joined, in its room, bots running)
  rest together: when any of them falls below its own rest line (`health.rest_below_hp`, or
  `health.rest_mana_below` for a character that casts and has one set), or the leader rests or
  meditates at all (its own rest taken up again after a fight, or the player's; C-139), the
  party rests until
  every one of them is back to its own rest-until lines (the mana's only with a mana line). The leader's loop holds; its Recover rests too,
  walking the party to a quiet room first when the room spawns and `health.rest_quiet_room` is
  on (the game's follow brings the
  others), and waits there, narrated "Recover: Resting for Lauren (62%)", while it is rested
  itself. Every follower with the leader that is below its own rest-until lines rests where
  it stands too ("Recover: resting with the party"), not only those below their rest lines:
  standing, a character gets its HP back several times more slowly than resting (C-045). One
  over its rest-until lines but not full rests (or meditates) with the party too; only one
  that is full, already resting, or with a fight in the room waits it out (C-146). A
  monster that comes is fought,
  then the rest goes on. After `party.wait_rest_minutes` (Party, 10 by default) the leader's
  loop, or Go to, stops with a warning naming who has not recovered. Afterwards the leader walks back to
  its loop as after any rest.
- **Party flees.** One flee per party, the leader's. A follower in the leader's party in the
  game (joined, by `par`) never flees on its own, wherever the beliefs put it (C-074: around a
  move the two characters' rooms disagree for a moment, and on the Thrag run a follower that
  counted as "away" then ran off alone and split the party). When it goes under its own flee
  line it says so ("Under my flee line: asking Penny to run") and fights on; the leader, in its
  room, runs, once for each time it goes under ("Fleeing with the party: Lauren at 20%"), by its
  own Flee and `health.flee_rooms`, and the game's follow takes the others out behind it. With
  the follower in another room the leader does not run, and says so once ("Lauren is under its
  flee line but not here: not running"). A follower's stalemate gives the target up (*ignored*)
  and does not leave ("...; ignoring it, staying with the party"). The leader under its own line
  flees as ever, and the party with it; so does a stalemate of the leader's. Afterwards, anyone
  the game left behind is separated (above), and the party rests. A follower the game dropped
  from the party (separated, not joined) flees on its own, as a character alone does: nothing
  else would take it out. The hang-up line (`health.hangup`) stays for everyone.
- **Assist.** A follower with the leader, with nothing attacking it, goes for the monster the
  leader fights (if its own monster rules would fight it): the game shares exp only among
  those fighting the monster that dies (`kb/grouping.md` §9). Attacked by another, it fights
  that one. A monster to *attack first* (a boss) comes before both: each member goes for it,
  attacked or not, by its own rules (C-075).
- **Helping bash a door.** While the leader's walk bashes a locked door, a follower in its
  room, out of a fight, bashes the same door (`bash <dir>`, "Helping Penny bash the door
  north") until it gives way, by *Help the leader bash doors* (`party.help_bash`, Party, on by
  default; MegaMud's *Help Leader Bash Doors*). Each bash is the basher's own roll on Strength
  (`kb/navigation.md` "Door / Gate"), so each member at it opens the door sooner. Its own
  `You bashed the door open.`, or `The door is already open.` (another got it first), ends its
  help at that door; a failure tries again. The leader's next `bash` then finds the door open
  and walks through, and the game's follow takes the party with it.
- **Healing members.** A character with a heal that can be cast on another player (target
  0, 2 or 6: minor healing, mend) or on the party (target 10 or 13: healing rains, divine
  mercy), with `spells.heal` on, heals the other members in its room the way it heals itself,
  by a second pair of lines in the Party group: *Heal a party member in a fight below*
  (`party.heal_member_in_combat_below_hp`, 50%) and *Heal a party member while resting
  below* (`party.heal_member_resting_below_hp`, 60%; between rests, so a party rest is
  shorter). HP comes from each member's own prompt. Its own heal stays its self-heal's. The
  member furthest under its line goes first, one under its flee line before anyone, with the
  cheapest single heal that covers what it is missing (`mihe lauren`). With *Use party
  heals* (`party.heals`, auto) and a party heal known, that goes instead when two or more
  (the caster counted) are under their lines, or when it heals more over all of them than the
  single heal would on the worst; a member under its flee line still gets the single heal.
  A party heal is found by its record, never by its word: `rain` is also the Druid's acid
  rain. In a fight the healer goes back to its target after the cast, as after its own heal.
  A Witchunter is healed like anyone, though its anti-magic may resist the cast. There is no
  mana kept back for heals below these lines.
- **Heals in a party rest** (C-045). While the party rests, a healer heals each member up to
  that member's own rest-until line (`health.rest_until_hp`), itself included, instead of
  only below the heal-a-member line, and says so ("Recover: casting minor healing on lauren
  (party rest)"). A cast goes only when it leaves the rest no longer than it is: the rest
  lasts until the slowest member has its HP back at the resting rate and its mana back at
  its rest-until mana line, and the cast moves HP off someone's wait onto the healer's mana.
  The rates are the game's base ones from the level and the stats `st` shows (`kb/recovery.md`:
  `max((level+20)*Hea/750, 1)` HP a unit, one unit per 30 s and three more every 21 s
  resting; mana `stat*(level+20)*(magery level+2)/1650` per 30 s whether resting or not, the
  stat by magery); gear that alters them is not counted. Until a member's stats are known the
  cast goes only if it leaves the healer above its rest mana line. A heal-a-member line of 0
  turns these heals off too.
- **Heals for a member resting on its own** (2026-10-26). Out of a party rest, a member with
  the healer that rests on its own (its Recover has a rest under way: after a flee, say, or the
  player typed `rest`; each session tells the coordinator so) is healed up to its own
  rest-until line too, as in a party rest, since the party waits for it all the same ("Recover:
  casting minor healing on penny (resting)"); one standing is healed only below the
  heal-a-member line. The heals are Recover's, between fights: in a fight the healer heals a
  member below the in-combat line only, and tops up a resting one once the fight is over. Not
  while the healer rests itself (the cast would end its rest), one per round (5 s), and only
  when the healer's mana keeps up: the healer is not resting, so its mana counts whatever its
  rest-for-mana line, and a cast goes when the time until the members resting are rested and
  the healer's mana is back at its rest-until mana line (`health.rest_mana_until`, 90%) is no
  longer after it than before. A healer spends the mana it has above that line on any
  resting member under its rest-until line; below it, only on a rest long enough for the mana
  to come back, so a member a few points short is left to its rest. Until the rates are known
  only the mana above the rest-until mana line is spent. A heal-a-member line of 0 turns these heals off too.
- **The UIs** get `parties` when one changes or a member's state does: `joined`,
  `not_joined` ("forming up", "in another room"), `away` (with why), `separated`, `walking`,
  `unreachable` or `resting` (with its HP).

## Not yet

No Maintain mode; no "Where next?" and no moving on to the next area (M4: the loop is the
player's choice); no "after this fight" control for the typed-line queue; the refused exits and
the stops' cleared times are forgotten when the brain restarts; player-recorded loops are not
walked or run; a MegaMud step's actions other than a search (`n[pull lever]`, `show signet
ring`) are known but not typed, so the doors and gates they open are not routed through.
