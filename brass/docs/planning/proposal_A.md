# Proposal A: self-play training for Brass: Birmingham

Planner A, 2026-12-08. Inputs: `lessons_repo.md`, `lessons_history.md`, `lessons_external.md`, plus a read of
`brass/README.md`, `RULES.md`, `src/state.rs`, `src/engine.rs` (Step enum, `legal_steps`, `act_steps`,
`coal_candidates`), `src/determinize.rs`, and `wingspan/train/ppo.py` / `src/bin/ppo_collect.rs` headers.
Nothing in the repo was modified.

## 0. Position in one paragraph

Start with **policy-only PPO**, ported from Wingspan's `ppo1` recipe, on a **margin reward**. Add a
**privileged critic** fused in late, so the policy never sees hidden information.
Store **games as action logs, not tensors**. That keeps files tiny and lets a later encoder re-read old games.

Unlike the "PPO worked in Wingspan, so PPO" reading, I expect Brass 2p to be the game where search *does*
pay. The board is deterministic and fully public, chance is limited to card order and the opening
layout, and the play is tactical (resource races, who flips whose coal, era timing). Tzolk'in, the
low-luck game, gained a lot from search; Wingspan did not.

So the plan builds the search test into the schedule rather than leaving it as an afterthought:
- A cheap noise-floor measurement in stage 1 predicts which regime Brass is in.
- A pre-registered search-slope test at the end of the first PPO run decides whether stage 3 is
  Gumbel-search distillation (expert iteration, ExIt) starting from the PPO net, or more PPO.

The user makes that decision with the numbers in front of them.

---

## 1. Algorithm

### 1.1 Choice: PPO first, with a measured gate into Gumbel search distillation

**Stage 2 is PPO** (clip 0.2, 3 epochs, GAE λ 0.95, γ = 1, entropy 0.01, 1,000 games/iteration, LR 3e-4
annealed to 3e-5 at the plateau), for three reasons:
- **It has worked in this repo on one machine.** It took Wingspan from −49 to −2 against a strong external
  net in about a day (repo §1.1).
- **It needs no heuristic and no search constants.** Tzolk'in's `c_puct` was wrong by 100× and nobody
  noticed for days.
- **Its throughput is 25–50× higher than search self-play** (repo §1.2). Early on, games beat label quality.

**The past-opponent pool changes from Wingspan's.** Wingspan seated a single "past net" 20% of the time.
Here the 20% draws **uniformly from a pool**: every 50th iteration plus the frozen panel checkpoints.
BrassZero saw non-monotonic drift (update 1919 was 14 VP worse than 843), and a pool is the cheapest
guard against PPO cycling in a 2-player zero-sum game.

**Why not start with search.** Both search-based Brass projects found that low-budget search from a random
prior plays degenerate games (external §1.2, §1.3). riverside234's teacher moved the policy by about 2%.
A PPO net is the cheapest good prior we can get, and the search test only means something on a
competent net.

**Why I still expect stage 3 to be search.** In Wingspan, search gained +0.8 points on a strong PPO
net because the outcome noise swamped the Q-value differences (Q gap / SE ≈ 1). Brass's board has no
chance after the opening layout, apart from card draws. If stage 1 shows that a mid-game position
explains most of the outcome variance, search Q values will separate moves, and the Wingspan result
won't carry over.

### 1.2 What the hybrid looks like, if triggered

Gumbel expert iteration starting from the PPO net:
- **Search:** determinized Gumbel search at the root, sequential halving, n = 32–64 simulations, only at
  `Act` decisions.
  - Sub-decisions inside the tree follow the policy greedily (coal and iron source, beer source,
    discard, `*More`).
  - The root `NetworkMore`, `SellMore` and `DevelopMore` decisions use the policy.
  - This keeps the tree shallow and avoids Tzolk'in's per-sub-decision sim blow-up.
- **Policy target:** completed-Q (Danihelka et al.), not visit counts.
- **Leaf value:** the privileged critic, evaluated on the *determinized* full state. This is the
  natural use of a perfect-information critic in determinized search (PIMC). Strategy fusion is the
  known caveat.
- **Weight of the search targets:** the search labels are the **main** policy loss on the decisions that
  were searched, not an auxiliary term. This is riverside234's 2% lesson.
- **Mixing with PPO:** the PPO loss stays on for unsearched decisions, and on a share of cheap games.
  Each update batch is about 50% ExIt targets and about 50% PPO games; the ratio is a flag.
- **Diagnostics from generation 1:** KL(target‖prior), the top-2 Q gap divided by its SE, and the
  target's top share (Wingspan `diag.rs`). If KL < 0.01 and Q-gap/SE < 1.5, the search is teaching
  nothing (the Wingspan c4a signature). Stop.

### 1.3 Evidence that would change the plan, and when it is checked

| When | Measurement | Switch rule (pre-registered) |
|---|---|---|
| Stage 1 (pilot, ~2 h) | Fraction of final-margin variance explained by a mid-Canal state: reseed the chance and the determinization 32× from 200 states | Above 0.6 in mid-Canal: expect search to pay, so budget for stage 3a. Below 0.4 (the Wingspan-like regime): expect PPO-only, so search is a low-priority check |
| Stage 1 pilot, by iteration 300 | Pass+Loan+Scout share of `Act` decisions; margin vs the greedy bot | If the share is still >20%, or the margin vs greedy is ≤ 0: stop. Audit the plumbing (§6), not the hyperparameters. If the plumbing is clean, try 20 iterations of behaviour cloning from our greedy bot (§4) |
| End of stage 2 (plateau) | Paired search slope: raw policy vs Gumbel at 16/64/256 sims, 500 mirror pairs each | **≥ +4 VP at 64 sims, CI lower bound > +2:** propose stage 3a (ExIt). **< +2 VP:** stage 3b (more PPO, a second seed, interpretability). In between: user's call |
| Stage 3a, after a 12 h pilot | Raw ExIt policy vs the PPO champion's raw policy | Must be ≥ +2 VP (CI excludes 0). Otherwise revert to PPO; we have learned that search helps at play time only |
| Any time | Exploiter probe (§5.4) gains more than +10 VP within 100 iterations | The policy has holes. Raise the share of pool opponents, or prioritise ExIt |

---

## 2. Value, reward and auxiliary heads

### 2.1 Reward and objective

**2 players: final margin = VP_me − VP_opp**, divided by a fixed scale σ₂.
- σ₂ is fixed once, from the stage-1 margin histogram of pilot self-play: about the SD of the margin,
  rounded. It is not adaptive.
- One quantity. No win term, no blend (the `TRAINING_LESSONS.md` rule).
- Tie-breaks (income, then money) are ignored in the reward and recorded in the evaluation.

**When the reward is paid.** With γ = 1 the return is the same whenever reward arrives, so I pay it as
**realised margin deltas**, at the decisions where VP actually changes:
- the Canal era-end scoring;
- Shrewsbury and Nottingham beer bonuses;
- shortfall VP losses;
- the Rail scoring.

These sum exactly to the final margin, so the objective is unchanged. With λ = 0.95 GAE, the Canal score
reaches Canal-era decisions with less noise from the Rail era. This is a flag; it defaults **off** in
the pilot and gets one A/B (§9).

A potential-based shaping term ("VP if the era ended now") is also policy-invariant in theory. I would
**not** use it: it encourages flipping early, and the cost of being wrong is high.

**3–4 players.** Per-seat r_i = VP_i − mean_{j≠i} VP_j.
- This is zero-sum across seats (Σ r_i = 0), equals the 2p margin at n = 2, and is dense.
- "Minus the best other" is the main alternative: it is closer to winning, with kingmaking effects.
- It has never been measured against the mean version in this repo. That is a **user decision at the 4p
  stage**, settled by a cross-play A/B: two 4p runs × about 12 h, each evaluated in mixed tables.
- Rank utilities become auxiliary heads (§2.3), not the objective.

### 2.2 Critic: privileged, fused late

The critic **may see hidden information**: opponents' hands, both face-down discards, and the exact
unseen-card pool split. It is used only in training, and as a leaf evaluator on determinized states.

Architecture, which makes leakage impossible by construction:
- `trunk(public_obs) → h`
- `policy = Linear(h)`
- `critic = MLP([h, priv_obs])`

The policy branch never receives `priv_obs`. Critic gradients do flow into the trunk; that is allowed
and is PerfectDou's design.

There is also a **public value head** `V_pub(h)`, which predicts the same margin without privileged
input. It is needed for search at the root, which a real player can't determinize, and for "explain"
displays.
- The gap between the privileged and public critic losses is itself a number worth logging. It measures
  how much hidden cards matter in Brass.
- If the gap is tiny, drop the privileged branch as unnecessary complexity.

### 2.3 Auxiliary heads

All are cheap and supervised from the game record, with total weight about 0.25 relative to the critic.
Every head is wired to a target on day 1, or not built at all (the Tzolk'in `decomp` lesson).

1. **Per-seat final VP, decomposed by source.** For each seat: links, cotton, coal, iron, manufacturer,
   pottery and brewery VP, split by era. That is 7 × 2 values per seat.
   - This is the main interpretability head: "where the net expects its points to come from".
   - Seat-relative order, padded to 4 seats with a mask, so it works for any player count.
2. **Canal-end margin.** An intermediate, less noisy target that riverside234 also wanted.
3. **Final income level, and money at the end of each era**, per seat.
4. **Opponent hand belief.** Expected counts of each of the 27 card kinds in each opponent's hand,
   predicted from public info only, with cross-entropy against the truth.
   - It sits on the public trunk, so it is a probe of what the policy can infer.
   - It is also useful later for a better-than-uniform `determinize` (§1.2).
5. **For 3–4 players:** win share and placement per seat, auxiliary only.

---

## 3. Observation and action representation

### 3.1 Action space: fixed logit head over canonical step ids, with one engine change

Wingspan's fixed head over factored step ids worked and is more interpretable than a candidate scorer:
each id *is* a readable preference.

`Step::Build {card, slot, ind}` fuses the choice of card into the build. That is most of the branching
of about 165, and it would need about 27 × 75 ≈ 2,000 ids.

**Proposal (decision D0c, the user's call): split Build into two decisions** inside the engine:
1. `Build {slot, ind}`
2. then `BuildCard {card}`, pushed as a frame only when more than one card in hand allows that build.

Why:
- It matches the engine's own design ("every choice is a separate decision").
- It shrinks the maximum branching.
- It gives a clean "which card to burn" decision to study.
- The rules are unchanged, so it needs only a test that the joint legal sets are identical before and
  after (enumerate both on 10k fuzz states), plus a `RULES_VERSION` bump.

Canonical id table, about 590 ids. One table for all player counts; seat-dependent ids, such as link
owners, don't occur.

| Step | Ids |
|---|---|
| Build(slot, ind): valid pairs from `SLOTS` icons, plus farm breweries | ~75 |
| BuildCard(card) / Discard(card) | 27 + 27 |
| Network(link) | 39 |
| Develop(ind) | 6 |
| Sell(slot, mloc): sellable slots × 5 merchant locations, valid pairs only | ≤ 245 |
| Loan, Scout, Pass, Stop | 4 |
| CoalFrom(slot), IronFrom(slot), RemoveTile(slot) | 49 × 3 |
| BeerFrom(src): brewery slots + 9 merchant spaces | ~58 |

- The meaning depends on the frame on top of the stack, which is in the observation as a one-hot. So
  `Develop` in `Act`, `DevelopMore` and `Gloucester` share an id.
- Legal mask = the `legal_steps` set.
- If D0c is declined: Build logit = A[slot, ind] + C[card] + K[cardclass, ind], an additive factored
  joint over the legal triples. It works, but card choice is less expressive.

### 3.2 Observation: about 2,000 features, all seat-relative, padded to 4 seats

- **Slots (49):** owner (relative seat, or none), industry, tile level, flipped, cubes.
- **Links (39):** owner (relative).
- **Merchants:** tile kind per space and beer present. Markets: coal and iron as counts and one-hot.
- **Per seat (relative, padded to 4):**
  - money, VP, income level, income space, spent this round;
  - mat progress per industry (next tile index, one-hot);
  - hand size, whether it holds a Wild;
  - turn-order position.
- **Own hand:** counts per card kind.
- **Public card info:** face-up discards this era, plus the unseen-card pool size by kind (composition −
  discards − own hand). This is public and derivable; it is not the deck itself.
- **Clock:** era, round, actions left, the n_players one-hot, and the number of rounds left (Canal vs Rail
  differ by player count).
- **Frame:** one-hot of the top frame plus its parameters (the slot being sold, coal target locations,
  beer target, cubes still owed, shortfall owed).
- **Derived graph features.** Connectivity is hard for an MLP to compute, so these come from the
  engine's own functions:
  - per seat: network membership per location (`network`);
  - per location: merchant-reachable (`bfs` + `merchant_reachable`);
  - per location: distance to the nearest unflipped coal with cubes;
  - per location: the link-VP value if a link were scored now (`link_value`).

  These are about 27 × 7 features and cost microseconds.

Hidden information: the policy observation is a function of the public state plus the observer's own
hand only. Tested in §6.

### 3.3 Network

- A residual MLP, 256 wide × 6 blocks (about 1.6M parameters), with LayerNorm.
- Inference runs batched in Rust on CPU (Accelerate), as in Wingspan; the update runs on MPS.
- Bigger nets gave nothing in either previous project. For Brass, I would put derived features ahead of
  width (above). A 512×8 width test is an offline A/B only, and only if the policy plateaus early (§9).
- I would not do a GNN for v1. It is the likeliest representation upgrade if the derived features prove
  insufficient, but it is slower to implement and slower in Rust inference.

---

## 4. Bootstrapping, and the heuristic bot

**Train from scratch.** Wingspan's PPO did, and so did BrassZero (Pass share 30% → 1%). The Tzolk'in
lesson (habits from the bootstrap agent persist; repo §1.8) argues against seeding from a weak bot.

**Build one small greedy bot anyway, capped at about half a day and then frozen.** It is an evaluation
anchor and a sanity floor, not a teacher. Its rules:
- Take the action that maximises immediate VP + 3 × the income-level gain + a small money term.
- Sell whenever possible; never Pass while a legal Build or Sell exists; take a Loan if money is below
  the cheapest legal build.
- Choose sub-decisions by cheapest resource.

Uses:
- the first panel member that isn't random;
- the "abandon the PPO pilot?" check in §1.3;
- the emergency behaviour-cloning fallback.

It is **not** worth tuning. Tzolk'in spent 4,836 lines of evaluator findings, and the net passed it in
hours. Once the net beats it by more than 90% it is retired from decisions, but kept in the panel as a
floor.

---

## 5. Evaluation

### 5.1 The yardstick

There is no external 2p Brass bot we can run (BrassZero is 4p and would need an engine bridge;
riverside's needs Steam). So the yardstick is **internal, but non-saturating by construction**:

1. **A frozen checkpoint panel.** Random, greedy, and checkpoints frozen at iterations 25, 100, 300, 1000
   and 3000 as they arrive.
   - Fit a **margin rating** to the paired results: an additive model, m_ij ≈ r_i − r_j, by least
     squares, with bootstrap CIs.
   - Margin doesn't saturate the way win share does: a 99%-win net can still gain 20 VP.
   - The residuals of the additive fit are the **non-transitivity check**.
2. **Search-amplified self.** The current net with 256-sim Gumbel search. The policy-to-search gap is a
   teacher-free measure of headroom (Wingspan's diagnostic, `diag-handover-…-selfstrong`).
3. **Exploiter probe** (§5.4).
4. **Human anchor.** The user plays the net (bot seat in `play`, with "explain" output) on demand. This
   is the only absolute check. A few logged human games are also a calibration test for the value
   head off-policy.

### 5.2 Noise control

**Mirror deals.** A deal is one seed that fixes:
- the merchant layout;
- turn order;
- both opening hands and face-down cards;
- one fixed card permutation per era.

Draws consume that permutation in order, so later draws stay correlated whenever play stays similar.
Each deal is played twice with the seats swapped: A takes B's hand and turn position. The paired
statistic is the mean of the two margins.

**Engine change needed:** a seeded "chance stream" wrapper around `sample_chance`. The engine itself
needs no change.

**Sample size.** Stage 1 measures the SD of paired margins and sets the counts:
- the panel update every 25 iterations uses a budget giving SE ≤ 1.5 VP;
- decisions use SE ≤ 0.75 VP.

My guess is 300 and 1,200 pairs. At policy speed that is minutes on 2 cores.

**Hygiene.**
- Pinned binaries (copied per run, with their hash in the result).
- One writer per result file. Never resume-and-summarise on a live file.
- Background evaluation on 2 reserved cores.

**Report** margin (primary), win share with Wilson CI, and both seats' mean VP. Absolute VP lets us
compare roughly with BrassZero's reported scores and human games, while keeping in mind that 2p and 4p
scores differ.

### 5.3 Gating

PPO doesn't gate; it trains continuously. "Champion" = the **best panel-rated checkpoint**, not the
latest; BrassZero's later checkpoints were worse.

**Stop rule:** the panel rating is flat (each new rating's CI overlaps the best) over 3 consecutive
evaluations at 25-iteration spacing **after** the LR anneal. Then go to the D2 diagnostics, not straight
to new runs.

**ExIt (stage 3a):** a new generation is accepted only if paired SE ≤ 0.75 and the lower 95% bound is
greater than 0. The threshold comes from the null, and the 2p and 4p settings are separate (the c2a
0.25 bug).

### 5.4 Exploiter probe

Fork the champion. Train it with PPO for 100 iterations against the **frozen** champion only, then
measure its margin against the champion. That is about 1.5 h.

- A large gain means the champion has exploitable holes; self-play is cycling or narrow.
- A small gain means it is locally robust.

This is the zero-sum 2p analogue of AlphaStar's exploiters, and it can't saturate. Run it at D2, and
again at the end of each later stage.

---

## 6. Pre-flight checks (all before the first launchd run; about 1 day, mostly automated tests)

1. **Rules freeze.**
   - The user settles ruling 6 (rail-link coal distance).
   - Add `RULES_VERSION`, plus a test that hashes `data.rs` and `engine.rs` against a constant, so any
     engine edit without a version bump fails `cargo test` (the Tzolk'in N23 failure).
   - Do the same for `ENCODER_VERSION` and `ACTION_TABLE_VERSION`.
2. **Storage.** `brass/data.nosync/`, with `data` symlinked to it. Any failed write or fsync is fatal.
   Nothing valuable lives in the scratchpad.
3. **Action-table round trip.** Over 10k fuzz games, every legal step maps to a unique id and back again
   with no collisions, and the mask equals the legal set exactly (the Tzolk'in N28 bug).
4. **Hidden-information invariance.**
   - For 10k states, `encode_public(determinize(s, observer))` == `encode_public(s)` bit for bit.
   - The policy logits are unchanged when opponents' hands are swapped.
   - The privileged features are checked to *change*, so they are wired.
5. **Inference parity.** For the same net and observation, Rust and PyTorch logits differ by at most
   1e-4. The collector's recorded log-prob of the chosen step matches the trainer's recomputation
   before the first update. Two Wingspan bugs (card-dropout scale, export fallbacks) would have been
   caught here.
6. **Replay determinism.** A record (seed + chance outcomes + step ids) replays to identical final scores
   and an identical per-decision observation hash in 10k games.
7. **Reward and target audit.**
   - Margin histogram from busy_random and from the pilot. Fix σ₂.
   - Check that the realised-delta rewards sum to the final margin for every game.
   - Check that the GAE trajectories are per seat and include Shortfall decisions made off-turn.
8. **Measured throughput** on the real pipeline: invariants off, 12 collector threads, 256×6.
   - games/h end to end;
   - the collect vs update split;
   - the inference batch-size histogram.

   Planning uses only these numbers.
9. **Noise floor.**
   - The paired-margin SD under mirror deals.
   - The variance decomposition from 200 mid-Canal and 200 mid-Rail states. This predicts search value
     (§1.3).
   - The first-player advantage.
10. **Interrupt and resume.**
    - Ctrl-C during collection, and again during the update. Rerunning the same command resumes to the
      same iteration with no partial iteration on disk.
    - A launchd plist dry run with `caffeinate`, plus copy-paste start, stop and status commands.
11. **An independent "self-play works as intended" review.** A daytime agent reads the collector and
    trainer cold and checks:
    - temperature handling;
    - the mask;
    - id-to-slot mapping;
    - old log-probs;
    - pool sampling;
    - that eval and collect use the same binary.

**Version stamps.** Every record, net and result carries the rules, encoder and action-table versions,
the git commit, and the binary hash.

---

## 7. Interpretability

Goal: "which industries it likes and how it decides". Prefer **causal** designs: randomised deals or
interventions over the agent's own games. Correlations mostly measure the agent's taste.

### 7.1 Natural experiments (free, from training and evaluation games)

What the deal randomises:
- the opening 8-card hands;
- the face-down cards;
- the merchant layout (at 2p, which of cotton / goods / all / blank × 2 sit at which merchant spaces);
- turn order.

Analyses:
- **Opening-card value.** Regress the seat's final margin on its opening-hand card counts, plus turn
  order. Gives VP per card kind, with SE. This is the Wingspan bird-ranking method; about 400k games
  gives tight estimates.
- **Merchant-layout effect on strategy.** The layout is shared, so it hardly moves the margin, but it
  moves *choices*. Regress per-industry build and sell shares on the layout. Example result: "a
  cotton-buying tile at Oxford raises the net's Canal cotton builds by X".
- **Turn-order value.** Margin by first or second position, per era.

### 7.2 Interventions (cheap at policy speed)

- **Industry ablation arena.** Mask industry *k* for one seat for the whole game (or one era), versus the
  unrestricted net, on mirror deals.
  - Repeat for each of the 6 industries, and for Loan, Scout, the second rail link, and Develop.
  - Result: "how much the agent's play depends on cotton", in VP with a CI.
  - Caveat: this measures dependence on the agent's learned plan, not an intrinsic value. State it next
    to the numbers.
  - Cost: about 1,200 pairs × 10 masks, about 1 h.
- **Handover by era.** The champion plays the Canal era, a weaker checkpoint plays the Rail era, and the
  reverse. This shows where the strength lives. It was the most informative Wingspan diagnostic.
- **Counterfactual action value.** At a given state, force each top-k action, then let the net play out
  with 64 paired rollouts. This gives the "why X over Y" readout for the explain tool. It is a
  rollout-based Q, so it doesn't depend on a possibly miscalibrated value head.

### 7.3 Descriptive and probe analyses

- **Industry preference statistics**, per era and per tile level:
  - build counts, flip rates and time to flip;
  - the VP each industry contributed;
  - overbuild rates;
  - sell destinations;
  - loan and scout timing.
  - Tracked over training iterations: "how its taste evolved".
- **VP-source head (§2.3).** The predicted vs realised VP decomposition at every turn. This is "the plan
  the net believes in".
- **Linear probes** on the trunk for concepts: "will build iron this era", "opponent holds card X", and
  "will take a loan in the next 2 turns". Only after the main run.
- **An explain mode in `play`/`watch`:**
  - top-5 policy probabilities;
  - the public value;
  - the predicted VP decomposition;
  - optional rollout Q values.

### 7.4 What must be logged during training

- **Per game:** the full record (§8), which already contains the deal, every choice and the final
  scores. Everything in 7.1 and 7.3 is recomputed by replaying records offline. **Nothing else per
  game is needed**, so the logging overhead is zero.
- **Per iteration:** one JSONL line. It holds:
  - losses, KL, clip fraction, entropy (for Act decisions and for sub-decisions separately);
  - explained variance of the critic and of the public value;
  - the privileged-public loss gap;
  - action-type shares;
  - per-industry builds, flips and VP;
  - mean game length;
  - games/h and seconds per phase;
  - an ETA.
- **Checkpoints:** every 10 iterations, fp16. The panel needs them, and so do analyses of taste over time.

---

## 8. Storage budget

| Item | Format | Size |
|---|---|---|
| Game record | Header: seed u64, n, the version ids, net ids, past-seat flag, final VP per seat, tie-break fields (≈40 B). Then the chance outcomes in order (≈100 B at 2p). Then one u16 step id per non-forced decision (≈140 × 2 B). Then f16 log-prob of the chosen step and f16 public value per decision (≈560 B). Shards of 1,000 games, zstd -9 | ≈ 450 B/game compressed at 2p (≈200 B without the per-decision floats); ≈ 2× at 4p |
| Training tensors | u8/f16 observations written by the collector, read once and deleted after the update (or kept only in RAM) | ≈ 250 MB transient, 0 retained |
| Checkpoints | fp16 safetensors, 1.6M params | 3.2 MB each; every 10th iteration ≈ 1 GB per 3,000 iterations |
| Logs, evaluation, panel | JSONL | < 100 MB |

- **Per 2p run** of about 5M games: about 2.3 GB of records + about 1 GB of nets ≈ **3–4 GB**.
- **Whole project** (2p, a second seed, ExIt, and 4p): **< 20 GB**.

Because records are actions rather than tensors, they **survive encoder changes**. A new encoder or a
bigger net can be trained or distilled offline from all past games. That is the main reason for the
format, beyond size. Nothing is ever deleted without asking.

---

## 9. Staged plan

Compute times are estimates to be **replaced by stage-1 measurements**. They assume about 100k
games/h for 2p PPO, by analogy with Wingspan's 165k/h at similar decisions per game.

### Stage 0: decisions (user, about 30 minutes)

- **D0a.** End goal and player count. "Start 2p" is given. Ask: is 2p strength the deliverable, or a step
  towards 3–4p analysis, as in Wingspan? The answer changes how much stage 3 gets.
- **D0b.** Ruling 6.
- **D0c.** Approve the Build→BuildCard engine split (§3.1).
- **D0d.** Approve this plan's gates and thresholds.

### Stage 1: infrastructure plus pilot (about 2 days of development, about 4 h of compute)

1. **Development.**
   - Encoder, action table, privileged features.
   - A collector ported from `ppo_collect.rs`, with the record writer and chance stream.
   - A trainer ported from `ppo.py`, with a late-fusion critic and auxiliary heads.
   - The mirror-deal arena with the panel and margin rating.
   - The greedy bot (≤ ½ day).
   - The pre-flight suite (§6).
2. **Measurements, about 1 h:** throughput, noise floor, variance decomposition, margin histogram.
3. **Pilot PPO, 300 iterations (about 300k games, about 3 h, under launchd).**

What the pilot tests (the riskiest assumptions, cheaply):
- **R1: PPO from scratch escapes degenerate Brass play.** Pass share, beating greedy by iteration 300.
- **R2: the plumbing is right.** Clean pre-flight, stable KL, critic explained variance > 0.2 by
  iteration 300.
- **R3: throughput** is ≥ 60k games/h. Below that, all estimates are rescaled before D1.
- **R4: the search regime.** The variance decomposition, plus a quick 64-sim search vs policy on the
  i300 net (1 h). It is not decisive on a weak net (Wingspan's weak nets gained from search), but it
  checks that the search harness works.
- **R5: the evaluation resolves differences.** The paired SD gives about 1 VP resolution in under 15
  minutes.

**D1 (user):** review the pilot curves and numbers. Choose the stage-2 length and whether the
realised-delta reward A/B runs. The A/B is 2 × 300 iterations, about 6 h, and could run overnight as a
command the user starts.

### Stage 2: main 2p PPO run (24–48 h of compute, about 2.5–5M games, whole machine)

- Evaluation every 25 iterations in the background.
- The LR anneal starts when the panel rating has been flat for 3 evaluations. A verification line in the
  log *proves* that the anneal started (the ppo4 lesson).
- Stop on the rule in §5.3.
- Progress: a `status` command prints a bar, iteration, games/h, ETA, the latest panel margin with CI,
  and the champion. No dashboard, no scheduled agents.

**D2 (user), about 4 h of compute:**
- the search slope (16/64/256 sims);
- the exploiter probe;
- handover by era;
- value-head calibration off-policy (on greedy and old-checkpoint games).

The user chooses 3a or 3b using §1.3.

### Stage 3a: Gumbel ExIt from the PPO champion (if search pays; about 3 days)

- About 0.5 day of development for the search and completed-Q targets.
- A 12 h pilot with the KL and Q-gap diagnostics, and the §1.3 test.
- If it passes: 2 days of generations with the §5.3 gate.
- Estimated at about 6–10k games/h at 64 sims at `Act` decisions only. Measure it.

**D3:** continue, or stop and keep search for play time only.

### Stage 3b: if search doesn't pay (about 1.5 days)

- A second PPO seed, 24 h, to measure run-to-run variance (never measured in this repo).
- Distil or select the champion.

### Stage 4: interpretability batch (about 4 h of compute, about 1 day of analysis)

- 400k champion self-play games, recorded (about 4 h, about 180 MB).
- The §7.1 regressions, §7.2 ablations, and §7.3 statistics.
- A results page, produced once on request. It is not refreshed.

### Stage 5: 3–4 players (user decision D5)

1. Same code. The encoder and heads are already padded to 4 seats.
2. Initialise from the 2p net. Test whether that beats from-scratch with a 12 h A/B; only one data
   point in the repo suggests transfer.
3. The r_i = VP − mean-of-others vs − best-other A/B.
4. A 4p panel with seat rotation.
5. BrassZero as a sandboxed **benchmark-only** 4p opponent, if a bridge proves feasible. That needs a
   rules-difference audit and a separate user decision.

### Riskiest assumptions, ranked

1. **R1: PPO from scratch learns Brass's long-delayed credit**, where Canal builds pay at era end. The
   pilot answers it in about 3 h.
2. **R4: the search regime is unknown.** This drives the biggest fork in the plan. Stage 1 gives the
   prediction and D2 gives the measurement, before any search code is written beyond the evaluation
   harness.
3. **An MLP with derived graph features represents network reasoning well enough.** It shows up as an
   early plateau with a large search gap, or a high exploiter gain. The remedy is an offline A/B on the
   stored records (re-encode, distil), which is possible because records are actions.
4. **Throughput.** Measured in stage 1.
5. **Rules.** Ruling 6 is open. A later rules change invalidates the records' replay, hence version
   stamps.

---

## 10. Where I disagree with the reports

1. **The reports disagree with each other on Brass's luck.**
   - The history report says Brass's "fit is closer to Wingspan" because of hidden hands.
   - The repo report says "closer to Tzolk'in".
   - I side with the repo report on priors (a public, deterministic board), but neither is evidence.
     The stage-1 variance decomposition settles it in an hour, so I made it a gate rather than an
     assumption.
2. **"Score (state, candidate-action) pairs with a shared head"** (external §2.6): not for v1. Brass's
   action set is fixed and small (about 590 ids after the Build split). A fixed head is proven here, is
   faster, and every logit is directly interpretable. A candidate scorer is a fix for action sets
   without a fixed id, which Brass doesn't have.
3. **"Bootstrap the prior with heuristic imitation"** (external §2.6, from the search projects): that
   lesson is about search from a random prior. PPO doesn't need it, and the Tzolk'in and Wingspan
   rut-origin results say bootstrap habits persist. Imitation is only a fallback if the pilot fails
   R1 with clean plumbing.
4. **"Raw VP + win + placement utilities"** (riverside234), and the external report's suggestion to train
   win, VP and margin heads and "choose one": agreed on one objective. But in 2p, margin *is*
   zero-sum and complete, so win-share heads add nothing at 2p. I'd defer the rank heads to 4p.
5. **Wingspan deleted each iteration's games after the update.** The repo report correctly calls deleted
   replay a loss. The fix isn't to keep tensors, which are big; it is to keep **action logs**, about 50×
   smaller than even `.wsz`. Both reports treat storage as a compression problem. It is mostly a format
   choice.
6. **"Bigger nets didn't help"** is evidence from games whose MLP inputs already held the relevant
   features. In Brass the hard computation is graph connectivity, so I'd spend capacity on **derived
   features** before width. I also wouldn't generalise "no gain from size" to Brass without one
   offline check.
7. **The entropy coefficient of 0.01 is kept, but measured separately for Act and sub-decisions.** Most
   sub-decisions (coal source among ties, beer source) are near-irrelevant. Uniform entropy pressure there
   is harmless but makes the entropy curve unreadable. Logging the two separately costs nothing.
8. **A single 20% "past net"** (the Wingspan recipe) is replaced by a **pool**. The external evidence of
   non-monotonic PPO drift in Brass specifically (BrassZero) justifies it at no throughput cost.
