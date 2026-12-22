import sys; sys.path.insert(0,'mtg/tools'); import play_habits as h
def d(turn,opts,c,p=0,active=0,phase='PreCombatMain',wait='Priority',a=None,stack=(),bf=(),life=(20,20)):
    return {'p':p,'c':c,'n':len(opts),'a':a,'t':{'turn':turn,'phase':phase,'active':active,'waiting':wait+' { }','stack':list(stack),'options':opts,'battlefield':list(bf),'players':[{'life':life[0],'hand':[]},{'life':life[1],'hand':[]}]}}
def run(ds,winner=0,seats=(0,1),drawn=((),())):
    t=h.Tally({'bolt'},{'ambusher'}); t.game({'decisions':ds,'winner':winner,'seats':list(seats),'turns':9,'drawn':[list(x) for x in drawn]}); return t.c
B,L,P='CastSpell: Bolt, Bolt, type=Auto','PlayLand: Forest, Forest','PassPriority'
cr=lambda i,p:{'id':i,'name':f'c{i}','controller':p,'pt':[2,2],'types':'Creature'}
end=d(99,[P],0)
# land: cast first, land after = fine; never = mistake; last turn not judged
c=run([d(1,[P,L,B],2),d(1,[P,L],1),end]); assert c['m_land']==0 and c['land_turns']==1,c
c=run([d(1,[P,L],0),d(1,[P,L],0,phase='PostCombatMain'),end]); assert c['m_land']==1,c
assert run([d(1,[P,L],0)])['m_land']==0
# instants by time, cancelled ones don't count, wasted once
c=run([d(1,[P,B],1),d(2,[P,B],1,active=1),d(3,[P,B],1,stack=['Bear (P1)']),d(3,[P,B],1,phase='BeginCombat'),d(5,[P,B],1),d(5,['CancelCast'],0,wait='TargetSelection'),end],drawn=(['Bolt']*6,()))
assert (c['instants'],c['instant_main'],c['instant_theirs'],c['instant_answer'],c['instant_combat'])==(4,1,1,1,1) and (c['inst_drawn'],c['inst_used'])==(6,4),c
assert (c['held_turns'],c['held_used'])==(1,1)
c=run([d(1,[P,B],1),d(1,['ChooseTarget: Object=5'],0,wait='TargetSelection',a='against:harmful'),d(1,['ChooseTarget: Object=5'],0,wait='TargetSelection',a='against:harmful'),end]); assert c['m_wasted']==1 and c['instant_wasted']==1,c
c=run([d(1,[P,B],1),d(1,[P,'ActivateAbility: ability_index=0, Axe'],1),d(1,['ChooseTarget: Object=5'],0,wait='TargetSelection',a='broke:does_nothing'),end]); assert c['m_wasted']==1 and c['instant_wasted']==0,c
assert run([d(1,['x','y'],0,wait='TriggerTargetSelection',a='broke:does_nothing'),end])['m_wasted']==0
w=[{'id':1,'name':'Ajani','controller':0,'types':'Planeswalker'}]; assert run([d(1,[P,'ActivateAbility: ability_index=0, Ajani'],1,a='against:harmful',bf=w),end])['m_wasted']==0
# missed win: only if it didn't win that turn; avoidable loss: only if it lost right after
A=['DeclareAttackers','DeclareAttackers: attacks=1, data=1, type=Player']
atk=lambda t,c,**k:d(t,A,c,phase='DeclareAttackers',wait='DeclareAttackers',**k)
assert run([atk(3,0,a='missed:lethal_attack')],0)['m_win']==0 and run([atk(3,0,a='missed:lethal_attack')],1)['m_win']==1 and run([atk(3,0,a='missed:lethal_attack'),end],0)['m_win']==1
assert run([d(4,[P,B],0,a='broke:loses_now')],1)['m_death']==1 and run([d(4,[P,B],0,a='broke:loses_now'),end],1)['m_death']==0 and run([d(4,[P,B],0,a='broke:loses_now')],0)['m_death']==0
# attacks: none / all / as a dict; one that only lost a creature; a trade or damage is no waste
bf=[cr(1,0),cr(2,1)]; post=lambda b,l=20:d(3,[P],0,phase='PostCombatMain',bf=b,life=(20,l))
c=run([atk(3,1,bf=bf),post([cr(2,1)]),end]); assert c['attack_all']==1 and c['attack_bad']==1,c
assert run([atk(3,1,bf=bf),post([]),end])['attack_bad']==0 and run([atk(3,1,bf=bf),post([cr(2,1)],18),end])['attack_bad']==0 and run([atk(3,0,bf=bf),post(bf),end])['attack_none']==1
dd=atk(3,0); dd['c']={'type':'DeclareAttackers','data':{'attacks':[[1,{}]]}}; assert run([dd,end])['attack_all']==1
# the other player's moves don't count, whichever seat it has
assert run([d(1,[P,B],1,p=1,active=1),end])['instants']==0 and run([d(1,[P,B],1,p=1,active=1),end],seats=(1,0),drawn=((),['Bolt']))['instants']==1
bl=lambda c:d(2,['DeclareBlockers','DeclareBlockers: assignments=1, assignments=9'],c,active=1,phase='DeclareBlockers',wait='DeclareBlockers')
assert run([bl(0),bl(1),end])['blocks']==1; print('habits OK')
