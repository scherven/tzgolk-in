"""compare-support.py BEFORE AFTER: cards that gained or lost support between two coverage-data.json files."""
import json, sys
def load(p): return {c['card_name']: c for c in json.load(open(p))['cards']}
a, b = load(sys.argv[1]), load(sys.argv[2])
gain = sorted(n for n in b if b[n]['supported'] and n in a and not a[n]['supported'])
lost = sorted(n for n in a if a[n]['supported'] and not (n in b and b[n]['supported']))
sup = lambda d: sum(c['supported'] for c in d.values())
print(f'supported {sup(a)} -> {sup(b)} of {len(b)}; gained {len(gain)}, lost {len(lost)}')
print('GAINED', '; '.join(gain)); print('LOST', '; '.join(lost) or 'none')
sys.exit(1 if lost else 0)
