# Resolve the shelved-fixes merge: lists per key against the merge base, code by a fixed choice per hunk.
import re,subprocess,sys
BASE=subprocess.check_output(['git','merge-base','HEAD','tzgolk/fix-deferred'],text=True).strip()
show=lambda r,p:subprocess.check_output(['git','show',f'{r}:{p}'],text=True)
HUNK=re.compile(r'<<<<<<< HEAD\n(.*?)=======\n(.*?)>>>>>>> tzgolk/fix-deferred\n',re.S)
K=re.compile(r'(?:\{ key = |\{"key":)"((?:[^"\\]|\\.)*)"')
def rows(t):
    d={}
    for l in t.splitlines(True):
        m=K.search(l[:300])
        if m: d.setdefault(m[1],l)
    return d
def lists(p):
    b,o,t=rows(show(BASE,p)),rows(show('HEAD',p)),rows(show('tzgolk/fix-deferred',p))
    clash=[]
    def fix(m):
        out=[]
        for k in sorted(set(rows(m[1]))|set(rows(m[2]))):
            B,O,T=b.get(k),o.get(k),t.get(k)
            r = T if O==B else O
            if O!=B and T!=B and O!=T: clash.append(k)
            if r: out.append(r)
        return ''.join(out)
    s=HUNK.sub(fix,open(p).read()); assert '<<<<<<<' not in s; open(p,'w').write(s)
    # whole-file check: each key as the three-way rule wants, no duplicates
    got=[K.search(l[:300])[1] for l in s.splitlines() if K.search(l[:300])]
    want={k for k in set(b)|set(o)|set(t) if (t.get(k) if o.get(k)==b.get(k) else o.get(k))}
    print(p.split('/')[-1],'rows',len(got),'dups',len(got)-len(set(got)),'missing',sorted(want-set(got))[:9],'extra',sorted(set(got)-want)[:9],'both changed',clash)
for x in 'cdmrv': lists(f'crates/engine/tests/fixtures/integration_cards/{x}.jsonl')
lists('crates/phase-ast/data/confirmed-misparses.toml')
def code(p,fs):
    it=iter(fs); s=HUNK.sub(lambda m:next(it)(m[1],m[2]),open(p).read()); assert '<<<<<<<' not in s; open(p,'w').write(s)
code('crates/phase-ast/src/types/text_grammar.rs',[lambda o,t:t.replace('"nonland permanent" — Soul Tithe, Suppression Bonds)','"nonland permanent" — Soul Tithe, Suppression Bonds; "noncreature artifact")')])
code('crates/phase-parser/src/parser/oracle_casting.rs',[lambda o,t:o.replace('(Swift Reckoning).','(Swift Reckoning,\n    // Dragon Grip).')])
code('crates/phase-parser/src/parser/oracle_nom/enchant.rs',[lambda o,t:o])
def imp(o,t): return o.replace('refine_damage_target_remainder, replace_player_anaphor, scan_contains_phrase,','refine_damage_target_remainder, refine_event_damage_target_remainder,\n    replace_player_anaphor, scan_contains_phrase,')
def rec(o,t):
    a='        refine_damage_target_remainder(target, ecr_rem)\n'; assert o.count(a)==1
    return o.replace(a,'        refine_event_damage_target_remainder(target, ecr_rem, ctx)\n')
code('crates/phase-parser/src/parser/oracle_effect/lower.rs',[imp,rec])
