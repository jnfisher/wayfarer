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
