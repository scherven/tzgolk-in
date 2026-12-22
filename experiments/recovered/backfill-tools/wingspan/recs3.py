from recs2 import *

# ---------------------------------------------------------------- c3 exploration runs
c3tab = ''
for r, g in (('c3b', 1), ('c3c', 1), ('c3d', 1), ('c3e', 1)):
    c3tab += f'### {r}\n\n' + ladder_table(r, g) + '\n\n'
R.append(dict(
 slug='wingspan-c3-exploration-runs', date='2026-12-04', title='c3b–c3e: four exploration runs to escape the rut (whole-game sampling, explore bundle, uniform bootstrap, learned plans)',
 kind='run', status='stopped', started='2026-12-04 16:11', ended='2026-12-05 10:28', asked_by='user', recorded=REC,
 related=['2026-12-04-wingspan-rut-origin', '2026-12-04-wingspan-deep-search-probe', '2026-12-04-wingspan-handwritten-plans', '2026-12-05-wingspan-handover-r1-ablation'],
 question='''If the rut is seeded by the bootstrap and self-reinforcing, can more exploration in self-play get out of it? The user: "keep a close eye on c3b and identify anything else that could be helpful (more data from shadowing is possible?) or more exploratory ideas." (2026-12-04 16:40 local); "once that's done start 4-6 and 7 in separate paths" (17:13); on plans: "can we try rather than local optima, having it generate a long-term strategy? Maybe one for each round and one for the game?" (17:40) and "make sure that plans induce second-order effects" (17:52).''',
 setup='''All from scratch on c3a's config (`runs/c3*/config.json`), 12 threads each, up to four at once, each with an `xarena_watch.py --shadow` watcher (style per gen in `xarena/genNNNN.style.json`):
- **c3b**: `temp_moves=1000` (sample moves by visits all game, not only the first 40 of ~200 decisions).
- **c3c**: c3b + `explore_eps=0.1` (actions/upgrades/brown offers), `forced=2` (KataGo forced playouts + target pruning), 800 sims (watcher at 200).
- **c3d**: c3b + `bootstrap_agent=uniform` (`mcts:200:uniform` self-plays and gates until a net is accepted).
- **c3e**: c3b + learned plans: `planner=1`, `plan_eps 0.5`; each seat commits per round to the plan (`src/plan.rs` 0–5) its net values most; plan one-hot in the dense tail; search tilts the prior, with card affinity.
- Code: `src/plan.rs`, engine options and binaries in `target-plan/`; committed later in `f6ebb53`/`0858d41`. Defaults checked byte-identical to the old binary on fixed-seed self-play.''',
 rule='none pre-set beyond tracking xarena margin and style distance per gen. The implicit test was escaping the −19 band.',
 results_md=c3tab + entry_block(['c3b-temp-all-game', 'c3c-explore-bundle', 'c3d-uniform-bootstrap', 'c3e-learned-plans']) + '''

Timeline: all paused 2026-12-04 21:23 ("pause all runs for now"), resumed 2026-12-05 01:52 ("start them again"), stopped 10:28 ("stop them"). Last state (memory): c3b best gen 9 −19.3; c3c best gen 2 −22.5 (style distance 1.84, the closest to theirs); c3d best gen 7 −22.1; c3e best gen 4 −25.2 (plans chosen: brown 34%, engine 27%).''',
 verdict='''None got out of the rut; all converged near −20, short of c3a's −17. The uniform bootstrap started much lower (−42.8) and climbed to the same band, so the basin was not only the rollout bootstrap's. The retrospective's reading: the c3 runs treated a signal problem as an exploration problem. When shown better play, the value head did not prefer it.''',
 next='''User: "okay. let's think of some more ideas." (2026-12-05 10:31) → localisation (`2026-12-05-wingspan-handover-r1-ablation`), value checks, and the margin target (`2026-12-05-wingspan-c4a-margin-target-run`). The retrospective notes c3c/c3d/c3e "may matter once the target is right" but were not retried under the margin target or PPO. Replay deleted 2026-12-05.''',
 sources='''- `wingspan/data.nosync/runs/c3{b,c,d,e}/` (certain); ''' + EXPLOG + '''.
- ''' + TX_C + ''' (2026-12-04 16:40–17:52, 21:23; 2026-12-05 01:52, 10:28 local); memory `xbridge-external-ai.md`; `wingspan/RETROSPECTIVE.md`.''',
))

# ---------------------------------------------------------------- deep search probe
R.append(dict(
 slug='wingspan-deep-search-probe', date='2026-12-04', title='Deep-search / counterfactual probe on c3a gen 13: would deeper search or their move help?',
 kind='probe', status='done', started='2026-12-04 ~17:10', ended='2026-12-04 17:31', asked_by='user', recorded=REC,
 related=['2026-12-04-wingspan-c3-exploration-runs', '2026-12-04-wingspan-handwritten-plans'],
 question='''At decisions where we differ from their net, does deeper search move toward their choice, and does playing their move gain us points? (User: "Yes, run the probe", 2026-12-04 17:09 local.) It decides between a search problem and a strategy problem.''',
 setup='''- `xarena --probe` on c3a gen 13, seed 23, 60 games, 186 probes: deep search at 2,000 sims; 8 paired counterfactual finishes by our agent per branch (ours vs theirs). Analysis `data.nosync/experiments/c3a-probe/analyse.py` (copied to `code/`).''',
 rule='none set.',
 results_md=entry_block(['c3a-probe-deep-cf']) + '\n\nPer decision kind: `results/summary.txt`.',
 verdict='''Not a search problem: deep search keeps our choice 71% of the time, and their visit share barely moves (0.27→0.28). Swapping in their single move gains +0.08 ± 0.55 points overall. The gap is a whole strategy whose payoff needs consistent follow-up, not isolated decisions.''',
 next='''Pointed away from single-move exploration (`explore_eps`) toward sustained style changes (plans: `2026-12-04-wingspan-handwritten-plans`, c3e). Retrospective: the deep-search probe and the plans test both pointed at the value signal.''',
 sources='''- ''' + EXPLOG + ''': `c3a-probe-deep-cf`; `wingspan/data.nosync/experiments/c3a-probe/`. Certain.''',
 code=[(X + '/c3a-probe/analyse.py', 'analyse.py', 'probe analysis')],
 results=[X + '/c3a-probe/summary.txt', X + '/c3a-probe/probe13.summary.json'],
))

# ---------------------------------------------------------------- plans
R.append(dict(
 slug='wingspan-handwritten-plans', date='2026-12-04', title='Hand-written round plans (prior tilt, card affinity) imposed on c3a gen 13',
 kind='arena', status='done', started='2026-12-04 ~17:55', ended='2026-12-04 18:48', asked_by='user', recorded=REC,
 related=['2026-12-04-wingspan-deep-search-probe', '2026-12-04-wingspan-c3-exploration-runs'],
 question='''The user asked for "a long-term strategy … one for each round and one for the game … Based on its cards, bonus cards, round bonuses, tray" and for plans with "second-order effects: a plan to gain food should cause the net to keep a one-cost forest bird in their hand over say a High-Point value bird." (2026-12-04 17:40, 17:52 local). Before learning plans: does imposing a fixed plan on the existing net help?''',
 setup='''- `src/plan.rs` plans 1–5 (engine, eggs, birds, brown, "theirs"), prior tilt `plank` 0.7/1.4, with and without card affinity; c3a gen 13 vs their net via xarena, seed 23, 200 games each. Drivers `data.nosync/experiments/plans/run.sh`, `run2.sh` (copied to `code/`).''',
 rule='Logged threshold: a plan helps if it beats no-plan (−16.9 ± 2.4) by more than the CI.',
 results_md=entry_block(['plans-handwritten']),
 verdict='''Rejected: no plan helps. The best (birds) was −14.9, inside the CI; strong tilts and the "theirs" plan lost up to 17 points. With affinity the style got closest to theirs (distance 1.35) but scored worst. Imposing a style on a net that does not value it costs points.''',
 next='''Plans had to be learned instead: c3e (`2026-12-04-wingspan-c3-exploration-runs`), which also failed. Retrospective: "Imposed plans all lose"; don't retry imposed plans.''',
 sources='''- ''' + EXPLOG + ''': `plans-handwritten`; `wingspan/data.nosync/experiments/plans/`. Certain.
- ''' + TX_C + ''' (2026-12-04 17:40, 17:52 local).''',
 code=[(X + '/plans/run.sh', 'plans_run.sh', 'plan arena driver'), (X + '/plans/run2.sh', 'plans_run2.sh', 'second plan arena driver (affinity arms)')],
))

# ---------------------------------------------------------------- handover + r1 ablation
R.append(dict(
 slug='wingspan-handover-r1-ablation', date='2026-12-05', title='Handover by round and round-1 ablation on c3b gen 9: where in the game the 18.7 points are lost',
 kind='analysis', status='done', started='2026-12-05 ~10:40', ended='2026-12-05 12:43', asked_by='user', recorded=REC,
 related=['2026-12-04-wingspan-c3-exploration-runs', '2026-12-05-wingspan-value-check-c3b9', '2026-12-05-wingspan-teacher-free-checks', '2026-12-06-wingspan-ppo1-gap-analysis'],
 question='''After the c3 runs were stopped ("okay. let's think of some more ideas.", 2026-12-05 10:31 local): is the gap to their net spread over the game or concentrated in one phase? Then: "Yes, probe round 1" (12:24): which kind of round-1 decision accounts for it?''',
 setup='''- `xarena --handover theirs:R|ours:R`: their net plays our seat for some rounds, our c3b gen 9 the rest; 100 pairs per arm, 14 arms (`data.nosync/experiments/handover/run.sh`, `analyse.py`).
- Round-1 ablation: `xarena --handover theirs:1 --handover-frames GROUP`, their net plays only one group of our round-1 decisions; 600 games (`data.nosync/experiments/r1-ablation/run.sh`, `analyse.py`). Code committed later in `f6ebb53`.''',
 rule='Ablation threshold (logged): one group gains most of the +6.2.',
 results_md=entry_block(['handover-c3b9', 'r1-ablation-c3b9']) + '\n\nRaw: `results/handover_log.txt`.',
 verdict='''Round 1 including setup costs ~9–11 of the 18.7 points (in both directions of the handover); later rounds ~3 each. No single decision kind explains round 1: the gain only comes when their round-1 decisions work together (a coherent opening), and their setup pays off only with their own follow-up (+1.6 synergy).''',
 next='''Led to the value check (`2026-12-05-wingspan-value-check-c3b9`) and the value-target comparison that produced the margin target (`2026-12-05-wingspan-c4a-margin-target-run`). The retrospective rates handover "the first diagnostic at any plateau". It was repeated teacher-free (`2026-12-05-wingspan-teacher-free-checks`) and on PPO (`2026-12-06-wingspan-ppo1-gap-analysis`).''',
 sources='''- ''' + EXPLOG + ''': `handover-c3b9`, `r1-ablation-c3b9`; `wingspan/data.nosync/experiments/{handover,r1-ablation}/`. Certain.
- ''' + TX_C + ''' (2026-12-05 10:31, 11:15, 12:24 local).''',
 code=[(X + '/handover/run.sh', 'handover_run.sh', 'handover arms'), (X + '/handover/analyse.py', 'handover_analyse.py', 'handover analysis'),
       (X + '/r1-ablation/run.sh', 'r1-ablation_run.sh', 'round-1 ablation arms'), (X + '/r1-ablation/analyse.py', 'r1-ablation_analyse.py', 'ablation analysis')],
 results=[(X + '/handover/log.txt', 'handover_log.txt')],
))

# ---------------------------------------------------------------- value check
R.append(dict(
 slug='wingspan-value-check-c3b9', date='2026-12-05', title='Value check on c3b gen 9: does our value head undervalue brown-power engines?',
 kind='analysis', status='done', started='2026-12-05 ~10:40', ended='2026-12-05 11:22', asked_by='user', recorded=REC,
 related=['2026-12-05-wingspan-handover-r1-ablation', '2026-12-05-wingspan-c4a-margin-target-run'],
 question='''Their net builds brown-power engines; ours does not. Is it because our value head undervalues positions with more brown birds?''',
 setup='''- `xarena --valuelog` (raw net value and score per decision) on the handover games; residual = real − predicted final margin, by number of brown birds per seat, within each side.''',
 rule='Logged threshold: the residual grows with brown birds within a side.',
 results_md=entry_block(['value-check-c3b9']),
 verdict='''Rejected as stated: within a side the residual is flat in brown birds. The pooled brown trend was a side confound. It found something larger: the score head predicts their seats' final scores 24–37 points too low, so it only knows self-play score levels.''',
 next='''With the user's question "also, running up the score is winning, no?" (2026-12-05 11:15 local), this led to comparing value targets: ours `0.7·win + 0.3·softmax(score/8)` vs their final margin → `TRAINING_LESSONS.md` "Value target: win or score? … Never blend them" → `2026-12-05-wingspan-c4a-margin-target-run`.''',
 sources='''- ''' + EXPLOG + ''': `value-check-c3b9`; `wingspan/RETROSPECTIVE.md` §1. Certain.
- ''' + TX_C + ''' (2026-12-05 11:15 local).''',
))

# ---------------------------------------------------------------- c4a
R.append(dict(
 slug='wingspan-c4a-margin-target-run', date='2026-12-05', title='c3m/c4a: value target = final margin (sigmoid(margin/25)) instead of 0.7·win + 0.3·softmax(score/8)',
 kind='run', status='stopped', started='2026-12-05 12:57', ended='2026-12-05 17:49', asked_by='user', recorded=REC,
 related=['2026-12-05-wingspan-value-check-c3b9', '2026-12-05-wingspan-target-ab-offline', '2026-12-05-wingspan-c4a-diagnostics', '2026-12-05-wingspan-value-fit-c4a', '2026-12-05-wingspan-ppo1-baseline'],
 question='''Is the plateau caused by the value target? Under `0.7·win + 0.3·softmax(score/8)` a few points in a lopsided game barely move the target, so a coherent opening that pays three rounds later cannot be learned. The user: "is the idea of a selfplay net cooked. okay i'm down to try 1 and 2. also, running up the score is winning, no?" (2026-12-05 11:15 local).''',
 setup='''- c3m: c3a@gen13 branched with `beta=1.0 temp=25 value_q=0` (target sigmoid(margin/25)); stopped after ~5 minutes when the user asked to start over clean.
- c4a: from scratch, c3a config + `beta=1.0 temp=25`, `value_q=0`; gen 0 is rollout MCTS scoring game ends by margin, so nothing inherits the old target; binaries from `target-plan/` (`runs/c4a/config.json`). Watcher: xarena per gen with the run's beta/temp.''',
 rule='Compare with c3a (same settings otherwise; c3a −17.6 at gen 13). No numeric threshold set.',
 results_md=ladder_table('c4a') + '''

c3m produced no generation of its own (its ledger is c3a's, inherited).''',
 verdict='''The margin target alone did not beat c3a: c4a reached −18.4 by gen 4 (faster than c3a's −19.1 at gen 4) and then went flat (gen 5–7 −18.0 to −19.9). The user: "looking at the games, I think this is unlikely to pan out, although we can keep it going until gen12. what do you mean by exploration?" (16:58), then "kill c4a" (17:49). Offline, though, the margin target was better on the same games (`2026-12-05-wingspan-target-ab-offline`). So the target was a real but not sufficient fix.''',
 next='''Diagnostics on c4a (`2026-12-05-wingspan-c4a-diagnostics`, `2026-12-05-wingspan-value-fit-c4a`), then PPO ("i'm also not against trying ppo", 16:59) → `2026-12-05-wingspan-ppo1-baseline`. The margin reward carried over to PPO. c4a's replay g0007 provides PPO's schema (`schema_from`). Retrospective open item: try a linear margin and re-add value_q in margin space; never done.''',
 sources='''- `wingspan/data.nosync/runs/{c3m,c4a}/` (certain); `wingspan/RUNS.md`; `TRAINING_LESSONS.md` "Value target".
- ''' + TX_C + ''' (2026-12-05 11:15–17:49 local); memory `training-campaign.md` (2026-12-05 entries).''',
 results=[(D + '/runs/c4a/config.json', 'c4a.config.json')],
))

# ---------------------------------------------------------------- target A/B
R.append(dict(
 slug='wingspan-target-ab-offline', date='2026-12-05', title='Offline target A/B: margin-target net vs blended-target net on the same games',
 kind='test', status='done', started='2026-12-05 14:21', ended='2026-12-05 16:02', asked_by='user', recorded=REC,
 related=['2026-12-05-wingspan-c4a-margin-target-run', '2026-12-05-wingspan-teacher-free-checks'],
 question='''With nothing else changed (same games, seed, steps, net), does a net trained on sigmoid(margin/25) play better than one trained on the blend? This is the retrospective's "offline target A/B (1 hour)", run as part of the user's request to "diagnose what we did wrong … how can we generalize these ideas" (2026-12-05 13:05 local).''',
 setup='''- `tools/target_ab.sh` (commit `ee9310b` on branch `framework-diagnostics`, not merged to main): two nets from scratch on c4a replay g0000–g0001, 12,000 steps, w256b6, seed 1, differing only in `--beta/--temp` (blend 0.3/8 vs margin 1/25); then a 2p core arena where each side searches with its own utility (agent spec `beta=/temp=`), 200 blocks, 200 sims, seed 31.
- Command: `THREADS=2 tools/target_ab.sh data/experiments/target-ab-c4a data/runs/c4a/replay/g0001 data/runs/c4a/replay/g0000` (run in the worktree `~/wingspan-diag`).''',
 rule='Logged threshold: points vs baseline > 0 by more than the CI.',
 results_md=entry_block(['target-ab-c4a']) + '\n\nArena summary: `results/arena.summary.json`.',
 verdict='''Accept: the margin-target net beat the blended net by +4.0 ± 1.1 points (win share 0.559 ± 0.045), with no outside net involved. Caveat (logged): the games were made by c4a's margin-target search, which may favour the margin arm.''',
 next='''Supports keeping the margin reward (used by every PPO run). `TRAINING_LESSONS.md` lists this check as one that would have caught the problem on day 0.''',
 sources='''- ''' + EXPLOG + ''': `target-ab-c4a`; `wingspan/data.nosync/experiments/target-ab-c4a/`. Certain.
- Session transcript `4a21dd1f-fb19-4f5e-a6bc-a5128ae003cd.jsonl` (2026-12-05: script creation, run command, commit `ee9310b`).''',
 results=[X + '/target-ab-c4a/arena.summary.json'],
))

# ---------------------------------------------------------------- teacher-free checks
R.append(dict(
 slug='wingspan-teacher-free-checks', date='2026-12-05', title='Teacher-free plateau checks: target audit, plateau rule, handover to the same net at 10× sims, per-move regret',
 kind='analysis', status='done', started='2026-12-05 13:05', ended='2026-12-05 16:44', asked_by='user', recorded=REC,
 related=['2026-12-05-wingspan-handover-r1-ablation', '2026-12-05-wingspan-target-ab-offline', '2026-12-03-wingspan-c2-ladder-runs'],
 question='''The user: "okay. now let's diagnose what we did wrong. with c* and with v*, we spent time narrowing hyperparameters, but we seem to have missed what actually mattered…" (2026-12-05 13:05 local), "how can we generalize these ideas to arbitrary environments" (13:10), and asked for engine/tooling changes that would catch such problems in any game (13:44, "make sure it's on a new branch, we're still running stuff", 14:15). Would checks that need no outside net have found Wingspan's problem?''',
 setup='''Branch `framework-diagnostics`, worktree `~/wingspan-diag` (commits `ee9310b`, `bdb1c12`; not merged to main):
- `tools/audit_target.py`: spread, sensitivity to +5 points, flat share and win-bit share of candidate value targets on replay or results (also on Tzolk'in replay, `--tzr`).
- `tools/plateau.py`: teacher-free plateau rules on a run's ledger (gate points < 1 for 3 gens, or anchor gain inside its CI over 5 gens).
- `src/bin/diag.rs` + `tools/diag_report.py`: handover to a stronger agent (`--strong mcts:2000`, the same net at 10× sims), per-move regret, value logging; c3b gen 9, 100 blocks per arm, seed 23 (`data.nosync/experiments/diag-handover-c3b9/`).''',
 rule="none set; compared each check's verdict with what the outside net (xarena) had shown.",
 results_md=entry_block(['diag-handover-c3b9-selfstrong']) + '''

From `TRAINING_LESSONS.md` ("What the teacher-free checks found on Wingspan (tested 2026-12-05)"):
- Target audit: the old blend is 99% win bit on every data set tried, Tzolk'in's included.
- Offline target A/B: +4.0 ± 1.1 for margin (`2026-12-05-wingspan-target-ab-offline`).
- Plateau rule fires at c2d gen 8–12 and c3a/c3b gen 7–9, where xarena also showed the plateau; c2d actually ran to gen 29.
- Handover to the same net at 10× sims: same shape as handover to their net (round 1 ≈ half of what search adds) but only ~5 of the 18.7 points.
- Per-move regret was flat across rounds and did not localise the problem; handover by phase did.''',
 verdict='''The teacher-free checks would have found the problem: the target audit on day 0, the plateau rule ~17 generations earlier on c2d, and handover-to-self localised to round 1. Per-move regret did not work. Search alone does not find the missing strategy (10× sims recovers ~5 of 18.7 points).''',
 next='''Written up as `TRAINING_LESSONS.md` ("Before the first long run", "Investigating a plateau without a reference player") and `wingspan/RETROSPECTIVE.md` §4. The branch's tools were not merged to main.''',
 sources='''- ''' + EXPLOG + ''': `diag-handover-c3b9-selfstrong` (certain); `TRAINING_LESSONS.md` (committed `85a3580`; the plateau and audit numbers are only there, not in a run folder).
- Session transcript `4a21dd1f-fb19-4f5e-a6bc-a5128ae003cd.jsonl` (2026-12-05 13:05–16:45 local); `git log framework-diagnostics`.''',
 results=[(X + '/diag-handover-c3b9/report.json', 'diag-handover-report.json')],
))

# ---------------------------------------------------------------- c4a diagnostics
R.append(dict(
 slug='wingspan-c4a-diagnostics', date='2026-12-05', title='c4a diagnostics: policy collapse check, sims sweep, finish noise, value R² vs ceiling, Q gaps',
 kind='analysis', status='done', started='2026-12-05 ~16:45', ended='2026-12-05 17:52', asked_by='user', recorded=REC,
 related=['2026-12-05-wingspan-c4a-margin-target-run', '2026-12-05-wingspan-value-fit-c4a'],
 question='''c4a flattened at −18. The user asked "what do you mean by exploration?" and "Run the diagnostics" (2026-12-05 16:58, 17:10 local). Is the bottleneck exploration (policy collapsing early), search, value noise or value fit?''',
 setup='''- explore-check: `data.nosync/experiments/explore-check/analyse.py` on xarena --shadow logs (c4a gen 4 vs c3b gen 9): our prior and visit share on their net's choice, normalised prior entropy by round; 16,270 decisions.
- `src/bin/diag.rs` (committed `f6ebb53`) on c4a gen 7: 120 self-play games, 1,036 positions, 4 searches + 8 reseeded finishes each (`c4a-diag/diag.sh`); xarena sims sweep policy/8/32/200/800 (`c4a-diag/sweep.sh`); analysis `c4a-diag/analyse.py`. All three copied to `code/`.''',
 rule='explore-check (logged): collapse if round-1 normalised entropy is well below later rounds and their engine moves get near-zero prior.',
 results_md=entry_block(['explore-check-c4a4', 'c4a-diagnostics']) + '\n\nRaw logs: `results/diag.log`, `results/sweep.log`.',
 verdict='''Not exploration: c4a's priors are nearly uniform (entropy 0.99) and search visits their engine moves; it cannot tell they are better (Q values within ~0.01). Search helps a lot here (policy −29.1 → 800 sims −16.1), but the visit target is barely sharper than the prior (KL 0.004–0.008), so self-play learns slowly. Late-game value R² is below its ceiling (0.67/0.75 vs 0.98/1.00 in rounds 3–4). The bottleneck is the value signal (noisy outcomes, little data).''',
 next='''Value-fit test (`2026-12-05-wingspan-value-fit-c4a`) and the PPO baseline (`2026-12-05-wingspan-ppo1-baseline`). The "target sharper than prior" check became a `TRAINING_LESSONS.md` section.''',
 sources='''- ''' + EXPLOG + ''': `explore-check-c4a4`, `c4a-diagnostics`; `wingspan/data.nosync/experiments/{explore-check,c4a-diag}/`. Certain.
- ''' + TX_C + ''' (2026-12-05 16:58–17:10 local).''',
 code=[(X + '/explore-check/analyse.py', 'explore-check_analyse.py', 'collapse check'), (X + '/c4a-diag/diag.sh', 'diag.sh', 'diag driver'),
       (X + '/c4a-diag/sweep.sh', 'sweep.sh', 'xarena sims sweep driver'), (X + '/c4a-diag/analyse.py', 'c4a-diag_analyse.py', 'diag analysis')],
 results=[X + '/c4a-diag/diag.log', X + '/c4a-diag/sweep.log'],
))

# ---------------------------------------------------------------- value fit
R.append(dict(
 slug='wingspan-value-fit-c4a', date='2026-12-05', title='Value-fit test on c4a replay: can any training recipe raise value R²?',
 kind='test', status='done', started='2026-12-05 ~18:00', ended='2026-12-05 19:26', asked_by='user', recorded=REC,
 related=['2026-12-05-wingspan-c4a-diagnostics', '2026-12-01-wingspan-tier1-value-overfit'],
 question='''c4a's value head was below its ceiling late in the game. Is it underfit (fixable by training changes) or limited by data and inputs? The user: "do both the value-head fit test and build the ppo baseline" (2026-12-05 17:58 local).''',
 setup='''- `data.nosync/experiments/value-fit/run.sh` + `eval.py` (copied to `code/`): `train/train.py` arms on c4a replay g0000–g0006, test g0007: base (20k steps = c4a settings), value weight 2, no dropout, per-game weighting, 512×8 net, 60k steps. R² of the real final margin by round.''',
 rule='Logged threshold: +0.05 R² in round 3 or 4.',
 results_md=entry_block(['value-fit-c4a']) + '''

`results/eval.txt`:

| arm | r1 | r2 | r3 | r4 | all |
|---|---|---|---|---|---|
| c4a gen 7 | 0.23 | 0.53 | 0.71 | 0.85 | 0.54 |
| base | 0.23 | 0.53 | 0.71 | 0.85 | 0.54 |
| big (512×8) | 0.23 | 0.53 | 0.71 | 0.85 | 0.54 |
| no dropout | 0.22 | 0.51 | 0.69 | 0.83 | 0.52 |
| 60k steps | 0.23 | 0.53 | 0.72 | 0.86 | 0.54 |
| per-game | 0.23 | 0.53 | 0.71 | 0.85 | 0.54 |
| value weight 2 | 0.23 | 0.53 | 0.71 | 0.85 | 0.54 |
| ceiling (c4a-diag) | 0.37 | 0.62 | 0.98 | 1.00 | |''',
 verdict='''Rejected: no recipe moved R² by more than 0.01. The fit is at the limit of the data or the position encoding, not capacity or optimisation.''',
 next='''With V1 (`2026-12-01-wingspan-tier1-value-overfit`), the second data set where value-recipe changes did nothing: don't retry recipe tweaks without new data or inputs. Effort moved to PPO.''',
 sources='''- ''' + EXPLOG + ''': `value-fit-c4a`; `wingspan/data.nosync/experiments/value-fit/`. Certain.
- ''' + TX_C + ''' (2026-12-05 17:58 local).''',
 code=[(X + '/value-fit/run.sh', 'value-fit_run.sh', 'arm driver'), (X + '/value-fit/eval.py', 'value-fit_eval.py', 'R² evaluation')],
 results=[X + '/value-fit/eval.txt', (X + '/value-fit/log.txt', 'value-fit_log.txt')],
))
