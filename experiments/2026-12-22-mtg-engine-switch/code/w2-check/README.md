# The check of work package W2 (encoder)

What was run, by agents that hadn't written it. Results: "Check of W2" in the record's README. Paths at the tops of the scripts point to a scratch folder that is gone; the programs are `aky-play check encoder` and `check golden` (`mtg/aky/src/check_encoder.rs`, `bend.rs`).

- `big.py BIN`: 12,000 new phase games in chunks of 500 (seeds 100000 to 150500), a chunk already done is skipped; `enc.sh` sets the card set and the decks. `after.sh`: 2,500 games with the code after the reader's check (seeds 102000 to 190000), and the golden file. Two more runs of 500 (200000, 210000) with the merged engine and reader.
- `decks.py`: random two-colour decks of every card of a set, for DSK (no decks here).
- `runs/`: the counts of every run, one JSON each. `fdn-human-plain-102000-first.json` is the run with the one decision reported wrong.
- `c.sh`, `sm.py`: helpers (cargo in a private folder, a short view of a result).
- `union.py 'runs/*.json'` adds them up; `union.txt` is its output (without the first run of 102000).
- `build.py`, `mut.py`, `unitmut.py`: planted errors, one after the other, in a private copy; `planted.txt`: which were noticed. "new" is the check with changed positions, "old" without. The names at its end are the runs of `unitmut.py` (unit tests).
- `helpers/`: the small scripts of single steps (one game told, builds, the edits as they were made); `trials/`: first runs, before the faults were mended, and the logs behind `planted.txt`.
