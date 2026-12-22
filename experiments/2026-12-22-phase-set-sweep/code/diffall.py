import json,sys,difflib,re
sys.argv=[sys.argv[0],'base']+sys.argv[1:]
import importlib.util
def load(d): return json.load(open(d+'/card-data.json'))
a,b=load('base'),load(sys.argv[2])
sp=importlib.util.spec_from_file_location('show','show.py')
sys.argv=['x','base']; m=importlib.util.module_from_spec(sp); sp.loader.exec_module(m)
ig={'parse_warnings','confirmed_misparse','rarities','printings'}
out=[]
for k in a:
    ca={x:y for x,y in a[k].items() if x not in ig and 'misparse' not in x}; cb={x:y for x,y in b.get(k,{}).items() if x not in ig and 'misparse' not in x}
    if ca!=cb: out.append(k)
print(len(out))
for k in out:
    x=json.dumps(m.strip(a[k])).replace('"',''); y=json.dumps(m.strip(b[k])).replace('"','')
    i=0
    while i<min(len(x),len(y)) and x[i]==y[i]: i+=1
    j=0
    while j<min(len(x),len(y))-i and x[-1-j]==y[-1-j]: j+=1
    print('##',k); print('  -',x[max(0,i-40):len(x)-j+10][:230]); print('  +',y[max(0,i-40):len(y)-j+10][:230])
