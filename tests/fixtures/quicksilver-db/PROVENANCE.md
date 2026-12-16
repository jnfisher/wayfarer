# Provenance

A snapshot of a live Quicksilver realm's database (SQLite), for looking things up while
developing: the world as the server holds it (rooms, exits, items, monsters, spells, shops,
classes, races, texts) and the realm's state at that moment (monsters alive, items on floors,
shop stock, six characters with their gear and spellbooks). Content version `1.20.3` in its
`world_import` table.

Taken from the server's own daily backup of 2026-12-16 09:30 UTC on silver-mirror
(`quicksilver-20261216-093000.db`, sha256 `59787397…c366031`), copied 2026-12-16, then passed
through `scrub.py` in this directory. This repository is public, so the account data is out:

| What | In this copy |
|---|---|
| `accounts.username` | `player1` to `player6`, by account id |
| `accounts.password_hash`, `accounts.email` | empty |
| The user-id columns (`characters`, `character_profiles`, `evil_points`, `item_ownership`, `bank_books`) | the same `playerN` |
| `events` (the audit log: logins by account, addresses, web tokens) | no rows |
| `account_sanctions`, `ip_bans`, `characters.suicpw` | no rows / empty (they were already) |

Everything else is as the server wrote it, character names included (they are in this
repository's cards already). The file was vacuumed after the scrub, so nothing deleted is left
in free pages, and checked: no account name, email or password hash is in its bytes.

| File | What |
|---|---|
| `quicksilver.db.gz` | The scrubbed database, gzip -9 (3.9 MB; 20.7 MB unpacked, sha256 `11146029…769d6f1e`) |
| `scrub.py` | `python3 -I scrub.py RAW.db OUT.db`: makes the scrubbed copy and prints its checks |

To use it:

```sh
gunzip -c tests/fixtures/quicksilver-db/quicksilver.db.gz > /tmp/quicksilver.db
sqlite3 -readonly /tmp/quicksilver.db "select name from items where name like '%hammer%'"
```

It is a reference, not test input: no test reads it, and none should (the suite uses no
database). It is one morning's state and goes stale; a newer snapshot replaces this file through
`scrub.py`, never a raw copy. Do not edit the file by hand.
