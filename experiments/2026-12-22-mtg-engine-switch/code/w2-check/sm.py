import json,sys,re
t=open(sys.argv[1]).read().split('\n'); j=json.loads(t[0])
for k in ('games','decisions','bent','bent_cant','cant','as_in_game','judged','refused','positions','steps','struck','unnamed','us_per_decision','dropped_numbers','rare','wrong'): print(k,j.get(k))
if len(sys.argv)>2: print('\n'.join(x[:int(sys.argv[2])] for x in t[1:]))
