# Task cards: index

The cards that build wayfarer, in the format of [CARD-FORMAT.md](CARD-FORMAT.md). Wave 1 is
milestone M0, "gateway and a live terminal" (`../09-milestones.md`). Later waves are written
when the wave before them is running (see "Waves" below).

## Before the first card (John)

1. Create the empty **public** repository `jnfisher/wayfarer` (public so GitHub Actions has no
   minute limit; see `../07-development-and-testing.md` "Public repository"). Done.
2. The laptop setup (`../07-development-and-testing.md`, "The development machine"): the
   repositories side by side in `~/repos/wayfarer-dev/` (moved there 2026-10-19), Claude Code
   installed, and silvermere running from `~/repos/wayfarer-dev/silvermere-wayfarer` with
   telnet on `127.0.0.1:2323`. Done 2026-10-17.

## How cards run (simpler than silvermere's)

- One **local** Claude Code session per card on John's laptop, in its own git worktree, on
  branch `card/C-NNN-slug`, started with the card file as its brief. Either a background
  session from `~/repos/wayfarer-dev/wayfarer`:

  ```sh
  claude --bg "Run task card C-005 for wayfarer: read CLAUDE.md, docs/plan/tasks/README.md and docs/plan/tasks/C-005-logon-scripts.md, work on branch card/C-005-logon-scripts, and finish with a pull request against main with green CI. Do not merge."
  ```

  or a desktop-app session (Cmd+N) with the worktree option. It ends by opening a pull request
  and never merges.
- **Dispatching.** John, or a conductor session he starts in `~/repos/wayfarer-dev/wayfarer` with
  `/loop /conduct` (`.claude/skills/conduct/SKILL.md`), starts the cards whose dependencies
  are merged (one `claude --bg` each), reads the PRs, and merges the ones whose CI is green
  and whose review passes, without asking; anything marked "Needs John" waits for him. The
  conductor stops at the end of a wave. Two or three cards at a time suits a laptop (each is
  a full Rust build).
- **Permissions.** The repository's `.claude/settings.json` pre-approves the routine commands
  (cargo, git, npm, gh, the live check) so background sessions don't stall on prompts.
- Review: the session re-reads its own diff against "Done when" before opening the PR. A
  second review session only for cards marked **review** below.
- CI is the one fast job (`../07-development-and-testing.md`), on GitHub's hosted runners.

## Conventions every card inherits

Cards don't repeat these:

- **Toolchain**: Rust stable, pinned in `rust-toolchain.toml` (C-001 picks the newest
  stable); `cargo fmt`, `cargo clippy --all-targets -- -D warnings`; `cargo nextest run`.
  Node LTS and npm for `ui/`.
- **CI budget**: the whole Rust suite in under a minute; a test over one second says why in
  a comment. Tests are in-process: no network, no game server, no Docker.
- **The live server** is the long-lived local silvermere at `127.0.0.1:2323`
  (`WAYFARER_LIVE_ADDR`). Cards connect to it; they never start, stop, rebuild or reset it.
- **No dependency on mmud-exploration or silvermere at build or test time.** Test data from
  those repositories is copied into `tests/fixtures/<subdir>/` with a `PROVENANCE.md` per
  subdirectory (source repository, path, commit). C-001 copies the shared ones (captures,
  transcripts, patterns, world); a card that needs more adds its own subdirectory. Read the
  other repositories freely while working; never clone them in CI.
- **Rules**: only those in `docs/plan/01-goals.md` "Rules". Nothing from the prototype
  (`test/play/`) or `mmud-exploration/CLAUDE.md` applies unless that section lists it.
- **Knowledge**: the KB is `docs/kb/` (since 2026-10-19). A confirmed fact about the game or
  MegaMud that it lacks is written there by the card itself, in the same PR: the right file,
  the provenance tag, a line in `docs/kb/changelog.md`, and a summary under "KB notes" in
  the PR description. silvermere's own behaviours go to mmud-exploration's
  `kb/server-behaviours.md` as a note for John.
- **Docs**: each crate has a short `README.md`; behaviour visible to a user goes in `docs/`.
- **Commits and PRs**: no model names; the attribution lines the session is given.

## Waves

| Wave | Milestone | Written |
|---|---|---|
| 1 | M0: gateway and a live terminal | Now (this index) |
| 2 | M1: parser, events, status; brain process | C-010 and C-011 early (they needed nothing from M0); C-012 to C-019 on 2026-10-19, after John tried M0 and said go |
| 3 | M2: world and navigation, plus "fight here" pulled forward from M3 and the server-run page | 2026-10-19, after John tried M1 and said go |
| 4 | M3: the solo bot: Flee, the store, Task mode running a loop, typing beside the bot, replay, the timed run | 2026-10-19, after John accepted M2 |
| 5 | M4 onward | Never written: M4 to M6 and M8 were retired on 2026-10-24 (`../09-milestones.md`) |
| 6 | M7: party play, brought forward (`../10-party-play.md`) | 2026-10-22, after John approved the design |
| 7 | Party upkeep: shorter rests, member activity, blessings, sneaking | 2026-10-23, at John's request after wave 6 |
| 8 | Combat statistics; no resting for mana by default | 2026-10-24, at John's request (the milestones after M3 were retired the same day) |
| 9 | The gear planner: a combat model, the gear catalogue, the plan and its full-screen view | 2026-10-26, at John's request |
| 10 | Releases: tagged Linux builds and `update.sh` for a server that never builds | 2026-10-26, at John's request |
| 11 | The Accounts panel: servers, characters and logins edited in the page, BBS accounts made on Save (C-062) | 2026-10-30, at John's request |
| 12 | Quicksilver 1.20 beside stock 1.11p: detect the rule set, the 1.20 lines, spells, rests, `GUARD` and models (C-063 to C-069) | 2026-11-01, from the Quicksilver 1.20.0 handoff (`../quicksilver-1.20/handoff.md`) |
| 13 | KB corrections from the data lookup tool (C-070) | 2026-11-02, from mmud-exploration KQ-001 |
| 14 | Loops not barred by this session's blocked exits (C-071) | 2026-11-03, after Penny's Bandit Keep loop was refused for a door that failed three bashes |
| 15 | Fixes from the Thrag run: typed moves re-home, ignore replaces flee-from, one flee per party, bosses first, the Labyrinth's blank exit (C-072 to C-076) | 2026-11-04, at John's request after the run |
| 16 | The Annora and Rhudaur run: levers on doors, Key exits, errands beside the bot, party sysop goto, gear tab (C-077 to C-081) | 2026-11-10, at John's request after the run |
| 17 | The dark bishop run: hidden exits priced by their searches (C-120); followers type the leader's room command with it (C-121); sneaking retried sooner (C-122) | 2026-11-18 and 19, at John's request |
| 18 | Combat numbers by attack, damage taken and per monster, and a zoom-in view with histograms and the party side by side (C-123 to C-125); the scrollbar through the overlays (C-126) | 2026-11-20, at John's request |
| 19 | Followers in the dark: the game's follow moves advance a follower's belief and a dark room never separates it (C-127); a move refused in the dark means lost, said once (C-128) | 2026-11-21, after Sasha was lost in the Redstone Tunnels |
| 20 | Two things seen on the live host: the colour of a name in `Also here:` tells its alignment and settles a name with two records (C-129); a locked door or gate with a key in `exitpar4` is routed through and opened with the key (C-130) | 2026-11-22, after Asa would not fight the asylum's crazed lunatic and Lexi had "no route" to the dread mystic with the skeleton key in hand |
| 21 | Blessings on party members: a character keeps a Self-or-Single spell on another of ours, picked per spell in the Blessings panel; the target's own lines say when it is on (C-131) | 2026-11-22, at John's request: Asa is to keep speed on Riley |
| 22 | A party member that attacks last: when another member engages, it sends its attack again and so acts after them in the round, picked in the Parties panel (C-132) | 2026-11-26, at John's request: Asa's meteor swarm is to finish the monster, not open on it |
| 23 | Never stand still and die in the dark: in a globe of darkness the bot attacks what hits it by name instead of only looking, and when the attacker is out of reach (its name keeps coming back as speech) it runs; a monster's damaging spell makes its caster an attacker (C-133) | 2026-11-27, after Rocco and Sasha died to nanati shadows' darkness while a sorceress bolted them |
| 24 | Sneaking is driven by the move, not the room: a sneaker whose position belief is unknown (terse corridors, a maze) keeps sneaking instead of believing itself sneaking for ever and walking plain (C-134); a walk that set off unsneaked stops in the first clear room to sneak, and a blessing's cast ends the sneak belief (C-135) | 2026-11-27, after Penny the Gypsy walked the sewers unsneaked while lost, and still 110 of 285 moves on the Salamander Tubes |
| 25 | An attack names the monster it means: the word sent picks out the target from the others in the room; a monster the weapon cannot hurt is fought with the spell; a fight in the room holds off a rest and still gets the heals (C-136) | 2026-11-28, after four melee bots skipped every dragon in the Volcanic Chamber because `a dragon` always reached the adult, Rocco lay down to rest and Sasha stood by |
| 26 | A crossing is the party's: after `go vortex` nobody is walked back, formed up or left behind until every member that went, the leader too, has seen where it landed (lit or dark), or the wait is over (C-137) | 2026-11-29, after Asa was walked back through the Black Wasteland's vortex in the second before Sasha's look |
| 27 | A typed line after a party member's rank change goes once the game is quiet even when our prompt and their line come in one chunk (C-138) | 2026-12-03, after Lexi's typed lines were held 5 s in the Temple while the party formed up |
| 27 | The bot's commands wait for their echo, so another player's prompt is not their answer; a character that meditated never rests instead; a leader's own rest is the party's (C-139) | 2026-12-04, after Penny meditated then rested at once, and stood while Lexi meditated |
| 27 | A running bot asks for a prompt with an empty line when the game showed a line with none after it, so an area spell's "no effect" after the last kill does not hold the bot until the game's next tick; a blessing waits a round after any cast (C-140) | 2026-12-05, after Lexi stood 10 s in the Orc Barracks after each earthquake that cleared the room, and her starlight was refused after every mend |
| 27 | Any line with no prompt after it gets an empty line half a second on whenever something waits for a prompt, a queued action too: a rank change no longer holds the party's `par` until the next tick (C-141) | 2026-12-05, after Lexi froze 5 s again when Penny moved to the front rank |
| 27 | An area cast refused for evil warnings skips no monster, and a flee not sure of its room goes by a way out every room it may be has (C-142) | 2026-12-05, after Lexi left Penny to fight an ogre alone and stood cornered in one of two Orc Barracks alike |
| 27 | A flee switch on the tile: on with Start, a loop or a Go to, off at every entry into the realm and in boss fight mode, the player's to turn; and a room that only spawns is nothing to run from (C-143) | 2026-12-06, after Penny, back from a hang-up, fled an empty Orc Barracks room into an orc captain and hung up again, twice |
| 27 | A guard's party row with the first name alone (`Riley guards Asa`) is that member's (C-144) | 2026-12-06, after Asa invited Riley every 10 s while Riley followed and guarded her |
| 27 | A room command that opens an exit (`clear rubble`) is a lever in its room, typed again when it tests a skill (C-145) | 2026-12-06, after Asa's Go to into the Crumbling Ruin found no way past the rubble |
| 27 | A party member over its own rest lines but not full rests or meditates with the party, waiting only when full (C-146) | 2026-12-07, after Penny stood by at 145 mana while Lexi meditated |
| 27 | A PARTY row without a ward ends a guard once screens show wards, so a guard the game dropped silently is sent again (C-147) | 2026-12-09, after Rocco went a day not guarding Sasha since he trained stats |
| 27 | A bot logged off for an update goes back on when the new brain finds the session already in the realm (C-148) | 2026-12-09, after the v0.1.69 update left every bot but Penny's off |
| 27 | A guard is sent while the guard rests or meditates; only a fight holds it up (C-149) | 2026-12-09, after Lexi, resting or fighting nearly all the time, never guarded Penny |
| 27 | What the player starts by hand (Start, a loop, a Go to) replaces a bot kept for the next entry, so an update puts back the loop that was running (C-150) | 2026-12-10, after Rocco came back from the v0.1.70 update on the loop kept at the v0.1.69 update and ran it for ten hours at half the exp |
| 27 | A fight holds up no party command: `guard`, its stop and a rank change go during one (C-151) | 2026-12-10, after Riley, going from each fight straight into the next walk, went ten minutes after a relog without guarding Asa |
| 28 | Logs are kept by day: a closed day is gzipped and a day past the window (90 days unless set) is deleted (C-152) | 2026-12-14, after six characters' logs on the live host reached 20 GB in 43 days |
| 29 | A boss gone for with a spell is fought with it: the `*Combat Off*` an attack brings is not the fight's end, and a switch to a boss goes with the attack spell (C-153) | 2026-12-14, after Lexi's cast at the tasloi animal master was replaced by her staff 13 ms later |
| 29 | Blind, the bot attacks what it can name, as in the dark (C-154) | 2026-12-14, after Riley, blinded by a saracen zealot, only looked while the other zealot hit her |
| 30 | A move the game never answered is forgotten, and a blind spell landing ("You are blind!") is not a room (C-155) | 2026-12-15, after Riley, held as she stepped and then blinded, was placed one room on from where she stood |
| 30 | A loop does not stop itself: unsure of its room it walks to find out, and with no stop in reach it waits (C-156) | 2026-12-15, after Riley's loop judged its stops from one of nine look-alike rooms, stopped, and left her eight hours among zealots with the bot off |
| 31 | The numbers under the modern UI (`../11-modern-ui.md`, `../12-combat-numbers.md`): spell texts read by their place, whose cast a strike was, chains, weapon spells and elements, a record of each fight; the Combat switch; fixed places for every room and the map on the wire; who is in the room (C-157 to C-164) | 2026-12-16, after the damage audit against the Quicksilver database and John's "agreed, let's now write a plan for all this" |
| 32 | The new page's base: themes, the shell beside today's page, the Play view, the pane's controls, Reader (C-165 to C-169) | 2026-12-16, with wave 31 |
| 33 | The rest of the new page: Command, the map panel, Damage, Combat, Settings, the other panels, and the old layout's removal (C-170 to C-176) | 2026-12-16, with wave 31 |

## Index (wave 1, M0)

| Id | Title | Tier | Size | Depends | Review |
|---|---|---|---|---|---|
| [C-001](C-001-repo-scaffold.md) | Repository scaffold: workspace, toolchain, the fast CI job, fresh CLAUDE.md, plan moved to `docs/plan/` | B | S | — | |
| [C-002](C-002-proto.md) | `wayfarer-proto`: M0 wire messages, handshake and version, TypeScript generation | B | S | C-001 | review |
| [C-003](C-003-telnet.md) | `wayfarer-telnet`: option negotiation (NAWS 80x24), CP437 both ways, raw capture | C | S | C-001 | |
| [C-004](C-004-gateway-sessions.md) | Gateway sessions: connect, sequence-numbered output log, history, direct input | B | M | C-002, C-003 | review |
| [C-005](C-005-logon-scripts.md) | Logon scripts: prompt → reply steps, presets, reconnect, clean log-off | B | M | C-004 | |
| [C-006](C-006-websocket-server.md) | WebSocket server: token auth, localhost by default, static files, `wayfarer gateway` | C | S | C-002, C-004 | |
| [C-007](C-007-web-ui.md) | Web UI scaffold: Svelte, Vite, xterm.js; a tile per session, input, scrollback, reconnect | B | M | C-006 | review |
| [C-008](C-008-dev-rig.md) | Development setup on the laptop: `docs/dev-rig.md`, gateway and watcher scripts, worktrees and background sessions | C | S | C-005, C-006 | |
| [C-009](C-009-live-check.md) | `scripts/live-check.sh`: against the local silvermere, test-character pool, logon/log-off scenario | B | S | C-005, C-006 | |

## Index (wave 2, M1)

| Id | Title | Tier | Size | Depends | Review |
|---|---|---|---|---|---|
| [C-010](C-010-parser.md) | `wayfarer-parse`: pattern table, generated game-text patterns, incremental parser, golden parity with `patterns.py` | B | L | C-001 | review |
| [C-011](C-011-world-pack.md) | `wayfarer-world`: the world pack (SQLite) from the stock-world export, MegaMud waypoints and verified loops | B | M | C-001 | |
| [C-012](C-012-help-overlay.md) | Web UI help: `?` opens an overlay of wayfarer's keys and controls, with a `?` button beside `keys` | C | S | C-007 | |
| [C-013](C-013-resizable-tiles.md) | Web UI: drag the boundaries between tiles to resize them; the layout is remembered | C | M | C-012 | |
| [C-014](C-014-proto-m1.md) | Protocol M1: event, state, control and dev messages; the gateway relays between the brain and the UIs | B | M | C-002, C-006 | review |
| [C-015](C-015-parse-typed-events.md) | `wayfarer-parse`: game texts from the world pack; typed events for the character model | B | S | C-010, C-011 | |
| [C-016](C-016-brain.md) | `wayfarer-brain` and `wayfarer brain`: attach, parse every session, the character model, snapshots, re-sync | B | L | C-009, C-014, C-015 | review |
| [C-017](C-017-status-header.md) | Web UI status header: live HP and mana bars, level and class, exp and room; the frame corners line up | B | M | C-013, C-016 | review |
| [C-018](C-018-dev-panel.md) | Web UI dev panel: the event stream, unclassified lines and rate, brain build and restarts, re-sync | B | M | C-017 | |
| [C-019](C-019-serve-and-watcher.md) | `wayfarer serve` runs the brain in-process; `scripts/dev/brain.sh` under a watcher; the dev rig doc | C | S | C-008, C-014, C-016 | |

## Index (wave 3, M2 plus two pulls)

| Id | Title | Tier | Size | Depends | Review |
|---|---|---|---|---|---|
| [C-020](C-020-m1-follow-ups.md) | M1 follow-ups: `sent` ordered with output, more events applied to the model, inventory on the wire | B | S | C-016, C-018 | |
| [C-021](C-021-routing-and-belief.md) | `wayfarer-world`: the room graph, routing, the position belief, and the map layout | B | L | C-011, C-015 | review |
| [C-022](C-022-walker.md) | The executor and the walker: protocol M2 (map view, walk to, stop), confirmed moves, doors, relocation | B | L | C-020, C-021 | review |
| [C-023](C-023-map-panel.md) | Web UI map panel: rooms around the character on a canvas, the belief, click a room to walk | B | L | C-022 | review |
| [C-024](C-024-generated-loops.md) | Generated loops: circuits over an area's spawn rooms, listed and walkable once | B | M | C-021, C-023, C-025 | |
| [C-025](C-025-fight-here.md) | Fight here: the Fight and Recover modes in the current room, start/stop/pause, typed lines pause the bot | B | L | C-022, C-023 | review |
| [C-026](C-026-server-run.md) | Running wayfarer on a server: build, data directory, token, systemd unit, Tailscale | C | S | C-019 | |

## Index (wave 4, M3)

| Id | Title | Tier | Size | Depends | Review |
|---|---|---|---|---|---|
| [C-027](C-027-logoff-under-attack.md) | Log-off under attack, and the M2 brain follow-ups | B | M | C-025 | |
| [C-028](C-028-flee.md) | Flee: below the flee line, leave by a confirmed exit to a quiet room, keep running if followed, rest, return | B | L | C-025, C-027, C-029 | review |
| [C-029](C-029-store.md) | `wayfarer-store`: the bot's state survives a brain restart; measured statistics; a stats tab | B | M | C-025, C-018, C-027 | |
| [C-030](C-030-task-mode.md) | Task mode: run a loop: walk to the area, go stop to stop, fight at each, rest between, respawn delays, narrate | B | L | C-024, C-028, C-029, C-031 | review |
| [C-031](C-031-typing-beside-the-bot.md) | Typing beside the bot: input arbitration; talk and look lines go between actions, acting lines pause | B | L | C-025, C-027, C-028 | review |
| [C-032](C-032-replay.md) | Replay: play a recorded session back into the UI and the brain on its recorded clock; the CI replay layer | B | M | C-029, C-030, C-031 | |
| [C-033](C-033-soak-scenario.md) | The timed run: `--scenario soak`: a character runs a loop for N minutes and the numbers come out | C | M | C-030, C-029 | |
| [C-034](C-034-goto.md) | Go to: find a room, a place or a monster by name, walk there, stop one room short of a boss lair (added 2026-10-20 at John's request) | B | M | C-030 | |
| [C-035](C-035-monster-lists.md) | Monster lists: never fight, flee from and avoid by name; a stalemate ends a fight; the gigantic black ooze is never fought (added 2026-10-20 after the M3 soak met it) | B | M | C-028, C-030, C-034 | review |
| [C-036](C-036-megamud-loops.md) | Run a MegaMud loop as a task: the verified path's hunt rooms are the stops, its step actions become knowledge for the router and walker, the soak and the map panel can pick one (added 2026-10-20 at John's request) | B | L | C-030, C-037 | review |
| [C-037](C-037-doors-hidden-exits-unreachable-stops.md) | Doors the character cannot open are not routed through; the walker searches for a hidden exit on its route; unreachable stops do not end a loop (added 2026-10-20 after the keep soak) | B | M | C-030, C-022 | |

## Index (wave 6, M7 party play)

| Id | Title | Tier | Size | Depends | Review |
|---|---|---|---|---|---|
| [C-038](C-038-party-lines.md) | Party lines: typed events for invite, follow, drop and `par`; each session's in-game party | B | M | — | |
| [C-039](C-039-parties.md) | Parties: definitions saved by the brain, the coordinator, forming up, `par` tracking, followers don't walk, Leave and Join | B | L | C-038 | review |
| [C-040](C-040-parties-panel.md) | Web UI: the Parties panel, party chips on the tiles, followers' walking controls greyed | B | M | C-039 | |
| [C-041](C-041-separation.md) | Separation: the leader waits, the follower walks back and re-joins; a time limit and an unreachable stop | B | M | C-039 | |
| [C-042](C-042-party-rest-flee-assist.md) | Party rests, party flees and assisting the leader's target | B | L | C-041 | review |
| [C-043](C-043-healing-members.md) | Healing party members: heal-a-member lines, party heals chosen by how many are hurt | B | M | C-042 | |
| [C-044](C-044-bought-exit-items.md) | Exits that need a bought item: the walker buys the room ticket (or rope, skiff, key) on the way (added 2026-10-23 at John's request) | B | M | C-037 | |

Wave 6: C-038; then C-039; then C-040 and C-041 together (UI and brain); then C-042; then
C-043. **Wave 6 is done** when Penny leads Lauren, Faye and Manuel round a loop for an hour on
John's rig: they form up by themselves, rest and flee together, a healer keeps the others up,
and a follower walked away by hand comes back and re-joins. Done: John ran it and accepted
wave 6 on 2026-10-24.

## Index (wave 7, party upkeep)

| Id | Title | Tier | Size | Depends | Review |
|---|---|---|---|---|---|
| [C-045](C-045-party-rest-heals.md) | Shorter party rests: every member rests, healers heal up to the rest-until lines while the mana keeps up | B | M | C-043 | |
| [C-046](C-046-member-activity.md) | What each member is doing: a short activity on the bot's state, on the Parties panel | B | S | C-040 | |
| [C-047](C-047-blessings.md) | Blessings: each character keeps up the self-buffs the player ticks, in a Blessings panel | B | M | C-043 | |
| [C-048](C-048-sneak-and-backstab.md) | Sneaking and backstab: sneak before moving and after a fight, re-sneak on failure, open with `bs` | B | M | C-042 | |
| [C-049](C-049-bot-states.md) | The bot's states: on or off, and a route; Go to and walk-once become the bot's journeys, ■ drops the route, only a typed move changes what the bot does | B | M | C-048 | |

Wave 7 was built in one session, one card after another, in one pull request (as wave 6 was);
C-049 came after it, at John's request, in its own.

## Index (wave 8)

| Id | Title | Tier | Size | Depends | Review |
|---|---|---|---|---|---|
| [C-050](C-050-combat-stats.md) | Combat statistics: hits, misses, crits, backstabs, casts and rounds on the stats panel, kept until the player resets them | B | M | C-029, C-048 | |
| [C-051](C-051-no-rest-for-mana.md) | Rest for mana is off by default: `health.rest_mana_below` defaults to 0 | C | S | — | |
| [C-052](C-052-room-commands.md) | Room commands and MegaMud's crossings are ways through: `ring chime` takes Go to into the Strange Mansion | B | M | C-036, C-037 | |
| [C-053](C-053-lost-and-rests.md) | Lost in a player's house: a room the map lacks is unknown, failed legs pause, `par` only when apart; rests where it stands by default | B | M | C-030, C-039 | |
| [C-054](C-054-safe-logon.md) | Safe logon: the gateway enters the realm only with a brain attached, and entering the realm starts the bot | B | S | C-005, C-049 | |
| [C-055](C-055-phrase-arrival.md) | A phrase's way through is looked at, not waited for: `ring chime` prints no room | B | S | C-052 | |
| [C-056](C-056-bless-in-combat.md) | Blessings are kept on in a fight: a buff that wore off is cast mid-fight, after a heal, on its own mana line | B | S | C-047 | |

C-051 and C-050 are independent; they run one after the other in one session. C-052 and C-053 came after
them, at John's request, each in its own; C-054 and C-055 together in one; C-056 on its own.

## Index (wave 9, the gear planner)

| Id | Title | Tier | Size | Depends | Review |
|---|---|---|---|---|---|
| [C-057](C-057-combat-model.md) | The combat model: a character's blows against a monster, per round, from the game's formulas | B | M | — | review |
| [C-058](C-058-gear-catalogue.md) | The gear catalogue: every weapon and armour piece a character could ever use, why not now, and where it comes from | B | M | — | |
| [C-059](C-059-gear-plan.md) | The gear plan: the brain scores every weapon by attack, bash and smash against a monster set | B | M | C-057, C-058 | |
| [C-060](C-060-gear-planner-ui.md) | The gear planner: a full-screen view from the top bar, scored rows, green, amber and grey | B | M | C-059 | |

Wave 9: C-057 and C-058 together (both new files in `wayfarer-world`, touching only
`lib.rs` in common); then C-059; then C-060. **Wave 9 is done** when John opens the planner
for Faye and for his Witchunter on his rig, sees the maul's best move is bash and the
darkwood staff beats it, sees the Magebane and the headcutter change places between level 15
and 20 by a what-if, and ticks a buff and sees the rows change. (Asked for on 2026-10-26:
solo play only; the damage roll includes its top value; buffs as checkboxes.)

## Index (wave 10, releases)

| Id | Title | Tier | Size | Depends | Review |
|---|---|---|---|---|---|
| [C-061](C-061-releases-and-update.md) | Releases and `update`: a tag builds Linux x86_64 and aarch64 tarballs; `scripts/update.sh` installs one on a server and restarts the systemd unit | B | M | — | |

Wave 10 (2026-10-26, at John's request): a server such as a Raspberry Pi runs releases and
never builds. `scripts/dev/refresh.sh`, which refreshes the dev rig in tmux, came with the
card's own PR. **Wave 10 is done** when John pushes a tag, runs `update.sh` on the Pi, and
watches its characters from the laptop's browser.

## Index (wave 12, Quicksilver 1.20)

| Id | Title | Tier | Size | Depends | Review |
|---|---|---|---|---|---|
| [C-063](C-063-qs120-patterns.md) | The 1.20 lines: the 1.20 patterns as data, typed events, the critical stab; the KB's 1.20 page | B | M | — | |
| [C-064](C-064-qs120-rule-set.md) | The rule set per connection: the `help 1.20` probe, the fallback signals, remembered per server; `guard` only on 1.20 | B | M | C-063 | review |
| [C-065](C-065-qs120-tracking.md) | 1.20 tracking: openings, weaves and their resists, intercepts, the round after a stab | B | M | C-063 | |
| [C-066](C-066-qs120-spell-data.md) | 1.20 spell data: the player-spell table, the regen line with scrolls and shops, the monster copies left out | B | M | C-064 | |
| [C-067](C-067-qs120-rest-meditate-regen.md) | Rest and meditate by the 1.20 rules; the regen buff kept up | B | M | C-064, C-066 | |
| [C-068](C-068-qs120-guard.md) | `GUARD`: a party's tank guards the member the player picks | B | M | C-063, C-064 | |
| [C-069](C-069-qs120-models.md) | 1.20 numbers in the models: the opener, openings, weaves, knees, casting stat, area resists, class tables as data | B | L | C-064, C-066 | review |
| [C-070](C-070-kb-item-sources.md) | KB: item and drop sources checked against the game data | C | M | | |
| [C-071](C-071-temporary-blocks.md) | Loops are not barred by this session's blocked exits: three failed bashes don't lock a loop out (built in C-091) | B | S | | |

Wave 12 (2026-11-01) runs one card at a time in the order above, one pull request each. Every
card leaves 1.11p exactly as it was: its 1.11p tests and fixtures give the same results. The class
damage tables (handoff 6.2 and 7.1) are final anchor points since 2026-11-01; C-069 reads them as
data. The live server (silvermere) plays 1.11p and no 1.20 server can be reached: live checks
prove the 1.11p path is unchanged, and the 1.20 path is covered by fixtures built from the
handoff. **Wave 12 is done** when wayfarer behaves exactly as before against a 1.11p server, and
against a 1.20 server detects 1.20 at login, classifies every line of the handoff's section 3,
plans with the 1.20 spells, rests and meditates by the 1.20 rules, and can guard; with tests built
from the handoff's fixtures for each.

## Index (wave 15, the Thrag run)

| Id | Title | Tier | Size | Depends | Review |
|---|---|---|---|---|---|
| [C-072](C-072-typed-move-rehomes.md) | A typed move re-homes the bot where the character arrives, not where it was | B | S | | |
| [C-073](C-073-ignore-list.md) | Monster rules: "ignore" replaces "flee from"; every rule, defaults included, can be removed in the page | B | M | | review |
| [C-074](C-074-party-never-flees-apart.md) | In a party only the leader flees, and it takes the party: a follower never runs on its own | B | M | C-073 | review |
| [C-075](C-075-bosses-first.md) | Bosses first: a boss in the room is the target before its guards, for every member | B | M | C-073 | |
| [C-076](C-076-blank-exit-names.md) | An opened Hidden exit with a blank name: the Labyrinth's `river` east exit is read as there | B | S | | |

Wave 15 (2026-11-04) comes from John's party run to Thrag on the server. C-072, C-073 and C-076 can
run together. C-074 and C-075 come after C-073, one at a time, since both change `fight.rs` or
`flee.rs` and the rules. **Wave 15 is done** when the party walks the Labyrinth past the ooze
without anyone leaving, a follower under its flee line waits for the leader's party flee, John
walks the leader into a room by hand and it stays there after a rest, in Thrag's room
everyone goes for Thrag first, and after `river` the bot knows the Labyrinth's east exit is there.

## Index (wave 16, levers on doors)

| Id | Title | Tier | Size | Depends | Review |
|---|---|---|---|---|---|
| [C-077](C-077-door-levers.md) | Levers on doors: a locked gate a lever opens is routed through, and the walker pulls the lever when the gate refuses | B | S | | |
| [C-078](C-078-key-exits.md) | Key exits as the game words them: the shut door's refusal, `use <key> <dir>`, then `open` | B | S | | |
| [C-079](C-079-errands-beside-the-bot.md) | Errands beside the running bot: they drop the loop or Go to, and the bot keeps fighting | B | M | | |
| [C-080](C-080-party-sysop-goto.md) | Sysop goto for the whole party: a town list in the Parties panel and the tile menu | B | M | C-079 | |
| [C-081](C-081-gear-tab-and-all-settings.md) | Gear is a tab like the others; the settings form shows all settings by default | C | S | | |
| [C-082](C-082-cant-move.md) | Knocked flat or stunned: a refused move stops the leg, not the Go to | B | S | | |
| [C-083](C-083-held-pause-and-backstab.md) | A moment's wait after a knockdown; backstab only while sneaking, then the attack command | B | S | C-082 | |
| [C-084](C-084-look-alike-rooms.md) | Walking among look-alike rooms: vote the first step, and a surprise while unsure is not being lost | B | S | | |
| [C-085](C-085-wrong-copy-of-the-hills.md) | Sure of the wrong copy: a position log, the re-sync's look starts afresh, a contradicted belief looks everywhere, a guessed plan's surprise is not being lost | B | M | C-084 | |
| [C-086](C-086-a-phrase-that-is-only-speech.md) | The hole is 2/487's: holes that cast a teleport, a MegaMud phrase in the wrong look-alike, and a phrase that is only speech | B | S | C-085 | |
| [C-087](C-087-go-panel-persists.md) | The walk bar stays through a Go to: between legs, while the bot fights or plans, with its stop button | C | S | | |
| [C-088](C-088-harness-waits-fail.md) | A test's wait for what never comes fails, with the brain's last words, instead of running on | C | S | | |
| [C-089](C-089-hold-not-a-failed-walk.md) | A leader's hold is not a walk that ended elsewhere: a Go to waits for the party and goes on | C | S | | |
| [C-090](C-090-group-2-is-not-npcs.md) | Monsters the bot missed: montype 2 is a spawn group, not NPCs; movement texts that name their monster; monsters seen fighting the party | C | S | | |
| [C-091](C-091-give-up-later.md) | Give up later: bashes by the door's odds, write-offs that expire, stalemates over ten rounds, legs that get closer are not failures | B | M | | |
| [C-092](C-092-stash-currency-and-loop-map.md) | Stash currency at the loop's first stop, the party's too; the running loop on the map | C | M | | |
| [C-093](C-093-stash-counts-and-sure-room.md) | Stash what is carried now (`i` first, retry on "don't have"), and only in the stop the bot is sure it is in; connect to recover in Silvermere | C | M | C-092 | |
| [C-094](C-094-blind-is-not-a-refusal.md) | Blind is not a refusal; a refused target is skipped in its room, not for the session | B | S | | |
| [C-095](C-095-confusion-retries.md) | A command lost to confusion goes again: every confuse message from the world's data, any command, five tries, then held | B | S | | |
| [C-096](C-096-megamud-monster-defaults.md) | Monster rules are the player's, over defaults from MegaMud's list; a stalemate makes no rule | B | S | C-094 | |
| [C-097](C-097-stash-stats.md) | The stats tab shows the coins stashed this run, and where | B | S | C-093 | |
| [C-098](C-098-flee-dead-ends.md) | Flee runs on, not into a dead end or back along its trail | B | S | | |
| [C-099](C-099-attack-spell-choice.md) | Choose the attack spell a caster fights with, in every mode | B | S | | |
| [C-100](C-100-boss-fight-mode.md) | Boss fight mode: fight in place, never flee or walk, its own casts and hang-up | B | M | C-099 | |
| [C-101](C-101-typed-line-after-stray-text.md) | A typed line goes once the game is quiet after a stray line, not 5 s later | B | S | | |
| [C-102](C-102-collect-items.md) | Collect items: pick up listed items until the character carries a count of each | B | M | | |
| [C-103](C-103-look-into-a-direction.md) | A look into the next room is not a move; an attack said aloud is refused at once | B | S | | |
| [C-104](C-104-one-stop-loop-stash-spin.md) | A one-stop loop held in its stop does not arrive again: no stash round, no clear, many times a second | B | S | | |
| [C-105](C-105-area-spells.md) | Area spells: open on a room of enough monsters with fireball or swarm, with their own mana line, cast limits and choice | B | M | C-099, C-100 | |
| [C-106](C-106-class-badges.md) | A class badge on each tile: whose tile is whose at a glance | B | S | | |
| [C-107](C-107-back-on-at-entry.md) | Back in the realm, the bot goes back on as it was: a server restart or an update no longer leaves it standing | A | S | | |
| [C-108](C-108-afraid-waits.md) | Afraid, held or blind: the bot waits, or walks on blind | A | S | | |
| [C-109](C-109-buff-items.md) | Buff items: a carried item's lasting spell is a blessing, swapped in to use | A | M | C-047 | |
| [C-110](C-110-collect-keys.md) | Collect counts the keys on the key ring | A | S | C-102 | |
| [C-111](C-111-party-after-restart.md) | After a restart the party forms up again before the leader goes on | A | S | C-107 | |
| [C-112](C-112-entry-during-catch-up.md) | An entry during the catch-up puts the bot back after it | A | S | C-107 | |
| [C-113](C-113-party-level-gates.md) | A leader's routes take only the gated exits every follower may take | A | S | C-111 | |
| [C-114](C-114-zoom-a-tile.md) | Alt+Z zooms the focused tile to fill the window | A | S | | |
| [C-115](C-115-party-boss-mode.md) | Boss fight mode on or off for the whole party at once | A | S | C-100 | |
| [C-116](C-116-left-behind.md) | A follower the game left behind, still on the leader's list, walks back | A | S | C-111 | |
| [C-117](C-117-disarm-traps.md) | A character with the traps skill disarms the traps on its route | A | S | | |
| [C-118](C-118-far-levers.md) | A sealed hidden exit is opened by going to its levers elsewhere first | A | M | C-077 | |
| [C-119](C-119-empty-room-commands.md) | A room command that needs an empty room says so when refused | A | S | C-052 | |
| [C-120](C-120-search-for-hidden-exits.md) | A Go to searches for a hidden exit when that is the short way | A | S | C-077, C-118 | |
| [C-121](C-121-party-room-commands.md) | Followers type the leader's room command with it | A | S | C-116 | |
| [C-122](C-122-sneak-retry.md) | A refused sneak is tried again in two seconds, or in the next room | A | S | C-048 | |
| [C-123](C-123-attack-outcomes.md) | Combat numbers by attack: each attack's hit, crit, miss and resist rates | A | S | C-050 | |
| [C-124](C-124-taken-and-monsters.md) | Combat numbers for the blows taken and for each monster fought | A | S | C-123 | |
| [C-125](C-125-combat-zoom.md) | The combat zoom: histograms, each monster, the party side by side, the last hour or day | A | M | C-124 | |
| [C-126](C-126-scrollbar-through-overlays.md) | A tile's scrollbar no longer shows through the full-screen views | A | S | C-125 | |
| [C-127](C-127-follower-in-the-dark.md) | A follower keeps its place in the dark: the game's follow moves advance its belief | A | S | C-108, C-116 | |
| [C-128](C-128-lost-in-the-dark.md) | A move refused in the dark means lost: the walk stops and says so, once | A | S | C-127 | |
| [C-129](C-129-name-colour-tells-alignment.md) | The colour of a name in `Also here:` tells the bot its alignment, and settles a name with two records | A | S | C-090 | |
| [C-130](C-130-keyed-doors-and-gates.md) | A locked door or gate with a key in `exitpar4` is routed through and opened with that key | A | S | C-091, C-118 | |
| [C-131](C-131-blessings-on-party-members.md) | Blessings on party members: a character keeps a lasting spell on another of ours, picked per spell in the Blessings panel | A | M | C-047, C-043, C-109 | |
| [C-132](C-132-attack-last.md) | A party member that attacks last: its attack goes again when another member engages, so it acts after them in the round | A | S | C-039, C-068 | |
| [C-133](C-133-fight-in-the-dark.md) | Never stand still and die in the dark: the bot attacks what hits it by name in a globe of darkness, runs when the attacker is out of reach, and treats a damaging monster spell as an attack | A | S | C-108, C-091 | |
| [C-134](C-134-sneak-when-lost.md) | Sneaking keys off the move, not a change of room, so a sneaker whose position is unknown keeps sneaking instead of walking plain | A | S | C-048, C-122 | |
| [C-135](C-135-sneak-in-the-first-clear-room.md) | A walk that set off unsneaked stops in the first clear room to sneak; a cast that does no damage ends the sneak | A | S | C-048, C-134 | |
| [C-136](C-136-attack-word-that-names-the-target.md) | An attack names the monster it means; a monster the weapon cannot hurt is fought with the spell; a fight in the room holds off a rest and still gets the heals | A | S | C-091, C-133 | |
| [C-137](C-137-party-crossing.md) | A crossing is the party's: it ends for every member at once, once each that went, the leader too, has seen where it landed or the wait is over | A | S | C-121 | |
| [C-138](C-138-prompt-inside-the-chunk.md) | A prompt inside a chunk answers the last line sent: a typed line after a rank change in the same chunk goes once the game is quiet | B | S | C-101 | |
| [C-139](C-139-echo-and-party-meditate.md) | A prompt answers the bot's command only after its echo, a character that meditated never falls back to rest, and a leader's own rest is the party's | B | M | C-045, C-067, C-138 | |
| [C-140](C-140-nudge-for-a-prompt.md) | A running bot sends an empty line for a prompt the game did not show after its last line; a blessing waits a round after any cast | B | S | C-101, C-105 | |
| [C-141](C-141-enter-for-any-missing-prompt.md) | Any line with no prompt after it is answered with an empty line when anything waits for a prompt | B | S | C-140 | |
| [C-142](C-142-evil-warning-and-unsure-flee.md) | An area cast refused for evil warnings is the room's, not the first monster's; a flee not sure of its room goes by a shared way out | B | S | C-105, C-141 | |
| [C-143](C-143-flee-switch.md) | A flee switch: on with Start, a loop or a Go to, off at every entry into the realm; off, it never moves the character to get away; a room that only spawns is nothing to run from | B | M | C-054, C-100, C-142 | |
| [C-144](C-144-guard-row-first-name.md) | A guard's party row with the first name alone is that member's | B | S | C-131 | |
| [C-145](C-145-room-command-levers.md) | A room command that opens an exit is a lever in its room, typed again when it rolls | B | S | C-052, C-077, C-118 | |
| [C-146](C-146-party-rest-tops-up.md) | A party member over its own rest lines but not full rests with the party | B | S | C-045, C-139 | |
| [C-147](C-147-guard-from-party-screen.md) | A PARTY row without a ward ends a guard once a screen has shown one | B | S | C-068, C-144 | |
| [C-148](C-148-bots-back-after-update.md) | A bot logged off for an update goes back on when the new brain finds the session in the realm | B | S | C-107, C-112 | |
| [C-149](C-149-guard-while-resting.md) | A guard is sent while the guard rests or meditates | B | S | C-068, C-147 | |
| [C-150](C-150-hand-start-replaces-kept-bot.md) | What the player starts by hand replaces a bot kept for the next entry | B | S | C-107, C-148 | |
| [C-151](C-151-party-commands-in-a-fight.md) | A fight holds up no party command: guard, its stop and a rank change go during one | B | S | C-068, C-149 | |
| [C-152](C-152-logs-by-day.md) | Logs are kept by day: a closed day is gzipped, days past the window are deleted | B | M | C-004, C-032, C-085 | review |
| [C-153](C-153-boss-keeps-its-opening.md) | A boss gone for with a spell is fought with it: the `*Combat Off*` an attack brings is not the fight's end | B | S | C-075, C-105 | |
| [C-154](C-154-blind-attacks-by-name.md) | Blind, the bot attacks what it can name, as in the dark | B | S | C-108, C-133 | |
| [C-155](C-155-unanswered-move-forgotten.md) | A move the game never answered is forgotten, and a blind spell landing is not a room | B | S | C-082, C-108, C-128 | |
| [C-156](C-156-loop-never-stops-itself.md) | A loop does not stop itself: unsure of its room it walks to find out, and with no stop in reach it waits | B | M | C-037, C-084, C-091, C-128 | |

Wave 16 (2026-11-10) comes from the party's run to Chancellor Annora and on to Rhudaur:
- Go to found no route to Annora (1:1333), because the Monastery's Inner Gate can't be bashed or
  picked and is opened by a lever next door (C-077);
- the walk on from Rhudaur stopped at a Key exit (C-078);
- John asked for errands with the bot on (C-079), a party sysop goto (C-080), gear as a tab and
  all settings shown (C-081).

The five cards go in one pull request.

## Index (wave 31, the numbers under the modern UI)

| Id | Title | Tier | Size | Depends | Review |
|---|---|---|---|---|---|
| [C-157](C-157-spell-texts-by-place.md) | A spell's texts are read by their place (caster, target, room); a strike that names no caster is its own event; damage shields are read | B | M |  | |
| [C-158](C-158-monster-blows-and-verbs.md) | A monster's blow texts come from its melee slots only; a blow on "you" is on the character; openings and misses know verbs of several words | B | M | C-157 | |
| [C-159](C-159-whose-cast.md) | Whose cast it was: a strike that names nobody goes to who started it; a chain is one cast; a weapon's spell and a shield are sources; damage by element | B | L | C-157, C-158, C-161 | |
| [C-160](C-160-fights-record.md) | A record of each fight: its rounds, what was fought, the damage by source, the overkill | B | M | C-159 | |
| [C-161](C-161-combat-switch.md) | A Combat switch: off, the bot attacks nothing and does not fight back, on a loop, a Go to or standing | B | M |  | |
| [C-162](C-162-map-places.md) | Every room has a fixed place on a sheet, worked out once when the world pack is built | B | L |  | |
| [C-163](C-163-map-on-the-wire.md) | The map on the wire: a sheet sent once, the character's position and marks as they change, what a special exit needs, a lair's bosses | B | M | C-162, C-160 | |
| [C-164](C-164-room-occupants.md) | What is in the room with the character, on the wire | C | S | C-163 | |

Wave 31 (2026-12-16) is everything the modern UI ([../11-modern-ui.md](../11-modern-ui.md))
needs that is not the page: the parser and the tally made right about spells
([../12-combat-numbers.md](../12-combat-numbers.md)), the Combat switch, the map's fixed places.
C-157, C-161 and C-162 start together (parser, brain, world: no file in common). C-158 follows
C-157. Then one at a time, since each changes `wayfarer-proto` and its generated files: C-159,
C-160, C-163, C-164 (the dependencies say so, also where nothing of the earlier card is used).
Nothing here waits for the page, and each shows in today's page or the dev
panel. **Wave 31 is done** when `tests/damage_lines.rs` reads every line of
`tests/fixtures/damage-lines/` as its `kind` says; a druid's elemental fury, forked lightning
and a fireball into a full room show in the combat numbers as the plan says, checked against
John's live log; Combat off on a looping character walks it through its stops without a blow
struck back; `import-world` on the stock export gives places that pass `tests/sheets.rs`; and a
character's state names the monsters in its room.

## Index (wave 32, the new page's base)

| Id | Title | Tier | Size | Depends | Review |
|---|---|---|---|---|---|
| [C-165](C-165-themes.md) | Themes: tokens for colour, type and borders; Modern, Cartographer (day and night) and Classic; a switcher | B | M | C-161 | |
| [C-166](C-166-new-shell.md) | The new page's shell, beside today's: a top bar with views, Pause all and a menu for every panel | B | M | C-165 | |
| [C-167](C-167-play-view.md) | The Play view: one to six terminal panes, a roster to pick them, one input line that goes to one, several or the party, Keys mode | B | L | C-166 | |
| [C-168](C-168-pane-controls.md) | The pane's controls: Off, Stay, Route or Boss; Combat and Flee when low; everything else in a menu, and nothing lost | B | M | C-161, C-167 | |
| [C-169](C-169-reader.md) | Reader: a pane can show the game's text as a modern page, and flip back to the terminal | B | M | C-164, C-168 | |

Wave 32 runs **one card at a time, in order**: every card changes the shell, the tokens or the
pane. It starts when C-161 is merged (C-161 adds a switch to today's tile, which C-165 then
moves to tokens) and runs beside the rest of wave 31; C-169 waits for C-164. A wave 31 card
that changes `wayfarer-proto` regenerates the page's protocol types: a UI card under way then
rebases and regenerates, nothing more. Each card's
pull request has its screenshots beside the mock-ups in [../ui-mockups/](../ui-mockups/README.md)
and says what differs. **Wave 32 is done** when John, on `?ui=new`, plays his six characters in
panes with the new controls, types to one, to several and to a party, uses Keys mode in the
stat editor, flips a pane to Reader and back, and switches between the four themes, with
today's page still there untouched under "Old page".

## Index (wave 33, the rest of the new page)

| Id | Title | Tier | Size | Depends | Review |
|---|---|---|---|---|---|
| [C-170](C-170-command-view.md) | The Command view: a card for every character, grouped by party, with the focused one's room, the party's log and its attacks | B | L | C-164, C-168, C-169 | |
| [C-171](C-171-map-panel.md) | The map panel: whole sheets on fixed places, smooth zoom, a card for a room and for a marked exit, skulls on lairs, popped over or pinned | B | L | C-163, C-170 | |
| [C-172](C-172-damage-view.md) | The Damage view: the party's damage per round by source, rounds to kill, where the time goes, the fights | B | M | C-160, C-171 | |
| [C-173](C-173-combat-view.md) | The Combat view: one character's attacks by source and element, what it took, each monster; the stats panel and combat zoom's numbers, all of them | B | M | C-159, C-172 | |
| [C-174](C-174-settings.md) | Settings by what the player is trying to do: eight sections that fit a screen, the HP and mana lines on rulers, search, and where each value comes from | B | L | C-173 | |
| [C-175](C-175-panels-restyled.md) | The other panels in the new page: Parties, Blessings, Gear planner, Accounts, Dev and Help, restyled and one click from the bar | C | M | C-174 | |
| [C-176](C-176-new-page-default.md) | The new page becomes the page: every function of the old one checked off, then the old layout removed | B | M | C-169, C-171, C-175 | |

Wave 33 is also one card at a time, in the order of the ids (the dependencies say the same):
C-170, C-171, C-172, C-173, C-174, C-175, C-176. C-171 needs C-163, C-172 needs C-160 and C-173
needs C-159 from wave 31. **C-176 is not merged on green**: its pull request carries the table
of every control of the old page against the new, and waits for John's go before the old
layout is removed. **Wave 33 is done** when wayfarer opens on Command in the Modern theme, the
map zooms from a room to a region without rearranging, Damage and Combat show the party's
fighting per round, Settings needs no scrolling to find a line, and nothing in today's
`docs/web-ui.md` is something the new page cannot do.

Tier: B Opus, C Sonnet. Size: S under half a day of agent time, M about a day, L two to three
days.

Parallelism, wave 1: C-002, C-003, C-010 and C-011 together after C-001; then C-004; then
C-005 and C-006 together; then C-007, C-008 and C-009 together. Wave 2: C-012, C-014 and
C-015 together; then C-013 and C-016; then C-017 and C-019; then C-018. Wave 3: C-020,
C-021 and C-026 together; then C-022; then C-023; then C-025; then C-024 (C-023, C-025 and
C-024 all edit the UI's keys table, docs and generated protocol files, so they run one at a time).
Wave 4: C-027; then C-029; then C-028; then C-031; then C-030; then C-032 and C-033 together
(every card to C-030 changes the brain's session or modes, so one at a time; C-032's clock
refactor goes last).

**M0 is done** when John opens the browser on his rig, sees one tile per configured
character, each logged on by its logon script, types into them, scrolls back, reloads the
page without anyone being logged off, and stops the gateway with every character logged off
cleanly.

**M1 is done** when the tiles on John's rig show live HP, mana, exp, level and room for a
character in the realm, the dev panel shows the event stream and the unclassified lines with
their rate, the help overlay and resizable tiles work, and John stops and starts the brain
(`scripts/dev/brain.sh`) while nobody is logged off and the headers fill again.

**M2 is done** (with the two pulls) when, on John's rig: the map panel shows the character's
surroundings with the believed room lit, he clicks a room a few steps away and the character
walks there confirming each step, with the route drawn and a stop that works; a generated
loop is listed for the area and walks once; in a room he picks, Start makes the character
fight what comes and rest when low, typing pauses it and `F9` resumes it, and it stops itself
below 30% HP; and `docs/server.md` has been tried end to end on a Linux machine.

**M3 is done** when Thorgrim runs a Wooden Passage loop for thirty minutes on John's rig
(`scripts/live-check.sh --scenario soak`, with and without the Chieftain's room), fights,
rests and flees on his own, survives, the stats tab shows exp per hour and kills, a brain
restart mid-run resumes the loop, John types `st` into the tile without pausing him, and the
run can be replayed afterwards in the browser.
