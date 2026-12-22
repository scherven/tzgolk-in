---
id: 2026-12-18-mtg-phase-ai-walkthrough
title: Walkthrough of one draft room and one play room, decision by decision
area: mtg
kind: probe
status: done
started: 2026-12-18 23:18
ended: 2026-12-18 23:21
machine: mac
asked_by: user
recorded: reconstructed (mtg/HEURISTIC_PLAN.md "Walkthrough", transcript 4a81ad7f, scratchpad scripts; see Sources)
related: [2026-12-18-mtg-phase-ai-drafter-review, 2026-12-18-mtg-phase-ai-fair-play]
---

## Question
Where do our current agents go wrong, seen decision by decision? The user asked: "run through a draft and game, and look online at sources to try to divine what humans are thinking about during a draft". This came after "we should think of smarter ways to go about this, e.g. More guided… curve, proportions, splashing, b.r.e.a.d". The answer set the order of the post-bridge heuristic plan's experiments.

## Setup
- Binary: `mtg/target.nosync/iter/mtg run --format set:FDN --trace`, seed 20261218, FDN.
  - The iter binary of 2026-12-18 split `net:` specs only on commas, so pick and play nets couldn't share a seat. That's why there are two rooms.
- Room A (draft): seat 0 `net:pick=data.nosync/pretrain/fdn-pick/net.safetensors`; 7 heuristic seats. The heuristic built every deck.
- Room B (play): seat 0 `net:play=data.nosync/bridge/nets/play-accepted-c00.safetensors`, with the heuristic drafting and building; 7 heuristic seats.
- Code:
  - `code/walk_runs.sh`: the exact run commands, from the transcript;
  - `code/show_draft.py` and `code/show_game.py`: the printers, from the scratchpad, never committed.
- Data: `/private/tmp/claude-501/s/619014157578/scratchpad/walk/{draft,play}.jsonl`. These are scratchpad only, about 10 MB each, and will be lost on cleanup.

## Decision rule
None. This was qualitative.

## Results
- **Room A:**
  - The pick net drafted like a human: black removal early, then UB. It took 4 Stab and 3 Eaten Alive.
  - The heuristic builder ruined the deck:
    - 10 creatures in 23 spells;
    - one 2-drop; the curve by mana value 1–7 was 9/1/4/5/2/1/1;
    - it played Painful Quandary (GIH 44.8%) and benched two Burglar Rats (56.3%);
    - it ran 4 Islands for 5 blue cards and benched the dual and both Evolving Wilds.
  - The deck went 0–3.
- **Room B:**
  - The play net went 2–1.
  - The loss: a 2-land keep on the draw that never drew a third land.
  - It twice passed its main phase holding castable Axgard Cavalry while under attack (pass about 0.7 probability).
  - It attacked a 1/1 Firebrand into a bigger untapped blocker.
  - It never used sacrifice abilities.
  - With a castable spell in its own main phase, it passed 6 of 30 times.
- **Cause:** `card_value` gives every non-creature spell a flat 1.3+, and the builder has no role quotas.

## Verdict
Deck construction is the cheapest big gap. The net's tempo blunders are fixable by rules used as priors or search guidance, not by hand play. One room each, so this is anecdotal.

## Next
- Ordered the plan: Exp 1, the builder, moved up.
- Led to 2026-12-18-mtg-phase-ai-drafter-review and the heuristic lab: build quotas in 2026-12-19-mtg-heur-drafting-arms.

## Sources
- `mtg/HEURISTIC_PLAN.md` (commit 105e59b), section "Walkthrough, Fri 18 Dec".
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`, 2026-12-19 04:12–04:21 UTC. That covers the user requests and the assistant report at 04:21 UTC.
- Scripts are from `experiments/recovered/scratch/619014157578/scratchpad/walk/`.
- High confidence on what was seen. It is a single seed.
