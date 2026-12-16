# Brass training plan (proposed 2026-12-09, not started)

Two planners worked independently from three research reports. The plan below is what they agreed on, with
the few points where they differed. The full material is in [planning/](planning/):

- `lessons_repo.md`: what worked and failed for Wingspan and Tzolk'in, checked against the run logs.
- `lessons_history.md`: lessons from past conversations.
- `lessons_external.md`: other people's Brass AIs and the methods they used.
- `proposal_A.md` and `proposal_B.md`: the two independent proposals.

Requirements:
- Strength first, with enough interpretability to see which industries it likes and why.
- Start with 2 players, and keep the design flexible enough for a model per player count later.
- Small files.
- Pure self-play: other people's code, weights and games are used for comparison only.

## Where both planners agree

1. **Start with policy-only PPO**, ported from Wingspan's ppo1 recipe (clip 0.2, 3 epochs, 1,000 games per
   iteration, entropy 0.01, learning-rate anneal at the plateau). Train from scratch, with no imitation.
2. **Expect search to matter more than it did in Wingspan.** Brass's board, markets and discards are
   public, so it is closer to Tzolk'in, where search paid. Test this on a schedule rather than assuming
   it either way:
   - a cheap predictor in stage 1;
   - a pre-set threshold test at the PPO plateau (Gumbel search vs the raw policy on paired deals).

   If search passes, switch to expert iteration, with search targets as the main policy loss and not a
   ~2% side term. Search runs at turn-level decisions only; the policy plays the sub-decisions.
3. **Reward: linear final VP margin.** No win blend. At 3–4p this generalises to own VP minus the mean of
   the others.
4. **Critic** may see the opponent's hand through a critic-only input, so the policy can never see it.
   A public value head is trained alongside it, for search and explanations.
5. **Auxiliary heads wired from day one**: final VP split by source (links plus 6 industries, per era),
   Canal-end margin, and income and money. These need a small VP-by-source tally in the engine.
6. **Observation**: about 2,000–2,500 seat-relative features padded to 4 seats. It includes connectivity
   features the engine computes (network membership, merchant reachability per good, coal distance,
   beer reachable) and exact counts of unseen cards. Net: 256×6 residual MLP.
7. **Actions**: a fixed table of about 600–850 action ids with a mask, not a candidate scorer. None of
   the three outside Brass projects that used candidate scorers broke past a plateau.
8. **Greedy bot** (≤ half a day): scores moves by "VP margin if the era ended now". It is a fixed floor
   and anchor, and never a teacher.
9. **Evaluation**: VP margin with 95% CIs on paired, seat-swapped deals. Opponents:
   - a frozen panel of checkpoints;
   - search-amplified self-play;
   - an "exploiter" PPO trained against the frozen champion, which self-play can't saturate.

   Promote a champion only when the CI's lower bound is above 0. Drift pauses the run for the user.
10. **Storage: keep games, not tensors.** Each game is stored as its chance outcomes plus action ids,
    zstd-compressed, at about 300–450 bytes per 2p game. That is about 3–5 GB per run and under 20 GB
    for the whole project. Games replay exactly, so encoder and net changes become offline A/Bs.
11. **Interpretability** is computed from the stored games:
    - industry-preference stats over training;
    - natural experiments on randomly dealt opening hands and merchant layouts;
    - ablation arenas (ban an industry, or Loan/Scout, and measure the VP cost);
    - the VP-by-source heads;
    - a per-move explainer.
12. **Pre-flight, about a day, before any long run.** Version stamps with a hash test, action-id
    round-trip and uniqueness tests, hidden-information leakage tests, Rust/PyTorch inference parity,
    replay determinism, a reward audit, measured throughput, a measured noise floor, and a cold review
    of the trainer. Long runs go under launchd in `brass/data.nosync`.

## Where they differ (my pick in bold)

| Point | A | B | Pick |
|---|---|---|---|
| Build action ids | Split Build into (slot, industry), then a card choice; needs an engine change | Key Build by (slot, industry, card class). That identifies the card exactly with no engine change | **B**: same expressiveness, no rules change |
| Critic baseline | Plain critic | Critic learns a residual on top of "margin if the era ended now", computed exactly by the engine. With γ=1 this doesn't change the optimal policy | **B**, as a stage-1 A/B (cheap to test) |
| Past opponents in training | Pool of frozen checkpoints | 20% of games vs one past net (as Wingspan) | **A**: BrassZero saw later checkpoints get weaker |
| Search-switch threshold | 64 sims, ≥ +4 VP with the CI's lower bound > +2 | 128 sims, ≥ +4 VP with the CI excluding 0; hybrid at ≥ 30% search labels | Choose at D0; either works |
| Stage-1 search predictor | How much of the final-margin variance a mid-Canal position explains | Whether policy rollouts separate the top moves at 500 states | Both are cheap; run both |
| Extra auxiliary head | Guess the opponent's hand | none | Skip at first |

## Stages

| Stage | What | Estimate |
|---|---|---|
| D0 | Your decisions (below) | — |
| 1 | Build infrastructure, pre-flight checks, greedy bot, measurements, a ~300-iteration pilot | ~2 days dev, ~4–8 h compute |
| D1 | You review the pilot | — |
| 2 | Main 2p PPO run | 24–48 h |
| D2 | Search test, exploiter probe, analysis by era | ~4 h |
| 3 | Expert iteration (if search passed) or a second PPO seed | ~3 days or ~1–2 days |
| 4 | Interpretability batch | ~4 h compute, ~1 day analysis |
| 5 | 3p and 4p models (BrassZero as a benchmark only) | your decision |

Early abort rule: if by pilot iteration 300 Pass/Loan/Scout is still over 20% of actions, or the net
doesn't beat the greedy bot, audit the pipeline before touching any hyperparameters.

All times are estimates until stage 1 measures them.

## Decisions for you (D0)
1. Approve the plan and start stage 1.
2. Ruling 6 (rail-link coal distance). First measure how often the readings differ (one fuzz run), then pick.
3. The search-switch threshold.
4. Later, at stage 5: the 4p objective (margin vs the mean of the others, or vs the best other).
