# Critic of the skeleton of mtg/aky (2026-12-22): is mtg-play unchanged by 6cb02bb?

Copied from a scratchpad (paths inside point there). The answer: yes.

- `build.sh`: mtg-play from the commit before 6cb02bb and from it. `ab.sh before|after`: the same five arenas with each (nets in modes STEPS, FLOOR and LISTED, a net against phase's bot, search; 60 games, one thread). Logs, results, stats, spec and entities: equal byte for byte. Another seed gives another log.
- `again.sh`, `cmp.py`: recorded training inputs of 3 nets, 24 games, 2,986 decisions. Equal but for the order of the sparse ids, and with it the rounding of logp (at most 6e-5) and the times in `done`. Two runs of the same build differ in the same way: `encode_sparse` of `mtg/ai/src/play.rs` walks a HashMap.
- `p.py`, `q.py`, `j.py`: which FDN cards have flashback, menace, "attacks if able", a creature type to choose, and so on.
