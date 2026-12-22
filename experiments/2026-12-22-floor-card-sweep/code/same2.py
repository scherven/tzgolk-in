import json
S = '/private/tmp/claude-501/s/891920145250/scratchpad/'
def rows(f):
    o = {}
    for l in open(f):
        try:
            r = json.loads(l); o[r['card']] = l
        except Exception:
            pass
    return o
for k in ('cards', 'combat'):
    a, b = rows(S + f'before-{k}.jsonl'), rows(S + f'after-{k}.jsonl'); both = sorted(set(a) & set(b)); print(k, len(a), len(b), len(both))
    open(S + f'same-before-{k}.jsonl', 'w').writelines(a[c] for c in both); open(S + f'same-after-{k}.jsonl', 'w').writelines(b[c] for c in both)
