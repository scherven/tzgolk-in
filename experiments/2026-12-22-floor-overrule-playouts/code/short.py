import re, sys
t = sys.stdin.read().split('\n- ')
for b in t[1:]:
    head, _, text = b.partition('\n'); m = re.search(r"(\w+): .*?\{", head)
    paths = re.search(r"\] (\[.*)", head); ps = re.findall(r"'([^']{3,60})", paths.group(1)) if paths else []
    ps = [p for p in ps if not re.search(r'lki_|last_effect|_marks|ability_resolutions|activated_abilities|announced|tally|len', p)]
    print('*', head.split(' ActivateAbility')[0].split(' CastSpell')[0], '#' + (re.search(r'ability_index=(\d+)', head) or [0, 'cast'])[1], '|', text.strip()[:230], '|', ps[:4])
