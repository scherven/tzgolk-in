---
id: 2026-12-21-infra-compute-options
title: Compute options — rent cloud CPUs, buy a machine, or stay on the Mac and PC?
area: infra
kind: analysis
status: done
started: 2026-12-21 18:10
ended: 2026-12-21 18:28
machine: mac
asked_by: user
recorded: reconstructed (report mtg/research/bridge2/06-compute.md, uncommitted at the time; session transcript c33f5133 2026-12-21)
related: [2026-12-16-infra-machine-bench, 2026-12-21-infra-selfplay-runner-speedups]
---

## Question
Is training limited by compute, and if so is it worth renting cloud machines or buying hardware? The user, 2026-12-21: "can we try bigger nets, more training, etc or is a paradigm shift needed? have agents (and yourself) think on this and run experiments. if we're limited by compute, think about that too". The next decision depended on it: whether to scale up expert iteration (100 rounds) or more bridge-style runs on hired machines.

## Setup
- A background research agent ("Compute options", agent `ac7590f6f38e02479`) in session `c33f5133`. It reads the code and prices only; nothing was built or benchmarked, and no account was created.
- Workload unit: PE-h, one M4 Pro performance core for an hour.
  - Assumptions: Mac = 11.6 PE (10P + 4E at 0.4); PC = 22.6 PE (from 39 vs 20 games/s); one SMT core = 1.25 threads. Every PE-h figure is −25%/+20%.
- Measured inputs: 20 games/s on the Mac and 39 on the PC; 2,418 s per play-expert round (mean of rounds 1–5, about 10M simulations); the bridge run's game counts.
- Prices: spot and on-demand from third-party trackers, read on 2026-12-21. Per-core speed came from PassMark single-thread scores, not our engine.
- Report: `mtg/research/bridge2/06-compute.md` (12.8 KB; copy in `results/06-compute.md`).

## Decision rule
The report wrote its own rule. Let H = PE-h / 22.6 / S, where S is the engine speed-up, so H is hours on the PC.
- H < 24 h: run at home.
- 24–72 h and not blocking: run at home over a weekend.
- More than 48 h and blocking, or parallel arms: rent spot at about $0.02 per PE-h.
- Month-long nonstop work: price a dedicated server.
- **The method is still flat: don't rent.**

## Results
| Job | PE-h | PC alone |
|---|---|---|
| 1,000 plain games | 0.16 | 26 s |
| 1 expert round | 14 | 40 min |
| 100 expert rounds | 1,400 | 67 h |
| Bridge-style run | about 500 | about 22 h |

- **Renting:** 100 expert rounds on an AWS c8a.48xlarge spot (134 PE) take about 10 h for $23–36; on Graviton c8g spot about $8–36. A bridge-style run takes about 4 h for $8–13.
- **Buying:** a $1,800 mini PC (about 14 PE) breaks even in about 9–10 months of 24/7 use against spot; a used dual-EPYC in 3–4 months, but it's loud and hot. Verdict: don't buy.
- **Engineering found by reading the code:**
  - a Linux build looks fine;
  - `RUSTFLAGS="-C target-cpu=native"` is missing, so x86 builds use SSE2 only (the PC probably too);
  - the static per-thread split already gives the slowest thread 18–44% extra work and would idle most of a 192-thread box;
  - trainctl must never be exposed to the internet (one token, plain HTTP, can start arbitrary job commands); use SSH tunnels and a throwaway token.
- **Proposed pilot before spending:** one 64-core spot box for 2–3 h, under $5. Measure games/s at 1, 16 and 64 threads, one search chunk with 1 vs 4 processes, and parity against the Mac.

## Verdict
Not compute-limited in a way money fixes yet. Expert-iteration rounds 0–6 were flat against c08, so more compute hasn't been shown to help. Recommendation: don't rent or buy now. Land the engine and runner speed-ups first; at a speed-up of about 3×, today's experiments fit at home. Rent spot for bursts or parallel arms later, after a $5 pilot. Creating a cloud account and spending money are the user's calls; nothing was done.

Unverified: the PC's CPU and GPU models, engine speed on any non-Apple CPU, official price pages, cloud quotas.

## Next
- The shared work queue (`ddbf39b`, `2026-12-21-infra-selfplay-runner-speedups`) fixes the static split flagged here.
- Open: check the PC's CPU model and try `target-cpu=native` there; it costs nothing.
- Don't redo this pricing without new prices or a method that improves with compute.

## Sources
- `mtg/research/bridge2/06-compute.md` (written 2026-12-21 18:28, untracked when read; copied to `results/`) (certain).
- Transcript `c33f5133-be31-4c27-a4d8-88f3b7b7589e.jsonl`: the user's message 2026-12-21 23:06 UTC and the agent list in compaction summaries (certain).
- Times are local (UTC−5); `started` is approximate.
