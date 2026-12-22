import sys,json,tempfile,copy; from pathlib import Path
sys.path.insert(0,'mtg/tools'); import holiday_report as h
def row(i,p=.4,e=.8,c=.3): return {'iter':i,'games':1000,'collect_s':60,'update_s':5,'critic_ev_hold':c,'flags':{'pass':{'taken':p}},'kinds':{'priority':{'ent':e},'attack':{'ent':.5}}}
st=lambda log,prog=[],pz=[],sv={},hb={}:{r['sign']:r['state'] for r in h.signs(log,prog,pz,sv,hb)}
H=lambda none,m,k='cycle':{'kind':k,'games':400,'combat':{'none':none},'mistakes':{'all':m}}
A,M='Always attacking','More obvious mistakes than before'
good=[row(i) for i in range(1,21)]
P,T,C,L,Z='Always or never passing','Too certain about one kind of decision',"Can't tell who is winning",'Losing to its own earlier version','Failing a puzzle it used to solve'
s=st(good); assert (s[P],s[T],s[C],s[L],s[Z],s[A],s[M])==('fine','fine','fine','too early','too early','too early','too early'),s
assert st(good[:17]+[row(i,p=.99) for i in (18,19,20)])[P]=='look at this'; assert st(good[:17]+[row(i,p=0.0) for i in (18,19,20)])[P]=='look at this'
assert st(good[:17]+[row(i,e=.2) for i in (18,19,20)])[T]=='look at this'; assert st(good[:3])[T]=='too early'
assert st(good[:17]+[row(i,c=-.1) for i in (18,19,20)])[C]=='look at this'
past=lambda w:[{'games':1,'against':'its earlier version','win':w,'ci':.02}]
assert st(good,past(.45))[L]=='look at this' and st(good,past(.49))[L]=='fine'
pz=[{'player':'a','kind':'cycle'},{'player':'b','kind':'cycle'}]
assert st(good,[],pz,{'a':['x','y'],'b':['x']})[Z]=='look at this' and st(good,[],pz,{'a':['x'],'b':['x','y']})[Z]=='fine'
assert st(good,hb={'b':H(.2,60,'baseline')})[A]=='too early' and st(good,hb={'a':H(.2,60)})[A]=='fine' and st(good,hb={'a':H(.01,60)})[A]=='look at this' and st(good,hb={'a':H(None,60)})[A]=='not measured'
assert st(good,hb={'a':H(.2,60),'b':H(.2,65)})[M]=='fine' and st(good,hb={'a':H(.2,60),'b':H(.2,80)})[M]=='look at this' and st(good,hb={'a':H(.2,80),'b':H(.2,60)})[M]=='fine'
bare=[{'iter':1,'games':10,'collect_s':1,'update_s':1}]; s=st(bare); assert s[P]==s[T]==s[C]=='not measured'
json.dumps(h.signs([row(i,c=float('nan')) for i in range(1,9)],[],[],{},{}),allow_nan=False)
now,prog=h.run_rows('pc',{'run':'r','running':True,'iters':40,'updated':'x'},good,[{'iter':20,'vs':'bot_phase','win':.5,'win_ci95':.02},{'iter':10,'vs':'net__Users_x','win':.4},{'iter':10,'vs':'past','win':.6}])
assert now['games']==20000 and now['games_planned']==40000 and now['share']==.5 and now['state']=='running'; assert [p['against'] for p in prog]==["phase's AI",'the old net','its earlier version'] and prog[0]['games']==20000
# needs file, and the PC away: old files stay, the rest is written
T_=Path(tempfile.mkdtemp(dir=sys.argv[1])); h.HOLIDAY=T_; h.OUT=T_/'report'; (T_/'NEEDS.md').write_text('# x\ntext\n- do this\n- \n'); h.write('run.json',[{'old':1}])
s={'name':'mac','time':'t','disk_free_gb':30,'claude':{'app_open':True},'machines':{'mac':{'answers':True,'runs':[]},'pc':{'answers':False}}}
h.hs.collect=lambda:s; rc=h.collect(); assert rc==1 and h.read(h.OUT/'run.json',0)==[{'old':1}]
n=[x['what'] for x in h.read(h.OUT/'needs.json',0)]; print(n); assert n[-1]=='do this' and len(n)==3
s['machines']['mac']['runs']=[{'run':'old-mac-run','running':False,'since_update_s':9e4,'iters':5,'updated':'x'}]; h.log_of=lambda *a:good
assert h.collect()==1 and h.read(h.OUT/'run.json',0)==[{'old':1}],'showed an old Mac run'
w=lambda when,**k:h.write('checkins.json',[{'when':when}]); w('2026-12-25 08:00'); assert h.undecided()=='2026-12-25 08:00'
h.decide('Later','because',when='2026-12-25 07:30'); h.decide('Earlier','x',instead='y',when='2026-12-24 07:30'); assert h.undecided() is None and [d['decision'] for d in h.read(h.OUT/'decisions.json',0)]==['Later','Earlier']
w('2026-12-25 20:00'); assert h.undecided()=='2026-12-25 20:00'
for bad in (('',' x'),('x','')):
    try: h.decide(*bad); raise AssertionError
    except SystemExit: pass
print('ALL OK')
