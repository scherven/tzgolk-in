import sys
# resolve hunks with empty base: ours + theirs
for path in sys.argv[1:]:
    s=open(path).read().split('\n'); out=[]; i=0
    while i<len(s):
        if s[i].startswith('<<<<<<< '):
            o=[];b=[];t=[];i+=1
            while not s[i].startswith('||||||| '): o.append(s[i]); i+=1
            i+=1
            while s[i]!='=======': b.append(s[i]); i+=1
            i+=1
            while not s[i].startswith('>>>>>>> '): t.append(s[i]); i+=1
            i+=1; assert b==[], path; out+=o+t; continue
        out.append(s[i]); i+=1
    open(path,'w').write('\n'.join(out))
