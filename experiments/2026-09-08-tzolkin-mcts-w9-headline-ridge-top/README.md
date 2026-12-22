---
id: 2026-09-08-tzolkin-mcts-w9-headline-ridge-top
title: Wave w9 on a frozen binary, headline on HEAD, pmin x budget additivity, where the ridge tops out, memory ceiling
area: tzolkin
kind: arena
status: done
started: 2026-09-08 20:13
ended: 2026-09-09 04:14
machine: mac
asked_by: user ("Continue everything", c022ad4d 2026-09-09 00:08 UTC); agent picked OVERNIGHT open items 3-4
recorded: reconstructed (rs/docs/FINDINGS-mcts.md, commit eee9279 + MCTS subagent transcript a2302a516aea81354, 2026-09-09 00:10-08:13 UTC)
related: [2026-09-08-tzolkin-mcts-deep-resweep-pmin, 2026-09-09-tzolkin-ladder-final]
---

## Question
1. On one pinned binary at HEAD with `eval.rs` frozen, how far does `mcts:8192:heuristic:deeper` beat `heuristic:full` and the old champion?
2. Does `pmin=2` stack with the budget or just add to it?
3. Where does the budget ridge top out?
4. What did `c949bcf` (BOARD_SCALE 0.65 → 0.80) do to the measured margins?

## Setup
- Recovered, verbatim:
  - `code/arena_v9.rev` (the binary fingerprint);
  - `code/supervise.sh` (+ `supervise.v1.sh`), `code/serial.sh` (+ `serial.v1.sh`);
  - `code/did.py` (difference-in-differences);
  - `code/st.sh`;
  - job lists `code/w9deep.v1.txt`, `code/w9light.txt`.
- The later w9deep edits and every arena, sprobe and cost command are in `code/arena-and-probe-commands.log` (53 calls).
- Code:
  - `arena_v9` / `sprobe_v9` at HEAD `48c39bd` (`eval.rs` sha `cb56446`, `mcts.rs` sha `7d6bada`), carrying the headline.
  - `arena_v8` (`5318276`), carrying the deep ladder, because its 8,192 arms were already at 600 blocks.
  - Fingerprints in `mc/bin/*.rev`. `examples/nametest.rs` was checked before racing.
- Runs: `w9-null-greedy`, `w9-oldchamp-vs-greedy`, `w9-champ-vs-greedy`, `v8-32768cp002`, `v8-32768pmin2`, `v8-65536pmin2`. Seed 3000000, solo.
- Deep arms ran one at a time through `mc/serial.sh` (round-robin chunks, same seed prefix), restarted by `mc/supervise.sh`, at `--concurrency 1`.
- Machine: shared with 7–46 `evalab` processes (eval workstream). The arms got about 2 of 14 cores.

## Decision rule
- Never pool `w9-` with `v8-`/`v6-` rows.
- Stacking is tested by difference-in-differences on shared seeds. "Additive" means the DiD interval covers 0 and excludes about ±1.5.

## Results
Headline on HEAD:

| run | blk | centred | 95% CI | win |
|---|---|---|---|---|
| `w9-null-greedy` | 237 | +0.00 | -0.03..+0.03 | 0.250 |
| `w9-oldchamp-vs-greedy` (`mcts:2048:heuristic:quality`) | 243 | **-0.40** | -0.95..+0.16 | 0.222 |
| **`w9-champ-vs-greedy` (`mcts:8192:heuristic:deeper`)** | **186** | **+7.45** | **+6.86..+8.04** | **0.509** |

- Paired on seed, champion − old champion: **+7.94** (+6.98..+8.90, 129 blk, p=3e-59).

What `c949bcf` did to each matchup (v9 − v8, paired):

| matchup | v9 − v8 | note |
|---|---|---|
| control | +0.01 | — |
| old champion | -3.78 | — |
| champion | **-5.88** | -7.29..-4.47, 65 blk |
| `heuristic:full` vs `random` | **+6.75** | +5.22..+8.28, 54 blk |

The evaluator got better and greedy gained most, so the search's marginal contribution shrank.

`pmin=2` increment, by platform and budget:

| platform / budget | `pmin=2` − `pmin=3` | 95% CI | paired blk |
|---|---|---|---|
| v6, 8,192 | +4.73 | +3.22..+6.24 | 50 |
| v8, 8,192 | +2.78 | +2.39..+3.16 | 600 |
| v9 (HEAD), 8,192 | +3.04 to +3.12 | +2.17..+4.00 | 117–120 |
| v8, 32,768 | +3.19 | +2.22..+4.16 | 117 |
| **DiD 32,768 − 8,192** | **+0.33** | **-0.99..+1.64** | **117** |

Ridge (v8):

| contrast | centred | 95% CI | paired blk |
|---|---|---|---|
| `32768:deeper` − `8192:deeper` | **+4.38** | +3.48..+5.28 | 118 |
| `32768:cp=0.02` − `8192:cp=0.02` | +4.03 | +3.14..+4.92 | 127 |
| `65536:deeper` − `32768:deeper` | **-0.79** | -3.46..+1.88 | 9 |

The v6 look at the same step read +0.70 (14 blk).

Cost on HEAD (user CPU, 228-turn sample):

| spec | ms/turn | x old champion |
|---|---|---|
| `mcts:2048:quality` | 18.75 | 1.0 |
| `8192:cp=0.02` | 186.47 | — |
| `8192:deeper` | **182.02** | 9.7 |
| `32768:deeper` | **822.87** | 43.9 |

`pmin=2` is therefore 0.98x, i.e. free. This corrects the earlier 1.15x.

Memory ceiling:
- The 06:00 claim of "~1.6 GB per 32,768 game" was wrong: RSS was sampled at a peak of ~850 MB, and it oscillates.
- The real killer was system-wide memory pressure (compressor plus swap at 9.4 of 10.2 GB) from the neighbours.
- Two 32,768 arenas cannot coexist; one can.
- 65,536: 25 consecutive launches were killed within ~70 s while 8.6–10.4 GB was reported "available".

## Verdict
- **Strongest spec: `mcts:32768:heuristic:deeper`** (823 ms/turn).
- `8192:deeper` gives four fifths of the strength at 182 ms.
- The three constants are additive: `c_puct` sets descent length, budget supports the tree, `pmin` fixes narrow nodes.
- The 8-block +17.05 "stacking" signal was noise. This is the third time an 8–13-block reading moved by 2x or more, and the first time it changed the answer.
- 65,536 is unresolved: 9 blocks, directional only.

## Next
- Fed the final ladder ([2026-09-09-tzolkin-ladder-final](../2026-09-09-tzolkin-ladder-final/README.md)).
- Rules:
  - On a shared box, serialise the largest-memory arms instead of gating them on `vm_stat`.
  - Do not quote fewer than ~50 blocks as a result.
- Do not retry 65,536 on a 24 GB shared Mac.

## Sources
- `rs/docs/FINDINGS-mcts.md`: "The answer, if you read nothing else" and wave `w9` entries 20:13, 20:18, 20:19, 20:37, 21:12, 21:25, 01:20, 04:00 (×2), 03:50, 04:11 FINAL.
- `git show eee9279`.
- Confidence: high for logged numbers. Run files and the `mc/` scripts (`sum.py`, `pair.py`, `did.py`, `supervise.sh`, `serial.sh`) are lost.
- Subagent transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a2302a516aea81354.jsonl`.
