from wlib import *

X = D + '/experiments'
EXPLOG = '`wingspan/data.nosync/experiments/log.jsonl` (the Wingspan experiment log, written by `tools/explog.py`)'
TX_MAIN = 'session transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/f60224c7-81bb-4732-b400-e4a84e212a60.jsonl`'
TX_C = 'session transcripts `70fd10a3-2358-434a-988c-466f8bf991fc.jsonl` / `ff16b729-a7fe-44b1-8966-4bea9309076d.jsonl` (the 2-player campaign session, mirrored)'
REC = 'reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)'

R = []

# ---------------------------------------------------------------- proof run
R.append(dict(
 slug='wingspan-proof-run', date='2026-11-30', title='Proof run: first end-to-end self-play ladder on the new Rust engine',
 kind='pilot', status='done', started='2026-11-30', ended='2026-11-30', asked_by='user', recorded=REC,
 related=['2026-12-01-wingspan-all4-run'],
 question='''Does the whole AlphaZero-style loop (rollout-MCTS bootstrap → train → export → gated arena) work on the new Rust Wingspan engine, and does a net improve over the rollout teacher at all? Asked as part of the user's request to rewrite Wingspan in Rust "compatible with whatever we used to train the tzgolkin monte carlo ai, as that's the eventual goal" (2026-11-30 evening).''',
 setup='''- Code: `wingspan/tools/ladder.py`, `tools/train_forever.py`, `train/train.py` (added in `19233ea`, 2026-11-30).
- Command: `ladder.py init --run proof --bootstrap-games 3000 --games 1000 --steps 1500 --arena-blocks 30 --anchor-blocks 20`, then `train_forever.py --run proof --max-gens 2`; after gen 2 the training defaults were changed (regularisation, `mix` 0.5) and it continued to gen 4 with `gate_margin -0.05`.
- 4 players, core, 200 sims. Anchor: `mcts:200:rollout`.
- A separate durability check: SIGINT to the supervisor mid self-play, then resume.''',
 rule='none set (a pipeline pilot).',
 results_md='''From `wingspan/TRAINING.md` §6:

| gen | trained on | val policy / value CE (uniform 1.386) | vs best | vs rollout anchor |
|---|---|---|---|---|
| 1 | 3,000 rollout games | 1.122 / 1.292 | rejected (win 0.075, mix 0.25) | centred −12.5 |
| 2 | 4,000 | 1.129 / 1.303 | rejected (0.133) | centred −14.3 |
| 3 | 5,000, new regularisation, mix 0.5 | 1.132 / 1.183 | accepted (0.319 ± 0.090 vs rollout) | centred −1.6 ± 1.7 |
| 4 | 6,000 incl. 1,000 net self-play | 1.104 / 1.155 | accepted (0.229 ± 0.069 vs gen 3) | win 0.231, centred −3.3 ± 3.4 |

- `mcts:200:gen4` with no rollout blend vs `mcts:200:rollout`: win 0.01, centred −17.5: the value head alone was worse than one random playout.
- The value head memorised: held-out value loss best after 100–450 steps, then rose while train loss fell to ~0.5. Regularisers moved held-out value loss 1.094 → 1.042.
- Durability: SIGINT at 149/400 self-play games; in-flight games flushed (180/400), clean exit, resume played only the missing 220.
- Rust/PyTorch parity ~3e-7 on every exported net.''',
 verdict='''The loop works end to end and survives interrupts, but the early nets only live on the rollout blend (`mix`). That set the defaults used next: 6,000-game bootstrap, `mix` 0.5, gating against rollout MCTS.''',
 next='''Led to the first long run, `2026-12-01-wingspan-all4-run`. The value-head memorisation seen here became the main thread of the 2026-12-01 improvement plan.''',
 sources='''- `wingspan/TRAINING.md` §6 "The proof run (2026-11-30)" (committed). Certain for the numbers above.
- The proof run's folder no longer exists; nothing else to check against. Dates come from TRAINING.md.''',
))

# ---------------------------------------------------------------- all4
R.append(dict(
 slug='wingspan-all4-run', date='2026-12-01', title='all4: first long run, 4 players with every card set (stopped after gen 2 regressed)',
 kind='run', status='stopped', started='2026-12-01 ~02:00 (overnight; exact time unknown)', ended='2026-12-01 ~08:30', asked_by='user', recorded=REC,
 related=['2026-11-30-wingspan-proof-run', '2026-12-01-wingspan-frozen-bench-data'],
 question='''First real training run: can the ladder learn 4-player Wingspan with every expansion and promo pack? The user's instruction that night: "if the training run stops, just keep training, you know. just keep it going." (2026-11-30 21:51 local).''',
 setup='''- Code: `tools/ladder.py`, `tools/train_forever.py`, `tools/watchdog.sh` (`6d314df`), engine and encoder v6 as of 2026-12-01.
- Run `all4`: 4 players, `--sets all` (core, European, Oceania, Asia, Americas, 6 promo packs), 200 sims; bootstrap 4,000 rollout-MCTS games, then 3,000 games per generation, train, gate vs best and vs a fixed `mcts:200:rollout` anchor (from `wingspan/MORNING.md`).
- Window ~700k records (~2,200 games); gate passes at win share ≥ 0.25.''',
 rule='none set.',
 results_md='''- Gen 2 regressed. The raw-policy panel (policy vs 3 random players) fell from 0.556 to 0.406 (`IMPROVEMENT-PLAN.md`, Panel (b)).
- Code review afterwards confirmed three bugs (`IMPROVEMENT-PLAN.md`, transcript 2026-12-01 08:48 local):
  1. card dropout without 1/(1−p) rescale (`train.py:78-81`), so at inference the net saw ~2× the card signal it trained on;
  2. the window (~2,200 games) was shorter than one generation (3,000 games), so gen 2 never saw the rollout games;
  3. the gate let regressions drift in: it needed only 0.25 win share, and training continued from rejected nets.
- The run and its data (8.5 GB) were deleted at the user's request. No per-generation numbers survive.''',
 verdict='''A regression caused by pipeline bugs, not by the idea. It showed that nothing could be attributed: no frozen data, no fixed panel, no log of what changed.''',
 next='''The user's response: "stop the current run and clear anything related to it ... think about ideas to improve its quality" (2026-12-01 08:32) and "make sure to set things up in a way such that we can tell what gave which improvement" (08:39). That became `wingspan/IMPROVEMENT-PLAN.md` (attribution-first: default-off flags, frozen benchmark data, explog) and the Tier 0–2 experiments from 2026-12-01 on.''',
 sources='''- `wingspan/MORNING.md` (run description), `wingspan/IMPROVEMENT-PLAN.md` (facts, panel numbers, bugs).
- ''' + TX_MAIN + ''' (2026-12-01; user messages at 07:50 "did gen2 go backwards?…" and 08:32; the assistant's 08:48 summary).
- Memory note `wingspan-training-improvement.md`.
- Confidence: the bugs and the panel drop are documented. The start time and the per-generation numbers are lost (the run folder was deleted).''',
))

# ---------------------------------------------------------------- pipeline check
R.append(dict(
 slug='wingspan-allsets-pipeline-check', date='2026-12-01', title='All-set crash hunt and pipeline check before training (smoke runs, determinized fuzz)',
 kind='test', status='done', started='2026-12-01', ended='2026-12-01', asked_by='agent', recorded=REC,
 related=['2026-12-01-wingspan-all4-run'],
 question='''Before a run with every set: do self-play, determinized search, export and Rust/PyTorch parity work for all expansions and the six promo packs? Self-play had been hitting decisions with no legal step ("cannot sample empty range") in ~5% of all-set games.''',
 setup='''- `mcts:30:rollout` self-play on `--sets all` (encoder v6) at 2–5 players, `mcts:100:rollout` at 4p, determinized fuzz (`src/bin/fuzz.rs`, `--det 10`). Smoke runs per expansion (Americas encoder v5, Asia v3, core+european+oceania v2).
- Code: the engine and `examples/`/`src/bin/fuzz.rs` of 2026-12-01; exact commit unknown (the crash fixes landed in the engine commits of that day).''',
 rule='none set: any failure gets fixed before the run.',
 results_md='''From `wingspan/TRAINING.md` §5:
- Bugs found: Bonelli's Eagle family paying [rodent] with cards ignored Rock Ptarmigan's tokens; a free (game-end, drawn) Southern Cassowary checked a normal play's food cost. The determinized fuzz also found Mountain Quail's refill ordered after its egg choice, and Magenta Petrel's pending card leaking to (and lost by) other seats' determinizations.
- After the fixes: 13,200 all-set self-play games, no failure (`mcts:30:rollout`: 8,000 at 4p and 1,500 each at 2p/3p/5p; `mcts:100:rollout`: 700 at 4p). Determinized fuzz: 4,500 games, ~874,000 playouts, nothing found.
- Export and Rust/PyTorch parity: 2.3e-7 / 3.1e-7. A two-generation ladder loop ran end to end with every set.
- Throughput: `mcts:30:rollout` ~8,650 games/h on 4 threads (593 decisions/game).''',
 verdict='''Passed after the fixes; the all-set pipeline was considered sound.''',
 next='''Cleared the way for `all4`. The engine itself is not this record's subject; see `wingspan/STATUS.md` for engine reviews.''',
 sources='''- `wingspan/TRAINING.md` §5 (committed). The numbers are certain. Which commits hold the individual fixes was not traced.''',
))

# ---------------------------------------------------------------- heuristics
heur = [k for k in E if k.startswith('T0-heur-')]
R.append(dict(
 slug='wingspan-heuristic-baselines', date='2026-12-01', title='Heuristic bots greedy / greedy2 / greedy3: score tables and the greedy2 stall',
 kind='arena', status='done', started='2026-12-01 09:17', ended='2026-12-01 09:35', asked_by='user', recorded=REC,
 related=['2026-12-01-wingspan-i4-greedy3-playouts'],
 question='''How many points do simple heuristic players score, and which is the best candidate for heuristic playouts (plan item I4)? The user asked "what is the average score of just the heuristics?" (2026-12-01 07:50 local), then, about pure greedy2 scoring below its ε-noisy version: "Confirm how it gets stuck. Then yeah we can run that" (09:31).''',
 setup='''- Code: `src/agent.rs` heuristics (`greedy`, `greedy2` food-aware, `greedy3` = greedy2 with the egg-cost stall fixed; `:p` = ε-random with probability p); `src/bin/arena.rs`; `src/bin/heurdiag.rs` for the stall. Commits ''' + commits(heur + ['T0-diag-greedy2-stall']) + '''.
- 4 players, all sets, seed 11, 1,000 blocks (4,000 games) per table. One candidate seat vs three baseline seats, or a self-table.
- Stall diagnosis: `heurdiag --agent greedy2`, 2,000 games.''',
 rule='none set (measurements).',
 results_md=heur_table(heur) + '''

Stall diagnosis:

''' + entry_block(['T0-diag-greedy2-stall']),
 verdict='''greedy < greedy2 < greedy3. Pure greedy2 stalled: 25% of its turns gained food for a bird it could pay for but had no eggs to place. greedy3 fixed that (1.2% of turns) and scores ~73 points in a self-table vs random's ~50. greedy3 became the heuristic for playout tests. The user agreed with food-aware biasing ("food-aware seems fine…", 08:24).''',
 next='''greedy3 playouts tested in `2026-12-01-wingspan-i4-greedy3-playouts`.''',
 sources='''- ''' + EXPLOG + ''': entries `T0-heur-*`, `T0-diag-greedy2-stall`. Certain.
- ''' + TX_MAIN + ''' (user messages 2026-12-01 07:50, 08:24, 09:31 local).''',
))

# ---------------------------------------------------------------- T0 diagnostics
R.append(dict(
 slug='wingspan-t0-diagnostics', date='2026-12-01', title='Tier 0 diagnostics: CARD_CAP truncation and opponent-node prior mass (F6)',
 kind='probe', status='done', started='2026-12-01 10:00', ended='2026-12-01 10:25', asked_by='agent', recorded=REC,
 related=['2026-12-01-wingspan-search-options'],
 question='''Two plan claims, checked before building on them: (1) does the encoder's CARD_CAP=384 truncate card sections in 4-player all-set games? (2) under per-simulation determinization, does the prior mass at opponent nodes exceed 1 (plan item F6)?''',
 setup='''- (1) `calib cardcap` (`src/bin/calib.rs`, `137239b`): 400 games, greedy3 and `mcts:16:rollout`, 200 each.
- (2) `tests/search_options.rs` (`d035d77`/`9fe6ec8`), 4p all sets, default search.''',
 rule='(1) act only if any decision is truncated; (2) if confirmed, put a fix behind `f6=1` and test it in Tier 2.',
 results_md=entry_block(['T0-cardcap', 'T0-diag-f6-prior-mass']),
 verdict='''(1) No truncation: max 188 of 384 rows; no action needed. (2) Confirmed and larger than assumed (max mass 8.67). The fix went behind `f6=1`; in Tier 2 it was inconclusive (`T2-options-f6`, utility 0.244 ± 0.022 vs 0.25 even).''',
 next='''F6 result: see `2026-12-01-wingspan-search-options`.''',
 sources='''- ''' + EXPLOG + ''': `T0-cardcap`, `T0-diag-f6-prior-mass`. Certain.''',
))

# ---------------------------------------------------------------- bench data
R.append(dict(
 slug='wingspan-frozen-bench-data', date='2026-12-01', title='Frozen benchmark data d_roll_v1 and d_g3_v1 (attribution-first plan)',
 kind='run', status='done', started='2026-12-01 ~09:40', ended='2026-12-02 15:49', asked_by='user', recorded=REC,
 related=['2026-12-01-wingspan-all4-run', '2026-12-01-wingspan-tier1-f1-dropout-rescale', '2026-12-02-wingspan-n2-teacher-reservoir'],
 question='''The user required that "we can tell what gave which improvement" (2026-12-01 08:39). The plan's answer was a fixed data set: every training change gets trained and tested on the same frozen games, with seeds paired across arms, before any loop run. A second set of games from the greedy3-playout teacher fed the N2 teacher test.''',
 setup='''- Code: `tools/make_bench.sh` (`733a790`), `selfplay` binary at commit `6d314df` (d_roll_v1) and `b9395ab` (d_g3_v1).
- `d_roll_v1`: `mcts:200:rollout`, 4p, all sets, full_prob 0.25, 20,000 train games (seed 101) + 2,000 test games (seed 202).
- `d_g3_v1`: `mcts:200:rollout,greedy3=0`, same settings, 10,000 train games, no test split.
- Plan and statistics: `wingspan/IMPROVEMENT-PLAN.md` §2 (frozen data, panel, noise and power table, pre-registered thresholds, explog).''',
 rule='none (data generation). The plan set the rules the data would be used under (Tier 1: 3 paired seeds, same sign, mean beyond a pre-stated δ, panel not regressed).',
 results_md='''| set | games | records | rate | wall | size | finished |
|---|---|---|---|---|---|---|
| d_roll_v1 | 20,000 + 2,000 test | 3,173,266 (train) | 4,575 games/h | 15,737 s | 13 GB | 2026-12-01 14:02 |
| d_g3_v1 | 10,000 | 1,568,561 | 2,879 games/h | 12,506 s | 5.8 GB | 2026-12-02 15:49 |

Manifests (`manifest.json`) record the agent, seeds, commit and selfplay binary sha256. Data stays in `wingspan/data.nosync/bench/`.''',
 verdict='''Done; these sets were the yardstick for Tier 1 and the night N1/N2/N5 tests, and `d_roll_v1/train` was v2a's reservoir. In hindsight (`wingspan/RETROSPECTIVE.md`), everything measured on them was about beating a weak opponent (rollout MCTS), in the hardest configuration (4p, all sets).''',
 next='''The per-set benches planned for v2-ceo / v2-core (`d_roll_ceo_v1`, `d_roll_core_v1`, `RUNS.md`) were never made.''',
 sources='''- `wingspan/data.nosync/bench/{d_roll_v1,d_g3_v1}/manifest.json` and `make.log` tails (certain).
- `wingspan/IMPROVEMENT-PLAN.md`, `wingspan/RUNBOOK.md`; ''' + TX_MAIN + ''' (2026-12-01 08:39 quote).''',
 results=[(D + '/bench/d_roll_v1/manifest.json', 'd_roll_v1.manifest.json'), (D + '/bench/d_g3_v1/manifest.json', 'd_g3_v1.manifest.json')],
))

# ---------------------------------------------------------------- I4 greedy3 playouts
i4 = ['I4-playout-g3-eqsims', 'I4-playout-g3-eqtime', 'I4-playout-g3e10-eqsims']
t2x = ['T2x-playout-mix0.5-greedy3-eqsims', 'T2x-playout-mix0.5-greedy3-eqsims-confirm1047', 'T2x-playout-mix0.5-greedy3-eqtime', 'T2x-playout-mix0.5-greedy3-eqtime-confirm1047', 'N3-anchor-ref', 'N3-anchor-ref-confirm1047']
R.append(dict(
 slug='wingspan-i4-greedy3-playouts', date='2026-12-01', title='I4: greedy3 heuristic playouts in rollout search and in net search',
 kind='arena', status='done', started='2026-12-01 13:30', ended='2026-12-02 16:40', asked_by='user', recorded=REC,
 related=['2026-12-01-wingspan-heuristic-baselines', '2026-12-01-wingspan-leaf-mix', '2026-12-04-wingspan-c2d-tuck-diagnosis', '2026-12-04-wingspan-rut-origin'],
 question='''Random playouts average ~50 points, so rollout values come from absurd games. Do greedy3 playouts (a) predict outcomes better, (b) make rollout MCTS stronger, at equal sims and equal time, and (c) still help once the net's value is blended in at `mix` 0.5? (plan item I4; the user said "Then yeah we can run that", 2026-12-01 09:31.)''',
 setup='''- Calibration: `calib playout` (`src/bin/calib.rs`), 500 positions from greedy3:0.1 games, 64 playouts per policy, 4p all sets, seed 7. Timing: `calib time`, 300 states, single thread.
- Arenas: `tools/queue_i4.sh` (`a4b6b08`) → `tools/arena_exp.py` (`55e2def`), 200 blocks = 800 games, 4p all sets, seed 41; utility = 0.7·win + 0.3·softmax(score/8); even = 0.25.
- Net search: `tools/queue_extra.py` (`ecc5a92`) arenas with the Tier-1 reference net, seed 43, confirmation on seed 1047. N3: the reference net search vs the strongest rollout agent (`queue_night.py`, `f4aae22`).
- Re-timing on the speed build (user: "Yes, re-time it", 2026-12-02 16:35): `data.nosync/experiments/retime/run.sh` (copied to `code/`).
- Commits logged: ''' + commits(i4 + t2x) + '.',
 rule='''Pre-registered in each entry: keep if utility > 0 by its CI (i.e. above 0.25 even); confirmation rule: "keep iff the first seed keeps and the confirmation's utility mean > 0.25".''',
 results_md='''### Calibration (`data.nosync/experiments/i4/playout.txt`)

| policy | utility bias | utility RMSE | corr | score bias | score RMSE | score corr | ms/playout |
|---|---|---|---|---|---|---|---|
| random | −0.0058 | 0.2942 | 0.614 | −9.62 | 13.48 | 0.568 | 0.254 |
| greedy | −0.0092 | 0.3046 | 0.580 | −7.61 | 12.16 | 0.597 | 0.294 |
| greedy2:0.25 | −0.0110 | 0.2937 | 0.616 | −3.36 | 8.24 | 0.715 | 0.513 |
| greedy3 | −0.0117 | 0.2829 | 0.652 | +1.26 | 6.84 | 0.776 | 0.419 |
| greedy3:0.1 | −0.0093 | 0.2847 | 0.646 | +0.04 | 6.76 | 0.773 | 0.417 |

Caveat (logged): realised outcomes are the greedy3:0.1 continuation, so bias is relative to that player. Timing: greedy3 rollout search costs 1.75× per sim (equal time = 113 sims vs 200).

### Rollout search with greedy3 playouts

''' + arena_table(i4) + '''

### Net search (reference net, mix 0.5) with greedy3 playouts, and vs the strongest rollout agent

''' + arena_table(t2x) + '''

Re-timing on the speed build (`retime/time.txt`): with the net at mix 0.5, greedy3 playouts cost only ~10% (equal-time sims 182 vs 200), not 1.75×.''',
 verdict='''Keep. greedy3 playouts were the biggest single search gain of the pre-run tiers: rollout search +0.48 utility at equal sims, still positive at equal time; inside net search +0.43/+0.44 at equal sims and +0.31/+0.32 at equal time on both seeds. `greedy3=0` went into every later run's `net_opts`. Hindsight: in `2026-12-04-wingspan-c2d-tuck-diagnosis` greedy3 was suspected of the tuck blind spot, but `2026-12-04-wingspan-rut-origin` showed the habits predate it.''',
 next='''Default in v2a, c2*, c3*, c4a (`net_opts greedy3=0`). The weakened variant `xp=0.3` was tried in c3a (`2026-12-04-wingspan-c3a-xp-playout-run`).''',
 sources='''- ''' + EXPLOG + ''': `I4-T0-playout-calibration`, `I4-playout-*`, `T2x-playout-*`, `N3-anchor-ref*`. Certain.
- `wingspan/data.nosync/experiments/{i4,retime,tier2x,night}/`; ''' + TX_MAIN + ''' (2026-12-01 09:31, 2026-12-02 16:35).''',
 code=[(X + '/retime/run.sh', 'retime_run.sh', 'the re-timing job, data.nosync/experiments/retime')],
 results=[X + '/i4/playout.txt', X + '/i4/time.txt', (X + '/retime/time.txt', 'retime_time.txt')],
))

# ---------------------------------------------------------------- Tier 1: F1
f1 = ['F1-dropout:base', 'F1-dropout:rescale', 'F1-dropout:random']
f1a = ['T1-F1-dropout-search-rescale', 'T2-valueside-mix0.25-F1-dropout-rescale', 'T2-valueside-mix0.25-F1-dropout-rescale-confirm1047']
R.append(dict(
 slug='wingspan-tier1-f1-dropout-rescale', date='2026-12-01', title='Tier 1 F1: rescale card-dropout survivors (train/inference mismatch)',
 kind='test', status='done', started='2026-12-01 ~14:30', ended='2026-12-02 02:59', asked_by='user', recorded=REC,
 related=['2026-12-01-wingspan-all4-run', '2026-12-01-wingspan-frozen-bench-data', '2026-12-01-wingspan-tier1-loo-reference'],
 question='''all4's trainer masked 50% of card rows with no 1/(1−p) rescale, so at inference the net saw ~2× the card signal. Does rescaling (or random-rate dropout) lower test value cross-entropy, and does the net then play better under search? Top item of `IMPROVEMENT-PLAN.md`.''',
 setup='''- Code: `train/train.py --drop-mode {old,rescale,random}`, `tools/ab_train.py` (`8e87bf7`, `995947c`), queued by `tools/queue_tier1.py` (`09d21d3`/`e5832d3`); search checks `tools/queue_tier2.py` (`decc0c7`). Logged commits ''' + commits(f1 + f1a) + '''.
- Data: `d_roll_v1` train, test on `d_roll_v1/test` (2,000 games). 3,000 steps, paired seeds 1/2/3 (same init and batch order across arms).
- Search check: `mcts:200:NET,mix=0.5` (and mix 0.25 "value side") vs the same with the baseline net, 200 blocks, 4p all sets.''',
 rule='''Tier 1 (pre-registered): keep if all 3 paired differences share a sign, the mean beats δ = −0.01 nats of value CE, and panel (b) (raw policy vs random) does not regress. A Tier-1 keeper must also win a Tier-2 arena with its net (utility > 0.25 by its CI, then the seed-1047 confirmation).''',
 results_md=tier1_table(f1) + '''

References: uniform 1.386; score-only logistic value CE 1.1815. Rescaling also lowered value CE on the low-overlap test subset (−0.037 ± 0.014). Full table: `results/F1-dropout.summary.md`.

Search checks:

''' + arena_table(f1a),
 verdict='''Keep. Rescale lowered test value CE by 0.034 on all three seeds and won every search arena (utility 0.30–0.31 vs 0.25 even). Random-rate dropout did not reach δ. Rescale's raw-policy panel was slightly lower than base (0.614 ± 0.029 vs 0.630 ± 0.029, inside the CI), so it passed the no-regression check. The base arm's value CE (1.143) was barely below the score-only model (1.18): the value head knew little beyond the current score.''',
 next='''`drop_mode rescale` became the default for every later run. Leave-one-out in `2026-12-01-wingspan-tier1-loo-reference`.''',
 sources='''- ''' + EXPLOG + ''': `F1-dropout:*`, `T1-F1-dropout-search-rescale`, `T2-valueside-mix0.25-F1-*`. Certain.
- `wingspan/data.nosync/experiments/tier1/F1-dropout/summary.md`; `wingspan/IMPROVEMENT-PLAN.md`.''',
 results=[(X + '/tier1/F1-dropout/summary.md', 'F1-dropout.summary.md')],
))

# ---------------------------------------------------------------- Tier 1: V1
v1 = ['V1c-early-stop:base', 'V1c-early-stop:nofloor', 'V1c-early-stop:perhead', 'V1a-value-per-game:base', 'V1a-value-per-game:pergame', 'V1a-value-per-game:k16']
R.append(dict(
 slug='wingspan-tier1-value-overfit', date='2026-12-01', title='Tier 1 V1: early stopping and per-game value weighting against value-head memorisation',
 kind='test', status='done', started='2026-12-01 ~16:10', ended='2026-12-01 18:19', asked_by='user', recorded=REC,
 related=['2026-11-30-wingspan-proof-run', '2026-12-01-wingspan-tier1-f1-dropout-rescale'],
 question='''The value head memorised games: ~300 correlated records share one outcome. Does early stopping without the 25% floor, or per head, keep a less memorised net (V1c)? Does weighting the value loss per game, or using only K=16 positions per game, help (V1a)? Plan item V1, stacked on the F1 keeper.''',
 setup='''- Code: `train/train.py` flags `--early-floor`, `--early-metric`, `--value-per-game`, `--value-positions` (`8e87bf7`), `tools/ab_train.py`, `tools/queue_tier1.py`. Logged commits ''' + commits(v1) + '''.
- Same frozen data, steps and paired seeds as F1, on top of `--drop-mode rescale`.''',
 rule='Same Tier-1 rule as F1: all 3 seeds same sign, mean beyond δ (−0.01 value CE), panel not regressed.',
 results_md=tier1_table(v1) + '''

Full tables: `results/V1c-early-stop.summary.md`, `results/V1a-value-per-game.summary.md`.''',
 verdict='''Rejected: no arm passed (mixed-sign or zero). Neither early stopping nor per-game weighting moved test value CE on the frozen data.''',
 next='''Not adopted. Per-game weighting was tried again on c4a data in `2026-12-05-wingspan-value-fit-c4a`, again with no effect. Don't retry without a new reason: two data sets agree.''',
 sources='''- ''' + EXPLOG + ''': `V1c-early-stop:*`, `V1a-value-per-game:*`. Certain.
- `wingspan/data.nosync/experiments/tier1/{V1c-early-stop,V1a-value-per-game}/summary.md`.''',
 results=[(X + '/tier1/V1c-early-stop/summary.md', 'V1c-early-stop.summary.md'), (X + '/tier1/V1a-value-per-game/summary.md', 'V1a-value-per-game.summary.md')],
))

# ---------------------------------------------------------------- Tier 1: I3
i3 = ['I3-small-net:base', 'I3-small-net:w128b3']
i3a = ['T1-I3-small-net-search-w128b3', 'T2-I3-w128b3-eqsims', 'T2-I3-w128b3-eqsims-confirm1047', 'T2-I3-w128b3-eqtime', 'T2-I3-w128b3-eqtime-confirm1047',
       'T2-valueside-mix0.25-I3-small-net-w128b3-eqsims', 'T2-valueside-mix0.25-I3-small-net-w128b3-eqsims-confirm1047',
       'T2-valueside-mix0.25-I3-small-net-w128b3-eqtime', 'T2-valueside-mix0.25-I3-small-net-w128b3-eqtime-confirm1047']
R.append(dict(
 slug='wingspan-tier1-i3-small-net', date='2026-12-01', title='Tier 1 I3: a smaller net (width 128, 3 blocks) memorises less and plays at least as well',
 kind='test', status='done', started='2026-12-01 ~18:20', ended='2026-12-02 07:58', asked_by='user', recorded=REC,
 related=['2026-12-01-wingspan-tier1-f1-dropout-rescale', '2026-12-01-wingspan-tier1-loo-reference', '2026-12-03-wingspan-c2-offline-size-valueq'],
 question='''Does a smaller net (w128 b3 instead of w256 b6) memorise less without losing test value CE, and is it at least as strong under search, at equal sims and at equal time (it is cheaper per evaluation)?''',
 setup='''- Code: `train/train.py --width 128 --blocks 3`, `tools/ab_train.py`, `queue_tier1.py`, `queue_tier2.py`. Logged commits ''' + commits(i3 + i3a) + '''.
- Tier 1 on `d_roll_v1` (paired seeds 1–3, on top of rescale). Arenas: 200 blocks, 4p all sets; equal time = 244 sims for the small net vs 200; seed 43 then confirmation on 1047.''',
 rule='Tier-1 rule as F1; Tier-2: utility > 0.25 by CI, confirmed on seed 1047.',
 results_md=tier1_table(i3) + '''

''' + arena_table(i3a) + '''

Full Tier-1 table: `results/I3-small-net.summary.md`.''',
 verdict='''Keep. Value CE −0.013 (all seeds), and every arena kept on both seeds (utility 0.31–0.38 vs 0.25), equal time included. `width=128 blocks=3` became v2a's net. Hindsight: for 2p core, a bigger net was later adopted when paired with `value_q` (`2026-12-03-wingspan-c2-offline-size-valueq`). Size alone never helped there either.''',
 next='''v2a used w128b3. The night N1 test checked w64b2/w96b2/w192b3 (`2026-12-02-wingspan-n1-training-knobs`).''',
 sources='''- ''' + EXPLOG + ''': `I3-small-net:*`, `T1-I3-*`, `T2-I3-*`, `T2-valueside-*I3*`. Certain.''',
 results=[(X + '/tier1/I3-small-net/summary.md', 'I3-small-net.summary.md')],
))

# ---------------------------------------------------------------- LOO
loo = ['LOO:full', 'LOO:minus_F1-dropout', 'LOO:minus_I3-small-net']
R.append(dict(
 slug='wingspan-tier1-loo-reference', date='2026-12-01', title='Tier 1 leave-one-out of the keepers, and the Tier-1 reference net',
 kind='test', status='done', started='2026-12-01 ~19:25', ended='2026-12-01 19:55', asked_by='user', recorded=REC,
 related=['2026-12-01-wingspan-tier1-f1-dropout-rescale', '2026-12-01-wingspan-tier1-i3-small-net'],
 question='''Does each kept change still help on top of the others? Removing it should raise test value CE. The stack also produced the reference net that every Tier-2 and night arena used.''',
 setup='''- `tools/queue_tier1.py` leave-one-out stage (`e5832d3`); full stack `--drop-mode rescale --width 128 --blocks 3`; paired seeds 1–3, 3,000 steps on `d_roll_v1`. Commit ''' + commits(loo) + '''.
- Reference: `data.nosync/experiments/tier1/reference/ref.safetensors`, exported from the I3 w128b3 seed-1 net, parity checked.''',
 rule='Removing a keeper raises value CE by more than δ = 0.005 on all seeds, without a panel regression.',
 results_md=tier1_table(loo) + '''

''' + entry_block(['T1-reference']) + '''

Full table: `results/LOO.summary.md`.''',
 verdict='''Both keepers still matter: removing rescale costs +0.039 value CE, removing the small net +0.013 (all seeds). The `minus_I3-small-net` arm was labelled `panel-regressed`: without the small net, the raw-policy panel also fell (0.614 ± 0.029 vs the full stack's 0.658 ± 0.026; `results/LOO.summary.md`). So I3 helps on both measures; the label describes the arm, not the keeper.''',
 next='''The reference net is the candidate in `2026-12-01-wingspan-leaf-mix`, `2026-12-01-wingspan-search-options`, `2026-12-02-wingspan-n4-search-knobs` and N3.''',
 sources='''- ''' + EXPLOG + ''': `LOO:*`, `T1-reference`. Certain.''',
 results=[(X + '/tier1/LOO/summary.md', 'LOO.summary.md')],
))

# ---------------------------------------------------------------- leaf mix
mix = ['T2-mix-mix0.25', 'T2-mix-mix0-eqsims', 'T2-mix-mix0-eqtime', 'T2x-mix-mix0.75', 'T2x-mix-mix1']
R.append(dict(
 slug='wingspan-leaf-mix', date='2026-12-01', title='Leaf mix: how much playout vs net value to blend at MCTS leaves',
 kind='arena', status='done', started='2026-12-01 ~19:55', ended='2026-12-02 09:07', asked_by='agent', recorded=REC,
 related=['2026-12-01-wingspan-tier1-loo-reference', '2026-12-01-wingspan-i4-greedy3-playouts', '2026-12-03-wingspan-c2-offline-size-valueq'],
 question='''The proof run showed the net's value alone loses to one random playout. Is `mix` 0.5 (half playout, half net value at each leaf) the right blend? Less playout (0.25, 0) is cheaper, so it was also tested at equal time; more playout (0.75, 1) was tested after "less was worse".''',
 setup='''- `mcts:200:<ref>,mix=M` vs `mcts:200:<ref>,mix=0.5`, 200 blocks, 4p all sets (`queue_tier2.py`, `queue_extra.py`). Logged commits ''' + commits(mix) + '.',
 rule='Keep a different mix only if utility > 0.25 by its CI.',
 results_md=arena_table(mix),
 verdict='''Drop all of them; mix 0.5 stays. Less playout was much worse (mix 0: utility 0.04–0.05, about −17 centred points, even at equal time). More playout was also worse (0.75: 0.17; 1: 0.14). The net was not yet a usable value function on its own.''',
 next='''mix 0.5 in every ladder run. Rechecked for 2p core with value_q nets (`c2-mix0-eqtime`, rejected again) in `2026-12-03-wingspan-c2-offline-size-valueq`.''',
 sources='''- ''' + EXPLOG + ''': `T2-mix-*`, `T2x-mix-*`. Certain.''',
))

# ---------------------------------------------------------------- search options
so = ['T2-c-c0.25', 'T2-c-c0.5', 'T2-options-qnorm', 'T2-options-gumbel16', 'T2-options-qnorm+gumbel16', 'T2-options-f6', 'T2-options-reuse', 'T2-options-reuse-confirm1047']
R.append(dict(
 slug='wingspan-search-options', date='2026-12-01', title='Search options: PUCT c, q-normalisation, Gumbel root, F6 fix and subtree reuse',
 kind='arena', status='done', started='2026-12-01 ~21:25', ended='2026-12-02 01:40', asked_by='user', recorded=REC,
 related=['2026-12-01-wingspan-t0-diagnostics', '2026-12-02-wingspan-n4-search-knobs'],
 question='''Does any new search option (plan items I5, F6, I7) beat the plain search at equal sims? After qnorm and Gumbel lost, the user asked to "investigate qnorm and gumbel, then queue the extra arenas" (2026-12-02 00:10 local), and on reuse: "Yes, add reuse" (2026-12-02 08:56).''',
 setup='''- Options in `src/mcts.rs` (`e213d4d`, tests `d035d77`), arenas via `queue_tier2.py` (`decc0c7`); candidate `mcts:200:<ref>,mix=0.5,OPTION` vs the same without, 200 blocks, 4p all sets. Logged commits ''' + commits(so) + '''.
- qnorm/Gumbel investigation: `examples/searchdiag` (`48747a4`, with the new `gnoise` option): 500 states, regret of each spec's pick vs the base pick and vs a reference (`data.nosync/experiments/searchdiag/run1.txt`, copied to `results/`).''',
 rule='Keep if utility > 0.25 by CI; confirmation on seed 1047 for keepers.',
 results_md=arena_table(so) + '''

searchdiag (500 states): no variant chose better moves than the base by more than its CI (regrets within ±0.004 utility). qnorm and Gumbel make the visit distribution much peakier (`top` share 0.79 with qnorm vs 0.39), which hurts as a self-play target without improving choices.''',
 verdict='''Only subtree reuse kept (0.314 and 0.328 on two seeds). qnorm, Gumbel-16 and both together were clearly worse. PUCT c 0.25/0.5 and F6 were inconclusive.''',
 next='''reuse=1 was added as a self-play option at the user's request (`98c2bf8`, "self-play: reuse=1 keeps a search tree per seat"), but no ladder run turned it on: the `net_opts` of v2a, c2*, c3* and c4a have no `reuse` (memory note: "untested for targets"). Gumbel ruled out again for c3b (`c3b-temp-all-game` note).''',
 sources='''- ''' + EXPLOG + ''': `T2-c-*`, `T2-options-*`. Certain.
- `wingspan/data.nosync/experiments/searchdiag/run1.txt`; ''' + TX_MAIN + ''' (2026-12-02 00:10, 08:56 local).''',
 results=[(X + '/searchdiag/run1.txt', 'searchdiag_run1.txt')],
))

# ---------------------------------------------------------------- N1 + N5
n1 = [k for k in E if k.startswith('N1-train:')]
n5 = [k for k in E if k.startswith('N5-carddrop:')]
R.append(dict(
 slug='wingspan-n1-training-knobs', date='2026-12-02', title='Night N1/N5: one training knob at a time on the Tier-1 stack (steps, LR, WD, value weight, dropout, batch, size, games)',
 kind='test', status='done', started='2026-12-02 ~00:30', ended='2026-12-02 13:51', asked_by='user', recorded=REC,
 related=['2026-12-01-wingspan-tier1-loo-reference', '2026-12-02-wingspan-n2-teacher-reservoir'],
 question='''Before the first real run, which training hyperparameters matter? The user: "it's night time again, so think of any other hyperparameters you want to experiment with; in ~24 hours I want to start the real training." (2026-12-02 00:19 local). N5 followed up the two N1 arms that went the right way (dropout 0.7, w64b2).''',
 setup='''- `tools/queue_night.py cpu|gpu` (`f4aae22`), `tools/ab_train.py`; on the Tier-1 stack (rescale, w128b3), `d_roll_v1`, paired seeds 1–3; each arm changes one knob. Output `data.nosync/experiments/night/{N1-train,N5-carddrop}/`. Logged commits ''' + commits(n1 + n5) + '.',
 rule='Tier-1 rule: all seeds same sign and mean beyond δ (value CE), panel not regressed.',
 results_md='### N1\n\n' + tier1_table(n1) + '\n\n### N5\n\n' + tier1_table(n5) + '''

Full tables: `results/N1-train.summary.md`, `results/N5-carddrop.summary.md`.''',
 verdict='''Nothing reached the threshold. Most arms were mixed-sign; the only consistent gains (dropout 0.7: −0.009; w64b2: −0.003; value weight 0.25: −0.0015) were below δ. Fewer games (5k/10k) were clearly worse, i.e. data is what matters. The user then asked: "do you think these tests are too flaky / the effects are too small to actually tell anything" (2026-12-02 16:22). The retrospective files most of N1 under "within noise".''',
 next='''v2a took card_drop 0.7 (the best N1/N5 direction) and kept w128b3. In hindsight (`wingspan/RETROSPECTIVE.md` §2), this tuned the bottom of the stack (optimiser, net) while the objective was never tested.''',
 sources='''- ''' + EXPLOG + ''': `N1-train:*`, `N5-carddrop:*`. Certain.
- ''' + TX_MAIN + ''' (2026-12-02 00:19, 16:22 local).''',
 results=[(X + '/night/N1-train/summary.md', 'N1-train.summary.md'), (X + '/night/N5-carddrop/summary.md', 'N5-carddrop.summary.md')],
))

# ---------------------------------------------------------------- N2 teacher
n2 = ['N2-teacher:base', 'N2-teacher:roll10k', 'N2-teacher:g3_10k', 'N2-teacher:both']
n2a = ['N2-teacher-g3_10k', 'N2-teacher-both']
R.append(dict(
 slug='wingspan-n2-teacher-reservoir', date='2026-12-02', title='Night N2: train on greedy3-playout teacher games instead of (or with) random-playout games',
 kind='test', status='done', started='2026-12-02 ~12:10', ended='2026-12-02 16:33', asked_by='user', recorded=REC,
 related=['2026-12-01-wingspan-frozen-bench-data', '2026-12-01-wingspan-i4-greedy3-playouts'],
 question='''greedy3-playout search is a stronger player than random-playout search. Do nets trained on its games (d_g3_v1) play better? This decides the bootstrap teacher and reservoir for the first run.''',
 setup='''- Data: `d_roll_v1` (random-playout rollout games) vs `d_g3_v1` (greedy3 playouts), 10k games each or both; `queue_night.py`. Value CE is a diagnostic only (the test set is random-playout games); the arenas decide.
- Arenas: each net with `mcts:200,mix=0.5` vs the base net, 200 blocks, 4p all sets. Logged commits ''' + commits(n2 + n2a) + '.',
 rule='Arena: utility > 0.25 by CI (the arenas decide; loss alone never decides).',
 results_md=tier1_table(n2) + '\n\n' + arena_table(n2a) + '\n\nFull table: `results/N2-teacher.summary.md`.',
 verdict='''Drop. The g3-only net lost (0.189) and "both" was inconclusive (0.234). The teacher stayed rollout MCTS with random playouts; v2a's reservoir was `d_roll_v1/train`.''',
 next='''None. Note: the retrospective later traced the "rut" to the random-rollout bootstrap, so the bootstrap teacher mattered, just not in this direction (`2026-12-04-wingspan-rut-origin`).''',
 sources='''- ''' + EXPLOG + ''': `N2-teacher:*`, `N2-teacher-*`. Certain.''',
 results=[(X + '/night/N2-teacher/summary.md', 'N2-teacher.summary.md')],
))

# ---------------------------------------------------------------- N4 search knobs
n4 = [k for k in E if k.startswith('N4-search')]
R.append(dict(
 slug='wingspan-n4-search-knobs', date='2026-12-02', title='Night N4: search knobs at equal sims on the chosen search (speed, c, FPU, sims, tuned Gumbel, qnorm)',
 kind='arena', status='done', started='2026-12-02 ~16:35', ended='2026-12-02 20:19', asked_by='user', recorded=REC,
 related=['2026-12-01-wingspan-search-options', '2026-12-03-wingspan-v2a-run'],
 question='''On top of the search chosen so far (mix 0.5, greedy3 playouts, reuse), does any knob help: the speed build, PUCT c, first-play urgency, 100/400 sims, tuned Gumbel, qnorm with high c? Part of the user's night request for hyperparameters before the real run.''',
 setup='''- `queue_night.py` (N4 runs with reuse=1 in both seats, `b9395ab`), candidate `mcts:200:<ref>,mix=0.5,greedy3=0,reuse=1,…` vs the same base; 200 blocks, 4p all sets. Logged commits ''' + commits(n4) + '.',
 rule='Keep if utility > 0.25 by CI; confirm on seed 1047.',
 results_md=arena_table(n4),
 verdict='''Only 400 sims kept (0.38/0.36 on two seeds): more search is worth a lot. 100 sims was much worse (0.13). Every other knob was inconclusive or worse. Speed build: no change in play (0.259, inconclusive), as intended.''',
 next='''v2a started at 200 sims; 400 sims vs more games was left as an open question for the user (memory note, 2026-12-03). c2b tested sims=400 in a live run (`2026-12-03-wingspan-c2-ladder-runs`).''',
 sources='''- ''' + EXPLOG + ''': `N4-search-*`. Certain.''',
))
