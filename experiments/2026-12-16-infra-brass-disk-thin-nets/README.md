---
id: 2026-12-16-infra-brass-disk-thin-nets
title: Disk audit of Brass training data, and thinning saved nets to one per 100 iterations
area: infra
kind: audit
status: done
started: 2026-12-16 10:02
ended: 2026-12-16 10:28
machine: mac
asked_by: user
recorded: reconstructed (session transcript d34fba56 2026-12-16; commit d3194a2)
related: [2026-12-18-infra-ssd-writes]
---

## Question
"how much disk usage does brass training use" (user, 2026-12-16), and does it need cleaning up? Training ran around the clock on a 2 TB Mac SSD that other projects share.

## Setup
- Measured with `du` over `brass/data.nosync/` while 4p-cont was training.
- Tool written for the cleanup: `selfplay/tools/thin_nets.py` (commit `d3194a2`, "keeps one net per 100 iterations plus anything referenced").
  - A dry run lists what would go; `--delete` removes it.
  - Kept: one net per 100 iterations plus the newest; fixed eval opponents; any checkpoint named in docs, tools, campaigns, league files or benchmarks; the last 200 iterations of the live run.
- Checked first: training samples past-net opponents from every 10th saved net, so one per 100 still spans the history.
- Command: `python3.12 selfplay/tools/thin_nets.py brass/data.nosync/runs --delete`.

## Decision rule
None set. The user OK'd the deletion after the audit ("I won't delete anything unless you ask").

## Results
| What | Size |
|---|---|
| All Brass data | 52 GB (236 GB of disk free) |
| All training runs | 49 GB |
| 4p-cont (live run) | 16 GB: 1,820 saved nets at 6.6 MB = 11 GB, game records 4.9 GB (0.34 MB/iteration) |
| Other old runs | 33 GB |
| Test and benchmark results | 2.4 GB |

- Growth: about 1 MB per iteration, about 7 GB/day while 4p-cont trains.
- Thinning: the dry run listed 2,937 nets (19.6 GB) to delete across 28 runs, 2,513 kept. 4p-cont accounted for 10.3 GB.
- After the deletion: 34 GB of Brass data, 253 GB free. 4p-cont kept training without errors.

## Verdict
Disk space was not a constraint: about a month of nonstop training fits. Saved nets, not game records, are what grows, and one per 100 iterations is enough for league sampling and benchmarks. Recorded games were left alone because habit counts and Pottery start positions are cut from them.

## Next
- Rerun `thin_nets.py` when space matters; it is game-agnostic (any `runs/*/nets`).
- Two days later SSD *wear* (bytes written per day), not space, turned out to be the real storage problem: `2026-12-18-infra-ssd-writes`.

## Sources
- Transcript `d34fba56-b6c0-41b4-8a8f-9cf02094f368.jsonl`, 2026-12-16 15:02–15:28 UTC (certain for all numbers).
- Commit `d3194a2` (`selfplay/tools/thin_nets.py`).
- Times are local (UTC−5).
