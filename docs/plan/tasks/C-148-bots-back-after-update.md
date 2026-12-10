---
id: C-148
title: "A bot logged off for an update goes back on when the new brain finds the session in the realm"
tier: B
size: S
wave: 27
depends: [C-107, C-112]
crate: wayfarer-brain
touches:
  - crates/wayfarer-brain/src/session.rs (`Session::resume`)
---

## Goal

After an update, every bot that was running or paused is running or paused again, whichever
order the gateway's log-on and the new brain's attach come in.

John (2026-12-09): "great I just updated and all scripts came back off and it killed penny,
wtf?"

## Inputs

The live host's journal, 2026-12-09 21:45:59 to 21:47 (local): the update logged all six
characters off (a hang-up each, Penny and Lexi in a fight with six royal guards), and the
gateway had them back in the realm by 21:46:01, as the new brain attached. Each session had
stored its bot as `stopped` with `on_entry` (C-107), which goes back on only at an entry into
the realm the brain sees. Penny's entry came while the brain was reading her old output, so
the end of the catch-up put her bot back (C-112); the other five sessions were in the realm
when the brain attached, saw no entry, and their bots stayed off. Penny fought on alone with
fleeing off (C-143) and was hung up at 1% HP.

## Behaviour

- When the catch-up ends with the session in the realm, no entry seen, nothing else to resume,
  and a bot kept for the next entry, that bot is put back as at an entry: "Entered the realm:
  putting the bot back as it was", then "Resumed: … (back in the realm)", with fleeing off as
  at every entry (C-143). With `bot.start_on_logon` off it stays off, as before.

## Done when

- `tests/store.rs`
  `a_bot_logged_off_for_an_update_goes_back_on_when_the_new_brain_finds_it_in_the_realm`: a
  stored `stopped` bot with `on_entry` running and a session already in the realm runs its
  loop at its stop again; it stayed stopped without the change.
