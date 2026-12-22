---
id: 2026-12-18-infra-ssd-writes
title: SSD wear from training — who writes 30–50 MB/s, and records on a RAM disk
area: infra
kind: probe
status: done
started: 2026-12-18 13:34
ended: 2026-12-18 21:17
machine: both
asked_by: user
recorded: reconstructed (commit 50db813 message; session transcript 4a81ad7f 2026-12-18/19)
related: [2026-12-16-infra-brass-disk-thin-nets, 2026-12-18-mtg-bridge-run]
---

## Question
Is running both computers at full load around the clock dangerous, and if the SSDs are wearing, where do the writes come from and how can training write less? The user asked whether this much load was dangerous, then "If this is a worry, how can we write less to the [SSD]?" and wanted it fixed "on both pcs" (2026-12-18).

## Setup
- **Mac:** lifetime SSD writes since the last restart; live write rate during training; swap counters; `fs_usage` run by the user with training stopped (idle baseline). Then the bridge run's `bridge-draft` was run alone for a few minutes and its write rate measured. Commands: `code/commands.md`.
- **PC:** per-process `IO Write Bytes/sec`, paging-file use, and the drive model, through the PC's Claude session.
- **Fix** (commit `50db813`, "Training writes ~40x less to the SSD"):
  - macOS: each PPO iteration's scratch directory goes on a 2 GB RAM disk (`/Volumes/SelfplayScratch`, made with `hdiutil` on first use, with a fallback to disk for an iteration that doesn't fit; `SELFPLAY_SCRATCH=disk` turns it off).
  - Windows: `records.rs` creates shard files with `FILE_ATTRIBUTE_TEMPORARY`.
  - Both: `state.pt` is written every 10 iterations and at any stop. A resume after a crash rolls back the outputs of later iterations.
- Re-measured: Mac with `bridge-draft` alone; PC with `bridge-play` on the rebuilt binary.

## Decision rule
None set before measuring. Implied acceptance: wear well under 1% of the drive's rated life over the weekend run.

## Results
- **Mac before:**
  - 69 TB written to the internal 2 TB SSD in the 23 days since restart, about 3 TB/day.
  - 30–50 MB/s during training, about 1 MB/s idle.
  - The idle `fs_usage` ruled out Spotlight and git. No swapping during the single-job test, so swap was ruled out too.
- **Cause:** training's own scratch files. Each FDN draft iteration wrote about 360 MB of uncompressed training records (14 files), read once and deleted about 15 s later, plus a 36 MB `state.pt` and an 11 MB net. That accounts for about 27 of the 44 MB/s measured; the rest was not traced. A single run wrote roughly 2–4 TB/day.
- **Mac after `50db813`:** `bridge-draft` alone **44 MB/s → about 1 MB/s** (the idle level), i.e. about 3.8 TB/day → about 0.1 TB/day. A stop-now saved at iteration 249 as designed.
- **PC:**
  - Drive: ADATA LEGEND 860, 2 TB.
  - The dashboard's "9.2 GB swap" was a measuring artefact: Windows committed memory. The real paging file held 255 MB.
  - Training wrote about 3.8 MB/s before the fix and about **3.8 MB/s after** it. `FILE_ATTRIBUTE_TEMPORARY` didn't help, because records live about 30 s and the cache flushes them before deletion.
  - 3.8 MB/s is about 0.25–0.33 TB/day, under 1 TB for the weekend.
  - Every-10-iterations `state.pt` works there.

## Verdict
The Mac's wear was real: at the old rate a typical 2 TB drive (about 1,200 TBW; Apple publishes no rating) would be used up in a little over a year. It was caused by training scratch files, not swap or indexing, and the RAM disk fixed it (about 40× less). The Windows fix did nothing measurable. The PC's rate was already acceptable, so it was left for the weekend.

## Next
- Open for the PC (not done): pass records to Python without files (pipe or shared memory), or a RAM-disk driver (a download that needs the user's OK).
- The ~17 MB/s of Mac writes not explained by records and checkpoints was never traced; it disappeared with the fix, so likely related.
- If writes rise again, check `/Volumes/SelfplayScratch` exists and that `SELFPLAY_SCRATCH` isn't set to `disk`.

## Sources
- Commit `50db813` message (2026-12-18 20:42; the 44 → 1 MB/s figure) (certain).
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`, 2026-12-18 18:21–2026-12-19 02:17 UTC: the user's questions, the 69 TB figure, the PC findings (cross-session messages from the PC's session), the cause and the after-measurements (certain for the numbers quoted).
- The exact Mac rate-sampling command is not recovered.
- Times are local (UTC−5).
