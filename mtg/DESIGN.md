# MTG draft + play AI on phase-rs: findings and design

Engine: https://github.com/phase-rs/phase, surveyed at commit `cd94384` (2026-12-16).
Set and cube coverage tables: [SET_COVERAGE.md](SET_COVERAGE.md).

## 1. What phase gives us

| Piece | Where | Use to us |
|---|---|---|
| Rules engine, `GameState` on `im` persistent collections (cheap clone) | `crates/engine` | the game |
| `WaitingFor` (pending decision), `GameAction`, `apply(state, actor, action)` | `game_state.rs`, `actions.rs`, `game/engine.rs` | step function |
| `legal_actions_for_viewer`, `AiDecisionContract::issue(state, player)` → indexed candidate list | `ai_support/` | action space = index into candidates |
| `filter_state_for_viewer(state, seat)`: hides other hands and all libraries, zeroes the RNG seed and stream (CR 400.2) | `game/visibility.rs` | the human-information observation |
| ChaCha20 RNG seeded per game; measurement mode is byte-deterministic per seed | `game_state.rs` | replay, paired deals |
| Draft engine: set packs from real sheet weights (179 sets), CubeCobra cube import, pick-pass, per-seat `DraftPlayerView` | `crates/draft-core` | draft env |
| Headless AI-vs-AI harness | `phase-ai/src/bin/ai_duel.rs` | baseline opponent, smoke tests |

### Coverage (details in SET_COVERAGE.md)

- No set or cube is fully supported. An unsupported clause parses to `Effect::Unimplemented`, which does nothing.
- Best sets: M19, EMA, IMA, FDN, 8ED at about 97%, 8 to 11 cards missing each. FDN misses only 3 commons/uncommons.
- Best cube: The Pauper Cube at 97.6%, 11 of 450 cards missing.
- "Supported" means only that every clause parses. Behaviour still has to be checked by playing games.
- Plan: **remove every unsupported card from the pool**, by editing the cube list or reweighting pack sheets, so neither side can draft one.

### The built-in AI

- **Play:**
  - A large hand-written policy registry (93 policies) plus an 11.9k-line combat module.
  - Above that sits iterative-deepening alpha-beta over a pruned beam, using a hand-tuned linear eval.
  - Five eval weights were fitted by logistic regression on 17Lands replays and are hardcoded.
  - CMA-ES tuning exists. No neural nets, and no Python bindings.
- **It cheats.**
  - Every difficulty ships with `determinization_samples = 0`, so search reads the opponent's real hand and library order.
  - Its determinizer, when turned on, samples from the opponent's actual decklist.
  - It is fine as a sparring partner. It is not a fair benchmark of skill under human information.
- **Speed:** Medium search takes 7–25 s per game single-threaded (red mirror: 6.8 s, ~14 turns). Search-off speed is not documented; we measure it first (stage 0).
- **Draft:**
  - Picks use a heuristic card score from parsed card data (stats per mana, removal, keywords) plus color/curve bonuses. It uses no 17Lands ratings.
  - Deckbuilding is greedy: top 2 colors, ~23 spells, then basics.
- **phase-llm** lets an LLM sit a seat. It renders `filter_state_for_viewer` and has the model answer with an index into the candidates. That is the same interface we want, already proven inside the engine.

## 2. Design

Three decisions per seat, one system:

```
draft (8 seats, 3 packs) → deckbuild (pool → 40) → matches (best of 1 or 3, Swiss in the pod)
        ↑ reward: the deck's match results        ↑ reward: win/loss
```

### 2.1 Bridge: `mtg/ai`, a `selfplay::Game` layer

- phase stays an unmodified, pinned git dependency.
- Our crate `mtg/ai` links `engine` and `draft-core` and implements the shared `selfplay::Game` trait. We get runner, records, PPO trainer, arena and service for free.
- **Action space.** The action is an index into `AiDecisionContract` candidates. MTG has no fixed action table, so we use the framework's **pointer-style action features**: id = position in the candidate list, and features describe each option.
  - Option features: kind (cast, activate, attack, block, target, pay, mode, pass), the card involved, target, cost.
- **Card identity.** The card involved and its target go in as **sparse card ids**, so the net learns a per-card embedding.
  - This needs one framework extension: sparse ids inside action features. Today, action features are bytes only.
- **Trivial decisions.** Auto-pass trivial priority (phase has `auto_pass_recommended_for_viewer`), auto-tap mana, and skip forced choices. A training decision should be a real decision.

### 2.2 Information: exactly what a human has

The actor's observation is built **only** from:

1. `filter_state_for_viewer(state, seat)`;
2. the seat's own event history this match: cards the opponent revealed or played in earlier games of the match, and cards the seat saw during the draft (the packs it passed);
3. public card pool knowledge: the cube list or set card list, which a human drafter knows.

Rules:
- **Contract tests**, as in `NEW_GAME.md`: redraw all hidden information (opponent hand, both libraries, RNG). The actor's observation and legal candidates must not change.
- **Asymmetric actor-critic.** The critic may see the full state through `encode_hidden`. That is allowed during training only and never reaches the policy.
- **Our own determinizer for search.** Do not use phase's.
  - Sample the opponent's hidden cards from a belief over the **card pool**, conditioned on their colors, cards seen, and deck size. Never sample from their real decklist.
  - Reshuffle our own library.
  - Reseed the RNG.
- **Draft observation:**
  - the current pack, our picks, pick and pack number;
  - every card we have seen in previous packs. A human sees these, and it tells you what will wheel and what neighbours are taking.
  - We never see other seats' picks.
- **Deckbuild observation:** our pool only.

### 2.3 Rewards and targets

Following `TRAINING_LESSONS.md`:
- **Play value: win/loss.** MTG has no score, and life total does not decide the winner. Life difference, cards and board go in **aux heads** only, never in the value target.
- **Deckbuild reward:** the match win rate of the built deck against the other decks in the pod.
- **Draft reward:** the final deck's win rate, shared by every pick in that draft (episode return). Variance is high: one draft gives about 3 matches.
  - Reduce it with a learned **deck-strength critic**: pool → expected win rate, trained on all matches played.
  - Then train picks against the critic's change in value, e.g. V(pool + card) as pick-time feedback.
- **Progress metric that can't saturate:** paired-seed win rate with a CI against fixed anchors.
  - Anchor 1: phase Medium with perfect info, the strong cheating anchor.
  - Anchor 2: phase Easy.
  - Anchor 3: frozen earlier generations.
  - For draft, the anchor is pods of phase heuristic drafters.

### 2.4 Training order (simplest first)

0. **Engine audit for the chosen pool (half a day).**
   - Measure games/sec for random and phase-Easy play, and decisions per game.
   - Run 1,000 Easy-vs-Easy games and log panics, timeouts and stuck states.
   - Play every card in the pool at least once.
   - Ban what breaks.
   - Speed decides everything after this. Under ~5 games/sec/core, plan on imitation before self-play.
1. **Play on fixed decks.** Draft pods with phase's heuristic bots, build with `suggest_deck`, and freeze a library of a few thousand decks. Then:
   - (a) behaviour-clone phase Medium from its own games (generation 0, cheap, sane style);
   - (b) PPO self-play plus the mix of anchors, on random deck pairs from the library.
2. **Deckbuild** with the play net frozen. Score builds by matches. A small policy over the pool, or search over 23-of-N, using the play net's win rate as the evaluator.
3. **Draft** with play and build frozen. Pods of 8 learned drafters plus heuristic ones. Reward comes through the deck-strength critic (2.3).
4. **Alternate** stages 1–3. Decks drift as the drafter improves, so the play net trains on the new deck library each round.

Optional, if the set is on 17Lands: warm-start the drafter with behaviour cloning on human picks, and the deck critic on human deck win rates. phase's eval weights were already fitted on 17Lands replay data, for DFT, EOE, FDN, FIN, PIO and TDM. Their S3 files returned 403 to plain fetches today, so access needs checking.

### 2.5 One model per cube now, any cube later

- **Now:** card embeddings are free parameters, indexed by the cube's own card ids.
- **Later:**
  - Build each card's embedding from phase's **parsed ability AST** (effect kinds, costs, keywords, stats), which the coverage tool already exposes per card, plus a small learned residual.
  - A new cube then needs only fine-tuning, and cards never trained on still get a sensible vector.
  - Keep the per-card residual small from day one, so this switch is cheap.

## 3. Choosing the first pool

| Candidate | Coverage | Why | Against |
|---|---|---|---|
| **The Pauper Cube** | 97.6%, 11 missing | all commons, so simpler cards and fewer exotic rules; cube is the stated goal; a stable list | no 17Lands data |
| **Foundations (FDN)** | 96.7%, 3 C/U missing | made to be simple; 17Lands data likely; phase's eval was fitted on it | set draft, not cube; a duplicate-heavy pool |
| M19 / M21 | ~96–97% | simple core sets | old; little or no 17Lands data |

Leaning: **The Pauper Cube** for the cube goal, or **FDN** if 17Lands imitation data matters more. Either way, stage 0 runs first to confirm the engine plays it fast and correctly.
