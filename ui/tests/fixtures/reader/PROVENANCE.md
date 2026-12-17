# Reader's recorded stretch (C-169)

`stretch.txt` is a hand-written stretch of game output in the stock game's own words and
colours (a room, a fight with a spell, talk, a line no pattern knows, a death, then the
full-screen editor's clear). `\e` stands for ESC; a line is CR LF; `<SEND cmd>` is a command
sent before the text after it, whose echo follows the prompt.

`events.json` is what the brain sends the page for it: the text fed to `wayfarer-parse` with
the registry built from `tests/fixtures/world/` (the stock 1.11p export), each event in the
wire's `event` shape (offsets of `colours` in UTF-16 units), with the brain's `screen` event
for the `ESC[2J` before the first event of its line. Made on 2026-12-17 for C-169; never
edited by hand, so a change to the parser that changes these events is a new fixture.

It is made by an ignored test beside the brain's event messages
(`reader_fixture` in `crates/wayfarer-brain/src/session.rs`), from the repository's root:

    cargo test -p wayfarer-brain --lib -- --ignored reader_fixture

Each `<SEND cmd>` ends a chunk (seq 0, 1, ...) and tells the parser `cmd` was sent; the last
chunk is followed by the parser's `finish`. Each event is the brain's wire `event` without its
`type` and `session`, one a line, spaced as Python's `json.dumps`.
