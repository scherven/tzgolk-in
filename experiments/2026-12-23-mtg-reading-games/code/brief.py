"""brief.py FILE DEAL [DEAL..]: a game without its plain passes, one line per option set."""
import re, sys
txt = open(sys.argv[1]).read()
for deal in sys.argv[2:]:
    d = txt.split('######## DEAL %s\n' % deal)[1].split('\n######## DEAL')[0]
    print('######## DEAL', deal)
    lastboard = None
    for part in re.split(r'\n(?=\[\d+\] seat|== turn|END deal)', d):
        part = part.strip('\n')
        if part.startswith('=='):
            print(part.strip()); continue
        if part.startswith('END'):
            print(re.sub(r'"work".*', '', part)[:700]); continue
        L = part.split('\n')
        if not L[0].startswith('['):
            continue
        L = [l for l in L if l.strip() and not l.startswith('==')]
        opts = [l for l in L if re.match(r'   (>>|  ) ', l)]
        picked = [l for l in opts if l.startswith('   >>')]
        m = re.search(r'PassPriority  \[(\d+)%', picked[0]) if picked else None
        if m and int(m.group(1)) >= 80:
            continue
        g = lambda k: next((l.strip()[len(k):].strip() for l in L if l.strip().startswith(k + ' ')), '')
        me, them = g('me'), g('them')
        head = re.sub(r'seat (\d) (\w+) (\w+)', r's\1 \2 \3', L[0])
        print(head)
        b = (me, them)
        print('   me  ', me, '\n   them', them, '\n   hand', g('hand'))
        if g('stack'):
            print('   stack', g('stack'))
        out = []
        for o in opts:
            t = o[6:].replace('CastSpell: ', 'cast ').replace(', type=Auto', '').replace('ActivateAbility: ability_index=', 'activate ').replace('PlayLand: ', 'land ').replace('PassPriority', 'pass').replace('ChooseTarget: ', '-> ').replace('advised against', 'adv').replace('  [', ' [')
            out.append(('>>' if o.startswith('   >>') else '') + t)
        print('   ', ' | '.join(out))
