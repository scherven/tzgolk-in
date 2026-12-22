# Recovered verbatim from session transcript c4bd7590-6b82-4185-8b9a-4915817d4c60,
# subagent agent-a9d30033fc1103274 ('Investigate free compute options'), Bash tool call at 2026-09-07T03:02:57.734Z.
# Ran in that session's scratchpad (since wiped); outputs fed rs/docs/COMPUTE.md §1-2.
S="/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c4bd7590-6b82-4185-8b9a-4915817d4c60/scratchpad"; cat > "$S/calc.py" <<'EOF'
F = 8.44e6                 # FLOP per evaluation (2 * 4.22M params)
EVALS_PER_GAME = 108 * 275 # 108 turns * mean 275 sims (25% at 800, 75% at 100)
print(f"evals/game = {EVALS_PER_GAME:,}   FLOP/game = {EVALS_PER_GAME*F/1e12:.3f} TFLOP\n")

def games_h(evals_s): return evals_s * 3600 / EVALS_PER_GAME

print("=== MEASURED: Mac M4 Pro, Accelerate, fp32, batch 128 ===")
for t, e in [(1,102218),(2,197619),(4,245884),(8,350698)]:
    print(f"  {t} inference threads: {e:>9,.0f} evals/s = {e*F/1e9:6.0f} GFLOP/s -> {games_h(e):>9,.0f} games/h")

print("\n=== MODELLED: discrete GPUs (effective TFLOP/s after realisation factor) ===")
gpus = [("RTX 3060", 12.74, 360, 3), ("RTX 3080", 29.77, 760, 5),
        ("RTX 4070", 29.15, 504, 36), ("RTX 4090", 82.58, 1008, 72)]
print(f"{'card':10} {'fp32 pk':>8} {'fp32@30%':>9} {'ev/s':>11} {'games/h':>10} | {'fp16T@25%':>10} {'ev/s':>11} {'games/h':>10}")
for n, fp32, bw, l2 in gpus:
    e32 = fp32*1e12*0.30/F
    e16 = (fp32*2)*1e12*0.25/F         # tensor fp16 w/ fp32 accumulate ~= 2x fp32 shader
    print(f"{n:10} {fp32:7.1f}T {fp32*0.30:8.1f}T {e32:11,.0f} {games_h(e32):10,.0f} | {fp32*2*0.25:9.1f}T {e16:11,.0f} {games_h(e16):10,.0f}")

print("\n  weight-stream floor per forward pass (fp16 weights = 8.44 MB):")
for n, fp32, bw, l2 in gpus:
    us = 8.44e6/(bw*1e9)*1e6
    print(f"    {n:10} {bw:4.0f} GB/s -> {us:5.1f} us/pass; at batch 256 that alone allows {256/us*1e6:,.0f} evals/s")

print("\n  PCIe input cost at fp16 (3072 * 2 B = 6.14 KB/eval):")
for r in [250e3, 500e3, 1e6, 2e6, 4e6]:
    print(f"    {r/1e3:6.0f}k evals/s -> {r*6144/1e9:5.1f} GB/s  (PCIe 3.0 x16 ~12 GB/s, 4.0 x16 ~25 GB/s)")

print("\n=== CPU-side leaf production (measured components) ===")
print("  encode 0.63us + edges/candidates 0.03-0.83us + expand 0.035us + descent/backup ~1-2us")
for us, label in [(2.5,"Apple P-core (measured components)"), (4.0,"x86 desktop core (1.6x derate)")]:
    for c in [6,8,12,16]:
        print(f"    {label:36} {c:2} cores @ {us} us/leaf -> {c/us*1e6:11,.0f} evals/s -> {games_h(c/us*1e6):9,.0f} games/h")
    print()

print("=== PLANNING NUMBERS (after 0.45-0.6 pipeline derate) ===")
for label, ceil in [("Mac, 8 inference threads", 350698),
                    ("Win + 3060 (fp32 path)", 450e3),
                    ("Win + 3060 (fp16 tensor)", 758e3),
                    ("Win + 3080/4070 (fp16), 8-core CPU", 1.7e6),
                    ("Win + 4090 (fp16), 16-core CPU", 3.2e6)]:
    lo, hi = games_h(ceil*0.45), games_h(ceil*0.60)
    print(f"  {label:36} ceiling {games_h(ceil):>9,.0f} g/h -> plan {lo:>8,.0f}-{hi:>8,.0f} g/h")

print("\n=== WEEKLY (130 h of self-play) ===")
for label, gh in [("Mac only", 18e3), ("Windows only (3060)", 35e3), ("Windows only (4070)", 85e3),
                  ("Mac + Windows (3060)", 53e3), ("Mac + Windows (4070)", 103e3)]:
    print(f"  {label:26} {gh:>8,.0f} games/h -> {gh*130/1e6:6.2f} M games/week")

print("\n=== DATA VOLUME ===")
REC = 400; RECS_PER_GAME = 135
for gh in [18e3, 53e3, 103e3]:
    print(f"  {gh:>7,.0f} games/h -> {gh*RECS_PER_GAME*REC/1e9:6.2f} GB/h  {gh*RECS_PER_GAME*REC*24/1e9:7.1f} GB/day  {gh*RECS_PER_GAME*REC*130/1e9:7.0f} GB/week")
print(f"  LEARNING 6.6 buffer cap 1.5M records = {1.5e6*REC/1e9:.2f} GB")
for gh in [18e3, 53e3, 103e3]:
    print(f"    at {gh:>7,.0f} games/h a 30-min generation = {gh/2*RECS_PER_GAME/1e6:5.2f} M records = {gh/2*RECS_PER_GAME/1.5e6:4.1f}x the whole buffer cap")

print("\n=== AlphaGo Zero comparison ===")
agz_eval = 34e9        # 40-block, 256-ch ResNet on 19x19, ~34 GFLOP/eval (estimate)
agz_game = 200*1600*agz_eval
print(f"  AGZ  ~{agz_eval/1e9:.0f} GFLOP/eval x 1600 sims x 200 moves = {agz_game/1e15:.1f} PFLOP/game")
print(f"  ours  {F/1e6:.2f} MFLOP/eval x 275 sims x 108 turns = {EVALS_PER_GAME*F/1e12:.2f} TFLOP/game")
print(f"  ratio per evaluation: {agz_eval/F:,.0f}x     ratio per game: {agz_game/(EVALS_PER_GAME*F):,.0f}x")
print(f"  AGZ total self-play = 4.9M games = {4.9e6*agz_game/1e18:.1f} EFLOP")
print(f"  10M of our games    = {10e6*EVALS_PER_GAME*F/1e15:.1f} PFLOP  ({10e6*EVALS_PER_GAME*F/(4.9e6*agz_game)*100:.4f}% of AGZ)")
EOF
python3 "$S/calc.py"
