# 11. The modern UI

Designed with John between 2026-12-09 and 2026-12-16 from mock-ups he reviewed board by board
([ui-mockups/](ui-mockups/README.md)). It replaces the page's layout and look; it removes no
function. `05-ui.md` holds the principles (bot beside the terminal, six characters, typing
beside the bot); this section is what the page becomes. The numbers behind the combat views are
in [12-combat-numbers.md](12-combat-numbers.md). Built by waves 31 to 33
([tasks/README.md](tasks/README.md)).

## Decisions (John)

| Date | Decision |
|---|---|
| 2026-12-14 | Higher information density everywhere. Combat statistics rethought: spell damage, area damage and spells of several elements are shown clearly |
| 2026-12-14 | Boss lairs on the map: a skull, and the boss named on hover |
| 2026-12-15 | No "moments" (records, toasts, badges, streaks) and no end-of-run recap. HP bars animate up and down; nothing pulses |
| 2026-12-16 | Many fights end in one round: the stats default to per-round units, not damage per second |
| 2026-12-16 | A Keys mode stays: typed keys go straight to the game, for the full-screen editors |
| 2026-12-16 | Cards and panes show exp per hour and a mana bar |
| 2026-12-16 | **Modern is the default look; old-school is a theme (Classic).** Classic is styling only: the same layout in the VGA palette and font |
| 2026-12-16 | A third theme beside them (Cartographer, day and night) and a theme switcher |
| 2026-12-16 | The map stays a panel of one character, popped over or pinned from Play or Command. No separate Map view |
| 2026-12-16 | The map zooms smoothly and shows more of the world the further out it goes; it must be "smooth, fast and accurate" |
| 2026-12-16 | No room names on the map. A room and a marked exit each open a card on click |
| 2026-12-16 | Boss fight mode stays exactly as it works today |
| 2026-12-16 | The pane's controls are rethought, "above all else" losing no function. A Combat switch joins them. **Combat off means off: the bot attacks nothing and does not defend itself** |
| 2026-12-16 | The terminal keeps the VGA font. Each pane can flip between the terminal and a modern rendering of the same text |
| 2026-12-16 | Settings are reorganised: today's page is "a big long mess that requires a lot of scrolling and hunting" |
| 2026-12-16 | No room mood (glows, embers). What is in the room with the character is shown, if simple |
| 2026-12-16 | Special exits (doors, keys, hidden, phrases) are shown on the map with what they need |

## What the page is

One top bar and two main views, with the statistics as two more and everything else a panel
or a full-screen view opened from the bar.

| View | What it is for | Mock-ups |
|---|---|---|
| **Command** | Watching everyone: a card per character grouped by party, the focused character's room and merged log, its attacks | `command.png`, `command-groups.png`, `command-map.png`, `command-pinned.png`, `command-alerts.png` |
| **Play** | Playing: one to four terminal panes side by side, a roster to pick them, one input line that goes to one, several or the party | `play.png`, `play-one.png`, `play-keys.png`, `play-party.png` |
| **Damage** | The party's fighting, per round | `damage.png` |
| **Combat** | One character's attacks by source and element | `combat.png` |

The top bar carries the view tabs, the party's exp per hour, **Pause all** (`Shift+F9`; new:
it pauses every running bot, and again puts back the ones it paused) and the menu for the full-screen views that exist today and stay: Parties, Blessings,
Monster rules, the Gear planner, Accounts, the Dev panel, Help, Settings, and the theme
switcher.

### Command

- **Cards.** One per character: name, class and level, HP bar, mana bar when the class has
  mana, exp per hour, time to the next level, the narration line. The bars animate to their new
  length (about 300 ms); nothing else moves.
- **Groups.** Each party is a frame with a header (leader, what it is doing, the party's exp per
  hour): the leader is marked, a member's rank (front, middle, back), guard and attack-last show
  as small tags, a member apart from the party is shown dashed inside the frame with "walking to
  leader". Characters in no party sit in an "On their own" frame. Two parties of two and two
  solo characters is `command-groups.png`.
- **Alerts.** Dead, disconnected, lost, low HP: on the card, in the colour of the state, with
  the same words the narration uses (`command-alerts.png`). No sound, no animation.
- **Focus.** Clicking a card focuses that character: the lower half shows its room (title, who
  and what is here, exits), a merged log of the party's events with damage as chips, and its
  attacks for the run. `Alt+1` to `Alt+6` focus by position, as today.
- A card's controls are the pane header's ([below](#the-panes-controls)), shown on the focused
  card; the mock-up's Command cards were drawn before them and show none.

### Play

- **Roster** on the left, grouped like Command; a tick puts a character on screen. One to six
  panes (the mock-ups show up to four; today's page shows six tiles, so six must fit: three
  across, two down); presets "1 up", "Fighters", "Party", "All".
- **A pane** is the character's terminal (xterm.js, 80 columns, the VGA font, scrollback as
  today) under its header.
- **The input line** is one for the view. It goes to the focused pane; `Send to` widens it to
  the ticked panes or the party. Prefixes address without changing focus: `2:rest`,
  `party:n`, `all:rest`. Typing beside the bot follows `05-ui.md` unchanged.
- **Keys mode** (the pane's **Keys** button, as today; `Ctrl+K` is new): every key typed goes
  to that pane's game, for the full-screen editors and "Hit any key"; the input line shows
  what was sent (`play-keys.png`).
- **Reader.** A pane's body flips between Terminal and Reader (`reader.png`): the same lines
  drawn as text with the app's font, the room as a small card, monsters and exits as chips,
  damage right-aligned. Reader is for reading; Keys mode and any full-screen screen switch the
  pane to Terminal. The terminal is the source of truth: Reader draws from the parser's events
  and shows a line it does not know as plain text.

## The pane's controls

Today's tile has eight controls whose meanings overlap (`docs/web-ui.md` "The bot"). The
header asks three questions and answers each once (`controls.png`, which shows every state
and a table of where each of today's controls went).

1. **What is the bot doing?** One segmented control, exactly one lit:

   | State | Meaning | Today |
   |---|---|---|
   | **Off** | The bot sends nothing | `[║]`, F9 |
   | **Stay** (reads **Follow** for a party follower) | On with no route: heals, blesses, rests and fights where it stands | `[►]`, F9 |
   | **Route** | A loop or a Go to, by name with its stop ("Orc Barracks 53/104"); `✕` drops it (F10). With no route it reads "Route…" and opens the map's loop and Go to | the map's buttons, `[■]` |
   | **Boss** | Boss fight mode, with today's rules: whole party, Shift-click for one, Alt+K | `[-]`/`[☠]` |

   Off keeps a route and shows it paused; clicking it goes on with it.
2. **How does it behave?** Two switches that hold in every state:
   - **Combat.** On: the bot fights as its settings say. Off: it attacks nothing, opens no
     fight and does not fight back; it still heals, rests, walks and flees. It generalises the
     map's "fight on the way" tick, which becomes this switch.
   - **Flee when low.** Today's flee switch with today's rules (on with Start, a loop or a Go
     to; off at every entry into the realm; locked off in Boss).
3. **What is it up to right now?** The narration line, with a dot in the colour of the mode.
   Nothing in the header that is only status looks like a button.

Everything else on today's tile moves without changing: the party chip and **Keys** stay on
the first row with **Map**; errands, sysop goto, log off, minimise and help are the `⋯` menu;
the connection badge and Connect (with "recover in Silvermere") replace the bot's row while the
character is not in the realm. The keys (`F9`, `F10`, `Alt+K`) keep their meaning.

## The map

A panel of the focused character, opened with **Map** (`Alt+M`, as today): popped over the view
(`command-map.png`) or pinned as a side panel (`command-pinned.png`). Go to, loops, walk once
and stop stay in it. What changes is the drawing (`zoom.png`):

- **Fixed positions.** Every room has a place on a sheet, computed once when the world pack is
  built, so the map does not rearrange as the character moves. An experiment over the stock
  world and John's Quicksilver world (the same 26,720 rooms, 62,068 exits) put 97% of exits in
  the cell their direction says, in 559 sheets of which the largest holds 15,276 rooms; 95% of
  rooms are in sheets of 30 or more. Exits that do not fit (1% bent inside a sheet, 1% between
  sheets) are drawn as markers, not lines.
- **Smooth zoom** with the wheel or a pinch, panning by drag. Zoomed in: square rooms on an
  even grid with their glyphs. Zoomed out: dots, then the sheet's shape with area names. The
  panel loads a sheet once and zooms locally; a move sends only the position and what changed.
- **A room's card** on click: kind, what spawns, the shop, the boss, distance, exits, and
  **Go here**, **Add to loop**, **Centre here**. No names on the map itself. (Today a click
  walks there at once; now it is the card's **Go here**, or a double click.)
- **Boss lairs** carry a skull and name their bosses in the card.
- **Special exits** are marked on the edge: a door, a locked door or gate, a hidden exit, a
  phrase or room command, an exit barred to this character (level, class, item, toll). The
  marker's card says what it needs, whether the character has it, and what the bot does there
  ("Opens with the obsidian key: carried"), with **Go through** (`cartographer-night.png`).
- **Other sheets and levels.** An exit that leaves the sheet is a marker naming where it goes;
  clicking it shows that sheet. Up and down are levels of the same sheet, stepped with a
  control beside the zoom; the level above and below show faintly.

## Settings

The same 51 settings and the same three files (this character, this server, my defaults over
the class and style presets), reorganised by what the player is trying to do so that no section
needs scrolling (`settings.png`, `settings-search.png`):

| Section | Holds |
|---|---|
| Staying alive | The HP lines on one ruler: rest below, rest until, flee, hang up, heal |
| Fighting | Attack spell, area spell, the mana lines on a ruler, backstab and sneak |
| Healing and blessings | Heals for self and party, blessings' lines |
| Boss fights | Boss fight mode's own lines |
| Party | Party rests, flees, healing members |
| Coins and items | Collect, stash, bank, sell |
| Travel and the bot | Loops, respawn waits, logging on and off |
| Monster rules | Today's monster rules list |

Search runs across all sections. Essentials or All, "only what's set here", a badge on each
value saying which file it comes from with a reset, and a summary of the section in plain
words. Opening Settings from a pane opens it on that character.

## Themes

One layout, three themes, switched from the top bar and remembered per browser:

| Theme | Look |
|---|---|
| **Modern** (default) | Dark, dense, one accent per state; Inter and JetBrains Mono |
| **Cartographer**, Day and Night | A chart: paper or deep navy, ink lines, sea blue and magenta routes; serif small caps for places (`cartographer.png`, `cartographer-night.png`) |
| **Classic** | The VGA palette, the VGA font and box-drawing borders on the same layout (`classic.png`) |

A theme is a set of tokens (colours, fonts, radii, borders) and a terminal palette. The
terminal keeps the VGA font and the game's sixteen colours in every theme; a theme may remap
those sixteen to fit its background, and Classic uses them unchanged.

## Losing nothing

Every control and panel of today's page has a place in the new one before the old layout goes.
Done by C-176: [c176-checklist.md](c176-checklist.md) checks every one, row by row; John
approved it on the live characters (2026-12-18) and the old layout was removed.

| Today | In the new page |
|---|---|
| Tiles, resizable, minimised, zoomed | Play's panes (one to four), the roster for the rest; Command's cards for all six |
| The tile's bot buttons, flee and boss switches, errands menu, connection badge | The pane's controls, above |
| The status header | The pane's first row and the Command card |
| Map panel, Go to, loops, walk once, "fight on the way" | The map panel; the tick is the Combat switch |
| Stats panel, combat zoom | Damage and Combat views |
| Parties, Blessings, Monster rules, Gear planner, Accounts, Dev, Help, Settings | The same views, restyled, from the top bar |
| The drawer and its seven tabs | The map is its own panel; stats are the Damage and Combat views; the rest open from the top bar |
| Zooming a tile (`Alt+Z`), tile sizes, font size (`Ctrl +`, `Ctrl -`, `Ctrl 0`) | A pane alone ("1 up", `Alt+Z`); the font keys act on the focused pane |
| Every key in `docs/web-ui.md` "Keys" (`?`, `F9`, `F10`, `Alt+K`, `Alt+1` to `Alt+6`, `Alt+M`, `Alt+G`, `Alt+P`, `Alt+B`, `Alt+E`, `Alt+S`, `Alt+T`, `Alt+A`, `Alt+D`) | Unchanged; `Alt+S` opens Combat. New: `Shift+F9`, `Ctrl+K` |

## How it is built

- The new shell is built beside today's page and chosen with a switch in the top bar (and
  `?ui=new`), so every card ships something that can be tried on the live characters while the
  old page still works. The last card (C-176) made it the default and removed the old layout;
  `?ui=old` now says once that the old page is gone and that its look is the Classic theme.
- The protocol grows; nothing is taken from it until the old page is gone.
- The UI cards run one at a time (they share the shell, the tokens and the generated protocol
  files); the brain, parser and world cards of wave 31 run beside them.
- Each UI card checks its screen against its mock-up and says in its pull request what it
  changed from it and why. The mock-ups show intent and density, not pixels; where two boards
  disagree, the later decision in the table above wins.
