#!/usr/bin/env python3.12
r"""Checks of record 2026-12-21-mtg-multi-set-repairs that need compiled binaries (rules 1 to 5; rule 6 is check_tools.py).

  python3.12 experiments/2026-12-21-mtg-multi-set-repairs/code/check_repairs.py --old OLD --new NEW --out DIR [STEP ...]
      --threads 2      threads for the rooms and arenas (self-play uses one)
      --phase DIR      phase checkout whose card data the binaries read (default mtg/phase.nosync)
      --data PACK      nets and decks from the folder that `engine_check.py --pack` makes (PC); default: their places on the Mac

OLD and NEW are folders with `mtg-play` and `mtg` (.exe on Windows), built from the main tree without and with
mtg/research/bridge2/patches/multi-set-repairs.patch, everything else the same:
  cd mtg && cargo build --profile iter --bin mtg-play --bin mtg     # copy both to OLD
  git apply mtg/research/bridge2/patches/multi-set-repairs.patch    # in the repo's root; build again, copy to NEW

UNIT TESTS, by hand (rules 1, 3 and 4). DECKS is any deck file of that set:
  cd mtg && cargo test --profile iter -p mtg-room -p mtg-ai
  MTG_FORMAT=set:DSK MTG_HUMAN_DECKS=DECKS cargo test --profile iter -p mtg-ai -- --ignored --nocapture both_halves deduced_library face_down
  MTG_FORMAT=set:KTK MTG_HUMAN_DECKS=DECKS cargo test --profile iter -p mtg-ai -- --ignored --nocapture face_down surveil_or_scry deduced_library
  Both sets' `deduced_library` test fails on the old code only for DSK (it alone has two-part cards).

STEPS (default: all, in this order). Each ends in PASS or FAIL and is kept in DIR/STEP.json; the same command goes on
where it was stopped (Ctrl-C, SIGTERM). Times are guesses for 2 threads.
  names    rule 1: `spec` and `entities` of FDN, DSK, KTK are the same bytes in both builds. No games. 1 min
  play     rules 1, 3, 4: self-play by both builds with the same seeds. Mode 0 on FDN: every record equal (200 games).
           Mode 1 on FDN: equal in every game up to its first surveil or scry (100). DSK and KTK, both modes (100 each):
           the first difference of a game is one of the repairs (a card has its id, the deduced library is right,
           mode 1: more answers at a surveil) and nothing else; in mode 0 never a surveil. On DSK no card in the
           player's own hand is unknown with NEW, while some are with OLD, and the library that the inputs deduce has
           the right size at 97% of the decisions or more. 25 min
  rooms    rule 4: 50 KTK rooms of phase's own AI: with NEW no game is stuck at a surveil and all of them replay;
           the same rooms with OLD show how many were stuck. An hour or more
  starts   rule 2: what ppo.py accepts and refuses as start weights, with one-iteration runs of 6 games on the CPU. 10 min
  shapes   rule 5 (Mac: needs bridge/gen): the scorer fitted again without the 17Lands limits has the same held-out
           log loss; decks built from the same pools with the new and the old limits, c08 against itself, 6,000 games;
           in half of them a new deck meets an old one. Only pools whose decks differ are played. 40 min, 4 GB
"""
import argparse, collections, hashlib, json, os, random, shutil, signal, subprocess, sys
from pathlib import Path

import numpy as np

REPO = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(REPO / "mtg/tools"), str(REPO / "selfplay/train")]
import engine_check  # noqa: E402  (where the nets and decks are; comparing record folders)

WIN = os.name == "nt"
EXE = ".exe" if WIN else ""
SETS = ("FDN", "DSK", "KTK")
SLOTS, N_POS, HAND, LIBRARY = 14, 64, 0, 11  # play.rs: id = card * SLOTS + slot; actions from 64 on name a card
MY_LIBRARY = 49  # byte of the dense input: cards in the player's library
CARD = slice(16, 56)  # of an option's features: those of its card, all 0 if it has none or an unknown one
# The inputs that a surveil and a scry set (FNV-1a of the decision's name, modulo 32; five rarer decisions share the
# first one, three the second), and how many answers phase's list and the new one have for piles of 1 to 7 cards.
LOOKS = (16 + 2, 16 + 29)
ANSWERS = {(2, 2), (4, 5), (5, 16), (6, 17), (6, 16), (7, 17), (8, 28), (9, 44)}


class Checks:
    def __init__(self, a):
        self.a, self.out, self.child = a, Path(a.out).resolve(), None
        self.bin = {"old": Path(a.old).resolve(), "new": Path(a.new).resolve()}
        self.out.mkdir(parents=True, exist_ok=True)
        for s in (signal.SIGINT, signal.SIGTERM):
            signal.signal(s, self.stop)

    def stop(self, *_):
        if self.child and self.child.poll() is None:
            self.child.terminate()
            self.child.wait()
        print("stopped; the same command goes on from here", flush=True)
        os._exit(130)

    def file(self, name):
        return Path(self.a.data).resolve() / name if self.a.data else REPO / engine_check.FILES[name][2]

    def prog(self, build, name="mtg-play"):
        return str(self.bin[build] / f"{name}{EXE}")

    def env(self, s, decks=None, **more):
        e = {k: v for k, v in os.environ.items() if not k.startswith(("MTG_", "PHASE_"))}
        return {**e, "MTG_PHASE": str((REPO / self.a.phase).resolve()), "MTG_DRAFT_POOLS": str(self.file("phase/client/public/draft-pools.json")),
                "MTG_FORMAT": f"set:{s}", "MTG_HUMAN_DECKS": str(decks or self.file(f"decks/{s}.jsonl")),
                "MTG_MAX_GAME_SECS": "1000", "RUST_MIN_STACK": str(64 << 20), **more}

    def run(self, cmd, env, log):
        """Runs one program; its output goes to `log`. -> exit code"""
        kw = {"creationflags": subprocess.BELOW_NORMAL_PRIORITY_CLASS} if WIN else {"preexec_fn": lambda: os.nice(10)}
        with open(log, "w") as f:
            self.child = subprocess.Popen(list(map(str, cmd)), env=env, stdin=subprocess.DEVNULL, stdout=f, stderr=subprocess.STDOUT, **kw)
            code = self.child.wait()
        self.child = None
        return code

    def must(self, cmd, env, log):
        if self.run(cmd, env, log):
            sys.exit(f"{' '.join(map(str, cmd))[:300]}\nfailed, see {log}:\n{Path(log).read_text(errors='replace')[-800:]}")


def sha1(p):
    return hashlib.sha1(Path(p).read_bytes()).hexdigest()


# --- names -----------------------------------------------------------------------------------------------------------
def names(c):
    d, bad, facts = c.out / "names", [], {}
    d.mkdir(exist_ok=True)
    for s in SETS:
        got = {}
        for b in ("old", "new"):
            c.must([c.prog(b), "spec"], c.env(s), d / f"{s}-{b}.spec")
            c.must([c.prog(b), "entities", d / f"{s}-{b}.f32"], c.env(s), d / f"{s}-{b}.log")
            got[b] = [sha1(d / f"{s}-{b}.spec"), sha1(d / f"{s}-{b}.f32")]
        facts[s] = {"equal": got["old"] == got["new"], "spec": got["new"][0], "entities": got["new"][1]}
        bad += [] if facts[s]["equal"] else [f"{s}: {got}"]
    return bad, facts


# --- play ------------------------------------------------------------------------------------------------------------
class Records:
    """One self-play folder (one thread): the decisions of each game in the order they were played."""

    def __init__(self, d):
        r = lambda n, t, *tail: np.fromfile(d / "s00" / n, t).reshape(-1, *tail) if tail else np.fromfile(d / "s00" / n, t)
        self.act, self.mover, self.kind = r("act.u16", "<u2"), r("mover.u8", "u1"), r("kind.u8", "u1")
        n = len(self.act)
        self.obs, self.hid = r("obs.u8", "u1", 1).reshape(n, -1), r("hid.u8", "u1", 1).reshape(n, -1)
        self.legal, self.sp, self.hsp = r("legal.u16", "<u2"), r("sp.u32", "<u4"), r("hsp.u32", "<u4")
        self.L, self.S, self.H = (np.concatenate([[0], np.cumsum(r(f, "<u2"), dtype=np.int64)]) for f in ("nlegal.u16", "nsp.u16", "nhsp.u16"))
        self.afeat = r("afeat.u8", "u1", 1).reshape(len(self.legal), -1)
        game = r("game.u32", "<u4")
        cut = np.flatnonzero(np.diff(game)) + 1
        self.games = {}
        for x, y in zip([0, *cut], [*cut, n]):
            self.games.setdefault(self.deal(x), []).append(range(x, y))

    def deal(self, i):
        """Which game this is, by its first decision (games are filed as they end, and a changed move can reorder that).
        It is who starts, before any card is drawn, so its inputs hold the player's whole deck, by the listed names."""
        return self.obs[i].tobytes(), int(self.mover[i]), tuple(sorted(self.sparse(i)))

    def options(self, i):
        return self.legal[self.L[i]:self.L[i + 1]]

    def features(self, i):
        return self.afeat[self.L[i]:self.L[i + 1]]

    def sparse(self, i):
        return self.sp[self.S[i]:self.S[i + 1]].tolist()

    def hidden(self, i):
        return self.hsp[self.H[i]:self.H[i + 1]].tolist()


def renamed(old, new, library):
    """Is the only change in these card ids that unknown cards are known now (and the deduced library smaller)?"""
    x, y = collections.Counter(old), collections.Counter(new)
    return all(v < SLOTS or library and v % SLOTS == LIBRARY for v in x - y) and all(v >= SLOTS for v in y - x)


def why(a, i, b, j, mode):
    """What differs between decision i of the old build and j of the new one: None, a repair, or "other: ..."."""
    if a.mover[i] != b.mover[j] or a.kind[i] != b.kind[j] or not np.array_equal(a.obs[i], b.obs[j]):
        return "other: the position"
    x, y, found = a.options(i), b.options(j), []
    if sorted(a.sparse(i)) != sorted(b.sparse(j)):
        if not renamed(a.sparse(i), b.sparse(j), True):
            return "other: the cards"
        found.append("a two-part card is known")
    if sorted(a.hidden(i)) != sorted(b.hidden(j)):
        if not renamed(a.hidden(i), b.hidden(j), False):
            return "other: the opponent's hand"
        found.append("a two-part card is known")
    elif not np.array_equal(a.hid[i], b.hid[j]):
        return "other: the hidden input"
    look = any(a.obs[i][k] for k in LOOKS)
    if len(x) != len(y) or not np.array_equal(x, y) or not np.array_equal(a.features(i), b.features(j)):
        if look and (len(x), len(y)) in ANSWERS:
            found.append("a surveil or scry" if mode == 1 else "other: a surveil in mode 0")
        elif len(x) == len(y) and all(p == q or 0 < p < N_POS and (q >= N_POS or 0 < q < p) for p, q in zip(x.tolist(), y.tolist())) \
                and not a.features(i)[(a.features(i) != b.features(j)).any(1)][:, CARD].any():
            # An option that had only a place in the list has its card's id, the later places move up, and only options
            # whose card was unknown have other features.
            found.append("an action has its card")
        else:
            return "other: the options"
    if not found and a.act[i] != b.act[j]:
        return "other: the move"
    return max(found) if found else None


def compare(old, new, mode):
    """-> how many games first differ by what, and at which share of their decisions"""
    a, b = Records(old), Records(new)
    out, n = collections.Counter(), 0
    if {k: len(v) for k, v in a.games.items()} != {k: len(v) for k, v in b.games.items()}:
        out["other: not the same deals"] += 1
    for key in a.games.keys() & b.games.keys():
        for x, y in zip(a.games[key], b.games[key]):
            n += 1
            reason = next((r for i, j in zip(x, y) if (r := why(a, i, b, j, mode))), None)
            if reason is None and len(x) != len(y):
                reason = "other: one game is longer"
            out[reason or "equal"] += 1
    return {"games": n, "decisions": len(a.act), **dict(out.most_common())}


def seen(d):
    """What the inputs of one build say about the player's own cards."""
    r = Records(d)
    row = lambda s: np.repeat(np.arange(len(s) - 1), np.diff(s))
    slot, at = r.sp % SLOTS, row(r.S)
    lib = np.bincount(at[slot == LIBRARY], minlength=len(r.act))
    real = r.obs[:, MY_LIBRARY].astype(int)
    return {"cards in hand": int((slot == HAND).sum()), "unknown in hand": int(((slot == HAND) & (r.sp < SLOTS)).sum()),
            "decisions": len(r.act), "library deduced wrong": int((lib != real).sum())}


def play(c):
    d, bad, facts = c.out / "play", [], {}
    d.mkdir(exist_ok=True)
    for s, mode, games in [("FDN", 0, 200), ("FDN", 1, 100), ("DSK", 0, 100), ("DSK", 1, 100), ("KTK", 0, 100), ("KTK", 1, 100)]:
        name, dirs = f"{s}-mode{mode}", {}
        for b in ("old", "new"):
            dirs[b], part = d / f"{name}-{b}", d / "part"
            if not dirs[b].exists():
                shutil.rmtree(part, ignore_errors=True)
                c.must([c.prog(b), "collect", "--net", c.file(f"nets/{s}-{mode}.safetensors"), "--out", part, "--games", games,
                        "--threads", 1, "--lanes", 16, "--seed", 1], c.env(s), d / f"{name}-{b}.log")
                engine_check.move(part, dirs[b])
        f = facts[name] = compare(dirs["old"], dirs["new"], mode)
        if s == "FDN" and mode == 0:
            differ, _ = engine_check.compare_records(dirs["old"], dirs["new"], games)
            bad += [f"{name}: {', '.join(differ[:5])}"] if differ else []
        allowed = {"equal"} | ({"a surveil or scry"} if mode else set()) | (set() if s == "FDN" else {"a two-part card is known", "an action has its card"})
        bad += [f"{name}: {v} games differ first by {k!r}" for k, v in f.items() if k not in allowed | {"games", "decisions"}]
        f["seen"] = {b: seen(dirs[b]) for b in ("old", "new")}
        if s == "DSK":
            o, n = f["seen"]["old"], f["seen"]["new"]
            bad += [f"{name}: {n['unknown in hand']} unknown cards in hand"] if n["unknown in hand"] else []
            bad += [f"{name}: the old build knows all cards too, so this proves nothing"] if not o["unknown in hand"] else []
            # On the stored games of the old build: 9.0% of 64,329 decisions, and 1.6% on FDN (Witness Protection changes a name).
            share = n["library deduced wrong"] / n["decisions"]
            bad += [f"{name}: the library is deduced wrong at {share:.1%} of the decisions"] if share > 0.03 else []
        print(f"  {name}: {json.dumps(f)}", flush=True)
    return bad, facts


# --- rooms -----------------------------------------------------------------------------------------------------------
def ends(path):
    out, own = collections.Counter(), 0
    for line in open(path):
        for g in (g for m in json.loads(line)["matches"] for g in m["games"]):
            e = g["end"]
            out[e["kind"] if e["kind"] == "game_over" else f"{e['kind']}: {str(e.get('detail'))[:70]}"] += 1
            own += sum(isinstance(x["c"], dict) and x["c"].get("type") == "SelectCards" for x in g["decisions"])
    return {"games": sum(out.values()), "ends": dict(out.most_common()), "sets of its own": own}


def rooms(c):
    d, facts = c.out / "rooms", {}
    d.mkdir(exist_ok=True)
    for b in ("new", "old"):  # a stopped run goes on by itself: the file has a line for every finished room
        c.must([c.prog(b, "mtg"), "run", "--format", "set:KTK", "--agents", "phase:hard:play=1:hdraft*8", "--rooms", c.a.rooms, "--seed", 1,
                "--threads", c.a.threads, "--out", d / f"{b}.jsonl"], c.env("KTK"), d / f"{b}.log")
        facts[b] = ends(d / f"{b}.jsonl")
        print(f"  {b}: {json.dumps(facts[b])}", flush=True)
    code = c.run([c.prog("new", "mtg"), "replay", d / "new.jsonl", "--games", 10**6], c.env("KTK"), d / "replay.log")
    facts["replay"] = (d / "replay.log").read_text().strip().splitlines()[-1:]
    stuck = {b: sum(v for k, v in facts[b]["ends"].items() if "urveil" in k) for b in ("old", "new")}
    facts["stuck at a surveil"] = stuck
    bad = [f"{stuck['new']} games stuck at a surveil"] if stuck["new"] else []
    bad += [f"replays: {facts['replay']}"] if code else []
    bad += ["no game of the old build was stuck, so these rooms prove nothing: run more"] if not stuck["old"] else []
    return bad, facts


# --- starts ----------------------------------------------------------------------------------------------------------
def starts(c):
    import torch
    w, bad, facts = c.out / "starts", [], {}
    w.mkdir(exist_ok=True)
    fdn, dsk = "mtg-play:set:FDN", "mtg-play:set:DSK"
    c08, carried = c.file("nets/FDN-0.safetensors"), c.file("nets/DSK-0.safetensors")
    load = lambda p: torch.load(p, weights_only=False, map_location="cpu")
    tiny = ["--games", 6, "--threads", 1, "--lanes", 3, "--epochs", 1, "--minibatch", 512, "--device", "cpu", "--eval-every", 1000, "--eval-deals", 2]

    def go(name, s, want, *args, iters=1, fresh=True):
        """want: a piece of the message that refuses, or None if the run must start and finish."""
        run = w / name
        if fresh:
            shutil.rmtree(run, ignore_errors=True)
        code = c.run([sys.executable, REPO / "selfplay/train/ppo.py", "--bin", c.prog("new"), "--run", run, "--iters", iters, *tiny, *args],
                     c.env(s, SELFPLAY_SCRATCH="disk"), w / f"{name}.log")
        text = (w / f"{name}.log").read_text(errors="replace")
        if want is None:
            ok = code == 0 and (run / "state.pt").exists() and (st := load(run / "state.pt"))["iter"] == iters and st.get("game") == f"mtg-play:set:{s}"
        else:
            ok = code != 0 and want in text and not (run / "config.json").exists()
        facts[name] = "right" if ok else f"WRONG (exit code {code}): {text.strip()[-300:]}"
        bad.extend([] if ok else [f"{name}: {facts[name]}"])
        print(f"  {name}: {facts[name]}", flush=True)
        return run

    def copy(src, dst, drop=("game", "from")):
        dst.parent.mkdir(parents=True, exist_ok=True)
        torch.save({k: v for k, v in load(src).items() if k not in drop}, dst)
        return dst

    first = go("fdn-from-net", "FDN", None, "--init", c08)
    state = first / "state.pt"
    if not state.exists():
        return [*bad, "without that run the other cases can't be tried"], facts
    go("dsk-from-carried-net", "DSK", None, "--init", carried)
    go("fdn-from-state", "FDN", None, "--init", state)
    for flag in ("--init", "--reset-from", "--shape"):
        go(f"dsk{flag}-fdn-state", "DSK", f"holds weights for {fdn}, but this run plays {dsk}", flag, state)
    go("dsk-from-fdn-net", "DSK", "Carry the net over first", "--init", c08)
    go("fdn-from-dsk-net", "FDN", f"holds weights for {dsk}", "--init", carried)
    # States from before the change: without a name.
    alone = copy(state, w / "nameless/alone.pt")
    go("nameless", "FDN", f"add: --init-game {fdn}", "--init", alone)
    go("nameless-but-told", "FDN", None, "--init", alone, "--init-game", fdn)
    go("nameless-told-otherwise", "DSK", f"holds weights for {fdn}", "--init", alone, "--init-game", fdn)
    traced = copy(state, w / "nameless-run/state.pt")
    shutil.copy(first / "spec.json", traced.with_name("spec.json"))
    go("traced-by-its-folder", "DSK", f"holds weights for {fdn}", "--init", traced)
    beside = copy(state, w / "nameless/beside.state.pt")
    shutil.copy(c08, w / "nameless/beside.safetensors")
    go("traced-by-the-net-beside", "DSK", f"holds weights for {fdn}", "--init", beside)
    made = w / "nameless/made.pt"
    torch.save({**{k: v for k, v in load(state).items() if k != "game"}, "from": {"state": str(state)}}, made)
    go("traced-by-where-it-came-from", "DSK", f"holds weights for {fdn}", "--init", made)
    # A run that was saved before the change goes on.
    before = w / "saved-before"
    shutil.rmtree(before, ignore_errors=True)
    shutil.copytree(first, before)
    copy(state, before / "state.pt", drop=("game",))
    cfg = json.loads((before / "config.json").read_text())
    (before / "config.json").write_text(json.dumps({k: v for k, v in cfg.items() if k != "init_game"}))
    go("saved-before", "FDN", None, iters=2, fresh=False)
    return bad, facts


# --- shapes ----------------------------------------------------------------------------------------------------------
def shapes(c, pools_wanted=1000, deals=6000):
    import set_files
    from greedy_build import Builder
    from scorer_gen import full
    d, bridge = c.out / "shapes", REPO / "mtg/data.nosync/bridge"
    d.mkdir(exist_ok=True)
    was = json.loads((bridge / "s-c01.report.json").read_text())
    if not (d / "new.report.json").exists():
        c.must([sys.executable, REPO / "mtg/tools/scorer_fit.py", bridge / "gen/c00", bridge / "gen/c01", "--C", 0.1, "--holdout-every", 4,
                "--out", d / "new.json", "--report", d / "new.report.part"], c.env("FDN"), d / "fit.log")
        os.replace(d / "new.report.part", d / "new.report.json")
    now = json.loads((d / "new.report.json").read_text())
    loss = {k: (r["fitted"]["1.0"]["log_loss"], r["games_heldout"]) for k, r in (("before", was), ("now", now))}
    bad = [] if loss["before"] == loss["now"] else [f"the held-out log loss changed: {loss}"]
    # The same weights with either range of deck shapes.
    m = json.loads((d / "new.json").read_text())
    ranges = {"new": m["model"]["support"], "old": json.loads((bridge / "s-c01.json").read_text())["model"]["support"]}
    m["model"]["support"] = ranges["old"]
    (d / "old.json").write_text(json.dumps(m))
    facts = {"held-out log loss": loss, "ranges": ranges}
    decks = d / "decks.jsonl"
    if not decks.exists():
        cards, build = set_files.cards("FDN"), {k: Builder(d / f"{k}.json") for k in ("new", "old")}
        pools = [json.loads(line)["picks"] for f in sorted((bridge / "gen/c01").glob("b*/pools.jsonl")) for line in open(f)]
        random.Random(5).shuffle(pools)
        tried, pairs = 0, []
        for p in pools:
            tried += 1
            two = [full(build[k].build(p)[1], cards) for k in ("new", "old")]
            if sorted(two[0]) != sorted(two[1]):
                pairs += two
                if len(pairs) >= 2 * pools_wanted:
                    break
        (d / "pools.json").write_text(json.dumps({"pools": tried, "decks differ": len(pairs) // 2}))
        tmp = decks.with_suffix(".part")
        tmp.write_text("".join(json.dumps({"deck": x}) + "\n" for x in pairs))
        os.replace(tmp, decks)
    facts |= json.loads((d / "pools.json").read_text())
    n, res = sum(1 for _ in open(decks)), d / "results.jsonl"
    if n < 200:  # too few pools are affected to matter
        return bad, {**facts, "note": "hardly any deck changes, no games played"}
    # New and old decks alternate in the file, and a deal picks two of them at random (PlayGame::new): see draft_eval.py.
    if not (d / "arena.json").exists():
        c08 = f"net:{c.file('nets/FDN-0.safetensors')}"
        c.must([c.prog("new"), "arena", "--a", c08, "--b", c08, "--deals", deals, "--players", 2, "--threads", c.a.threads, "--seed", 9, "--quiet",
                "--once", "--results", res, *(["--resume"] if res.exists() else [])], c.env("FDN", decks), d / "arena.log")
        shutil.copy(d / "arena.log", d / "arena.json")
    won = played = 0
    for line in open(res):
        j = json.loads(line)
        if j["a_seat"] != 0 or j["scores"][0] == j["scores"][1]:
            continue
        x = j["deal"] % n
        y = (x + 1 + (j["deal"] // n) % (n - 1)) % n
        if x % 2 != y % 2:
            won += (j["scores"][0] > j["scores"][1]) == (x % 2 == 0)
            played += 1
    p = won / max(played, 1)
    ci = 1.96 * (p * (1 - p) / max(played, 1)) ** 0.5
    facts |= {"new decks win": round(p, 4), "ci95": round(ci, 4), "games": played}
    bad += [f"only {played} games"] if played < 2000 else []
    bad += [f"lower end {p - ci:.4f} is not above 0.47: go back to the old numbers as fixed limits"] if p - ci <= 0.47 else []
    return bad, facts


STEPS = {"names": names, "play": play, "rooms": rooms, "starts": starts, "shapes": shapes}


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("steps", nargs="*", metavar="STEP")
    ap.add_argument("--old", required=True)
    ap.add_argument("--new", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--threads", type=int, default=2)
    ap.add_argument("--rooms", type=int, default=50)
    ap.add_argument("--phase", default="mtg/phase.nosync")
    ap.add_argument("--data")
    a = ap.parse_args()
    if wrong := set(a.steps) - set(STEPS):
        sys.exit(f"no such step: {', '.join(wrong)} (there are {', '.join(STEPS)})")
    c = Checks(a)
    me = {b: {n: sha1(c.prog(b, n)) for n in ("mtg-play", "mtg")} for b in ("old", "new")}
    if me["old"]["mtg-play"] == me["new"]["mtg-play"]:
        sys.exit("OLD and NEW are the same program")
    f = c.out / "binaries.json"
    if f.exists() and json.loads(f.read_text()) != me:
        sys.exit(f"{c.out} holds the results of other binaries; choose another --out")
    f.write_text(json.dumps(me, indent=1))
    failed = []
    for s in a.steps or STEPS:
        kept = c.out / f"{s}.json"
        if not kept.exists():
            print(f"{s} ...", flush=True)
            bad, facts = STEPS[s](c)
            kept.with_suffix(".part").write_text(json.dumps({"pass": not bad, "wrong": bad, **facts}, indent=1))
            os.replace(kept.with_suffix(".part"), kept)
        r = json.loads(kept.read_text())
        failed += [] if r["pass"] else [s]
        print(f"{s}: {'PASS' if r['pass'] else 'FAIL'}" + "".join(f"\n    {x}" for x in r["wrong"]), flush=True)
    sys.exit(bool(failed))


if __name__ == "__main__":
    main()
