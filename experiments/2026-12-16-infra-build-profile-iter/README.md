---
id: 2026-12-16-infra-build-profile-iter
title: Why MTG builds took 8.5 minutes, and the --profile iter build (release without LTO)
area: infra
kind: test
status: done
started: 2026-12-16 15:31
ended: 2026-12-16 18:56
machine: mac
asked_by: user
recorded: reconstructed (session transcript 4a81ad7f 2026-12-16; mtg/Cargo.toml in 89f8d5e; memory mtg-build-speed.md)
related: [2026-12-16-infra-machine-bench]
---

## Question
"I feel like dev has been way slower for this than normal...is it because you're repeatedly fully building phase? can we speed this up at all? (e.g. write more between builds, or only run targeted builds)" (user, 2026-12-16). A second question followed: can a benchmark or A/B use the fast build instead of the 7.5-minute release build?

## Setup
- Timed a one-line change in `mtg/ai` under `cargo build --release`: wall time and CPU time, while an engine-fixer agent was also compiling.
- Added `[profile.iter]` to `mtg/Cargo.toml` (commit `89f8d5e`): `inherits = "release"`, `lto = false`, `codegen-units = 256`, `incremental = true`. Outputs go to `target.nosync/iter/`.
- Speed check of iter against release binaries on identical games (same seeds), per layer, during the bench work that evening (see `2026-12-16-infra-machine-bench`).

## Decision rule
None set.

## Results
- **Cause:** thin LTO re-optimised the whole phase engine into each of our 5–7 binaries on every build. A one-line change in our code took **8.5 min wall, 47 CPU-min**. Phase itself was not being recompiled.
- **iter profile:** one-time build about 11 min, then incremental rebuilds of about **3–5 s**. `cargo check -p mtg-room -p mtg-ai` takes about 40 s.
- **Runtime of iter vs release** on identical games: the build layer is about 8% slower on iter; play is within noise.
- Any edit inside phase still forces about a 5-minute engine recompile even on iter. A release build is about 7.5–8 min on the Mac (7.4 min on the PC, `-j 4`).

## Verdict
The slowness was link-time optimisation, not rebuilding phase. Use iter for development and first benchmark numbers. Release (LTO) only for training binaries, since build-layer speed differs by about 8%.

## Next
- Saved as a standing rule (memory `mtg-build-speed.md`) and given to every engine agent (`scratchpad/phase-agent-builds.md`): `cargo check` while editing, targeted `--bin` builds, the full test suite once at the end, batch several engine changes per build.
- The PC benchmark guide allows `--profile iter` for a first number before the release build.
- Don't time A/B speed comparisons on iter binaries when the build layer matters.

## Sources
- Transcript `4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl`: the user's message 2026-12-16 20:31 UTC; my answer 20:54 UTC; the iter vs release comparison 23:56 UTC (certain for the numbers quoted).
- `mtg/Cargo.toml` comment and profile (commit `89f8d5e`); memory `mtg-build-speed.md`.
- Exact start and end times are approximate. Times are local (UTC−5).
