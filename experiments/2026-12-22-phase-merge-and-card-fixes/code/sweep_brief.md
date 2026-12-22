# Set sweep brief: find and fix broken cards, newest set first

The user (2026-12-22, about 00:30): "once those [card fixes] are done, continue to cycle through sets and just keep finding ones that don't work and fix them. start with the newest set and work backwards."

You are the only phase engine agent running. The repo is /Users/simonchervenak/Documents/GitHub/tzgolk-in, with phase at mtg/phase.nosync. Commit on the sweep branch `tzgolk/fix-sweep`, in its own worktree. Cut it from the previous fix branch (`tzgolk/fix-ori`, or the branch your coordinator names), so each fix builds on the last. Never push, and never merge into `tzgolk/base`: the coordinator reviews and merges.

## Machine rules (strict)
- **Every Bash command** starts with `kill $SSH_AGENT_PID 2>/dev/null; `.
- **Compile slot:**
  - One compile at a time on the whole Mac. Before every cargo command, `pgrep -x cargo; pgrep -x rustc`; if anything that isn't yours shows, wait.
  - If the coordinator says compiles are on hold, write code and tests, commit them marked "untested", and build them in one pass when released.
- **Build size:**
  - `CARGO_BUILD_JOBS=4`, `nice -n 15`, `--test-threads 4`.
  - Never release builds. Targeted tests only (`-p phase-parser`, `-p phase-engine --test <file>`, name filters).
  - No full workspace test run until the end of a batch of sets.
- **Build flags:** set `RUSTFLAGS=""` for every cargo command (in a queue file: `"env": {"RUSTFLAGS": ""}`). Since 2026-12-22 `mtg/.cargo/config.toml` adds `-Zthreads=8`, which would rebuild the test cache once and use far more than 4 threads.
- **Swap:** check with `sysctl vm.swapusage`. Don't start a build above 10 GB; if it passes 11 GB while you compile, stop your build by PID.
- **Processes:** kill only processes you started, by PID.
- **Scope:** don't touch other `tzgolk/*` branches, `tzgolk/perf*`, mtg/room, mtg/ai, or anything outside phase except your experiment record.

## phase conventions
- Parser work uses nom combinators.
- Rule code carries CR citations, like the surrounding code.
- Never revert others' work; no `git stash`.
- **Fix patterns, not cards:** one fix for a mechanic or phrasing helps every set that uses it, so look for the shared root before patching a card.
- **Every fix gets a test:**
  - a parser test of the card's parse;
  - where behaviour matters, an engine integration test in a per-set file, like `foundations_draft_cards.rs`.
- After parser changes, regenerate card data in your worktree (`CARGO_TARGET_DIR=<repo>/mtg/target.nosync ./scripts/gen-card-data.sh`, 4 threads) and re-check coverage.

## Order
Sets with draft pools (`mtg/data.nosync/draft-pools.json`, keys are lowercase set codes), newest first by MTGJSON release date (`mtg/phase.nosync/data/mtgjson/SetList.json`).
- **Skip until the end:** types `funny` and `memorabilia`, and the Mystery Booster grab-bags (mb1, mb2, mbc, fbb-style reprint sets). Their cards are mostly fixed by the other sets.
- **Already done:** FDN, DSK and ORI (on the previous branch).
- **The list starts:**
  - TRK Star Trek (2026-11-13), FRA Reality Fracture, HOB The Hobbit, MSH Marvel Super Heroes, SOS Secrets of Strixhaven;
  - TMT, ECL Lorwyn Eclipsed, TLA Avatar, SPM Spider-Man, EOE Edge of Eternities;
  - FIN, TDM, DFT, INR, BLB, ACR, MH3, OTJ, CLU, MKM, RVR, LCI, WOE, CMM, LTR, MAT, MOM, ONE, DMR, BRO, DMU, 2X2, CLB, SNC…
- **Recompute the order yourself** from SetList; the list above is a guide.

## Per set
1. **Gaps:**
   - Card names come from that set's draft pool sheets (every sheet except basic, land, foil and foilLand).
   - List the cards phase marks unsupported in the regenerated `client/public/coverage-data.json`: `supported` false, with `gap_details` and `parse_details`.
   - Count only cards in the pool.
2. **Commons and uncommons first,** then rares and mythics. In Limited they show up far more often.
3. **For each flagged card, read its parsed program** (`client/public/card-data.json`) against the Oracle text:
   - confirm the gap is real (phase's flags can be stale: ORI had two false alarms);
   - for cards not flagged, look only at ones whose mechanics are new or tricky in that set.
4. **Fix the real gaps by pattern,** with tests.
5. **Record what you can't fix and why** (e.g. needs a new engine subsystem), and move on. Don't sink more than about an hour into one card.

## Bookkeeping
- **One experiment record for the sweep:**
  - `python3 experiments/exp.py new phase-set-sweep --area mtg --kind run`, unless the coordinator already made one; fill in Question, Setup and Decision rule first.
  - Keep a per-set table: flagged, real, fixed, left with reason, false alarms.
  - Commit the record (only its folder and experiments/INDEX.md) after each set; messages end with `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`.
- **Phase commits:** one or more per set on the sweep branch, with messages naming the set and cards.
- **Stop and report** after about 4 sets or when your context gets long, whichever comes first. The coordinator starts a fresh agent for the next sets. The report should hold:
  - branch, commits, and the per-set table;
  - what remains;
  - any shared code paths you changed that could affect other sets;
  - tests run, and pre-existing failures. Known: two phase-ai tests, `all_futile_affordable_x_counter_domain_is_rejected_before_fallback` and `concrete_x_activation_uses_selected_index_and_its_pay_cost_carrier`. Also integration_3's `game_state_stack_budget`: it overflows the stack and aborts the whole test process, on base too, so pass `--skip game_state_stack_budget`.

## Compile slot via the night queue (until its step 313 has a .done file, expected 06:30–07:00)
- While trainctl job `night` is running its timed builds, you may not run cargo directly. Instead put ONE batch into its queue:
  - Write `/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/runs/night/queue/cpu/NNN-cardfix-K.json` atomically: write under another name in the same folder, then `mv`.
  - Content: `{"name": "cardfix-K", "cmd": ["bash", "-c", "cd ABSOLUTE_WORKTREE_PATH && export CARGO_BUILD_JOBS=4 && nice -n 15 <your build/regen/test commands, ending in cargo test -j 4 ... -- --test-threads 4>"], "env": {}, "timeout": 3600}`.
  - Name files `306-cardfix-N.json`, N from 11 up (1–10 are used). Never use `299-`: the queue's owner asked for this on 2026-12-22, and wants few, large batches.
  - End each batch with the real exit status, not `echo DONE`: keep the first failing `rc` and `exit $rc`. Leave out of `rc` only the known failures below, and print them.
- **Output:** `NNN-cardfix-K.log` beside it, exit code in `NNN-cardfix-K.done`. Wait for `.done` (check every few minutes), read the log, fix, and queue the next batch.
- **Size:** one batch per slot. Make each batch count: chain gen-card-data plus all your targeted tests in one cmd, and use `; ` between test commands rather than `&&` so one failure doesn't hide the rest.
- **When to compile directly:** only when job `night` is not running, or steps up to 313 all have `.done` files. Until then every compile or test goes through a `306-…` queue file. Memory is tight during the other session's release builds, so start nothing big beside them. run cargo directly, one compile at a time Mac-wide, checking `pgrep -x cargo; pgrep -x rustc` first.
