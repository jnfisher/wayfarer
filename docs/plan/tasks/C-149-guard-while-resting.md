---
id: C-149
title: "A guard is sent while the guard rests or meditates"
tier: B
size: S
wave: 27
depends: [C-068, C-147]
crate: wayfarer-brain
touches:
  - crates/wayfarer-brain/src/party.rs (`MemberInfo::fighting`, `plan_guards`)
  - crates/wayfarer-brain/src/session.rs (`party_info`)
---

## Goal

A guard whose bot is nearly always resting or fighting still gets its `guard` sent.

John (2026-12-09): "Lexi also isn't guarding penny right now despite the setting." Then: "yes
sned it during rest".

## Inputs

Lexi's and Penny's logs on the live host, 2026-12-09 21:46 to 21:54 (local): Lexi's Dark-elf
Royals loop with Penny had her resting, meditating or fighting in every coordinator tick; the
guard waited for a moment with none of them (C-068, from 1.20.0, which refused `guard` while
resting) and never sent it. Rocco and Riley, with gaps between fights and rests, guarded again
at once. quicksilver-dev's `cmd_guard` and `start_guard` (1.20.7) leave the rest and the
meditation as they are.

## Behaviour

- `MemberInfo::fighting`: in combat, or the bot fighting or fleeing; `busy` (rest or fight)
  still holds up a rank change.
- The coordinator sends `guard <ward>` once the guard is not fighting, resting or not. On a
  1.20.0 server the refusal while resting counts as before (three hold it for five minutes).

## Done when

- `party.rs` `no_guard_apart_or_fighting_but_one_while_resting`: a resting guard gets its
  line; a fighting one does not.
