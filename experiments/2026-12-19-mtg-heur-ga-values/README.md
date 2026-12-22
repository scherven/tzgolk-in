---
id: 2026-12-19-mtg-heur-ga-values
title: Genetic search over drafting values (text-rule weights and per-card values), judged by pod win rate
area: mtg
kind: run
status: done
started: 2026-12-19 09:48
ended: 2026-12-19 22:52
machine: mac
asked_by: user
recorded: reconstructed (run folder heur-ga, GA logs, validation rooms re-scored, transcript 4a81ad7f; see Sources)
related: [2026-12-19-mtg-heur-drafting-arms, 2026-12-19-mtg-phase-ai-cma-tune]
---

## Question
Can a genetic algorithm find drafting values that win more pods, with no human data? There were two genomes: the ~50 weights of the frozen text rules (rules2), and one value per FDN card (a "genetic drafter").

The user asked: "maybe we can test out the tuner or adapt it to our case. We could also try having the draft algorithm be genetic, just for fun", then "then start the genetic algortihnms". Did tuning text rules close the gap to self-play-measured values (71%)?

## Setup
- Code:
  - commit 68cbe38: `mtg/tools/ga_values.py`;
  - commit 7658efa: `--nice` and the process-group fix.
- trainctl job `heur-ga` = `lab_job.py mtg/data.nosync/heur-lab/ga-steps.json` (`code/ga-steps.json`).
- `ga-rules`: `--genome rules --pop 20 --gens 15 --rooms 200 --threads 6`.
- `ga-cards`: `--genome cards --pop 20 --gens 15 --rooms 200 --threads 6`. It starts from the heuristic's own values.
- Fitness: candidate seats' game win rate in `heuristic:values=CAND*4,heuristic*4` pods. One shared seed per generation, a new seed each generation. Lands keep the heuristic's values.
- Validation: the best of the last generation is exported to `heur-lab/values/ga-{rules,cards}.json`. Each is then tested over 1,500 rooms (seed 7007, binary `mtg2`), alongside rules2-nl and sp-heur.
- Phase-AI arm: none in this job. Phase's play was tuned separately (2026-12-19-mtg-phase-ai-cma-tune).

## Decision rule
None set before.

## Results
GA logs are in `results/ga-rules.log` and `results/ga-cards.log`; there are about 2,400 games per candidate, ±2.5 points.
- Rules genome: population mean 0.358 → about 0.55. Best single 0.572 (gen 13); final generation best 0.545.
- Cards genome: mean 0.493 → 0.556; best 0.582 (gen 10); final generation best 0.577.

Validation, 1,500 rooms each against the standard heuristic. These were re-scored for this record with `code/agentwr.py` over `mtg/data.nosync/heur-lab/ga/val-*.jsonl`:

| Values | Win | Games |
|---|---|---|
| rules2-nl (hand-written, the GA's start) | 0.369 ±0.009 | 11,695 |
| GA rules (best of gen 14) | 0.534 ±0.009 | 12,144 |
| GA cards (best of gen 14) | **0.565** ±0.009 | 11,940 |
| sp-heur (self-play values) | **0.718** ±0.008 | 10,865 |

## Verdict
- The GA lifted the text rules by about 17 points, to just above the standard heuristic.
- Per-card search reached 56.5%. Both stay about 15 points below values measured from self-play.
- Hand-tuned scoring forms seem to top out in the mid-50s.
- The GA's best-of-generation is optimistic (selection on noise): best ≈ 0.57–0.58 against 0.53–0.565 validated.

## Next
- Self-play-measured values stay the drafting source.
- Don't spend more GA time on rules2 weights without a new genome.

## Sources
- Run folder `mtg/data.nosync/runs/heur-ga` (log.jsonl, status).
- `mtg/data.nosync/heur-lab/ga/*.log`, `best-*.log`.
- Validation re-scored on 2026-12-21 from the val-*.jsonl files; the numbers match the transcript.
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`:
  - user requests 2026-12-19 13:46–14:14 UTC;
  - results message 2026-12-20 04:22 UTC: 36.9 / 53.4 / 56.5 / 71.8%.
- `agentwr.py` is copied from the scratchpad and was written later, on 2026-12-20. The original 12-20 scoring script was not recovered.
- High confidence.
