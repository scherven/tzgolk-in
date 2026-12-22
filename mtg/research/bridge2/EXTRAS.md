# Extra arrays for logged self-play (`mtg-play extras`)

`mtg/data.nosync/lab/bin/mtg-play8 extras --dir CHUNK --threads N` replays the games of one `collect` directory and writes
the files below into each shard `sNN`. They are aligned with the shard's records. The tool recomputes every record's
observation and legal ids and stops at the first difference, so a file that exists is aligned. Finished shards are skipped
on a rerun. About 0.25 s of CPU per game, 50 MB per 1,000 games. Code: `mtg/ai/src/extras.rs`.

Environment: the same `MTG_FORMAT` and `MTG_HUMAN_DECKS` as the collect, plus **`MTG_CHECK_TARGETS=1`** for anything
collected with `mtg-play7` or older (their target lists were checked; without it about 1% of games go out of step and the
tool says so).

| file | type | shape |
|---|---|---|
| `oracle.lib.u16` | u16 | N x 2 x 12: vocabulary ids of the next 12 cards of the mover's library, then the opponent's; top first, 0 = none |
| `tok.n.u16` | u16 | N: number of objects the mover can see (mean 22, max 53) |
| `tok.id.u16` | u16 | sum(tok.n): vocabulary id of each object |
| `tok.f.i8` | i8 | sum(tok.n) x 26: its state, columns below |
| `tok.act.i8` | i8 | sum(nlegal) x 2: per legal action, the token it is about, and its first target: what it targets, attacks or blocks (-1 none, -2 the mover, -3 the opponent) |
| `tok.npair.u8` | u8 | sum(nlegal): number of creatures the action sends to attack or block |
| `tok.pair.i8` | i8 | sum(tok.npair) x 2: each creature's token, then what it attacks (-3 the opponent, or a token) or the token it blocks |

`oracle.*` is hidden from both players (critics only). `tok.*` is what the mover sees (phase's filtered view).
Vocabulary ids are those of `sp.u32` / `hsp.u32`; names: `departures.vocab(spec)` in `mtg/tools/departures.py`.

Columns of `tok.f.i8`: 0 zone (0 hand, 1 battlefield, 2 graveyard, 3 exile, 4 stack), 1 mine (controller), 2 owned by me,
3 tapped, 4 summoning sick, 5 power, 6 toughness, 7 damage, 8 +1/+1 counters, 9 -1/-1 counters, 10 other counters,
11 loyalty, 12 attacking, 13 blocked, 14 blocking, 15 token, 16 face down, 17 attached to (token index, -1 none, -2 mover,
-3 opponent), 18 blocks (token index of the attacker, -1 none), 19 type bits (creature 1, land 2, artifact 4, enchantment 8,
planeswalker 16, instant 32, sorcery 64), 20 keyword bits (Flying 1, FirstStrike 2, DoubleStrike 4, Deathtouch 8, Lifelink 16,
Vigilance 32, Trample 64), 21 keyword bits (Reach 1, Haste 2, Menace 4, Defender 8, Hexproof 16, Indestructible 32, Ward 64),
22 mana value, 23 colour bits WUBRG, 24 place on the stack (1 = resolves next), 25 some legal action is about it.
Tokens are sorted by zone, then mine first, then object id. Tokens and copies whose name is not in the set list have id 0.

Lands also carry "summoning sick" (they entered this turn); mask it with the creature bit if that matters.

```python
import numpy as np
def extras(d):  # d: Path of one shard
    rd = lambda n, t: np.fromfile(d / n, t)
    nl = rd("nlegal.u16", np.uint16).astype(int); N = len(nl)
    tn = rd("tok.n.u16", np.uint16).astype(int)
    npair = rd("tok.npair.u8", np.uint8).astype(int)
    return dict(lib=rd("oracle.lib.u16", np.uint16).reshape(N, 2, 12),
                tok_off=np.r_[0, np.cumsum(tn)], tok_id=rd("tok.id.u16", np.uint16), tok_f=rd("tok.f.i8", np.int8).reshape(-1, 26),
                act_off=np.r_[0, np.cumsum(nl)], act=rd("tok.act.i8", np.int8).reshape(-1, 2),
                pair_off=np.r_[0, np.cumsum(npair)], pair=rd("tok.pair.i8", np.int8).reshape(-1, 2))
```

Being written now for every chunk of `mtg/data.nosync/lab/sp-c08` (queue step `cpu/021-extras-c08-20k`); `c000` is done.
