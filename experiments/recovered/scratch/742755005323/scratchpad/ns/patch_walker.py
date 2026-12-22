from pathlib import Path
p = Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/net_study_combat.py')
s = p.read_text()


def rep(a, b, n=1):
    global s
    assert s.count(a) == n, (s.count(a), a)
    s = s.replace(a, b)


rep('''                "back": ["my untapped creatures left",''', '''                "target": ["attackers sent at a planeswalker"],
                "back": ["my untapped creatures left",''')
rep('''    sent = s(pw[x])
''', '''    face = pair[:, 1] < 0  # at the player, not at a planeswalker
    sent = s(pw[x] * face)
''')
rep('''        must[m] = pw[i[~blockable[i]]].sum() + w[:max(0, len(w) - nf[mv_row[m]])].sum()
''', '''        must[m] = (pw[i[~blockable[i]]].sum() + w[:max(0, len(w) - nf[mv_row[m]])].sum()) * face[po[m]]
''')
rep('''sent >= tl, must >= tl, up, back, ml - back]
''', '''sent >= tl, must >= tl, s(~face), up, back, ml - back]
''')
rep('''    R[:, len(RAW):] = np.stack([np.bincount(k, rx[:, j], M) for j in range(rx.shape[1])], 1)
    return np.stack([pn, sent], 1), R, np.stack(f, 1).astype(np.float64)
''', '''    R[:, len(RAW):] = np.stack([np.bincount(k, rx[:, j], M) for j in range(rx.shape[1])], 1)
    R = np.concatenate([R, s(~face)[:, None]], 1)
    return np.stack([pn, s(pw[x])], 1), R, np.stack(f, 1).astype(np.float64)
''')
p.write_text(s)
