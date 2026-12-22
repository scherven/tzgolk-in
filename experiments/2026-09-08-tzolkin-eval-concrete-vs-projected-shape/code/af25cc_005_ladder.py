# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-af25cc40062a4216b.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-09T00:30:51.873Z Bash -> $F6/ladder.py
F6=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/f6; cat > $F6/ladder.py <<'PY'
"""The depth ladder: one row per variant, one column per agent.

The hypothesis in F34 is not about any single cell, it is about the *slope*
across the row -- a term that prices something concrete should climb from left
to right, a term that prices a projection should fall.
"""
import sys, os, glob
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from an import one
AB = os.path.join(os.path.dirname(os.path.abspath(__file__)), 'ab')
AGENTS = [('greedy64','greedy:64'), ('mcts256','mcts:256'),
          ('mcts256cp005','mcts:256 cp.05'), ('mcts1024cp005','mcts:1024 cp.05'),
          ('mcts4096cp002','mcts:4096 cp.02')]
def cell(name, tag):
    p = f"{AB}/{name}_{tag}.jsonl"
    if not os.path.exists(p): return None
    (n,m,sd,ci),_ = one(p)
    if n < 2: return None
    return (n,m,ci)
def fmt(c):
    if c is None: return "        --     "
    n,m,ci = c
    star = '*' if abs(m) > ci else ' '
    return f"{m:+6.2f}+-{ci:4.2f}{star}({n:3d})"
if __name__ == '__main__':
    pref = sys.argv[1] if len(sys.argv)>1 else 'w1_'
    names = sorted({os.path.basename(p).rsplit('_',1)[0]
                    for p in glob.glob(f"{AB}/{pref}*.jsonl")
                    for t,_ in AGENTS if p.endswith('_'+t+'.jsonl')})
    hdr = f"{'variant':22s}" + "".join(f"{lbl:>21s}" for _,lbl in AGENTS)
    print(hdr); print('-'*len(hdr))
    for nm in names:
        row = f"{nm:22s}" + "".join(fmt(cell(nm,t)) for t,_ in AGENTS)
        print(row)
PY
python3 $F6/ladder.py w1_