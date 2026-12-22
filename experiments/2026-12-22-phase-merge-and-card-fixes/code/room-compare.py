"""Same-seed games of the play check, base vs fix branch: how many differ, and how often the fixed cards were drawn.

Also shows whether each program really holds the fix branch (it adds the name PowerToughnessRelation)."""
import json
from concurrent.futures import ProcessPoolExecutor

O = "mtg/data.nosync/ori-check/"
CARDS = ["Weight Room", "Slimy Aquarium", "Rickety Gazebo", "Divine Resilience", "Midnight Snack", "Secluded Courtyard"]


def rooms(arm, s):
    return {r["room"]: r for r in map(json.loads, open(f"{O}{arm}/set-{s}.jsonl"))}


def games(s):
    a, b = rooms("rooms-base", s), rooms("rooms-fix", s)
    n = d = 0
    seen = dict.fromkeys(CARDS, 0)
    for r in a:
        for m, q in zip(a[r]["matches"], b[r]["matches"]):
            for x, y in zip(m["games"], q["games"]):
                n += 1
                d += {k: v for k, v in x.items() if k != "ms"} != {k: v for k, v in y.items() if k != "ms"}
                t = json.dumps(x["drawn"])
                for k in CARDS:
                    seen[k] += k in t
    return f"{s}: {n} games, {d} differ; games where drawn: {seen}"


def coverage(p):
    cs = json.load(open(p + "/client/public/coverage-data.json"))["cards"]
    return p, [(c["card_name"], c["supported"]) for c in cs if any(k in c["card_name"] for k in CARDS)]


def marker(p):
    return p, open(p, "rb").read().count(b"PowerToughnessRelation")


if __name__ == "__main__":
    with ProcessPoolExecutor(4) as ex:
        jobs = [ex.submit(games, s) for s in ("DSK", "FDN")]
        jobs += [ex.submit(coverage, p) for p in ("mtg/phase.nosync", "mtg/phase-wt.nosync/ori")]
        jobs += [ex.submit(marker, p) for p in (O + "room-ws/target/iter/room", "mtg/target.nosync/release/room")]
        for j in jobs:
            print(j.result())
