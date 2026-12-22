import re, sys
def fields(path):
    lines = open(path).read().split("\n")
    start = next(i for i, l in enumerate(lines) if l.startswith("declare_game_state! {"))
    out = {}; name = None
    for l in lines[start + 1:]:
        if l == "}": break
        m = re.match(r"    (?:pub(?:\([a-z]+\))? )?([a-z_0-9]+): (.*)$", l)
        if m: name = m.group(1); out[name] = m.group(2)
        elif name and re.match(r"        ", l) and not l.strip().startswith("//"): out[name] += " " + l.strip()
        elif l.strip().startswith(("#", "//")): name = None
    return out
new, old = fields(sys.argv[1]), fields(sys.argv[2])
for k in new:
    if k not in old: print("+", k, ":", new[k])
    elif new[k] != old[k]: print("~", k, ":", old[k][:100], "->", new[k][:100])
for k in old:
    if k not in new: print("-", k, old[k])
print(len(new), len(old))
