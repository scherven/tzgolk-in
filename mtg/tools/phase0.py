#!/usr/bin/env python3
"""Phase 0 tests for the next bridge run (mtg/NEXT_BRIDGE_IDEAS.md), as one
resumable trainctl job on the Mac.

usage: python mtg/tools/phase0.py --job RUN_DIR [--out DIR] [--threads N]
       [--set DSK --play-net NET --draft-net NET --state STATE.pt --decks DECKS.jsonl --scorer S.json]

Nets, decks and scorer default to the FDN bridge run's; another set needs its
own. OUT defaults to bridge/phase0, for another set to bridge-SET/phase0.

Pieces, each kept in OUT and skipped on a rerun (a stopped job resumes):
  dep-*        idea 2: search-guided self-play with the final play state
               (sims 32, CRN, a quarter of decisions searched), then
               departures.py: where search overrules the net
  self-*       idea 4: the final drafter in contested pods. joint = final
               drafter + final play net; hd = heuristic draft + the same play
               net; heuristic = the heuristic bot.
                 self-j4h4, self-j7h1         joint vs heuristic, 4 and 7 copies
                 self-j1d7, self-j4d4, self-j7d1   joint vs hd (drafting alone)
  ablate       idea 3: card-swap pilot (ablate.py): 200 decks x 5 cards
               swapped for a basic, 4 opponents x 10 deals, paired
  sims-*       idea 1: CRN search over the final net vs the final net at 16,
               64 and 128 sims (32 is in bridge/final/search.json), same deals
No 17Lands data reaches any agent (decks: the final drafter's).
"""
import argparse, json, os, shutil, signal, subprocess, sys, time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import set_files  # noqa: E402
from bridge_final import room_wr  # noqa: E402

REPO = Path(__file__).resolve().parents[2]
D = REPO / "mtg/data.nosync"
FDN = {"play_net": D / "runs/bridge-play/nets/i01960.safetensors", "draft_net": D / "runs/bridge-draft/nets/i03080.safetensors",
       "state": D / "runs/bridge-play/state.pt", "decks": D / "runs/bridge/decks/current.jsonl", "scorer": D / "bridge/s-current.json"}
SEARCH = "k=4,end=1,same=1,cs=0.3"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--job", required=True)
    ap.add_argument("--out", default=None)
    ap.add_argument("--set", default="FDN", help="set code, or a format as MTG_FORMAT writes it")
    for k in FDN:
        ap.add_argument(f"--{k.replace('_', '-')}", default=None)
    ap.add_argument("--threads", type=int, default=8)
    ap.add_argument("--rooms", type=int, default=1000)
    ap.add_argument("--dep-games", type=int, default=600)
    ap.add_argument("--sims-deals", type=int, default=100)
    ap.add_argument("--ablate-decks", type=int, default=200)
    ap.add_argument("--mtg-bin", default=str(D / "heur-lab/bin/mtg8"))
    ap.add_argument("--play-bin", default=str(D / "heur-lab/bin/mtg-play7"))
    a = ap.parse_args()
    set_files.fill(ap, a, FDN)
    fmt, FINAL_PLAY, STATE = set_files.fmt(a.set), a.play_net, a.state
    job, out = Path(a.job), Path(a.out or set_files.bridge_dir(a.set) / "phase0")
    out.mkdir(parents=True, exist_ok=True)
    set_files.same_set(out, a.set)
    (out / "meta.json").write_text(json.dumps({"format": fmt}))
    (job / "ppo.pid").write_text(str(os.getpid()))
    stop = job / "STOP"
    t = str(a.threads)
    env = dict(os.environ, MTG_FORMAT=fmt, MTG_HUMAN_DECKS=a.decks)
    env.pop("MTG_DECK_MODEL", None); env.pop("MTG_HUMAN_POOLS", None)

    joint, hd = f"net:pick={a.draft_net}+play={FINAL_PLAY}", f"net:play={FINAL_PLAY}"
    pieces = [("dep-collect", None), ("dep-analyse", None)]
    for nm, ag in (("self-j4h4", f"{joint}*4,heuristic*4"), ("self-j7h1", f"{joint}*7,heuristic*1"),
                   ("self-j1d7", f"{joint}*1,{hd}*7"), ("self-j4d4", f"{joint}*4,{hd}*4"), ("self-j7d1", f"{joint}*7,{hd}*1")):
        pieces.append((nm, ("rooms", ag)))
    pieces.append(("ablate", None))
    for s in (16, 64, 128):
        pieces.append((f"sims-{s}", ("arena", f"search:{FINAL_PLAY}@sims={s},{SEARCH}")))

    def status(note, k):
        st = {"run": job.name, "iter": k, "iters": len(pieces), "updated": time.strftime("%F %T"), "note": note}
        (job / "status.json.tmp").write_text(json.dumps(st)); os.replace(job / "status.json.tmp", job / "status.json")

    def run(cmd, logf):
        with open(logf, "a") as lf:
            p = subprocess.Popen([str(c) for c in cmd], stdout=lf, stderr=subprocess.STDOUT, env=env, start_new_session=True)
            while p.poll() is None:
                if stop.exists():
                    os.killpg(p.pid, signal.SIGKILL); p.wait()
                    return None
                time.sleep(2)
            return p.returncode

    dep = out / "dep"
    for k, (name, what) in enumerate(pieces):
        res = out / f"{name}.json"
        if res.exists():
            continue
        if stop.exists():
            return status("paused", k)
        status(name, k)
        rc = 0
        if name == "dep-collect":
            # The net exported from the state departures.py loads, so the
            # trainer-side net and the collecting net agree (parity).
            net = dep / "net.safetensors"
            dep.mkdir(parents=True, exist_ok=True)
            if not net.exists():
                rc = run([sys.executable, "-c", "import sys,torch; sys.path.insert(0,'selfplay/train'); import expert; "
                          "from model import export; import json; "
                          f"spec=json.loads(expert.run_bin([{a.play_bin!r},'spec'])); expert.ENT_ROWS=expert.entity_table({a.play_bin!r},'{dep}/entities.f32',spec); "
                          f"st=torch.load({str(STATE)!r},weights_only=False,map_location='cpu'); "
                          f"export(expert.build(spec,st,'cpu'),__import__('pathlib').Path('{net}.tmp'),'phase0',st['iter'])"], out / f"{name}.log")
                if rc == 0:
                    os.replace(f"{net}.tmp", net)
            chunk = 50
            for c in range(a.dep_games // chunk):
                d = dep / f"c{c:02d}"
                if rc != 0 or (d / "done").exists():
                    continue
                shutil.rmtree(d, ignore_errors=True)
                status(f"dep-collect {c + 1}/{a.dep_games // chunk}", k)
                rc = run([a.play_bin, "collect", "--net", net, "--out", d, "--games", chunk, "--players", 2, "--threads", t,
                          "--seed", 700_000 + c, "--search", f"sims=32,{SEARCH},frac=0.25,play=net"], out / f"{name}.log")
                if rc == 0:
                    (d / "done").write_text("")
            if rc == 0:
                res.write_text(json.dumps({"chunks": a.dep_games // chunk, "games": a.dep_games}))
        elif name == "dep-analyse":
            rc = run([sys.executable, REPO / "mtg/tools/departures.py", "--data", dep, "--state", STATE, "--bin", a.play_bin, "--out", out],
                     out / f"{name}.log")
            if rc == 0:
                res.write_text(json.dumps({"report": str(out / "departures.md")}))
        elif name == "ablate":
            rc = run([sys.executable, REPO / "mtg/tools/ablate.py", "--out", out / "ablate", "--decks", a.ablate_decks,
                      "--workers", max(1, a.threads // 2), "--threads", 2, "--stop", stop,
                      "--set", a.set, "--net", a.play_net, "--pool", a.decks, "--scorer", a.scorer,
                      "--play-bin", a.play_bin], out / f"{name}.log")
            if rc == 3:
                rc = None  # stopped: resumes from ablate/games.jsonl
            if rc == 0:
                res.write_text((out / "ablate/ablate.json").read_text())
        elif what[0] == "rooms":
            f = out / f"{name}.jsonl"
            done = lambda: sum(1 for l in open(f) if l.strip().endswith("}")) if f.exists() else 0
            while rc == 0 and done() < a.rooms:
                n = min(a.rooms, done() + 100)
                rc = run([a.mtg_bin, "run", "--format", fmt, "--agents", what[1], "--rooms", n,
                          "--seed", 9600, "--threads", t, "--out", f], out / f"{name}.log")
                status(f"{name}: rooms {done()}/{a.rooms}", k)
            if rc == 0:
                res.write_text(json.dumps(room_wr(f)))
        else:
            rc = run([a.play_bin, "arena", "--a", what[1], "--b", f"net:{FINAL_PLAY}", "--deals", a.sims_deals, "--players", 2,
                      "--threads", t, "--seed", 9300, "--quiet"], out / f"{name}.log")
            if rc == 0:
                res.write_text([l for l in open(out / f"{name}.log") if l.startswith('{"a"')][-1])
        if rc is None:
            return status("paused", k)
        if rc != 0:
            return status(f"{name} failed (exit {rc}); see {name}.log", k)
    status("finished", len(pieces))


if __name__ == "__main__":
    main()
