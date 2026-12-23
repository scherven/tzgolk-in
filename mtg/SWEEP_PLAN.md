# Card sweep: two writers, one tester

**ON HOLD since Dec 22, by the user, who may switch off phase. Start nothing here until they say so (see Part 4 of [HOLIDAY_PLAN.md](HOLIDAY_PLAN.md)).**

Asked for by the user on 2026-12-22: "set up a sweep plan where there's no dead time; a pair of agents hand off cards to a tester, which reports back." This replaces the single sweep agent that queued a batch and waited for it.

## Who does what

| Part | What it is | Where |
|---|---|---|
| Writer `a` | an agent that finds and fixes cards | branch `tzgolk/cards-a`, folder `mtg/phase-wt.nosync/cards-a` |
| Writer `b` | the same, on other sets | branch `tzgolk/cards-b`, folder `mtg/phase-wt.nosync/cards-b` |
| Tester | a program, not an agent: the trainctl job `cards` (`mtg/tools/card_tester.py`) | builds in `mtg/phase-wt.nosync/ori-build` |
| Accepted fixes | everything that passed the full test run | branch `tzgolk/fix-sweep` (only the tester moves it) |
| Coordinator | the session that started the writers | replaces a writer that has stopped, keeps the record |

Only the tester compiles, so there is still one compile at a time. The writers spend their time reading and writing.

## The loop

1. A writer takes a set: `python3.12 mtg/tools/card_tester.py claim a` (the newest free one).
2. It fixes a card, or a group of cards with one cause, writes the tests, and commits on its own branch.
3. It hands the commit over from inside its own folder and goes straight on to the next card:
   `python3.12 REPO/mtg/tools/card_tester.py hand a HEAD --cards "Card A; Card B" --tests "4:my_test_name"`
4. The tester takes everything that has arrived:
   - **quick:** merges it on top of what passed before, then parser tests, card data, no card may lose support, and the tests named in the hand-over;
   - **full:** when nothing new waits, or after 8 hand-overs or 2 hours, the whole workspace without the slow infinite-loop tests. If that passes, `tzgolk/fix-sweep` moves forward;
   - **loops:** those loop tests, once 12 cards have been accepted since the last time (the user's wish: they take most of the time and card fixes rarely touch them). If one breaks, the tester finds the hand-over that did it and its writer gets a report saying "accepted, but breaks loop tests". Fix that before anything else.
5. Between cards the writer reads its reports: `card_tester.py reports a`. A failure comes back with the failing test and its message. The writer fixes it on its branch and hands over again.

If something fails, the tester adds the hand-overs one at a time to find the one that broke it. Only that one goes back.

## Rules for writers

- **Never wait for the tester.** No reports, or all of them read: next card. Set finished: claim the next set.
- **Never run cargo,** and never touch `ori-build`, `fix-sweep`, `fix-shelved`, `base` or the other writer's branch and folder.
- **One cause per hand-over.** Small ones come back sooner and are easier to blame. Each commit contains the earlier ones on the branch, so if an early one is broken, fix that first: everything after it fails too.
- **Stay close to the accepted branch:** at the start of each set, and after a clash, `git merge tzgolk/fix-sweep` into your branch.
- **Before changing a shared mechanism,** look at the other writer's recent commits (`git log tzgolk/cards-b --oneline -20`) so it isn't fixed twice.
- A card counts as fixed when its hand-over says `accepted`, not before.
- Everything else (parser and rules conventions, tests per fix, the order of cards within a set) is in `mtg/data.nosync/sweep/sweep_brief.md`. Where that brief talks about the compile slot, batches or `mkbatch.py`, this page wins.

## Keeping it going

- `card_tester.py status` shows what the tester is doing, what waits, who has which set, and the last results. The dashboard shows the job as `cards`.
- The tester keeps its state on disk. Pausing the job or restarting the Mac loses at most the test run in progress. After a restart: `python3.12 selfplay/tools/trainctl.py start cards`.
- A writer stops when its context gets long, with everything committed and handed over and a note in `mtg/data.nosync/sweep/writer-a.md` (or `-b`): where it is in the set, what is open, what it left and why. The next writer starts from that note.
- The tester holds off while card batches wait in the night queue, while another compile runs, above 10 GB of swap, and below 50 GB of free disk.
- Before `tzgolk/fix-sweep` is merged anywhere, run `card_tester.py loops` and wait until `status` shows a last run later than that request, and passing. Then merge the commit it gives as "good up to", not the tip of the branch.
- `tzgolk/fix-sweep` goes into `tzgolk/base` only by the rules in the experiment records. Nothing is pushed.
