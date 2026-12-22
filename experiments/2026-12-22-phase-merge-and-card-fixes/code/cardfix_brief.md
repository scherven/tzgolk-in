# Card-fix brief: ORI 24 + FDN findings (phase engine)

You are the single phase engine agent right now. Fix card rules in phase (mtg/phase.nosync), on a NEW branch `tzgolk/fix-ori` cut from `tzgolk/base` (now at the upstream merge b0bbee8ebc, plus freshly regenerated card data). Do the work in a git worktree, e.g. `git -C mtg/phase.nosync worktree add ../phase-fix-ori -b tzgolk/fix-ori tzgolk/base`, so the main checkout stays on tzgolk/base for other sessions. Commit as you go on that branch. Never push. Do not merge into tzgolk/base; I (the coordinator) will review and merge.

## Machine rules (strict)
- Start EVERY Bash command with `kill $SSH_AGENT_PID 2>/dev/null; ` (the login profile leaks an ssh-agent per shell; it filled the process limit earlier).
- The user caps the Mac at 14 job threads total; another session uses 8. Build with `CARGO_BUILD_JOBS=4`, `nice -n 15`, and run tests with `--test-threads 4`. Prefer `cargo check` and targeted tests (`-p phase-parser`, `-p phase-engine --test <file>` or a name filter); use `--profile iter` if one exists in the workspace. Never run the full workspace test suite more than once at the end.
- Memory is tight; the user asked for low swap tonight. Never run two cargo builds at once. Build only what you need: `cargo check`, `cargo test -p <crate> --test <file>` or with a name filter; never release builds; link test binaries one at a time where you can (`-j 4` for compiling is fine, but avoid building every test target of the workspace at once). Check swap with `sysctl vm.swapusage`; if it is above 8 GB, wait before the next build.
- Kill only processes you started, by PID. Never pkill by pattern.
- Do not touch other `tzgolk/fix-*` branches, the `tzgolk/perf*` branches, mtg/room, mtg/ai, or anything outside phase.

## phase.nosync conventions
- Parser work uses nom combinators, as the existing parser does.
- Annotate rule code with Comprehensive Rules citations (CR numbers) like the surrounding code.
- Never revert other people's work; no `git stash`.
- Fix patterns, not single cards, where a pattern exists (spell mastery, "as long as it's renowned", "first time each turn"...). Every fix gets a test: a parser test of the card's parse and, where behaviour matters, an engine integration test in the style of `foundations_draft_cards.rs` / `duskmourn_draft_cards.rs` (create e.g. `origins_draft_cards.rs`). Card data for tests comes from the generated card data; after parser changes regenerate with `CARGO_TARGET_DIR=<repo>/mtg/target.nosync ./scripts/gen-card-data.sh` (run in your worktree, at 4 threads).

## What to fix
Read `mtg/ORI_CHECK.md` (the table and "Corrections") and `experiments/2026-12-21-mtg-ori-check/results/ori-proofs.md` (per-card proof of the parse). Read `mtg/FDN_AUDIT.md`.

### ORI: 24 cards (25 faces) really broken
Chandra's Fury, Dark Dabbling, Enshrouding Mist, Nissa's Pilgrimage, Send to Sleep, Suppression Bonds, Touch of Moonglove, Vine Snare, Goblin Glory Chaser, Necromantic Summons, Prism Ring, Swift Reckoning, Alhammarret High Arbiter, Gaea's Revenge, Gilt-Leaf Winnower, Honored Hierarch, Infinite Obliteration, Kothophed Soul Hoarder, Talent of the Telepath, Chandra Fire of Kaladesh // Chandra Roaring Flame (both faces), Erebos's Titan, Jace Telepath Unbound (back −3), Gideon Battle-Forged (back +2), Nissa Sage Animist (back −7).
Worst first: Swift Reckoning (destroy nested under spell mastery), Chandra's Fury (hits all creatures), Chandra Fire of Kaladesh (exiles + never transforms), Prism Ring (no colour filter), Gilt-Leaf Winnower (missing P≠T check). Then the commons/uncommons, then rares/mythics.
Joraga Invocation and Sentinel of the Eternal Watch look correct already: confirm with a test and, if correct, just clear phase's stale flag if it comes from data (do not change behaviour).
Upstream merged 132 commits; some of these may already be fixed. Check the regenerated `data/coverage-data.json` first and skip anything now correct (say so).

### FDN
- Secluded Courtyard: mana from `ManaRestriction::OnlyForCreatureType` can't pay activated abilities of creatures of the chosen type (`phase-ast/src/types/mana.rs` `allows_activation` returns false, ~line 976). Fix so it pays abilities of creature sources of the chosen type.
- Cast refusals seen in play (600-game check): the engine offers Divine Resilience (292 times) and Midnight Snack (72) as legal casts and then refuses them (`Priority | <card>`), plus a few `CastNotCompletable` (Eaten Alive, Fanatical Firebrand, Dwynen's Elite, Ruby Daring Tracker, Courageous Goblin, Ambush Wolf, Strix Lookout, Quakestrider Ceratops, Essence Scatter, Bulk Up). Their parses look right, so the bug is in legal-move generation vs casting/targeting (likely kicker/additional-cost or target availability). Reproduce, find the root cause, make legal-move listing and casting agree. Refusal summaries: `mtg/data.nosync/ori-check/rooms/set-FDN.json` and `.jsonl`.
- "First time each turn" life gain: the upstream merge took upstream's design, and the life-gain branch (`lower_first_time_own_turn`, TriggerMode::LifeGained) keeps ours: once per turn on your turn, counting its own firings. Cat Collector and Vanguard Seraph are still wrong when life was gained earlier in the turn (before the card was there). Fix properly: record per player per turn whether/how often they gained life (engine state reset at turn start), and gate the trigger on "this is the first life-gain event this turn" (CR 603.2, 603.10 not needed). Then Cat Collector and Vanguard Seraph are exact, and you can restore upstream's tests in the strict-failure form only if they no longer apply. Keep the Cat Collector + Dazzling Angel no-loop test.

## Done means
- Each card above: fixed with a test, or explained why not (with the remaining gap), in a table.
- `cargo test -p phase-parser`, `-p phase-ast`, and the engine integration tests for FDN, DSK and your new ORI file pass; one final full `cargo test --workspace` (at 4 threads); note pre-existing failures (known: two phase-ai tactical tests `all_futile_affordable_x_counter_domain_is_rejected_before_fallback`, `concrete_x_activation_uses_selected_index_and_its_pay_cost_carrier`).
- Card data regenerated on your branch; report ORI and FDN coverage (gaps per set) before/after.
- Report: branch name and commits, per-card table, coverage numbers, anything you changed in shared code paths that could affect other sets.

## State at hand-off (2026-12-22 ~00:00)
- Card data regenerated on tzgolk/base b0bbee8ebc (client/public, 23:02). Coverage now: ORI 23 flagged (same list as ORI_CHECK.md: the 24 real + Joraga/Sentinel false alarms, minus Jace/Kytheon/Nissa back faces which are not counted as separate names here: check them anyway), FDN 0, DSK 4 (Coordinated Clobbering, Paranormal Analyst, The Jolly Balloon Man, The Tale of Tamiyo; upstream fixed the other 4).
- After ORI and FDN, if time and swap allow, do the 4 DSK cards too.
- mtg/room and mtg/ai release binaries were just rebuilt on the merge; you don't need them.
- Swap was 7.2 GB of 8 GB when you started: read and plan first; start your first build only when `sysctl vm.swapusage` shows used under 6 GB, or after 10 minutes, whichever first, and then only one -j 4 build at a time.
