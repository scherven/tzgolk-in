from recs1 import *

# ---------------------------------------------------------------- v2a
R.append(dict(
 slug='wingspan-v2a-run', date='2026-12-03', title='v2a: first full-loop run after the tiers (4 players, all sets, w128b3)',
 kind='run', status='stopped', started='2026-12-03 00:49', ended='2026-12-03 ~14:00 (after gen 16)', asked_by='user', recorded=REC,
 related=['2026-12-01-wingspan-frozen-bench-data', '2026-12-02-wingspan-n4-search-knobs', '2026-12-03-wingspan-bird-ratings-composite', '2026-12-03-wingspan-v2-core-c2c-run'],
 question='''With the settings the tiers picked, does the full loop now improve steadily in 4-player all-set games? The user had said they wanted to start the real training around midnight on Dec 3 and said "start the run" (memory, 2026-12-03 00:49). Later checks asked whether it was really improving: "why do you think nothing has beaten gen12? should we stop and look at the results after gen16?" (2026-12-03 12:54 local).''',
 setup='''- Code: `tools/ladder.py` + `tools/watchdog.sh v2a` after merging the speed branch (`2da44b6`); binaries pinned in `data.nosync/runs/v2a/bin/`.
- Config (`runs/v2a/config.json`): 4p, all sets, w128b3, drop_mode rescale, card_drop 0.7, sims 200, mix 0.5, `net_opts greedy3=0,blas=1,fastdet=1`, steps 3000, 1,500 games/gen, window 10k games, reservoir `d_roll_v1/train` share 0.5→0.1, SPRT gate 0.25 vs 0.29, warm from best, panel on `d_roll_v1/test`, device mps.
- Side checks: `v2a-curve` (gen 12 vs gen 1/gen 6 head-to-head, 50 blocks) and `sets-gen12-no-americas` (gen 12 vs rollout on core+european+oceania, 25 blocks).''',
 rule='Gate: SPRT p0 0.25 vs p1 0.29 against the best net. No stopping rule set in advance; the user chose to stop after gen 16.',
 results_md=ladder_table('v2a') + '''

Side checks:

''' + entry_block(['v2a-curve-gen12-vs-gen1', 'v2a-curve-gen12-vs-gen6', 'sets-gen12-no-americas']) + '''

Later, in 4-player **core** games vs rollout (100 games, `data.nosync/arena/core4/`): v2a gen 16 0.445 ± 0.087 win share (+3.7 points), against 0.645 ± 0.077 for the 2-player core net c2c gen 14.''',
 verdict='''v2a improved: gen 12 beat gen 1 at 0.51 win share (even 0.25), and anchor points rose from +7.6 to +17.5. But it was gated and measured only against rollout MCTS, with no outside yardstick for 4 players. Its edge shrank outside its training mix (0.57 vs 0.785), and a 2-player core net beat it at 4-player core. The retrospective calls this "tuned on the wrong game first".''',
 next='''Stopped after gen 16 (user: "let's stop after 16 and think about new hyperparameters", 2026-12-03 12:00). Bird ratings from gen 12 (`2026-12-03-wingspan-bird-ratings-composite`). v2-ceo (core+european+oceania) and v2-core were set up but never started (user: "set up (but don't start yet)…", 12:03); v2-core was replaced by `2026-12-03-wingspan-v2-core-c2c-run`. Replay and rejected nets deleted 2026-12-04 (`RUNS.md`).''',
 sources='''- `wingspan/data.nosync/runs/v2a/{config.json,ledger.jsonl}` (certain); ''' + EXPLOG + ''' (`v2a-curve-*`, `sets-gen12-no-americas`).
- `wingspan/RUNS.md`, `wingspan/RETROSPECTIVE.md`; ''' + TX_MAIN + ''' (2026-12-03 12:00–12:54 local); memory `wingspan-training-improvement.md`.''',
 results=[(D + '/runs/v2a/config.json', 'v2a.config.json'), (D + '/experiments/v2a-curve/gen12-vs-gen0001.summary.json', 'gen12-vs-gen1.summary.json'), (D + '/experiments/v2a-curve/gen12-vs-gen0006.summary.json', 'gen12-vs-gen6.summary.json'), (D + '/experiments/sets-check/gen12-no-americas.summary.json', 'gen12-no-americas.summary.json')],
))

# ---------------------------------------------------------------- composite bird ratings
R.append(dict(
 slug='wingspan-bird-ratings-composite', date='2026-12-03', title='First bird ratings: search-preference composite (bird_rank.py) for v2a gen 12 and v2-core-c2c gen 25',
 kind='analysis', status='done', started='2026-12-03 ~11:30', ended='2026-12-04 10:49', asked_by='user', recorded=REC,
 related=['2026-12-03-wingspan-v2a-run', '2026-12-03-wingspan-v2-core-c2c-run', '2026-12-06-wingspan-birdvalue-pilot'],
 question='''The user: "can we generate like a power ranking on each bird (how good the AI ranks the bird, out of 100 points, maybe with multiple scales if you drill into it), and then show those on the bird cards when you hover?" (2026-12-03 11:22 local). Then: "run another thousand games and see how much drift there is … how long would 10,000 games take?" (17:19). Then: "I'd like them to be run on core. Do we have a workable 4-player core net?" (17:56).''',
 setup='''- Code: `tools/bird_rank.py` (`ced3ea9`; drift/merge `6ef34e4`; per set `8acc117`), `src/bin/birdrank.rs`.
- Method: the net's search in every seat; per bird, percentiles of play (visit share when playable), value (expected outcome after playing it), keep (kept at setup), draft (tray visit share) and results (final utility of its owner); overall = weighted mean (30/25/15/15/15).
- Batches: v2a gen 12 (all sets, `mcts:100`, 1,000 games; a second independent 1,000 = `gen0012-b`; merged 2k); v2-core-c2c gen 25 (core, 10,000 games).''',
 rule='none set (drift between two independent batches was the reliability check).',
 results_md='''| rating | sets | games | birds | made |
|---|---|---|---|---|
| v2a gen0012 | all | 1,000 | 707 | 2026-12-03 12:58 |
| v2a gen0012-2k (merged with gen0012-b) | all | 2,000 | 707 | 2026-12-03 17:35 |
| v2-core-c2c gen0025 | core | 10,000 | 180 | 2026-12-04 10:49 |

Drift between the two v2a 1,000-game batches (`results/drift-gen0012-vs-gen0012-b.json`): overall Spearman 0.943, mean |Δ| 7.4 percentile points, 75% within 10; per scale play 0.955, value 0.846, keep 0.752, draft 0.978, results 0.469; top-10 overlap 6/10, bottom-10 1/10. Largest moves: Black Woodpecker 58→16, Common Tern 3→34.''',
 verdict='''Usable for a hover rating, but it measures what the search *prefers*, not what a bird is worth. Later, causal dealt-value rankings from strong agents agreed with neither this composite (v2-core-c2c gen 25 vs ppo1-2p Spearman 0.23, vs bmb-2p 0.15, vs ppo4-final 0.36: `2026-12-06-wingspan-birdvalue-refs`).''',
 next='''Superseded by the randomised-deal regression (`tools/bird_value.py`): `2026-12-06-wingspan-birdvalue-pilot` → `2026-12-07-wingspan-final-4p-stats`. Don't use the composite as a bird value.''',
 sources='''- `wingspan/data.nosync/birdrank/index.json`, `birdrank/v2a/drift-gen0012-vs-gen0012-b.json`, play logs (certain).
- ''' + TX_MAIN + ''' (2026-12-03 11:22, 17:19, 17:56 local); `wingspan/RUNS.md` "Bird ratings per card set".''',
 results=[D + '/birdrank/v2a/drift-gen0012-vs-gen0012-b.json', (D + '/birdrank/index.json', 'birdrank_index.json')],
))

# ---------------------------------------------------------------- xarena calibration
R.append(dict(
 slug='wingspan-xarena-bmboucher-calibration', date='2026-12-03', title='xarena: bridge to bmboucher/wingspan\'s 2-player net, calibrated in our engine',
 kind='test', status='done', started='2026-12-03 ~11:30', ended='2026-12-03 14:30', asked_by='user', recorded=REC,
 related=['2026-12-03-wingspan-c2-ladder-runs'],
 question='''The user: "can we play our ai against publicly available ones (e.g. https://github.com/keithgw/wingspan)?" (2026-12-03 11:29 local), then "yes, let's do that, and then we can start training the 2-player net after the bridge works." (11:33). Only bmboucher/wingspan (MIT, core set, all powers, bundled 2p net) was strong enough; keithgw/wingspan is a toy. The question: can their net play inside our engine faithfully, and how far is our best search from it?''',
 setup='''- Code: `src/bin/xarena.rs`, `src/xbridge.rs`, `tools/xbridge/bridge.py` (committed later in `f6ebb53`, 2026-12-06; they ran uncommitted on 2026-12-03). Our engine referees; their net chooses through the bridge; a decision their encoder cannot express falls back.
- Their repo and venv: `~/Documents/GitHub/ext.nosync/bmboucher-wingspan` (third-party code, MIT; not copied here). See `wingspan/tools/xbridge/README.md`.
- Calibration: their net vs itself in our engine, 200 games. Then `mcts:200:rollout` (20 games) and `mcts:2000:rollout` (10 games) vs their net; `c2b gen7 at 200 sims` (100 games).''',
 rule='Calibration passes if their self-play score in our engine matches their engine (~87.7) and fallbacks are rare.',
 results_md='''| test | games | their score | our score | our margin ± 95% | fallback rate |
|---|---|---|---|---|---|
| calibration: their net vs itself | 200 | 87.6 ± 1.2 (seats 87.2 / 87.9) | — | — | 0.10% |
| smoke | 16 | 93.6 | 46.9 | −46.7 ± 9.2 | 0.08% |
| `mcts:200:rollout` | 20 | 90.9 | 60.2 | −30.7 ± 7.9 | 0 |
| `mcts:2000:rollout` | 10 | 91.3 | 75.4 | −15.9 ± 8.0 | 0 |
| c2b gen 7 at 200 sims | 100 | 91.8 | 66.2 | −25.7 ± 4.0 | 0.07% |

Their engine's own self-play average: 87.7 (memory note), so the bridge is faithful.''',
 verdict='''Calibrated: 87.6 in our engine vs 87.7 in theirs, 0.1% fallbacks. Our strongest non-net agent lost by 16–31 points. It was the first yardstick that did not saturate, and it became the main metric for every 2-player run.''',
 next='''The user decided: "okay. train a net on 2-player core games." (11:54), and "no, I want only self-play" (13:02): their net is a benchmark only, never a teacher or data source. Per-generation xarena via `tools/xarena_watch.py` in `2026-12-03-wingspan-c2-ladder-runs` and later runs.''',
 sources='''- `wingspan/data.nosync/xarena/*.summary.json` (certain; file times 2026-12-03 11:47–14:29).
- ''' + TX_C + ''' (2026-12-03 11:29–13:02 local); memory `xbridge-external-ai.md`; `wingspan/tools/xbridge/README.md`.''',
 results=[(D + '/xarena/calib_bridge.summary.json', 'calib_bridge.summary.json'), (D + '/xarena/mcts200_vs_net.summary.json', 'mcts200_vs_net.summary.json'), (D + '/xarena/mcts2000_vs_net.summary.json', 'mcts2000_vs_net.summary.json'), (D + '/xarena/c2b_gen7_at200.summary.json', 'c2b_gen7_at200.summary.json')],
))

# ---------------------------------------------------------------- c2 ladder runs
R.append(dict(
 slug='wingspan-c2-ladder-runs', date='2026-12-03', title='c2a–c2d: 2-player core ladder runs measured against bmboucher\'s net (the −19 plateau)',
 kind='run', status='stopped', started='2026-12-03 11:55', ended='2026-12-04 08:51', asked_by='user', recorded=REC,
 related=['2026-12-03-wingspan-xarena-bmboucher-calibration', '2026-12-03-wingspan-c2-offline-size-valueq', '2026-12-03-wingspan-c2-window', '2026-12-04-wingspan-c2d-tuck-diagnosis'],
 question='''Train a 2-player core net by self-play only and track it against their net: "okay. train a net on 2-player core games." (2026-12-03 11:54 local). Each branch tested one idea: c2b more sims (400); c2c a bigger net + `value_q` + more games ("stop c2b and just try a bigger net now, along with other improvements you can think of", 14:33); c2d 12,000 games/gen + all-history window ("send the stop signal after 13 and try both of those then", 17:01), then 8,000 training steps from gen 21 ("Yes, raise steps", 22:54).''',
 setup='''- Code: `tools/ladder.py`, `tools/watchdog.sh`, `tools/branch_run.sh` (branches hardlink nets/replay, `BRANCH.json`), `tools/xarena_watch.py` (per-gen xarena, 50 pairs = 100 games); committed `0858d41`.
- c2a (`runs/c2a/config.json`): 2p core, w128b3, sims 200, mix 0.5, 3,000 games/gen, 3,000 steps, window 20k games, SPRT 0.5 vs 0.55 (from gen 6; gens 1–5 used the 4p thresholds 0.25/0.29 by mistake, explog `c2a-sprt-2p`), `net_opts greedy3=0,blas=1,fastdet=1`.
- c2b = c2a@gen5 + sims 400. c2c = c2b@gen8 + w256b6, value_q 0.5, fresh_steps 20000, steps 4000, sims 200, 6,000 games, window 40k, 12 threads. c2d = c2c@gen14 + 12,000 games, window all; steps 8,000 from gen 21.''',
 rule='Per gen: SPRT gate vs best; anchor vs `mcts:200:rollout`; xarena margin vs their net. No pre-set stop rule; the c2d steps test was judged on its xarena mean against gens 15–19 (−18.5).',
 results_md='### c2a (gens 1–5)\n\n' + ladder_table('c2a') + '\n\n### c2b (branched at c2a gen 5, sims 400)\n\n' + ladder_table('c2b', 6) +
   '\n\n### c2c (branched at c2b gen 8)\n\n' + ladder_table('c2c', 9) + '\n\n### c2d (branched at c2c gen 14; 8,000 steps from gen 21)\n\n' + ladder_table('c2d', 15) + '''

Logged decisions:

''' + entry_block(['c2a-sprt-2p', 'c2b-sims400', 'c2d-games12k', 'c2d-steps8k', 'c2d-steps8k-result']) + '''

(xarena rows for c2b gen 6–7 were played at c2b's 400 sims.)''',
 verdict='''Fast early progress (−38 → −19 by c2b gen 7), then a plateau at −17…−21 for 22 generations, with every 95% CI (±3.5–4.5) overlapping. Win share vs rollout hit 0.9–1.0 and stopped saying anything. Neither more sims, a bigger net with value_q, twice the games, the whole history nor twice the steps moved xarena. c2d's steps change was rejected (−19.0 ± 1.3 vs −18.5).''',
 next='''c2d was stopped at gen 29 (user: "also can we stop c2d", 2026-12-04 08:51) and diagnosed (`2026-12-04-wingspan-c2d-tuck-diagnosis`). c2c gen 14 seeded the 4p core run (`2026-12-03-wingspan-v2-core-c2c-run`). Replay and work folders deleted 2026-12-05, so none of these runs can resume their training window. The retrospective's lesson: stop generating games once the yardstick is flat, and localise first.''',
 sources='''- `wingspan/data.nosync/runs/c2{a,b,c,d}/{config.json,BRANCH.json,ledger.jsonl,xarena/}` (certain), `runs/registry.json`.
- ''' + EXPLOG + '''; `wingspan/RUNS.md`, `wingspan/RETROSPECTIVE.md` §1; ''' + TX_C + ''' (2026-12-03 11:54–22:54, 2026-12-04 08:51 local); memory `xbridge-external-ai.md`.''',
 results=[(D + '/runs/c2a/config.json', 'c2a.config.json'), (D + '/runs/c2d/config.json', 'c2d.config.json'), (D + '/runs/registry.json', 'registry.json')],
))

# ---------------------------------------------------------------- c2 offline size / value_q
R.append(dict(
 slug='wingspan-c2-offline-size-valueq', date='2026-12-03', title='Offline sweep on c2b replay: net size, value_q (root-value target blend) and mix 0',
 kind='test', status='done', started='2026-12-03 ~14:35', ended='2026-12-03 15:21', asked_by='user', recorded=REC,
 related=['2026-12-03-wingspan-c2-ladder-runs', '2026-12-01-wingspan-tier1-i3-small-net', '2026-12-01-wingspan-leaf-mix'],
 question='''Before branching c2c ("try a bigger net now, along with other improvements", 2026-12-03 14:33): does a bigger net learn 2p core self-play better, does blending the search root value into the value target (`--value-q 0.5`) cut value overfitting, and with value_q nets can search drop the playout blend (mix 0) at equal time?''',
 setup='''- Code: `tools/size_sweep.sh`, `tools/sweep_arena.sh` (committed `0858d41`), `train/train.py --value-q` (new that day).
- Data: c2b replay g0000–g0006, test on g0007. From scratch, 20k steps; sizes w128b3 / w256b6 / w512b6, outcome target vs value_q 0.5.
- Arenas: each net with mix 0.5 vs c2b gen 7 (mix 0.5); value alone (mix 0) vs gen 7 at mix 0; mix 0 at equal time (500 sims w128 / 250 sims w256) vs gen 7 at mix 0.5 with 200 sims. ±0.07 CIs (~200 games).''',
 rule='none written down beyond "keep if better on test value CE and not worse in the arena".',
 results_md=entry_block(['c2-size-w256b6', 'c2-value-q50', 'c2-mix0-eqtime']) + '''

Summary:

| net | value CE, outcome target | value CE, value_q 0.5 | arena vs c2b gen 7 (mix 0.5) | value alone (mix 0) vs gen 7 mix 0 |
|---|---|---|---|---|
| w128b3 | 0.5749 | 0.5688 | 0.545 | 0.48 → 0.61 with value_q |
| w256b6 | 0.5800 | 0.5707 | 0.578 | 0.50 → 0.63 |
| w512b6 | 0.5905 | 0.5718 | 0.533 | 0.51 → 0.64 |''',
 verdict='''value_q 0.5 kept: better value CE at every size and much stronger value-only play (0.61–0.64 vs ~0.5). Size alone gave no gain (bigger overfits the value) but was adopted together with value_q for c2c (w256b6). mix 0 rejected again (0.41–0.43 at equal time).''',
 next='''c2c = w256b6 + value_q 0.5 (`2026-12-03-wingspan-c2-ladder-runs`). value_q was dropped in c4a together with the target change (`2026-12-05-wingspan-c4a-margin-target-run`); the retrospective lists re-adding it in margin space as open. The retrospective calls this offline sweep "the cheapest A/B we have".''',
 sources='''- ''' + EXPLOG + ''': `c2-size-w256b6`, `c2-value-q50`, `c2-mix0-eqtime`. Certain.
- `wingspan/data.nosync/experiments/{c2-size,c2-size-q50}/`; memory `xbridge-external-ai.md` (2026-12-03 15:22).''',
))

# ---------------------------------------------------------------- c2 window
R.append(dict(
 slug='wingspan-c2-window', date='2026-12-03', title='Training window: newest 20k / 40k games vs all of c2c\'s history',
 kind='test', status='done', started='2026-12-03 ~17:00', ended='2026-12-03 17:43', asked_by='user', recorded=REC,
 related=['2026-12-03-wingspan-c2-ladder-runs'],
 question='''One of the two changes the user approved for c2d ("try both of those then", 2026-12-03 17:01): does training on all of c2c's history beat the newest 40k games?''',
 setup='''- `data.nosync/experiments/c2-window/run.sh` (copied to `code/`): w256b6, value_q 0.5, from scratch, 30k steps on c2c g0000–g0012, window_games 20000 / 40000 / 1000000 (all, 5.58M records); held-out value CE on g0013; arena vs c2c gen 14 (mix 0.5, 200 sims, 200 games).''',
 rule='none written down; keep the all-history window if not worse.',
 results_md=entry_block(['c2-window-all']) + '\n\n`results/run.log` and `results/ref.txt` hold the raw output.',
 verdict='''Kept: all-history gave a slightly lower value CE (0.5440 vs 0.5454 for 40k, 0.5511 for 20k); arena results 0.48 / 0.48 / 0.51 ± 0.07, all within noise. Nets trained from scratch matched the warm-started gen 14.''',
 next='''Used in c2d (window all, 12k games). It did not break the plateau.''',
 sources='''- ''' + EXPLOG + ''': `c2-window-all`; `wingspan/data.nosync/experiments/c2-window/`. Certain.''',
 code=[(X + '/c2-window/run.sh', 'c2-window_run.sh', 'the window test driver')],
 results=[X + '/c2-window/run.log', X + '/c2-window/ref.txt'],
))

# ---------------------------------------------------------------- v2-core-c2c
R.append(dict(
 slug='wingspan-v2-core-c2c-run', date='2026-12-03', title='v2-core-c2c: a 4-player core net branched from the 2-player c2c gen 14',
 kind='run', status='stopped', started='2026-12-03 18:01', ended='2026-12-04 ~08:00 (during gen 27)', asked_by='user', recorded=REC,
 related=['2026-12-03-wingspan-v2a-run', '2026-12-03-wingspan-c2-ladder-runs', '2026-12-03-wingspan-bird-ratings-composite'],
 question='''The user wanted bird ratings for core: "I'd like them to be run on core. Do we have a workable 4-player core net? If not can we get one" (2026-12-03 17:56 local), "Yeah try branching" (18:00). The check first: does c2c (2p core) already play 4p core better than v2a?''',
 setup='''- Check: 4p core arena vs `mcts:200:rollout`, 100 games each (`data.nosync/arena/core4/`): c2c gen 14 and v2a gen 16, both mix 0.5.
- Run: `tools/branch_run.sh` from c2c@14 with `players=4 games=3000 sprt_p0=0.25 sprt_p1=0.29`; c2c's 2-player replay not carried over; no bench data, no panel (`runs/v2-core-c2c/BRANCH.json`, `config.json`). Commit `acda9ca` records the run.''',
 rule='SPRT gate 0.25 vs 0.29 against the best net; anchor vs rollout. No stop rule.',
 results_md='''Pre-check (4p core, vs rollout, 100 games):

| net | win share ± 95% | points vs rollout |
|---|---|---|
| c2c gen 14 (2p-trained) | 0.645 ± 0.077 | +7.97 ± 1.09 |
| v2a gen 16 (4p all sets) | 0.445 ± 0.087 | +3.66 ± 1.93 |

Run (gens 1–14 are c2c's own, inherited):

''' + ladder_table('v2-core-c2c', 15),
 verdict='''A 2p-core net was the better start for 4p core. The run improved vs rollout to 0.875–0.895 win share (gen 20–25), best gen 25, but had no outside 4p yardstick. Its gen-25 policy later served as the weak reference opponent for ppo4's evals.''',
 next='''Stopped 2026-12-04 during gen 27 (`RUNS.md`). Core bird ratings from gen 25, 10,000 games (`2026-12-03-wingspan-bird-ratings-composite`). c2c gen 25's policy seeded `2026-12-06-wingspan-birdvalue-pilot` and was ppo4's eval baseline (`2026-12-06-wingspan-ppo4-run`). Self-play replay deleted 2026-12-04.''',
 sources='''- `wingspan/data.nosync/runs/v2-core-c2c/`, `wingspan/data.nosync/arena/core4/*.summary.json` (certain); `wingspan/RUNS.md`.
- ''' + TX_MAIN + ''' (2026-12-03 17:56, 18:00 local).''',
 results=[(D + '/arena/core4/c2c.summary.json', 'core4_c2c.summary.json'), (D + '/arena/core4/v2a.summary.json', 'core4_v2a.summary.json'), (D + '/runs/v2-core-c2c/BRANCH.json', 'BRANCH.json')],
))

# ---------------------------------------------------------------- tuck diag
R.append(dict(
 slug='wingspan-c2d-tuck-diagnosis', date='2026-12-04', title='Where c2d loses its 19 points to their net: score breakdown and shadow agreement (tucked cards)',
 kind='analysis', status='done', started='2026-12-04 ~07:45', ended='2026-12-04 08:57', asked_by='user', recorded=REC,
 related=['2026-12-03-wingspan-c2-ladder-runs', '2026-12-04-wingspan-c3a-xp-playout-run', '2026-12-04-wingspan-rut-origin'],
 question='''c2d sat at −19 for 20+ generations. Where do the points go? The user: "Yes, diagnose" (2026-12-04 08:44 local), "also look into how often each net upgrades actions." (08:51), "report when the diagnostics come back, maybe in an artifact."''',
 setup='''- `xarena --shadow` (their net's choice logged at each of our decisions) plus final boards, c2d gen 29, 800 games (`data.nosync/experiments/c2-tuck-diag/gen29*`, `shadow29*`).
- Report: artifact https://claude.ai/artifact/7nBokeXpovmKABrfNeuiQ8 (local copy `c2-tuck-diag/report/index.html`, copied to `results/report.html`).''',
 rule='none set (diagnosis).',
 results_md=entry_block(['c2-diag-tuck']),
 verdict='''Tucked cards account for 8.6 of the 19.2-point gap. We play 0.33 tuck birds per game vs their 1.16, agree with them on only 31% of their tuck-bird plays (57% otherwise), and pay food→egg upgrades 77% of the time vs 36%. The greedy3 playout (max printed points, eggs first) was blamed, and the user agreed. That guess turned out wrong (`2026-12-04-wingspan-rut-origin`): a score category is a pointer, not a cause.''',
 next='''Led directly to c3a (weakened greedy playout, `2026-12-04-wingspan-c3a-xp-playout-run`). The retrospective: "the tuck gap led straight to a culprit… the rut-origin test took under an hour; the run it would have prevented took most of a day."''',
 sources='''- ''' + EXPLOG + ''': `c2-diag-tuck`; `wingspan/data.nosync/experiments/c2-tuck-diag/`. Certain.
- ''' + TX_C + ''' (2026-12-04 08:44–08:52 local); memory `xbridge-external-ai.md`.''',
 results=[(X + '/c2-tuck-diag/report/index.html', 'report.html'), (X + '/c2-tuck-diag/gen29.summary.json', 'gen29.summary.json'), (X + '/c2-tuck-diag/shadow29.summary.json', 'shadow29.summary.json')],
))

# ---------------------------------------------------------------- c3a
R.append(dict(
 slug='wingspan-c3a-xp-playout-run', date='2026-12-04', title='c3a: from scratch with an exploratory (weakened) greedy playout, xp=0.3',
 kind='run', status='stopped', started='2026-12-04 09:03', ended='2026-12-04 16:19 (paused after gen 13)', asked_by='user', recorded=REC,
 related=['2026-12-04-wingspan-c2d-tuck-diagnosis', '2026-12-04-wingspan-rut-origin', '2026-12-04-wingspan-c3-exploration-runs'],
 question='''If greedy3 playouts cause the tuck blind spot, does an exploratory early playout (uniform bird choice and ε 0.3 in rounds 1–2, `xp=0.3`) move a fresh run off c2d's style and close the tuck gap?''',
 setup='''- Engine option `Playout::Greedy3X` (`xp=E,xpr=R`), `xarena --shadow`; committed later in `f6ebb53`/`0858d41`.
- c3a (`runs/c3a/config.json`): c2d settings (w256b6, value_q 0.5, 12k games, window all, 4,000 steps, 6,000 bootstrap) from scratch, `net_opts …,xp=0.3`.
- Sanity check on c2d gen 29 with and without xp (`data.nosync/experiments/c2-xplayout/`): arena 200 games, xarena 100 games.
- Style check `c3a-same-rut`: `data.nosync/experiments/c3a-rut/rut.py` (copied to `code/`) on xarena --shadow logs, seed 23, 200 games.''',
 rule='Track xarena margin and tucked points per gen; for style, the bird-choice cosine between c3a and c2d must fall well below the noise floor (0.963) to count as a different style.',
 results_md=ladder_table('c3a') + '''

''' + entry_block(['c3a-xp-playout', 'c3a-same-rut']) + '''

Sanity (`c2-xplayout`): c2d gen 29 with xp vs without, 2p arena: −0.41 ± 1.06 points (200 games); vs their net −13.3 ± 2.8 with xp (100 games; −14.7 without on the same seeds).''',
 verdict='''Same rut. c3a reached the best margin of any MCTS run (gen 6 −16.5, rejected by the gate; accepted gens about −17.4), not a different strategy: style cosine to c2d 0.952 (noise 0.963), both food-heavy, both upgrading grass food→egg 73–77% of the time vs their 34–36%.''',
 next='''Paused 2026-12-04 16:19 (user: "Yes, pause c3a"). The cause was tested next (`2026-12-04-wingspan-rut-origin`), and c3b–c3e were branched from c3a's config (`2026-12-04-wingspan-c3-exploration-runs`). c3a gen 13 was the subject of the deep-search probe and the plans test. Replay deleted 2026-12-05.''',
 sources='''- `wingspan/data.nosync/runs/c3a/` (certain); ''' + EXPLOG + ''' (`c3a-xp-playout`, `c3a-same-rut`); `data.nosync/experiments/{c2-xplayout,c3a-rut}/`.
- ''' + TX_C + ''' (2026-12-04 16:19 local); memory `xbridge-external-ai.md`.''',
 code=[(X + '/c3a-rut/rut.py', 'rut.py', 'style-profile script used for c3a-same-rut and c3a-rut-origin')],
 results=[(X + '/c3a-rut/profile.txt', 'rut_profile.txt'), (X + '/c2-xplayout/arena-xp03.summary.json', 'arena-xp03.summary.json'), (X + '/c2-xplayout/xarena-xp03.summary.json', 'xarena-xp03.summary.json')],
))

# ---------------------------------------------------------------- rut origin
R.append(dict(
 slug='wingspan-rut-origin', date='2026-12-04', title='Rut origin: is the food-heavy style put there by the greedy3 playout or by the bootstrap?',
 kind='analysis', status='done', started='2026-12-04 ~15:00', ended='2026-12-04 16:46', asked_by='user', recorded=REC,
 related=['2026-12-04-wingspan-c3a-xp-playout-run', '2026-12-04-wingspan-c3-exploration-runs', '2026-12-01-wingspan-i4-greedy3-playouts'],
 question='''c3a fell into c2d's rut despite the weaker greedy playout. Are the habits created by the greedy3 playout at all? The user approved the decisive arm: "Yes, test mix=0" (2026-12-04 16:02 local). A follow-up asked whether sampling moves all game (c3b) already changes gen 1.''',
 setup='''- `xarena --shadow`, seed 23, 200 games each: `mcts:200:rollout` (the bootstrap agent), c3a gen 1 at mix 0, gen 11 at mix 0 and at mix 0.5; profiled with `rut.py` (copied in `2026-12-04-wingspan-c3a-xp-playout-run/code/`). Profiles in `data.nosync/experiments/c3a-rut/profile-*.txt`.
- c3b-gen1-style: c3a gen 1 vs c3b gen 1, same shadow setup (`data.nosync/experiments/c3b-style/g01.txt`).''',
 rule='''Logged threshold: the hypothesis "greedy3 causes the style" holds only if the habits are absent before greedy3 touches training.''',
 results_md=entry_block(['c3a-rut-origin', 'c3b-gen1-style']),
 verdict='''Rejected: the habits predate greedy3. The random-rollout bootstrap already plays the style (food 28–30% of turns per round vs their 11–16%, grass upgrade 68% vs 34%, 9.7 brown powers per game vs 27.7), gen 1 (which never saw greedy) the same; training improved bird choice but kept the habits. The style is seeded by the bootstrap and reinforced in self-play. Whole-game sampling did not change gen 1 either.''',
 next='''Motivated c3d (uniform bootstrap) and the exploration bundle in `2026-12-04-wingspan-c3-exploration-runs`. Retrospective lesson: profile the bootstrap agent's and gen 1's style at the start of every run.''',
 sources='''- ''' + EXPLOG + ''': `c3a-rut-origin`, `c3b-gen1-style`; `wingspan/data.nosync/experiments/{c3a-rut,c3b-style}/`. Certain.
- ''' + TX_C + ''' (2026-12-04 16:02 local).''',
 results=[(X + '/c3a-rut/profile-origin.txt', 'profile-origin.txt'), (X + '/c3a-rut/profile-mix0.txt', 'profile-mix0.txt'), (X + '/c3b-style/g01.txt', 'c3b-style-g01.txt')],
))
