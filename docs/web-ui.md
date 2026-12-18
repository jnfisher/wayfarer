# The web UI

`wayfarer gateway` serves the web UI at its address (default `http://127.0.0.1:7373/`) once it
is built (`npm --prefix ui ci && npm --prefix ui run build`, which writes `ui/dist/`).

One page (`docs/plan/11-modern-ui.md`): a top bar with four views, **Command**, **Play**,
**Damage** and **Combat**; a map panel beside or over the view; the settings as a view of
their own; and the panels (Parties, Blessings, the gear planner, Accounts, Dev, Help) over the
view. It opens on Command in the Modern theme, or in the theme this browser chose (Classic, the
old page's look, among them; "Themes" below).

![Command: a card for every character, grouped by party, with the focused one's room, log and attacks](images/web-ui-command.png)

## The top bar

- **The name**, then **the views**: **Command** (first, where the page opens), **Play**,
  **Damage** and **Combat**. Switching between them keeps every terminal and its scrollback,
  and puts away a panel open over the view.
- **Whether the gateway is connected.**
- **The party's exp per hour**: the sum of the run rates of every character in the realm, with
  a small line of the last hour (sampled every minute while the page is open).
- **Pause all** (`Shift+F9`) pauses every bot that is running, as `F9` does for one, and then
  reads `Resume 4` (as many as it paused). Pressed again, it resumes exactly those, as `F9`
  would, and only those it still holds: a bot you resumed or stopped by hand in between is left
  as it is. A bot with a loop or Go to is held while paused and resumed; one with neither is
  turned off by the pause (`F9` does the same), so it is held while off and started again. One
  such bot you turn off by hand in between looks the same, and is started too. It is greyed
  while no bot runs and it holds none.
- **The menu**: Map, Parties, Blessings, Monster rules, Gear planner, Settings, Accounts, Dev
  and Help; then the theme switcher. The map has a panel of its own ("The map"); Settings and
  Monster rules open the settings view ("The settings"; Monster rules at its section of that
  name); the rest open over the view ("The panels"). The item open now is marked. With the
  menu open, `Esc` closes the menu only.

An address from before (C-176) still works: `?ui=new` is the page there is, and `?ui=old`, or a
browser that had chosen the old page, says once "The old page is gone: its look is the Classic
theme.", with **Use Classic** beside it, and shows this page.

## Command

The page opens here: one screen to watch everyone. It has no terminals; a **double click**
on a card opens Play on that character alone.

**Cards.** One per character: its class badge, its name (★ on a party's leader), class and
level with the rule-set badge after them on a 1.20 server (`Warrior 36 1.20`), its number (what `Alt+n` and `n:` name); the HP bar and numbers; the mana bar and numbers
when the class has mana (a Warrior's card has none); the run's exp per hour and the next level at
this pace ("L39 in 6 m", left out while it is not known: no run, or no exp yet); under it the
total exp and how far through the level (`Exp 1,230 (45%)`); the narration
line, the bot's own words (the reason on hover); and small tags: "guards Replay1", "guarded by
Waychecka", "attacks last", the rank. The bars move to their new length over about 300 ms;
nothing pulses, and there are no toasts, records or streaks.

**Frames.** Each party is a frame headed "Party · Elsabet leads · Lava Cavern · both together"
(the leader, then its loop and stop, its Go to, or its room, then who is together) with the
party's exp per hour, its members' run rates summed. Its cards are in rank order, front to
back, the leader first among equals and members with no rank after them. A member apart from
its leader is last, drawn dashed, with where it is ("walking to Elsabet · 2 rooms N"), and the
header says "4 of 5 together · Thorne separated"; a dead, hung-up or disconnected member is
named there too. Characters in no party are in a dashed frame, "On their own". Frames wrap;
six cards fit one row at 1440 pixels wide.

**Alerts** change the card, not the page. The card takes the state's colour on its edge and HP
bar, a line under the narration names the state, and the narration says what happened in the
brain's own words. No sound.

| Alert | When | Colour |
|---|---|---|
| Dying, Died | HP below zero; or the bot stopped because the character was killed | danger |
| Hung up | The bot hung up at its line | danger |
| Connection lost, Offline | The connection dropped and is retried; or it is closed (the card is dimmed and dashed) | danger; off |
| Lost | The brain says it is lost ("lost in the dark", "lost the way"), or the party has the member lost in the dark | warning |
| Under its flee line | HP under `health.flee_below_hp`, which the page asks each character's settings for while Command shows, while Flee when low is on (not in Boss) | fleeing |

**Focus.** A click on a card, or `Alt+1` to `Alt+6` for the card of that number, focuses it;
the focused card has the accent border and carries the pane's controls ("The pane's controls"
below) under its narration; the others show none. Focusing a card does not change who is on
screen in Play. Below the cards, for the character in focus:

- **The room**: its title; what kind of room it is in a few words, from what the brain knows
  ("a lair of fire giant · 4 inside", "spawns orc, goblin · nothing inside", "a shop"); who and
  what is here as chips (hostile monsters in the fighting colour, the one being fought filled,
  ☠ on a boss, our own characters in the party colour, items and coins on the floor); the
  exits; and **Map · M**, the map panel on the character. The bar looks the same in every room.
- **The party's log**: the last lines that matter from every member of the focused
  character's party (the character alone, out of one), by the time they arrived, newest at the
  bottom: kills and exp, the blows each member took, the blows it landed (misses left out) and
  its casts with their amounts as chips (an
  element's mark on each where the combat numbers know the spell's element), heals, loot,
  deaths, and the brain's notices (flees among them). Each member's own lines are its own; a
  line the whole room sees (a monster's death, coins dropped, a spell's strike that names no
  caster) is shown once (another member's copy arriving within two seconds is the same line; a
member's own repeat, two rats dying in one round, is two). An area cast shows the one amount the game showed. A line the log
  does not know is left out; the terminal (Play) has everything. The log holds what arrived
  since the page was opened. It stays at the bottom while you are there.
- **Its attacks**: each source by its share of the character's damage (casts by name, the
  swing, a weapon's spell), with its average per cast (a chain's links summed) or per swing
  (misses among them), a bar coloured by element, and for an area spell an estimate across the
  room, marked as one, apart from the numbers. They count since the combat numbers were last
  reset (**Reset combat** in the Combat view). Above them, the damage per round; under them, the bar to the next
  level with the time to it at this pace.

**The input line** at the bottom is Play's, sending to the focused character with the same
prefixes; `2:rest` names the second card. **Typing to** reads **focused card**, **every card**
(those with a connection; an offline card is skipped) or **whole party**.

## Play

For playing. Each character on screen has a **pane**: its terminal under a header. The
terminal is always 80 columns wide, in the IBM VGA 8x16 font and the game's sixteen colours,
sized so the 80 columns fill the pane ("fit to pane"); `Ctrl +` and `Ctrl -` make the focused
pane's font larger or smaller and `Ctrl 0` goes back to fit. It keeps 10,000 lines of
scrollback (mouse wheel) and its selection, and when the page opens it already shows the last
2,000 pieces of output from the gateway's log. The terminal is the character's for as long as
the page is open: taking a pane off screen, or switching views, keeps its scrollback.

**Who is on screen.** The roster, on the left of Play, lists every character, grouped by party (the leader
first, marked ★) with those in no party under "On their own". Each row has a small HP bar, the
character's exp per hour for its run and one word for what it is doing (Fighting, Resting,
Healing, Walking, Waiting, Paused, Manual with the bot off, or Offline, Connecting, At the
menu, Reconnecting when it is not in the realm). Its ticks choose, one to six, in the roster's order (by party,
the leader first, then those on their own). One pane fills the view; two and three sit side
by side; four is two by two; five and six are three across and two down. The last pane can't
be unticked. Under the roster:

| Preset | On screen |
|---|---|
| **1 up** | The focused character |
| **Fighters** | Those in a fight or on a loop (the focused character, if nobody is) |
| **Party** | The focused character's party (the character alone, out of one) |
| **All** | Everyone, six at most |

The choice is kept in this browser's `localStorage` under `wayfarer.panes`; a character the
gateway no longer lists drops out of it. Clicking a roster row focuses that character, and
puts it on screen if it was not.

**Focus.** A click in a pane, or `Alt+1` to `Alt+6` for the pane of that number (the small
number before its name), focuses it; the focused pane has the accent border. `Alt+Z` shows the
focused pane alone, and again every pane (the `⋯` menu does the same); the font grows only as
far as still shows 40 rows, so more of the game's text is on screen than at 80 columns across
the whole window. The font keys act on the focused pane, alone or not, and a pane alone keeps
its own size apart.

**The pane's header** has three rows:

1. A dot in the colour of what the bot is doing (running, fighting, resting, paused, off; or
   the connection, out of the realm), the pane's number, the name, class and level, the
   class badge, the rule-set badge on a 1.20 server (`1.20`, below), the HP bar and numbers, the
   mana bar and numbers when the class has mana, the run's exp per hour (its hover gives the
   total exp and how far through the level, `total exp 1,230 (45%)`), the
   party chip (`Leading 4`, `Following Elsabet`, `Separated`; a click leaves the party or
   joins one, "The parties"), **Reader** or **Terminal** (the pane's body, below),
   **Map** (the map panel on this character), **Keys** and `⋯`.
2. The pane's controls (below).
3. The room's title and the narration line, with a dot in the colour of the bot's state; the
   reason on hover. An errand under way shows there instead, with **Cancel errand**.

The bars move to their new length over about 300 ms; nothing blinks or pulses.

**The class badge** (C-106), on a pane's header and a Command card, tells the characters apart
at a glance whatever they are called: a block with a CP437 glyph and a three-letter tag in the
class's own colour, one of the 15 game colours (all but black) for each of the 15 classes,
black text on the bright ones and white on the dark (`ui/src/lib/classes.ts`). It shows once
the class is known (the status screen).

| Badge | Class | Colour | | Badge | Class | Colour |
|---|---|---|---|---|---|---|
| `♠ WAR` | Warrior | light red | | `♫ BRD` | Bard | brown |
| `¥ WIT` | Witchunter | yellow | | `○ GYP` | Gypsy | magenta |
| `± PAL` | Paladin | light cyan | | `Φ WLK` | Warlock | red |
| `+ CLR` | Cleric | light blue | | `☼ MAG` | Mage | light magenta |
| `Ω PRI` | Priest | white | | `♣ DRU` | Druid | light green |
| `♥ MIS` | Missionary | light grey | | `↑ RNG` | Ranger | green |
| `• NIN` | Ninja | dark grey | | `∞ MYS` | Mystic | cyan |
| `$ THF` | Thief | blue | | | | |

**The rule set** follows the class and level once the brain knows the server plays
Quicksilver 1.20: `1.20`. Nothing shows on a stock 1.11p server or while the brain is still
finding out (it plays as 1.11p meanwhile; the dev panel's **rules** line says which)
(docs/brain.md "Rule sets").

**HP and mana** maxima come from the status screen, which the brain asks for when it re-syncs
(the game's prompt has none), so until then a bar is empty and its maximum shows `--`. A
character with no mana (a Warrior, a Witchunter: its prompt is `[HP=..]:` alone) has no mana
bar. Without a brain attached a pane shows its name, the connection's state and its terminal.
A page that opens or reconnects while a brain is attached asks it for every character's state,
so the headers fill at once.

**The input line** is one, under the panes. It sends to the focused character: `Enter` sends (an empty line sends just Enter), `Up` and `Down` go through
the focused character's own history, and `?` on an empty line opens the help (wayfarer's
help only, never the game's; a `?` typed after other text is sent to the game as text). A line typed beside a running bot goes between its commands; a
move ends its loop or Go to ("The pane's controls" below). On an empty line the keypad, with Num Lock off,
walks: 8 north, 2 south, 4 west, 6 east, 7, 9, 1 and 3 the diagonals.

**Typing to** widens it: **focused pane**, **everyone shown**, or **whole party** (the focused
character's). Who the line will reach is named beside it as you type. A prefix addresses one
line without changing anything:

| Typed | Goes to |
|---|---|
| `2:rest` | The second pane on screen |
| `kas:n` | The one character whose name starts `kas` (any case) |
| `party:n` | The focused character's party |
| `all:rest` | Every character in the realm |
| `\2:rest` | The line `2:rest`, by the reach, never read as a prefix |

A prefix is one only when the text before the first colon is a pane's number, `party`, `all`,
or the start of exactly one name; anything else (`ka:n` with Kara and Kasimir both on, a line
with a space before its colon) is sent as typed. A line to several goes to each as if typed in
its own line, a moment (150 ms) apart in the roster's order. Each character gets its lines in
the order they were typed, whoever else they went to: a line waits behind that character's
lines still on their way, and so do keys typed in keys mode. A line is kept, without its
prefix, in the history of each character it went to. A line that reaches nobody stays in the
input line, and the hint says so.

**Keys mode** (a pane's **Keys**, or `Ctrl+K` for the focused pane; not while typing in
another text box, such as the map's go box): what is typed goes to that pane's
game key by key, for the character editor and `Hit any key`. The pane's
border turns the warning colour with a **KEYS** tag, and the input line says "keys go to
Kasimir: Esc Esc or Keys to leave" and shows the keys sent. `Esc` goes to the game; a second
`Esc` straight after it leaves keys mode instead. One pane at a time: focusing another pane
leaves it too.

### Reader

A pane's body is its terminal or **Reader**, switched on the header's first row and kept per
character in this browser (`localStorage`, `wayfarer.reader`; Terminal until chosen). Reader
shows the same game as a page in the theme's own type, drawn from the parser's events (the
ones the dev panel lists) in the order they came, one row a line:

| The game's line | In Reader |
|---|---|
| A room (title, description, `Also here:`, items and light, exits) | A card: the title as a heading, the description folded to two lines with **more**, who is here and the exits as chips. The newest card, when it is the room the character is in, takes who is here from the brain (C-164): hostile monsters in the danger colour, a boss with `☠`, players dashed |
| A blow or a cast: yours, a monster's, another player's | Its words, with the amount right-aligned in the colour of who took it: the danger colour for you, the good colour for a monster, the warning colour for another player; `✦` marks a spell's (or a damage shield's) amount. A miss, dodge or glance is dimmed and has no amount |
| Talk: says, gossips, telepaths, broadcasts, yells, and any other talk the parser reads with a speaker and words | The speaker's name in bold, how it was said, then the words |
| Your commands (the bot's and yours, as the game echoed them) | `› sw`, on a line of their own |
| `*Combat Engaged*`, `*Combat Off*` | A rule across the page |
| A death (yours or a monster's), exp gained, loot and coins | The line as the game wrote it, with a dot in the colour of death, exp or loot |
| A line Reader has no drawing for, an event name it has never seen included | The line's text in the game's colours (the theme's sixteen), carried from the line before as the terminal carries them |

Nothing the game sent is dropped or moved; the prompt is not drawn (the header shows HP and
mana). Reader starts with what the page holds of the character's events, the last 2,000 the
dev panel keeps, under "Earlier lines are in Terminal". The header, the input line and the bot
are the same whichever body is shown, and the terminal carries on underneath.

**Back to Terminal by itself** in keys mode, and when the game clears the screen or places the
cursor (the BBS's menus, the full-screen editors): the pane shows its terminal with "Reader
paused: full-screen" (or "keys mode") at the top right, and **Reader** on the switch struck
through, and goes back to Reader at the next prompt, when the pane scrolls again. The brain
tells the page of such a screen with a `screen` event ([protocol.md](protocol.md)); the page
never reads the terminal's bytes.

Not drawn yet: the element of a spell's amount (the events do not carry it; the combat numbers
do).

### The pane's controls

The header's second row answers "what is the bot doing?" with one control and "how does it
behave?" with two switches. Everything else is in `⋯`.

**One control, exactly one lit:**

| State | What it means | A click on it |
|---|---|---|
| **Off** | The bot sends nothing: you play | Pauses (`F9`). A loop or Go to is kept and shown "· paused"; a click here ends boss fight mode, which is kept only when the bot is turned off with `F9` |
| **Stay** (**Follow** for a party follower) | On with no route: it heals, blesses, rests and fights where it stands | Off: starts it (`F9`; a kept route is dropped first). On a route: drops the route and stays on (`F10`) |
| The route | A loop, "⟳ Orc Barracks 53/104", or a Go to, "→ Newhaven, Arena" | Paused: goes on with it (`F9`). `✕` drops it (`F10`): the bot stays on, or stays off if it was off. With no route it reads **Route…** and opens the map on its loops and Go to box (as `Alt+G`) |
| **Boss** | Boss fight mode: it fights where it stands, never flees or walks, casts no blessings, and hangs up at its own line ([brain.md](brain.md) "Boss fight mode") | Turns it on for the whole party; `Shift`+click for this character alone (`Alt+K`). Kept while off: goes on with it |

From **Boss**, clicking another state turns boss fight mode off the same way (the party, or
`Shift` for one) and then does what that state does: **Stay** plays on where it stands, **Off**
pauses, **Route…** opens the map.

**Two switches**, to the right, in every state: **Combat** (off, the bot attacks nothing and
does not fight back; a Go to that fights nothing on the way shows it off) and **Flee when
low** (on with Start, a loop or a Go to, off at every entry into the realm; struck through and
locked in boss fight mode, the reason on hover). Hovering either says what it does now.

**`⋯`** has the game server's address at the top, then the errands: **Pick up all**,
**Equip all**, **Train**, **Recover death pile** (greyed with no death on record), **Spell
plan…**, **Cancel errand** (greyed with none under way); an errand under way greys the others,
and a follower's walking errands say it leaves the party first. Then **Sysop goto** with its
towns (the whole party goes), **Log off**, **Settings…** (`Alt+T`: the settings view on this
character, "The settings" below), **Show alone** (`Alt+Z`), **Minimise** (takes the
pane off screen; the roster puts it back) and **Help** (`?`).

**Not in the realm** the row gives way to the connection's badge and **Connect**, with
"Connect and recover in Silvermere" on its `▾`, or **Log off** while it is connected but not yet
in. Back in the realm the controls return as they were.

`F9`, `F10` and `Alt+K` act on the focused pane (the focused card on Command).

**What the bot does.** The bot is **on or off**, and it may have a **route**: a loop it runs,
or a Go to (a room on the map, a row of the go box, a loop's `walk once`) it has not finished
([brain.md](brain.md) "The bot's states"). **Stay** plays the character where it stands: it
fights what comes, keeps auto-combat on, rests when HP is low (in the nearest quiet room if
this one spawns, then walks back), and flees below its flee line to a room where nothing
spawns, rests there and walks back; when a monster follows it through every room it turns and
fights it ([brain.md](brain.md) "Flee"). **A Go to or a loop** turns the bot on whatever it
was: at the end of a Go to it plays where it arrived. `✕` on the route, or **stop** under the
map, ends it: a bot that is on plays on where it is, one that is paused stays off. **Typing
beside it**: a line goes between the bot's commands and does not pause it (`gossip hi`, `st`,
`rest`, `a rat`); a move you type (`n`), or keys in keys mode, ends its loop or Go to, and it
plays on wherever you take the character ([brain.md](brain.md) "Typing beside the bot").
Hovering the narration line shows why the bot stopped or paused.

**Boss fight mode** turns on for every member of the party together (C-115), `Shift`+click for
one; turning it on stops a loop or Go to and starts a stopped bot. **Combat** off: the bot
attacks nothing and does not fight back, standing, on a loop or on a Go to, and breaks off a
fight under way; it still heals, rests, walks and flees. It is each character's own and stays
as the player left it (Start, a loop and a Go to do not change it; it comes back after a
restart) (C-161). **Flee when low** is the flee switch (C-143, [brain.md](brain.md) "Flee").

**The errands** (C-079): **Pick up all** takes the coins and the items on the floor, copper
included; **Equip all** wears and wields what is carried, into empty slots only (nothing worn
is replaced); **Train** walks to the right trainer and trains levels, and stays there so you can
train stats; **Recover death pile** walks to where the character last died, on a 1.20 server
`loot`s the corpse first, then picks up and equips. **Spell plan…** lists the spells the class
could learn and the character lacks, each at its best shop with the price in coins, the steps
there and a tick (`✓`) where the cash on hand still covers it, then what the cash buys now and
what all of them cost; spells above the character's level are greyed ("needs level 9"). Under
the plan, **buy spells** runs the shopping errand: it draws money from the Bank of Godfrey in
Silvermere if the cash falls short, walks to the shops, buys what the money covers (the
cheapest first) and reads the scrolls ([brain.md](brain.md) "Buying spells"). The errands work
with the bot running too: its loop or Go to stops, and it keeps running beside the errand,
fighting what comes. The narration line shows what the errand is doing, and a notice says what
it did ([brain.md](brain.md) "Errands"). **Sysop goto** teleports the character's whole party,
or the character alone out of one, to one of the five towns ([brain.md](brain.md) "Sysop goto").

**Connecting and logging off.** **Log off** logs the character off cleanly, as the gateway
does when it stops (the brain is told and stops the bot first), and the session stays closed,
not reconnected, until **Connect**, which opens the connection and runs the logon again. A
hung-up character stays `closed` when the gateway restarts, until you connect it; after a
hang-up (`health.hangup`, [brain.md](brain.md) "Flee") the pane shows `closed` the same way.
**Connect and recover in Silvermere** (C-093), on Connect's `▾`: for a character hung up nearly
dead, it connects with the bot left stopped, so it does not hang up again, and sends
`sysop goto silvermere` at the first prompt ([brain.md](brain.md) "Sysop goto").

## Whose numbers: Damage and Combat

Damage and Combat choose whose fights they show themselves, apart from Play's focus, and share
the choice: moving between the two stays on the same group. It is kept between page loads.

- **All**, one pill per party (`Aria's party`) and one per character in no party, in that
  order; a party's members are a second row. A dot marks a pill whose character is fighting
  now (`in_combat`).
- **Follow Play**: on, the views show the group of the character focused in Play (as they did
  before they had pills); pressing a pill turns it off. `Alt+1` to `Alt+6` focus a character
  as on Command, and with Follow Play off also move the pills to it. The map keeps following
  Play.
- **Play ↗**, beside the pills, and a double click on a pill show that character in Play (a
  party's: its leader), putting its pane on screen.
- A party that breaks up or a character that joins one moves the choice with the member; a
  group with nobody left shows All.
- **All** shows one card, **Every group**: for each party and each character in no party, the
  damage per round (per second with that unit) over the rounds it fought, rounds to clear a
  room on average, the fights, and the members' exp per hour (their runs, whatever the
  window), the members beneath with their damage per round and share; a total row adds them
  up (the groups fight apart). Names show that group or member; **Play ↗** shows it in Play.
  The window is the view's: in Damage each group's own run or last ten minutes; in Combat the
  last hour or day, or since the earliest combat reset of the group's members.

## Damage

How the party fights (`docs/plan/12-combat-numbers.md` "Fights, and units"). Many fights end
in one round, so damage per second across a fight is noise: the view counts **per round** by
default. **per second** is the same number over the round's length (5 s, from the brain's
answer); the shares, the rounds and the fights do not change with it.

**Whose fights** (shared with Combat, "Whose numbers" below): **All**, then one pill per
party and one per character in no party, a dot on any whose character is fighting now. A
party's members are a second row, **Party** first for the whole party. Which:
**This fight** (the meter on the fight going on, or the last one over; the rest of the view on
the last ten minutes), **Last 10 min**, or **This run** (from the start of the earliest
member's run; every fight kept, with no run), and the units: both apply to every pill and are
kept between page loads. The view asks the brain every 15 s (5 s on This
fight) and each member's run time every minute while it shows. A party fight is the members'
rows joined ([brain.md](brain.md) "The fights record").

- **The party meter**: a bar per member, split by the kind of source (area spells, single
  spells, a weapon's or item's spells, swings with backstabs and openings, weaves, shields),
  scaled to the top member; its damage per round, its share of the party's, and the damage it
  took per round. The party's total is above. It is counted over the rounds in a fight only
  (each party fight once), and says how much of the window that was ("in combat only · 1 h 6 m
  of 1 h 42 m").
- **Damage per round over time**: stacked by member in one-minute steps (a long run's minutes
  are summed into steps of several, at most 120 on the chart), each step the damage of the
  fights that started in it over their rounds. A step with no fight has no point: the bands
  join their neighbours. A dashed line marks where the party moved to another area (a room's
  name up to its first comma) and where a member fled or died.
- **One-round fights**, grouped by what the room held (the brain's grouping: `3–4 magma worm`
  for three or four): how many times, damage per fight, damage per kill, the overkill as a
  share of the damage, who opened with what (`Elsabet earthquake`, `Waychecka 2 swings`) and
  the exp per fight. Their worth is damage per kill and overkill, not a rate.
- **Longer fights**, the newest 200 of two rounds or more: when, against what, the rounds, the
  damage per round, the member that did the most (with its own per round, in a party), the
  damage taken, and how it ended (cleared, `Thorne fled at 27%`, died, left).
- **Rounds to clear a room**: the share of the fights that took one round, two, three to five,
  six or more.
- **Where the time goes**: resting, walking, waiting, fighting (fleeing with it) and upkeep,
  the members' run time summed (paused and away left out), with one sentence on what it means
  for the pace: when fighting is under half of it, the time between fights sets the pace more
  than damage does.

**Estimates** are marked "about" and their tooltip says why: an area spell's line shows the
first monster's amount only, so its damage counted once for each monster in the room at the
cast is shown beside the seen figure ("142 about 248"), never in a total; and an overkill known
for only some of a group's fights (the rest had an area spell, two monsters of a name, or one
whose hit points the pack lacks) reads "about 46%". What the game never shows (lasting damage,
spells whose text has no number) is said once at the foot; healing is not counted yet. With
no fights the panels show their frames with "No fights yet."

## Combat

How one character fights (`docs/plan/12-combat-numbers.md` "The model"), laid out so that a
spell's damage is as clear as a sword's. `Alt+S` opens it on the focused character. It
holds every number of the old page's stats tab and combat zoom (C-173).

**Across the top.** The same pills as Damage; a party's members, each with its level, are
the second row (no **Party** pill: Combat is one character at a time). A party shows the
member chosen, else Play's focused character when it is in the party, else the leader. The
window: **since reset** (the combat numbers' own
**Reset combat**, beside, zeroes them; the run goes on), **last hour** or **last 24 h**,
with since when the numbers really run (later than asked when they were reset in the
window). Every member's numbers are asked for the window, and again every minute.

- **The numbers on top**: damage a round (with the median round and how many), the damage
  seen, the share from spells (casts, weapon spells, weaves), damage per mana over the
  spells that cost mana, the casts and how many failed or were resisted, the swings with
  their accuracy and crit rate, kills (by spell) and flees, and the damage taken with the
  lowest HP.
- **Sources**: a row per source, the most damage first: the swing, the backstab, each spell
  cast, each weapon's or item's spell (named `item: spell`), the weave, the opening, the
  shield. Its shape (single, chain ×links a cast, area with the monsters a cast on average,
  weapon spell...), its share, its damage, its tries, and of them the hits, crits, misses
  (with the dodges and the share glanced) and resists; least, average and most of a line;
  and for a spell its casts and lines, its damage per cast, the mana spent and the damage per
  mana (left empty with no mana counted: a weapon's spell, a blow). A chain is one cast and
  a line a link: its row opens (▸) to its strikes by element, each with its share of the
  cast's damage and its damage per cast. An area spell shows what was seen and, beside it,
  "about" what it did to the room: the seen line counted once for each monster the room held
  at each cast; its tooltip says why, and it is in no total. A row of fewer than 30 tries is
  dim. A click on the swing's, the backstab's or a spell's name shows its histogram.
- **By element**: the character's damage by element in the theme's element colours; blows
  are physical, shields, weaves and spells with no element "no element".
- **Histogram**, picked from a list: damage a round, every hit, each
  attack's hits, the blows taken, with how many in all and the median.
- **Taken**: the blows (how many, the share that hit, missed, were dodged and deflected by
  the armour, the hits' range and average), the blows taken for a ward, the lowest HP and
  mana; by kind (blows, then monsters' spells by element); and by attacker: its damage, its
  share, its blows, the share that hit, and its damage a round.
- **Monsters**: each fought, the most rounds first: its fights (from the fights record over
  the same window; `12+` when the record lists only the newest of the longer fights, so the
  count may be short), kills, rounds a kill, damage dealt and taken, and the elements that
  hurt it most and least, as the element's share of the damage there over its share of the
  character's spell damage everywhere (`stone 1.2×`, `fire 0.0× (immune?)`), where there is
  enough to say: ten rounds or more, and two elements of the character's to compare. A row
  opens to its numbers (damage dealt and taken a round, the share of its
  blows that hit, exp a kill) and its damage by element. Fewer than 30 rounds is dim.
- **The run** ([brain.md](brain.md) "Statistics"; a run lasts from Start to Stop or a death,
  through pauses and brain restarts): exp per hour, exp gained, kills, deaths, flees,
  rests, the exp line, where the time went with how efficient the run is, the coins stashed
  and where, and the last runs; **Reset run**, and beside it **Refresh**, which asks the brain
  now for the focused character's run, its numbers over the window and its fights (they are
  asked for every minute anyway).
- **The party**, side by side (shown in a party): damage a round, the
  swing's and the backstab's hit rates, the backstab's average, how often monsters hit it,
  and kills; a name shows that member.
- **Combat tab**: the MegaMud table (swings, accuracy, crits;
  miss, hit, crit, bs, cast, glance and round, opening and weave on 1.20), and the kills,
  flees, lowest HP and mana and the monsters never woven into.

What the game never shows (lasting damage, spells whose text has no number) is said once at
the foot.

## The map

The map (C-171, `docs/plan/11-modern-ui.md` "The map") is a panel of the focused character's.
It draws the world on fixed places: every room has a place on a sheet, worked out when the world
pack is built (C-162) or, for a pack built before places, when the brain loads it, so the
picture never rearranges as the character moves.

- **Opening**: **Map** on a pane's header, **Map · M** on Command's room bar, **Map** in the
  menu, or `Alt+M`, which closes it again; `Alt+G` opens it on its go box. It follows the
  focused character. **Pop over** floats it over the view: drag its header to move it and its
  lower right corner to size it. **Pin** docks it on the right and the view makes room: drag
  its left edge to size it. Which, where and how big are kept in the browser
  (`wayfarer.mapPanel`). **Esc** (the button, or the key in the panel) closes a card first,
  then the panel; `Esc` with the focus elsewhere (an input line, a card) closes it too, but
  not in a terminal in Keys mode, where `Esc` goes to the game.
- **The sheet** is asked for once (`map_sheet_request`) and kept while the brain's world pack
  is the same (`brain_info`'s hash); a move changes only the character's marks (its
  `character`'s `map`), so nothing is fetched or laid out as it walks. A sheet of 15,000 rooms
  is indexed in a few tens of milliseconds once.
- **The drawing**: square rooms on an even grid, exits as lines, no names. The character's
  room is filled in the accent colour (and never smaller than a few pixels, so it shows far
  out); rooms where monsters spawn are dark red; rooms it has visited since the brain started
  are a shade lighter; shops, banks and trainers have a blue frame and, close in, their letter
  (`S`, `B`, `T`; `A` an arena); a **boss lair** is framed red with a **skull**, and hovering
  it names its bosses. Hovering any room gives its `map:room` (`1:2140`; a lair's after its
  bosses), never its name: that is on its card. Small triangles in a room's corners are exits up and down. While the
  brain is not sure where the character is, the rooms it may be in are framed yellow. The walk
  under way is a green line, the loop drawn (hovered or picked in the list, else the one the
  bot runs) yellow with its stops numbered, the stop the bot is at in the accent colour and the
  unticked ones grey.
- **Exits' marks**, close in: a bar across the line for a door (yellow when locked), a ring
  for a hidden exit, a diamond for a phrase or room command, a red triangle for a gate (level,
  class, item, toll, trap); an exit this character cannot pass has a red cross. A one-way exit
  has an arrow head at the room it leads to. An exit that does not fit the grid is never a
  line: it is a mark at its room's edge, a ring for one that leads to another sheet (hover it
  for where), a ring with a dot for one bent within this sheet.
- **Zoom** with the wheel or a pinch, about the pointer; drag to pan. The buttons step it:
  `−`, **Close**, **Room**, **Street**, **Area**, **Region**, **Far** (the whole sheet) and `+`,
  each easing there about the middle. Zooming is continuous: rooms shrink from squares with
  their marks to filled dots (with more than 6,000 rooms in view they are dots at any size),
  and far out the level is drawn once to a picture and scaled, with the areas' names over it.
  The line under the map says the scale, how many rooms were drawn one by one and how long
  the last frame took. Moving the view by hand stops following the character; **Centre** goes
  back to it and follows it again.
- **The believed room**: the header names the sheet and level shown, then the room the brain
  believes the character is in as `map:room` (`1:1217`), with `(1 of 3)` in the warning colour
  while it cannot tell which of three it is. When it is lost the panel says "position
  unknown: re-sync or look" in place of the map.
- **Levels**: the level shown is drawn; the ones above and below show faintly under it. `▼`
  and `▲` step through the sheet's levels, and the line says which is shown and, when it is
  another, which the character is on.
- **A room's card**, on a click (`map_room_request`): its name, its `map:room` (the card's
  title while it is asked for) and kind, what spawns there,
  the shop's wares, the bank, or what the trainer trains, a lair's bosses with when each last
  fell to this character and when it should be up, how far it is or why there is no route,
  and its exits as chips (a marked one yellow, a barred one struck through; click one for its
  card). **Go here** walks there; for a boss lair "stop short" is ticked, as in the go box.
  **Add to loop** puts the room in the loop being made from the one picked in the loops list
  ("Your own loops" below). **Centre here** centres on it. A double click on a room is Go here.
- **An exit's card**, on a click on its mark (`map_exit_request`): what it is, what it needs,
  whether this character has it and how ("has it: on the key ring"), what the bot does there,
  in the words of the code that walks it. **Go through** walks to the room it leads to;
  **Stop short** walks to the room it is taken from; **Show where it leads** centres on the far
  room, or shows its sheet.
- **Another sheet**: a click on a plain exit's mark that leads to another sheet shows that
  sheet, centred on the room it leads to (a special one opens its card first, whose **Show**
  button does it); so does the go box's `◉` on a room of another sheet. **Back to Kasimir** on
  the header returns to the character's sheet.
- **Walking**: **Go here** on a room's card (or a double click on the room), and the character walks there, confirming each step
  ([brain.md](brain.md), "Walking"). The route shows on the map as a green line, and in the bar under the map: the destination, the step in progress and
  the steps left, and the commands the walker will still type (`n, n, e, borrow skiff`), from
  the brain. The walker types `open` only when it finds the door
  closed, so that is not listed ahead. **stop** stops the walk
  after the move in flight. On a Go to the bar stays between legs, while the bot stops to
  fight or plans the next leg (C-087): the last leg's steps and commands, greyed, with what
  the bot is doing instead in yellow (`Fight: giant rat`), and **stop**, which stops the bot
  and drops the Go to. It goes when the Go to is over or the bot stops. Going to another room while walking replaces the walk. Two
  characters can walk at once; the panel shows the focused one.
- **The loop the bot runs** (C-092): with no loop hovered or picked in the list, the map draws
  the running loop (above). The bar under
  the map says `↻ Loop Gate`, `stop 3/9: Tower, Library` and, on a leg, its step, the steps
  left and the commands to come; **stop** drops the loop, as `✕` on the pane's route does.
- **Go to**: the **go** box above the map (`Alt+G`, **Route…** on a pane). Type part of a name, two letters or
  more (`woo`, `chief`, `skali`), or a room by its number, `1:1217` (`1217` alone is a room on
  the character's own map; hovering a room on the map shows its `map:room`): the list under the box fills as you type, from the brain
  ([brain.md](brain.md), "Go to"), best first. It holds room names (`Wooden Passage, 63
  rooms, nearest 43 steps`; `▸` opens the group onto its nearest 20 rooms), well-known places
  (shops, banks and trainers by their room name, and MegaMud's named rooms when the world
  pack has them) and monsters with the rooms they spawn in (`minotaur chieftain, boss, lairs
  at Large Wooden Room 1:1865, 46 steps`). Distances are route lengths from the character;
  beyond 200 steps a room is `far`, and one the character has no way to is `no route`,
  listed last and not walkable; its row's **?** says why, as the brain sees it: the first
  exit it may not take on the way it would otherwise go ("the exit north of Stone Hallway is
  for level 10 and up", "the door east of Cellar needs the rusty iron key and cannot be
  bashed open", "the hidden exit south of Crypt is not known"), and **◉** then shows the
  room named. `Up` and `Down` choose a row, and the map centres on its room;
  `Enter` (or the row's **go** button, or a double-click) walks
  there as **Go here** does. The row's **◉** shows its room on the map without walking, route or
  no route, however far (on its own sheet, if another), and **Centre** brings the map back to
  the character. A **boss lair**'s row (a room whose monster spawns one
  at a time, such as the Chieftain's) has a ticked **stop short** box: the walk stops in the
  room before the lair so you can look before going in, and the walk bar says `one room
  short of Large Wooden Room (boss: minotaur chieftain)`. Untick it to walk in. `Esc` clears
  the box; `Esc` again closes it.
- **Recent places**: with nothing typed, the go box lists where the character died (its gear
  is in that room), fled from and was stopped in, newest first, ten at most, each with how long
  ago, the room's name and `map:room` (`died 12 m ago: Slum Street 1:1217`; a flee says from
  whom, a stop why). Pick a row (`Up` and `Down`) and press **go** or `Enter` to walk there, or
  **◉** to see the room on the map first. The brain keeps them, run or no run, and they
  survive a restart.
- **Loops**: `loops ▸`, beside `go` above the map, opens the list of the 12 loops nearest the
  character ([brain.md](brain.md), "Loops"), nearest first, each with its distance in steps
  (the green number on the left). Opening it asks the brain again, and while it is open it
  asks again a moment after the character moves on and stands still, so the nearest are
  always at the top. The box at the top **finds a loop**: every word you type must be
  somewhere in a loop's name, MegaMud file, description, author or the name of one of its
  stops (`keep courtyard`); the brain looks through all the loops the character can walk to,
  however far, and the list becomes the 12 nearest that match ("12 nearest of 41 matching
  ..."). Escape clears it. A door never leaves a loop out when the character can open it or
  bash it; only a door it can neither bash nor pick (a key it does not hold) does. The list mixes the
  loops generated over the hunt rooms, those of your own (marked "mine") and, when the
  world pack has MegaMud's paths, MegaMud's verified loops. Each loop is one line, its
  distance, its name and its buttons, with a smaller line under it (steps, stops and doors;
  for MegaMud's, the file first); a long name is cut short, and hovering the line shows all of
  it: the full description, file and author, the distance and the stops (arena and lair
  marked). Loops at the same distance come with what can run first, then the shorter, then by
  name. The list scrolls inside its own area, which takes at most about a third of the map,
  with the search box kept at the top. Hovering a loop draws it on the map in yellow with its stops
  numbered; clicking its name keeps it drawn (click again to let it go). **walk once** walks a
  loop, generated or MegaMud's: to its nearest stop, round the others and back, a walk per stop, with the
  route and **stop** in the bar as for any walk; the dev panel has the stops as they come
  (`Loop stop 2/3: Dungeon, Entrance`).
  A MegaMud loop is listed by
  its description, with its file under it. Picking a loop shows the level of its first stop.
- **Running a loop**: **run** beside a loop, generated or MegaMud's, makes the bot hunt round it
  ([brain.md](brain.md), "Running a loop"): it walks to the loop's nearest ticked stop, fights
  what is there, and goes on to the next, round and round with no respawn clock. **stops ▸** under a loop lists its stops, each with a tick (the list scrolls, and starts folded away); hover a stop for the
  monsters it spawns and how soon they come back after a kill; for a boss, whether it should be
  up ("minotaur chieftain should be up in 1 h 20 m", from this character's own kills). A MegaMud loop the brain says
  cannot run for this character has its **run** greyed out and the reason beside it ("nothing
  to hunt on it", or the leg no route takes and why). An unticked stop is passed by
  (the Minotaur Chieftain's room is the case for it). While the bot runs the loop, the list
  shows `▶ 2/3` in place of **run** and a green bar beside the row, the stop it is at or walking to is lit in the stops list, and the
  ticks are the bot's: a tick changed then goes to the bot at once. Pause and go on (`F9`)
  keep the loop; `✕` on the route (`F10`) drops it, and the bot plays where it is; the narration says what it is doing
  ("Loop Newhaven: to stop 2/3 Dungeon, Entrance (one step, one door)", "Stop 1/3 cleared: 1
  large giant rat").
- **Your own loops**: with a loop picked, "Make a loop from X" takes a name and **save as my
  loop**, which keeps a copy of the loop's stops under that name; to change it first, find a room
  in the go box (`Alt+G`) and press **add to loop** on its row, or **Add to loop** on a room's
  card, and give the number of the stop it
  goes after (empty: the end). Saved loops are listed under **My loops** with **walk once**,
  **run**, ticks on their stops like any loop, and **delete**. Saving the same name again
  replaces the loop. Example: pick Bandit Keep, find "leo", add Elaborate Bedroom after the
  last Living Quarters stop, save as "Hidden Keep with Leo the Quick", run ([brain.md](brain.md)
  "Custom loops").
- **A follower**'s own walks are off: in the map panel `go`, `walk once`, `run` and Go here
  are disabled, with "Following Penny: it goes where the party goes" ("The parties").
- **Without a brain** the panel says so and draws nothing; with a brain but no world pack it
  says "No world pack: the brain has no map." A pack whose rooms have no places at all says it
  needs rebuilding (`wayfarer import-world`).

## The settings

The focused character's settings, from the brain's `settings` answer (`docs/plan/04-settings.md`).

The settings are a full view (C-174), opened from the bar's menu (Settings, or Monster rules
at that section), `Alt+T` (again goes back to the view it was opened over), or **Settings…**
in a pane's `⋯` on that character.

- **The top**: the characters as chips (a click shows that one's settings, and focuses it);
  **Search every setting**; **Essentials** (the essential settings alone) or **All** (the
  default); and **Only what's set here**, which shows only the values the file being edited
  sets.
- **Editing**: which file, **This character** (default), **This server** or **My defaults**;
  its path; how many values it sets ("not made yet" when there is no file); and the order a
  value comes from: this character, this server, my defaults, class and style, default.
- **Sections**, down the left, by what the player is trying to do, each with how many
  settings it holds and, ringed, how many the file sets. Each fits a screen at 1440 by 900
  with All shown. Every setting is in exactly one, as `Setting::section` in the catalogue
  declares it (the files' tables and keys do not change):

  | Section | Holds |
  |---|---|
  | Staying alive | Flee below, Rest below, Rest until, Walk to a quiet room to rest, Hang up when nearly dead, Hang up below, Style, Rooms to flee through; the HP ruler |
  | Fighting | Sneak, Rest for mana below and until, Attack spells and the **Attack spell** list, Cast attack spells while mana is above, Most attack casts at one monster, Area spells and the **Area spell** list, Fewest monsters for an area spell, Cast area spells while mana is above, Most area casts in a fight, Open with a backstab, Attack with; the mana ruler |
  | Healing and blessings | Healing spells, Heal while resting below, Heal in a fight below, Bless in a fight, Keep the regen spell up, Bless only above mana, Check blessings every; both rulers |
  | Boss fights | Boss fight: hang up below, most attack casts at one monster, most area casts in a fight |
  | Party | Wait for a separated member, Heal a party member in a fight below and while resting below, Use party heals, Party rank, Help the leader bash doors, Wait for a resting party |
  | Coins and items | Pick up silver, gold, platinum, runic coins, Carry coins up to, Stash currency at the loop's start, and **Collect items** |
  | Travel and the bot | Search for a hidden exit up to, Leave a passed-by stop alone for, Start the bot on entering the realm, Ask the server which rules it plays, Tries to reach a stop, Stops passed by before the bot checks where it is, Quiet time that clears a stop, Leaving the realm |
  | Monster rules | The monster rules list (below) |

- **The lists kept with the bot** show where they belong: under Healing and blessings, the
  blessings the character keeps up and on whom, with **Change in Blessings · Alt+B**; under
  Party, who leads, follows, guards and attacks last, with **Change in Parties · Alt+P**.
- **A summary in words** heads each section, from the values in force: "Rests below 60% until
  90%, where it stands. Flees below 30% through up to 6 rooms. Hangs up below 10%. Plays
  bold." The right-hand column has the first sentence of every section (a click opens it)
  and what each source badge means.
- **Rulers.** The HP lines (hang up, flee, heal in a fight, rest below, heal while resting,
  rest until) are marks on one bar from 0 to 100%, and the mana lines (attack, bless, area,
  rest for mana below and until) on another. A mark is dragged, or focused and moved with the
  arrow keys (Page Up and Down by 10, Home and End to its limits), and is saved when let go.
  Where the brain enforces an order (flee < rest below ≤ rest until) a mark stops at its
  neighbour, its tooltip says between which lines it may go, and a number typed past it is not
  sent: the row says why ("Flee below must stay under Rest below (60%)"). A line that is off
  (hanging up off, healing or attack or area spells off, rest for mana at 0) has no mark and is
  listed as off under the bar.
- **A setting** is a card: its label, a badge saying where its value comes from (`set here`
  with **reset** where the file sets it), its help on one line (the whole help, MegaMud's name
  and the key on hover), and its control: a stepper for a number (− and + or type it), a
  switch, the words side by side (three or fewer) or a list.
- **Search** reads every setting's label, help and key (every word typed must be there) and
  the lists kept with the bot, across every section; the results say which section each is in
  and are changed in place. `Escape` clears it.

- **Which file**: **Editing** chooses the file, `this character`
  (default), `this server` or `my defaults`; the line under them says which file that is and
  whether it exists yet. A control shows the value that file sets, or, where it sets none, the
  value in force; the badge says `set here` for the first and names the layer for the second.
- **Saving**: a change is sent as soon as the control changes (a number when its box loses
  focus or Enter is pressed). The brain checks it (range, words, the HP lines in order), writes
  the file, puts it in force at once (a notice says what changed) and answers with the new
  `settings`. A number outside its range is not sent and its box is marked; one the brain
  refuses (flee above the rest line) is explained by a warning and the form goes back to what
  is in force.
- **Reset**: a value the file sets has a `reset`, which takes it out of the file so the layer
  below shows through (the default, a preset, or another file).
- A change made to the file by hand shows up too: the brain sends the form again when it
  reloads a file.

Under **Attack spells**, a caster has an **Attack spell** list: "auto (the strongest it can pay for)" and each attack spell it
knows, with its short name and mana (`bot.attack_spells`). Choosing one sends `set_attack_spell` and holds in every mode; it is kept
with the bot, not in a settings file, so the row says "this character" ([brain.md](brain.md) "Spells", C-099). A character with no
attack spell has no list.

Under **Area spells**, a caster with an area spell (fireball, swarm) has an **Area spell** list the same way (`bot.area_spells`,
`set_area_spell`, C-105).

Under **Carry coins up to**, **Collect items** lists the items the character picks up off the floor and how many of each it
keeps carried (`bot.collect_items`): a count box and × each, and a name and count to add. Any change sends the whole list
(`set_collect_items`); a name that is no item is refused with a warning naming the nearest ones. Kept with the bot, so the row
says "this character" ([brain.md](brain.md) "Collecting items", C-102).

The Monster rules section holds the **monster rules** the bot plays by ([brain.md](brain.md) "Monster
rules"): each rule (*ignore*, *avoid*, *attack first*: every boss seen, by default), its pattern and where it comes from (`default`, dim,
its reason as the tooltip; `player`). Every rule has an `x`:
the player's is removed, and a default switched off for this character,
shown struck through with an *off* row whose **put back** restores it. The line under the list
adds one (`set_monster_rule`): pick the rule, type the name, `add`. A pattern matches any monster whose name holds it, so use the full name (`ooze`
would also catch the glittering ooze).

## The panels

**Parties** (`Alt+P`), **Blessings** (`Alt+B`), the **Gear planner** (`Alt+E`), **Accounts**
(`Alt+A`), **Dev** (`Alt+D`) and **Help** (`?` on an empty input line, Help in the menu or in a pane's `⋯`) each open over the
view from the menu or their key, one at a time: opening one puts away another. The view stays
underneath, its terminals running. `Esc`, the panel's key again or **Esc ✕** on its top closes
it; `Esc` in a text box of the panel (a name, a password, the dev panel's filter) leaves the box
first, so one key does not throw an edit away. Choosing a view on the bar, `Alt+S`, `Alt+T`,
`Alt+M` or `Alt+G` puts the panel away and shows what was asked for.

While a panel is open the keyboard is its own: the view underneath takes no click, `Tab` or
focus, so picking a character (a chip, `Alt+1`..`Alt+6`) never sends typing to the input line
under it. When the panel closes the keyboard goes back where it was, or to the view's input line
if the panel was opened from the menu. With the menu open, `Esc` closes the menu only.

Each panel is drawn with the theme's tokens. Its top has its name and key. **Dev** is about
one character: it opens on the focused one, and the characters' names at its top show another
(a click focuses it, as `Alt+1` to `Alt+6` do). The gear planner keeps its own picker.

### The parties

The Parties panel (`Alt+P`) lists every party the brain keeps ([brain.md](brain.md)
"Parties"). Each box is one party: its leader, picked from a list of the characters, and a
tick for each follower (five at most). A character already in another party says so beside
its name; ticking it moves it. Changing a box shows `save` and `undo`; `delete` asks again
(`really delete?`) before the party goes and its followers leave it in the game. `+ New
party` opens an empty box led by the first character in no party. The panel only edits the
parties: the brain forms them in the game when a leader and a follower with its bot running
are in one room. When one gets stuck (a follower shown joined that is not, or separated for
no reason), **re-sync** in its box, or **re-sync all** at the top, has every member check its
party with `par` at once and the invites and follows go again without waiting
(`party_resync`, [brain.md](brain.md) "Parties").

**sysop goto** in each box (C-080) is a list of the five towns: picking one teleports every member
with `sysop goto`, each once it is out of combat, with the bot running or not; the brain puts each
in the town's room and the party forms up again there ([brain.md](brain.md) "Sysop goto"). Use it
rather than typing `sys goto` into the send box: the brain then knows where they all landed.

Under the members, **guards** (Quicksilver 1.20): for each member a list, `Penny guards
nobody / Lauren / Faye`, one ward each; set it and save. It is greyed with "1.20 servers only"
until every member's server is known to play 1.20. A member's state line then says
`guarding Lauren` or `guarded by Penny`, as the game said.

Under the guards, **attacks last** (C-132): one member or nobody; set it and save. That member
sends its attack again whenever another member engages, so it acts after them in each round:
for a caster whose spell lands several times a round (meteor swarm), so that it spends only
what the monster has left ([brain.md](brain.md) "Parties").

Under each follower is its state: `joined`, `not joined yet: forming up` (in the leader's
room) or `: in another room`, `away: its bot is not running` (or not in the realm),
`separated`, `walking to Penny (4 rooms)`, `resting 62%`, or `can't reach Penny: ...` with the
reason, and once it is in the party in the game its rank (`joined, back rank`). Where each
character stands is its own *Party rank* setting (the settings view, Party; front by
default), and its bot moves it there ([brain.md](brain.md) "Parties"). After the state comes what the member is doing and its HP, from its bot's `doing`:
`joined · attacking large giant rat · 72%`, `· healing Lauren · 100%`, `· resting with the
party · 64%`, `· paused`. The leader's line, in the box's heading, shows what it is doing
while it is joined.

**The party chip.** A character in a party has a chip on its pane's header: `Leading 4` on
the leader, `Following Penny` on a follower, or `Separated` while a follower is out of the
party in the game; its title is the member's state. Click it for **Leave party** (a follower:
it sends `leave` and plays on its own). A character in the realm in no party has a chip that
offers **Join Penny's party** for each party with room.

**A follower's own walks are off.** Its errands stay on: those that walk (train, recover the
death pile, buy spells) say "Leaves Penny's party first", and do. In the map
panel, `go`, `walk once`, `run` and Go here are disabled, with "Following Penny: it
goes where the party goes"; the map says so above its go box. Its bot's play and pause work as
for any character.

### The blessings

The Blessings panel (`Alt+B`) has a box for each character with the lasting spells it knows
that it can keep on itself or its party (from its `spells` screen: bless, barkskin, holy
aura), each with its word and mana. Tick the ones its bot keeps on and `save` (`undo` puts the
ticks back); `●` marks a spell that is on now. A spell the game lets go on another player
(speed, bless) lists the other characters under it, "on Riley", each ticked on its own: the
bot casts it on that character when the two stand together in a party, and the `●` beside the
name says it is on that character now (C-131; [brain.md](brain.md) "Blessings on party
members"). A Self-only spell (mageshield) and a party spell (holy aura) list none. The brain
keeps the ticks and casts the spells between fights ([brain.md](brain.md) "Blessings"). A
character whose spells have not been read yet, or that knows none, says so.

### The accounts

The servers and characters of `wayfarer.toml`, and each character's BBS user and password from
`credentials.toml`, as a form ([gateway.md](gateway.md)), so a new character takes no file
editing. `Alt+A`, or Accounts in the menu, opens it over the view.

- **Servers**: id, host, port and logon preset (`mbbsemu`, `silvermere`, or none: log on by
  hand). `+ Server` adds one; a server a character uses can't be deleted (its button says by
  whom). A server with its own `[server.logon]` script says so; Save keeps that script.
- **Characters**: name, id (made from the name, and fixed once saved: it names the logs and
  the settings file), server, BBS user, password (dots until `show`), and whether it connects
  when the gateway starts. Each row shows its session's state and, when there is one, why
  (`bad credentials`, a sign-up the BBS refused, `account made`; a reason from the menu goes
  once the character is in the realm). `+ Character` adds one, up to six; `remove` (twice)
  takes one out of the list, and its pane and card go when you save.
- **E-mail and gender** show on a new row, and on one whose user changed: `h@h.com` and `F`
  unless you change them. They are used only if the BBS doesn't know the user, to make the
  account, and are never stored.
- **Save** writes both files (the old `wayfarer.toml` is kept as `wayfarer.toml.bak`;
  comments in the files are not kept) and applies them at once, with no restart:
  - a new character's card appears and it logs on. If the BBS answers `Invalid Credentials`,
    the gateway makes the account (`NEW`, the user, the password twice, the e-mail, the
    gender), goes on to the MajorMUD menu and stops there, with the reason "account made: type
    E in the tile to make the character". You make the character in its pane, in keys mode. If the BBS
    refuses an answer (a taken name, a password it won't take), the row shows what it said
    and the session closes;
  - a character whose server or login changed hangs up at once (no clean log-off) and, if it
    was connected, logs on again; one that was removed hangs up and its card goes (its logs
    and settings stay on disk);
  - a renamed character only shows its new name, and autostart counts from the next start;
  - everyone else keeps playing, untouched.

  When a save would hang anyone up, the button asks first (`really save?`) and says who:
  *"Save: Faye and Manuel will hang up and log on again."* Until you save, edits are only in
  the page (*"Not saved yet: nothing changes until you save."*, and the button turns yellow);
  `revert` drops them, and so does reloading the page.

### The gear planner

`Alt+E` (on a Mac, `Option+E`), or Gear planner in the menu, opens the gear planner over the
view, which stays as it is underneath; `Alt+E` again, `Esc` or `[x] Esc` closes it, and
another panel's key puts it away. It opens on the focused character, and the picker in its
header switches to another. It is a view of the brain's gear plan
([brain.md](brain.md) "Gear plan"): every weapon the character's class and race could ever use,
and the rest greyed, each scored for a plain attack, a bash and a smash against a monster set.
Solo play only. It asks (`gear_plan_request`) when it opens and a fifth of a second after each
change of an input. Only weapons for now; the header's `weapons` tab leaves room for armour.

**The header**:

- **Monsters**: `its loop` (the loop the bot runs, else the area around the character), `an
  area` (a field suggesting the names of the areas whose rooms spawn monsters) or `names`
  (monster names, separated by commas). The set is listed under the header: each monster's HP,
  AC, DR, dodge and how many of the set's rooms spawn it, its weight in the averages.
- **What if**: the level, the six stats and the load %, filled in with the character's own;
  a value changed is yellow and sent as a what-if, the others are not. `live` puts them back.
  The character's load is shown beside them.
- **Buffs**: a box for each lasting spell that would change the scores, labelled with what it
  does ("song of valour: +5 AV"); the ticks are kept per character in the browser's
  `localStorage` under `wayfarer.gear.buffs`. For the classes that may keep smash (Warrior,
  Witchunter, Paladin, Cleric, Warlock, Ranger), **score smash (as if it had it)** adds the
  smash columns: the planner cannot see whether the character has it yet.
- **Show**: `usable now`, `now or later` or `everything`; `has a source` hides what nothing
  sells, drops or gives; `max price` (in gold) hides what the cheapest shop sells for more,
  keeping what no shop sells. These filter the rows in the page, without asking again.

**The table** has a row per weapon: its name, damage, speed, the Str it needs (red, with the
shortfall, when short), the level it may be used from, one- or two-handed, whether it may be
used (`now`, or why not: `level 15`, `class`, `alignment evil`) and where it comes from (the
cheapest shop and its price, else the best drop, "25% minotaur champion, boss, first kill",
else `quest` or `placed`; `‡` marks a limited item and `†` one deleted at cleanup; hover for
every source). Rows the character can use now are green, later yellow, never grey and not
scored. Then, for each move, `k1` and `k2`, the chances of a kill in round 1 and by round 2,
`rds`, the rounds expected to the kill (`20+` when a fight may run longer), and `dmg1`, the
damage expected in round 1, each averaged over the set. A row's best move (the fewest rounds)
is in cyan, and the best row of all is pinned on top with a `★`. Click a heading to sort by it
(again for the other way round); rows with nothing in that column go last.

**The detail**: click a row to open it under itself (`gear_detail_request`), again to close
it: for each move, the blows struck in rounds 1 to 8 ("1 2 1 2 1 2 2 1") and the energy a blow
costs, and for each monster the hit, crit and dodge chances, the damage of a landed blow and
of a crit, the damage expected from a blow and in round 1, the chances of a kill by rounds 1,
2 and 3 (hover for all eight) and the rounds expected.

When there is nothing to score the view says why: no stats yet ("type `st` in the terminal"), no
inventory yet for the load (type `i`, or set a load % under What if), no loop running and no
position for the default set (pick an area or names), the brain not attached, or the brain's
own reason (no world pack).

### The dev panel

For development: what the brain sees. A panel over the view (`Alt+D`), with the characters at
its top. Its tab is kept in the browser's `localStorage` under `wayfarer.dev`.

- **Events**: the brain's parsed events for the character, newest at the bottom, each with
  the output `seq` it came from, its name, category and fields (`hp=28 maxhp=40`). The list
  follows new events until you scroll up. The filter box matches the name or the line's text;
  **pause** holds the list while events keep arriving (**resume** shows them). Click an event
  to see its whole line and line number.
- **Unclassified**: the lines the parser did not recognise (`unknown` events), grouped by
  text with their counts, most frequent first, and the unclassified rate: the snapshot's
  unclassified lines over lines parsed since the brain attached, as a percentage to two
  decimals, red above 0.2% (the soak metric, `docs/plan/03-engine.md`). **copy as KB notes**
  puts the list on the clipboard as a Markdown list (``- `line` (3x)``) for a PR's "KB notes".
- **Brain**: the brain's build, start time and world pack, whether it is attached, and a log:
  the brain attaching and leaving, each new start, `brain_lagged` (after which the page asks
  for every snapshot again), and the brain's notices and warnings with their character and
  time. **Re-sync** asks the brain to re-sync the focused character (`st`, `exp`, `i`, look);
  it is off with no brain attached. **rules** shows which rules the focused character's
  server plays (`1.11p`, `1.20` or `unknown`) and why; hover it for the server's `help 1.20`
  topic, and while unknown it says how many times it asked and what the server played last
  time.

The panel keeps the last 2,000 events and 500 notices per character, and up to 1,000
distinct unclassified lines, from when the page opened; a reload starts it empty.

### Help

`?` on an empty input line, Help in the menu or in a pane's `⋯` opens wayfarer's help over the
view: the keys (the table under "Keys" below, from `ui/src/lib/keys.ts`) by group, what the
state badges mean (`connecting`, `connected`, `logon`, `menu`, `realm`, `lost`, `closed`) and
where the data files live. `Esc` or `?` again closes it.

## Themes

The page's look is a theme, chosen in the menu: the four by name, the current one ticked. A pick applies at once, with no reload, and is kept in this
browser's `localStorage` under `wayfarer.theme`; the page sets it before it draws anything, so
no other theme flashes on load. A theme changes colour and type only: every theme has the same
screens and the same layout.

![The Command view in the Classic theme](images/web-ui-classic.png)

| Theme | Look |
|---|---|
| **Modern** | Dark and dense, one accent per state; Inter for the text, JetBrains Mono for numbers |
| **Cartographer Day** | A chart on paper: ink lines, sea blue, magenta routes; Alegreya for the text and Alegreya SC (true small capitals) for places and titles |
| **Cartographer Night** | The same chart on deep navy |
| **Classic** | The VGA palette, the VGA font everywhere, square corners and double-line borders |

A browser that has chosen none opens in Modern; Classic is the old page's look (VGA font,
sixteen colours, double lines). An unknown stored name is ignored.

The terminal keeps the IBM VGA 8x16 font and the game's sixteen colours in every theme. Classic uses the colours
as they are. The others shift them only to stay readable on their own background: each of the
light eight has a contrast of at least 4.5 to 1 against the terminal's background, each of the
dark ones at least 3 to 1, and no two are the same. Black stays the terminal's background in
every theme, since the game paints backgrounds in it. The map and the class badges use the same
sixteen.

Every font is bundled (`ui/public/fonts/`, with its licence), so the page needs no network.

For whoever changes the page: a theme is one CSS file in `ui/src/themes/` setting the tokens on
the root for its `data-theme`: surfaces, text, lines, one colour per state, the elements, fonts,
sizes, corners and the panel border, the terminal's sixteen and the map's colours. The list is
`TOKENS` in `ui/src/lib/theme.ts`. Components use the tokens only; `ui/tests/theme.test.ts`
fails on a colour, font or radius written anywhere else, and on a theme that misses a token.

## Keys

The help shows this table; a test fails when it and `ui/src/lib/keys.ts` differ. On a Mac,
`Alt` is `Option`.

| Key | Does |
|---|---|
| Command, Play, Damage, Combat on the top bar | Show that view; a panel open over the view closes. The page opens on Command |
| Double-click a card on Command | Play on that character alone |
| `Alt+1` to `Alt+6` | Focus the card (Command, Damage, Combat) or the pane (Play) of that number (on a Mac, Option) |
| `Alt+S` | The Combat view on the focused character (on a Mac, Option) |
| `Alt+T`, Settings in the menu, or Settings… in a pane's ⋯ | The settings view on the focused character (or that pane's); Alt+T again goes back to the view it was opened over (on a Mac, Option) |
| Menu on the top bar | Every panel and the theme switcher; the one open now is marked |
| `Alt+P` | The parties over the view: pick a leader, tick its followers, save; guards, attacks last, sysop goto, re-sync and a line for every member (on a Mac, Option) |
| `Alt+B` | The blessings over the view: tick the lasting spells each character keeps on itself and on the others; ● marks one that is on (on a Mac, Option) |
| `Alt+E` | The gear planner over the view on the focused character, its picker at the top for another: every weapon it could use, scored by attack, bash and smash (on a Mac, Option) |
| `Alt+A` | The accounts over the view: servers, characters, BBS users and passwords; Save applies them at once (on a Mac, Option) |
| `Alt+D` | The dev panel over the view on the focused character, the names at its top for another: its events, unclassified lines and the brain (on a Mac, Option) |
| Monster rules in the menu | The settings view at its Monster rules section |
| `?` on an empty input line, Help in the menu or in a pane's ⋯ | This help over the view |
| `Esc`, or the panel's key again | Close the panel open over the view; Esc in a text box of the panel leaves the box first |
| Off, Stay, the route, Boss on a pane's second row (and the focused card's) | What the bot does, exactly one lit: Off pauses (F9); Stay starts it, or drops the route and stays on (F10); a paused route goes on, its ✕ drops it; Route… opens the map's loops and go box; Boss is boss fight mode for the party, Shift+click for the character alone |
| Combat, Flee when low | The two switches: Combat off attacks nothing and does not fight back; Flee when low is on with Start, a loop or a Go to, struck through in boss fight mode |
| ⋯ on a pane | The server's address, the errands, Sysop goto, Log off, Settings…, Show alone, Minimise and Help |
| Reader, Terminal on a pane's header | The pane's body: the game drawn as a page in the theme's type, or the terminal; kept per character |
| The party chip on a pane's header | Leading, Following or Separated; click it to leave the party, or to join one |
| The roster's ticks; 1 up, Fighters, Party, All | Who is on screen in Play, one to six; a click on a row focuses that character |
| `Alt+Z` | The focused pane alone, or every pane again (on a Mac, Option) |
| `Ctrl +`, `Ctrl -`, `Ctrl 0` | The focused pane's font larger, smaller, or back to fit |
| `Enter` | Sends the line to the focused character, or to those Typing to names (an empty line sends just Enter) |
| `Up`, `Down` | The focused character's command history |
| Typing to | The focused pane or card, everyone shown (every card on Command), or the whole party |
| 2:, kas:, party:, all: before a line | Send that line alone to the second pane or card, to the one character whose name starts kas, to the focused character's party, or to everyone in the realm; a line starting `\` is sent without it, as typed |
| The keypad with Num Lock off, on an empty line | Walk: 8 north, 2 south, 4 west, 6 east, 7, 9, 1 and 3 the diagonals |
| `Ctrl+K`, or a pane's Keys | In Play, every key typed goes to the focused pane's game, for the character editor and Hit any key; the input line shows what was sent |
| `Esc Esc`, `Ctrl+K` or Keys again | Back to the input line (one Esc goes to the game) |
| `Alt+M`, Map on a pane or in the menu, Map · M on Command | The map panel on the focused character, or closed: Pop over floats it, Pin docks it on the right (on a Mac, Option) |
| `Alt+G`, or Route… on a pane | The map on its go box: type part of the name of a room, a shop, bank or trainer, or a monster (on a Mac, Option) |
| `Up`, `Down`, `Enter` in the go box | Choose a row and walk there; a boss lair's row has a ticked stop short box |
| Click a room, or a marked exit | Its card: Go here, Add to loop, Centre here; an exit's Go through, Stop short, Show where it leads. A double click on a room is Go here |
| Wheel or pinch, drag, the zoom buttons | Zoom about the pointer, pan, or ease to Close, Room, Street, Area, Region, Far; Centre follows the character again |
| loops, beside go | The loops nearest the character: walk once walks it, run hunts round it (untick a stop to pass it by) |
| `Esc` in the map | Close a card first, then the panel |
| `F9` | Pause the focused character's loop or Go to and go on with it; with neither, turn the bot off and on where it stands |
| `F10` | Drop the focused character's loop or Go to: it plays on where it is; with neither, turn the bot off, or on |
| `Shift+F9`, or Pause all on the top bar | Pause every bot that is running; again puts back exactly the ones it paused (the button reads Resume and how many it holds) |
| `Alt+K` | Boss fight mode on or off for the focused character's whole party (or the character, out of one) (on a Mac, Option) |

## Connection

If the connection to the gateway drops (the gateway restarts, the network goes), every view
says so and the page reconnects by itself, trying again after half a second and then less
often, up to every 10 seconds. Once back it fetches everything it missed, so nothing is lost or
shown twice. Reloading the page never logs a character off: the gateway holds the sessions.

If the gateway is reached over a non-loopback address it needs its token
(`docs/gateway.md`); the page asks for it once and remembers it in the browser.
