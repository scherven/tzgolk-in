import json,sys
p=sys.argv[1]
d=json.load(open(p+'/coverage-data.json'))
names=sys.argv[2:]
for c in d['cards']:
    if c['card_name'] in names:
        print('=====',c['card_name'],c['supported'])
        print(c['oracle_text'])
        def walk(x,ind=0):
            for e in x:
                print(' '*ind+('OK ' if e.get('supported') else 'XX ')+e.get('category','')+' '+e.get('label','')+' | '+str(e.get('source_text',''))[:150]+' '+str(e.get('details',''))[:300])
                walk(e.get('children',[]),ind+2)
        walk(c['parse_details'])
