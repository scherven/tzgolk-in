"""Plants one error at a time in a copy of the crate; is it caught by the games as the
builder played them (old), and with other players, any decks and bent positions (new)?"""
import os, shutil, subprocess, sys
sys.path.insert(0,'/private/tmp/claude-501/s/891920145250/scratchpad/w2check')
from build import build, S
E,A,H,T,P,C='encode.rs','answers.rs','heuristic.rs','steps.rs','from_phase.rs','act.rs'
MUT=[
 ('life_no_offset_clamp',E,'s[0] = signed(p.life, 20);','s[0] = (p.life + 20) as u8;'),
 ('sat_library',E,'(s[1], s[2], s[3]) = (bytes(p.library as usize)','(s[1], s[2], s[3]) = (p.library as u8'),
 ('exile_controller',E,'add(&mut sides[usize::from(o.owner)][4], 1);','add(&mut sides[usize::from(o.controller)][4], 1);'),
 ('exile_slot_controller',E,'Zone::Exile => if own { 4 } else { 8 }','Zone::Exile => if mine { 4 } else { 8 }'),
 ('grave_slot_controller',E,'Zone::Graveyard => if own { 3 } else { 7 }','Zone::Graveyard => if mine { 3 } else { 7 }'),
 ('stack_side_owner',E,'n if false',''),
 ('neg_toughness_sum',E,'add(&mut s[10], o.toughness.max(0) as usize);','add(&mut s[10], o.toughness.unsigned_abs() as usize);'),
 ('sum_minus_damage',E,'add(&mut s[10], o.toughness.max(0) as usize);','add(&mut s[10], (o.toughness - o.damage as i32).max(0) as usize);'),
 ('sick_any_permanent',E,'''            add(&mut s[23], usize::from(o.sick));
        }''','''        }
        add(&mut s[23], usize::from(o.sick));'''),
 ('loyalty_creatures_too',E,'add(&mut s[20], o.loyalty as usize);','add(&mut s[20], o.counters as usize);'),
 ('turn_wraps',E,'obs[0] = bytes(v.turn as usize);','obs[0] = v.turn as u8;'),
 ('stack_count_wraps',E,'obs[432] = bytes(v.stack.len());','obs[432] = v.stack.len() as u8;'),
 ('options_live',E,'obs[434] = bytes(self.len());','obs[434] = bytes(self.live());'),
 ('options_live_row',E,'let (n, lands) = (bytes(self.len())','let (n, lands) = (bytes(self.live())'),
 ('place_among_live',E,'row[70] = bytes(i);','row[70] = bytes(self.ids[..i].iter().filter(|x| **x != u16::MAX).count());'),
 ('first_target_card',E,'match acts[i].target() {','match acts[i].primary().map(Tgt::Card).or(acts[i].target()) {'),
 ('target_owner',E,'row[if o.controller == v.me { 63 } else { 62 }] = 1;','row[if o.owner == v.me { 63 } else { 62 }] = 1;'),
 ('row69_owner',E,'row[69] = u8::from(o.controller == v.me);','row[69] = u8::from(o.owner == v.me);'),
 ('dead_indestructible',E,'x.1 >= s.1)','x.1 >= s.1 && x.1 > 0)'),
 ('index_wraps',E,'f[31] = bytes(*index as usize + 1);','f[31] = (*index as u8).wrapping_add(1);'),
 ('noncreature_target',E,'.filter(|o| o.is_creature()).map(steps::fighter)','.map(steps::fighter)'),
 ('defender_opponent',E,'let defender = v.players[usize::from(1 - v.active)].life;','let defender = v.players[usize::from(v.opp())].life;'),
 ('no_combat_without_step',E,'if self.step.is_none() && v.attackers().is_empty() {','if self.step.is_none() {'),
 ('blocks_declared_step',E,'is_some_and(|c| c.blocks_declared)','is_some_and(|_| v.step > crate::view::Step::DeclareBlockers)'),
 ('combat_side_owner',E,'let side = |o: &Obj| usize::from(o.controller != v.me);','let side = |o: &Obj| usize::from(o.owner != v.me);'),
 ('emblem_deduced',E,'if own && o.zone != Zone::Library && !o.token {','if own && !matches!(o.zone, Zone::Library | Zone::Stack) && !o.token {'),
 ('command_deduced',E,'if own && o.zone != Zone::Library && !o.token {','if own && !matches!(o.zone, Zone::Library | Zone::Command) && !o.token {'),
 ('hidden_creature_land',E,'if f[13] > 0 {','if f[13] > 0 && f[10] == 0 {'),
 ('advice_shift',E,'row[ADVICE_AT + why as usize] = 1;','row[ADVICE_AT + (why as usize).min(13)] = 1;'),
 ('score_round',E,'.clamp(0.0, 255.0) as u8;\n        row[70]','.clamp(0.0, 255.0).round() as u8;\n        row[70]'),
 ('mean_all',E,'known.len() / 2) / known.len().max(1)','known.len() / 2) / cards.len().max(1)'),
 ('select_first_twice',C,'if ids[..k].contains(&ids[k]) {','if ids[k - 1] == ids[k] {'),
 ('semantic_targets2',C,'Act::Targets(t) if t.len() == 1 =>','Act::Targets(t) if !t.is_empty() =>'),
 ('semantic_select2',C,'Act::Select(c) if c.len() == 1 =>','Act::Select(c) if !c.is_empty() =>'),
 ('kind_owner',C,'if o.controller == view.me { kind::TARGET_MINE }','if o.owner == view.me { kind::TARGET_MINE }'),
 ('place_mine_controller',A,'i64::from(if on { o.controller } else { o.owner } == view.me)','i64::from(o.controller == view.me)'),
 ('sick_off',P,'sick: on && o.summoning_sick','sick: o.summoning_sick'),
 ('tapped_off',P,'tapped: on && o.tapped','tapped: o.tapped'),
 ('counters_signed',A,'i64::from(o.counters)','i64::from(o.counters.min(200))'),
 ('damage_on_only',A,'i64::from(o.damage)','i64::from(if on { o.damage } else { 0 })'),
 ('blocking_by_attackers',A,'c.blockers.contains(&o.id)','c.attackers.iter().any(|a| a.blockers.contains(&o.id))'),
 ('attacking_off',A,'let combat = view.combat.as_ref().filter(|_| on);','let combat = view.combat.as_ref();'),
 ('number_u8',A,'number!(out, "trample_damage", *trample);','number!(out, "trample_damage", *trample % 256);'),
 ('takes_damage_left',A,'Some(o.toughness)','Some(o.toughness - o.damage as i32)'),
 ('order_two_digits',A,'.number(i as i64).then(b"=")','.number(i as i64 % 10).then(b"=")'),
 ('opp_life_5',H,'life <= 5','life < 5'),
 ('attack_clamped',H,'let p = o.power as f32;','let p = o.power.max(0) as f32;'),
 ('target_power_neg',H,'0.3 * o.power.max(0) as f32','0.3 * o.power as f32'),
 ('incoming_neg',H,'incoming += o.power.max(0);','incoming += o.power;'),
 ('lands_owner_hand','view.rs','o.zone == Zone::Hand && o.owner == self.me && o.is_land()','o.zone == Zone::Hand && o.controller == self.me && o.name.feat[13] > 0'),
 ('fighter_power_neg',T,'power: o.power.max(0),','power: o.power,'),
 ('fighter_mana_feat',T,'mana: o.mana_value as i32,','mana: o.mana_value.min(20) as i32,'),
 ('fighter_no_infect',T,'infect: has(Keys::INFECT)','infect: false'),
 ('battle_no',T,'Some(at) if view.obj(at).is_some_and(|o| o.is(Types::BATTLE)) => To::Attack(AttackTarget::Battle(oid(at))),',''),
 ('at_me_all',T,'attackers.iter().filter(|a| a.at.is_none())','attackers.iter()'),
 ('my_life_swapped',T,'their_life: view.players[opp as usize].life','their_life: view.players[me as usize].life'),
 ('order_ties','view.rs','std::cmp::Reverse(o.toughness), o.id)','std::cmp::Reverse(o.toughness), std::cmp::Reverse(o.id))'),
 ('order_damage','view.rs','std::cmp::Reverse(o.toughness), o.id)','std::cmp::Reverse(o.toughness - o.damage as i32), o.id)'),
 ('drop_in_game',A,'ids: if like_phase { named } else { &[] }','ids: named'),
 ('judged_keeps',E,'if self.live() == 0 {\n            self.ids = before;','if self.live() == 0 {\n            self.ids = before; self.advice.clear();'),
 ('judged_advice_late',E,'self.advice = v.advice(self.len());\n','self.advice = if v.forced.is_some() { vec![None; self.len()] } else { v.advice(self.len()) };\n'),

 ('forced_ignored',E,"v.forced.filter(|f| self.ids[f.0] != u16::MAX)","v.forced.filter(|f| self.ids[f.0] == u16::MAX)"),
 ('blockers_split_in_order',T,"(true, first) => vec![act(","(true, None) => vec![], (true, Some(_)) if split.power < 99 => vec![], (true, first) => vec![act("),
]
F='/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/human/fdn-decks.jsonl'
OLD=['--bend','0','--games','100','--seed','81000']; NEW=['--bend','1','--games','300','--seed','82000','--styles','1','--any-deck','1']
only=sys.argv[1:]
for n,f,a,b in MUT:
    if a=='n if false' or (only and n not in only): continue
    d=S+'/mut'; shutil.rmtree(d,ignore_errors=True); shutil.copytree(S+'/mutbase',d+'/src')
    s=open(f'{d}/src/{f}').read()
    if s.count(a)!=1: print(n,'NOT PLANTED',s.count(a),flush=True); continue
    open(f'{d}/src/{f}','w').write(s.replace(a,b))
    e=build(d+'/src',S+'/mutant','m')
    if e: print(n,'BUILD FAILED',e[-700:],flush=True); continue
    res=[]
    for args in (NEW,OLD):
        env=dict(os.environ); env['MTG_COMBAT_OBS']='1'
        r=subprocess.run([S+'/enc.sh','FDN',F,S+'/mutant','check','encoder','--threads','2']+args,capture_output=True,text=True,env=env)
        l=r.stdout.split('\n'); res.append(('ok' if r.returncode==0 else 'CAUGHT '+(l[1].split(' differ')[0] if len(l)>1 else r.stderr[-300:]), ' '.join(l[2:4])[:170]))
    print(n,'| new:',res[0][0],'| old:',res[1][0],'|',res[0][1],flush=True)
