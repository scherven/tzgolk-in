---
id: 2026-09-09-tzolkin-rules-research-tracks
title: Are the four research tracks implemented correctly? (B1 devout, B2 double build, B4 mirror)
area: tzolkin
kind: audit
status: done
started: 2026-09-09 12:17 EDT
ended: 2026-09-09 13:14 EDT
machine: mac
asked_by: user
recorded: reconstructed (from rs/docs/FINDINGS-research.md, commit 9bfcb6e, session c022ad4d subagent afb7bf01)
related: [2026-09-06-tzolkin-rules-audit-cge-rulebook, 2026-09-09-tzolkin-rules-mirror-decline, 2026-09-09-tzolkin-research-forced-wave, 2026-09-09-tzolkin-eval-research-scale-separated]
---

## Question
The agent almost never researched. Raising `RESEARCH_SCALE` made it research and lose 4.33 points [-4.86, -3.79] (`FINDINGS-eval.md` F50-F53, owned by the eval record). Before believing that research is weak, check whether research is implemented as the rules say. The user's prompt (09-09 14:28Z): "the agent plays well, but it never researches; research compounds, so it should get more worth it the more you look ahead, no?"

## Setup
- Code: audit of `rs/src/research.rs`, the places it is used in `src/spaces/*` and `src/options.rs`, and `tests/rules.rs`. Start HEAD `941ca8b` (186 tests). Fixes and the write-up are committed in `9bfcb6e` (193 tests).
- Method: the CGE rulebook pp. 7, 9 and 12 were fetched and quoted (a scratch copy, not committed), and the Go original was read as a second reference. Seven tests were added: three regressions and four table-driven coverage tests, which measure each track's payoff as a delta at every space and pin it at zero where the rules exclude it.
- Scale: reading plus unit tests. No games were played.

## Decision rule
none set formally. The brief framed it as: if a rules error moves the price or the per-use payout of research, re-measure `RESEARCH_SCALE`; otherwise don't.

## Results
- R1/R2: every query in `research.rs` and the advance cost (1/2/3 blocks, then 1 past level 3) match the rulebook word for word. No sibling of the Go dead-arm `CornBonus` bug survives. Monuments #11/#12 match the appendix.
- **B1:** the Theology-2 devout step read the block stock from before the Chichen action, so the block granted at Chichen 6/8/9 could not pay for the step, which is the case the rule's parenthetical exists for. Fixed. Test: `devout_may_spend_the_block_the_chichen_action_granted`.
- **B2:** in a Tikal double build, the second building could not use an architecture level the first had just granted (cards #6, #27, #18, #20, #26, #31, #32). Fixed with a guarded second pass. Test: `architecture_won_by_the_first_build_pays_for_the_second`.
- **B4 (adjacent):** an unusable mirror payoff made card #30 unbuildable at 0 corn. Measured: 0 ways at 0 corn and 300 at 1 corn. Fixed with a bare-tail fallback. Test: `a_card_whose_payoff_is_unusable_is_still_buildable`.
- B3: four coverage tests pin that no bonus is computed and then never read.
- Two judgement calls were left as they were: a free advance from a maxed track costs nothing here (Go did the same), and Yaxchilan 4 at Theology 3 with one skull in the bank over-states the effect list by one skull.

## Verdict
Research is implemented almost exactly right. The three bugs are rare and conditional, worth "a fraction of a point per game", and none touches the price of research. So research really is weak in this engine's play. A `RESEARCH_SCALE` re-measure was not justified. The doc also noted that the monument payoff for research is a step function: #11 and #12 are both dealt about one game in five.

## Next
- The open item "`mirror_choices` never offers decline when the player can pay" (A9's shape) went to a separate task: [2026-09-09-tzolkin-rules-mirror-decline](../2026-09-09-tzolkin-rules-mirror-decline/README.md).
- The user then asked for the long-term value of research to be measured directly, which became the causal lab: [2026-09-09-tzolkin-research-forced-wave](../2026-09-09-tzolkin-research-forced-wave/README.md) and the records around it.
- Don't re-audit the research tracks without a rules change. The coverage tests hold the claim.

## Sources
- `rs/docs/FINDINGS-research.md` (R1-R3, B1-B4, Answers), commit `9bfcb6e` (`src/options.rs`, `src/spaces/chichen.rs`, `src/spaces/tikal.rs`, `tests/rules.rs`).
- Subagent transcript `c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-afb7bf01026f8bb3c.jsonl` (2026-09-09 16:17-17:11Z). User prompt in `c022ad4d…jsonl` at 14:28Z.
- Confidence: high.
