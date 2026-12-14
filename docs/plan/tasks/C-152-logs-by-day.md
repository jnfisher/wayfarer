---
id: C-152
title: "Logs are kept by day: a closed day is gzipped, days past the window are deleted"
tier: B
size: M
wave: 28
depends: [C-004, C-032, C-085]
crate: wayfarer-gateway
touches:
  - crates/wayfarer-gateway/src/log.rs (`Segment`, `OutputLog`, `LineLog`, `DayCapture`, `sweep`)
  - crates/wayfarer-gateway/src/gateway.rs (`Options::clock`, the sweep's task)
  - crates/wayfarer-gateway/src/session.rs (the capture follows the day)
  - crates/wayfarer-gateway/src/config.rs (`[logs] keep_days`), accounts.rs (a save keeps it)
  - crates/wayfarer-gateway/src/replay.rs (`Recording::load` on a day directory)
  - ui/src/lib/gateway.ts (a catch-up past chunks that are gone), ui/src/lib/keys.ts (`FILES_HELP`)
  - docs/gateway.md, docs/replay.md, docs/protocol.md, examples/wayfarer.toml
---

## Goal

A character's logs are split by day. A closed day is gzipped and a day older than the window
(90 days unless set) is deleted, so the logs stop growing without limit and everything inside
the window is still there to read and to replay.

John (2026-12-14): "whoa 19gb of wayfarer logs?? We need to fix that.. I like that we hold
logs but that's way too much text." Asked how far back he goes into them, he chose a window,
compressed, with older days deleted.

## Inputs

Measured on the live host, 2026-12-14, six characters logging since 2026-11-01:

| File | All characters | Share | gzip -6 of the last 20 MB |
|---|---|---|---|
| `output.log` | 10.1 GB | 51% | 7.2% |
| `raw.bin` | 6.3 GB | 31% | 6.8% |
| `notes.log` | 1.5 GB | 7.5% | 10.4% |
| `position.log` | 1.5 GB | 7.5% | 6.8% |
| `sent.log`, `sent.bin`, `brain.log` | 0.6 GB | 3% | 12.1% (`sent.log`) |

- 20 GB in 43 days and about 545 MB a day now (some 90 MB a character). Gzipped that is about
  40 MB a day: 90 days is under 4 GB, plus the two days kept plain (about 1 GB).
- Nothing rotates or trims today: each file is one append-only file per character
  (`log.rs`, `capture.rs`).
- Readers of old output: `OutputLog::history` (a binary search of `output.log` by `seq`, for
  the page's scroll-back and a brain's re-sync) and `Recording::load` (the whole of
  `output.log`, `sent.log` and `brain.log` into memory, so a 2 GB file cannot be replayed).
- `docs/gateway.md` "Logs" and `docs/replay.md` "Recording" say what each file is for.

## Behaviour

- **Layout.** `logs/<id>/` holds the live files under the names they have now. A closed day
  is `logs/<id>/<YYYY-MM-DD>/` with the same seven names, each with `.gz` added once it is
  compressed. The day is the UTC day the segment began in: that of its first write, or at
  a restart of the first record in its `output.log`.
- **A new day.** At the session's first write of a later UTC day than its live segment's,
  all seven live files are moved into the day directory together, and new live files are
  started. The session's own writes start a day (output, and the bytes to and from the
  game); what the brain says about it (`notes.log`, `position.log`, `brain.log`) follows,
  so a character that is not connected moves nothing. A directory that already exists is
  never written over: the new one is `<day>-2`, `-3` and so on. Sequence numbers carry on.
  When a brain is attached at that moment the new `brain.log` starts with an `attached`
  record, so a day is a recording by itself.
- **Compression.** The newest closed day stays plain. Every older day directory has its
  plain files gzipped, one file at a time for the whole gateway and off the sessions' tasks:
  written as `<name>.gz.tmp`, synced, renamed to `<name>.gz` with the plain file's modified
  time, and only then is the plain file removed. A `.tmp` left by a crash is removed and the
  file done again.
- **The window.** `[logs] keep_days` in `wayfarer.toml`, 90 when absent; `0` keeps
  everything. A day directory whose newest file was last modified more than that many days
  ago is deleted. Only directories named as a day are ever deleted, never a live file, and
  never a character's newest day or its newest with output in it: its `seq` may have to
  carry on from there.
- **When.** Compression and deletion run at start-up and after each move, one sweep at a
  time over a logs directory (a lock file, so a second gateway started on the same files
  does not undo the first's), on a thread of its own: stopping the gateway never waits for
  a sweep, and a file it was cut short on is done again.
- **Scroll-back.** `history` answers from memory, then the live `output.log`, then the
  newest closed day's while it is plain. Before that the answer is empty, as it is before
  `seq` 1. A request for the chunks after a `seq` whose successors are gone is answered from
  the oldest chunk still read; the page takes that as a gap and carries on (it asked again
  for ever), as the brain already does.
- **Restart.** `seq` carries on from the live `output.log`; when that is empty or missing,
  from the newest day directory's, plain or gzipped.
- **Logs from before this card.** The live files hold weeks. They are one segment, named for
  its first day, moved at the first write after the update, gzipped when the next day
  closes, and deleted `keep_days` after their last write. They are not split by day
  (`raw.bin` and `sent.bin` carry no times).
- **Replay.** `wayfarer replay logs/<id>/<day>` plays that day, plain or gzipped, as the
  session `<id>`.
- **Failures.** A move, a compression or a deletion that fails is a warning and never stops
  a session. Files that could not move stay live and go with the next day's; a file not
  gzipped or a day not deleted is tried again at the next sweep.
- **A character that stops playing** keeps its live files and its newest day as they are.

## Design notes

- **Approaches considered.** (1) Keep everything, gzipped: about 14 GB a year, nothing lost,
  growth slowed but not ended. (2) A window, gzipped, older days deleted: this card. (3) A
  short window kept plain: the least code, and 14 days costs twice the disk of 90 gzipped.
  John chose (2).
- **gzip, with `flate2`.** It is already in `Cargo.lock` with its pure-Rust backend, so
  nothing new is built. On these files gzip -6 is within a tenth of zstd -3 on `output.log`
  and `raw.bin` and smaller on the other three, and `zcat` and `zgrep` are on every host.
- **Move, then reopen.** A file moved while a handle is open goes on taking that handle's
  writes, and they are lost when the file is gzipped and removed. So a session's files are
  one `Segment`: every writer writes under its lock, and opens its file again when the
  segment's generation has passed since it opened it. That holds for `OutputLog`'s `File`,
  each `LineLog`'s, and the capture the session task holds (`DayCapture`, around
  `wayfarer_telnet::Capture`, which is unchanged).
- **One segment day per session**, held in memory and read at start-up from the live
  `output.log`'s first record; a session with no output yet starts its segment today.
- **A clock the tests set.** `now_ms()` is called inside `append`; the day test needs it
  passed in (through `Options`, or a clock handed to the logs), so no test sleeps.
- **The sweep** is one function over `logs/`: gzip what is due, delete what is past the
  window. Never two at once; not under `spawn_blocking`, whose tasks a runtime waits for
  when it is dropped (a stop during the first long pass would wait it out).
- **Left out:** splitting the old files by day, reading `.gz` for scroll-back, a cap by
  size, a control in the page for `keep_days`, and any change to what is logged.

## Done when

- A session writing across a UTC midnight leaves `logs/<id>/<day>/` with all seven files
  and carries on in new live files; no byte or record is in neither place or in both.
- A day directory that is not the newest holds only `.gz` files, each gunzipping to exactly
  what the plain file held.
- With `keep_days = 1` a day directory last written two days ago is gone after a sweep; with
  `0` it is not; a directory not named as a day is untouched.
- `history` across the midnight boundary returns the same chunks as before the move, and a
  query before the oldest plain chunk returns none.
- A gateway restarted with an empty live `output.log` gives the next chunk the `seq` after
  the newest day's last, plain and gzipped.
- `Recording::load` on a gzipped day directory gives the same recording as on the plain
  files, with the character's id.
- `wayfarer.toml` without `[logs]` loads with 90 and is saved back unchanged; with it, a
  save from the Accounts panel keeps it.
- The page, sent chunks that start past the one it asked after, writes them and asks on
  from their last (`ui/tests/gateway.test.ts`).
- `docs/gateway.md` "Logs", `docs/replay.md` "Recording", `docs/protocol.md` and
  `FILES_HELP` describe the layout, the window and the answer past a gap.

## Tests

In-process, in a temporary directory, on the test clock:

- `log.rs`: the move at midnight for `OutputLog` and `LineLog` (records land in the new
  files; the old ones are whole); `history` over live, plain day and gzipped day; `seq`
  recovered from a plain and from a gzipped day; a name that exists gets `-2`.
- The sweep: gzip of all but the newest day, byte for byte; a leftover `.gz.tmp`; the
  modified time kept; deletion by `keep_days`, `0`, and a directory with another name.
- `tests/gateway.rs`: a connected session across midnight: `raw.bin` and `sent.bin` written
  after the move are in the live files, with the wire bytes before it in the day directory.
- `tests/replay.rs`: a day directory, plain and gzipped; a day whose `brain.log` begins
  with the `attached` record the move wrote.
- `tests/gateway.rs`: a gateway's sweep at start, with the config's `keep_days`, and after a
  move. `log.rs`: one sweep at a time; the newest day with output outlives the window; an
  answer past a gap starts at the oldest chunk, in memory or on disk.
- `config.rs`: `keep_days` absent, set, and through `save`.

## Notes for the agent

- This repository is public: the measurements above say "the live host" and no more.
- The first start after this card on a host with old logs moves them (renames, instant) and
  gzips them when the next day closes: about 20 GB on the live host, some ten minutes of one
  core on a small machine with no fan. Say so in the PR description under "On update".
- A recording of a day begins in the realm, with no logon in it. Check what the replay's
  session state shows for one, and say it in `docs/replay.md`; do not invent a logon.
- Check that the page treats an empty `history` answer above the oldest plain chunk as the
  top of the scroll-back and does not ask again in a loop (`ui/src/lib/gateway.ts`).
- Not a KB matter: nothing here is a fact about the game.
- Run `scripts/live-check.sh` (the logon and log-off scenario) before the PR.
