---
id: C-146
title: "A party member over its own rest lines but not full rests with the party"
tier: B
size: S
wave: 27
depends: [C-045, C-139]
crate: wayfarer-brain
touches:
  - crates/wayfarer-brain/src/recover.rs (`Recover::step`)
---

## Goal

When the party rests, every member with the leader that has anything to get back rests or
meditates with it, not only those under their own rest-until lines.

John (2026-12-07): "why isnt penny meditating when lexi does? I thought we made it so
followers would rest/med when the leader did?"

## Inputs

Penny's and Lexi's logs on the live host, 2026-12-07 21:15 to 21:16 (local): Lexi knelt to
meditate in the Royal Guardroom; Penny, HP full and mana 145 (over her mana rest-until line of
75%), narrated "Recover: Resting for Lexi (88%)" and sent no `rest` or `meditate`. Her
Recover took her for rested, and a rested member in a party rest only waited.

## Behaviour

- In a party rest, a member that is rested by its own lines but not full (HP or mana under
  the maximum) is not done: its Recover goes on to the rest it sends anyway, `meditate` on
  1.20 for a character with Meditate, `rest` otherwise, narrated "Recover: meditating with the
  party".
- It waits ("Recover: Resting for …") only when full (1.20 refuses `meditate` then and ends a
  rest at once), already resting, or with a fight in the room.

## Done when

- `tests/party.rs` `a_follower_over_its_lines_but_not_full_rests_with_the_party`: the
  follower at 33 of 35 (over its rest-until line) sends `rest` while the leader at 40% rests;
  it timed out without the change.
