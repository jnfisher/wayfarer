---
id: C-141
title: "Any line with no prompt after it is answered with an empty line when anything waits for a prompt"
tier: B
size: S
wave: 27
depends: [C-140]
crate: wayfarer-brain
touches:
  - crates/wayfarer-brain/src/session.rs (`nudge_at`, `NUDGE_QUIET`)
  - crates/wayfarer-brain/tests/party.rs
  - docs/brain.md ("Typing beside the bot")
---

## Goal

The brain never sits waiting for a prompt the game will not print until its next tick.

John (2026-12-05), with v0.1.62 deployed: "frontrank movement just froze lexi again". And:
"if frontrank (or any rank msg) comes and there's no prompt the brain should never just sit
there. why does this keep coming up? have it hit enter to get a prompt in that scenario".

## Inputs

Lexi's logs on the live host (2026-12-05, 18:28:16):

- Lexi's `look` was answered with its prompt. The coordinator queued her `par`; then
  "Penny just moved to the front rank in your group." arrived with no prompt after it.
- A queued action goes only at a prompt. C-140's empty line went only with nothing queued,
  so neither moved: `par` went at the next combat round, 5 s later.
- Why it kept coming up: each fix covered one thing that waits for a prompt (typed lines in
  C-101 and C-138, the bot's decision in C-140); a queued action has its own wait.

## Behaviour

- One rule for all of them: with something waiting for a prompt (the bot running, an action
  queued, a typed line), nothing in flight, the last line sent answered, and a whole line
  shown since with no prompt after it, the brain sends an empty line once the game has been
  quiet `NUDGE_QUIET` (now 500 ms). Resting or meditating as well: an empty line ends
  neither.

## Done when

- `tests/party.rs`
  `a_rank_line_with_no_prompt_after_it_is_answered_with_an_empty_line`: the fake game prints
  the other member's rank line with no prompt, as the live server does, and the leader sends
  an empty line after it.
- `docs/brain.md` "Typing beside the bot" says so.
