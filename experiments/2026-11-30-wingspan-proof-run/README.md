---
id: 2026-11-30-wingspan-proof-run
title: Proof run: first end-to-end self-play ladder on the new Rust engine
area: wingspan
kind: pilot
status: done
started: 2026-11-30
ended: 2026-11-30
machine: mac
asked_by: user
recorded: reconstructed (2026-12-21 from the experiment log, run folders, docs and session transcripts; see Sources)
related: [2026-12-01-wingspan-all4-run]
---

<!-- wingspan-backfill -->

## Question

Does the whole AlphaZero-style loop (rollout-MCTS bootstrap → train → export → gated arena) work on the new Rust Wingspan engine, and does a net improve over the rollout teacher at all? Asked as part of the user's request to rewrite Wingspan in Rust "compatible with whatever we used to train the tzgolkin monte carlo ai, as that's the eventual goal" (2026-11-30 evening).

## Setup

- Code: `wingspan/tools/ladder.py`, `tools/train_forever.py`, `train/train.py` (added in `19233ea`, 2026-11-30).
- Command: `ladder.py init --run proof --bootstrap-games 3000 --games 1000 --steps 1500 --arena-blocks 30 --anchor-blocks 20`, then `train_forever.py --run proof --max-gens 2`; after gen 2 the training defaults were changed (regularisation, `mix` 0.5) and it continued to gen 4 with `gate_margin -0.05`.
- 4 players, core, 200 sims. Anchor: `mcts:200:rollout`.
- A separate durability check: SIGINT to the supervisor mid self-play, then resume.

## Decision rule

none set (a pipeline pilot).

## Results

From `wingspan/TRAINING.md` §6:

| gen | trained on | val policy / value CE (uniform 1.386) | vs best | vs rollout anchor |
|---|---|---|---|---|
| 1 | 3,000 rollout games | 1.122 / 1.292 | rejected (win 0.075, mix 0.25) | centred −12.5 |
| 2 | 4,000 | 1.129 / 1.303 | rejected (0.133) | centred −14.3 |
| 3 | 5,000, new regularisation, mix 0.5 | 1.132 / 1.183 | accepted (0.319 ± 0.090 vs rollout) | centred −1.6 ± 1.7 |
| 4 | 6,000 incl. 1,000 net self-play | 1.104 / 1.155 | accepted (0.229 ± 0.069 vs gen 3) | win 0.231, centred −3.3 ± 3.4 |

- `mcts:200:gen4` with no rollout blend vs `mcts:200:rollout`: win 0.01, centred −17.5: the value head alone was worse than one random playout.
- The value head memorised: held-out value loss best after 100–450 steps, then rose while train loss fell to ~0.5. Regularisers moved held-out value loss 1.094 → 1.042.
- Durability: SIGINT at 149/400 self-play games; in-flight games flushed (180/400), clean exit, resume played only the missing 220.
- Rust/PyTorch parity ~3e-7 on every exported net.

## Verdict

The loop works end to end and survives interrupts, but the early nets only live on the rollout blend (`mix`). That set the defaults used next: 6,000-game bootstrap, `mix` 0.5, gating against rollout MCTS.

## Next

Led to the first long run, `2026-12-01-wingspan-all4-run`. The value-head memorisation seen here became the main thread of the 2026-12-01 improvement plan.

## Sources

- `wingspan/TRAINING.md` §6 "The proof run (2026-11-30)" (committed). Certain for the numbers above.
- The proof run's folder no longer exists; nothing else to check against. Dates come from TRAINING.md.

