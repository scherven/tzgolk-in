# Moving the player to Antikythera: design

Started 2026-12-22. Record, conditions and results: `experiments/2026-12-22-mtg-engine-switch`. Reading notes with file and line: `mtg/data.nosync/engines/notes/*.md` (not in git).

## What stays the same, and what doesn't

**Same meaning, same place.** For the same position, every input byte, sparse id and hidden input is what `mtg/ai/src/play.rs` writes on phase. For the same option, the action id and the option's features are the same. `spec()` is the same apart from
`rules_version`, so nets load in both programs. A net trained here can be tested in phase, against phase's AI, the old net and the puzzles.

**The list of options is Antikythera's: legal and complete.** phase's shortcuts are not copied. Deliberate differences, all of them (add to this list, never leave one out):

| | phase | here | why |
|---|---|---|---|
| Backing out of a cast (`CancelCast`) | offered at most steps | never | only castable spells are offered; it only invites loops |
| Who starts | asked, always answered "me" by the floor | decided by the deal | no real choice |
| Scry, surveil | keep none, all or one | every subset (still encoded as "cards kept on top") | phase leaves out legal choices |
| Several cards to pick (discard 2, bottom, order) | sets, capped | one at a time | complete, and options stay few |
| Targets, kicker, extra costs, X | targets first | the engine's order | same choices |
| Splitting trample damage | phase's one split and ours | the same short list | up to 512 splits otherwise |
| Priority after an empty attack, and in turn 1's draw step | not asked | passed silently | nothing is lost, same rhythm |
| Mulligans | first player finishes, then the second | the engine's order | neither sees more |
| Combat | whole declarations or one creature at a time | one creature at a time only | the only way still trained |
| Limits per game | 5 s engine, 5 s floor, on the clock | counts of steps | the same game on every computer, exact replay |
| Mana payment | automatic | automatic, sources sorted by phase's rule | games stay comparable |

## Parts

- `mtg/antikythera.nosync`: the engine, our branch `tzgolk/base` on GitHub's 55367f25. Small patches of ours: the board as it stands at a question asked while an effect resolves; a serial number per card that follows it through
  zones (dealt after a shuffle, so that it gives nothing away); public legality checks and direct declaration of attacks, blocks and damage; new hidden cards at such a question without losing it; phase's order of tapping lands; the deal decides who starts.
- `mtg/aky`: our layer, program `aky-play`.
  - `View`: plain data, everything a seat may know and its options, independent of the engine. Encoder, heuristic, combat steps and the floor's simple rules read only this.
  - `View` from Antikythera (the game) and `View` from phase (tests only).
  - Game, floor with look-ahead, loss check, puzzles, agents (`random`, `heuristic`, `floor`, `floor_random`), command line as `mtg-play`.

## How it is proved right

1. **Encoder:** on hundreds of thousands of positions from real phase games, encoding `View`-from-phase gives exactly phase's own bytes. This tests the encoder alone.
2. **Reading the engine:** the same position set up in both engines gives the same `View`, field by field. This tests the reading alone.
3. **Floor:** puzzles, and the same positions judged by both floors: bans, forced plays and hints.
4. **Games:** the same agents in both programs: win rates, length, mulligans, attacks, blocks, decisions by kind.
5. **Nets:** the old net plays in both programs and is as strong against the floor in each.
6. **Soundness:** nothing hidden leaks (changing the hidden cards changes no input), exact replay, same games on Mac and PC, 100,000 games without a crash, debug build for unforeseen questions.

Each part is checked by someone who didn't write it.

## Getting it to the PC

What travels: this repository, phase, and the Antikythera checkout that `mtg/Cargo.toml` builds from (now `mtg/antikythera-layer.nosync`, branch `tzgolk/layer`). The tools read the folder's name from there, so merging the layer into `tzgolk/base` needs no change in them: change the two paths, commit, update and build on both computers. The PC then gets the other folder beside the old one.

**State on 2026-12-22, 18:00:** nothing restarted yet. The Mac's server (process 5513, started 13:23) and the PC's run code from before the switch. Until step 1 is done the PC can't get Antikythera, and until step 3 is done every switch is refused ("doesn't report antikythera at all"). Nothing trains wrongly in between. Do the steps in this order:

1. **Mac, when nothing is being switched or copied.** Commit everything in the three checkouts. Restart the server from the repository's folder: `kill 5513`, then `nohup python3.12 selfplay/tools/trainctl.py serve >> ~/.trainctl-serve.log 2>&1 &`. (Runs aren't its children: they go on. A new server refuses to start while the old one has the port.) `trainctl.py status` must now show `antikythera@` with the commit of `git -C mtg/antikythera-layer.nosync rev-parse HEAD`, and no line "isn't as committed".
2. **Still on the Mac, with the PC on and nothing training there:** `python3.12 selfplay/tools/trainctl.py start pc-update --machine pc`, **twice**. The first time the PC's old tools bring only the new ones; it then ends with "failed while building", because the new `mtg/Cargo.toml` needs a folder that isn't there yet. The second time sets Antikythera up and builds everything, about 10 minutes. It must end with "up to date at ... and built": the programs were asked, and they are from this code. If the note says "NOT IN IT", the Mac had edits that weren't committed: commit and start it again. (No `pc-update` on the PC: `py -3.12 selfplay\tools\pc_update.py setup --peer mac` there, once.)
3. **At the PC, after step 2, not before:** Ctrl-C in the server's window, then `py -3.12 selfplay\tools\trainctl.py serve`. This needs somebody there: the old server can't restart itself. It can wait until there is something to switch.
4. **Check on the Mac:** `trainctl.py status` shows the same `main@`, `phase@` and `antikythera@` for both, no `*`, no "isn't as committed", no "restart it".
5. A lane of `mtg/tools/lab_queue.py` that was started before 2026-12-22, 18:00 (`night`, `cards`; none is running now) needs a stop and start to name its programs in the logs. Runs need nothing: each takes the new trainer at its next start.

Later changes: steps 1 and 3 only if `status` says "its server runs older code"; step 2 once.

**How the tools know which program plays.** `aky-play built` (and `mtg-play built`) prints the commits, the edited files and a hash of the sources it was built from.
- `start` keeps the run's own build. `start RUN --rebuilt`, or the button "start with the newest build", takes the newest one. A switch takes the same build if the other computer has it, else its current one. Every change is in the run's `ppo.log` ("THE PROGRAM CHANGED") and in `config.json` ("changes").
- A build that isn't from what lies in the checkouts is refused for a start, a switch and the model tests, with the reason. A queue goes on with it, and its log says "NOT THE CODE IN THE CHECKOUTS".
- A helper plays only with a build of the same sources as the run's.
- A switch is refused while engine code or the Python tools have uncommitted edits on either computer. Rust code of this repository isn't checked there: it reaches a run only through its program.
- Runs made before 2026-12-22, 18:00 don't say which engine commit they used. Their `config.json` gets it at their next start.
