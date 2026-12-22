from pathlib import Path
p = Path('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/net_study.py')
s = p.read_text()
a = '''            self.net.load_state_dict(src, strict=False)
'''
assert s.count(a) == 1
s = s.replace(a, '''            if cfg["facts"]:  # new move features join with fresh weights
                src["act1.weight"] = torch.cat([src["act1.weight"], self.net.act1.weight.detach()[:, src["act1.weight"].shape[1]:]], 1)
            self.net.load_state_dict(src, strict=False)
''')
p.write_text(s)
