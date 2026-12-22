---
id: 2025-01-13-tzolkin-playtest-go-first-games
title: First watched games of the Go Tzolk'in engine, bugs noted by hand
area: tzolkin
kind: test
status: done
started: 2025-01-13 11:08
ended: 2025-01-13 22:53
machine: mac
asked_by: user
recorded: reconstructed (from gamenotes/, first_game_issues.md and the 2025-01-13 commits; no transcript exists for this date)
related: [2026-09-06-tzolkin-rules-audit-cge-rulebook]
---

## Question
Does the original Go engine (repo-root `src/`, `model/`) play a legal four-player game of Tzolk'in? The user ran games in the terminal renderer and wrote down every place the engine disagreed with the rules.

## Setup
- Code: the Go engine as of commits `054c463` ("maybe fix doubleplacement"), `970ac22` ("change execute to work") and `df36034` ("fix multiresearch output"), all 2025-01-13.
- Command: `go run .` (the terminal shows `grun .`), four players R/G/B/Y with random play, the whole game rendered turn by turn.
- Inputs: random tile draft (the log opens with "Placing tile 10 for player R", and so on).
- Scale: two recorded sessions. `gamenotes/1.txt` (64 KB, 26 rendered turns, ends in a normal board printout) and `gamenotes/2.txt` (2.6 MB, ends in a panic).
- Baselines: none. The check was by eye against the rules.

## Decision rule
none set. Every rules violation spotted was to be fixed.

## Results
Issues the user wrote down (these files are small, so they are summarised here rather than copied):
- `first_game_issues.md` (committed in `054c463`): B's first move should have cost 1 corn; R got an extra corn from Yaxchilan 2; B double-placed onto Tikal 0.
- `gamenotes/1.md` (committed in `970ac22`): Tikal 1 did not charge its cost and did not grant research; Palenque 0 gave no corn; Yaxchilan 1 wrongly paid an extraction bonus to a player with agriculture, not extraction; Uxmal 3 did not unlock a worker; claiming first player did not pay the accumulated corn.
- `gamenotes/2.txt` (committed in `df36034`): a full game log that ends in `panic: runtime error: index out of range [27] with length 27` in `disp/render.go:62`. The renderer indexed one day past a 27-entry calendar.

The fixes went into the same three commits (wheel/placement, action execution, research option output). All checkboxes in `first_game_issues.md` are still unticked in the file.

## Verdict
The Go engine had many rules bugs at the level of single actions: costs, bonuses, double placement and unlocks. Three hand-noted games found eight. Fixes were attempted the same day, but no test pinned them. The 27-day panic foreshadows the calendar-length bug (A2) that the 2026 audit found in the Rust port.

## Next
The Go engine was abandoned. In September 2026 it was ported to Rust (`rs/`) on the instruction "fix all the bugs from go, we don't want any old weird behavior carrying over", followed by a rulebook audit: [2026-09-06-tzolkin-rules-audit-cge-rulebook](../2026-09-06-tzolkin-rules-audit-cge-rulebook/README.md). Don't hand-playtest the Go engine again. It is superseded.

## Sources
- `first_game_issues.md`, `gamenotes/1.md`, `gamenotes/1.txt`, `gamenotes/2.txt` (all committed).
- `git log -- gamenotes first_game_issues.md`: `054c463`, `970ac22`, `df36034` (2025-01-13).
- Confidence: high on what was observed, since these are the user's own notes. Whether each issue was fully fixed in Go is unknown: the Go engine has no tests for these issues.
