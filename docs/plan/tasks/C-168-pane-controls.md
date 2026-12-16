---
id: C-168
title: "The pane's controls: Off, Stay, Route or Boss; Combat and Flee when low; everything else in a menu, and nothing lost"
tier: B
size: M
wave: 32
depends: [C-161, C-167]
crate: ui
touches:
  - ui/src/play/PaneHeader.svelte, PaneMenu.svelte (new)
  - ui/src/lib/bot.ts (`paneControls`), ui/tests/bot.test.ts
  - docs/web-ui.md ("The pane's controls")
---

## Goal

The pane's second row answers "what is the bot doing?" with one control and "how does it
behave?" with two switches, in place of today's eight buttons, and every function of today's
tile is still one or two clicks away.

John (2026-12-16): "So the buttons at the top of the panels need some deeper thought. Above
all else I Don't want to lose functionality, also "Flee" and "fighting" don't make much
sense." His states: on but going nowhere, where "it heals/buffs/rests/etc as normal"; "bot is
"off" and will take no action"; "boss mode - no movement, special rules in settings"; "looping
or going to some location (bot is always "on" in this state)"; and a separate control for
whether the bot attacks. Of the proposal this card builds: "I like it."

## Inputs

- `docs/plan/11-modern-ui.md` "The pane's controls" and "Losing nothing".
- `ui-mockups/controls.png`: every state, and the table "Where today's tile controls go".
  This picture is the specification of the row.
- `ui/src/lib/bot.ts` (`botButtons`, `botKeyAction`, `bossTitle`, `fleeTitle`, `errandItems`,
  `linkButton`, `narrationLine`), `ui/src/Tile.svelte`, `docs/web-ui.md` "The bot".

## Behaviour

- **One control, one lit**: **Off** | **Stay** | the route | **Boss**.
  - Off: pauses (`F9`). A route is kept and shown "· paused"; clicking the route goes on with
    it, its `✕` drops it.
  - Stay: on with no route. With a route running it drops the route and stays on (`F10`). For
    a party follower the word is **Follow**.
  - The route: a loop reads "⟳ Orc Barracks 53/104", a Go to "→ Newhaven, Arena"; `✕` drops it
    and the bot stays on. With no route it reads "Route…" and opens the map on its loops and
    go box.
  - Boss: boss fight mode on, for the whole party, `Shift`+click for this character alone
    (`Alt+K`), with today's titles; clicking another state turns it off the same way.
- **Two switches**, to the right, in every state: **Combat** (C-161; it shows off during a Go
  to that fights nothing) and **Flee when low** (today's flee switch and rules; struck through
  and locked in Boss, with today's reason on hover).
- **The narration line** below, with a dot in the mode's colour; the reason on hover, as
  today. An errand under way shows on it with **Cancel errand**.
- **`⋯`**: the server's address at the top; Pick up all, Equip all, Train, Recover death pile,
  Spell plan…, Cancel errand (each as today's errand menu offers it, greyed when it cannot
  run); Sysop goto, with its towns, for a sysop character; Log off; Minimise (takes the pane
  off the screen; the roster puts it back); Help.
- **Not in the realm**: the row gives way to the connection's badge and **Connect**, with
  "Connect and recover in Silvermere" on its arrow, as today; back in the realm the controls
  return as they were.
- `F9`, `F10`, `Alt+K` act on the focused pane as today.

## Design notes

- `paneControls(bot, party, link, sysop)` in `lib/bot.ts` returns the row as data (which
  state is lit, the route's label, what each click sends, the switches and why one is locked);
  the component draws it. It sends only messages that exist: `bot_control`, `set_boss_mode`,
  `set_flee`, `set_combat`, the errand and session messages.
- `botButtons` and the tile are untouched.

## Done when

- `ui/tests/bot.test.ts`: `paneControls` for each state in `controls.png` (try it, Off, Stay,
  looping, going with Combat off, off with a route kept, Boss, an errand, not in the realm, a
  follower), and what each click sends from each.
- A table in the pull request: each of today's tile controls, and the click that now does it,
  checked on a live character.
- `docs/web-ui.md` has "The pane's controls".

## Tests

As above, `npm run check`.

## Notes for the agent

- If a state of today's bot has no place in the row, stop and say so in the pull request
  ("needs John") instead of dropping it.
