---
id: C-175
title: "The other panels in the new page: Parties, Blessings, Gear planner, Accounts, Dev and Help, restyled and one click from the bar"
tier: C
size: M
wave: 33
depends: [C-174]
crate: ui
touches:
  - ui/src/PartiesPanel.svelte, BlessingsPanel.svelte, GearPlanner.svelte, AccountsPanel.svelte, DevPanel.svelte, Help.svelte
  - ui/src/shell/Shell.svelte, TopBar.svelte, ui/src/lib/keys.ts
  - docs/web-ui.md
---

## Goal

The panels that keep their function keep it in the new page, looking like the rest of it:
each opens from the bar's menu or its key as a view of its own, drawn with the theme's tokens,
with nothing taken out.

## Inputs

- `docs/plan/11-modern-ui.md` "What the page is", "Losing nothing".
- `docs/web-ui.md` "The parties", "The blessings", "The gear planner", "The accounts", "The
  dev panel", "Keys".

## Behaviour

- Parties (`Alt+P`), Blessings (`Alt+B`), the Gear planner (`Alt+E`), Accounts (`Alt+A`), Dev
  (`Alt+D`) and Help (`?`) each open over the view from the menu and their key, and close
  with `Esc` or the key again. The ones about a character open on the focused one and can
  change character at their top.
- Each does everything `docs/web-ui.md` says it does today. No control is removed, renamed or
  moved to another panel.
- They are drawn with tokens only: in Modern they match the new views, in Classic they look
  as they do today.
- **Help** is rewritten for the new page from the one key table (`lib/keys.ts`): the views,
  the pane's controls, the map, the input line's prefixes, Keys mode, Pause all. Today's page
  keeps today's help.
- The drawer is not part of the new page after this card: nothing in it opens one.

## Design notes

- The same components serve both pages; a prop or the shell's context says which frame they
  are in. Do not fork them.

## Done when

- For each panel, a list in the pull request of what `docs/web-ui.md` says it does, each
  ticked in the new page on a live character.
- The key table's test against the docs holds for both pages.
- Screenshots of each in Modern and Classic.

## Tests

`npm run check`; the panels' existing tests hold.

## Notes for the agent

- This card is styling and wiring. If a panel wants redesigning, write that down for John and
  leave the panel as it works.
