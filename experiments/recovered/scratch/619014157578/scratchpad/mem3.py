import sys,time,torch,torch.nn as nn
dev=torch.device('mps'); d=256; V=2900
mode=sys.argv[1]
tok=nn.Embedding(V,d).to(dev); val=nn.Linear(1,d).to(dev); pos=nn.Embedding(192,d).to(dev); mlm=nn.Linear(d,V).to(dev)
ps=list(tok.parameters())+list(val.parameters())+list(pos.parameters())+list(mlm.parameters())
opt=torch.optim.AdamW(ps); t0=time.time()
for step in range(30):
    L=[64,128,192][step%3]; K=int(torch.randint(100,900,(1,)))
    ids=torch.randint(6,V,(64,L),device=dev); v=torch.zeros(64,L,device=dev)
    h=pos(torch.arange(L,device=dev))[None].expand(64,L,d)
    if 'tok' in mode: h=h+tok(ids)
    if 'val' in mode: h=h+val(v[...,None])
    if 'valmul' in mode: h=h+v[...,None]*val.weight[:,0]
    l=h.mean()
    if 'mlm' in mode: l=l+(mlm(h.flatten(0,1)[:K]) if "var" in mode else mlm(h)).mean()
    l.backward(); opt.step(); opt.zero_grad(); torch.mps.synchronize()
    print(mode,step,L,round(torch.mps.driver_allocated_memory()/2**20),round(time.time()-t0,1),flush=True)
