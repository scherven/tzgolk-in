from pathlib import Path
p = Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/net_study.py')
s = p.read_text()


def rep(a, b, n=1):
    global s
    assert s.count(a) == n, (s.count(a), a)
    s = s.replace(a, b)


rep('''            return self.mean(-np.where(y > 0, np.log(p), np.log(1 - p)), rows)
''', '''            t = (y + 1) / 2
            return self.mean(-(t * np.log(p) + (1 - t) * np.log(1 - p)), rows)
''')
rep('''size=reps).astype(np.float32)
''', '''size=reps).astype(np.float64)
''')
rep('''        s, n = self.sums(x, rows), self.sums(np.ones(len(x)), rows)
        return s.sum() / n.sum(), (self.w @ s) / (self.w @ n)
''', '''        s, n = self.sums(x, rows), self.sums(np.ones(len(x)), rows)
        with np.errstate(all="ignore"):  # macOS's matmul raises false alarms
            b = (self.w @ s) / (self.w @ n)
        assert np.isfinite(b).all()
        return s.sum() / n.sum(), b
''')
p.write_text(s)
