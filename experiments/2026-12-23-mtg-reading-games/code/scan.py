"""scan.py FILE...: decisions of watch's games by kind of question; which name neither a card nor a stack entry."""
import re, sys, collections
games = 0
kinds = collections.Counter(); nosrc = collections.Counter(); dup = collections.Counter(); dupsame = 0
ex = collections.defaultdict(list); total = 0
oppstack = collections.Counter()
for f in sys.argv[1:]:
    txt = open(f).read()
    deals = re.split(r'\n######## DEAL ', txt)[1:]
    for d in deals:
        games += 1
        deal = d.split('\n', 1)[0]
        for b in re.split(r'\n(?=\[\d+\] seat)', d)[1:]:
            b = b.split('\nEND deal')[0].split('\n\n==')[0]
            head = b.split('\n')[0]
            m = re.match(r'\[(\d+)\] seat (\d) (\w+) (\w+)', head)
            total += 1
            k = m.group(4); kinds[k] += 1
            opts = [re.sub(r'  \[.*', '', l[6:]) for l in b.split('\n') if re.match(r'   (>>|  ) ', l) and 'NOT OFFERED' not in l]
            stack = [l for l in b.split('\n') if l.startswith('    stack ')]
            c = collections.Counter(opts)
            if max(c.values(), default=0) > 1:
                dup[k] += 1
            if k == 'Priority' and stack:
                s = stack[0].split('stack ')[1].split(' < ')
                if s[-1][0] != m.group(2):
                    oppstack['asked with an opposing spell or ability on top'] += 1
            if k not in ('Priority', 'DeclareAttackers', 'DeclareBlockers', 'MulliganDecision', 'TargetSelection'):
                if not stack:
                    nosrc[k] += 1
                    ex[k].append((f.split('/')[-1], deal, m.group(1)))
print(games, 'games', total, 'decisions')
for k, n in kinds.most_common():
    print(f'{k:28s} {n/games:7.2f}/game   no stack {nosrc[k]/games:6.2f}   same text twice {dup[k]/games:6.2f}   {ex[k][:3]}')
print({k: v / games for k, v in oppstack.items()})
