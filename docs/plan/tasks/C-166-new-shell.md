---
id: C-166
title: "The new page's shell, beside today's: a top bar with views, Pause all and a menu for every panel"
tier: B
size: M
wave: 32
depends: [C-165]
crate: ui
touches:
  - ui/src/shell/Shell.svelte, TopBar.svelte, Roster.svelte (new)
  - ui/src/App.svelte (choosing the page), ui/src/lib/keys.ts, ui/src/lib/state.ts
  - ui/tests/shell.test.ts (new)
  - docs/web-ui.md ("The new page")
---

## Goal

`?ui=new`, or a switch on the bar, shows the new page: its top bar, its roster, and for now
today's tiles in the middle. Everything today's page can do can be done from it, so each card
after this one replaces a part of a page that already works.

## Inputs

- `docs/plan/11-modern-ui.md` "What the page is", "Losing nothing", "How it is built".
- `ui-mockups/play.png`, `command.png` (the bar and the roster).
- `ui/src/App.svelte` (the bar, the drawer, the global keys), `docs/web-ui.md` "The drawer",
  "Keys".

## Behaviour

- **Choosing**: `?ui=new` and `?ui=old` choose and are remembered (`localStorage`); "New look"
  on today's bar and "Old page" in the new menu do the same. Today's page is the default until
  C-176. Both run on the same connection and state; switching logs nobody off and loses no
  scrollback.
- **The top bar**: the name; tabs for the views that exist (after this card: Play alone);
  the party's exp per hour (the sum over characters in the realm) with a small line of the
  last hour; **Pause all**; the menu.
- **Pause all** (`Shift+F9`): pauses every bot that is running, as `F9` does for one; pressed
  again it puts back exactly the ones it paused. It reads "Resume 4" while it holds any.
- **The menu** opens every panel today's drawer and bar open, each as it is now: Parties,
  Blessings, Monster rules, Gear planner, Stats, Settings, Accounts, Dev, Help, the map, the
  theme switcher, "Old page". Their keys (`Alt+P`, `Alt+B`, `Alt+E`, `Alt+S`, `Alt+T`,
  `Alt+A`, `Alt+D`, `Alt+M`, `Alt+G`, `?`) work as today.
- **The roster**, on the left: every character, grouped by party with those in none under "On
  their own", each with a small HP bar, exp per hour and one word for what it is doing.
  Clicking a name focuses it; `Alt+1` to `Alt+6` as today.
- **The middle**: today's tile grid, unchanged, until C-167.

## Design notes

- The shell owns layout only. State, the gateway connection and the key table stay where they
  are; the old `App.svelte` body becomes one of two children.
- Panels opened from the menu use today's drawer inside the shell for now; C-171, C-174 and
  C-175 give them their places.
- The key table (`lib/keys.ts`) gains `Shift+F9`; its test against the docs still holds.

## Done when

- `ui/tests/shell.test.ts`: the choice is read from the URL and stored; the roster groups two
  parties and two on their own; Pause all pauses the running ones and resumes only those; the
  party's exp per hour is the sum.
- Every row of "Losing nothing" can be done from the new page (the pull request ticks each).
- `docs/web-ui.md` says how to reach the new page and what is in it so far.

## Tests

As above, `npm run check`, and a screenshot of the new page in each theme in the pull request.

## Notes for the agent

- Check it on the live characters with `scripts/live-check.sh` and the dev rig
  (`docs/dev-rig.md`); never restart the game server.
