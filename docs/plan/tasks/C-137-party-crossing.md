---
id: C-137
title: "A crossing is the party's: it ends for every member at once, the leader included"
tier: A
size: S
wave: 26
depends: [C-121]
crate: wayfarer-brain
touches:
  - crates/wayfarer-brain/src/party.rs (the crossing set; `MemberInfo::room_shown_at`)
  - crates/wayfarer-brain/src/session.rs (`room_shown_at`)
  - docs/brain.md "A crossing is the party's"
---

## Goal

In the Black Wasteland on 2026-11-29 the party went through `go vortex`. Asa looked after the
vortex's five-second wait at 11:54:31 and her crossing ended. Sasha, the leader, was fighting,
so her look only went out at 11:54:32. In that second the coordinator compared Asa's new room
with the room Sasha's belief still had, and walked Asa back through the vortex.

John (2026-11-29): the bots must trust a move like `go vortex` and let it settle. Everyone
types it, everyone assumes it worked, and nobody moves until everyone has had feedback from
it, a look, keeping in mind the room may be dark. Moves the game's follow carries need nothing
new.

## Behaviour

- The crossing after a leader's room command ends for every member at once. It ends once
  every member that went, the leader included, has had a room screen after the script's wait
  (lit or too dark to see), or once the ten-second window after its wait is over.
- Until then each follower that went is "going through `go vortex`": it is not walked back,
  not formed up and not left behind, and the leader waits. Fighting, casting and healing go on.
- After that, a member not where the leader is walks back to her and she waits for it, as for
  any member the game dropped (John, 2026-11-29).

## Design notes

- `MemberInfo::room_shown_at`: the last room screen, lit or dark. `room_seen_at`, lit only,
  stays as it was for the left-behind check.
- The leader's wait counts from when the coordinator first saw its phrase (`Commanded::since`).
- Out of scope, for a card of their own: Asa's flee from an empty room, and a flee that
  never takes the vortex.

## Done when

- A follower that has looked while the leader has not is still crossing: no walk back, no
  forming up.
- A dark landing ends a member's part of the crossing.
- A leader that never looks holds the crossing for the window only.
