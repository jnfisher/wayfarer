# wayfarer-parse

The game's terminal text to a stream of named events with fields (docs/plan/03-engine.md
section 1). A port of the prototype's `test/play/patterns.py` (jnfisher/mmud-exploration),
checked line for line against it (`tests/golden.rs`).

```rust
let texts = GameTexts::from_export("tests/fixtures/world")?;   // or WorldPack::game_texts()
let reg = Arc::new(Registry::new(&texts));                     // ~100 ms, share it
let mut parser = Parser::new(reg);                              // one per session
for ev in parser.feed(chunk) { /* ev.name, ev.fields, ev.line, ev.seq, ev.line_no */ }
parser.sent("a rat");                                          // so its echo is `echo`
```

- **Patterns**: the static table (`tests/fixtures/parse-golden/patterns.json`, embedded at
  compile time) and about 6,400 patterns generated at load time from the world's WCCMSG
  records: monster arrivals, deaths, hits and misses, weapon verbs, spell texts, and every
  other game message (`wccmsg`). Room names make `room_title`. Quicksilver 1.20's new lines
  (`tests/fixtures/qs120/patterns-1.20.json`: openings, weaves, `guard`, a weapon's Str
  requirement) are registered for every server at priority 40 (39 for the `_victim` forms),
  marked `Pattern::rules == Some("1.20")`; no stock line matches them
  (`docs/kb/quicksilver-1.20.md`).
- **Matching**: each pattern is indexed by its rarest literal word; a line is tried only
  against the patterns keyed by one of its words, plus about a hundred always tried, best
  priority first. Regexes compile on first use.
- **Incremental**: a line is classified when it is complete; a prompt (no newline) when a
  chunk ends with it. Wrapped displays (exits, `You notice`, `Also here`, `You are carrying`,
  keys) wait for the line that ends them. Any split of the text gives the same events, except
  a prompt cut before the end of its resting mark (reported twice; see `Parser`).
- **Prompt**: the standard form, `set statline custom` templates, the generic `[...hp=...]:`
  form and statline OFF (`PromptParser`).
- **Every line is an event**: lines nothing recognises are `unknown` (`unclassified`), or
  `room_desc` after a room title.
- **Colours**: each line's event carries the line's colours (`Event::colours`, SGR parameters
  at byte offsets, the colour in force at its start first); a prompt and an echo none.
- **Full-screen sequences**: a clear (`ESC[2J`) or a cursor placed (`ESC[row;colH`) is no
  event; `Parser::take_screens` gives those seen, by the line they were in, told once and at
  the end of the chunk while that line is unfinished (C-169: the brain sends them to the page
  as `screen`).
- `helpers`: splitting exits, the inventory list and `Also here`.
- **Game texts** come from the stock-world export (`GameTexts::from_export`) or from plain
  records (`GameTexts::from_records`), which `wayfarer_world::WorldPack::game_texts` fills
  from the world pack. Either gives the same registry.
- **Typed events** (`typed::GameEvent::from_event`, or `GameEvent::from(&event)`): the events
  the character model reads, with numbers parsed and lists split: the prompt (every value
  optional; the standard prompt has no maxima), the status screen (`StatusName`,
  `StatusRace`, `StatusClass`, `StatusHits`, `StatusMana`, `StatusStat`), `Health`,
  `ExpScreen`, room title, exits and darkness, combat on and off, monster deaths, exp gained,
  damage, healing, resting, unconscious, killed, lives left, poison and its cure, blind, stunned,
  inventory, wealth and encumbrance. A line nothing recognised is `Unknown`; every other
  event is `Other`, with the event. Values the patterns capture in unnamed groups (the stat
  lines, and the skill at the end of the race, class, hits and mana lines) are read from the
  event's line.

Python regex sources are kept as the prototype builds them (specificity and index keys are
computed on that text) and translated to the `regex` crate's syntax to compile (`pyre.rs`).

Tests: `cargo nextest run -p wayfarer-parse`. Speed, by hand:
`cargo test --release -p wayfarer-parse --test speed -- --ignored --nocapture`.
