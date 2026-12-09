# External lessons: Brass AI efforts and self-play methods for multiplayer imperfect-information games

Compiled 2026-12-08. Scope: (1) existing Brass AI work, (2) self-play methods that fit Brass-like games on one M4 Pro, (3) value targets for 3-4 player point games.

**Ground rule from the user:** compare against these, never use their code, weights or game records in our system. Several projects below are AGPL-3.0 (copyleft) and some vendor each other's code, so even "just a peek at the engine" is a provenance risk. Read docs and reports only; do not copy code, data schemas or weights. A bot may be used as an external benchmark opponent only through an isolated harness, and only for measurement.

Link note: the Brass project, BrassZero, DouZero, PerfectDou, Suphx, Petosa, Gumbel (ICLR page), Student of Games, PyTAG, TAG, Deep Catan, 7 Wonders Duel, Ticket to Ride and Splendor links were opened or returned by search during this research. The IS-MCTS (IEEE 6203567), Long et al. AAAI, Nijssen & Winands, Polygames, ReBeL, Diplomacy, Stochastic MuZero, KataGo and OpenReview IDs were written from memory and should be checked before anyone cites them.

Evidence labels used below:
- **Strong**: peer-reviewed or widely replicated, with controlled experiments.
- **Moderate**: a credible single source with real experiments but limited replication, or a preprint.
- **Weak**: self-reported hobby or project docs, small samples, no external check.
- **Inference**: my own reasoning, not a finding from a source.

---

## 1. Existing Brass AI efforts

### 1.1 BrassZero (script-amv): PPO self-play with a GNN policy, 4 players
- Links: https://github.com/script-amv/brasszero , weights at https://huggingface.co/brasszero/brasszero-ppo , game records at https://huggingface.co/datasets/brasszero/brasszero-games (CC BY 4.0, **do not use**). Code and weights are Apache-2.0.
- **Approach:** a Rust rules engine described as "verified", with differential adapters. The policy is a graph network (390k params, 2 message-passing rounds) with recurrent memory of public events, and it sees only its own observation plus public events. Training is PPO self-play. Updates 0-688 used a league of frozen opponents. Later branches tried "critic and score-reward treatments" and a separate critic. One variant used 8 games per update. The exported value head is marked "not to be used for search", which suggests the critic was never good enough to drive search.
- **Strength claims:** checkpoint 788 vs 3x Greedy (rule-based) won 31/32 sole firsts, mean 52 VP (the README says 32/32). Checkpoint 843 vs 3x Greedy won 63/64, with mean place 1.02. Against a fixed trio of its own earlier checkpoints, 843 got 35/64 firsts. Matched deals rotate all four seats, and the paired comparisons report 95% CIs. Mean self-play score rose from 7.7 to 63.5 VP. The Pass share fell from 29.9% to 1.1%.
- **What they found hard:**
  - Later is not better. Update 1919 was clearly weaker than 843 (-14 VP, CI excludes 0), which suggests non-monotonic progress and drift in PPO self-play.
  - Beating Greedy saturates fast (63/64), so it says little. Only checkpoint-vs-checkpoint tables discriminate.
  - Run-to-run variance is unmeasured (one seed per study), and human strength is unmeasured.
  - Absolute scores (about 50-70 VP mean) look low next to what human games typically produce. That reading is Inference, and I could not find a reliable source for typical human 4p scores.
- **Compute:** not stated.
- **Evidence:** Weak to moderate. The evaluation hygiene is unusually careful for a hobby project, but samples are small and only one run was made per study.
- **Benchmark use:** a possible external opponent. You would need to run their released code and checkpoint in a sandbox and bridge their engine's observation format to ours (rule differences are a risk). Comparison only.

### 1.2 riverside234/brass-birmingham-ai: Gumbel IS-MCTS with a neural net, PPO+PPG, a search teacher, and a Steam game patch, 4 players
- Link: https://github.com/riverside234/brass-birmingham-ai . The repo is MIT, but components are AGPL. Its rules are imported from Yuiffy's AGPL engine, which forks artyom-morozov/fast_brass. Results archive: https://github.com/riverside234/ai-training-results
- **Approach** (the most complete design found):
  - **Search:** Gumbel information-set MCTS. It determinizes by sampling unknown hands and deck order from the remaining pool. Each simulated player acts from its own observation. Sequential halving runs at the root. Backups carry a 4-vector of values. The two actions of a turn share one search budget.
  - **Network:** a 512-wide, 8-block residual MLP trunk plus per-action entity features. A shared scorer handles variable legal-action sets (candidate encoder + scorer, not a fixed action head). The critic predicts win share, placement, VP and remaining utility for every seat.
  - **Training:**
    1. Heuristic demonstrations bootstrap the policy (imitation).
    2. PPO runs on self-play mixed with frozen checkpoints and a bank of six heuristic "personality" opponents.
    3. A separate PPG phase fits the critic.
    4. A Rust search teacher (16 long searches of 640 sims and 49 short searches of 96 sims per table) provides distillation targets.
  - **Reward:** a utility mixing win share, placement and VP, plus an insolvency penalty.
  - **Evaluation:** a Plackett-Luce rating fit to finishing orders, with seat rotation and bootstrap CIs. The g1760 report used 22,528 games.
- **Hardware:** an RTX lab server for training and a laptop CPU for play. 229 s per iteration, about 320 PPO games plus 32 teacher tables per iteration.
- **What they found hard** (from their own g2910 review, https://github.com/riverside234/brass-birmingham-ai/blob/main/ai-research/training/TRAINING_IMPROVEMENT_PLAN_G2910.md):
  - Progress is slow, then plateaus. The rating rose from 60-75 to about 150 PL points over roughly 1,300 generations, was flat after about g2690, and swung by ±30-50.
  - The search teacher barely moved the policy. Only about 1,000 labels per iteration were collected, its share of policy movement was about 2%, and changing the distillation weight from 0.10 to 0.30 made no difference.
  - The critic learns little from one noisy terminal outcome per seat. More value steps did not help on held-out games.
  - Their planned fixes: train win and utility on 50/50 final outcome and bootstrapped return, raise the total-VP weight, add separate Canal and Rail auxiliary heads, and validate on more games.
  - About 25% of wall time was idle or protocol overhead between Python and the game worker.
- Heuristic-bot tuning was noisy too. 12-game screens gave 5-7 vs 7-5 results that could not separate candidates.
- **Evidence:** Weak to moderate. The project is very detailed and honest about failures, but it is AI-assisted with sprawling docs, and no human-strength measurement exists. Its stated goal, "new Easy measurably stronger than the original Hard", is listed as a target, not an achieved result.
- **Useful fact:** the official digital game's built-in AI ("legacy Hard") is a hand-written rule system ("single winning-rule decision"), according to their inspection.

### 1.3 Yuiffy/brass-birmingham-daiyu-ai: neural PUCT over determinizations, expert iteration, human-prior blending, 2-4 players
- Links: https://github.com/Yuiffy/brass-birmingham-daiyu-ai (AGPL-3.0, fork of https://github.com/artyom-morozov/fast_brass ), methodology at https://github.com/Yuiffy/brass-birmingham-daiyu-ai/blob/main/docs/training-methodology.md . A web demo is at https://brass-birmingham-daiyu-ai.vercel.app/
- **Approach:**
  - Batched neural PUCT over hidden-information determinizations, using a Rust engine and a PyTorch policy/value network.
  - Expert iteration with replay and human-replay shards.
  - "Human-prior-guided self-play" blends strategy-guide priors into root PUCT.
  - Best-of-N rejection sampling keeps only healthy, high-scoring trajectories.
  - The deployed AI is a frozen value net plus a hand-coded strategy (20% / 80% blend) doing two-step lookahead.
- **Compute:** one RTX 5080 (16 GB). Throughput was only about 9 positions/s with 4 workers at 256 searches, so the data volume is tiny: training sets of 40 games / 3,160 positions.
- **Lessons they recorded** (useful even though the sample sizes are small):
  - A map-aware hand-written strategy prior had the largest effect. The mean went from single digits to 42-55 VP at 64-256 searches, and it cut zero-score games. Without priors, small-budget search played degenerate games.
  - Better policy top-1 accuracy (26.9%) did not mean stronger play (25.75 VP).
  - Better value loss did not mean stronger play either (63.4 vs 66.8 VP).
  - Bigger or separated towers did not help before targets were fixed.
  - "A point estimate is not promotion evidence." Many candidates with positive win rates had a paired 95% lower bound below 0.
  - Promotion should use a funnel of gates: rules integrity, then a search-only pilot, then a data pilot, then a locked absolute-quality gate, then direct head-to-head.
- **Evidence:** Weak. The samples are tiny (8-game gates), rules changed during the project, and its own docs say no claims transfer between its JS and Rust engines.
- **Benchmark use:** the web demo AI could serve as a human-in-the-loop sanity opponent. Not suitable for automated matches.

### 1.4 Other GitHub Brass projects (minor)
- **robert-ptr/Brass_MCTS:** Python UCT with random rollouts, aimed at maximizing points. A student project with no strength results.
- **DixonScott/brass-ai:** Python engine, work in progress, no AI yet.
- **lpopov101/brassbot, jgilles23/brass:** engines or simulators, no docs.
- **Quasrain-Coder/BrassBirmingham:** TypeScript engine with LLM (Claude tool-use) seats and a heuristic fallback.
- **npow/brass-birmingham:** hotseat UI.
- **artyom-morozov/fast_brass:** a Rust engine with PyO3 bindings (AGPL).
- **danielhlima/mautoma-brass-lancashire:** an automa for Lancashire.
- **Evidence:** none on strength.

### 1.5 Official and commercial digital versions
- **Brass: Birmingham (Steam / mobile):** developer Cublo, publisher Phalanx. Early access 2021-06-28, release 2021-12-01. Steam reviews are Mixed (58% of 662). The store page says it is "no longer available on the Steam store": https://store.steampowered.com/app/1287920 . The AI is rule-based (see riverside234's inspection). Reviewers call it "often too easy to beat" (secondary aggregator, weak). No documentation of how it works was found.
- **Original Brass (Lancashire) app**, Steam 677650 / iOS: https://store.steampowered.com/app/677650 . It has "AI opponent (2 levels)". A 2015 forum thread calls it "very weak": https://toucharcade.com/community/threads/275441 . A Meadow Party review also flags the weak AI.
- **Board Game Arena:** Brass: Lancashire is on BGA ( https://en.boardgamearena.com/gamepanel?game=brasslancashire ). I could not confirm Birmingham on BGA. BGA games generally have no bots, so there are no BGA bots to benchmark.
- **Tabletopia / TTS:** no automation, no bots.
- **Academic papers specifically on Brass:** none found (searched arXiv, Scholar-style queries). **Evidence:** a negative search result, moderate confidence.

### 1.6 Takeaways from the Brass efforts (Inference)
- Three independent 2026 projects converged on the same building blocks:
  - a Rust engine
  - a variable-action scorer (candidate encoder + scorer) rather than a fixed action head
  - 4-seat value vectors
  - determinization-based search (PUCT or Gumbel IS-MCTS) or PPO self-play
  - evaluation on matched or rotated deals
- None has demonstrated human-expert strength. All hit plateaus or non-monotonic progress, and all found the value/critic hard to learn from terminal outcomes alone.
- Pure policy PPO (BrassZero) reached about 60-70 VP self-play means. Search plus priors was needed to avoid degenerate play at low budgets (Daiyu). A search teacher that is only weakly distilled adds little (riverside).
- Beating a Greedy bot is quickly saturated. Use checkpoint pools and Plackett-Luce or TrueSkill ratings.

---

## 2. Self-play methods for games like Brass

Brass properties that matter here:
- 2-4 players, general-sum in practice (kingmaking)
- hidden hands and a shuffled deck, but most state is public and hidden-info effects are moderate
- long horizon: about 140-230 decisions, delayed scoring at era ends
- large, structured, variable action sets
- a fast engine: 300-600 random games/s/core

### 2.1 AlphaZero-style search + learning with determinization / IS-MCTS
- **IS-MCTS:**
  - Cowling, Powley & Whitehouse 2012, "Information Set Monte Carlo Tree Search", IEEE TCIAIG: https://ieeexplore.ieee.org/document/6203567 . It shares one tree across determinizations, which avoids the cost of many separate trees. Known weaknesses of determinization are strategy fusion and non-locality: Frank & Basin 1998; Long et al. 2010, "Understanding the success of perfect information Monte Carlo sampling" (AAAI): https://ojs.aaai.org/index.php/AAAI/article/view/7562 .
  - Long et al. show determinization (PIMC) works well when the game has low "leaf correlation / disambiguation" problems, i.e. when hidden info gets revealed gradually and matters less than public state. Brass is plausibly in that regime: hands mostly constrain location choice, and the board is public. **Evidence:** strong for the theory; the Brass applicability is Inference.
- **Multiplayer AlphaZero:** Petosa & Balch 2019, https://arxiv.org/abs/1910.13012 . It uses a value vector per player and max-n-style backup, and it beats pure MCTS on small 3-player games. **Evidence:** moderate (toy games only).
- **Multiplayer MCTS backup rules:** Nijssen & Winands compared max-n, paranoid and Best-Reply Search in multiplayer MCTS ( https://dke.maastrichtuniversity.nl/m.winands/documents/multiplayermcts.pdf ). No single rule dominates, and paranoid/BRS sometimes beat max-n. Max-n with a vector value is the standard choice with a learned value. **Evidence:** moderate.
- **Polygames** (Cazenave et al. 2020, https://arxiv.org/abs/2001.09832 ) and **Deep Catan** (Driss & Cazenave, https://www.lamsade.dauphine.fr/~cazenave/papers/DeepCatan.pdf ). Deep Catan does expert iteration for 4-player Catan, with a value net predicting 4-player win probabilities trained from MCTS root win rates. Gains were modest: an improved MCTS won about 35% vs a 25% baseline in 200-game matches. It explicitly argues the 4p game differs from the 2p game, so train on the target player count. **Evidence:** weak to moderate.

### 2.2 Gumbel AlphaZero / MuZero (few simulations)
- Danihelka et al. 2022, ICLR, "Policy improvement by planning with Gumbel": https://openreview.net/forum?id=bERaNdoegnO
- It samples root actions without replacement (Gumbel-top-k), uses sequential halving, and builds the policy target from completed Q-values instead of visit counts. It guarantees policy improvement even with very few simulations: n=2-16 works, whereas plain AlphaZero fails at low n. **Evidence:** strong (Go, chess, Atari). Replicated in MiniZero ( https://arxiv.org/abs/2310.11305 ), which found Gumbel helps most at small simulation counts.
- Why it fits: with about 165 legal steps, low budgets (16-64 sims) per decision and a CPU engine, this is the regime Gumbel was designed for. riverside234 independently chose Gumbel IS-MCTS for Brass. Inference: it is the most compute-appropriate search-based learner for an M4 Pro.
- Stochastic MuZero (Antonoglou et al. 2022, https://openreview.net/forum?id=X6D9bAHhBQ1 ) handles chance nodes with a learned model. It is unnecessary since we have a fast exact simulator. Use the real engine (AlphaZero-style), not a learned model.

### 2.3 Student of Games / ReBeL / CFR-based methods
- ReBeL (Brown et al. 2020, https://arxiv.org/abs/2007.13544 ) and Student of Games (Schmid et al. 2023, Science Advances, https://www.science.org/doi/10.1126/sciadv.adg3256 , arXiv https://arxiv.org/abs/2112.03178 ). They are sound for **two-player zero-sum** games: poker, Scotland Yard, chess, Go. Public belief states over hidden hands are intractably large for Brass, and the guarantees do not extend to 3-4 player general-sum games. **Evidence:** strong for their domains. Inapplicability to 4p Brass is Inference, but well-founded; equilibrium concepts are not meaningful targets in multiplayer general-sum games.
- The multiplayer analogue that worked at scale is no-press Diplomacy: Gray et al. 2020, https://arxiv.org/abs/2010.02923 , and DORA, Bakhtin et al. 2021, https://arxiv.org/abs/2110.02924 . They used regret-matching search over sampled candidate actions plus a value net predicting each player's expected share. DORA showed pure self-play from scratch can converge to conventions that differ from human play, a caveat for evaluating against humans later. **Evidence:** strong (peer-reviewed, large compute).

### 2.4 Model-free self-play (PPO, Deep Monte Carlo)
- **DouZero** (Zha et al. 2021, ICML, https://arxiv.org/abs/2106.06135 ):
  - 3-player DouDizhu with hidden hands and a huge action space. It uses Deep Monte Carlo (MC returns, no bootstrapping) with action encoding: the network scores (state, action) pairs.
  - It ran on one server with 4 GPUs for days and ranked first of 344 agents on Botzone.
  - Lesson: simple MC targets plus action-as-input scoring plus many parallel CPU actors is very compute-efficient.
  - It trained separate agents with ADP (average difference in points) and WP (win percentage) objectives.
  - **Evidence:** strong.
- **PerfectDou** (Yang et al. 2022, NeurIPS, https://arxiv.org/abs/2203.16406 ): PPO+GAE where the critic sees perfect information (other hands) and the policy sees only its own information ("perfect-training, imperfect-execution"). It beat DouZero with less training. **Evidence:** strong. Directly applicable: we can give the critic opponents' hands and the deck order for free, since the critic is not used at play time.
- **Suphx** (Li et al. 2020, https://arxiv.org/abs/2003.13590 ), 4-player Mahjong:
  - "Oracle guiding" trains with hidden info visible, then gradually drops it.
  - A global reward predictor maps game outcomes to final-rank-based rewards.
  - Run-time policy adaptation.
  - They note that naive distillation from an oracle worked poorly.
  - **Evidence:** strong.
- **Ticket to Ride:** PPO self-play beat other RL agents in a round robin (IEEE Access 2023, https://ieeexplore.ieee.org/document/10154465 ). **Evidence:** moderate.
- **PyTAG** (Queen Mary, https://arxiv.org/abs/2307.09905 , https://arxiv.org/abs/2405.18123 ): PPO self-play on several TAG tabletop games, evaluated vs random and vanilla MCTS. They found multiplayer tabletop games hard for RL: action masking issues, variable actions, sparse rewards. Untuned MCTS remained a strong baseline. **Evidence:** moderate.
- **Catan, policy gradient self-play:** Gendre & Kaneko 2020, https://arxiv.org/abs/2008.07079 . It beat JSettlers in the 2p variant. **Evidence:** moderate (2p only).
- **Brass-specific (1.1, 1.2):** pure PPO self-play reaches decent but plateauing play and suffers non-monotonic drift. A frozen-opponent league helped stability.

### 2.5 Search baselines without learning (TAG and others)
- The TAG framework (Gaina, Goodman, Perez-Liebana: https://github.com/GAIGResearch/TabletopGames ; Terraforming Mars paper https://ojs.aaai.org/index.php/AIIDE/article/view/18902 ) has MCTS and RHEA baselines for Catan, Terraforming Mars, Dominion and others.
  - Plain open-loop MCTS with modest budgets and simple opponent models is a surprisingly strong baseline in these heavy euro games.
  - Heuristic rollouts beat random rollouts by a large margin.
  - **Evidence:** moderate.
- **7 Wonders Duel** (ZeusAI, https://arxiv.org/abs/2406.00741 ): AlphaZero-style MCTS + a Transformer encoder (no board geometry), from scratch, 2p. **Evidence:** moderate.
- **Splendor:** AlphaZero-inspired MCTS + Transformer (TU Wien thesis, 2026, https://repositum.tuwien.at/handle/20.500.12708/231274 ). **Evidence:** weak.
- **Power Grid, base 7 Wonders, Terraforming Mars deep RL:** no substantive self-play results found.

### 2.6 What works on modest hardware (synthesis; Inference unless noted)
Compute anchors:
- DouZero: 4 GPUs for days.
- Daiyu: one RTX 5080, but with slow Python/HTTP-bound search.
- riverside234: an RTX server, about 15 iterations/hour, plateau after about 3,000 generations.
- BrassZero: compute not stated.

The M4 Pro has 14 CPU cores, which is good for engine rollouts. The 20-core GPU through MPS is weaker than a 4090-class card and has poor small-batch latency, so batching matters. Ranked options:

1. **PPO / DMC policy self-play with a privileged critic (PerfectDou-style), against a league of frozen checkpoints.** The cheapest per sample, with the engine running at 300-600 games/s/core. The main risks are plateaus and drift (seen by BrassZero and riverside234).
2. **Gumbel AlphaZero with IS-MCTS / determinization at 16-64 sims, distilling the completed-Q policy target, with a 4-seat value vector.** More expensive per decision, but each sample carries much more signal. The two-actions-per-turn and sub-decision structure (resource source choices) should be handled by searching only at "main" decision points and letting the policy or a greedy rule pick trivial sub-decisions. riverside234 searched both actions of a turn jointly.
3. **A hybrid:** use (1) to get a reasonable prior quickly, then switch to (2) as the improvement operator. riverside234's lesson: if search is used as a teacher, the teacher labels must make up a substantial share of the policy update. They should not be a 2% auxiliary term.

Further practical points:
- **Bootstrapping from heuristics or imitation.** Both search-based Brass projects found low-budget search from a random net plays degenerate games (zero scores, pass spam). A quick heuristic-bot imitation phase, or a hand-written prior, accelerates the start. We may write our own heuristics but not use theirs.
- **Action representation.** Score (state, candidate-action-features) pairs with a shared head (DouZero, riverside234, Daiyu). This avoids a fixed 1,000+-way softmax and generalizes across locations.
- **Evaluation.** Use matched deals with seat rotation, Plackett-Luce or TrueSkill over a checkpoint pool, and paired CIs. Never promote on point estimates. Keep a fixed external pool: Greedy, our heuristic bots, old checkpoints. Optionally add BrassZero in a sandboxed harness.

---

## 3. Value targets for multiplayer point games

- **Win probability vs score margin (2p evidence):**
  - DouZero trained separate WP and ADP agents. Each objective is best on its own metric: WP-trained wins more, ADP-trained earns more points. **Evidence:** strong (paper tables).
  - KataGo (Wu 2019, https://arxiv.org/abs/1902.10565 ) uses win/loss as the primary value plus a small, saturating score-utility term and an auxiliary score-distribution head. The score signal speeds learning and fixes "won game, aimless play" behaviour without changing the objective. **Evidence:** strong.
- **Multiplayer:**
  - The standard is a **vector** of per-seat values with max-n backup (Petosa & Balch; riverside234; Deep Catan predicts 4 win probabilities). **Evidence:** moderate.
  - Suphx uses final **rank**-based rewards (Tenhou rank points), plus a learned predictor to give per-round credit. **Evidence:** strong.
  - Diplomacy agents predict each player's expected share of the win (sums to 1). **Evidence:** strong.
- **Rank-based options for 4p:**
  - Win share (1 for sole first, split on ties). It is sparse; 25% is the base rate.
  - Expected placement / rank points, e.g. +1, +1/3, -1/3, -1. This is denser and still invariant to score inflation.
  - Normalized margin vs the best opponent: (my VP - max other VP)/scale. It is dense and tied to winning, but saturates poorly if unclipped.
  - Raw VP is dense but encourages "score high, lose", and it ignores denial. This is the failure the repo-local TRAINING_LESSONS.md already records: never blend win and score into one target; use margin for point games.
  - **Evidence:** the options are standard; which is best for Brass is untested.
- **What the Brass projects did:**
  - riverside234 blended win share + placement + VP + insolvency penalty into one utility. They then found the critic learned little and planned to raise the VP weight and bootstrap. Inference: one blended scalar made the target hard to interpret.
  - BrassZero tried "score-reward" variants with mixed or flat results (4071 vs 4055: +4.9 VP vs Greedy, no difference vs the trio).
- **Recommendation (Inference, consistent with sources and our own lessons):**
  - Train separate heads: per-seat win share (or rank), per-seat final VP, and per-seat margin-to-best-opponent.
  - Choose ONE head as the search/RL objective. For 4p, use the margin-to-best-opponent or a rank-based utility. Keep the others as auxiliaries for representation learning (KataGo-style), not blended into the objective.
  - Give the critic privileged info (PerfectDou).
  - Consider era-split auxiliary targets: Canal-end VP and final VP. Era-end scoring gives an intermediate, less noisy signal, which riverside234 also planned.
  - Report rank, win share and VP separately in evaluation.

---

## 4. External benchmark candidates (comparison only)

| Candidate | Players | Access | Notes |
|---|---|---|---|
| BrassZero checkpoint 788/843 (Apache-2.0) | 4 | Their code + HF weights, run in a sandbox and bridged to our engine | The best automated option. Rule/observation mismatches must be audited. Do not train on its games or weights. |
| riverside234 neural search AI | 4 | Needs the Windows Steam game + patch | Impractical: Steam listing removed. |
| Official Cublo/Phalanx AI ("legacy Hard") | 2-4 | Steam/mobile, manual | Rule-based, reportedly weak. Manual games only. |
| Daiyu web AI (vercel demo) | 2-4 | Browser, manual | Manual sanity checks only. AGPL. |
| Human players (BGG / Discord community) | 2-4 | Manual | The only real strength measure. Nobody has done it yet. |

## 5. Biggest open risks we inherit from the evidence
1. Plateaus and non-monotonic progress appear in every Brass project. Plan for a checkpoint pool and gated promotion from day one.
2. Learning the critic from terminal outcomes alone is weak. Use privileged-info critics, era-split auxiliaries and bootstrapped targets.
3. Low-budget search from a random prior produces degenerate play. Bootstrap the prior.
4. Beating one's own Greedy bot is meaningless past about 90%. External or human evaluation is needed for any strength claim.
