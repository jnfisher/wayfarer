---
id: C-176
title: "The new page becomes the page: every function of the old one checked off, then the old layout removed"
tier: B
size: M
wave: 33
depends: [C-169, C-171, C-175]
crate: ui
touches:
  - ui/src/App.svelte, ui/src/Tile.svelte, StatsPanel.svelte, CombatZoom.svelte, MapPanel.svelte, SettingsPanel.svelte (removed or reduced)
  - ui/src/lib/ (what only they used), ui/tests/
  - docs/web-ui.md (rewritten), docs/README.md, docs/plan/05-ui.md ("Views"), README images
---

## Goal

wayfarer opens on the new page in the Modern theme. The old layout is gone from the code, the
docs describe one page, and nothing a player could do before is missing.

## Inputs

- `docs/plan/11-modern-ui.md`, all of it; "Losing nothing" is this card's checklist.
- `docs/web-ui.md` as it stands: every section describes something that must have a place.
- John's rule for the whole redesign (2026-12-16): "Above all else I Don't want to lose
  functionality".

## Behaviour

- **First, the check, with John.** A table in the pull request with a row for every control,
  key and panel `docs/web-ui.md` describes for the old page: where it is in the new one, and
  a tick made on the live characters. A row with no place is a blocker: the card stops there
  and says "needs John". The removal below does not start until John has said go on this
  table.
- **Then the default**: the new page with no `?ui`; Modern unless the browser has a theme
  chosen; Classic stays a theme. `?ui=old` shows "the old page is gone: its look is the
  Classic theme" once and opens the new one.
- **Then the removal**: the tile grid and its resizing, the drawer, the old stats tab and
  combat zoom, the old map drawing, the old settings form, and the code, tests and key rows
  only they used. The terminal, the go box and loops, the panels and the libraries the new
  page shares with them stay.
- **The docs**: `docs/web-ui.md` rewritten as one description of the new page (views, the
  pane, its controls, the input line, Keys, Reader, the map, Damage, Combat, Settings, the
  panels, themes, keys), with new pictures; `05-ui.md` "Views" points at section 11; the
  README's pictures and demo media are remade.
- The protocol is left as it is. Messages only the old page used (`MapView`'s layout, the
  journey's own fight tick) are listed in the pull request for a later card to retire.

## Design notes

- Two commits at least: the default, then the removal, so the removal can be reverted alone.
- `tools/demo/run.sh` makes the screenshots and scenes; use it for the new media.

## Done when

- The table is complete and John has said go.
- A fresh browser opens on Command in Modern; a browser that had chosen Classic opens in
  Classic.
- `npm run check`, the UI tests and the Rust suite pass with the old components gone; the
  bundle is smaller than before the card and the pull request says by how much.
- `docs/web-ui.md` describes nothing that is not there.

## Tests

As above.

## Notes for the agent

- Do not merge this one on green alone: it waits for John.
