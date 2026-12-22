---
id: 2026-12-16-infra-update-speed-mps
title: Training-update speed in the shared trainer — count-matrix sums, device-side gather, torch 2.5 → 2.15 for the Mac GPU
area: infra
kind: test
status: done
started: 2026-12-16 19:45
ended: 2026-12-16 21:01
machine: both
asked_by: user
recorded: reconstructed (commit messages 99a1269, d12df7f, 6e563fa; bench A/B file; session transcript 4a81ad7f 2026-12-16/17; memory multi-machine.md)
related: [2026-12-16-mtg-bench-speed, 2026-12-16-infra-machine-bench]
---

## Question
Why does a PPO training update take so long (FDN draft: about 68 s per 1,000-game iteration against 8 s of collection), and can the shared trainer (`selfplay/train/model.py`, `ppo.py`, `shards.py`) make it faster for every game? Specific questions:
1. What is the update actually spending its time on?
2. Does gathering minibatches on the device beat the host gather?
3. Can the Mac's GPU (MPS) be used? It crashed in torch 2.5.0 and was slower than the CPU there.

The user, 2026-12-16 evening: "alright run all the speedups and a/b tests to find the best, we start pair training at midnight". MTG-layer A/Bs from the same evening (threads, lanes, runaway-game caps) are in `2026-12-16-mtg-bench-speed`; this record is the shared-trainer part.

## Setup
- **Profile:** `PPO_TORCH_PROFILE=N` (torch profiler op table for N minibatches) on a real FDN draft iteration, CPU, Mac.
- **Count-matrix sums** (Mac, commit `99a1269`): sparse id and entity sums done as a count matrix times the table (dense while rows × table ≤ 64M, sparse above), instead of gathering about 200k width-wide rows per minibatch and scatter-adding them back.
- **Device-side gather** (written on the PC, branch `pc/gpu-update-gather`, commit `d12df7f`, merged in `6e563fa`):
  - ragged columns are copied to the device once per iteration and gathered there;
  - loss stats are summed on the device;
  - no per-minibatch host syncs.
  - `SELFPLAY_HOST_GATHER=1` restores the old path.
- **A/B of the gather** (`mtg/tools/ab.py`): Mac, MPS, FDN, release binaries, 2 iterations × 2 repeats, 1,000 games, 14 threads. File: `experiments/2026-12-16-mtg-bench-speed/results/Mac-ab-20261216-210137.json`.
- **torch 2.15 test:** installed first in a separate test venv. The same draft, play and build updates were run on MPS and on CPU with the same torch, and Rust/PyTorch logp parity was checked on every iteration.
  - The system Python 3.12 was then upgraded with the user's OK: torch 2.5.0 → 2.15.0, torchvision 0.19.1 → 0.29.2.
  - `~/.trainctl.json` was set to `"device": "mps"`.
  - Commit `b1d640b`: bench picks CUDA, then MPS, then CPU.
- Load: the FDN/DSK engine agent was compiling throughout (load 10–20), so CPU timings are noisy.

## Decision rule
None written down beyond: keep a change only if Rust/PyTorch parity stays under 1e-6 and it is faster; ask the user before changing the system torch (it is shared with Brass and Tzolk'in).

## Results
- **Profile:** the network maths was only **6%** of the draft update. Most of the time went into the card-feature sums: each minibatch copied about 200,000 card vectors and scatter-added them into an 864-row table.
- **Count-matrix sums (CPU):** 8 draft minibatches 2.88 s → 0.63 s of CPU.

  | Layer | Update before | After |
  |---|---|---|
  | draft | ~68 s | ~20 s |
  | play | 11–17 s | ~8 s |
  | build | 3.4 s | ~2.4 s |

  Parity stayed under 1e-6 on all three layers.
- **Device vs host gather** (MPS, mean of 2 repeats):

  | Layer | devgather update | hostgather update | it/h dev vs host |
  |---|---|---|---|
  | draft | 13.0 s | 17.95 s | 125 vs 106 (host −15.6%) |
  | play | 4.15 s | 4.15 s | 74 vs 78 (host +5.3%, collect noise; updates equal) |

  On CPU the merged code was as fast as the count-matrix version alone: 16–21 s draft update with or without the device gather. Device memory cost: about 425 MB of sparse ids for a 1,000-game FDN draft iteration.
- **torch 2.5 vs 2.15 on MPS:**
  - 2.5.0: MPS crashed, and the synthetic bench (`Mac.json`, 15:57) had MPS at 7,126 records/s against 15,324 on CPU, so CPU was 2× faster.
  - 2.15 (test venv), parity under 1e-6:

  | Layer | MPS update | CPU update (same torch) |
  |---|---|---|
  | draft | 9.1–9.4 s | 17.3–17.6 s |
  | play | 4.7–5.0 s | 7–20 s (load-affected) |
  | build | 2.3–3.1 s | 5.5–6.8 s |

- **Overall draft update:** about 68 s → about 9 s (about 7×). Draft went from 47 to about 210 iterations/hour on the Mac (dry run, 128 lanes).

## Verdict
The update was bound by host-side bookkeeping, not maths. Count-matrix sums gave about 3× on CPU, and on MPS the device gather is clearly better for draft (+18% it/h). MPS needs torch ≥ 2.15; with it the GPU halves the update and frees the CPU for collection.
- Unverified: a full training iteration of Brass or Tzolk'in on the upgraded system torch. Their scripts start, but none ran an iteration right after the upgrade.
- pip warned about tensorflow, gensim, numba and spacy against the existing numpy; that was already true before the upgrade and none of this repo uses them.

## Next
- Mac training runs on MPS (memory `multi-machine.md`, `mtg/TRAINING.md`: the Mac's GPU needs torch 2.15+). The PC uses CUDA.
- Brass and Tzolk'in share `model.py`, so they get the count-matrix speed-up too.
- Don't retry MPS on torch < 2.15. Don't re-profile the update without the torch op table (`PPO_TORCH_PROFILE`).

## Sources
- Commit messages `99a1269` (2026-12-16 20:27, numbers above), `d12df7f` (20:09), `6e563fa` (merge), `b1d640b` (torch 2.15 docs).
- A/B file `mtg/data.nosync/bench/Mac-ab-20261216-210137.json` (copy in `2026-12-16-mtg-bench-speed/results/`). Synthetic bench `Mac.json`.
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`, 2026-12-17 01:20–01:47 UTC (= 12-16 20:20–20:47 local): the profile, the MPS crash, the 2.15 test table, the upgrade report (certain).
- Memory `multi-machine.md` (upgrade note).
- Times are local (UTC−5).
