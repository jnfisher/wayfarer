# C-176 checklist: the old page's functions on the new page

The first step of [C-176](tasks/C-176-new-page-default.md): a row for every control, key and
panel that [docs/web-ui.md](../web-ui.md) describes for today's (old) page, checked against the
code (`App.svelte`'s `page !== "new"` paths, `Tile.svelte`, `StatsPanel.svelte`,
`CombatZoom.svelte`, `MapPanel.svelte`, `SettingsPanel.svelte`, `KEY_ROWS` in
`ui/src/lib/keys.ts`), with where it lives on the new page (`shell/`, `play/`, `command/`,
`map/`, `damage/`, `combat/`, `settings/`, `NEW_KEY_ROWS`). The **Live tick** column is John's,
ticked on the live characters. The default switch and the removal wait for John's go on this
table.

**Done, approved by John (2026-12-18).** John reviewed the table on the live characters and
said go ("looks great. lets go ahead ... to make this the default"). The blockers below were
closed before that: #23, #73, #20 and #105 by the proposed small fixes (PR #275), and the
old-pack map fallback by adding the places to an old world pack when the brain loads it (PR
#276), so it was removed with the rest (John's choice). The Stats menu item and the combat zoom
went with the removal; the Combat view holds their numbers. The protocol messages listed at the
end are still in the protocol, for a later card.

Status:

- ✅ has a place on the new page (a note says where it differs)
- ◐ **PARTLY — needs John**: some of it has a place, some has not
- ✖ **NO PLACE — needs John**: a blocker
- ⊘ dropped or replaced by decision (`11-modern-ui.md` "Losing nothing", or it is the old layout
  itself): John to confirm

Places are written *view · element · key*. "Menu" is the top bar's Menu. Where a function is on
the new page today through the old components (the Stats panel and its combat zoom, which the
removal takes away), the row names its permanent place in the Combat view and says so.

## Summary

**Blockers: no place on the new page (✖)**

- **#23** The character's total exp (`1,230` in the tile's header). The percent through the level
  is on Command's level bar; the total number is nowhere.
- **#73** A room's number `map:room`: the believed room's in the map's corner, with `(1 of 2)`
  while the brain is not sure, and any room's on hover. The new map shows neither (a room's
  card shows `map:room` only until the card's answer arrives), yet the go box still takes
  `1:1217` typed, so a player has no way to read the number to type.

**Partly (◐)**

- **#59** The drawer sat *beside* the tiles: the dev panel, parties or stats open while every
  terminal kept playing and took typing. On the new page only the map can sit beside the view
  (Pin); every other panel covers the view and makes it inert (no typing, no clicks) until it
  closes, and Settings replaces the view.
- **#105** The stats tab's **refresh** button. The Combat view asks on opening and every minute,
  with no button to ask now.

**Dropped or replaced by decision (⊘), to confirm:** resizing tiles by dragging, double-click
and `Alt+0` (#3-#6, K11-K13); the tile's double-line frame (#15); the narrow-tile header rules
(#29); the drawer's open tab kept across a reload (#60); the **new look** button (#63); the old
map's dashed frames for rooms sharing a cell (#70); the map's global **fight on the way** tick,
now each character's Combat switch (#86); the combat zoom's own close (#121).

**Removal notes (not rows, but they block the removal as the card words it)**

- `MapPanel.svelte` is not only today's drawer map: `map/MapPanel2.svelte` embeds it for a world
  pack built before rooms had places ("An old world pack" in docs/web-ui.md), and the new page
  still asks for `map_view` for that case (`App.svelte`, the `sheetMissing === "no places"`
  effect). Removing it drops the map for old packs. John: keep it as the old-pack fallback, or
  require `wayfarer import-world` and remove it?
- The Stats panel and its combat zoom are in the new page's Menu today (C-175). Removing them
  (the card's "the old stats tab and combat zoom") takes **Stats** out of the Menu; rows
  #100-#121 show the Combat view holds all of it but #105.

**Proposed small fixes on the new page** (not made; for a follow-up or this card after John's go)

1. #23: show `expText(c)` ("1,230 (45%)", `lib/header.ts`) on Command's "to level N" line and as
   the title of the pane's exp per hour.
2. #73: put the believed room's `map:room` (and "1 of N" while unsure) in the map header's
   `where` line, and keep `map:room` under the name on a room's card once it has come.
3. #20: append `rulesBadge(c)` ("1.20", `lib/header.ts`) after the class and level on the pane
   and the card; today only the dev panel's **rules** line says it.
4. #105: a **Refresh** button beside **Reset run** in the Combat view (`client.requestStats`).
5. #77: the old map numbered each room of the walk; the new one draws the walk's line only (the
   walk bar has the steps). Number the walk's rooms close in, if John wants it.

## The table

### A. Tiles and layout

| # | Old page | New page: where | Status | Live tick |
|---|---|---|---|---|
| 1 | One tile per character, laid out by count (1; 1x2; 2x2; 2x3 or 3x2) | Play · a pane per ticked character, one to six (1; 2-3 side by side; 2x2; 3x2). Command · a card for every character | ✅ | |
| 2 | Click a tile to focus it; focused frame light cyan | Play · click in a pane (accent border); Command · click a card; roster · click a row | ✅ | |
| 3 | Drag the line between two tiles: one gets more room | none: pane sizes follow the count; a pane alone with `Alt+Z` or **1 up** | ⊘ | |
| 4 | Double-click a line: equal shares that way | none (nothing to resize) | ⊘ | |
| 5 | `Alt+0`: equal shares both ways | none | ⊘ | |
| 6 | Sizes kept per grid shape (`wayfarer.layout`) | who is on screen kept (`wayfarer.panes`) | ⊘ | |
| 7 | `[▬]` minimise a tile to the dock | Play · pane `⋯` · **Minimise** (unticks it in the roster) | ✅ | |
| 8 | Dock chip: number, name, HP in its colours or `closed`, `►` when the bot plays; click or `Alt+n` brings it back | Roster row: HP bar, exp/h, one word for what it does (Fighting, Paused, Offline, At the menu...); a click puts it back on screen. In Play `Alt+n` counts only panes on screen | ✅ | |
| 9 | Minimised set kept in the browser (`wayfarer.minimized`) | roster ticks kept (`wayfarer.panes`) | ✅ | |
| 10 | `Alt+Z` zooms the focused tile (font up to 40 rows); `Alt+n` zooms another | Play · `Alt+Z` or pane `⋯` · **Show alone**; `Alt+n` shows that pane alone | ✅ (check the font size alone live) | |
| 11 | `Ctrl +`, `Ctrl -`: focused tile's font; a zoomed tile has its own | Play · same keys on the focused pane; alone keeps its own (`fullZooms`) | ✅ | |
| 12 | `Ctrl 0`: back to fit | Play · `Ctrl 0` | ✅ | |
| 13 | Terminal: 80 columns of VGA fitted, 10,000 lines of scrollback, the last 2,000 pieces on opening, selection, wheel | Play · the pane's **Terminal** body (the same `Terminal.svelte`) | ✅ | |
| 14 | No characters: "add them in the accounts tab (Alt+A)" | Command and Play · "No characters yet: add them in Accounts (Alt+A)." | ✅ | |
| 15 | The tile's double-line frame in VGA glyphs (`ui/scripts/frame-check.mjs`) | the Classic theme keeps the VGA font and colours; the frame goes with the tile | ⊘ | |

### B. The tile's header

| # | Old page | New page: where | Status | Live tick |
|---|---|---|---|---|
| 16 | Tile number (for `Alt+n`, `n:`) | Play · the number before the pane's name; Command · the card's number | ✅ | |
| 17 | Class badge: CP437 glyph and three-letter tag in the class colour | Command · the card's glyph in the class colour and the class name; Play · the class name in the class colour (the tag `WAR` is written as the class's name) | ✅ | |
| 18 | Name | Play · pane row 1; Command · card | ✅ | |
| 19 | Level and class (`L3 Warrior`) | Play · pane row 1 (`Warrior 3`); Command · card | ✅ | |
| 20 | Rule set `1.20` after the class | Dev panel (`Alt+D`) · Brain · **rules** line only (fix 3 proposed) | ✅ | |
| 21 | HP bar and numbers, green/yellow/red | Play · pane row 1; Command · card (alerts colour the bar) | ✅ | |
| 22 | Mana bar and numbers; none for a class without mana | Play · pane row 1; Command · card | ✅ | |
| 23 | Exp total and percent through the level (`1,230 (45%)`) | percent: Command · focused character's "to level N" bar. **Total exp: nowhere** | ✖ **NO PLACE — needs John** | |
| 24 | Unknown values `--` | Play · pane `--` | ✅ | |
| 25 | Room title | Play · pane row 3; Command · room bar for the focused character | ✅ | |
| 26 | Server address | Play · pane `⋯` · top line `on host:port` | ✅ | |
| 27 | Session state badge (`connecting` ... `closed`) | Play · pane's state dot (its title is the state); out of the realm the controls row shows the badge; roster word; Command · Offline alert | ✅ | |
| 28 | `no brain` | Play · pane controls row "no brain" | ✅ | |
| 29 | Narrow-tile rules (bars shrink, items drop) | n/a: the pane's header wraps its own way | ⊘ | |
| 30 | Headers fill on opening when a brain is attached | shared (`App.svelte`) | ✅ | |

### C. The bot's controls and the tile's buttons

| # | Old page | New page: where | Status | Live tick |
|---|---|---|---|---|
| 31 | `[►]` start (`F9`) | Play · pane row 2 · **Stay**; Command · focused card's controls | ✅ | |
| 32 | `[║]` off, or pause a route (`F9`) | **Off**; a route is kept and shown "· paused" | ✅ | |
| 33 | `[►]` resume the route | click the paused route | ✅ | |
| 34 | `[■]` drop the route (`F10`) | `✕` on the route, or **Stay** | ✅ | |
| 35 | Narration line in the state's colour, reason on hover | Play · pane row 3 with a state dot, reason on hover; Command · card narration | ✅ | |
| 36 | Paused: yellow "Paused: asked to pause" | Play · pane row 3; the route reads "· paused" | ✅ | |
| 37 | An errand under way replaces the narration | Play · pane row 3 with **Cancel errand** | ✅ | |
| 38 | `[-]` / `[☠]` boss fight mode, party; `Shift`+click one; `Alt+K` | **Boss** on pane row 2 and the focused card; `Shift`+click; `Alt+K` | ✅ | |
| 39 | `[»]` flee switch | **Flee when low** switch | ✅ | |
| 40 | `[⚔]` Combat switch | **Combat** switch | ✅ | |
| 41 | `[▼]` errands: Pick up all, Equip all, Train, Recover death pile, Cancel errand | Play · pane `⋯` (same items, greyed the same) | ✅ | |
| 42 | Spell plan…: rows with `✓`, totals, **buy spells**, `[x]` | Play · pane `⋯` · **Spell plan…**: the plan under the header, **Buy spells**, `✕` | ✅ | |
| 43 | Sysop goto ▸ five towns (the party goes) | Play · pane `⋯` · **Sysop goto**; also the Parties panel | ✅ | |
| 44 | A follower's walking errands say "Leaves X's party first" | Play · pane `⋯` (same `followerErrands`) | ✅ | |
| 45 | `[log off]` | Play · pane `⋯` · **Log off**; controls row **Log off** while connected but not in the realm | ✅ | |
| 46 | `[connect]` | Play · controls row **Connect** out of the realm | ✅ | |
| 47 | `▾` **Connect and recover in Silvermere** | **Connect ▾** | ✅ | |
| 48 | Party chip `★ Leading`, `Following`, `Separated`; title the member's state; click: Leave party | Play · pane row 1 chip; click: leave or join | ✅ | |
| 49 | `[party]` for one in no party: Join X's party | Play · pane row 1 **Party…** | ✅ | |
| 50 | `keys` button: keys straight to the game | Play · pane **Keys**, or `Ctrl+K`; `Esc Esc` back | ✅ | |
| 51 | The tile's input line, `Enter` (empty: just Enter) | Play and Command · the input line, with Typing to and prefixes | ✅ | |
| 52 | `Up`, `Down`: the tile's history | the focused character's history (the same `Histories`) | ✅ | |
| 53 | `?` button on the tile | Play · pane `⋯` · **Help**; Menu · Help; `?` on an empty line | ✅ | |
| 54 | Connection down: said over each terminal | Play and Command · the offline line; the top bar's state | ✅ | |

### D. The bar and the drawer

| # | Old page | New page: where | Status | Live tick |
|---|---|---|---|---|
| 55 | Bar: `wayfarer` | Top bar: the name | ✅ | |
| 56 | `gear` button | Menu · Gear planner; `Alt+E` | ✅ | |
| 57 | `map`, `parties`, `blessings`, `stats`, `settings`, `accounts`, `dev` buttons, the open one lit | Menu · each item, the open one marked | ✅ | |
| 58 | The focused character's name before the tabs while the drawer is open | Stats and Dev panels · the names at the top; Settings · chips; Map · "Map · name" | ✅ | |
| 59 | The drawer sits **beside** the tiles, a third of the window; the tiles refit and keep taking typing | Map only: **Pin** docks it beside the view. Parties, Blessings, Stats, Accounts, Dev, Gear, Help cover the view and make it inert; Settings replaces the view | ◐ **PARTLY — needs John** | |
| 60 | Drawer open and its tab kept across a reload (`wayfarer.dev`) | the dev panel's own tab is still kept; whether a panel is open is not | ⊘ | |
| 61 | `theme` menu | Menu · the theme switcher | ✅ | |
| 62 | Connection state on the bar | Top bar | ✅ | |
| 63 | `new look` button | goes with the old page | ⊘ | |

### E. The map (today's drawer map)

| # | Old page | New page: where | Status | Live tick |
|---|---|---|---|---|
| 64 | Rooms as boxes; the believed room white, double frame | Map panel · the room filled in the accent colour | ✅ | |
| 65 | Candidate rooms framed yellow while unsure | yellow frames (the count: see #73) | ✅ | |
| 66 | Rooms visited framed light grey | a shade lighter | ✅ | |
| 67 | Spawn rooms dim red | dark red | ✅ | |
| 68 | Letters `S T B A L`; `▲ ▼` exits up and down | `S B T A` close in, a lair framed red with a skull; corner triangles | ✅ | |
| 69 | Exits: line, door `+`, hidden dotted, one-way arrow | lines; door bar (yellow locked), ring, diamond, gate triangle, red cross, arrow head | ✅ | |
| 70 | Rooms sharing a cell: dashed frame inside | fixed places; misfit exits as rings at the room's edge | ⊘ | |
| 71 | `level` buttons | `▼` `▲` and "Level N (name on M)" | ✅ | |
| 72 | Follows the character; drag to pan; `centre`; wheel, three sizes | follows; drag; **Centre**; wheel, pinch and Close...Far buttons | ✅ | |
| 73 | `map:room` of the believed room in the corner, `(1 of 2)` while unsure; each room's `map:room` on hover | **nowhere** (the room card shows it only while loading) | ✖ **NO PLACE — needs John** | |
| 74 | "position unknown: re-sync or look" | same text | ✅ | |
| 75 | Hover a room: name, kind, spawns, exits, whether visited | click: the room's card (name, kind, spawns, wares, bank, trainer, bosses and when up, distance, exits); hover tips for marked exits and lairs | ✅ | |
| 76 | Click a room: walk there | the card's **Go here**, or a double click | ✅ | |
| 77 | Walk: green path with each room's step number; bar with destination, step, steps left, commands; **stop** | green line (no step numbers on the rooms, fix 5); the same `WalkBar` with **stop** | ✅ | |
| 78 | Go to between legs: last leg greyed, what the bot does in yellow, **stop** | the same `WalkBar` | ✅ | |
| 79 | The running loop in yellow, stops numbered, the current one light cyan, unticked grey | same, current stop in the accent colour | ✅ | |
| 80 | `go` box (`Alt+G`): names, `map:room` typed, groups `▸`, places, monsters, `far`, `no route` | the same `GoBox`; `Alt+G` or **Route…** on a pane | ✅ | |
| 81 | `?` on a `no route` row | same | ✅ | |
| 82 | `◉` show the room without walking; `centre` back | same; on another sheet too, **Back to name** | ✅ | |
| 83 | Boss lair: **stop short** ticked | go box row and the room's card | ✅ | |
| 84 | `Esc` clears the go box, again closes it | same; `Esc` in the map closes a card, then the panel | ✅ | |
| 85 | Recent places (died, fled, stopped) with nothing typed | same | ✅ | |
| 86 | **fight on the way** tick by `go`: browser-wide, every character's Go tos, changes walks under way (`journey_fight`) | each character's **Combat** switch (per character, not all at once) | ⊘ | |
| 87 | `loops ▸`: 12 nearest, find box, hover or pick draws it, **walk once**, **run**, **stops ▸** ticks with spawn and boss hovers, greyed run with its reason, `▶ 2/3` | the same `LoopsList` | ✅ | |
| 88 | Your own loops: **save as my loop**, **add to loop** from the go box, **My loops**, **delete** | the same list; **Add to loop** on a room's card | ✅ | |
| 89 | A follower's walks off, "Following X: it goes where the party goes" | same | ✅ | |
| 90 | Without a brain: says so | "No brain attached: the map needs one" | ✅ | |
| 91 | Follows the focused tile | follows the focused character | ✅ | |

### F. The parties (`Alt+P`)

| # | Old page | New page: where | Status | Live tick |
|---|---|---|---|---|
| 92 | Party boxes: leader, followers, **save**, **undo**, **delete** (twice), **+ New party** | Menu · Parties, `Alt+P` (the same `PartiesPanel`) | ✅ | |
| 93 | **re-sync**, **re-sync all** | same panel | ✅ | |
| 94 | **sysop goto** per party | same panel | ✅ | |
| 95 | **guards** (1.20) | same panel | ✅ | |
| 96 | **attacks last** | same panel | ✅ | |
| 97 | Each member's state line (joined, rank, doing, HP) | same panel; Command's frames and tags too | ✅ | |

### G. The blessings (`Alt+B`)

| # | Old page | New page: where | Status | Live tick |
|---|---|---|---|---|
| 98 | Ticks per spell, **save**, **undo**, `●` on | Menu · Blessings, `Alt+B` (the same panel) | ✅ | |
| 99 | A spell on other characters, "on Riley", each with `●` | same panel | ✅ | |

### H. The stats (`Alt+S`, the drawer's stats tab)

Today also Menu · Stats (the same `StatsPanel`), which the removal takes away; the permanent
place is the Combat view (`Alt+S`).

| # | Old page | New page: where | Status | Live tick |
|---|---|---|---|---|
| 100 | The run: exp per hour, kills, deaths, flees, rests, exp gained | Combat · The run | ✅ | |
| 101 | The exp line, a bar a minute | Combat · The run's exp line | ✅ | |
| 102 | The last ten runs, the current one cyan | Combat · The run · Last runs | ✅ | |
| 103 | **Reset** the run | Combat · **Reset run** | ✅ | |
| 104 | "run since", how long ago | Combat · The run · since | ✅ | |
| 105 | **refresh** | none: asked on opening and every minute | ◐ **PARTLY — needs John** | |
| 106 | Where the time went | Combat · The run; Damage · Where the time goes | ✅ | |
| 107 | Efficiency: kills an hour, exp a minute fighting, per kill | Combat · The run | ✅ | |
| 108 | "N of the run not seen" | Combat · The run | ✅ | |
| 109 | Coins stashed this run, a line per room | Combat · The run · Stashed | ✅ | |
| 110 | "combat since" and its **Reset** | Combat · top · since and **Reset combat** | ✅ | |
| 111 | Swings, accuracy, crit; the MegaMud table (miss, hit, crit, bs, cast, glance, round, opening, weave) | Combat · Combat tab | ✅ | |
| 112 | By attack (tries, rates, min-max, average, dodges, glanced, damage per mana; dim under 30) | Combat · Sources | ✅ | |
| 113 | Blows taken | Combat · Taken | ✅ | |
| 114 | Killed (by spell), fled, blows for a ward, lowest HP and mana, never woven into | Combat · the numbers on top, Combat tab, Taken | ✅ | |
| 115 | **zoom** | Combat · the view is the zoom's numbers | ✅ | |

### I. The combat zoom

| # | Old page | New page: where | Status | Live tick |
|---|---|---|---|---|
| 116 | Window: since reset, last hour, last 24 h; since when | Combat · top | ✅ | |
| 117 | The party side by side; click a name | Combat · The party; also the member chips at the top | ✅ | |
| 118 | Histogram picked from a list (round, every hit, bs, swing, each spell, taken) | Combat · Histogram | ✅ | |
| 119 | By attack and blows taken | Combat · Sources, Taken | ✅ | |
| 120 | Each monster (kills, rounds a kill, damage a round both ways, hit share, exp a kill) | Combat · Monsters (opens to the same numbers) | ✅ | |
| 121 | **close**, `Esc` | n/a: the Combat view is a view | ⊘ | |

### J. The settings (`Alt+T`)

| # | Old page | New page: where | Status | Live tick |
|---|---|---|---|---|
| 122 | The settings tab on the focused character | Settings view: `Alt+T`, Menu · Settings, pane `⋯` · **Settings…** | ✅ | |
| 123 | Rows grouped (Health, Combat, Spells, Coins, Movement, The bot) | sections by purpose; **Search every setting** | ✅ | |
| 124 | A row: label, control with range, unit, source, help | a setting's card: label, source badge, help, control | ✅ | |
| 125 | `all` (essential only when unticked) | **Essentials** / **All** | ✅ | |
| 126 | Which file: this character, this server, my defaults; its path | **Editing** with path and count | ✅ | |
| 127 | Saved on change; a refusal explained | same | ✅ | |
| 128 | `reset` | **reset** on `set here` | ✅ | |
| 129 | A file changed by hand shows up | same | ✅ | |
| 130 | **Attack spell** list | Fighting section | ✅ | |
| 131 | **Area spell** list | Fighting section | ✅ | |
| 132 | **Collect items** | Coins and items section | ✅ | |
| 133 | Monster rules: list, `x`, **put back**, add | Monster rules section; Menu · Monster rules | ✅ | |

### K. The accounts (`Alt+A`)

| # | Old page | New page: where | Status | Live tick |
|---|---|---|---|---|
| 134 | Servers: id, host, port, preset; **+ Server**; in-use can't delete | Menu · Accounts, `Alt+A` (the same panel) | ✅ | |
| 135 | Characters: name, id, server, user, password (`show`), autostart, state and reason; **+ Character**; **remove** | same panel; a new character gets a card and a roster row | ✅ | |
| 136 | E-mail and gender for a new user | same panel | ✅ | |
| 137 | **Save** (`really save?` naming who hangs up), **revert** | same panel | ✅ | |

### L. The gear planner (`Alt+E`)

| # | Old page | New page: where | Status | Live tick |
|---|---|---|---|---|
| 138 | Opens over the tiles on the focused character; picker; `Alt+E`, `Esc`, `[x] Esc` | Menu · Gear planner, `Alt+E`: over the view, the same component | ✅ | |
| 139 | Header: Monsters (its loop, an area, names), What if, Buffs, score smash, Show filters | same | ✅ | |
| 140 | Table: sort by a heading, best row `★`, colours | same | ✅ | |
| 141 | A row's detail | same | ✅ | |
| 142 | Why there is nothing to score | same | ✅ | |

### M. The dev panel (`Alt+D`)

| # | Old page | New page: where | Status | Live tick |
|---|---|---|---|---|
| 143 | Events: filter, **pause**/**resume**, click for the line | Menu · Dev, `Alt+D` (the same panel), names at the top | ✅ | |
| 144 | Unclassified, the rate, **copy as KB notes** | same | ✅ | |
| 145 | Brain: build, world pack, log, **Re-sync**, **rules** | same | ✅ | |

### N. Help, themes, connection

| # | Old page | New page: where | Status | Live tick |
|---|---|---|---|---|
| 146 | Help overlay: the keys, the state badges, where the files are | Help panel (`?` on an empty line, Menu · Help, pane `⋯`): `NEW_KEY_ROWS`, badges, files | ✅ | |
| 147 | Help closes on `Esc`, `?` again, or a click outside | `Esc`, `?` again, **Esc ✕** (a click outside lands on the inert view and does nothing) | ✅ | |
| 148 | Four themes, kept in `wayfarer.theme` | Menu · theme switcher | ✅ | |
| 149 | Reconnects by itself and fetches what it missed | shared | ✅ | |
| 150 | Asks for the gateway's token once off loopback | shared | ✅ | |

### O. Every row of the old "Keys" table (`KEY_ROWS`)

| # | Old key or control | New page | Status | Live tick |
|---|---|---|---|---|
| K1 | `Enter` in a tile's input line | `Enter` on the input line | ✅ | |
| K2 | `Up`, `Down` in the input line | same, the focused character's history | ✅ | |
| K3 | `keys` button | pane **Keys** | ✅ | |
| K4 | `Ctrl+K`, a pane's Keys | same | ✅ | |
| K5 | `2:`, `kas:`, `party:`, `all:` | same | ✅ | |
| K6 | Keypad with Num Lock off | same | ✅ | |
| K7 | `Alt+1` to `Alt+6` | the card or pane of that number | ✅ | |
| K8 | `Alt+Z` | the focused pane alone | ✅ | |
| K9 | `Ctrl +`, `Ctrl -` | the focused pane's font | ✅ | |
| K10 | `Ctrl 0` | back to fit | ✅ | |
| K11 | Drag the line between tiles | none | ⊘ | |
| K12 | Double-click a line | none | ⊘ | |
| K13 | `Alt+0` | none | ⊘ | |
| K14 | `?` on an empty line, `?` button | `?` on an empty line, Menu · Help, pane `⋯` · Help | ✅ | |
| K15 | `Esc`, `?` again, a click outside | see #147 | ✅ | |
| K16 | `Alt+M`, `map` button | `Alt+M`, pane **Map**, Menu · Map, **Map · M** on Command | ✅ | |
| K17 | Click a room on the map | room card **Go here**, double click | ✅ | |
| K18 | `Alt+G`, `go` button | `Alt+G`, **Route…** | ✅ | |
| K19 | `Up`, `Down`, `Enter` in the go box | same | ✅ | |
| K20 | `◉` on the chosen row | same | ✅ | |
| K21 | `?` on a `no route` row | same | ✅ | |
| K22 | `Esc` in the go box | same | ✅ | |
| K23 | Mouse wheel, drag on the map | wheel, pinch, drag, zoom buttons | ✅ | |
| K24 | `loops`, beside `go` | same | ✅ | |
| K25 | `Alt+P`, `parties` button | `Alt+P`, Menu · Parties | ✅ | |
| K26 | The party chip | pane row 1 chip | ✅ | |
| K27 | `Alt+B`, `blessings` button | `Alt+B`, Menu · Blessings | ✅ | |
| K28 | `Alt+E`, `gear` button | `Alt+E`, Menu · Gear planner | ✅ | |
| K29 | Sort and open rows in the gear planner | same | ✅ | |
| K30 | `F10`, `[■]` | `F10`, `✕` on the route, **Stay** | ✅ | |
| K31 | `F9`, `[║]`, `[►]` | `F9`, **Off**, **Stay**, the paused route | ✅ | |
| K32 | `Shift+F9`, Pause all | same | ✅ | |
| K33 | `Alt+K`, `[-]`/`[☠]` | `Alt+K`, **Boss** | ✅ | |
| K34 | `Alt+S`, `stats` button | `Alt+S`: the Combat view (the plan's choice); Menu · Stats today | ✅ | |
| K35 | `Alt+T`, `settings` button | `Alt+T`, Menu · Settings, pane `⋯` · Settings… | ✅ | |
| K36 | `Alt+A`, `accounts` button | `Alt+A`, Menu · Accounts | ✅ | |
| K37 | `Alt+D`, `dev` button | `Alt+D`, Menu · Dev | ✅ | |

187 rows: 150 controls and panels, 37 keys. ✅ 169, ◐ 2, ✖ 2, ⊘ 14.

## Protocol messages only the old page uses (for a later card to retire)

- `journey_fight` (`client.journeyFight`): only today's map's **fight on the way** tick.
- `walk_to`'s `fight` field: only today's map passes it; the new page leaves it out (on), and the
  Combat switch (`set_combat`) does the job.
- `map_request` with a radius and its `map_view` answer (`MapView`, the brain's layout around
  the character, with `center` for `◉`): today's drawer map, and on the new page **only** the
  fallback for a world pack built before places (`MapPanel.svelte` inside `MapPanel2.svelte`).
  It can go only if that fallback goes (see "Removal notes").
