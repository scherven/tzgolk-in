# Source: Claude Code session transcript d34fba56-b6c0-41b4-8a8f-9cf02094f368.jsonl
# (~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/), Bash tool calls copied verbatim.
# What: run_curve at i3200-3370 and i1500-3000; head-to-heads of 4p-cont i3370 vs its earlier nets
# Timestamps are UTC (local time = UTC-5). Scratchpad paths under /private/tmp no longer exist.
# These commands were never committed; committed tools they call are cited in the README.

# ---- 2026-12-13T22:27:03Z  tool_use toolu_01B7PwrifdsHbb8PDtkncs4U
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in; python3.12 brass/tools/run_curve.py 4p-cont 4p-styles --at 3200,3230,3260,3290,3320,3350,3370

# ---- 2026-12-13T22:27:06Z  tool_use toolu_01M8PCWjmBR5k26jW4137Tqs
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in; python3.12 brass/tools/run_curve.py 4p-cont 4p-styles --at 1500,2000,2500,3000; C=brass/data.nosync/runs/4p-cont/nets/i03370.safetensors; S=brass/data.nosync/runs/4p-styles/nets/i03370.safetensors; for p in "$C $S" "$S $C"; do set -- $p; brass/ai/target/release/brass-sp arena --a net:$1 --b net:$2 --deals 4000 --players 4 --threads 12 --seed 77 --quiet | python3.12 -c "import json,sys; r=json.load(sys.stdin); print('$1'[25:35],'alone vs 3 x other',round(r['margin'],2),'±',round(r['margin_ci95'],2),'win',round(r['win'],3))"; done

# ---- 2026-12-13T22:38:41Z  tool_use toolu_013SxZG89mBdqfSd8XZBPnTs
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in; D=brass/data.nosync/runs/4p-cont/nets; for o in 01110 02000 02700 03000; do for p in "03370 $o" "$o 03370"; do set -- $p; brass/ai/target/release/brass-sp arena --a net:$D/i$1.safetensors --b net:$D/i$2.safetensors --deals 4000 --players 4 --threads 12 --seed 77 --quiet | python3.12 -c "import json,sys; r=json.load(sys.stdin); print('$1 alone vs 3 x $2',round(r['margin'],2),'±',round(r['margin_ci95'],2))"; done; done
python3.12 - <<'E'
p='selfplay/LEAGUE.md'; s=open(p).read()
i=s.index("- Still open: whether styles help over a longer run."); j=s.index("\n## Principles\n")
s=s[:i]+"""
### Long run: styles add nothing over plain PPO (2026-12-13)

4p-cont (0%) continued from i1114 to i3377 (`brass/ai/campaigns/cont-long.json`), same settings. Means of i3200, 3230, 3260, 3290, 3320, 3350, 3370, 4,000 deals each:

| | vs 3 × i2603 | vs 3 × 4p-a |
|---|---|---|
| 0% (4p-cont) | +1.32 | +3.06 |
| 30% (4p-styles) | +1.72 | +3.11 |

- Rule set beforehand: under 0.5 VP, or against only one opponent, counts as no effect. Both gaps are under it. The +0.40 vs i2603 shows at every one of the seven checkpoints, but not at i1500–3000, where 0% was ahead by 0.06–0.20.
- Head to head at i3370: 4p-cont alone vs 3 × 4p-styles −0.41 ± 0.15; 4p-styles alone vs 3 × 4p-cont −0.71 ± 0.16. Level, or 0% slightly ahead.
- So 4p-styles' lead over the other nets was its longer training.
- vs i2603 both runs are flat since about i2000 (+1.1 to +2.0), while vs 4p-a both keep rising (+1.5 to +3.4).
"""+s[j:]
open(p,'w').write(s)
E
