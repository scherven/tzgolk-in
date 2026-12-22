import sys,time,torch,numpy as np
sys.path.insert(0,'mtg/tools'); import card2vec as c
for devn in ['mps','cpu']:
    dev=torch.device(devn); m=c.Enc(1300).to(dev); opt=torch.optim.AdamW(m.parameters())
    for L in [96]*6:
        ids=torch.randint(6,1300,(128,L),device=dev); val=torch.zeros(128,L,device=dev); seg=torch.zeros(128,L,dtype=torch.long,device=dev)
        t=time.time(); h,p=m(ids,val,seg); l=m.mlm(h).mean()+m.mv(h[:,0]).mean(); l.backward(); opt.step(); 
        if devn=='mps': torch.mps.synchronize()
        print(devn,L,round(time.time()-t,3),flush=True)
