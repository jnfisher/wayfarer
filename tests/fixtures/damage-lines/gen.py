#!/usr/bin/env python3
"""Export the Quicksilver db in wayfarer's world-export shape, and build every damage line."""
import sqlite3, json, gzip, os, sys, re
db = sqlite3.connect('/tmp/qs/qs.db'); c = db
OUT = '/tmp/audit/qsexport'; os.makedirs(OUT, exist_ok=True)

def dump(name, rows):
    with gzip.open(f'{OUT}/{name}.jsonl.gz', 'wt') as f:
        for i, r in enumerate(rows, 1):
            r = dict(_id=i, **r); f.write(json.dumps(r) + '\n')

msgs = {n: [a, b, d] for n, a, b, d in c.execute('select number,text0,text1,text2 from messages order by number')}
dump('WCCMSG', [dict(number=n, msgs=m) for n, m in msgs.items()])
mons = {}
for n, name, arr, dth in c.execute('select number,name,arrivemsg,deathmsg from monsters order by number'):
    mons[n] = dict(number=n, name=name, arrivemsg=arr, deathmsg=dth, atktypes=[0]*5, hitmsgs=[0]*5, defmsgs=[0]*5, missmsgs=[0]*5)
atk = c.execute('select monster,slot,kind,accuracy,hitmsg,defmsg,missmsg,hitspell from monster_attacks').fetchall()
for m, s, k, acc, h, d, mi, hs in atk:
    if m in mons and s < 5:
        mons[m]['atktypes'][s] = k; mons[m]['hitmsgs'][s] = h; mons[m]['defmsgs'][s] = d; mons[m]['missmsgs'][s] = mi
dump('WCCKNMSR', mons.values())
iab = {}
for i, s, a, v in c.execute('select item,slot,ability,value from item_abilities order by item,slot'):
    iab.setdefault(i, []).append((a, v))
items = c.execute('select number,name,item_type,hitmsg,missmsg,destroymsg from items order by number').fetchall()
dump('WCCITEMS', [dict(number=n, name=nm, hitmsg=h, missmsg=m, destroymsg=d, abilities=[a for a, _ in iab.get(n, [])], abilvals=[v for _, v in iab.get(n, [])]) for n, nm, t, h, m, d in items])
sab = {}
for s, sl, a, v in c.execute('select spell,slot,ability,value from spell_abilities order by spell,slot'):
    sab.setdefault(s, []).append((a, v))
spells = {r[0]: dict(number=r[0], name=r[1], shortnm=r[2], type=r[3], target=r[4], element=r[5], msgnum=r[6], mana=r[7], flags=r[8], energy=r[9], level=r[10], duration=r[11]) for r in c.execute('select number,name,shortnm,spell_type,target,element,msgnum,mana,flags,energy,level,duration from spells order by number')}
dump('WCCSPELS', [dict(**s, abilities=[a for a, _ in sab.get(n, [])], abilvals=[v for _, v in sab.get(n, [])]) for n, s in spells.items()])
dump('WCCMP001', [dict(map=m, room=r, name=n) for m, r, n in c.execute('select map,room,name from rooms order by map,room')] if 'map' in [x[1] for x in c.execute('pragma table_info(rooms)')] else [dict(name=n) for (n,) in c.execute('select name from rooms')])

# ---------- the server's formatter (fmt_msg)
def fmt(t, *args):
    out = []; i = 0; k = 0
    while i < len(t):
        ch = t[i]
        if ch != '%': out.append(ch); i += 1; continue
        j = i + 1
        while j < len(t) and t[j] in 'lh': j += 1
        if j < len(t) and t[j] == '%': out.append('%'); i = j + 1
        elif j < len(t) and t[j] in 'sdui':
            if k < len(args): out.append(str(args[k])); k += 1
            i = j + 1
        elif j >= len(t) and j == i + 1: out.append('%'); i = j
        else: out.append(t[i+1:j]); i = j
    return ''.join(out)
def up(s): return s[:1].upper() + s[1:] if s[:1].isascii() else s

L = []
def add(kind, line, **exp):
    for part in [p for p in line.split('\r') if p.strip() != '']:
        pass
    L.append(dict(id=len(L), kind=kind, line=line, **exp))

MON, WHO, VIC = 'giant rat', 'Thornwyn', 'Aldric'
# ---------- A. weapon verbs
hitrows = {}
for n, nm, t, h, m, d in items:
    if h and h in msgs: hitrows.setdefault(h, []).append(nm)
missrows = {}
for n, nm, t, h, m, d in items:
    if m and m in msgs: missrows.setdefault(m, []).append(nm)
def alts(t): return t.split('|')[:5]
builtin = [('punch', 'punches', 'punches'), ('kick', 'kicks', 'kicks'), ('jumpkick', 'jumpkicks', 'jumpkicks'), ('attack', 'attacks', 'attacks')]
verbsets = []
for h, names in hitrows.items():
    a0, a1, a2 = (alts(x) for x in msgs[h])
    for i in range(len(a0)):
        verbsets.append((f'msg {h} ({names[0]})', a0[i], a1[i] if i < len(a1) else '', a2[i] if i < len(a2) else ''))
for b in builtin: verbsets.append(('built-in', *b))
for src, v0, v1, v2 in verbsets:
    add('own_hit', f'You {v0} {MON} for 23 damage!', src=src, verb=v0, target=MON, dmg=23)
    add('own_crit', f'You critically {v0} {MON} for 23 damage!', src=src, verb=v0, target=MON, dmg=23)
    add('own_backstab', f'You surprise {v0} {MON} for 23 damage!', src=src, verb=v0, target=MON, dmg=23)
    add('own_crit_backstab', f'You critically surprise {v0} {MON} for 23 damage!', src=src, verb=v0, target=MON, dmg=23)
    add('own_opening', f'You find an opening and {v0} {MON} for 23 damage!', src=src, verb=v0, target=MON, dmg=23)
    add('room_hit', f'{WHO} {v2} {MON} for 23 damage!', src=src, verb=v2, who=WHO, target=MON, dmg=23)
    add('room_crit', f'{WHO} critically {v2} {MON} for 23 damage!', src=src, verb=v2, who=WHO, target=MON, dmg=23)
    add('room_backstab', f'{WHO} surprise {v2} {MON} for 23 damage!', src=src, verb=v2, who=WHO, target=MON, dmg=23)
    add('room_opening', f'{WHO} finds an opening and {v2} {MON} for 23 damage!', src=src, verb=v2, who=WHO, target=MON, dmg=23)
    add('pvp_victim_hit', f'{WHO} {v1} you for 23 damage!', src=src, verb=v1, who=WHO, dmg=23)
missets = []
for m, names in missrows.items():
    a0, a1, a2 = (alts(x) for x in msgs[m])
    for i in range(len(a0)):
        missets.append((f'msg {m} ({names[0]})', a0[i], a2[i] if i < len(a2) else ''))
missets.append(('built-in', 'swing at', 'swings at'))
for src, v0, v2 in missets:
    add('own_miss', f'You {v0} {MON}!', src=src, verb=v0, target=MON)
    add('own_dodged', f'You {v0} {MON} who dodges your attack!', src=src, verb=v0, target=MON)
    add('own_glance', f'Your {v0} {MON} hits, but glances off its armour.', src=src, verb=v0, target=MON)
    add('room_miss', f'{WHO} {v2} {MON}!', src=src, verb=v2, who=WHO, target=MON)

# ---------- C. monster blows
seen = set()
for m, s, k, acc, h, d, mi, hs in atk:
    if k != 1 or not h or h not in msgs or h in seen: continue
    seen.add(h)
    t0, t1, _ = msgs[h]
    name = mons[m]['name']
    if t0.strip(): add('mon_hits_you', up(fmt(t0, name, 17, '*', '*')), src=f'msg {h} ({name})', mon=name, dmg=17, tpl=t0)
    if t1.strip(): add('mon_hits_other', up(fmt(t1, name, VIC, '17', '*', '*')), src=f'msg {h} ({name})', mon=name, victim=VIC, dmg=17, tpl=t1)

# ---------- D. spells
DMG = {1, 17, 8}
AREA_NONAME = {3, 9, 10, 11, 12, 13}
def is_dmg(n): return any(a in DMG for a, _ in sab.get(n, []))
# what a player can cast: scrolls (LinkSpell 42), item casts (OneTimeCast 43), spellbooks, and their EndCast chains
player = set()
for i, ab in iab.items():
    for a, v in ab:
        if a in (42, 43) and v in spells: player.add(v)
try:
    for (s,) in c.execute('select distinct spell from character_spellbook'): player.add(s)
except Exception as e: print('spellbook', e, file=sys.stderr)
learn = set(player)
def chain(n, acc):
    for a, v in sab.get(n, []):
        if a in (151, 164) and v in spells and v not in acc: acc.add(v); chain(v, acc)
for n in list(player): chain(n, player)
moncast = set()
for m, s, k, acc, h, d, mi, hs in atk:
    if k == 2 and acc in spells: moncast.add(acc)
    if hs in spells: moncast.add(hs)
for (s,) in c.execute('select distinct spell from monster_spells'):
    if s in spells: moncast.add(s)
for n in list(moncast): chain(n, moncast)
DEFAULT = ['You cast %s on %s.', '%s cast %s on you.', '%s cast %s on %s.']
for n, s in spells.items():
    if not is_dmg(n): continue
    t = msgs.get(s['msgnum']) if s['msgnum'] else None
    hasmsg = t is not None
    t = t or DEFAULT
    alt = bool(s['flags'] & 1); area = s['target'] in AREA_NONAME
    tn = '' if area else MON
    meta = dict(src=f"spell {n} {s['name']}", spell=s['name'], spellno=n, alt=alt, area=area, hasmsg=hasmsg, element=s['element'],
                learn=n in learn, chained=(n in player and n not in learn), tpl=t, dur=s['duration'], energy=s['energy'], tgt=s['target'], start=next((msgs.get(v) for a, v in sab.get(n, []) if a == 120 and v in msgs), None), endcast=[v for a, v in sab.get(n, []) if a in (151,164)], hasnum=('%d' in t[0]))
    if n in player:
        own = fmt(t[0], tn, 31) if alt else fmt(t[0], s['name'], tn, 31)
        if t[0].strip(): add('own_spell', own, target=tn, dmg=31, **meta)
        else: add('own_spell_silent', '', dmg=31, **meta)
        room = fmt(t[2], tn, '31') if alt else fmt(t[2], WHO, s['name'], tn, '31')
        if t[2].strip(): add('room_spell', room, who=WHO, target=tn, dmg=31, **meta)
    if n in moncast or n in player:
        mname = 'dark cleric'
        you = fmt(up(t[1]), 31) if alt else up(fmt(t[1], mname, s['name'], 31))
        if t[1].strip(): add('spell_on_you', you, mon=mname, dmg=31, bymon=n in moncast, **meta)
        mroom = up(fmt(t[2], VIC, '31', '*', '*') if alt else fmt(t[2], mname, s['name'], VIC, '31'))
        if t[2].strip() and n in moncast: add('mon_spell_on_other', mroom, mon=mname, victim=VIC, dmg=31, **meta)
    # 1.20 weave (any attack spell a hybrid knows)
    if n in learn:
        add('own_weave', f"You weave {s['name']} into {MON} for 31 damage!", target=MON, dmg=31, **meta)
        add('room_weave', f"{WHO} weaves {s['name']} into {MON} for 31 damage!", who=WHO, target=MON, dmg=31, **meta)

# ---------- E. damage shields
sh = set(v for ab in iab.values() for a, v in ab if a == 137) | set(v for ab in sab.values() for a, v in ab if a == 137)
for v in sorted(sh):
    if v not in msgs: continue
    t = msgs[v]
    add('shield_you_sting', fmt(t[0], MON, 9), src=f'msg {v}', target=MON, dmg=9, tpl=t[0])
    add('shield_stings_you', fmt(t[1], 9), src=f'msg {v}', dmg=9, tpl=t[1])
    add('shield_room', fmt(t[2], MON, 9), src=f'msg {v}', target=MON, dmg=9, tpl=t[2])
# ---------- G. fixed lines
add('fixed_took', 'You took 9 damage.', dmg=9); add('fixed_took', 'You took 9 damage!', dmg=9)
add('fixed_bash', 'You take 3 damage for bashing the door!', dmg=3)
add('fixed_lightning', 'A bolt of lightning from the heavens strikes you for 31 points damage!', dmg=31)

with open('/tmp/audit/lines.jsonl', 'w') as f:
    for l in L:
        if l['line']: f.write(json.dumps(l) + '\n')
json.dump(L, open('/tmp/audit/all.json', 'w'))
from collections import Counter
print(Counter(l['kind'] for l in L))
print('player spells', len(player), 'learnable', len(learn), 'monster-cast', len(moncast), 'damage spells', sum(is_dmg(n) for n in spells))
