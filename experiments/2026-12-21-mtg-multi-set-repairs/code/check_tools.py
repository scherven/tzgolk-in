#!/usr/bin/env python3.12
"""Record 2026-12-21-mtg-multi-set-repairs, rule 6 (and the tool half of rule 5's "no 17Lands file needed").
Runs the tools with stand-in binaries (fake_bin.py) that write down their command line and MTG_* variables:
  FDN      the old tools (commit c5bbd6c) and the new ones must give the same commands and environment
  DSK      no command or variable may name an FDN file, and what is missing must stop the tool with a message
Both trees are copies in a temp folder whose binary folders hold only the stand-in, so no real binary can be
reached (the first version ran the real tree, and phase0's ablate step played 320 real games on 2026-12-21 at
22:08 before it was stopped). torch is a stub, and a call to the trainctl server is an error.
usage: check_tools.py [--keep]"""
import json, os, pathlib, re, shutil, subprocess, sys, tempfile, textwrap
W = pathlib.Path(__file__).resolve().parent
REAL, BEFORE = pathlib.Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in"), "c5bbd6c"
CARDS = pathlib.Path(os.environ.get("DSK_CARDS", REAL / "mtg/data.nosync/human/dsk-cards.json"))
T = pathlib.Path(tempfile.mkdtemp(prefix="tools-")).resolve()
NEW, OLD = T / "new", T / "old"
D = NEW / "mtg/data.nosync"

def make(tree, commit):
    """The tools as they were at `commit` (None: as they are now), over links to the data files they read."""
    for d in ("mtg/tools", "mtg/train", "selfplay/train", "selfplay/tools"):
        (tree / d).mkdir(parents=True)
        names = subprocess.run(["git", "-C", REAL, "ls-tree", "--name-only", f"{commit}:{d}"], capture_output=True, text=True).stdout.split() if commit \
            else [p.name for p in (REAL / d).glob("*.py")]
        for n in names:
            if n.endswith(".py"):
                (tree / d / n).write_bytes(subprocess.run(["git", "-C", REAL, "show", f"{commit}:{d}/{n}"], capture_output=True).stdout if commit
                                           else (REAL / d / n).read_bytes())
    data, real = tree / "mtg/data.nosync", REAL / "mtg/data.nosync"
    for f in ["bridge/s0.json", "bridge/s-current.json", "bridge/decks0.jsonl", "runs/bridge/decks/current.jsonl", "pretrain/fdn-pick/net.safetensors",
              *[f"runs/{r}/{f}" for r in ("bridge-play", "bridge-draft") for f in ("env.json", "spec.json")],
              *[f"human/{p.name}" for p in (real / "human").glob("fdn-*")]]:
        if (real / f).exists():
            (data / f).parent.mkdir(parents=True, exist_ok=True)
            os.symlink(real / f, data / f)
    for f in ("heur-lab/bin/mtg8", "heur-lab/bin/mtg-play7"):
        (data / f).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(W / "fake_bin.py", data / f)

make(OLD, BEFORE); make(NEW, None)
for b in ("mtg-draft", "mtg-play", "mtg"):
    shutil.copy(W / "fake_bin.py", T / b)
for f in T.rglob("*"):  # nothing that can be run, but the stand-in
    if f.is_file() and os.access(f, os.X_OK) and f.suffix != ".py":
        assert f.read_bytes() == (W / "fake_bin.py").read_bytes(), f"a real program in the test folder: {f}"
NETS = {"play": D / "runs/bridge-play/nets/i01960.safetensors", "draft": D / "runs/bridge-draft/nets/i03080.safetensors"}
DECK = {"FDN": ["Aegis Turtle"] * 23 + ["Island"] * 17, "DSK": ["Fear of Lost Teeth"] * 23 + ["Swamp"] * 17}
bad = []

def run(tree, tool, args, set_="FDN", env=None, code=None):
    log = T / "log.jsonl"; log.unlink(missing_ok=True)
    e = {k: v for k, v in os.environ.items() if not k.startswith("MTG_")}
    e |= {"PYTHONPATH": str(W / "fake"), "FAKE_LOG": str(log), "FAKE_DECK": json.dumps(DECK[set_]), "PYTHONDONTWRITEBYTECODE": "1", **(env or {})}
    cmd = [sys.executable, "-c", code, *map(str, args)] if code else [sys.executable, str(tree / "mtg/tools" / tool), *map(str, args)]
    r = subprocess.run(cmd, env=e, capture_output=True, text=True, cwd=T, timeout=300)
    text = log.read_text() if log.exists() else ""
    return r, text.replace(str(OLD), "REPO").replace(str(NEW), "REPO")

def same(name, tool, args, **kw):
    """Old and new tool, each into its own copy of the same output folder."""
    got = []
    for tree in (OLD, NEW):
        out = T / "out"; shutil.rmtree(out, ignore_errors=True)
        r, text = run(tree, tool, [str(a).replace("OUT", str(out)) for a in args], **kw)
        got.append((r.returncode, text, r.stderr[-600:]))
    ok = got[0][:2] == got[1][:2] and got[0][0] == 0 and got[0][1]
    print(f"{'same' if ok else 'DIFFERENT'}  {name}: {got[0][1].count(chr(10))} commands")
    if not ok:
        bad.append(name); print("  old", got[0], "\n  new", got[1])

def dsk(name, tool, args, want=None, **kw):
    out = T / "out"; shutil.rmtree(out, ignore_errors=True)
    r, text = run(NEW, tool, [str(a).replace("OUT", str(out)) for a in args], set_="DSK", **kw)
    msg = (r.stderr + r.stdout).strip().splitlines()[-1:] or [""]
    if want:
        ok = r.returncode != 0 and want in r.stderr + r.stdout and not text
    else:
        ok = r.returncode == 0 and text and not re.search(r"fdn|bridge/s-|runs/bridge/", text, re.I) and '"MTG_FORMAT": "set:DSK"' in text
    print(f"{'right' if ok else 'WRONG'}  DSK {name}: {msg[0][:170] if want else str(text.count(chr(10))) + ' commands'}")
    if not ok:
        bad.append("DSK " + name); print(r.stderr[-900:], text[:1500])

bins = ["--draft-bin", T / "mtg-draft", "--play-bin", T / "mtg-play"]
gen = ["OUT", NETS["play"], "--batches", 4, "--deals", 2, "--threads", 1, "--games-per-deck", 2, *bins]
ev = ["OUT", f"net:{NETS['draft']}", NETS["play"], "--draft-deals", 2, "--play-deals", 60, "--threads", 1, *bins]
S = {"MTG_DECK_MODEL": str(D / "bridge/s-current.json")}
same("scorer_gen, default drafters", "scorer_gen.py", gen)
same("scorer_gen, drafters and scorer given", "scorer_gen.py", gen + ["--drafters", "bot:heuristic|random"], env=S)
same("draft_eval, default base", "draft_eval.py", ev)
same("draft_eval, base and scorer given", "draft_eval.py", ev + ["--base", "bot:heuristic"], env=S)
same("draft_eval, scorer set to nothing", "draft_eval.py", ev, env={"MTG_DECK_MODEL": ""})

# The bridge driver: its steps with run() written down instead of run.
BRIDGE = textwrap.dedent("""
    import json, os, pathlib, sys
    tree, out, set_, cfgset = sys.argv[1:5]
    sys.path.insert(0, tree + "/mtg/tools")
    sys.argv = ["bridge.py"]
    import bridge
    out = pathlib.Path(out); (out / "job").mkdir(parents=True)
    D = tree + "/mtg/data.nosync/"
    cfg = {"dir": str(out / "dir"), "runs": D + "runs", "peer": "pc", "play_run": "bridge-play", "draft_run": "bridge-draft", "s0": os.environ.get("S0", D + "bridge/s0.json"),
           "play0": D + "runs/bridge-play/nets/i00000.safetensors", "draft0": D + "pretrain/fdn-pick/net.safetensors", "decks0": D + "bridge/decks0.jsonl",
           "label_batches": 8, "draft_iters": 400, "gate_play_deals": 100, "ladder_deals": 5, "threads": 2, "end": "2026-12-22T06:00:00"}
    if cfgset: cfg["set"] = cfgset
    if set_: cfg["set"] = set_
    b = bridge.Bridge(cfg, out / "job")
    log = open(os.environ["FAKE_LOG"], "a")
    def rec(cmd, env=None, capture=False, log_=None, **k):
        env = env or os.environ
        cmd = [str(x) for x in cmd]
        i = cmd.index("--set") if "--set" in cmd else None
        named = cmd[i + 1] if i else None
        if i: del cmd[i:i + 2]          # the only wanted difference: the driver now names the set to the tools
        log.write(json.dumps({"cmd": cmd, "env": {k: v for k, v in sorted(env.items()) if k.startswith("MTG_")}}) + "\\n")
        assert named in (None, b.set)
        if "draft_eval.py" in " ".join(cmd):
            p = pathlib.Path(cmd[2]); p.mkdir(parents=True, exist_ok=True)
            (p / "result.json").write_text(json.dumps({"arm_win": .5, "ci95": .01, "predicted_margin": 0.0}))
        if "scorer_fit.py" in " ".join(cmd): raise KeyError("fit")
        return json.dumps({"win": .5, "win_ci95": .03})
    def server(*a, **k): raise RuntimeError("the check must not call the trainctl server")
    b.run, b.api, b.run_status = rec, server, server
    (b.dir / "nets").mkdir(exist_ok=True)
    for n in ("play-c00", "draft-c00"): (b.dir / "nets" / (n + ".safetensors")).write_text("")
    b.step_play(0); b.step_labels(0); b.step_gate(0)
    (b.dir / "gen/c00").mkdir(parents=True)
    try: b.step_refit(0)
    except KeyError: pass
    log.close()
""")
def bridge(tree, set_="", cfgset="", **env):
    out = T / "bout"; shutil.rmtree(out, ignore_errors=True)
    return run(tree, None, [tree, out, set_, cfgset], code=BRIDGE, env={k: str(v) for k, v in env.items()})
a, b, c = bridge(OLD), bridge(NEW), bridge(NEW, cfgset="FDN")
ok = a[0].returncode == 0 and a[1] and a[1] == b[1] == c[1]
print(f"{'same' if ok else 'DIFFERENT'}  bridge: {a[1].count(chr(10))} commands")
if not ok: bad.append("bridge"); print(a[0].stderr[-1500:], b[0].stderr[-1500:], a[1][:1500], b[1][:1500], sep="\n---\n")
dsk("scorer_gen without the set's card file", "scorer_gen.py", gen + ["--set", "DSK"], want="is missing. Make it with")
os.symlink(CARDS, D / "human/dsk-cards.json")
for what, kw, want in (("bridge with FDN's scorer", {"set_": "DSK"}, "a deck model for another set?"), ):
    r, text = bridge(NEW, **kw); ok = r.returncode != 0 and want in r.stderr
    print(f"{'right' if ok else 'WRONG'}  DSK {what}: {(r.stderr.strip().splitlines() or [''])[-1][:170]}")
    if not ok: bad.append(what); print(r.stderr[-800:])
if True:
    names = [n for n, v in json.loads((D / "human/dsk-cards.json").read_text()).items() if not v["basic"]]
    s0 = T / "s0-dsk.json"; s0.write_text(json.dumps({"model": {"weights": {n: 0.0 for n in names}}}))
    r, text = bridge(NEW, set_="DSK", S0=s0); ok = r.returncode != 0 and "is a run on set:FDN, not set:DSK" in r.stderr
    print(f"{'right' if ok else 'WRONG'}  DSK bridge with FDN's runs: {(r.stderr.strip().splitlines() or [''])[-1][:170]}")
    if not ok: bad.append("bridge runs"); print(r.stderr[-800:])

# phase0: the steps before the rooms count as done.
def phase0(tree, extra=(), skip=("dep-collect", "dep-analyse", "self-j4h4", "self-j7h1", "self-j1d7", "self-j4d4", "self-j7d1"), **kw):
    out = T / "out"; shutil.rmtree(out, ignore_errors=True); out.mkdir(); job = T / "job"; shutil.rmtree(job, ignore_errors=True); job.mkdir()
    for s in skip: (out / f"{s}.json").write_text("{}")
    r, text = run(tree, "phase0.py", ["--job", job, "--out", out, "--threads", 1, "--rooms", 100, "--sims-deals", 2, "--ablate-decks", 2, *extra], **kw)
    lines = [json.loads(x) for x in text.splitlines()]
    for x in lines:  # ablate's deck files have random names
        x["env"]["MTG_HUMAN_DECKS"] = re.sub(r".*/tmp\w+/d.jsonl", "TMP", x["env"].get("MTG_HUMAN_DECKS", ""))
        x["cmd"] = [re.sub(r".*/tmp\w+/r.jsonl", "TMP", y) for y in x["cmd"]]
    return r, "\n".join(sorted(json.dumps(x) for x in lines))
a, b = phase0(OLD), phase0(NEW)
ok = a[1] and a[1] == b[1]
print(f"{'same' if ok else 'DIFFERENT'}  phase0 with ablate: {a[1].count(chr(10)) + 1} commands")
if not ok: bad.append("phase0"); print(a[0].stderr[-800:], b[0].stderr[-800:], a[1][:900], b[1][:900], sep="\n---\n")
a, b = (phase0(t, skip=("dep-collect", "dep-analyse")) for t in (OLD, NEW))
ok = a[1] and a[1] == b[1]; print(f"{'same' if ok else 'DIFFERENT'}  phase0's rooms: {a[1][:140]}")
if not ok: bad.append("phase0 rooms"); print(a[0].stderr[-800:], b[0].stderr[-800:], a[1][:900], b[1][:900], sep="\n---\n")

dsk("scorer_gen without drafters", "scorer_gen.py", gen + ["--set", "DSK"], want="give --drafters")
if True:
    dsk("scorer_gen", "scorer_gen.py", gen[:1] + ["/nets/dsk-play.safetensors"] + gen[2:] + ["--set", "DSK", "--drafters", "bot:heuristic|random"])
    dsk("scorer_gen with FDN's scorer", "scorer_gen.py", gen + ["--set", "DSK", "--drafters", "bot:heuristic|random"], want="a deck model for another set?", env=S)
    dsk("draft_eval", "draft_eval.py", ["OUT", "net:/nets/dsk-draft.safetensors", "/nets/dsk-play.safetensors"] + ev[3:] + ["--set", "set:dsk"])
    r, t = phase0(NEW, ["--set", "DSK"]); ok = r.returncode != 0 and "needs --play-net, --draft-net, --state, --decks, --scorer" in r.stderr and not t
    print(f"{'right' if ok else 'WRONG'}  DSK phase0 without nets: {r.stderr.strip().splitlines()[-1][:170]}")
    if not ok: bad.append("phase0 DSK")
    decks = T / "dsk-decks.jsonl"; decks.write_text("".join(json.dumps({"deck": DECK["DSK"]}) + "\n" for _ in range(8)))
    r, t = phase0(NEW, ["--set", "DSK", "--play-net", "/nets/dsk-play.safetensors", "--draft-net", "/nets/dsk-draft.safetensors", "--state", "/nets/s.pt", "--decks", decks, "--scorer", s0], set_="DSK")
    ok = r.returncode == 0 and t and not re.search(r"fdn|runs/bridge", t, re.I)
    print(f"{'right' if ok else 'WRONG'}  DSK phase0: {t.count(chr(10)) + 1} commands")
    if not ok: bad.append("phase0 DSK full"); print(r.stderr[-900:], t[:900])
if "--keep" not in sys.argv: shutil.rmtree(T)
print("ALL RIGHT" if not bad else f"NOT RIGHT: {bad}"); sys.exit(bool(bad))
