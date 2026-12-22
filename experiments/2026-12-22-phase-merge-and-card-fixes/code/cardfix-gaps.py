import json,sys
d=json.load(open(sys.argv[1]+'/coverage-data.json'))
for s in sys.argv[2:]:
  bad=[c for c in d['cards'] if s in c.get('printings',[]) and not c['supported']]
  print('##',s,len(bad))
  for c in bad:
    for g in c['gap_details']:
      print(' ',c['card_name'],'|',g['handler'],'|',g.get('source_text','')[:120])
