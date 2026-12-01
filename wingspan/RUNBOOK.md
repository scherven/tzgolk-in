# Runbook: the improvement plan, in the order it runs

This is the operational side of `IMPROVEMENT-PLAN.md`. Every result lands in
`data/experiments/log.jsonl` (`python3 tools/explog.py list`) and on the
claude.ai "Wingspan Training" dashboard, which an hourly task refreshes.

## Queued now (each waits for the one before; all resumable)

| # | What | Command (already running) | Waits for | Output |
|---|---|---|---|---|
| 1 | Frozen benchmark: 20k train + 2k test games of `mcts:200:rollout` | `tools/make_bench.sh d_roll_v1 'mcts:200:rollout' 20000 2000 0.25` | — | `data/bench/d_roll_v1/{train,test}`, `DONE` |
| 2 | I4: playout calibration, time calibration, 3 arenas (greedy3 playouts vs random playouts) | `tools/queue_i4.sh` | 1 | `data/experiments/i4/`, `DONE` |
| 3 | Tier 1 offline A/B, stacked: F1 dropout → V1c early stop → V1a value per game → I3 small net | `tools/queue_tier1.py` | 2 | `data/experiments/tier1/`, `state.json` (the kept stack), `DONE` |

Check: `tail data/experiments/i4.log data/experiments/tier1.log`, or
`python3 tools/queue_tier1.py --status`.

To start 3 by hand if it is not running:
`nohup python3 tools/queue_tier1.py > data/experiments/tier1.log 2>&1 &`

## After the queue (decisions for the user, then commands)

1. **Read the results.** The I4 arenas say whether greedy3 playouts beat
   random playouts at equal sims and at equal time. Tier 1 says which training
   flags were kept (`state.json` `stack`).
2. **Bootstrap reservoir** (plan §3 step 5): 20k games by the best rollout
   agent from I4, for example `mcts:200:rollout,greedy3=0` if it won:
   `nohup tools/make_bench.sh reservoir_v1 'mcts:200:rollout,greedy3=0' 20000 0 0.25 > /dev/null 2>&1 &`
   (test games 0: a reservoir needs none). About 4-6 h.
3. **First full-loop run.** Do not start it until the user has seen steps 1 and 2.
   ```bash
   python3 tools/ladder.py init --run v2a --sets all \
     --set bootstrap_games=1500 --set reservoir=data/bench/reservoir_v1/train --set reservoir_share=0.3:0.1 \
     --set games=1500 --set window_games=6000 --set keep_replay=1 --set steps_per_record=6 \
     --set warm_from=best --set gate=sprt --set panel=1 --set panel_test_dir=data/bench/d_roll_v1/test \
     --set val_games=500 --set early_floor=0 \
     --set <each flag kept in Tier 1, e.g. drop_mode=rescale>
   nohup tools/watchdog.sh v2a > data/runs/v2a/watchdog.log 2>&1 &
   ```
   Gen 1 still needs its own replay dir (train.py needs a main window), so
   keep a small bootstrap (1500 games). The bootstrap and the fixed anchor
   use plain `mcts:SIMS:rollout` (random playouts). If I4 says greedy3
   playouts are better, decide with the user whether the bootstrap agent
   should change; the anchor should stay the same across runs so that the
   anchor curves stay comparable.
4. **D_net**: after the first few generations, freeze 8k + 2k games by the
   best net (`make_bench.sh d_net_v1 'mcts:200:NET,mix=...' 8000 2000 0.25`)
   and rerun the Tier-1 leave-one-out on it (offline-to-on-policy check).

## Tools

| Tool | Purpose |
|---|---|
| `tools/make_bench.sh` | frozen datasets with a manifest and a frozen binary |
| `tools/arena_exp.py` | Tier-2 paired arenas, utility/win/centred with CIs, logged |
| `tools/ab_train.py` | Tier-1 offline A/B with paired seeds, test-set metrics, logged |
| `tools/queue_i4.sh`, `tools/queue_tier1.py` | the queued experiments above |
| `tools/panel.py` | per-generation panel (test losses, raw policy vs random, vs previous) |
| `target/release/calib` | playout calibration and time calibration |
| `target/release/heurdiag` | what a heuristic player chooses and why |
| `tools/explog.py` | the experiment log (`list`, `add`) |
| `tools/dashboard_export.py` | data files for the phone dashboard |
