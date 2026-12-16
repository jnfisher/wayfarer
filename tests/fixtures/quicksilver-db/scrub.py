"""Make a copy of a quicksilver database with the account data taken out.

usage: python3 -I scrub_qsdb.py RAW.db OUT.db
"""
import re
import shutil
import sqlite3
import sys

raw, out = sys.argv[1], sys.argv[2]
shutil.copyfile(raw, out)
db = sqlite3.connect(out)
db.execute("pragma secure_delete = on")

accounts = db.execute("select id, username, email from accounts").fetchall()
new_name = {old.lower(): "player%d" % aid for aid, old, _ in accounts}

# Every column that holds an account's user-id.
userid_cols = [
    ("characters", "userid"),
    ("character_profiles", "userid"),
    ("evil_points", "userid"),
    ("item_ownership", "userid"),
    ("bank_books", "userid"),
]
for table, col in userid_cols:
    for old, new in new_name.items():
        db.execute(f'update "{table}" set "{col}" = ? where lower("{col}") = ?', (new, old))

for aid, old, _ in accounts:
    db.execute("update accounts set username = ?, password_hash = '', email = '' where id = ?", ("player%d" % aid, aid))

db.execute("update characters set suicpw = ''")
# The audit log: logins by account name, addresses, web tokens.
db.execute("delete from events")
db.execute("delete from account_sanctions")
db.execute("delete from ip_bans")
db.commit()
db.execute("pragma journal_mode = delete")
db.execute("vacuum")
db.commit()

# Check: nothing left of the old names, emails or hashes, in any column or in the file's bytes.
print("integrity:", db.execute("pragma integrity_check").fetchone()[0])
print("accounts:", db.execute("select id, username, password_hash, email from accounts").fetchall())
print("characters:", db.execute("select firstname, userid, account_id from characters order by id").fetchall())
print("events:", db.execute("select count(*) from events").fetchone()[0])
db.close()

data = open(out, "rb").read().lower()
problems = 0
for aid, old, email in accounts:
    needles = [old] + ([email] if email else [])
    for n in needles:
        # A user-id as a whole word; a short one can be part of a game text, so show what surrounds it.
        for m in re.finditer(rb"(?<![a-z0-9])" + re.escape(n.lower().encode()) + rb"(?![a-z0-9])", data):
            ctx = data[max(0, m.start() - 30): m.end() + 30]
            print("  left over, account %d, near: %r" % (aid, ctx))
            problems += 1
for marker in (b"$argon2", b"web:", b"127.0.0.1", b"password"):
    n = data.count(marker)
    print("bytes %r: %d" % (marker, n))
print("whole-word leftovers:", problems)
