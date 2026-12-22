"""All logged self-play games of the play run as arrays (decks0: n = 30,000)."""
import struct, sys, time
import numpy as np, zstandard
S="/private/tmp/claude-501/s/742755005323/scratchpad/forensics/"
D="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/runs/bridge-play/games/"
N=30000
t=time.time(); rows=[]
for k in range(1966):
    buf=zstandard.ZstdDecompressor().stream_reader(open(D+f"i{k:05d}.bin.zst","rb")).read()
    i=0
    while i<len(buf):
        deal,n=struct.unpack_from("<QB",buf,i); p0,p1=buf[i+9],buf[i+10]
        i+=11; na=struct.unpack_from("<QI",buf,i)[1]; i+=12+2*na
        s0,s1=struct.unpack_from("<2f",buf,i); i+=8
        a=deal%N; b=(a+1+(deal//N)%(N-1))%N
        rows.append((k,a,b,p0,p1,1 if s0>s1 else 0 if s1>s0 else -1,na))
r=np.array(rows,dtype=np.int32)
np.save(S+"ppo_games.npy",r)
print(r.shape,round(time.time()-t,1),"s; draws",(r[:,5]<0).mean(),"past-net games",((r[:,3]+r[:,4])>0).mean())
