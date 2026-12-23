"""Random two-colour decks from every card of a set: decks.py CARDS.json OUT N SEED"""
import json, random, sys
cards=json.load(open(sys.argv[1])); r=random.Random(int(sys.argv[4])); B=['Plains','Island','Swamp','Mountain','Forest']
with open(sys.argv[2],'w') as out:
    for _ in range(int(sys.argv[3])):
        n=r.choice([1,2,2,2,3]); cs=r.sample(range(5),n); m=sum(1<<c for c in cs)
        fits=[k for k,v in cards.items() if not v['basic'] and v['colors'] & ~m==0]
        spells=[k for k in fits if not cards[k]['land']]; lands=[k for k in fits if cards[k]['land']]
        k=r.choice([20,23,24,26]); deck=[r.choice(spells) for _ in range(k)]
        odd=r.randint(0,4); deck+=[r.choice(lands) for _ in range(odd)] if lands else []
        while len(deck)<40: deck.append(B[r.choice(cs)])
        out.write(json.dumps({'deck':sorted(deck)})+'\n')
