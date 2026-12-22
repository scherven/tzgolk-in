---
id: 2026-09-10-infra-icloud-replay-loss
title: iCloud eviction silently lost a 15 h Tzolk'in self-play run (gen0022 -> gen0023)
area: infra
kind: audit
status: done
started: 2026-09-10 22:07
ended: 2026-09-11 09:26
machine: mac
asked_by: user
recorded: reconstructed (session transcript 7b34400e, commit 6242a94, memory note data-not-under-icloud; see Sources)
related: [2026-09-11-tzolkin-loop-small-ladder]
---

## Question
Why did a ~15 h self-play run (8,000 games by gen0022, the data for gen0023) finish
with **0 shards** and leave training to die on a missing `data/replay-gen0022`, and
how do we make sure no long run can lose its output silently again? The user pasted
the failing `ladder.py` output on 2026-09-11 and asked for a diagnosis; the whole
self-play ladder (one generation ≈ 15–20 h) depended on the answer.

## Setup
- The lost run: `rs/target/release/selfplay --agent 'mcts:2048:data/net/ckpt/gen0022.safetensors@0.5:cp=0.06,pri=eval' --games 8000 --concurrency 24 --out rs/data/replay-gen0022 --gen 22 --seed 1000000`,
  launched by `rs/tools/ladder.py` (commit 744d2ef) building gen0023. Repo at
  `~/Documents/GitHub/tzgolk-in`, i.e. inside iCloud Drive "Desktop & Documents".
- Its output (from the user's paste, see `results/lost-run-log-excerpt.txt`):
  `roll failed: No such file or directory (os error 2)` at every roll, then
  `8000 games, 756305 records, 0 shards, in 53496s (0.15 games/s)`.
- Diagnosis (agent, 2026-09-11 08:58–09:26 local): read `selfplay.rs` roll/append path
  and `ladder.py` (no `rmtree` of the replay dir); checked `fileproviderctl dump`
  (an iCloud file-provider domain with `supported KF: desktop,documents`),
  `brctl status` (`com.apple.CloudDocs` in full sync), `df -h` (disk 94 % full,
  ~114 GiB free), and the surviving `replay-gen21` (shorter run, intact). Commands
  were one-off shell inspections; nothing of them is worth keeping as code.
- Fix (committed later in 6242a94, 2026-09-23): `rs/data` renamed to
  `rs/data.nosync` (iCloud skips `*.nosync`) with `rs/data` a symlink to it,
  `.gitignore` entry `rs/data.nosync`; `rs/src/bin/selfplay.rs`: a failed `roll`
  sets `output_lost`, calls `interrupt::request_stop()` and exits 1 with an honest
  message instead of writing on into an unlinked file.
- Verification run by the agent: normal run through the symlink seals shards (exit 0);
  deleting the output dir mid-run stops in ~1 s with exit 1. `ladder.py` already
  aborts a generation on non-zero self-play exit.

## Decision rule
none set (diagnosis). Implicit: if the loss is environmental, move data out of the
synced tree before any further long run; harden self-play either way.

## Results
- Fingerprint: 756,305 records "appended" with no write error while every `rename`
  (roll) failed with ENOENT, and the directory was gone after exit. That is the
  signature of an open file whose path was unlinked: writes go to an orphaned inode
  that is freed at exit.
- Environment: `~/Documents` is under iCloud Drive Desktop & Documents sync; the disk
  was 94 % full (~114 GiB free) with an 11 GB old shard in `data/replay/`, conditions
  under which "Optimize Mac Storage" evicts aggressively.
- The earlier, shorter gen21 run in the same tree survived; this 14.85 h run did not.
- Cost: 14.85 h of self-play (8,000 games), unrecoverable. gen0023 self-play was
  restarted from scratch under the supervisor on 2026-09-11 16:03.
- After the fix: 0 output losses over the rest of the campaign (small ladder + MAIN
  ladder, 152 h unattended, `rs/data.nosync/loop/supervisor.log`).

## Verdict
The loss was environmental, not a code bug in the ladder: iCloud Drive removed the
growing self-play file from under the process. The iCloud cause is **inferred**
from the fingerprint and the sync/disk state, not observed directly (no iCloud log
of the eviction was found). The two fixes (data under `*.nosync`, fail-fast on a
lost roll) held for every later run.

## Next
- Standing rule (memory `data-not-under-icloud`): every training/self-play data
  directory in this repo lives under a `*.nosync` name with a symlink; if the
  symlink breaks or the repo is re-cloned, recreate it before any long run. Moving
  the whole repo out of `~/Documents` is the thorough fix and was not done.
- Long self-play now has the fail-fast path; the supervisor (`train_forever.py`)
  also verifies replay dirs before training (see 2026-09-11-tzolkin-loop-small-ladder).
- Do not re-diagnose a "0 shards / roll failed ENOENT" run from scratch: check
  whether its output dir is inside a synced folder first.

## Sources
- Session transcript `7b34400e-c59f-4c52-b34b-95603bf5ecd5.jsonl` (2026-09-11 12:58–13:26 UTC): the user's pasted log, the agent's diagnosis and verification messages. Certain.
- Commit 6242a94 message ("an iCloud eviction of the growing shard once cost a 15h run silently") and diff of `rs/src/bin/selfplay.rs`, `.gitignore`. Certain.
- Memory note `memory/data-not-under-icloud.md`. Certain.
- Start time 2026-09-10 22:07 local is computed from the run's 53,496 s duration and the paste time; approximate.
