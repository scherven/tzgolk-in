# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a3b04e991bee6808b.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-07T22:38:51.855Z Bash -> $SP/an/slope.py
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad; cat > $SP/an/slope.py <<'EOF'
"""Where the ride-up max lands, base table vs derived table.

`board_position` values a worker at max over j>=pos of value(j) - 0.52*(j-pos).
If the table's slope exceeds TEMPO_PER_ROUND the max degenerates to the gear's
top for every worker, which is the bug TEMPO_PER_ROUND was added to fix.
"""
TEMPO = 0.52
# ungated cells, the case a worker on a gear normally sees
BASE = {
 "Palenque":   [0.0, 0.9, 1.6, 1.6, 2.1, 2.6, 2.6],
 "Yaxchilan":  [0.0, 0.8, 1.3, 1.8, 4.1, 2.7, 3.4],
 "Tikal":      [0.0, 2.0, 3.2, 3.4, 5.2, 4.0, 5.2],
 "Uxmal":      [0.0, 2.2, 1.1, 3.4, 3.0, 4.0, 4.0],
}
DERIVED = {
 "Palenque":   [0.0, 1.09, 2.15, 3.16, 3.92, 4.98, 4.98],
 "Yaxchilan":  [0.0, 1.89, 2.22, 2.77, 5.00, 4.82, 5.31],
 "Tikal":      [0.0, 0.35, 2.14, 1.30, 2.62, 7.34, 8.05],
 "Uxmal":      [0.0, 1.88, 0.85, 4.37, 4.49, 6.00, 6.00],
}
def rideup(tbl, pos, reach):
    best, arg = tbl[pos], pos
    for j in range(pos+1, reach+1):
        w = tbl[j] - TEMPO*(j-pos)
        if w > best: best, arg = w, j
    return best, arg

for name in BASE:
    b, d = BASE[name], DERIVED[name]
    last = len(b)-1
    print(f"\n{name}   (slope/space: base {(b[last]-b[1])/(last-1):.2f}, derived {(d[last]-d[1])/(last-1):.2f}; tempo charge 0.52)")
    print(f"  {'pos':>4} {'base val':>9} {'->worth':>8} {'argmax':>7}  |  {'deriv val':>10} {'->worth':>8} {'argmax':>7}   {'ratio':>6}")
    for pos in range(1, last+1):
        wb, ab = rideup(b, pos, last)
        wd, ad = rideup(d, pos, last)
        print(f"  {pos:>4} {b[pos]:>9.2f} {wb:>8.2f} {ab:>7} {'*' if ab!=pos else ' '} | {d[pos]:>10.2f} {wd:>8.2f} {ad:>7} {'*' if ad!=pos else ' '} {wd/max(wb,1e-9):>6.2f}x")
    print(f"  rides past its own space: base {sum(1 for p in range(1,last+1) if rideup(b,p,last)[1]!=p)}/{last},"
          f" derived {sum(1 for p in range(1,last+1) if rideup(d,p,last)[1]!=p)}/{last}")
    print(f"  lands on the TOP space:   base {sum(1 for p in range(1,last+1) if rideup(b,p,last)[1]==last)}/{last},"
          f" derived {sum(1 for p in range(1,last+1) if rideup(d,p,last)[1]==last)}/{last}")

tb = sum(rideup(BASE[n],p,6)[0] for n in BASE for p in range(1,7))
td = sum(rideup(DERIVED[n],p,6)[0] for n in BASE for p in range(1,7))
print(f"\ntotal worth over all 24 (gear,pos): base {tb:.1f}, derived {td:.1f}  -> {td/tb:.2f}x")
print(f"raw table total:                     base {sum(sum(BASE[n][1:]) for n in BASE):.1f},"
      f" derived {sum(sum(DERIVED[n][1:]) for n in BASE):.1f}"
      f"  -> {sum(sum(DERIVED[n][1:]) for n in BASE)/sum(sum(BASE[n][1:]) for n in BASE):.2f}x")
EOF
python3 $SP/an/slope.py