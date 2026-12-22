#!/Library/Frameworks/Python.framework/Versions/3.12/bin/python3.12
"""Stands in for `mtg-play` with my hooks, to test the flow of mtg/tools/engine_check.py without a build.
Its games are hashes. What it does wrong is in its file name: old-*, new-* (screen fields differ, as they should),
new-net (one input differs in one game of FDN-1-2), new-pay (the payment audit finds a difference), new-screen (MTG_DISPLAYED=1
still differs), new-stuck (dies in KTK), old-deaf (can't replay two games of DSK-0-5), new-spec (another spec), slow (takes 0.3 s)."""
import hashlib, json, os, struct, sys, time
from pathlib import Path

me, args = Path(sys.argv[0]).name, sys.argv[1:]
opt = lambda k, d=None: args[args.index(k) + 1] if k in args else d
h = lambda *x: hashlib.sha1(repr(x).encode()).hexdigest()[:16]
env = {k: v for k, v in os.environ.items() if k.startswith(("MTG_", "PHASE_"))}
if args[0] == "perf" and "--log" not in args:
    sys.exit("perf needs --log")
cards = [hashlib.sha1((Path(env["MTG_PHASE"]) / "client/public" / n).read_bytes()).hexdigest() for n in ("card-data.json", "coverage-data.json")]
cards.append(hashlib.sha1(Path(env["MTG_DRAFT_POOLS"]).read_bytes()).hexdigest())
Path(env["MTG_HUMAN_DECKS"]).stat()
fmt, tried = env["MTG_FORMAT"][4:], env["MTG_CHECK_TARGETS"]
if me.startswith("slow"):
    time.sleep(0.3)
if args[0] == "spec":
    print(json.dumps({"game": "mtg-play", "cards": cards, "dims": 7 if me == "new-spec" else 6}))
elif args[0] == "collect":
    d, games, seed, mode = Path(opt("--out")), int(opt("--games")), int(opt("--seed")), int(Path(opt("--net")).read_text()[9])
    assert opt("--threads") == "1" and opt("--lanes") == "16" and not d.exists()
    if me == "new-stuck" and fmt == "KTK":
        sys.exit("thread 'main' panicked at the fifth land")
    (d / "s00").mkdir(parents=True)
    ident = f"{fmt}-{mode}-{seed}"
    n = 5 * games
    ids = [[int(h(ident, i, j)[:7], 16) for j in range(3)] for i in range(n)]
    for r in ids if me.startswith("new") else []:
        r.reverse()
    rec = {"act.u16": struct.pack(f"<{n}H", *(int(h(ident, i, "act")[:3], 16) for i in range(n))), "nsp.u16": struct.pack(f"<{n}H", *[3] * n),
           "sp.u32": struct.pack(f"<{3 * n}I", *(x for r in ids for x in r)), "nhsp.u16": struct.pack(f"<{n}H", *[0] * n), "hsp.u32": b"",
           "logp.f32": struct.pack(f"<{n}f", *(-1 - i / 100 + (1e-4 if me.startswith("new") else 0) for i in range(n))), "obs.u8": h(ident, cards).encode() * n}
    for k, v in rec.items():
        (d / "s00" / k).write_bytes(v)
    (d / "games-00.bin.zst").write_text(json.dumps({"id": ident, "games": games, "tried": tried, "cards": cards}))
    (d / "notes.jsonl").write_text("")
    (d / "done").write_text(json.dumps({"games": games, "secs": 1}))
elif args[0] in ("perf", "replay-check"):
    lg = json.loads(Path(opt("--log")).read_text())
    assert lg["tried"] == tried == ("1" if lg["id"].endswith("-6") else "0") and lg["cards"] == cards and lg["id"].startswith(fmt), (lg, tried)
    assert "\\" not in opt("--log")
    if args[0] == "replay-check":
        print(f"{lg['games']} games replayed")
        sys.exit()
    level, roll, audit, shown = int(opt("--hash")), opt("--mode"), "PHASE_PAYMENT_PLAN_AUDIT" in env, "MTG_DISPLAYED" in env
    out = []
    for i in range(min(lg["games"], int(opt("--max", 10**9)))):
        v = lambda k: h(lg["id"], i, k, roll)
        s = lambda k: v(k) if not me.startswith("new") or shown and me != "new-screen" else h(v(k), "bare")
        deep = lambda x: x if level > 1 else "0" * 16
        inputs = v("inputs") if not (me == "new-net" and lg["id"] == "FDN-1-2" and i == 1 and not roll) else h("other")
        cand = v("cand") if not (me == "new-pay" and audit and lg["id"] == "DSK-1-4" and i == 0) else h("audit")
        end = f"ok [1.0, -1.0] final {s('final')} fbare {v('fbare')} refused 0 sum {'0' * 16}"
        if me.endswith("deaf") and lg["id"] == "DSK-0-5" and i < 2 or me.startswith("new-deaf"):
            end = f"illegal move {i} of the log"
        out.append(f"games-00.bin.zst#{i} deal {i} cand {cand} state {deep(s('state'))} view {deep(s('view'))} bare {deep(v('bare'))} vbare {deep(v('vbare'))} "
                   f"inputs {inputs} issued 254 offered 41 {end}")
    Path(opt("--out")).write_text("\n".join(out) + "\n")
