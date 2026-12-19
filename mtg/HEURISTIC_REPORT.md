# Heuristic lab: overnight report (2026-12-19)

Mac jobs (all trainctl):
- `heur-lab-sp`: FDN self-play;
- `heur-lab-r2`, `heur-lab-r2b`: drafting arms;
- `heur-lab-r3`: DSK and KTK self-play.

About 400k games in total. The bridge moved to the PC and is running there (see the end).

## Bottom line

1. **Card values learned only from our own games already reach about three-quarters of the human bar.**
   - Humans' own pick order (17Lands ATA) agrees with 17Lands GIH win rate at Spearman 0.71.
   - With no human data at all, card values measured in self-play reach:
     - **0.53** with phase as the player (0.56 when combined with the play net's), on FDN;
     - **0.61** with phase as the player on KTK.
   - Text-only evaluators stall at 0.23–0.37.
2. **What wins is values that fit the player who pilots the deck, not values that fit humans.**
   - Our heuristic, drafting with values measured from its own games, beats the standard heuristic **71.5%** of the time.
   - Drafting with true 17Lands win rates, it *loses*: 36–40%.
   - The player can't use what humans value: tricks, cheap interaction, planeswalkers.
3. **The weak link is play, not card evaluation.**
   - The cards self-play underrates are exactly the ones that need skill to use.
   - On DSK, a set full of instants, self-play agreement collapses to about 0.1.
   - Phase's play is about 8 points better than ours on identical decks, without cheating.
4. **Recommendation: yes, start from a new heuristic now.** But build it as a loop, not a fixed table:
   - phase's fair search for play;
   - card values re-measured from that player's own games;
   - our builder with quotas.
   - Spend most of the effort on play. See "What to do next".

## Yardsticks (17Lands used only to measure, never fitted)

Spearman correlation of each evaluator's card ranking with 17Lands GIH win rate. Second column: correlation with human pick order (ATA). FDN 277 cards; 95% bootstrap CI about ±0.10.

| Evaluator (no human data unless marked) | FDN vs GIH | FDN vs human picks | Other sets vs GIH |
|---|---|---|---|
| *Human pick order (17Lands ATA), the bar* | *0.71* | — | DSK 0.71, KTK 0.68 |
| *Our bridge deck scorer S (learned from our games; the decks it learned from were drafted partly by the pick net, which was pretrained on human picks)* | 0.52 | 0.40 | — |
| **Self-play, phase fair play, improvement-when-drawn** | **0.53** | **0.51** | **KTK 0.61**, DSK 0.10 |
| Self-play, play net, improvement-when-drawn | 0.54 | 0.40 | — |
| Self-play, play net + phase (rank mean) | 0.56 | 0.48 | — |
| Self-play, our heuristic | 0.23 | 0.26 | KTK 0.49, DSK 0.13 |
| Phase's card evaluator | 0.37 | 0.42 | — |
| Our current `card_value` | 0.31 | 0.49 | — |
| rules2: hand-written from card text, frozen before measuring | 0.35 | 0.28 | DSK 0.23, KTK 0.35, KHM 0.27 |
| Text model fitted to self-play (10-fold CV) | 0.19–0.25 | about 0.3 | — |
| Text model fitted on other sets, tested on an unseen set | — | — | 0.0–0.33 |
| rules2 re-weighted by self-play | 0.15–0.30 | — | worse than rules2 everywhere |
| Baselines: is-creature / mana value | 0.14 / 0.07 | — | — |

### Reading the self-play numbers
- **Reliable.** Self-play numbers from two halves of the games agree at 0.98. Two different strong players agree with each other at 0.74.
- **The ceiling is the player, not the sample size:**
  - heuristic 0.23 → play net 0.54 → phase 0.53, on the same set;
  - KTK, a simpler set with more on-board play: 0.61;
  - DSK, full of tricks and with 89% engine coverage: about 0.1.
- **Biggest underrated cards** (FDN, play net + phase): Chandra, Kaito, Vivien Reid (planeswalkers), Burst Lightning, Day of Judgment, Valkyrie's Call.
- **Biggest overrated cards:** big plain bodies such as Shivan Dragon, Juggernaut, Grappling Kraken and Quilled Greatwurm.
- **DSK's worst-rated cards** are removal and tricks humans rate well: Get Out, Turn Inside Out, Vengeful Possession, Untimely Malfunction.
- Together these lists are a to-do list for play.

### Text-only (the user's ideal)
- My frozen hand-written rules reading only phase's parsed card text reach 0.23–0.35 on four sets. That's real signal, about phase-evaluator level, but far from 0.71.
- Learned text models did not beat the hand rules. They also generalise badly to unseen sets, with only about 230 cards per set to learn from.
- **Verdict:** text is a prior for brand-new sets and cubes, not the main source of card values.

## Do better values win games? Drafting arms

1500 pods per arm, 4 seats using the arm's values against 4 seats of the standard heuristic. Our heuristic plays every game. About 11k games per arm, ±0.9 points.

| Arm | Win rate | Notes |
|---|---|---|
| **Values from heuristic self-play** | **71.3%** | 71.5% with build quotas |
| Values from text model fitted to heuristic self-play | 63.4% | text-only at draft time |
| Values from play net + phase self-play | 64.3% | |
| Values from phase / play-net self-play | 56–61% | improvement-when-drawn beats GIH by 3–4 points |
| Build quotas only (16 creatures, 5 two-drops, lands by curve) | 52.0% | quotas alone help a little |
| Phase's card evaluator | 39.6% | |
| rules2 (text) | 36–39% | |
| **17Lands GIH (measurement only)** | **36–40%** | first run 29% was a land bug, fixed |

### The land bug
My new `values=` option let lands take the file's value. The 17Lands arm then built 19-land decks. Re-run with lands left on the old values: still 36–40%.

The code fix in `heuristic.rs` (values never apply to lands) isn't built yet. Do it at the next build.

### Reading this
- The test asks "which values does *this player* win with?" Human values lose because our heuristic can't play tricks and loses to evasive and interactive cards less often than humans do.
- **This is the key design rule:** the drafter's values must come from (or be re-measured for) the player that will pilot the deck. A fixed human-like table would *hurt* until play catches up.
- The 71% is not over-fitted to deals: values came from seed 1001 games, arms used seed 3003. It is specific to FDN and to that player.

## Phase's AI: what to salvage, what to drop

### Keep
- **Play search,** with our determinization fix: `phase:…:play=K` hides opponents' hidden cards and resamples them.
  - Fair play beats our heuristic player on identical decks (40 pods each, about 320 games, ±5.4 points):
    - by match: 55.4% (K=1);
    - by game: 58.2% (K=1), 58.5% (K=4).
  - Cheating with perfect information: 57.0% by match, 60.4% by game. So hiding the hidden cards costs only about 2 points, within noise, and the strength is real.
  - Cost: about 25 s per room per thread, against about 2 s for our heuristic. Use it as a teacher and a baseline, not for bulk self-play.
- **Candidate generation, policies, and `ai_tune`** (a genetic tuner of EvalWeights etc.). Worth running on Limited decks: phase tunes on constructed.
- **Its deck-building curve habits:** 6.5–6.9 two-drops per deck, fewer 6+ drops.

### Drop
- **Its draft scorer:**
  - hand-set DraftWeights;
  - gives Stab and pump spells 0 and Seismic Rupture 9.4;
  - agrees 0.37 with 17Lands;
  - drafting with it loses 40% to ours.
- **Its splash-happy builder:** 127 of 160 decks splashed gold cards off one basic per colour.
- **The Mirrodin/Kamigawa draft profiles:** hand-written by one contributor ("Dsteele", phase PRs #10535 and #10761, November 2026), not used for FDN.

### Phase as a baseline
Done, per the standing rule. `phase:hard:play=1` (fair) is now in every test, and memory `phase-ai-baseline.md` records the rule.

## What to do next

### Start now
**"Self-consistent heuristic" v1.**
1. Player: phase fair search (K=1) where speed allows; otherwise our heuristic player, until the play net passes phase.
2. Values: re-measure improvement-when-drawn from that player's own self-play, then re-draft. Iterate 3–4 rounds, measuring pod win rate each round, until values and win rate stop moving (a fixed point).
3. Builder: our builder plus quotas, with the land fix.
4. Gate every round against both the standard heuristic and phase, with no-leak arms only.

This is the bridge idea (S, the deck scorer), but with an explicit per-card value table you can read. It needs no human data.

### Long-term experiments, in order of expected value
1. **Distil phase's fair search into the play net,** then let the net surpass it with RL.
   - Play is the bottleneck in all three tests tonight.
   - Measure by pod win rate and by whether the "underrated" list (planeswalkers, burn, sweepers, tricks) starts winning in self-play.
2. **Play-skill probes:** targeted rooms where the only difference is one card class (cheap removal, instant-speed tricks, planeswalkers). Score the player by how much of that class's human-measured value it captures.
   - A direct "is play getting smarter" metric that uses 17Lands only as a yardstick.
3. **Fixed-point values across players:** heuristic → play net → phase → net+RL. Track agreement with 17Lands per round.
   - Tonight's prediction: it climbs from 0.23 toward 0.6+ as the player improves.
   - If it does, that's the strongest evidence we're learning what humans know without being told.
4. **Text prior for new sets:** keep rules2 (frozen) as round-0 values for any set or cube with no games yet, then replace it with self-play values as games accrue.
   - Check on KHM and an older set that rules2 round 0 converges faster than `card_value` round 0.
5. **`ai_tune` on Limited:** genetic tuning of phase's EvalWeights with paired deals and an SPRT stop on FDN decks, judged against the K=1 fair baseline.
6. **DSK coverage:** a set where self-play disagrees with humans at about 0.1 is a useful canary for play bugs and missing cards. Revisit once the engine queue reaches DSK.

### Don't bother
- More text feature engineering.
- Fitting DraftWeights to human data.
- Splash logic: the players can't support it yet.

## Bridge
- Moved to the PC at 02:40 in sequential mode, one heavy job at a time; the Mac's copies are marked PC-owned.
- Cycle 1's draft step ran, bridge-draft iterations 657 → 1063. At 06:40 the bridge was in cycle 2's play-net training (bridge-play at iteration 961).
- The end is still Mon 2026-12-21 06:00, and the final eval (with its no-leak arm) is mine to write.

## Files
- Code:
  - `mtg/tools/{text_value,selfplay_gih,l17_gih,lab_job,values_file}.py`;
  - `heuristic[:values=PATH][:creatures=N][:twos=N][:lands=curve]`;
  - `phase[:play=K][:hdraft]`.
- Data, not committed: `mtg/data.nosync/heur-lab/`:
  - `sp/`, `r2/`, `r3/`: rooms and per-card stats;
  - `values/`: drafting value files;
  - `text-report.json`, `report-loso.json`.
