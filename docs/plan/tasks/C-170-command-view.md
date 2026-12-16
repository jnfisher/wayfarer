---
id: C-170
title: "The Command view: a card for every character, grouped by party, with the focused one's room, the party's log and its attacks"
tier: B
size: L
wave: 33
depends: [C-164, C-168, C-169]
crate: ui
touches:
  - ui/src/command/Command.svelte, Card.svelte, PartyFrame.svelte, RoomBar.svelte, PartyLog.svelte (new)
  - ui/src/lib/command.ts (new), ui/src/lib/parties.ts, ui/tests/command.test.ts
  - ui/src/shell/TopBar.svelte (the Command tab)
  - docs/web-ui.md ("Command")
---

## Goal

One screen to watch everyone: who is with whom, how each is doing, what needs attention, and
for the character in focus the room it is in, what its party has just done and what its
attacks are worth. It is the new page's first tab.

John, of the first drafts (2026-12-14): "I'd like higher information density in general." On
the delight pass (2026-12-15): "no need for the moments … can HP bars animate to grow up and go
down- no need for dot pulses. how are parties laid out to make clear those characters are
together?" And (2026-12-16): "how would the command view look with multiple parties?", his own
six being two parties of two and two solo.

## Inputs

- `docs/plan/11-modern-ui.md` "Command"; `ui-mockups/README.md` for what the pictures get
  wrong; `command.png`, `command-groups.png`, `command-alerts.png`.
- `docs/plan/10-party-play.md`; the party's state on the wire (`PartyStatus`, each member's
  rank, guard, attack-last, separated) and `ui/src/lib/parties.ts`.
- C-164 (`here`), C-168 (`paneControls`), C-169 (`lib/reader.ts`), C-167 (`InputLine`).

## Behaviour

- **Cards**, one per character: its class badge, name (a mark on a leader), class and level;
  the HP bar and numbers; the mana bar and numbers for a class with mana; exp per hour and
  "L39 in 6 m" (time to the next level at this pace, left out when not known); the narration
  line; small tags for a guard ("guards Replay1", "guarded by Waychecka"), attack-last, rank.
  Bars move to a new length over about 300 ms. Nothing pulses, and there are no toasts,
  records or streaks.
- **Groups.** A frame per party, headed "Party · Elsabet leads · Lava Cavern · both in the
  lair" with the party's exp per hour; members in rank order, front to back. A member apart
  from its leader is drawn dashed inside the frame with where it is ("2 rooms N · party
  waits", "walking to leader"). Characters in no party are in a frame "On their own". Frames
  wrap; six cards fit one row at 1440 wide.
- **Alerts** change the card, not the page: dead, disconnected, lost, hung up, under its flee
  line. The card takes the state's colour on its edge and bar, and the narration says what
  happened in the brain's own words. No sound.
- **Focus.** A click or `Alt+1` to `Alt+6` focuses a card. The focused card shows the pane's
  controls (C-168) under its narration; the others show none. Below the cards, for the
  character in focus:
  - **the room**: its title, what kind of room it is in a few words ("a lair · fills to 6 · 4
    inside", from what the brain knows), who and what is here as chips (C-164), the exits,
    and **Map**. The bar looks the same in every room.
  - **the party's log**: the last lines that matter from every member of the focused
    character's party, by time, newest at the bottom: kills and exp, blows taken, casts with
    their amounts as chips (an element's mark on each), heals, loot, flees, deaths, and the
    brain's own notices. It is `lib/reader.ts`'s rows, filtered and merged. An area cast shows
    the one amount the game showed.
  - **its attacks this run**: its sources by share of damage, each with its average per cast
    or swing, from the combat numbers (C-159 when it is in; today's rows until then), and the
    bar to the next level.
- **The input line** at the bottom is Play's, sending to the focused character with the same
  prefixes.

## Design notes

- `lib/command.ts`: grouping, the party's header line, which alert a state is, which events
  the log keeps. Pure, tested. The components draw.
- No terminal here; a double click on a card opens Play on that character alone.

## Done when

- `ui/tests/command.test.ts`: one party of five with one apart; two parties of two and two on
  their own; each alert; the log merged from two members in time order with an unknown event
  left out; a class without mana has no mana bar.
- Screenshots beside the three mock-ups, in Modern and Classic.
- `docs/web-ui.md` has "Command"; the tab is first and is where the new page opens.

## Tests

As above, `npm run check`.

## Notes for the agent

- The mock-up's five amounts for one earthquake, "4.6 targets" and "chain ×3" are wrong about
  the game; `docs/plan/12-combat-numbers.md` says what can be shown.
- The warm tint of the room bar in the lava cavern is the dropped "mood". Leave it out.
