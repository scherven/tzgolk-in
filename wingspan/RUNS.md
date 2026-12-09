# Training runs

One line per run: why it exists and how it differs. Live numbers (state,
generations, best net, strength against rollout search, which bird ratings
exist) come from `python3 tools/runs.py`, which also writes
`data/runs/registry.json`. Run folders are `data/runs/NAME/`; settings are
in their `config.json`.

| Run | Cards | Players | Purpose | Differs from v2a | Started |
|---|---|---|---|---|---|
| v2a | all | 4 | First full-loop run (RUNBOOK "After the queue") | — | 2026-12-03 00:49 |
| c2a | core | 2 | Started outside this log at 11:55 on Dec 3; purpose to be filled in | 2 players, core, 3000 games/gen, no reservoir, no panel | 2026-12-03 11:55 |
| v2-ceo | core + european + oceania | 4 | Does a net trained on these sets beat gen 12 of v2a playing outside its training range? (gen 12 vs rollout: 0.785 on all sets, 0.57 on these, `sets-gen12-no-americas` in the experiment log). Also bird ratings for this combination | sets, benchmark data | not started |
| v2-core | core | 4 | Same question for core only; bird ratings for the core game | sets, benchmark data | never started; folder removed 2026-12-04, replaced by v2-core-c2c |
| v2-core-c2c | core | 4 | A 4-player core net quickly, for core bird ratings: branched from c2c gen 14 (2-player core, w256 b6), which already scored 0.645±0.08 vs rollout in 4-player core games (v2a gen 16: 0.445±0.09; 100 games each, `data.nosync/arena/core4/`). c2c's 2-player replay is not carried over, so it trains on 4-player games only | c2c config with players=4, games=3000, SPRT 0.25 vs 0.29; no benchmark data, no panel (as c2a) | 2026-12-03 18:01 |
| c3m | core | 2 | First margin-target try, branched from c3a gen 13. Stopped after 5 minutes on 2026-12-05 in favour of c4a, so nothing it starts from was trained on the old blended target | c3a config with beta=1.0 temp=25, value_q=0 | 2026-12-05 (stopped) |
| c4a | core | 2 | Value target = final margin only, from scratch (TRAINING_LESSONS.md). Nothing inherited: gen 0 is rollout MCTS scoring game ends by margin, so no net, policy or replay comes from the old 0.7·win + 0.3·softmax(score/8) target. Compare with c3a (same settings otherwise; c3a reached −17.6 vs their net at gen 13) | c3a config with beta=1.0 temp=25 (target sigmoid(margin/25)), value_q=0; binaries built 2026-12-05 from the current tree | 2026-12-05 |
| ppo1 | core | 2 | PPO baseline (reports/Self play setups for board games.md, P2): pure self-play by sampling the policy, no search, from scratch. train/ppo.py + src/bin/ppo_collect.rs; checked every 25 iterations as an argmax policy vs their net (eval/) | not a ladder run: 1000 games/iteration, PPO clip 0.2, 3 epochs, entropy 0.01, GAE 0.95 on margin/100, score head as critic, 20% of games vs a past net (every 10th iteration); w256 b6. Main line from 2026-12-06: resumed 11:10 at iter 1714 with 12 threads and lr annealed linearly 3e-4 -> 3e-5 over iters 1714-3214; anneal 3e-4->3e-5 over i1714-3214 finished 20:20 2026-12-06: i3225 -1.8 +-1.2 vs their net, win 0.44 (400 games, explog ppo1-anneal); stopped 20:24 at iteration 3232 (resume: nohup python3 train/ppo.py --run ppo1) | 2026-12-05 |
| ppo-e03 | core | 2 | PPO entropy sweep: ppo1's setup with entropy bonus 0.03 (ppo1 = 0.01), from scratch; compare with ppo1 at the same iteration; stopped 02:10 at iter ~710, no gain (explog ppo-entropy-sweep) | as ppo1 but --ent 0.03, 6 collector threads | 2026-12-05 |
| ppo-e05 | core | 2 | PPO entropy sweep: ppo1's setup with entropy bonus 0.05 (ppo1 = 0.01), from scratch; compare with ppo1 at the same iteration; stopped 02:10 at iter ~710, no gain (explog ppo-entropy-sweep) | as ppo1 but --ent 0.05, 6 collector threads | 2026-12-05 |
| ppo-big | core | 2 | PPO with a 512-wide, 8-block net (ppo1 is 256x6), from scratch: is net size what limits the policy? | as ppo1 but --width 512 --blocks 8, 6 threads; stopped 11:08 at iter 603, no gain over ppo1 at equal games | 2026-12-06 |
| ppo-b4 | core | 2 | PPO with 4000 games per iteration (ppo1: 1000), same epochs/minibatch, so the same gradient steps per game but a policy refreshed 4x less often | as ppo1 but --games 4000, 6 threads; stopped 11:08 at iter 301 (1.2M games), slightly behind ppo1 per game | 2026-12-06 |
| ppo4 | core | 4 | 4-player core PPO for bird rankings (pure self-play): the agent whose games give the core bird values (tools/bird_value.py, randomised-deal regression). Bigger net for long-run accuracy | as ppo1 but --players 4 --width 512 --blocks 8 --games 500 (about ppo1's records per update), from scratch; margin = score minus mean of others, value head softmax(score/25) over seats; eval every 25 iterations: arena, argmax policy vs 3 seats of c2c gen 25's policy (eval-baseline-c2c-gen0025.safetensors); every iteration's bird log kept in birdlog/; stopped 17:39 2026-12-07 at i1619 (+27.0 vs c2c g25 at i1325) and resumed with lr annealed 3e-4 -> 3e-5 over i1620-2420; at i2420 tools/final_stats.py (log data/experiments/final-4p/log.txt) stops it, freezes the net, collects 400k games and runs the probes (resumable: rerun the same command) | 2026-12-06 22:04 |

## Stopped runs and what is kept

- **v2a**: stopped after gen 16 (best gen 16; bird ratings from gen 12, 2,000 games).
- **v2-core-c2c**: stopped 2026-12-04 during gen 27 (best gen 25, 0.875 vs rollout in 4-player core games; core bird ratings from gen 25, 10,000 games).

Cleaned up 2026-12-04: v2-core-c2c's self-play games (`replay/`), the
checkpoints in both runs' `work/` folders, and the nets of rejected
generations (v2a 3, 5, 7–9, 11, 13–15; v2-core-c2c 17, 19, 21, 22, 24, 26).
Kept: every accepted net, ledgers, match logs and settings. Neither run can
resume with its old training window; a new branch from its best net can.

Cleaned up 2026-12-05 (user's request, after c4a started): the self-play
games (`replay/`) and checkpoints (`work/`) of c2a–c2d, c3a–c3e and c3m,
about 36 GB. Kept: nets, ledgers, results against their net (`xarena/`),
logs and settings. None of them can resume its old training window.

## Before starting v2-ceo / v2-core

Each needs its own frozen rollout benchmark data with its card sets (the
reservoir it trains from, and the panel test set), the same recipe as
`d_roll_v1` (20k train + 2k test games by `mcts:200:rollout`, full_prob
0.25). `d_roll_v1` took about 5 h for every expansion on an idle machine
before the speed work; `fastdet=1` does not change the agent's play and
roughly halves it. Make them with a separate build so `target/release` is
not touched while another run uses it:

```bash
CARGO_TARGET_DIR=$PWD/data.nosync/target-gui nohup tools/make_bench.sh d_roll_ceo_v1 'mcts:200:rollout,fastdet=1' 20000 2000 0.25 core+european+oceania > /dev/null 2>&1 &
CARGO_TARGET_DIR=$PWD/data.nosync/target-gui nohup tools/make_bench.sh d_roll_core_v1 'mcts:200:rollout,fastdet=1' 20000 2000 0.25 core > /dev/null 2>&1 &
```

Then start a run as v2a was started:

```bash
nohup tools/watchdog.sh v2-ceo > data/runs/v2-ceo/watchdog.log 2>&1 &
```

(the dashboard refresh only restarts v2a's watchdog). Two full-loop runs at
once share the CPU and the GPU: each generation takes longer.

Runs were created with `CARGO_TARGET_DIR=$PWD/data.nosync/target-gui python3
tools/ladder.py init --run NAME ...` (binaries pinned in the run's `bin/`)
and then `ladder.py config --set width=128 --set blocks=3` to match v2a.

## Bird ratings per card set

`python3 tools/bird_rank.py --run RUN` rates every bird with that run's best
net, in games with the run's own card sets (`play` then `rank`; resumable).
Results: `data/birdrank/RUN/NET/`, `data/birdrank/by-sets/SETS.json` (the
newest rating for that combination; the GUI shows it for games with those
sets, else the all-expansions one with a note), and
`python3 tools/bird_rank.py list`. Rerate when a run accepts a better net.
