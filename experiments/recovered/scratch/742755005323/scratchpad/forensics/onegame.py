"""One random logged game from every iteration of the play run, as one log."""
import struct, sys, random
import numpy as np, zstandard
sys.path.insert(0, "/private/tmp/claude-501/s/742755005323/scratchpad/forensics")
D="/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/runs/bridge-play/games/"
S="/private/tmp/claude-501/s/742755005323/scratchpad/forensics/"
random.seed(0)
out=[]; its=[]
for k in range(1966):
    buf=zstandard.ZstdDecompressor().stream_reader(open(D+f"i{k:05d}.bin.zst","rb")).read()
    i=0; spans=[]
    while i<len(buf):
        j=i; n=buf[i+8]; i+=9+n; na=struct.unpack_from("<QI",buf,i)[1]; i+=12+2*na+4*n; spans.append((j,i))
    a,b=random.choice(spans); out.append(buf[a:b]); its.append(k)
open(S+"onegame.bin.zst","wb").write(zstandard.ZstdCompressor(level=3).compress(b"".join(out)))
print(len(out))
