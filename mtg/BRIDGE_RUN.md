# Bridge run: draft → build → play, with rewards flowing between them

Proposal, 2026-12-18. Both computers, about 68 hours: Friday 12:00 to Monday 08:00.
Nothing here starts until it is approved.

## Goal

One agent that drafts, builds and plays FDN, trained in a loop where each layer's
reward comes from the next layer's real results:

```
draft net ──pools──► builder ──decks──► play net ──games──► scorer S ──S*──► draft reward
     ▲                                     │                                    │
     └───────────── play trains on the decks the drafters actually make ◄───────┘
```

- **Play** trains on decks drafted by the current drafters, not on 17Lands human decks.
- **S** (the deck scorer) is refitted every cycle on games the current play net
  played with those decks. Draft and build rewards come from it (`REWARDS.md` §3–5).
- **Draft** trains against S\* (the best deck its pool makes, under S).
- **Build** is the S-greedy builder that the draft layer already uses. A build net
  is only added if the cheap test E6 shows it beats that builder.

This is `REWARDS.md` §8 "Alternate", run as one loop with gates, instead of
separate runs against the 17Lands proxy.

## What we already know (2026-12-18)

| Finding | Source |
|---|---|
| Best play net: **ab3-dense-gae08 i60**, Elo +161 over the bot, 0.72 vs bot | mac-program ladder |
| The 17Lands deck model is a bad target: search decks built on it lose (0.42–0.49 under every judge) | search eval, judge check |
| Deck quality depends on the player: bot decks win 0.65 with the bot playing, 0.51 with gae08 | judge check |
| **A scorer fitted on our own games is about 8× more informative** on held-out games: log-loss gain 0.041 vs 0.005, AUC 0.66 vs 0.55 | `scorer_fit.py` on the Mac's 71 batches |
| That scorer's learning curve is flat: 77k games → AUC 0.658, 818k → 0.661. More data of this kind won't help; a richer model or fresher labels might | same |
| Long play runs plateau: gena was flat against its own past net from about iteration 300 | gena evals |

## Phase 0: cheap experiments (Friday afternoon, about 6 h)

Each has a decision written down before it runs.

| # | Experiment | Cost | Decision |
|---|---|---|---|
| E1 | Our scorer vs the 17Lands model on held-out games | done | **Passed** (above). Stop scorer-gen-a, scorer-housekeeping and the Mac program's scorer step now; the data is enough. |
| E2 | Does our scorer rank the judge-check deck sets the way real gae08 games did (bot decks ≥ search decks)? | 10 min | Fail → the scorer is wrong on decks unlike its training data; add the judge-check decks to the fit and retest before E3. |
| E3 | **Goodhart test.** Same pools, two builders (S-new vs 17Lands model), paired games played by gae08 | 1 h | S-new decks must win ≥ 0.52. Fail → S is not a safe target; fall back to plan B. |
| E4 | **Short draft run against S-new**: 60 iterations from the pretrained pick net, then real games (pools built by S-new, played by gae08) against heuristic-drafted decks | 3 h | Must reach ≥ 0.50 against the heuristic drafter's decks, the bar search failed, and predicted minus real margin ≤ 0.05. Fail → plan B. |
| E5 | Transfer: gae08 vs the bot on drafted decks vs on human decks | 30 min | Sets the play anchor numbers for the new deck distribution; nothing to decide. |
| E6 | Build net (if one trains in 1 h) vs the S-greedy builder, same pools, real games | 1–2 h | ≥ 0.52 → the loop trains a build net; otherwise S-greedy builds for the whole run. |
| E7 | Timing: s/iteration of draft PPO (Mac) and play PPO (PC) under the loop's settings | 20 min | Sets the cycle length (target 7 cycles). |
| E8 | **Dry run** of one whole cycle at 1/20 size, every periodic job and gate once | 30 min | Must finish cleanly; that is the "iteration 0" lesson. |

Code needed first (about 2 h, during the experiments):
- `tools/bridge.py`: the cycle driver, run as a trainctl job, resumable, with STOP honoured.
- A fix for `--agents` splitting `net:pick=…,play=…` on commas, so the room can run the joint agent.
- Scorer refit on a rolling window, with the checks below written into its report.

**Plan B** (if E3 or E4 fails): don't train draft against any scorer. Run play
only, on decks from the pretrained pick net and the heuristic drafter, with the
ladder checks. Spend the remaining time on a richer scorer (pairwise card terms)
offline, and test it with E3 again before any draft training.

## Phase 1: the loop (Friday evening to Monday about 06:00, about 58 h)

About 7 cycles of 8 hours. Each cycle:

1. **Decks** (Mac): the current drafters (the draft net in a share of seats, plus
   the pretrained pick net and the heuristic drafter, so the field doesn't collapse)
   draft pods. Pools are built with S_k. This makes about 20k decks.
2. **Labels** (Mac, with helpers from the PC if allowed): the current play net plays
   those decks against each other, about 8 games per deck.
3. **Refit S_k → S_{k+1}** on a rolling window of the last 2 cycles' games.
4. **Play** (PC, continuous): PPO from gae08 i60. Every collect reads the newest
   deck file, so it trains on the decks the drafters make.
5. **Draft** (Mac): PPO continues with `MTG_DECK_MODEL` = S_{k+1}.

### Checks every cycle, with pre-set rules

| Check | Rule | If it fails |
|---|---|---|
| **Ladder**: current play net vs gae08 i60 and the bot, 500 paired deals | must not drop below the previous cycle by more than its CI | play rolls back to the previous cycle's net |
| Play plateau | vs-past within the CI of 0.5 for 3 evals in a row | lower the learning rate once; if it plateaus again, freeze play for the rest of the run |
| **Draft gate**: new drafter vs the previous one and the heuristic drafter, real games played by the current play net | ≥ the previous one minus the CI | keep the previous drafter; two failures in a row freeze the draft |
| **Goodhart monitor**: S-predicted vs real margin of the new drafter's decks | gap ≤ 0.05 | stop the draft from training against S for that cycle (gap > 0.1: freeze the draft) |
| Scorer quality on the newest games (held out) | log-loss gain no lower than 80% of the previous fit's; calibration slope 0.8–1.2 | keep the previous S |
| Deck sanity (gameplay page): creatures, lands, colours, nonbasics vs 17Lands | no drift beyond the 17Lands spread without a real-game gain | flag in the report |
| Health: NaNs, refusals per 1k decisions, swap, disk | dashboard warnings | pause that layer |

Every gate decision and its numbers go to `bridge/cycles.jsonl` and the dashboard.

## Phase 2: final evaluation (Monday 06:00–08:00)

- The ladder with every cycle's play net plus all earlier nets.
- **The joint agent in a real pod**: `net:pick,build,play` in one seat vs seven
  heuristic seats, 2,000 rooms with real matches. Two references:
  - gae08 playing heuristic-drafted decks;
  - the pretrained pick net plus gae08.
- Per-card table: our GIH WR vs 17Lands, and pick rate vs ALSA (`REWARDS.md` §7).
- A one-page report with what passed, what failed and why.

## Split between the computers

| | PC (GPU) | Mac (14 threads) |
|---|---|---|
| Phase 0 | E3–E5 games, E7 timing for play | E2, E4 draft run, E6, E8; driver code |
| Phase 1 | play PPO, continuous | decks, labels, refit, draft PPO, gates |
| Phase 2 | the pod eval | the ladder, the report |

The PC is behind on code (efc0e99). Syncing it is part of Phase 0.

## What this needs from you

- Approval of this plan, including stopping the three scorer-data jobs now.
- Whether the Mac may be a collect helper for the PC's play run (it was off-limits for the night run).

## Phase 0 results (2026-12-18, approved and started)

| # | Result |
|---|---|
| E1 | Passed: S0 (fitted on the Mac's 71 scorer batches, C 0.1) has held-out AUC 0.66 vs the 17Lands model's 0.55. The scorer-data jobs are stopped. |
| E2 | Passed: S0 predicts the judge-check deck sets within about 0.02 of their real gae08 results (bot decks 0.504 vs 0.505); the 17Lands model had the direction wrong. |
| E3 | Passed: search drafting against S0, judged by gae08, beats the pretrained drafter **0.649** (sims8) and **0.677** (sims32), ±0.013. Predicted margins +0.134 / +0.164 vs real +0.149 / +0.177. Against the 17Lands model the same search won 0.47–0.49. |
| E4 | Folded into cycle 0: bridge-draft (PPO from the pretrained pick net, scored by S0) started 11:42; the cycle-0 gate is its test. |
| E5, E6 | Skipped: E5 is covered by the cycle play checks, and a build net is not in this run (S-greedy builds throughout). |
| E7 | Draft PPO 15–22 s/iteration (Mac); play PPO 72 s/iteration (PC); a label batch (3,200 decks, about 12,800 games) about 8.5 min. Cycle: 8 label batches + 400 draft iterations + gates, about 3 h. |
| E8 | Passed: one dry cycle at small size (mtg/data.nosync/bridge-dry) ran every step; two JSON bugs fixed. |

Running from 12:09: the Mac job `bridge` (mtg/tools/bridge.py, config mtg/data.nosync/bridge/config.json); the Mac draft run `bridge-draft`; the PC play run `bridge-play`, with `bridge-pull` refreshing its decks every 20 min. Decisions go to mtg/data.nosync/bridge/cycles.jsonl. Phase 2 (the final evaluation) is still to be written before Monday 06:00.

## Weekend run (from Friday 2026-12-18 evening): what changes

Paused 13:40 Friday over SSD wear; resumes as below once approved.

**Fixed since the pause**
- SSD: training records on a RAM disk (Mac) / temporary files (PC), state.pt every 10 iterations (50db813). Mac measured 44 → 1 MB/s; PC measured before it resumes.
- Overload: cycle 0 ran 5x slow because E3 and a free-running bridge-draft shared the Mac with the labels. The driver already runs labels, then draft, then gates, one at a time; nothing else may run on the Mac during the loop (the dashboard's slowdown alarm will show it).
- Search no longer needs the leak: MTG_SEARCH_OPP=profile infers the other seats from wheels and signals (9a7fce4).

**Cycle (Mac, one thing at a time)**: labels 8 batches (~70 min) → refit (~5 min) → draft PPO 400 iterations (~90 min) → gates (~45 min): about 3.5 h, so about 15 cycles by Monday 06:00. Play PPO runs on the PC throughout; each cycle pulls its newest net and gates it.

**Pre-set decisions**
| When | Check | Rule |
|---|---|---|
| Fri ~22:00 | Search arms, sims 8, S0, real games vs pretrained decks: blind / profile / leak | profile ≥ blind + CI and ≥ 0.55 → search-profile becomes a tracked drafter: measured in every gate (one extra arm, ~15 min) and in the final eval. Profile ≤ 0.52 → the 64.9% was the leak; search is dropped from this run. |
| End of cycle 0 (~3 h) | bridge-draft (iteration ~650) vs the pretrained drafter and vs heuristic decks | The existing draft gate. Two rejections in a row → draft frozen, Plan B (play only, scorer work offline). |
| Every cycle | Goodhart: predicted vs real margin of the new drafter's decks | > 0.05: no draft training against S that cycle; > 0.1: freeze the draft. |
| Every cycle | Ladder, play plateau, scorer quality | As above (Phase 1 table). |

**Not in this run**: distilling search into the pick net (training the net on search's picks). If search-profile clearly beats the trained drafter by Sunday, that is the next run's main line.

**Final evaluation (Monday 06:00–08:00)** as in Phase 2, plus: the best drafter (net or search-profile, never leak) in a real pod with the final play net; every gate's numbers in one table; the report.

## Result (2026-12-21)

The run ended Sunday 12-20 11:21 with both layers frozen; the final evaluation and analysis are in `BRIDGE_FINAL_REPORT.md`.
