import sys,json,urllib.parse,urllib.request
from pathlib import Path
sys.path.insert(0,'/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/tools')
import trainctl as t
cfg=t.load_cfg(); n=t.Node(cfg); U=n.peer_url('pc'); H={'X-Token':n.cfg['token']}
def get(act,**q):
    r=urllib.request.Request(U+'/api/'+act+'?'+urllib.parse.urlencode(q),headers=H)
    return urllib.request.urlopen(r,timeout=120).read()
if __name__=='__main__':
    if sys.argv[1]=='manifest':
        m=json.loads(get('manifest',run=sys.argv[2]))
        print(json.dumps(m)[:200]); 
        it=m.items() if isinstance(m,dict) else enumerate(m)
        for k,v in list(it)[-60:]: print(k,str(v)[:150])
    elif sys.argv[1]=='log':
        for r in json.loads(get('log',run=sys.argv[2],since=0))[-int(sys.argv[3]):]: print(json.dumps(r)[:700])
    else:
        d=get('file',run=sys.argv[2],path=sys.argv[3]); Path(sys.argv[4]).write_bytes(d); print(len(d))
