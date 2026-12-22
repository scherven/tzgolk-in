import sys,time,torch,numpy as np
sys.path.insert(0,'mtg/tools'); import card2vec as c
dev=torch.device('mps'); V=2900
m=c.Enc(V).to(dev); opt=torch.optim.AdamW(m.parameters())
t0=time.time()
for step in range(12):
    L=[64,128,192][step%3]
    ids=torch.randint(6,V,(64,L),device=dev); ids[:, -10:]=0; val=torch.zeros(64,L,device=dev); seg=torch.zeros(64,L,dtype=torch.long,device=dev)
    for _ in range(2):
        h,p=m(ids,val,seg)
    l=m.mlm(h[:, :20]).mean()+h.mean(); opt.zero_grad(); l.backward(); opt.step()
    torch.mps.synchronize(); torch.mps.empty_cache() if "ec" in sys.argv else None
    print(step,L,round(torch.mps.current_allocated_memory()/2**20),round(torch.mps.driver_allocated_memory()/2**20),round(time.time()-t0,1),flush=True)
