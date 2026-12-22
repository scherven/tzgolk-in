---
id: 2026-09-09-tzolkin-research-free-grant
title: What a research track is worth when handed over free - all four tracks, depth ladders, grant day (R9, R11, R13, R14, R18)
area: tzolkin
kind: test
status: done
started: 2026-09-09 16:46 EDT
ended: 2026-09-09 17:23 EDT
machine: mac
asked_by: user
recorded: reconstructed (from rs/docs/FINDINGS-research-value.md R9, R11, R13, R14, R18, rs/data.nosync/races/g_*.jsonl and sanity_*.jsonl, subagent a79d54e9)
related: [2026-09-09-tzolkin-research-forced-wave, 2026-09-09-tzolkin-research-eval-vs-causal, 2026-09-09-tzolkin-trackshape-per-track-race]
---

## Question
Forcing measures benefit minus price in one number. What is the benefit alone? Hand the candidate the levels at day 0, free (`--grant`), and measure:
- the benefit, and so the price (grant minus force);
- how benefit grows with depth, per track;
- how it decays with the day it is granted.

This was the user's "long-term effects of research … if they are undervalued" question, made causal.

## Setup
- Code:
  - `rlab-r6` adds `--grant A3[,R1]`;
  - `rlab-r7` adds `@D` grant day; it produced `g_*`;
  - `rlab-r8` produced `g_C1`, `g_C2`, `g_A2`.
  - The committed successor is `rs/src/bin/rlab.rs` @ `5a8f9d1`.
- Scripts are in `../2026-09-09-tzolkin-research-forced-wave/code/` (`07_grant.sh.cmd.txt`, `09_grant2.sh.cmd.txt`, `10_grant3.sh.cmd.txt`), along with the patch commands in `rlab_commands.txt`.
- Parser sanity runs: `rlab-r6 --grant A3` and `rlab-r7 --grant A3` / `A3@21`, 3 blocks each (`sanity_gA3`, `sanity_g0`, `sanity_g21`). `g0` and `gA3` are identical, as they should be.
- Agent `heuristic:full`, `--force none`, `hits = 0` by construction; 32-48 blocks per arm; seeds 700000+.

## Decision rule
none set. Price = grant - force at the same levels. "Worth buying" means benefit / price > 1.

## Results
Maxed tracks granted at day 0 (R13):

| track | causal free value | win | forced (benefit - price) | price | benefit / price |
| --- | --- | --- | --- | --- | --- |
| Architecture `C3` | **+23.52** [+20.84, +26.20] | 0.90 | -5.38 | 28.90 | **0.81** |
| Theology `T3` | +15.96 [+14.48, +17.44] | 0.81 | — | — | — |
| Agriculture `A3` | +7.49 [+5.81, +9.18] | 0.49 | -10.94 | 18.43 | 0.41 |
| Extraction `R3` | +4.51 [+3.02, +6.00] | 0.34 | — | — | — |

Depth ladders (R11, R18):

| track | level 1 | level 2 | level 3 |
| --- | --- | --- | --- |
| Agriculture | +1.28 [-0.02, +2.58] | +2.59 [+1.28, +3.90] | +7.49 |
| Architecture | +4.37 [+2.90, +5.83] | +13.05 [+11.34, +14.75] | +23.52 |

- Agriculture's marginal value per level is 1.28 / 1.31 / 4.90 (65% at level 3).
- Architecture's is 4.37 / 8.68 / 10.48 (45% at level 3).
- Breadth is worthless: `A1,R1` gives +1.14 [-0.49, +2.77].

Grant day for maxed Agriculture (R14):

| day granted | 0 | 7 | 14 | 21 |
| --- | --- | --- | --- | --- |
| value | +7.49 | **+7.67** | +3.62 | +2.26 |
| relative | 1.000 | 1.023 | 0.483 | 0.302 |

The curve is flat to day 7, then drops at day 14. Temples score on days 14 and 27, so a track held through both scorings is worth about twice one held through one.

Mechanism (A3 granted, against its baselines): workers placed +2.82, corn paid to place +5.63, temple sum +0.72, buildings -1.27. `C3` granted builds 9.14 buildings a game against 2.71 for its baselines.

All `g_*.jsonl` means were recomputed from disk on 2026-12-21 and match the doc. Copies are in `results/`.

## Verdict
Research has real value: maxed Architecture is worth +23.5 and wins 90% of games. But on this board no track is worth its acquisition price. Benefit / price is 0.29 for A1, 0.41 for A3 and 0.81 for C3.

Value is convex in depth (it sits at level 3) and differs by track: there is a 5.2× spread between tracks.

Both readings of the user's intuition hold:
- the compounding engine exists, on Architecture rather than Agriculture;
- buying research early still loses.

Known biases (R17) push Architecture toward break-even:
- the forcing policy is crude (only a 19% cheaper acquisition would break even);
- the granted seat never plans around its track.

## Next
- The per-track and level-3 shape drove R16's proposal. See [2026-09-09-tzolkin-research-eval-vs-causal](../2026-09-09-tzolkin-research-eval-vs-causal/README.md), and the prepared race [2026-09-09-tzolkin-trackshape-per-track-race](../2026-09-09-tzolkin-trackshape-per-track-race/README.md).
- Open and never run: a smarter Architecture acquisition policy (R17.1); grants for Extraction and Theology at level 1 (the track-shape doc §8 flags that these are missing).
- Don't re-measure Agriculture's price. Its break-even would need a 59% cheaper acquisition, which is implausible.

## Sources
- `rs/docs/FINDINGS-research-value.md` R9, R11, R13, R14, R17, R18.
- Data: `rs/data.nosync/races/g_{A1,A2,A3d00,A3d07,A3d14,A3d21,AR1,C1,C2,C3,R3,T3}.jsonl` and `sanity_{g0,g21,gA3}.jsonl`.
- Subagent transcript `c022ad4d…/subagents/agent-a79d54e95e858af30.jsonl` (2026-09-09 20:37-21:19Z).
- Confidence: high.
