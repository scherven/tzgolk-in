# Moving the player to Antikythera: design

Started 2026-12-22. Record, conditions and results: `experiments/2026-12-22-mtg-engine-switch`. Reading notes with file and line: `mtg/data.nosync/engines/notes/*.md` (not in git).

> **Cut again 2026-12-23 (the user: "Alright let's cut those new rules"):** the five pieces of advice of 22 December (free_block, free_attack, lost_attacker, needless_chump, small_target), in bdbb4f2, merged in 3396439. The 15 other rules keep their input slots. `check sound --games 200 --seed 1 --threads 2` gave 8ba2dea4087d8f98 on both computers (since the check of the floor on 12-23, f250519 and later, cbc7736f4eacbf20 on the Mac: fewer bans, other games); `check rules` over 300 games (31,141 decisions): no difference from phase. Seat mode 5 (attack menu) is phase only.

## What stays the same, and what doesn't

**Same meaning, same place.** For the same position, every input byte, sparse id and hidden input is what `mtg/ai/src/play.rs` writes on phase. For the same option, the action id and the option's features are the same. `spec()` is the same apart from
`rules_version`, so nets load in both programs. A net trained here can be tested in phase, against phase's AI, the old net and the puzzles.

**The list of options is Antikythera's: legal and complete.** phase's shortcuts are not copied. Deliberate differences, all of them (add to this list, never leave one out):

| | phase | here | why |
|---|---|---|---|
| Backing out of a cast (`CancelCast`) | offered at most steps | never | only castable spells are offered; it only invites loops |
| Several ways to cast one card | asked after the cast is chosen; under Omniscience for free first, then for its cost | the same, in the same order | an old net answers by the number |
| Who starts | asked; the floor advises "me", so a player by chance (`floor_random`) gives it away half the time | decided by the deal | no real choice; when a floor player meets a random one the better player starts 3 of 4 games on phase, half of them here |
| Mulligans | first player finishes, then the second | the engine's order | neither sees more |
| Scry, surveil | keep none, all or one | every subset (still encoded as "cards kept on top"), then the order of what stays, if two different cards do | phase leaves out legal choices |
| Several cards to pick (discard 2, bottom, sacrifice 2) | sets, capped | one at a time | complete, and options stay few |
| How many cards are still to be picked | in the sets | not in the inputs, unless the hand's size says it | the engine doesn't tell, and no byte of phase's holds it |
| Copies of a card in a library search | every copy | one of them, the one with the lowest number | the library is shuffled afterwards; naming the first from the top would say where it lies |
| Triggers to order | the whole order at once | the next one, until one is left | the same choices; for two triggers the same two options |
| Triggers whose order can't matter (two of the same kind) | not asked | asked | the engine doesn't tell them from others; nothing is lost |
| The same triggers a second time | put in the order chosen the last time, not asked again | asked again | the order may matter another time; the look-ahead tries it, as phase's does the first time |
| The other player's triggers while I order mine | not on the stack yet | on the stack, if it is their turn | theirs go there first (CR 603.3b); phase asks both before it puts any; rare |
| Targets, kicker, extra costs, X | targets first | the engine's order | same choices |
| Counters to remove as a cost (Quilled Greatwurm from the graveyard) | phase's own question, not compared yet | one counter at a time, six in all | the engine's way |
| X | up to what can be paid | the same, at most 30 | the engine's list ends there; where a newer engine's goes on, the layer cuts it and counts |
| Dividing a spell's damage (Chandra) | not asked, a known fault | asked | the rules |
| A creature type to name (Banner of Kinship, Secluded Courtyard) | all of them, over 400, of which 63 have a place | those in my deck, then those on the battlefield, mine first, 63 at most; what is left out is counted | the rest can't matter, and which 63 of 400 had a place was the alphabet |
| Banner of Kinship while its creature type is asked | on the battlefield already | on the stack still (in the library, if Genesis Wave puts it in), as Heraldic Banner in both engines while its colour is asked | it hasn't entered yet; this one card, one question |
| An Aura that isn't cast, while what it enters attached to is asked | on the battlefield already, attached to nothing | where it comes from still (exile, graveyard, library) | it hasn't entered yet; one question in about 1,000 games |
| Curator of Destinies' two piles | the opponent picks one of 4 fixed splits | card by card | phase leaves out legal choices |
| Etali's free casts | one question: none or one of the cards, again after each | yes or no per card, then the order | same choices |
| "Unless" with several costs (Perforating Artist) | "no" first | the engine's order | same choices |
| Sacrifices of several players (Blasphemous Edict, Liliana) | what is picked leaves at once | everything leaves together once all have chosen | the rules |
| Permanents cast with Muldrotha | the type used up isn't asked | asked if two are open | the rules |
| Splitting trample damage | phase's one split and ours | the same short list | up to 512 splits otherwise |
| Splitting the damage of my creature that blocks several | phase's one split and ours, as `AssignBlockerDamage` | the same | |
| Combat | whole declarations or one creature at a time | one creature at a time only | the only way still trained |
| A creature that must attack | not asked if every proposal comes to one attack; else a choice against it is corrected | the same, corrections counted | |
| Creatures that may block beside one that must | not asked if all of phase's proposals come to the least block | asked | phase leaves out legal choices; no FDN card demands a block |
| Two creatures that "can't attack or block alone" and may do it together | not asked, unless all together may, too | asked | phase leaves out legal choices; one such card in DSK (Toby, Beastie Befriender's token), none in FDN (test `two_that_do_nothing_alone_are_asked_together`) |
| Attackers or blockers that cost mana | never declared in steps | never declared | phase doesn't pay in steps; legal choices lost, but no FDN card asks for such mana |
| Priority after an empty attack, and in turn 1's draw step | not asked | passed silently | nothing is lost, same rhythm |
| Priority once all attackers have left combat | asked in the two steps that follow | the same, and in the attackers step itself (until 12-23 the layer took that step for an empty attack and passed it silently) | rules 508.2, 508.8 |
| A win that hangs on a card of the library, a shuffle, a coin | played by force if it comes in four worlds and nobody can answer | advice, never forced; no win either while an answer of the opponent couldn't be played out | only what is certain is forced |
| "Does nothing", for a spell or ability | banned | banned only if no card I may know of cares about graveyards, spells cast, what I have spent or what happened on the way (something died, left, was sacrificed ...): my deck list, my cards in any zone, everything on the battlefield. Never if it moved mana (untaps a land, taps or untaps one of theirs, leaves mana) or a coin was flipped. Else advised against | only what is certain is banned; read from the cards' compiled rules and words (`floor/spent.rs`) |
| "Does nothing", for a target, X, mode or offer | banned beside one that does something | advised against | which choice is better is no fact: an Equipment may be better off where it is |
| An attack that kills | played by force if the numbers say so, one blocker counted per attacker | by force only if no block saves them: two in front of a trampler, first strike and lifelink are counted, and nothing without a permanent (a Fog that has resolved) has a say; else advice | only what is certain is forced (`floor/numbers.rs`) |
| A block that dies by the numbers | banned | banned only if it is lost when played out; else advice | a first striker may stop what the numbers count as through |
| A sure loss on whose way a card is drawn or a coin flipped | banned if lost in three worlds | not banned | the fourth world may be the one |
| Several plays that win | the first is played | the one that needs the fewest responses of its own to itself | Tergrid's Lantern aimed at myself "wins" by what is done in response; played by force, each time, the win never came |
| A win against somebody who may cast from the library, or has a card face down on the battlefield | played by force if the hand is empty | advice | they can answer |
| A loop a player could leave | goes on until the clock stops the game | in a turn with 500 resolutions or 2,000 actions, what a player has done 100 times isn't offered any more until the turn ends; a "may" is then declined by the engine | the rules want a number of repetitions (CR 732.2a); no ordinary turn comes near it |
| Limits per game | 5 s engine, 5 s floor, on the clock | counts of steps | the same game on every computer, exact replay |
| Mana payment | automatic; about 0.3% of the casts stop to ask before a Treasure is used up, and some abilities ask for a colour | automatic, sources sorted by phase's rule, never asked | games stay comparable |
| A number that equals the id of a card the option names (X = 7 beside card 7) | left out of the option's bytes | written | an accident of numbering |
| Order of the sparse ids | a hash map's, different in every run | fixed | they are summed: only rounding |

The reader's test applies the rows about options to phase's view and wants the rest equal (`mtg/aky/src/differences.rs`; a test holds its list against this table).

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
6. **Soundness:** nothing hidden leaks (a world with other hidden cards, read anew from the engine, gives the same options, inputs and floor verdict at every decision, and the critic's inputs do change, or the check itself is broken), exact replay, same games on Mac and PC, 100,000 games without a crash, debug build for unforeseen questions.

Each part is checked by someone who didn't write it.

## Getting it to the PC

What travels: this repository, phase, and the Antikythera checkout that `mtg/Cargo.toml` builds from (now `mtg/antikythera-layer.nosync`, branch `tzgolk/layer`). The tools read the folder's name from there, so merging the layer into `tzgolk/base` needs no change in them: change the two paths, commit, update and build on both computers. The PC then gets the other folder beside the old one.

**State on 2026-12-23, 00:20:** the corrected engine (tzgolk/layer a238c266) and main 743afc14 are sent; the PC's session has been asked to build them, compare the hash (5edfaab2b8663cab), restart its own server (step 3; the user approved all server restarts at 00:05) and run the floor parts test on Antikythera, provisionally. **All of that is done (00:28)**; steps 1 to 4 below are for the next time. On the Mac: `experiments/2026-12-22-mtg-engine-switch/code/whole.py` (100,000 games, whole games in both engines), rules rounds, and the last checks of each part.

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
