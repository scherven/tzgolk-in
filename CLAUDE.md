# tzgolk-in: instructions for every session

## Record every experiment

Every experiment run in this repo gets a record in `experiments/`, in the format of `experiments/FORMAT.md`. That covers runs, tests, arenas, audits, probes and pilots, for any game, on any machine. The user's words: "keep a record of every single experiment we run — all the code and all the why behind it and the results … in the same format for each so we don't retrace our tracks."

- **Before proposing or starting an experiment,** search `experiments/` (and `experiments/INDEX.md`) for earlier attempts at the same question.
- **When it starts:** run `python3 experiments/exp.py new SLUG --area AREA --kind KIND`, fill in Question, Setup and Decision rule, and commit.
- **Code:** code that isn't committed goes into the record's `code/` folder: scratchpad scripts, heredocs, one-off commands. Scratchpads get wiped, so copy it before it's lost.
- **When it ends** (done, stopped or abandoned): fill in Results, Verdict and Next, run `python3 experiments/exp.py index` and `check`, and commit.
- **No secrets or training data** in records.
