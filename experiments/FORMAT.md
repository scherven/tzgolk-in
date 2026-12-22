# Experiment records

Every experiment in this repo gets one record. That covers every game, a run, a test, an arena, an audit, a probe or a pilot. The goal is that nobody retraces our tracks: before starting something, search here; after running it, record it here.

An experiment is anything run to answer a question, where the answer would change what we do. Routine monitoring and builds don't count. A smoke test counts only if its result was used.

## Layout

```
experiments/
  FORMAT.md                 this file
  INDEX.md                  generated table of every record (python3 experiments/exp.py index)
  exp.py                    new / index / check
  YYYY-MM-DD-slug/          one folder per experiment (date = when it started)
    README.md               the record (format below)
    code/                   code that ran and is NOT in a commit: scripts, inline snippets, configs
    results/                small result files (json/md/csv, < 1 MB each); big data stays in *.nosync
  recovered/                scratch files rescued before the record they belong to was written
```

Code that is committed is cited by commit hash and path, not copied. Code that only ever lived in a scratchpad, a heredoc or a shell command is copied into `code/` verbatim, with a note on where it came from.

## The record: README.md

Front matter, then the same seven sections in this order. Write "none" or "unknown" rather than dropping a section.

```markdown
---
id: 2026-12-21-phase0-tests            # = folder name
title: Phase 0 tests for the next bridge run
area: mtg                               # mtg | brass | wingspan | tzolkin | selfplay | infra
kind: test                              # run | test | arena | audit | probe | pilot | analysis
status: done                            # planned | running | done | stopped | abandoned
started: 2026-12-21 13:44
ended: 2026-12-21 23:10
machine: mac                            # mac | pc | both
asked_by: user                          # user (quote below) | agent (why it was worth running)
recorded: live                          # live | reconstructed (from what; see Sources)
related: [2026-12-20-bridge-run]        # other record ids
---

## Question
What we wanted to know, in one or two sentences, and why it mattered then
(what decision hung on it). Quote the user's request if they asked for it.

## Setup
- Code: commit `abc1234`, `mtg/tools/phase0.py`; uncommitted code in `code/`.
- Command: the exact command line(s), or the trainctl run/job and its config.
- Inputs: nets, decks, seeds, data sets (with paths).
- Scale and cost: games/deals/rooms, threads, wall time.
- Baselines/arms: what it was compared against (phase's AI is an arm in every MTG test).

## Decision rule
The rule set before the result was known ("if X ≥ Y, do Z"). "none set" if there wasn't one.

## Results
Numbers with their intervals and sample sizes. Tables are fine. Point to
`results/` files and to big data in `*.nosync` by path.

## Verdict
What the result means against the decision rule, in plain words. Say what is
unverified or confounded.

## Next
What it changed or what it led to (link record ids), and what we should NOT
try again without a new reason.

## Sources
Where this record comes from: run folders, logs, reports, commits, session
transcripts (file + date). For reconstructed records, say how confident the
reconstruction is.
```

## Rules

- **When:**
  - Create the record when the experiment starts (`python3 experiments/exp.py new SLUG --area mtg --kind test`), with status `running` and Question / Setup / Decision rule filled in.
  - Fill in Results / Verdict / Next when it ends.
  - Commit both times.
- **Long reports** (e.g. `mtg/BRIDGE_FINAL_REPORT.md`) stay where they are; the record links to them and carries the headline numbers.
- **Stopped or failed runs are recorded too.** They are the ones most likely to be retried by mistake.
- **No secrets** (the trainctl token, emails) and no training data in `code/` or `results/`.
- **Before proposing an experiment,** grep `experiments/` for it.
