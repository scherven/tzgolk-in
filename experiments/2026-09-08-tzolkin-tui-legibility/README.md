---
id: 2026-09-08-tzolkin-tui-legibility
title: TUI legibility checks for the champion (units, fold, no-freeze pty test, why-line threshold, explain mode)
area: tzolkin
kind: test
status: done
started: 2026-09-08 05:55
ended: 2026-09-23 22:10
machine: mac
asked_by: user (overnight deliverable, as recorded in OVERNIGHT.md: step through a game, see the moves it makes and its plan if it has one; 0fd36d9 responds to a user report that the "why" line "always says the search is buying something one ply cannot see")
recorded: reconstructed (rs/docs/FINDINGS-tui.md, commits + TUI subagent transcripts a58372a52a/aed2a5366a, main c022ad4d, and session 7b34400e for --explain)
related: [2026-09-09-tzolkin-ladder-final, 2026-09-07-tzolkin-plan-prior-value]
---

## Question
Can a viewer watch the champion (`mcts:8192:heuristic:deeper`, later `:32768`) in the TUI and correctly read what it is doing?
The specific worries:
- the screen must not freeze during multi-second searches;
- scores must carry the right units;
- the shortlist must not repeat one move;
- the "why" line must be honest;
- in explain mode, what is shown must be the search that actually chose the move.

## Setup
- Recovered, verbatim:
  - `code/aed2a5366a/drive.py`: the pty driver behind the bytes-per-250-ms measurement.
  - `code/pty-and-uidump-commands.log`: the TUI agents' uidump/pty commands, plus the main-session why-line fix window, 2026-09-09 14:20-14:30 UTC.
  - `code/explain-commands.log`: the `--explain` build and test commands, transcript 7b34400e, 2026-09-23 22:09 to 09-24 02:20 UTC.
- User's own words:
  - "have some kind of 'possible move window' ... ideally what the ai thinks is the 10 best with its score for each one" (c4bd7590, 2026-09-07 02:30 UTC).
  - "the why always says the search is buying something one ply cannot see" (c022ad4d, 2026-09-09 14:23 UTC).
  - "is it possible now to have a system that shows what exact future plays the AI is thinking about?" and "yes do --explain - let's have it just watch one AI the whole game" (7b34400e, 2026-09-23 22:09/22:19 UTC).
- Code: `rs/src/ui.rs`, `rs/src/bin/tui.rs`, `rs/src/bin/uidump.rs`, and from `9f249d8` `rs/src/explain.rs`. Tests are in `rs/tests/rules.rs` and `rs/tests/explain.rs`.
- Baseline `uidump` was pinned at `07ec37a`.
- Checks:
  - `uidump` render dumps at several sizes (60x20 to 132x44);
  - a pty byte-count test at `mcts:65536:heuristic:cp=0.02,pmin=2`;
  - a 10-position re-sample for the why-line;
  - a side-by-side play/explain test.

## Decision rule
- Every number on screen must be a measurement the search made, with a stated unit (OVERNIGHT.md rule "no number that looks like a measurement").
- No silent gap in redraws during a search.

## Results
- **Units (T1).** The champion's shortlist "55.7 then 5.5" was visit share in percent, not points. Four producers put three different scales into one column. Fixed with `ScoreUnit::infer` and an on-screen note. The request for a `unit` field went to `eval.rs`.
- **Fold (T2).** Eight of ten shortlist rows were one retrieval with `skip` pickups reordered. They are now folded for display only; generation is untouched.
- **No freeze (T5, `8f18f75`).** In 250 ms buckets over 6 s at `mcts:65536`, pty output never fell silent (1,406, then 455–641 bytes per bucket), all 8 spinner frames appeared, and there was no panic. Autoplay at the champion budget ran 24 complete stage-1/stage-2 cycles in 20 s. A turn turned out to be two full searches, the move and the next player's shortlist; the second one was what froze the screen.
- **Width bugs (T6).** Three clipping bugs had hidden both display fixes, and four more were found from dumps at small sizes.
- **Why-line (`0fd36d9`).**
  - Before: it fired on 7 of 10 sampled positions, two of them at gaps of 0.0 and 0.1 points.
  - Fix: a 0.5-point threshold.
  - After, on the same ten positions: 6 agree, 4 disagree by 0.7–2.0 points.
- **Plan (T8).** Not surfaced, because the champion has no plan (`eval::heuristic` for both prior and leaf). This is the answer to "see its plan if it has one": it does not.
- **Explain mode (`9f249d8`, 2026-09-23).**
  - `tests/explain.rs` plays and explains side by side and proves the move never changes.
  - Found and fixed: a whole-turn share double count. The tree is a graph, so one turn reached by two orderings was counted once per ordering: 535 completions from 512 sims. This also inflated multi-worker turns in the existing agent view.
- Test totals: 185 passed after T9, and 199 after the T10/T11 board-panel work (`3bebfd9`).

## Verdict
- The champion is watchable and legible. Every on-screen number is now something the search measured, with a unit.
- The worst problem was not speed but mislabelled units. One shortlist looked like a 10x scoring gap and was actually correct percentages.

## Next
- `tui --explain SEAT` is the way to watch why an agent plays a move.
- If a plan-carrying evaluator ever beats the champion, surfacing it is one field on `App` (T8).
- Do not add a progress fraction: no simulation counter is visible outside `mcts.rs` (T5).

## Sources
- `rs/docs/FINDINGS-tui.md` T1–T11.
- `rs/docs/OVERNIGHT.md` § "Deliverable check — done at 05:55" and § "Where this stopped" #1.
- `git show 48c39bd 8f18f75 0fd36d9 9f249d8`.
- Confidence: high. The pty byte counts and sample counts are as logged; the pty driver script is not preserved.
- Transcripts `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a58372a52a7762570.jsonl`, `agent-aed2a5366a2b91c80.jsonl`, `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4.jsonl` (line 3878), `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/7b34400e-c59f-4c52-b34b-95603bf5ecd5.jsonl` (lines 1139, 1184).
