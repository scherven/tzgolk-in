from recs3 import *

BV = D + '/birdrank/value'
OVN = '`reports/Overnight PPO results 2026-12-06.md` (committed `85a3580`)'

# ---------------------------------------------------------------- ppo1 baseline
R.append(dict(
 slug='wingspan-ppo1-baseline', date='2026-12-05', title='ppo1: policy-only PPO self-play with a margin reward, no search (2-player core)',
 kind='run', status='done', started='2026-12-05 18:05', ended='2026-12-06 11:08 (main line continues in the anneal record)', asked_by='user', recorded=REC,
 related=['2026-12-05-wingspan-c4a-margin-target-run', '2026-12-05-wingspan-ppo1-search-sweep', '2026-12-05-wingspan-ppo-entropy-sweep', '2026-12-06-wingspan-ppo-big-b4', '2026-12-06-wingspan-ppo1-anneal-final'],
 question='''After c4a: "i'm also not against trying ppo" (2026-12-05 16:59 local), "do both the value-head fit test and build the ppo aseline" (17:58). Does pure self-play by sampling the policy (no search), with a margin reward, learn faster than the MCTS ladder? (`reports/Self play setups for board games.md`, P2.)''',
 setup='''- Code: `train/ppo.py` + `src/bin/ppo_collect.rs` (committed `f6ebb53`, 2026-12-06; ran uncommitted until then).
- `runs/ppo1/config.json`: 1,000 games/iteration, PPO clip 0.2, 3 epochs, minibatch 4096, entropy 0.01, GAE 0.95 on margin/100, score head as critic, lr 3e-4, 20% of games vs a past net (every 10th iteration), w256b6, 10 threads, mps; eval every 25 iterations: argmax policy vs their net, 50 pairs (100 games).
- Command: `nohup python3 train/ppo.py --run ppo1 >> data/runs/ppo1.out 2>&1 &` (resumes from `state.pt`).''',
 rule='none set for the run itself; compared with c4a (raw policy −29.1, 200-sim search −18.2).',
 results_md=entry_block(['ppo1-baseline']) + '''

Eval vs their net (mean margin of the 100-game evals in each window; number of evals in brackets), through iteration 1700, before the anneal:

''' + ppo_curve(['ppo1'], 100, last=1700) + '''

Morning eval (400 games, ''' + OVN + '''): ppo1 i1473 −7.2 ± 1.2, win share 0.32, scores 80.2 vs 87.4.''',
 verdict='''PPO was much faster and better. Its raw policy matched c4a's 200-sim search after ~1.4 h (−19.1 at i275) and reached −7.2 by i1473 (1.47M games), still improving by about 1 point per 200k games. It became the main line.''',
 next='''User chose "1 4 5" at 9 am on 2026-12-06 (11:06 local): ppo1 as main line, stop ppo-big/b4, gap analysis. Continued in `2026-12-06-wingspan-ppo1-anneal-final`. Variants: `2026-12-05-wingspan-ppo-entropy-sweep`, `2026-12-06-wingspan-ppo-big-b4`.''',
 sources='''- `wingspan/data.nosync/runs/ppo1/{config.json,log.jsonl,eval/}`, `runs/ppo1.out` (certain); ''' + EXPLOG + ''' (`ppo1-baseline`).
- ''' + OVN + '''; ''' + TX_C + ''' (2026-12-05 16:59, 17:58; 2026-12-06 11:06 local); memory `training-campaign.md`.''',
 results=[(D + '/runs/ppo1/config.json', 'ppo1.config.json')],
))

# ---------------------------------------------------------------- search sweep
R.append(dict(
 slug='wingspan-ppo1-search-sweep', date='2026-12-05', title='Does MCTS on top of the PPO net add strength? (ppo1 i425, 32/200/800 sims)',
 kind='arena', status='done', started='2026-12-05 ~20:15', ended='2026-12-05 20:18 (logged); 800-sim arm later', asked_by='user', recorded=REC,
 related=['2026-12-05-wingspan-ppo1-baseline', '2026-12-05-wingspan-c4a-diagnostics'],
 question='''For c4a, going from raw policy to 200 sims was worth ~+11 points. Is it the same for the PPO net? (User: "Yes, test search", 2026-12-05 20:13 local.)''',
 setup='''- `data.nosync/experiments/ppo1-search/sweep.sh` (copied to `code/`): ppo1 iteration 425 vs their net via xarena, raw policy and `mcts:N:NET,mix=0.5,greedy3=0,blas=1,fastdet=1,xp=0.3` for N = 32, 200 (100 pairs) and 800 (50 pairs); paired deals; `--beta 1 --temp 25`.''',
 rule='Logged threshold: +2 points over the raw policy.',
 results_md=entry_block(['ppo1-search-sweep']),
 verdict='''Rejected: search adds < 1 point (+0.3/+0.7/+0.5, all CIs span 0). The PPO policy is sharp (normalised entropy ~0.39), and its value head is not good enough for search to overrule it. Raw-policy PPO was our strongest agent.''',
 next='''Rechecked on the final ppo1 (i3225): +0.2 at 32 sims, +0.8 ± 0.8 at 200 (`2026-12-06-wingspan-ppo1-anneal-final`). All later PPO evals use the raw argmax policy.''',
 sources='''- ''' + EXPLOG + ''': `ppo1-search-sweep`; `wingspan/data.nosync/experiments/ppo1-search/` (`sweep.log`). Certain.
- ''' + TX_C + ''' (2026-12-05 20:13 local).''',
 code=[(X + '/ppo1-search/sweep.sh', 'sweep.sh', 'search sweep driver')],
 results=[X + '/ppo1-search/sweep.log'],
))

# ---------------------------------------------------------------- entropy sweep
R.append(dict(
 slug='wingspan-ppo-entropy-sweep', date='2026-12-05', title='PPO entropy sweep: entropy bonus 0.03 and 0.05 vs ppo1\'s 0.01',
 kind='run', status='stopped', started='2026-12-05 20:25', ended='2026-12-06 02:10', asked_by='user', recorded=REC,
 related=['2026-12-05-wingspan-ppo1-baseline'],
 question='''ppo1's evals plateaued around −13 at iterations 400–450, and its policy sharpened fast. Does a larger entropy bonus keep PPO exploring and learn faster? (User: "Yes, entropy sweep", 2026-12-05 20:22 local.)''',
 setup='''- `train/ppo.py --run ppo-e03 --ent 0.03` and `--run ppo-e05 --ent 0.05`, otherwise ppo1's config, from scratch, 6 collector threads each, alongside ppo1 (`runs/ppo-e0{3,5}/config.json`).''',
 rule='Logged threshold: +2 points over ppo1 in a 100-iteration bin.',
 results_md=entry_block(['ppo-entropy-sweep']) + '''

Eval vs their net by iteration (mean of 100-game evals per window):

''' + ppo_curve(['ppo1', 'ppo-e03', 'ppo-e05'], 100, last=725) + '''

Morning 400-game eval (''' + OVN + '''): e03 i700 −11.2 ± 1.2 (win 0.21), e05 i710 −11.3 ± 1.1 (win 0.20).''',
 verdict='''Rejected. Higher entropy keeps the policy looser (normalised entropy 0.43/0.54 vs ~0.3 at i700) but learns no faster: 0.5–1 point behind ppo1 at equal iterations.''',
 next='''Both stopped at ~i710. Don't retry larger entropy bonuses for this setup without a new reason.''',
 sources='''- `wingspan/data.nosync/runs/ppo-e0{3,5}/` (certain); ''' + EXPLOG + ''' (`ppo-entropy-sweep`); ''' + OVN + '''.
- ''' + TX_C + ''' (2026-12-05 20:22 local).''',
))

# ---------------------------------------------------------------- ppo1 vs c4a
R.append(dict(
 slug='wingspan-ppo1-vs-c4a', date='2026-12-06', title='ppo1 i750 raw policy vs c4a gen 7 (raw policy and 200-sim search)',
 kind='arena', status='done', started='2026-12-06 ~01:00', ended='2026-12-06 02:11', asked_by='agent', recorded=REC,
 related=['2026-12-05-wingspan-ppo1-baseline', '2026-12-05-wingspan-c4a-margin-target-run'],
 question='''Head-to-head without the outside net: is ppo1's raw policy really stronger than our best MCTS agent? (Part of "make sure we get as much out of tonight as possible", 2026-12-05 23:13 local.)''',
 setup='''- `data.nosync/experiments/ppo1-vs-c4a/run.sh` (copied to `code/`): `arena`, 2p core, 200 blocks, `--beta 1 --temp 25`; ppo1 i750 `policy:` vs c4a gen 7 `policy:` and vs c4a gen 7 `mcts:200` (mix 0.5, greedy3, xp 0.3).''',
 rule='none set (measurement).',
 results_md=entry_block(['ppo1-vs-c4a']),
 verdict='''PPO without search beats our best search agent: +15.9 points vs c4a's raw policy (win 0.915) and +6.3 vs its 200-sim search (win 0.656). This agrees with the xarena numbers, without the outside net.''',
 next='''Supported making ppo1 the main line.''',
 sources='''- ''' + EXPLOG + ''': `ppo1-vs-c4a`; `wingspan/data.nosync/experiments/ppo1-vs-c4a/`. Certain.''',
 code=[(X + '/ppo1-vs-c4a/run.sh', 'run.sh', 'arena driver')],
 results=[X + '/ppo1-vs-c4a/pol.summary.json', X + '/ppo1-vs-c4a/s200.summary.json'],
))

# ---------------------------------------------------------------- ppo-big / b4
R.append(dict(
 slug='wingspan-ppo-big-b4', date='2026-12-06', title='PPO variants overnight: a 512×8 net (ppo-big) and 4,000 games per iteration (ppo-b4)',
 kind='run', status='stopped', started='2026-12-06 02:10', ended='2026-12-06 11:08', asked_by='user', recorded=REC,
 related=['2026-12-05-wingspan-ppo1-baseline', '2026-12-06-wingspan-ppo4-run'],
 question='''Is net size what limits the PPO policy? Is a bigger batch per update (4,000 games, the same gradient steps per game) better per game? Overnight experiments for the 9 am discussion ("aim for everything to be wrapped up tomorrow at 9 am so we can discuss", 2026-12-05 23:13 local).''',
 setup='''- ppo-big: `--width 512 --blocks 8`, 6 threads. ppo-b4: `--games 4000`, 6 threads. Otherwise ppo1's config, from scratch (`runs/ppo-big`, `runs/ppo-b4`).
- Morning eval: `data.nosync/experiments/overnight/final_eval.sh` (copied to `code/`) at 07:30, the latest net of every ppo* run, raw policy vs their net, 200 pairs (400 games).''',
 rule='Logged threshold: +2 points over ppo1 at equal games.',
 results_md=entry_block(['ppo-big-b4-overnight']) + '''

By games trained (100-game evals, from ''' + OVN + '''):

| games trained | ppo1 | ppo-e03 | ppo-e05 | ppo-big | ppo-b4 |
|---|---|---|---|---|---|
| 0–200k | −32.0 | −30.5 | −32.3 | −27.8 | −31.9 |
| 200–400k | −16.9 | −18.2 | −18.4 | −19.0 | −19.2 |
| 400–600k | −12.5 | −13.3 | −14.3 | — | −16.9 |
| 600–800k | −11.1 | −12.1 | −11.8 | — | −13.5 |

Morning eval (400 games): ppo1 i1473 −7.2 ± 1.2; ppo-b4 i192 −12.7 ± 1.1; ppo-big i380 −15.9 ± 1.2.''',
 verdict='''No gain from size so far (level with ppo1 at equal games, 1.5× slower per iteration). 4,000 games per iteration is 1.5–4 points behind per game: fresher data per update matters more than larger batches.''',
 next='''Both stopped 11:08 (ppo-big i603, ppo-b4 i301) by the user's 9 am decision. ppo4 later used a 512×8 net anyway for long-run accuracy ("make it as big as you think is reasonable", `2026-12-06-wingspan-ppo4-run`). Report: ''' + OVN + '.',
 sources='''- `wingspan/data.nosync/runs/{ppo-big,ppo-b4}/`, `data.nosync/experiments/overnight/` (certain); ''' + EXPLOG + ''' (`ppo-big-b4-overnight`); ''' + OVN + '.',
 code=[(X + '/overnight/final_eval.sh', 'final_eval.sh', 'morning evaluation job')],
 results=[X + '/overnight/ppo-big-i00380.summary.json', X + '/overnight/ppo-b4-i00192.summary.json', X + '/overnight/ppo-e03-i00700.summary.json'],
))

# ---------------------------------------------------------------- ppo1 gap
R.append(dict(
 slug='wingspan-ppo1-gap-analysis', date='2026-12-06', title='Where ppo1 (i1700) loses its last 6 points: handover by decision group and by round',
 kind='analysis', status='done', started='2026-12-06 ~10:00', ended='2026-12-06 11:21', asked_by='user', recorded=REC,
 related=['2026-12-05-wingspan-handover-r1-ablation', '2026-12-05-wingspan-ppo1-baseline', '2026-12-06-wingspan-ppo1-anneal-final'],
 question='''Question 4 of the overnight report, chosen by the user ("1 4 5", 2026-12-06 11:06 local): does ppo1's remaining gap to their net sit in one decision type or one stage, which would point to an encoding hole?''',
 setup='''- `data.nosync/experiments/ppo1-gap/run.sh`, `analyse.py` (copied to `code/`): `xarena --handover theirs:R [--handover-frames GROUP]`, ppo1 i1700 raw policy, 300 pairs (600 games) per arm, paired deals.''',
 rule='Logged threshold: one group ≥ half the gap.',
 results_md=entry_block(['ppo1-gap-analysis']) + '''

| their net plays | margin | gain over ppo1 alone |
|---|---|---|
| nothing | −6.2 ± 1.2 | — |
| everything | 0.0 | +6.3 ± 1.3 |
| setup | −6.2 | +0.0 ± 1.1 |
| action choice | −6.2 | +0.1 ± 1.3 |
| bird play | −5.8 | +0.4 ± 0.8 |
| gathering | −4.0 | +2.2 ± 1.1 |
| egg placement only | −5.7 | +0.6 ± 0.7 |
| powers and brown offers only | −5.4 | +0.8 ± 0.8 |
| round 1 | −4.8 | +1.5 ± 1.3 |
| rounds 1–2 | −3.2 | +3.0 ± 1.3 |
| rounds 1–3 | −1.6 | +4.6 ± 1.3 |''',
 verdict='''No single group: the groups sum to +2.7 of +6.3, so most of the gap lies in how decisions fit together. It is spread evenly (~1.5 points per round); gathering is the largest single piece (+2.2). There is no sign of a localised encoding hole, so the answer was more training, not an input fix.''',
 next='''Motivated the lr anneal (`2026-12-06-wingspan-ppo1-anneal-final`), whose final gap analysis found rounds 1–2 level.''',
 sources='''- ''' + EXPLOG + ''': `ppo1-gap-analysis`; ''' + OVN + ''' (addendum); `wingspan/data.nosync/experiments/ppo1-gap/`. Certain.''',
 code=[(X + '/ppo1-gap/run.sh', 'run.sh', 'gap arms'), (X + '/ppo1-gap/analyse.py', 'analyse.py', 'gap analysis')],
))

# ---------------------------------------------------------------- ppo1 anneal + final
R.append(dict(
 slug='wingspan-ppo1-anneal-final', date='2026-12-06', title='ppo1 lr anneal 3e-4 → 3e-5 (i1714–3214) and the final evaluation (−2.0 vs their net)',
 kind='run', status='done', started='2026-12-06 11:10', ended='2026-12-06 20:34', asked_by='user', recorded=REC,
 related=['2026-12-05-wingspan-ppo1-baseline', '2026-12-06-wingspan-ppo1-gap-analysis', '2026-12-06-wingspan-birdvalue-refs'],
 question='''Does annealing the learning rate close ppo1's remaining gap? It was resumed with the whole machine after the 9 am decision. Then the final net's exact strength, the value of search on top of it, and where the gap is now. User: "check back when ppo1 finishes annealing" (12:26 local), "Stop it", "evaluate" (20:24, 20:26).''',
 setup='''- ppo1 resumed at i1714 with `--threads 12 --lr-final 3e-5 --anneal-start 1714 --anneal-iters 1500` (`config.json` "changes"); stopped 20:24 at i3232 (SIGINT).
- Final eval: `data.nosync/experiments/ppo1-annealed/` (i3225 vs their net, 200 pairs) and `ppo1-final/run.sh`, `analyse.py` (copied to `code/`): raw policy 1,000 games; search 32/200 sims paired; handover arms 600 games each.''',
 rule='none set in advance (logged decision "accept" after the fact).',
 results_md=entry_block(['ppo1-anneal', 'ppo1-final-eval']) + '''

Eval curve across the anneal (100-game evals):

''' + ppo_curve(['ppo1'], 300, last=3300),
 verdict='''Accept: −6.2 → −1.8 ± 1.2 (400 games) and −2.0 ± 1.0 (1,000 games, win 0.45, 85.8 vs 87.8). This is confounded: the anneal ran with the whole GPU and 1.5M more games, so the gain is anneal plus training. Search still adds < 1 point. Rounds 1–2 are now level; the leftover ~2 points sit mostly in rounds 3–4, but every arm's CI is ~1.3, so that is only suggestive.''',
 next='''ppo1 i3230 was used for the 2-player bird-value reference (`2026-12-06-wingspan-birdvalue-refs`). The user then dropped 2-player: "i don't really care about 2-player. my end goal is getting a ranking of birds for 4-player core" (2026-12-06 21:55) → `2026-12-06-wingspan-ppo4-run`. The PPO code was committed as `f6ebb53` and pushed at the user's request ("Push it", 2026-12-06 16:26 local).''',
 sources='''- `wingspan/data.nosync/runs/ppo1/{config.json,log.jsonl,eval/}`, `data.nosync/experiments/{ppo1-annealed,ppo1-final}/` (certain); ''' + EXPLOG + ''' (`ppo1-anneal`, `ppo1-final-eval`).
- ''' + TX_C + ''' (2026-12-06 local); memory `training-campaign.md`.''',
 code=[(X + '/ppo1-final/run.sh', 'ppo1-final_run.sh', 'final evaluation arms'), (X + '/ppo1-final/analyse.py', 'ppo1-final_analyse.py', 'final evaluation analysis')],
 results=[(X + '/ppo1-annealed/i03225.summary.json', 'i03225_vs_their_net.summary.json'), (X + '/ppo1-final/log.txt', 'ppo1-final_log.txt')],
))

# ---------------------------------------------------------------- bird value pilot
R.append(dict(
 slug='wingspan-birdvalue-pilot', date='2026-12-06', title='Bird values by randomised-deal regression: pilot on 20k 4-player core games',
 kind='pilot', status='done', started='2026-12-06 ~21:00', ended='2026-12-06 22:10', asked_by='user', recorded=REC,
 related=['2026-12-03-wingspan-bird-ratings-composite', '2026-12-06-wingspan-ppo4-run', '2026-12-06-wingspan-birdvalue-refs'],
 question='''The user's end goal: "i don't really care about 2-player. my end goal is getting a ranking of birds for 4-player core. let's investigate the best way to do that" (2026-12-06 21:55 local). Method: setup hands are dealt at random, so regressing a seat's final margin on the birds it was dealt gives a causal value per bird. Does that resolve birds from each other (spread ≫ CI) at a feasible number of games?''',
 setup='''- `tools/bird_value.py collect/rank` (committed `07227a9`, 2026-12-09; ran uncommitted), bird log from `ppo_collect` (`birds-*.jsonl`).
- Agent: the policy of v2-core-c2c gen 25 (the file is named `c2c-gen0025`; it is byte-identical to `runs/v2-core-c2c/nets/gen0025.safetensors`, the 4p core net) in every seat; 20,000 4p core games (`data.nosync/experiments/birdvalue-pilot/c2c-g25`).
- Outcome y = seat score − mean of the other seats; game-clustered CIs.''',
 rule='none written down beyond "accept if the value spread clearly exceeds the CI".',
 results_md=entry_block(['birdvalue-pilot']) + '\n\nFull ranking: `results/pilot-c2c-g25.md`.',
 verdict='''Accept the method: dealt values span +9.6 (Eastern Kingbird) to −2.2 (Canada Goose), sd 2.2 points vs a median CI of ±0.63 (reliability ~0.98) at 20k games. Blind-draw values per round are noisier. The agent is weak, so the ranking itself had to come from a strong 4p agent.''',
 next='''ppo4 (`2026-12-06-wingspan-ppo4-run`) to produce the strong agent; reference rankings (`2026-12-06-wingspan-birdvalue-refs`); final run (`2026-12-07-wingspan-final-4p-stats`).''',
 sources='''- ''' + EXPLOG + ''': `birdvalue-pilot`; `wingspan/data.nosync/birdrank/value/pilot-c2c-g25.{json,md}`. Certain.
- ''' + TX_C + ''' (2026-12-06 21:55 local); memory `training-campaign.md` (2026-12-06 22:04).''',
 results=[(BV + '/pilot-c2c-g25.md', 'pilot-c2c-g25.md')],
))

# ---------------------------------------------------------------- refs
R.append(dict(
 slug='wingspan-birdvalue-refs', date='2026-12-06', title='Reference bird-value rankings from strong 2-player agents: ppo1 (200k games) and bmboucher\'s net (100k games)',
 kind='analysis', status='done', started='2026-12-06 ~22:00', ended='2026-12-07 ~18:30 (bmb-2p complete)', asked_by='user', recorded=REC,
 related=['2026-12-06-wingspan-birdvalue-pilot', '2026-12-06-wingspan-ppo4-run', '2026-12-03-wingspan-xarena-bmboucher-calibration'],
 question='''Do strong independent agents agree on dealt-bird values, so a ranking reflects the game and not one agent's habits? The user: "compare the rankings to the net agents as well. and can we have bmboucher rank?" (2026-12-06 23:25 local).''',
 setup='''- ppo1-2p: `bird_value.py collect` with ppo1 i3230, 200,647 2p core games (`data.nosync/experiments/birdvalue-ppo1/`).
- bmb-2p: bmboucher's net, greedy, 2p self-play in their own engine via `tools/xbridge/native_birdlog.py` (committed `07227a9`; their net is 2-player only, its encoder rejects 4p), 100,000 games, 6 processes (`data.nosync/experiments/birdvalue-bmb/run.sh`, copied to `code/`). Their code is third-party (MIT) and is cited, not copied.
- `bird_value.py compare` across rankings (Spearman, top-20 overlap).''',
 rule='none set.',
 results_md=entry_block(['birdvalue-refs']) + '''

Final pairwise agreement (`data.nosync/experiments/final-4p/compare.txt`, Spearman with top-20 overlap):

| | ppo4-final | ppo1-2p | bmb-2p | pilot-c2c-g25 | old composite v2-core-c2c/gen0025 |
|---|---|---|---|---|---|
| ppo4-final | — | 0.68 (16) | 0.63 (15) | 0.48 (9) | 0.36 (7) |
| ppo1-2p | 0.68 (16) | — | 0.62 (17) | 0.46 (7) | 0.23 (6) |
| bmb-2p | 0.63 (15) | 0.62 (17) | — | 0.41 (5) | 0.15 (4) |

bmb-2p complete: 100k games, median CI ±0.40; seat order vs first player −1.26.''',
 verdict='''The two strongest 2p agents agree on the top (top-20 overlap 17/20, Spearman 0.62 when complete), with ppo1's ranking topped by Franklin's Gull +14.9 and Killdeer +14.0. The old search-preference composite agrees with neither (0.23 / 0.15), confirming it is not a value.''',
 next='''Used as references in ppo4's timeline and the final comparison (`2026-12-07-wingspan-final-4p-stats`).''',
 sources='''- ''' + EXPLOG + ''': `birdvalue-refs`; `wingspan/data.nosync/birdrank/value/{ppo1-2p,bmb-2p}.{json,md}`, `birdvalue-bmb/rank.log`, `final-4p/compare.txt`. Certain.
- ''' + TX_C + ''' (2026-12-06 23:25 local); memory `training-campaign.md` (2026-12-07 00:10).''',
 code=[(X + '/birdvalue-bmb/run.sh', 'birdvalue-bmb_run.sh', "launcher for bmboucher's net self-play bird log")],
 results=[(BV + '/ppo1-2p.md', 'ppo1-2p.md'), (BV + '/bmb-2p.md', 'bmb-2p.md'), (X + '/final-4p/compare.txt', 'compare.txt')],
))

# ---------------------------------------------------------------- ppo4
R.append(dict(
 slug='wingspan-ppo4-run', date='2026-12-06', title='ppo4: 4-player core PPO (512×8) as the agent for core bird values, with a ranking per 100 iterations',
 kind='run', status='done', started='2026-12-06 22:04', ended='2026-12-08 02:44', asked_by='user', recorded=REC,
 related=['2026-12-06-wingspan-birdvalue-pilot', '2026-12-06-wingspan-birdvalue-refs', '2026-12-07-wingspan-final-4p-stats', '2026-12-03-wingspan-v2-core-c2c-run'],
 question='''Train the strongest feasible 4-player core agent for the bird ranking. The user: "Yes, start both" (2026-12-06 22:00 local), "make it as big as you think is reasonable, i want maximal accuracy over time" (22:01), "let's save snapshots or take rankings as it goes so we can see it develop" (23:25).''',
 setup='''- `train/ppo.py --run ppo4 --players 4 --sets core --width 512 --blocks 8 --games 500` (about ppo1's records per update), otherwise ppo1's settings, from scratch, 12 threads (`runs/ppo4/config.json`). Margin = own score − mean of others; value head softmax(score/25) over seats.
- Eval every 25 iterations: `arena`, argmax policy vs 3 seats of v2-core-c2c gen 25's policy (`eval-baseline-c2c-gen0025.safetensors`), 50 blocks (200 games).
- Every iteration's bird log kept (`runs/ppo4/birdlog/`); `bird_value.py watch` ranks each 100-iteration window (`birdrank/value/ppo4-timeline.md`).
- Stopped 2026-12-07 17:39 at i1619 and resumed with lr annealed 3e-4 → 3e-5 over i1620–2420; at i2420 `tools/final_stats.py` stopped it (i2424) and froze the net.''',
 rule='none set for strength. Ranking stability was judged by window-to-window Spearman and top-5 persistence.',
 results_md=entry_block(['ppo4-anneal']) + '''

Eval vs 3× v2-core-c2c gen 25 policy (points vs baseline, mean of 200-game evals per window):

''' + ppo_curve(['ppo4'], 200) + '''

Ranking timeline (per 100-iteration window, ~40k games each; `results/ppo4-timeline.md`): agreement with the previous window 0.73–0.82 Spearman (top-20 overlap 18–20); top 3 (Franklin's Gull, Killdeer, Belted Kingfisher) unchanged from i200; median CI ±0.33 per window; vs ppo1-2p 0.61–0.72, vs bmb-2p 0.54–0.64.''',
 verdict='''Strong and stable enough: +27 vs the c2c-g25 table at i1325, ~+34 after the anneal (window 2300–2400; ~+29.5 before it). The top birds were stable from i200–800 on, long before strength plateaued. There is no outside 4p yardstick: strength is relative to a weak baseline only.''',
 next='''The frozen i2420 net produced the final 400k-game ranking and the game statistics (`2026-12-07-wingspan-final-4p-stats`).''',
 sources='''- `wingspan/data.nosync/runs/ppo4/{config.json,log.jsonl,eval/}`, `runs/ppo4.out`, `birdrank/value/ppo4-timeline.md` (certain); ''' + EXPLOG + ''' (`ppo4-anneal`).
- ''' + TX_C + ''' (2026-12-06 22:00–23:25 local); memory `training-campaign.md`; `wingspan/RUNS.md`.''',
 results=[(D + '/runs/ppo4/config.json', 'ppo4.config.json'), (BV + '/ppo4-timeline.md', 'ppo4-timeline.md')],
))

# ---------------------------------------------------------------- final 4p
R.append(dict(
 slug='wingspan-final-4p-stats', date='2026-12-07', title='Final 4-player core bird ranking (400k games) plus paired probes and game statistics from the frozen ppo4 net',
 kind='analysis', status='done', started='2026-12-07 18:29', ended='2026-12-08 ~14:00 (ranking 08:51)', asked_by='user', recorded=REC,
 related=['2026-12-06-wingspan-ppo4-run', '2026-12-06-wingspan-birdvalue-refs', '2026-12-06-wingspan-birdvalue-pilot'],
 question='''The final answer to the user's goal (a 4-player core bird ranking), and beyond birds: "once it finishes what other cool data can we get? e.g. relative value of actions? when to upgrade actions? etc" and "build out anything we will need to get all the interesting observations (still keep the files as small as possible though)." (2026-12-07 18:08, 18:10 local).''',
 setup='''- `tools/final_stats.py` (committed `07227a9`; log `data.nosync/experiments/final-4p/log.txt`, resumable state `state.json`): waits for ppo4 i2420, stops it, freezes the net, collects 400k 4p core games with the extended bird log, ranks (`ppo4-final`), runs `tools/game_stats.py` and the paired common-random-number probes (`src/bin/probe.rs` + `tools/probe_stats.py`): action, habitat, draw, dice, bonus conversions, brown powers, resource gifts (~180k probe games).
- Test of the tooling on 6k games first (logged in `final-4p-stats`).''',
 rule='none set.',
 results_md=entry_block(['final-4p-stats', 'final-4p-results']) + '''

Result files (copied): `results/ppo4-final.md` (bird values), `results/stats-ppo4-final.md` (game statistics), `results/probes-ppo4-final.md` (probes), `results/compare.txt`. Results page: https://claude.ai/artifact/QAmCe2et6ikV3y2826fMk6. Big data stays in `wingspan/data.nosync/experiments/final-4p/` (bird logs 214 MB gz, probes) and `data.nosync/birdrank/{value,stats,probes}/`.''',
 verdict='''Done. Top dealt-bird values in 4p core: Franklin's Gull +15.0, Killdeer +13.2, Belted Kingfisher +10.9, Common Raven +6.9, Chihuahuan Raven +6.9, with a median CI of ±0.11. The ranking agrees with the strong 2p references (Spearman 0.68 / 0.63). Other findings: first seat +1.19 … fourth −1.46; best bonus card Omnivore Expert +1.94; resource gifts are worth 2.6–3.4 in round 1 and 0.6–0.9 in round 4; the Gull + Killdeer pair is −11.0 (the same engine twice). All values are relative to ppo4's play style, the agent's keep-rate vs value agreement being 0.76.''',
 next='''End of the Wingspan campaign; the code was committed 2026-12-09 (`07227a9`). Work moved to Brass. Open: no outside 4p yardstick for ppo4's strength.''',
 sources='''- ''' + EXPLOG + ''': `final-4p-stats`, `final-4p-results`; `wingspan/data.nosync/experiments/final-4p/{log.txt,state.json,compare.txt}`, `data.nosync/birdrank/{value,stats,probes}/ppo4-final.*`. Certain.
- ''' + TX_C + ''' (2026-12-07 18:08–18:10 local); memory `training-campaign.md` (2026-12-07 18:30).''',
 results=[(BV + '/ppo4-final.md', 'ppo4-final.md'), (D + '/birdrank/stats/ppo4-final.md', 'stats-ppo4-final.md'), (D + '/birdrank/probes/ppo4-final.md', 'probes-ppo4-final.md'), (X + '/final-4p/compare.txt', 'compare.txt'), (X + '/final-4p/state.json', 'final_stats_state.json')],
))

if __name__ == '__main__':
    ids = [write(r) for r in R]
    print(len(ids)); print('\n'.join(ids))
