# Differential tester: Antikythera (A) against phase (P)

Random positions are played out in both engines and the sets of end positions compared. Neither engine is right by default: a difference is a question for the rules and the Oracle text.

## Commands

From the repo folder. `D=experiments/2026-12-22-mtg-engine-switch/code/rules`, `N=mtg/data.nosync/engines/notes/rules/diff`.

```
# build (again after every change of an engine)
cp $D/phase_play.rs mtg/ai/examples/                     # only for building; don't commit it there
(cd mtg && cargo build --release -p mtg-ai --example phase_play -j 4)
R=$PWD; (cd $D/aky && CARGO_TARGET_DIR=$R/mtg/data.nosync/engines/target cargo build --release -j 4)

# the engine's scenario files (also built above): threads, then files or folders
mtg/data.nosync/engines/target/release/scn-run 2 mtg/antikythera.nosync/scenarios

# 3,000 positions with seed 100, 4 threads: compare, shrink, group
python3 -I $D/diff.py run $N/round0 3000 100 --skip $D/skip.txt
python3 -I $D/diff.py run $N/seed201 3000 201 --skip $D/skip.txt --ignore $D/known.txt     # only what isn't judged yet

python3 -I $D/diff.py report $N/round0 --ignore $D/known.txt     # group again
python3 -I $D/diff.py one $N/round0 12         # small position 12 ("position 12" in report.md), every end position of both
python3 -I $D/diff.py show $N/round0/pos.jsonl 1756   # the whole original position ("id 1756")
```

Options of `run`: `--cards FILE` (another list of card names, one a line: other sets), `--focus "NAME"` (this card in every position), `--rounds 0` (no shrinking), `--long [FROM,TO]` (as many more stages after the first, 2 to 4 without numbers, so that a state made in one is played on in the next; `8,14` is close to a stretch of a game), `--each K` (shrink K examples of each kind; 4), `--threads`. `PHASE_PLAY` and `AKY_PLAY` name other builds of the programs, to compare two versions.

Results in the folder: `report.md`, `diff.jsonl` (every difference), `small.jsonl` (shrunk), `pos.jsonl`, `lead.jsonl`. Each step writes its files when done; a stopped run is started again with the same seed and gives the same positions.

## How it works

1. `generate.py`: every card of the list in turn is the focus of a position. 0 to 6 nonland permanents a side, lands of all colours (some tapped), hands of 0 to 4, graveyards, life 1 to 25, counters, Auras and Equipment attached, either player active. A third of the positions have libraries of one single card, so that a shuffle changes nothing.
2. `phase_play` leads, being the slow one. Stages of a position:
   - `play`: every option of the active player, with all choices, to an empty stack; `play, play` goes on from two of the end positions.
   - `respond`: an option, and the opponent answers with each thing he can do.
   - `combat`: two attacks, up to three sets of blocks (double blocks too), all splits of damage, and in most a trick by one player in one step.
   - `pass`: the whole next turn up to its main phase, in most with a trick in the end step, upkeep, draw step or main phase.
3. `aky-play` takes the same ways, tries all choices, and compares. Up to 12 states that look the same as the end position are tried as the start of the next stage (`SAME_TEXT`): what differs in them doesn't show in the text. Also compared: the plays offered, and who can attack or block what.
4. `diff.py` keeps one example for each kind of difference, makes it as small as it can (all examples side by side, one batch a round) and groups them.

An end position is one line: step, life, hands, graveyards, libraries (count, hash, top three), exile (`*`: someone may play the card from there; its counters), untapped mana sources, and every permanent with controller, types, subtypes, legendary, colours, P/T, tapped, damage, counters, keywords, prowess, protection from colours, host, `~ward`, and `~new` (not under its controller's control since the turn began: summoning sick). At the end the step's `turn` counts of each player: life gained and lost, cards drawn, lands played, spells cast this turn.

## Classes

- `only in P`, `only in A`, `both differ`, `option only in A/P`: to be judged.
- `paid amount differs`: the end positions are the same but for how many mana sources are left. Left out where a source makes several mana or turns into something else (`MANY` in `aky/src/main.rs`).
- `aky problem: not offered`: the trick of phase isn't possible in A. Goes with an `option only in P`.
- `start differs`: the setup or a static ability.
- Counted, not looked at further:
  - `phase lists some`: phase leaves out choices on purpose (surveil, scry, divided damage, big damage splits). A real fault of A in such a play is hidden if everything phase has is also in A.
  - `payment only`: the engines tapped different lands or creatures for mana. Only that differs. A different number of sources used is `paid amount differs`.
  - `random cards only`, `random, not compared`: after a shuffle.
  - `search cut short in A`, `damage split, A offers one`: over 60,000 steps; over 512 splits.

## Limits

- phase tries at most 14 options at a choice (picked by hash) and 400 steps a play. If cut, what only A has isn't reported.
- Damage splits are tried by `phase_play` itself up to 40 (phase would list one, but takes every legal one).
- Not compared: the stack, mana in the pool, effects that show only later (unless a later stage meets them), keywords outside the list, who saw what.
- Later stages start only from end positions that both engines have.
- An option is known by its name ("activate X"): a missing second ability of X shows only in the end positions.
- `aky-play` is built with `debug_assert` on: a question the engine didn't foresee, which in a normal build is answered with the first option without asking, stops the position with a message (`aky panic`).
- Some cards are only cast, never set up in play: Rooms, Sagas, Auras for a player or a land, cards that can't enter the battlefield (`c.setup` in `generate.py`). Their later chapters and doors are met only through the stages.
- Names are made alike by hand: a face-down permanent has none, a Room is named by its unlocked doors, a split card by its first half. Plays of foretell, suspend, plot, turning face up and unlocking are "activate NAME" in both.
- Only cards both engines have. `skip.txt`: cards left out (none now).
- `known.txt`: `KIND | TEXT | CARDS`. A line hides everything of its kind with TEXT in the play or the difference; with CARDS only if the shrunk position holds all of them. A real fault of A in such a position stays hidden. Take a line out when the fault is fixed. Reasons: `notes/rules/phase-faults.md`.
- `known-sets.txt`: the same for Duskmourn and Kaldheim cards. With `--cards` of those sets use both: `cat known.txt known-sets.txt > FILE`, `--ignore FILE`.
- When several end positions differ only in what was paid (Genesis Wave with different X), the next stage may start from different ones in the two engines and then list options of one only.
- "Can't block alone" (Craven Hulk) shows as "block refused" in phase.
- Two permanents that look the same are one choice, unless a spell aims at one, one is in combat, or they wear Auras or Equipment of different players or in different number.
- Setup: phase counts what the setup did as done this turn, so `phase_play` clears those histories; Auras keep their place's timestamp; creatures sized by graveyards get graveyards.

## Mended on 2026-12-23, about 05:10

From 4f5c94d on, a play whose end position held a `~new`, `~ward` or `~prowess` mark was taken for one with a shuffled library: differences in libraries, hands and graveyards were blurred and no later stage started from it (26 positions followed instead of 1,628 in one run). **Seeds run with that version, round 3 among them, say less than their reports claim.** Now only ` ~ ` (the mark of a shuffled library) counts. Also: libraries of one kind of card are compared in full after a shuffle, and a creature a spell aims at is told from the source of an ability.

`strict/main.rs` is a second version of `aky/src/main.rs` that writes also what the first only counts (payment, chance), with the two most alike end positions of each: run it on the `pos.jsonl` and `lead.jsonl` of a finished run (`strict/run.sh`), and read with `strict/rest.py`.

## Changed in round 4 (2026-12-23)

- A trick in a play where cards were shuffled before the place of the trick isn't compared ("random, not compared"): the two engines drew different cards. No later stage starts from it.
- A creature that is new this turn and an old one of the same name are two choices, not one (`canon` in `aky/src/main.rs`).
- Two equal cards in a graveyard are two choices if a trigger on the stack names one of them (seed 4011, position 3: Valkyrie's Call and Soul-Shackled Zombie). Seeds before 4012 were run without this.
- `known-sets.txt` has the faults of phase judged in seeds 4500 to 4615. Lines for Duskmourn and Kaldheim weren't read again after they were written, so they may hide faults of Antikythera.
- `strict/main.rs` doesn't have these changes.
