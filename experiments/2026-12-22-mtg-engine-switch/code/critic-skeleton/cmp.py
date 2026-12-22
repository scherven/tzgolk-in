import numpy as np
def load(d):
    g=lambda n,t: np.fromfile(f't/{d}/s00/{n}',t)
    return g('nsp.u16','<u2'),g('sp.u32','<u4'),g('logp.f32','<f4'),g('act.u16','<u2')
for i in (1,2,3):
    for a,b in ((f'c-before-{i}',f'd-before-{i}'),(f'c-after-{i}',f'd-after-{i}'),(f'c-before-{i}',f'c-after-{i}'),(f'd-before-{i}',f'd-after-{i}')):
        na,sa,la,aa=load(a); nb,sb,lb,ab=load(b)
        if len(na)!=len(nb) or (na!=nb).any() or (aa!=ab).any(): print(a,b,'LENGTHS OR ACTIONS DIFFER'); continue
        cut=np.cumsum(na.astype(int))[:-1]
        ra,rb=np.split(sa,cut),np.split(sb,cut)
        print(a,b,'rows',len(ra),'raw differ',sum((x!=y).any() for x,y in zip(ra,rb)),'sorted differ',sum((np.sort(x)!=np.sort(y)).any() for x,y in zip(ra,rb)),'max dlogp',float(abs(la-lb).max()))
