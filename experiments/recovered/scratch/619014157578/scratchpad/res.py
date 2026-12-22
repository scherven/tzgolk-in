import sys
# resolve diff3 hunks where ours == ours_added + base : result = ours_added + theirs
for path in sys.argv[1:]:
    lines = open(path).read().split('\n')
    out=[];i=0;n=0
    while i < len(lines):
        l=lines[i]
        if l.startswith('<<<<<<< '):
            o=[];b=[];t=[];i+=1
            while not lines[i].startswith('||||||| '): o.append(lines[i]); i+=1
            i+=1
            while lines[i]!='=======': b.append(lines[i]); i+=1
            i+=1
            while not lines[i].startswith('>>>>>>> '): t.append(lines[i]); i+=1
            i+=1
            assert o[len(o)-len(b):]==b, (path, o, b)
            out += o[:len(o)-len(b)] + t; n+=1
            continue
        out.append(l); i+=1
    open(path,'w').write('\n'.join(out)); print(path, n)
