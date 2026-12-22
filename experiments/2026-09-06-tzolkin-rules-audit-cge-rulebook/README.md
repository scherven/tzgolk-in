---
id: 2026-09-06-tzolkin-rules-audit-cge-rulebook
title: Rules audit 1 of the Rust port against the CGE rulebook (A1-A17, B1-B8, C1-C5)
area: tzolkin
kind: audit
status: done
started: 2026-09-06 21:38 EDT
ended: 2026-09-06 22:20 EDT
machine: mac
asked_by: user
recorded: reconstructed (from rs/RULES-AUDIT.md and session c4bd7590 transcript, 2026-09-07 01:38-02:20Z)
related: [2025-01-13-tzolkin-playtest-go-first-games, 2026-09-06-tzolkin-rules-reaudit, 2026-09-06-tzolkin-fuzz-invariant-10k, 2026-09-09-tzolkin-rules-research-tracks]
---

## Question
Does the freshly ported Rust engine (`rs/`) implement base-game Tzolk'in exactly? It matters because every AI and training result after this point depends on these rules. The user asked: "can you have an agent access the tzolkin rules and check if there are any edge cases we aren't doing?" (2026-09-07 01:38Z). The port brief had already said "fix alll the bugs from go, we don't want any old weird behavior carrying over."

## Setup
- Code: the Rust engine before its first commit. The audit file and every fix are in the first push, `944a06a` (2026-09-07 10:10 EDT), at `rs/RULES-AUDIT.md`. Regression tests are in `rs/tests/rules.rs`.
- Method: an audit agent read the CGE English rulebook PDF (© Oct 2012), with Board Game Arena's `Gamehelptzolkin` and UltraBoardGames as corroboration. BGG errata returned 403.
- Verification after fixing: 42 rule tests, then a 1,500-game invariant fuzz, both clean. Games run 27.0 days.
- Scale: no games were played for the audit itself; it was done by reading.

## Decision rule
The user's direction (02:08Z): "yes, fix all the rules stuff. do everything except D, that's the one spot I haven't checked. then rerun the audit agent". Every A/B/C item gets a fix and a named regression test. D (component data) is left for a physical check.

## Results
30 items in A, B and C, all fixed with a named test (`rs/RULES-AUDIT.md`). The severe ones:
- A2: the calendar was one round short and every food day fired a round early. It should be 27 rounds, with food days at the ends of rounds 8, 14, 21 and 27.
- B1: the 13-crystal-skull supply did not exist. It now has a bank field and a conservation invariant (bank + held + placed = 13).
- A9: "do nothing" was not offered, which forced harmful moves at Uxmal 3 and Tikal 2/4/5.
- A5/C5: a wasted temple-step privilege made the whole action illegal. Rule: a privilege that cannot be used is wasted, not refused.
- B5: the market could not sell.
- A6: advancing past research level 3 cost 3 blocks instead of 1.
- A1 and A4: temple ties and the starting-player self-pass. The original Go code had these right, and earlier "fixes" in the port had broken them. Both were reverted.
- Also A3 (feeding could never cost 0), A7, A8, A10-A17, B2-B4, B6, B8, C1-C4.
- Still open after this pass: B8 (the extra day is a decision the search sees as `Phase::ExtraDay`, but `legal_moves` cannot enumerate it) and section D (monument formula 4, building and monument costs, the 14/18 age split). D could not be checked without the physical components.

## Verdict
The port carried many rules errors. Some were inherited from Go and some were introduced while porting, including two wrong "fixes" of correct Go behaviour. After this pass, the A/B/C rules match the rulebook as far as a reading audit can tell. The re-audit ([2026-09-06-tzolkin-rules-reaudit](../2026-09-06-tzolkin-rules-reaudit/README.md)) found 12 more problems, three of them caused by fixes made in this pass.

## Next
- Re-audit immediately (the user asked for it). See the re-audit record.
- The user then said: "after this rules audit, we will not be changing the rules" (02:40Z). Later rules changes were bug-for-bug fixes found against the rulebook: [2026-09-09-tzolkin-rules-research-tracks](../2026-09-09-tzolkin-rules-research-tracks/README.md).
- Don't re-audit A/B/C wholesale without a new reason. Read `rs/RULES-AUDIT.md` first. Section D still needs the physical components.

## Sources
- `rs/RULES-AUDIT.md` (committed in `944a06a`). Its table is the authoritative list.
- Transcript `~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c4bd7590-6b82-4185-8b9a-4915817d4c60.jsonl`: user messages at 01:38Z and 02:08Z, assistant summary at 02:20Z ("All 30 audit items in A, B and C are fixed — 42 tests pass, and 1,500 fuzz games ran clean").
- Confidence: high for the item list. Start and end times come from transcript timestamps (UTC, converted to EDT). The audit agent's own transcript was not checked.
