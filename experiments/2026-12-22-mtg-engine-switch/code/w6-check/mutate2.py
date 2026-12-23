"""Plants one error after the other in my private copy; which tests notice? Results appended as they come; a second start goes on where it stopped."""
import subprocess,sys,os,re,json,time
W='/private/tmp/claude-501/s/891920145250/scratchpad/w6check'; T=W+'/tree/mtg'; OUT=W+'/mutants2.jsonl'
R='aky/src/floor/rules.rs'; D='aky/src/floor/doom.rs'
P='aky/src/puzzle.rs'
M=[
('r-looks',R,'.life <= 10 ||','.life <= 9 ||'),
('r-landname',R,'.filter(|o| o.is_land()),\n        _ => None,','.filter(|_| true),\n        _ => None,'),
('r-main',R,'empty && view.step.is_main() && !lands','empty && view.step == Step::PreCombatMain && !lands'),
('r-anyway',R,'o.wins) && ahead.wins_anyway(i)) {\n        return wins(view, i, v);\n    }\n    if let (true','o.wins)) {\n        return wins(view, i, v);\n    }\n    if let (true'),
('r-other-use',R,'o.is_land() && o.zone == Zone::Hand)','o.is_land())'),
('r-colour',R,'is_some_and(|c| c < most)','is_some_and(|c| c + 1 < most)'),
('r-nothing-lean',R,'''        } else if o.nothing {
            v.lean(i, Why::Nothing);
        } else if base''','''        } else if base'''),
('r-unused-aura',R,'if o.aura { 2.5 } else { 0.5 }','if o.aura { 0.5 } else { 0.5 }'),
('r-unused-hold',R,'if !hold && open','if open'),
('r-force',R,'if can_answer(view, view.opp()) {\n        v.prefer','if can_answer(view, view.me) {\n        v.prefer'),
('r-offer',R,'!(offer && o.paid)','true'),
('r-raises',R,'o.best >= now + 0.5 && free(o)','o.best >= now + 1.5 && free(o)'),
('r-raises-lean',R,'(o.best - now).abs() < 0.01','(o.best - now).abs() < 0.0'),
('r-toughness',R,'(o.toughness - o.damage as i32).max(0)','o.toughness.max(0)'),
('r-other2',R,'} else {\n            2.0\n        }','} else {\n            1.0\n        }'),
('r-idle-end',R,'Step::End | Step::Cleanup','Step::Cleanup'),
('r-instant',R,'Act::Activate { .. } => true,\n        _ => false','_ => false'),
('r-answer-gy',R,'Zone::Graveyard => o.owner == seat && o.usable_there','Zone::Graveyard => false'),
('r-answer-exile',R,'(o.face_down || o.usable_there || o.permitted)','(o.usable_there || o.permitted)'),
('r-answer-exile2',R,'(o.face_down || o.usable_there || o.permitted)','(o.face_down || o.usable_there)'),
('r-numbers-emblem',R,'o.zone == Zone::Command || o.on','o.on'),
('r-n12',R,'if n <= 12 =>','if n <= 6 =>'),
('r-strikeall-clear',R,'v.struck.len() >= n','v.struck.len() > n'),
('d-firststrike',D,'EngineStep::FirstStrikeDamage | EngineStep::CombatDamage','EngineStep::CombatDamage'),
('d-damage-step',D,'EngineStep::FirstStrikeDamage | EngineStep::CombatDamage','EngineStep::FirstStrikeDamage'),
('d-over-attack',D,'s.stack.is_empty() && !attacked(s, me);','s.stack.is_empty();'),
('d-over-stack',D,'l.waiting() == Waiting::Priority && s.stack.is_empty() && !','l.waiting() == Waiting::Priority && !'),
('d-my-acts',D,'                    if mine {\n                        let mana','                    if false {\n                        let mana'),
('d-costly',D,'.chain(&mana)','.chain(&mana[..0])'),
('d-any-dead',D,'options.iter().all(|m| self.after(&l, m, depth) == Fate::Dead)','options.iter().any(|m| self.after(&l, m, depth) == Fate::Dead)'),
('d-worlds',D,'const WORLDS: u64 = 2;','const WORLDS: u64 = 0;'),
('d-budget',D,'const BUDGET: u32 = 400;','const BUDGET: u32 = 4;'),
('d-first-split',D,'if most == 0 { vec![all.swap_remove(0)] } else { vec![all[0].clone(), all[most].clone()] }','vec![all.swap_remove(0)]'),
('d-unasked',D,'eng::block_capacity(s, b) > 1 ||','false ||'),
('d-my-block',D,'Waiting::DeclareBlockers if mine => return self.declare(&l, depth)','Waiting::DeclareBlockers if mine => return self.declared(&l, &[], depth)'),
('d-cut',D,'(!known || cut)','!known'),
('d-known',D,'(!known || cut)','cut'),
('d-idle',D,'&& !idle_loses(world, me, trouble) {','&& idle_loses(world, me, trouble) {'),
('d-alldead',D,'if out.contains(&false) { out } else { none }','out'),
('d-walker',D,'any(|a| a.attacking == Target::Player(PlayerId(me)))','any(|_| true)'),
('d-draw',D,'is_some_and(|w| w != me) { Fate::Dead }','is_none_or(|w| w != me) { Fate::Dead }'),
]
M=[m for m in M if m[0] in ('d-costly','d-worlds','d-unasked','r-landname','r-other-use','r-offer','r-answer-exile2','r-n12')]+[
('p-kill',P,'on(1, arg) < start_on','on(1, arg) <= start_on'),
('p-fault',P,'(g.clone(), ok && !end.fault)','(g.clone(), ok)'),
('p-tapped',P,'SetupPermanent { tapped: c.tapped(), ..','SetupPermanent { tapped: false, ..'),
('p-life',P,'life: side.life.unwrap_or(20)','life: 20'),
('p-active',P,'PlayerId(u8::from(p.active == "opp"))','PlayerId(0)'),
('p-turn',P,'turn_number: p.turn,','turn_number: 5,'),
('p-open2',P,'.count() >= 2','.count() >= 1'),
('p-openchosen',P,'self.open[self.chosen] &&','true &&'),
('p-survive',P,'end.winner != Some(1) && end.life > 0','end.winner != Some(1)'),
('p-land',P,'o.controller == 0 && o.land).count() > end','o.controller == 0 && o.land).count() >= end'),
('r-step-survive',R,'d.is_block() && !v.leans.is_empty()','d.is_block()'),
('r-step-survive2',R,'strike_all(&ahead.doomed(), Why::Survive, &mut v)','strike_all(&ahead.doomed(), Why::Loses, &mut v)'),
]
done={json.loads(l)['name'] for l in open(OUT)} if os.path.exists(OUT) else set()
def run(cmd,t=900,env=None):
    try:
        r=subprocess.run(cmd,cwd=T,capture_output=True,text=True,timeout=t,env={**os.environ,**(env or {})})
        return r.returncode,r.stdout+r.stderr
    except subprocess.TimeoutExpired: return -9,'timeout'
only=sys.argv[1:] 
for name,f,a,b in M:
    if name in done or only and not any(name.startswith(o) for o in only): continue
    p=T+'/'+f; s=open(p).read()
    assert s.count(a)==1,(name,s.count(a))
    rec={'name':name}
    try:
        open(p,'w').write(s.replace(a,b))
        rules=name[0] in 'rp'
        c,o=run(['cargo','test','--release','-p','mtg-aky','-j','4','--no-run','--lib','--test','puzzles' if name[0]=='p' else 'rules' if rules else 'doom'])
        if c: rec['build']=o[-800:]
        else:
            ex=re.findall(r'Executable .*?\((.*?)\)',o)
            for e in ex:
                if '/mtg_aky-' in e: c,o=run([e,'floor' if name[0]!='p' else 'puzzle','--test-threads','2']); rec['unit']=c!=0
                elif '/rules-' in e:
                    c,o=run(['nice',e,'--ignored','--test-threads','1','the_rules'],env={'MTG_RULES_GAMES':'10'}); rec['rules']=c!=0; rec['which']=re.findall(r'test (\S+) .*?(?:FAILED|ok)\b',o)[:3]; rec['failed']=sorted(set(re.findall(r'^    (the_\w+)$',o,re.M)))
                elif '/puzzles-' in e: c,o=run([e,'--ignored','puzzles_start']); rec['puzzles']=c!=0
                elif '/doom-' in e:
                    c,o=run(['nice',e,'--ignored','--test-threads','1','--skip','phase_calls'],env={'MTG_DOOM_BOARDS':'800'}); rec['doom']=c!=0; rec['failed']=sorted(set(re.findall(r'^    (sure_\w+)$',o,re.M))); rec['line']=[l[:300] for l in o.splitlines() if 'boards,' in l]
    finally: open(p,'w').write(s)
    open(OUT,'a').write(json.dumps(rec)+'\n')
