# Runbook: the improvement plan, in the order it runs

This is the operational side of `IMPROVEMENT-PLAN.md`. Every result lands in
`data/experiments/log.jsonl` (`python3 tools/explog.py list`) and on the
claude.ai "Wingspan Training" dashboard, which an hourly task refreshes.

## Queued now (each waits for the one before; all resumable)

| # | What | Command (already running) | Waits for | Output |
|---|---|---|---|---|
| 1 | Frozen benchmark: 20k train + 2k test games of `mcts:200:rollout` | `tools/make_bench.sh d_roll_v1 'mcts:200:rollout' 20000 2000 0.25` | — | `data/bench/d_roll_v1/{train,test}`, `DONE` |
| 2 | I4: playout calibration, time calibration, 3 arenas (greedy3 playouts vs random playouts) | `tools/queue_i4.sh` | 1 | `data/experiments/i4/`, `DONE` |
| 3 | Tier 1 offline A/B, stacked: F1 dropout → V1c early stop → V1a value per game → I3 small net; each keeper must pass a search check; then leave-one-out and the reference net | `tools/queue_tier1.py` | 2 | `data/experiments/tier1/`, `state.json` (the kept stack), `reference/ref.{pt,safetensors}`, `DONE` |
| 4 | Tier 2 arenas vs the reference net: mix sweep, c sweep, qnorm/gumbel (2x2), f6, reuse, value side at mix 0.25, I3 at equal time | `tools/queue_tier2.py` | 3 | `data/experiments/tier2/`, `state.json`, `DONE` |

Check: `tail data/experiments/i4.log data/experiments/tier1.log data/experiments/tier2.log`, or
`python3 tools/queue_tier1.py --status` / `python3 tools/queue_tier2.py --status`.

To start 3 or 4 by hand if it is not running:
`nohup python3 tools/queue_tier1.py > data/experiments/tier1.log 2>&1 &`
`nohup python3 tools/queue_tier2.py > data/experiments/tier2.log 2>&1 &`

**What queue 3 adds to each experiment** (from round 2; `queue_tier1.py --help`):
- Every ab_train run has `--extra-eval`. It reports test CE with the card
  embedding sum ×0.5 (`*_cards_x0_5`; F1: if the old-code net does better
  with the cards halved, the dropout mismatch was costing it). It also
  reports test CE on the low-overlap subset (`*_low_overlap`). A test game's
  card-overlap score is the mean, over the distinct card identities in its
  records, of the fraction of training games containing that card. The
  subset is the lowest quartile of those scores (`tier1/NAME/overlap.json`).
- **Search check before keeping.** The best "keep" arm's seed-1 net,
  `mcts:200:KEEPER,mix=0.5`, plays the baseline arm's net
  `mcts:200:BASE,mix=0.5` for 200 blocks, seed 47. The rule is
  pre-registered: the keeper is kept only if the arena decision is not
  "drop" and utility mean ≥ 0.25. Otherwise `state.json` records "offline-only
  gain, not kept" and the stack is unchanged.
- **After the four experiments:** a leave-one-out run (`tier1/LOO`: the full
  stack vs the stack minus each kept change, paired seeds). Then the
  reference net: the full stack's seed-1 `final.pt` → `tier1/reference/ref.pt`,
  exported to `ref.safetensors` and parity-checked (`parity.ok`).
- `--no-search-check --no-loo --no-reference --no-extra-eval` gives the old
  queue.
- If a `state.json` from the old queue already lists finished experiments,
  they are not re-checked: the search check applies only to experiments that
  have not run yet.

**Queue 4** (`queue_tier2.py --help`). Every arm is one seat vs 3 ×
`mcts:200:REF,mix=0.5`, through `arena_exp.py` (seed 43, confirmed with
`--confirm-seed 1047`: a keep must also have utility > 0.25 on the fresh
deals). `calib time` gives equal-time sims. An arm more than 10% off runs
twice, `-eqsims` and `-eqtime`, and is decided on equal time. Search options
the arena binary does not know yet (`qnorm`, `gumbel`, `f6`, `reuse` until
the search work is merged) are skipped and logged, not failed. After a
rebuild, rerun queue 4 to play them. Skipped arms are probed again, the ones
now accepted are calibrated and played, and finished arms are left alone.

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
   **Speed settings** (branch `wingspan-speed`, merge into wingspan-engine
   and rebuild `target/release` only after queue 4 is done, so the running
   experiments keep their binaries). None changes the algorithm's
   distribution; add them to the `init` above:
   `--set net_opts=blas=1,fastdet=1 --set device=mps --set train_prefetch=8`
   (plus any Tier-2 search keepers in `net_opts`). `reuse=1` (kept in Tier 2)
   works in self-play too, one tree per seat, but its effect on training is
   untested: carried visits enter the policy targets, and they were searched
   without root noise. For the reservoir, append
   `,fastdet=1` to the rollout agent spec. Engine speedups need no setting
   (games replay identically). Measured, 1 thread, loaded machine: net
   self-play at mix 0.5 2.0x, at mix 0 2.6x, rollout self-play 1.9x;
   training on the GPU with prefetch ~9x a 2-thread CPU run.
4. **D_net**: after the first few generations, freeze 8k + 2k games by the
   best net (`make_bench.sh d_net_v1 'mcts:200:NET,mix=...' 8000 2000 0.25`)
   and rerun the Tier-1 leave-one-out on it (offline-to-on-policy check).

## Tools

| Tool | Purpose |
|---|---|
| `tools/make_bench.sh` | frozen datasets with a manifest and a frozen binary |
| `tools/arena_exp.py` | Tier-2 paired arenas, utility/win/centred with CIs, logged; `--confirm-seed S` reruns keeps on fresh deals |
| `tools/ab_train.py` | Tier-1 offline A/B with paired seeds, test-set metrics, logged; `--extra-eval` adds cards ×0.5 and low-overlap CE |
| `tools/queue_i4.sh`, `tools/queue_tier1.py`, `tools/queue_tier2.py` | the queued experiments above |
| `tools/panel.py` | per-generation panel (test losses, raw policy vs random, vs previous) |
| `target/release/calib` | playout calibration and time calibration |
| `target/release/heurdiag` | what a heuristic player chooses and why |
| `tools/explog.py` | the experiment log (`list`, `add`) |
| `tools/dashboard_export.py` | data files for the phone dashboard |
