import sys,time,torch,torch.nn as nn
dev=torch.device('mps'); d=256
mode=sys.argv[1]
layer=nn.TransformerEncoderLayer(d,4,4*d,dropout=0.1,batch_first=True,norm_first=True)
tf=nn.TransformerEncoder(layer,4,enable_nested_tensor=False).to(dev); opt=torch.optim.AdamW(tf.parameters())
t0=time.time()
for step in range(9):
    L=[64,128,192][step%3]
    x=torch.randn(64,L,d,device=dev); pad=torch.zeros(64,L,dtype=torch.bool,device=dev); pad[:,-10:]=True
    if mode=='mask': h=tf(x,src_key_padding_mask=pad)
    elif mode=='float': h=tf(x,mask=None,src_key_padding_mask=torch.zeros(64,L,device=dev).masked_fill(pad,-1e9))
    else: h=tf(x)
    h.mean().backward(); opt.step(); opt.zero_grad(); torch.mps.synchronize()
    print(mode,step,L,round(torch.mps.driver_allocated_memory()/2**20),round(time.time()-t0,1),flush=True)
