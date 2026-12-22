# Source: Claude Code session transcript d34fba56-b6c0-41b4-8a8f-9cf02094f368.jsonl
# (~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/), Bash tool calls copied verbatim.
# What: run_curve on 4p-cont after the night and the day runs
# Timestamps are UTC (local time = UTC-5). Scratchpad paths under /private/tmp no longer exist.
# These commands were never committed; committed tools they call are cited in the README.

# ---- 2026-12-14T14:25:07Z  tool_use toolu_01UEAdf3gFr88DX1nK6MtnhY
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in; python3.12 brass/tools/run_curve.py 4p-cont --at 3370,4000,4500,5000,5500,5900,5950,6010
for s in "6010 3370" "3370 6010" "6010 4500" "4500 6010"; do set -- $s; echo "i$1 alone vs 3 x i$2"; brass/ai/target/release/brass-sp arena --a net:brass/data.nosync/runs/4p-cont/nets/i0$1.safetensors --b net:brass/data.nosync/runs/4p-cont/nets/i0$2.safetensors --deals 4000 --players 4 --threads 12 --seed 77 --quiet; echo; done

# ---- 2026-12-15T14:19:04Z  tool_use toolu_01CQgHqQxaNRxmnatrwnPSa9
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in; ps aux -r | head -6 | cut -c1-150; python3.12 brass/tools/run_curve.py 4p-cont --at 6010,7000,8000,9000,10000,11000,11500,12000,12060
N=brass/data.nosync/runs/4p-cont/nets; for s in "12060 06010" "06010 12060" "12060 09000" "09000 12060"; do set -- $s; echo "i$1 alone vs 3 x i$2"; brass/ai/target/release/brass-sp arena --a net:$N/i$1.safetensors --b net:$N/i$2.safetensors --deals 4000 --players 4 --threads 12 --seed 77 --quiet | python3.12 -c "import json,sys;r=json.load(sys.stdin);print(f\"{r['margin']:+.2f} ± {r['margin_ci95']:.2f}\")"; done
