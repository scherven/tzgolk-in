# 08. Making the rules engine faster without changing a game

2026-12-22 00:45, interim. Engine: phase at b0bbee8ebc (`tzgolk/base`, 0.149). Branch `tzgolk/perf` (HEAD e7c298832d), worktree `mtg/phase-wt.nosync/perf`, never pushed. The state before the merge, on 0.146, stays on `tzgolk/perf-0146` (7d0f60c181).

## Short answer

**Interim. The builds, the check for identical play and the timing run on the Mac tonight; this text will be replaced by their results. The PC section stays for later use.**

**All ten changes are carried over to phase 0.149, and they pass the compiler's type check there. They should cut the engine's CPU time by about 40%, so about 1.6 times as many games per hour. That is an estimate from profiles of 0.146. The changed engine has never been run, so neither its speed nor identical play is shown.**

- **The merge needed one real repair.** In 0.149, tapping a permanent can change what other cards do. The shortcut for "can this be paid?" didn't know that. It now steps aside when such a card is in play.
- **Next step:** build the old and the new engine on the PC and run `mtg/tools/engine_check.py`. It says PASS or FAIL for identical play, then times both. The commands are under "On the PC" below.
- **Don't merge before it passes.** If play differs anywhere, find the commit, then repair or drop it.
- **The estimate deserves doubt.** The one saving I predicted that has been measured so far, a change in our own code (5% expected), didn't show. See "Our own code" below.

## The ten changes

The shares are of the unmodified 0.146 engine's time in self-play with combat one creature at a time (120 games, 13,836 profile samples, so at most ±0.6 points of sampling error). How much of a hot spot really goes away is my judgement, and that is the larger uncertainty. Savings overlap, so they don't add up. No profile of 0.149 was taken.

| Commit | What it does | Hot spot | Should save |
|---|---|---|---|
| 9108e042f6 | Answers "can this be paid?" from the payment plan. Before, it paid on a copy of the game | 18.5% | 14% |
| 3076ab5cd3 | Keeps the game's objects in flat lists instead of a tree, in the same order. Remembers each card's hidden form for the other seat's view | 14.5% | 14% |
| dd841e97cb | Uses a card's printed keywords when nothing changes them (cards outside the battlefield) | 8.0% | 7% |
| a8696ef75f | Adds `apply_ai_action_proposal_undisplayed`, which skips what only a screen shows | 3.1% | 3% |
| 06179ac7ce | Shares one list of creature type names between all copies of the state | 2.7% | up to 2.7% |
| 8b22becc63 | Doesn't try an ability on a copy when its mana can't be found | 3.2% | 2% |
| 7d0f60c181 | Reads a plain land's mana straight off its ability | about 2% | up to 2% |
| a529aaebcb | Shares the rows of this turn's records between copies | 2.1% | 2% |
| 93c4a9af7f | Describes a trigger's source only when one of its triggers can match | 2.3% | 1% |
| c7d4d3b3b7 | Lists a permanent's abilities without copying the skipped ones | 1.3% | 1% |
| **Together**, without 06179ac7ce and 7d0f60c181 | | | **38%** |

- The same sum for replayed games is 40% (167 games of c08) and 44% (82 games with combat one creature at a time).
- The sum holds only these engine changes. The change in our own code was never part of it.
- a8696ef75f only helps with a one-line change in our player: `patches/play-undisplayed.patch`, now made against a2af269.
- Size: 27 files, 2,156 lines added and 562 removed, in `crates/engine` apart from one comment in `phase-ai`. The object map (660 added) and the payment plan (about 440 added) are the largest.

## The move to 0.149

Upstream's 132 commits change 253 engine files. My ten commits change 165 functions, and 12 of these changed upstream too. For each commit I read what could break its assumptions:

| Change | What I looked at | What I had to change |
|---|---|---|
| "Can this be paid?" from the plan | The way from a tap to the mana pool, the payment planner, payment permissions, the new search for costs that untap creatures, restricted mana, everything that watches a tap or mana | **A tap now refreshes continuous effects when one in play reads "tapped"** (38 cards have one; in our three sets only Paradise Druid in FDN and The Wandering Rescuer in DSK). The plan is not used while one is in play. See "What would show the tapped fault". Upstream's new target check for kicked spells is asked after the payment, like the others |
| Flat object lists, hidden forms | The new setters and `counters_mut`, new places that hide a card, the versions of the tree library and its hash | Nothing in the lists: a setter needs write access, and every write access drops the remembered form. The function that hides a card uses the setters |
| Printed keywords | Readers of keywords outside the battlefield | Nothing. No new readers |
| Undisplayed actions | Readers of the skipped fields, and what the display step works out | Nothing |
| Creature type names | Who writes the list | Nothing |
| Ability tried on a copy | `can_pay`, mana that is paid first, the new checks for untap costs | Nothing |
| Plain land's mana | `mana_sources.rs`, `could_produce.rs` | Nothing |
| This turn's records | New records, and code that edits a row | Upstream now edits a row in place for face-down piles. Merged by hand |
| Trigger sources | Every change in `triggers.rs`, new fields of the record that describes a move | That record's construction, merged by hand |
| List of abilities | The printed and granted ability lists | Nothing |

0.149 also has a new search for costs that untap something, with a limit on its work that one listing of plays shares. My changes could shift the moment when that limit is reached. Only 22 cards have such a cost, none of them in FDN, DSK or KTK.

A real tap got dearer in 0.149, because each one looks for cards that read "tapped". So paying on a copy costs more too, and the first change may save a little more than the table says. Not measured.

### What would show the tapped fault

- **No card I know of.** The fault would be a wrong yes or no to "can this be paid?". For that, a tap has to change another mana source. I read the texts of all 38 cards: they change power, toughness and abilities such as hexproof, never a mana ability or a land's type.
- **So steps A and B can't show it,** in these three sets or any other. The repair is a precaution, for cards to come. What A to D do cover is the way round it. Paradise Druid is in 156 of the 51,200 FDN decks and The Wandering Rescuer in 182 of the 8,000 DSK decks, and while one is in play both builds pay on a copy.
- **A test that fails without the repair:** `a_static_that_reads_tapped_status_turns_payment_plans_off` in `casting_costs.rs`. It has a land and a creature with Giant Tortoise's text ("gets +0/+3 as long as it's untapped"). It isn't in the branch yet, because it has not been compiled or run.

## On the PC

Nothing here changes the PC's own checkouts of our repo or of phase, or their target folders. Git only gets new objects and two new branches; everything is checked out and built under `C:\b`. Don't use `trainctl.py sync-code` for it, because that one moves both checkouts.

**1. On the Mac,** in the repo's root. trainctl mirrors a folder under `runs/` to the PC within about 5 minutes (385 MB) once it has a `config.json`, so that file comes last:

```bash
R=mtg/data.nosync/runs/engine-check
python3.12 mtg/tools/engine_check.py --pack $R/pack
git bundle create $R/pack/main.bundle a2af269..main
git -C mtg/phase-wt.nosync/perf bundle create "$PWD/$R/pack/perf.bundle" b0bbee8ebc..tzgolk/perf
printf mac > $R/OWNER; echo '{"kind": "job", "cmd": ["{py}", "-c", "pass"]}' > $R/config.json
```

**2. On the PC,** in PowerShell. Sources first:

```powershell
$P = "C:\src\tzgolk-in\mtg\data.nosync\runs\engine-check\pack"
cd C:\src\tzgolk-in
git fetch $P\main.bundle main:engine-check
git -c core.autocrlf=false worktree add --detach C:\b\main engine-check
git -C mtg\phase.nosync fetch $P\perf.bundle tzgolk/perf:tzgolk/perf
git -C mtg\phase.nosync -c core.autocrlf=false worktree add --detach C:\b\phase-old b0bbee8ebc
git -C mtg\phase.nosync -c core.autocrlf=false worktree add --detach C:\b\phase-new tzgolk/perf   # e7c298832d
cd C:\b\main
py -3.12 mtg\tools\engine_check.py --workspace C:\b\old --engine C:\b\phase-old --variant old
py -3.12 mtg\tools\engine_check.py --workspace C:\b\new --engine C:\b\phase-new --variant new
```

**3. Build** both programs, one after the other:

```powershell
cd C:\b\old\mtg; cargo build --profile iter --bin mtg-play --target-dir C:\b\target
copy C:\b\target\iter\mtg-play.exe C:\b\old.exe
cd C:\b\new\mtg; cargo build --profile iter --bin mtg-play --target-dir C:\b\target
copy C:\b\target\iter\mtg-play.exe C:\b\new.exe
```

**4. Run.** `--tiny` first, then A to D, then E with nothing else running:

```powershell
cd C:\b\main
$A = "--old","C:\b\old.exe","--new","C:\b\new.exe","--data",$P
py -3.12 mtg\tools\engine_check.py $A --out C:\b\tiny --threads 4 --tiny
py -3.12 mtg\tools\engine_check.py $A --out C:\b\check --threads 14 --steps "A,B,C,D"
py -3.12 mtg\tools\engine_check.py $A --out C:\b\check --threads 14 --steps E
```

The verdict is in `C:\b\check\summary.txt`. The same command goes on after a stop. Keep `--out` away from `runs\`: the mirror deletes there what the Mac doesn't have.

| Step | What it does | CPU time | On 14 threads |
|---|---|---|---|
| Build | two engines, profile `iter` | not known | not known; allow an hour for both |
| A | 1,800 games of self-play by each build | 0.5 h | about 5 min |
| B | 3,600 games replayed by both, 1,800 of them played first | 1 h | about 5 to 10 min |
| C | payment shortcuts against the long way, 1,800 games and sampled worlds | 0.5 h | about 5 min |
| D | whole state and view at every decision, 180 games and sampled worlds | 1 h | about 5 to 10 min |
| E | timing, one program at a time | 40 min | 40 min, alone on the machine |

These are estimates from the Mac's timings of 0.146 (0.5 s for a game of self-play), and the PC has never run the script. The compiler process for the engine may need 8 to 14 GB of memory, and the two builds about 25 GB of disk (the Mac's folder for one was 11 GB).

## Our own code: measured, no gain visible, not landed

`patches/room-keep-deck-cards.patch` keeps a deck's cards between games. I had expected 5%, all of it from waiting for memory. The coordinator built and measured it on 0.146 (`mtg-play13` against `mtg-play13-keep`):

- **Same games:** equal in 60 games of c08 (5,147 decisions) and 60 of steps-start (6,580 decisions).
- **Speed** (60 games, seeds 1 and 2, 3 repeats): instructions x0.999, with x0.998 between two runs of the old build. Cycles x0.997, with single runs from x0.80 to x1.09, against 0.96 to 1.01 between runs of the old build. As means of the six pairs with 95% intervals I get 1.000 ± 0.004 and 0.98 ± 0.13.
- So a saving of 5% isn't visible, and on the loaded Mac it couldn't have been: the noise is larger. Worth one more look only on a quiet machine.

## What was checked

| Check | Result |
|---|---|
| The merged engine, `phase-ai`, `draft-core` and our player with the measuring hooks pass the type check | yes. 4.5 minutes with 2 jobs, 6.5 GB at most |
| The functions my changes call, old upstream against new | read where they differ. Nothing else to repair |
| The new object map keeps the old order: 180 random runs of 3,000 steps against the old one | equal (0.146, an earlier version of the file) |
| The method raises no false alarm: old engine against itself, 1,800 self-play games and 1,701 replays | equal (0.146) |
| `engine_check.py` in its new form, from start to end | works with small stand-in programs, and finds each of seven planted faults. **Not tried with a real build of 0.149** |
| Platform-specific code in the ten commits | none found |
| **Identical play of the changed engine** | **not checked** |
| **phase's own tests for the touched files**, and the new ones in the ten commits | **not run** |
| **Speed** | **not measured** |

## What costs most after this

Shares of the time that should be left, from the same profile of 0.146, same caution. They overlap.

| Cost | Share | What could be done |
|---|---|---|
| Applying actions | 47% | Forced passes are 19%. One call through a run of forced windows would save about 2.5% of today's time |
| Listing the legal plays | 19% | |
| Starting a game | 13% | 8 of the 13 points look up the deck's cards again. The patch above avoids that, without a visible gain |
| Copying the whole state | 11% | Nearly half is the copy kept for undoing a refused action |
| Building the seat's view | up to 10% | Give the net its inputs without a filtered copy |
| Collecting triggers | 8% | |
| Continuous effects (layers) | 8% | |

phase's combat proposals and block checks take under 0.1% in combat one creature at a time. Nothing to gain there.

## Compile memory

| Settings | Stopped at | After |
|---|---|---|
| 6 front-end threads, no incremental files | 10.0 GB | 219 s |
| 4 front-end threads, no incremental files | 14.0 GB | 1,167 s |

I had left out the incremental files to save memory. By my reading of the compiler that was a mistake: without them it keeps the engine's 256 code units in memory until all are ready. The standard settings weren't tried. My guess for them is 8 to 10 GB.

## Build options

Neither profile-guided optimisation nor `target-cpu=native` was measured. Profile-guided optimisation needs no installation here: Xcode's `llvm-profdata` can't read this compiler's profiles, but `/opt/homebrew/opt/llvm@23/bin/llvm-profdata` can. A tiny program went through all its steps.

## Which types reach the allocator's slow path

None through their alignment: the engine has no type with a raised alignment (`repr(align)`). The `mimalloc` crate (0.1.52) sends every request through `mi_malloc_aligned`. By my reading, its slow path takes requests over 1,024 bytes that don't fit a power-of-two block, and any request when the page's free list is empty. It holds about 2% of today's time. Nothing was changed there.

## Seen on the way

- The unmodified engine can't replay game 68 of `lab/sp-c08/c000/games-01.bin.zst` ("over before action 38"). I don't know why.
- In 300 DSK games on the unmodified engine, the player noted 248 refusals of the same action: unlocking the right door of Funeral Room.
- The player stops a game after 5 seconds of real time (`MTG_MAX_GAME_SECS`). So load, and engine speed, can change which games finish. The check sets the limit to 1,000 seconds.

## Where things are

- Record, with the rule set before any result: `experiments/2026-12-21-infra-engine-speedups/`. Hooks and scratch scripts are in its `code/` (the estimates come from `split.py` and `names.py`).
- Check: `mtg/tools/engine_check.py`.
