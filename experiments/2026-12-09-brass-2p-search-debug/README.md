---
id: 2026-12-09-brass-2p-search-debug
title: Why Gumbel search lost to the raw 2p net, and what it is worth after the fix
area: brass
kind: probe
status: done
started: 2026-12-09 08:59
ended: 2026-12-09 09:30
machine: mac
asked_by: user
recorded: reconstructed (session transcript d34fba56; see Sources)
related: [2026-12-09-brass-pilot-critic-ab, 2026-12-09-brass-search1-distill-2p]
---

## Question
Search at 32 simulations made pilot-b's net 9.8 VP worse. Is that a bug in the search or a real limit? The user: "yes debug search". The answer decided whether search-guided training was worth building.

## Setup
- Code: `selfplay/src/search.rs` (Gumbel root search), fixes made during this session and committed in `afe7876` (normalisation by VP scale, `turns=` lookahead, completed-Q blend). Commands and the value-head check `vcheck.py` are verbatim in `code/session_commands.sh`.
- Net: `pilot-b/nets/i02600`; opponent nets pilot-b itself and `pilot-a/nets/i02550`.
- Arenas: 200–300 paired 2p deals each (`brass-sp arena`).
- Value-head check: 400 fresh self-play games (62,395 records), explained variance and RMSE of the public value head and the hidden-info critic vs the final margin, by game phase.

## Decision rule
None set.

## Results
Search variants vs the raw pilot-b net (200 deals):

| Variant | Margin |
|---|---|
| sims 32, k 8 (old scaling) | −8.6 ± 2.0 |
| + `norm=50` (scale by VP) | +0.2 ± 1.2 |
| sims 128, k 4, norm 50 | +0.8 ± 1.4 |
| sims 32, k 8, play to game end | +16.8 ± 2.3 |

Value head on fresh positions: EV 0.416, RMSE 10.1 VP (margin SD 13.3); by phase EV 0.20 / 0.26 / 0.52 / 0.68 (RMSE 11.9 → 7.5). The critic that sees hidden cards: identical (0.418). "VP if era ended" alone: EV −0.19.

Final setting, vs pilot-a's net (300 deals): raw pilot-b +8.1 ± 1.6; search 16 sims, k 4, 10 turns +14.5 ± 1.5; search to game end +5.4 ± 1.6. Search (10 turns) vs greedy +109.7 ± 3.5. Against its own raw net the 10-turn search reads +14.1 (to end +15.9). Search costs about 30× the raw policy.

## Verdict
Two causes: a scaling flaw (the search stretched the gap between best and worst candidate to the full range, so noise overrode the policy; fixed by scaling in VP), and a weak value head (EV ~0.4), worked around by simulating 10 turns ahead. The fair gain is about +6 VP against a net the search can't predict, not the +15 it shows against its own raw net. Default became 16 sims, k 4, 10 turns.

## Next
Led straight to search-guided training ([2026-12-09-brass-search1-distill-2p]). Lesson in `TRAINING_LESSONS.md`: always measure search gain against a different net.

## Sources
Transcript d34fba56, 2026-12-09 14:15–14:29Z (commands and outputs copied to `code/` and `results/session_outputs.txt`; assistant summary at 14:29Z). High confidence for the numbers; the code changes to search.rs are only known through the summary and the commit.
