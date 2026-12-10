---
id: C-147
title: "A PARTY row without a ward ends a guard once a screen has shown one"
tier: B
size: S
wave: 27
depends: [C-068, C-144]
crate: wayfarer-brain
touches:
  - crates/wayfarer-brain/src/guard.rs (`Guard::row`, `screen_shows`)
  - crates/wayfarer-brain/src/session.rs (the PARTY rows go to `Guard::row`)
---

## Goal

A guard the game ended without telling the guard is sent again, instead of the guard's
session believing it still guards.

John (2026-12-09): "ok listen guarding in the bot isnt working well, rocco is currently not
guarding sasha.. why?"

## Inputs

Rocco's and Sasha's logs on the live host, 2026-12-08 19:43 to 19:44 (local) and the day
after: Rocco trained to level 44 and then `train stats`; Sasha's screen said "Rocco just left
the Realm." and "Rocco stops guarding you.", Rocco's nothing. His session stayed in the realm
for the brain, so no login reset its guard; every `par` since showed `Rocco Ashvale … -
Frontrank` with no ward, and the session ignored a row without a ward (a 1.20.0 screen shows
none). It took itself for Sasha's guard and sent no `guard sasha` for over a day.

## Behaviour

- Each PARTY row goes to `Guard::row`: the character's own row with a ward is its guarding,
  another's naming the character is its guard (as before).
- Once a screen since the login has named a ward (`screen_shows`: the server is 1.20.7), the
  character's own row without one ends its guarding, and its guard's row without one ends its
  guarded-by. Before that a bare row says nothing, as on 1.20.0.
- The coordinator then has the guard send `guard <ward>` again (C-068).

## Done when

- `guard.rs` `a_party_screen_row_without_a_ward_ends_a_guard_once_screens_show_them`.
