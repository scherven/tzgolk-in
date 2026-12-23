# The check of work package W1 (reader)

Both readers on the same positions, by agents that hadn't written them. Results: "Check of W1" in the record's README. The tests themselves are in the repository: `mtg/aky/tests/{games,boards,reader,tables,reading,positions}.rs` (what they do and their variables: at the top of each). The scripts name a scratch folder that is gone; it held a copy of `mtg/` to build in (`head.sh`), so that neighbours' unfinished edits didn't disturb.

- `q10.sh`, `q12.sh`, `q16.sh`, `q18.sh`, `q20.sh`: whole games, boards and unit tests with the merged engine; `q2.sh`: the rules tester's positions, chunk by chunk, a chunk already done is skipped. Each starts through `mtg/tools/slots.py 2`.
- `positions.py`: turns the positions that `code/rules/generate.py` writes (seed 777) into the form of `mtg/aky/tests/positions.json`.
- `mk.py`, `planted.json`, `plant.py`: 64 errors for the reader (and "nothing"), all put into one build and chosen by `PLANT=number`; `results/planted.txt`: which test noticed which. `q13.sh`: the one that needed another look.
- `vw.py`: the two views of one game (`GAME=number`) in short, side by side.
- `sync.sh`, `land.sh`: the private copy brought up to the repository, and back.
- `collect.py`: copies the logs into `results/` without games and decks. `results/old-engine`: before the engine's merge of 2026-12-23; `results/a238c266`: after it.
- `helpers/`: the small scripts of single steps (one game told, builds, short runs).
