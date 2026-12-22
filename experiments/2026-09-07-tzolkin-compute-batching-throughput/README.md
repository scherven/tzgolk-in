---
id: 2026-09-07-tzolkin-compute-batching-throughput
title: Tzolk'in compute — what a forward pass costs, what batching buys, and how much self-play the Mac can make
area: tzolkin
kind: probe
status: done
started: 2026-09-07 02:47 UTC
ended: 2026-09-07 (TRAINING.md §2.1 measurement, time unrecorded)
machine: mac
asked_by: user
recorded: reconstructed (rs/docs/COMPUTE.md, LEARNING.md §4.4, TRAINING.md §2.1/§9, transcript c4bd7590 subagent a9d30033; see Sources)
related: [2026-09-07-tzolkin-net-runsh-first-loop, 2026-09-09-tzolkin-compute-net-in-arena-cost]
---

## Question
How much self-play can this project produce for free, and where does the time go: move generation or the network? The user asked (2026-09-07 02:42 UTC) "could we use like google colab or something? … i also have a windows machine with a pretty powerful gpu - maybe worth looking into?" and had ruled out spending money. `LEARNING.md` §0(a)/§4.4 had *guessed* that move generation is the bottleneck and the whole Mac does ~65,000 evals/s; the decision hanging on it was whether to build a batching evaluator before anything else, and whether to plan for the Windows GPU / Colab / Kaggle.

## Setup
- Code: benchmarks were standalone and never committed: C harnesses over Accelerate (`gemm.c` single-GEMM shapes, `amx.c` thread scaling, `enc.c` CPU-side bound, `net.c` whole-forward-pass model with 29 GEMMs over 16.4 MB of distinct weights), Rust scratch bins on an rsync'd copy of the repo (`encbench.rs` encode/edges/choices cost, `hashbench.rs` transposition key hashing), and `calc.py` for games/hour arithmetic. All copied verbatim in `code/` (each file is the Bash call that wrote and ran it).
- The whole-machine pipeline number came later the same day from the real `selfplay` driver (TRAINING.md §2.1): `--agent mcts:64:net-random:small`, 2,048 games, 14 cores, varying `--concurrency` and `--batchers` (commit `944a06a`, `rs/src/bin/selfplay.rs`).
- Machine: M4 Pro, 10 P + 4 E cores, 24 GB, macOS 15.3.1, `VECLIB_MAXIMUM_THREADS=1`.
- GPU/Colab/Kaggle numbers are **modelled from published specs, not measured** (COMPUTE.md §2.3, §3.3-3.4).

## Decision rule
None set in advance. Implicit: if batching is worth an order of magnitude, put a batching evaluator behind the `Evaluator` trait before anything else.

## Results
Measured (COMPUTE.md §1.2-2.2):

| quantity | value |
|---|---|
| `encode` → `[f32; 3072]` | 0.63 µs |
| `choices_for_worker` at `Take` | 0.593 µs (width p50 2, p99 54, max 249) |
| transposition lookup SipHash / FxHash (320-byte key) | 0.586 / 0.406 µs |
| CPU-side cost per leaf (encode + descent + backup) | ~3 µs |
| net forward, batch 1, 1 thread | 182 µs → **5,491 evals/s** |
| net forward, batch 256, 1 thread | 2,297 µs → **111,469 evals/s** (20.3x) |
| batch 128, 8 threads | 350,698 evals/s |
| SGEMM `64x512x512` aggregate, 1/2/4/8 threads | 1,705 / 3,428 / 3,504 / 3,841 GFLOP/s (two AMX clusters, saturated at 2 threads) |

Real pipeline, whole machine (TRAINING.md §2.1):

| shape | games/s | evals/s |
|---|---|---|
| one game per core, unbatched | 12.3 | ~82,000 |
| 512 in flight, 3 batchers | 19.6 | 131,000 |
| 2,048 in flight, 3 batchers | **26.2** | **175,000** |
| 2,048 in flight, 10 batchers | 22.8 | 152,000 |

Per-core batching is 6.1x (18,900 → 115,000 evals/s, Arch::SMALL) but the whole-machine gain is only **2.1x**, because the unbatched baseline was already using all 14 cores. A 09-07 smoke run of the real loop measured 98,927 evals/s at mean batch 65.4 (transcript c4bd7590, 12:49 UTC).

## Verdict
LEARNING.md §0(a) was wrong: after the factored tree (SEARCH.md §2.4) the network, not move generation, is the cost — ~9 µs of core time per eval at batch 256 vs ~3 µs for everything else. Its "65,000 evals/s" was 5.4x low against the isolated benchmark, but COMPUTE.md's own 350,698 evals/s headline was ~2x optimistic against the end-to-end driver: **plan from 175,000 evals/s on this Mac.** The 6-19 M games/week headline in COMPUTE.md §5 rests on modelled GPU numbers and on that optimistic Mac row; treat it as an upper bound. Colab was written off on terms-of-service grounds, Kaggle kept only for compute-in/table-out jobs.

## Next
- The batching evaluator (`NetBatch`/`BatchQueue`, `--concurrency/--batch/--batchers/--linger-us`) was built and is in `944a06a`; defaults 512 in flight, 3 batchers.
- TRAINING.md §9 took COMPUTE.md §7's advice: spend the surplus on depth (3,200/400 sims) not games.
- Inside an arena, where blocks in flight are few, the realised batch is 5-11 and none of these numbers happen — see 2026-09-09-tzolkin-compute-net-in-arena-cost.
- Do not re-derive the per-core 20x as a whole-machine speedup; it is 2.1x.

## Sources
- `rs/docs/COMPUTE.md` §1-2 (measured) and §2.3-5 (modelled; labelled so in the doc), committed in `944a06a` (2026-09-07 10:10 EDT).
- `rs/docs/LEARNING.md` §4.4 (the earlier single-GEMM benchmark and the 65,000 evals/s estimate), `rs/docs/TRAINING.md` §2.1 and §9.
- Transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c4bd7590-6b82-4185-8b9a-4915817d4c60.jsonl` (user request 02:42 UTC) and its subagent `agent-a9d30033fc1103274.jsonl` ("Investigate free compute options", 02:47-03:15 UTC) for the harness code.
- Confidence: numbers are certain (copied from the docs that the measuring agent wrote); the start/end times are the agent's run window (02:47-03:15 UTC) plus the later §2.1 pipeline measurement whose exact time is not recorded.
