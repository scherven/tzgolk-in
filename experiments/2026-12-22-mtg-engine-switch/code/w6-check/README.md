# The check of work package W6 (floor rules, sure losses, puzzles)

What was run, by somebody who hadn't written it. Results: "Check of W6" in the record's README.

- `run.sh OUT`: the comparisons, in this repository (rules on games, on crowded boards, against an old net).
- `standin.py TREE`: puts a rough layer, game start and look-ahead ("knows nothing") into a **private copy** of `mtg/aky`, where W3, W4 and W5 were still `todo!`, so that doom, the puzzles and `check floors` could run at all. Never for the repository.
- `mutate.py`, `mutate2.py`: planted errors, one after the other, in the private copy (paths at their tops), and which tests noticed.
- `results/`: the counts of each run.
