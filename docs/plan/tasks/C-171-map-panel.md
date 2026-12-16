---
id: C-171
title: "The map panel: whole sheets on fixed places, smooth zoom, a card for a room and for a marked exit, skulls on lairs, popped over or pinned"
tier: B
size: L
wave: 33
depends: [C-163, C-170]
crate: ui
touches:
  - ui/src/map/MapPanel2.svelte, MapCanvas.svelte, RoomCard.svelte, ExitCard.svelte (new)
  - ui/src/lib/sheet.ts (new: view, culling, detail levels, hit testing), ui/tests/sheet.test.ts
  - ui/src/MapPanel.svelte, ui/src/lib/map.ts, lib/goto.ts (the go box and loops, reused)
  - ui/src/lib/gateway.ts (`mapSheet`, `mapRoom`, `mapExit`)
  - docs/web-ui.md ("The map")
---

## Goal

The new page's map is one character's panel that shows the world as it is laid out once, lets
the player zoom from a few rooms to a whole region without a jump, and answers a click on a
room or a marked exit with a card. Everything today's map does, it does.

John (2026-12-16): "I think I like the map view the way it is now though, where in the play or
command panes you can have a character selected and pop out, or pop over, the map view, then
interact with go/loop or the map directly." Of the zoom board: "these text labels overlap and
aren't legible, nor are they useful. I'd rather have a popover or detailed view about a
particular room - like we are planning with edges. I'd say the room shapes look weird as wide
rectangles." And of lairs (2026-12-14): "maybe the way the room is rendered should have a
skull".

## Inputs

- `docs/plan/11-modern-ui.md` "The map"; `ui-mockups/zoom.png` (the drawing),
  `command-map.png` and `command-pinned.png` (popped over, pinned), `cartographer-night.png`
  (an exit's card).
- C-163's messages. `docs/web-ui.md` "The map", all of it: the go box, `◉`, `?` on a row with
  no route, loops (nearest, find, walk once, run, custom loops), `stop`, `stop short` of a
  lair, `centre`, the walk bar.

## Behaviour

- **Opening**: **Map** on a pane or the focused card, `Alt+M`. It belongs to that character
  and follows the focus. **Pop over** floats above the view; **Pin** docks it on the right
  and the view makes room; which, and its size, are kept per browser.
- **The drawing**: the character's sheet, fetched once and kept. Square rooms on an even
  grid, exits as lines between them, no names. The character's room is filled in its colour;
  shops, banks and trainers, lairs (a skull), and exits to another sheet have their own marks,
  as the legend of `zoom.png` shows. A special exit has a mark on its line (door, locked,
  hidden, phrase or command) and one it cannot pass is drawn barred. Rooms visited this run
  are a shade lighter; the route under way and the loop's stops are drawn over the rest.
- **Zoom** with the wheel or a pinch, about the pointer, and pan by dragging; `+`, `-` and
  named steps (Close, Room, Street, Area, Region, Far) for those who want them. Zooming is
  continuous: rooms shrink to dots, then the sheet's shape with its areas' names, with no
  step where the picture rearranges. **Centre** goes back to the character and follows it.
- **Levels**: the character's level is drawn; the one above and below show faintly; a control
  steps up and down and says which level is shown.
- **A room's card** on a click (C-163's `map_room`): its name, kind, what spawns, the shop or
  trainer, a lair's bosses and when each last fell, the distance or why there is no route,
  its exits; **Go here** (with "stop short" ticked for a lair), **Add to loop**, **Centre
  here**. A double click on a room is Go here.
- **An exit's card** on a click on a mark (`map_exit`): what it is, what it needs, whether
  this character has it, what the bot does; **Go through**.
- **An exit to another sheet** is a mark naming where it leads; a click shows that sheet, and
  a "back to Kasimir" button returns.
- **Everything else as today**, restyled: the go box (`Alt+G`), loops and custom loops, walk
  once, run, stop, the walk bar. "Fight on the way" is gone from it: it is the header's
  Combat switch.
- **An old world pack** (no places): the panel shows today's drawing and says the pack needs
  rebuilding.

## Design notes

- A canvas, not one element per room. `lib/sheet.ts` holds the view (scale, origin, level),
  which rooms and exits a view shows and at what detail, and what is under a point; all pure.
  A view never draws more than about 6,000 rooms as squares: below a size on screen they are
  dots drawn in one pass, and far out the sheet is drawn once to an offscreen picture and
  scaled.
- A move changes the marks only. Nothing is fetched or laid out on a move.
- Today's `MapPanel.svelte` stays for today's page; share the go box and the loops lists
  rather than copying them.

## Done when

- `ui/tests/sheet.test.ts`, on a made sheet of 15,000 rooms: any view yields a bounded number
  of things to draw; zooming about a point keeps that point still; the room under a point is
  found at every detail level; a level step shows the right rooms; a misfit exit is a mark,
  never a line.
- On the dev rig, with the stock world: the main sheet opens in under a second after the
  first fetch, and a zoom from Close to Far and back stays smooth (the pull request says the
  frame times measured and on what machine).
- A table in the pull request: each thing "The map" in `docs/web-ui.md` says today's map
  does, and how the new one does it.
- Screenshots at three zooms, of both cards, popped over and pinned.
- `docs/web-ui.md` "The map" describes the new panel beside the old.

## Tests

As above, `npm run check`.

## Notes for the agent

- John's bar for this panel is "smooth, fast and accurate". If a choice trades one of those
  for looks, do not make it.
- How 68 levels are best shown is open; the stepper is the floor. Say what you would do next.
- It depends on C-170 only to keep the UI cards one at a time.
