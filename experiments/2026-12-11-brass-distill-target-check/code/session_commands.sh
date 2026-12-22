# Source: Claude Code session transcript d34fba56-b6c0-41b4-8a8f-9cf02094f368.jsonl
# (~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/), Bash tool calls copied verbatim.
# What: runs of the committed search_pick.py and distill_probe.py (16-sim)
# Timestamps are UTC (local time = UTC-5). Scratchpad paths under /private/tmp no longer exist.
# These commands were never committed; committed tools they call are cited in the README.

# ---- 2026-12-12T02:53:22Z  tool_use toolu_01THgCcGuGENzXhBrjoTAddk
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in && python3 brass/tools/search_pick.py

# ---- 2026-12-12T02:55:29Z  tool_use toolu_01EcKcC7ejsBXqxvB15CtqeF
while pgrep -f brass/tools/search_pick.py >/dev/null; do sleep 5; done; rs/train/.venv/bin/python brass/tools/distill_probe.py

# ---- 2026-12-12T03:33:25Z  tool_use toolu_01Tfzogeb15qpEJdc9osLTjo
python3 - <<'EOF'
p="selfplay/LEAGUE.md"; s=open(p).read()
i=s.index("  - The damage grows with the weight while PPO"); j=s.index("\n",s.index("  - Not checked yet: whether playing the improved",i))+1
s=s[:i]+"""  - The damage grows with the weight, while entropy stays steady.

### Why distillation fails (2026-12-11 evening)

- **The target is good.** `brass/tools/search_pick.py`, 300 deals, i2603 choosing turn moves by:

  | Pick | vs 3 × 4p-a | vs 3 × itself |
  |---|---|---|
  | raw net | −0.49 ± 0.73 | 0 |
  | the search's own pick | +2.95 ± 0.70 | +5.52 ± 0.53 |
  | improved policy's argmax (`pick=target`, the training target) | +3.39 ± 0.64 | +6.30 ± 0.51 |
  | the same, simulated moves only (`pick=visited`) | +3.55 ± 0.65 | +6.43 ± 0.51 |

  The target equals the played move 89% of the time (98.7% on the confident rows).
- **A gentle update does no harm, but learns almost nothing.** `brass/tools/distill_probe.py`: 400 games, 34k confident targets, KL to the original policy on all other rows, lr 1e-4, 3 epochs.
  - Held-out agreement with the search: 85.8% before, 86.0% after. vs 3 × 4p-a: −0.43 ± 0.73 (start −0.49).
  - Control with the net's own sampled moves as targets: 85.8%, −0.82 ± 0.69.
- Likely cause of the saux collapse, not tested directly: the search loss is averaged over its own rows, about 2% of each minibatch, so each one weighs 25–100× a PPO row, at lr 3e-4. With little learnable signal that is mostly noise.
- Open: are the search's deviations repeatable? If searching one position twice gives different moves, the targets need more simulations; if the same, the net needs more data or better inputs.
"""+s[j:]
open(p,"w").write(s)
EOF
git add selfplay/LEAGUE.md selfplay/src/search.rs brass/tools/search_pick.py brass/tools/distill_probe.py && git commit -q -F - <<'EOF'
search: pick=target/visited; tests of why distillation fails

The training target plays as well as the search. A gentle offline update
does no harm but doesn't learn the search's deviations.

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
EOF
git log --oneline -1; git status --short | grep -v '^??'
