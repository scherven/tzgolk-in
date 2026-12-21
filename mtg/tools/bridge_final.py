#!/usr/bin/env python3
"""The bridge run's final evaluation (mtg/BRIDGE_RUN.md, Phase 2), as one
trainctl job on the computer that holds the run's nets (the PC).

usage: python mtg/tools/bridge_final.py --job RUN_DIR [--out DIR] [--threads N]

Pieces, each kept in OUT and skipped on a rerun (a stopped job resumes):
  ladder-*     every accepted play net (and the run's start net) vs the final
               play net, 2p arena, 400 paired deals
  bot          the final play net vs the heuristic bot, 400 deals
  search       CRN search over the final net (sims=32,k=4,end=1,same=1,cs=0.3)
               vs the final net, 100 deals: does the +9 measured on c01 hold
               on the net the next run would start from?
  phase-*      the final net vs phase:hard (plain and noeffect), heuristic
               drafts on both sides, rooms of 4 + 4 (phase baseline arm)
  pod-*        one seat vs seven heuristic seats, real 8-seat rooms:
                 joint      final drafter + final play net
                 final-hd   heuristic draft + final play net (isolates the drafter)
                 pre        pretrained pick net + start play net (gae08)
                 gae08      heuristic draft + start play net
No 17Lands data reaches any agent here (search-profile only, never leak).
summary.json and summary.md collect every number.
"""
import argparse, json, math, os, signal, subprocess, sys, time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
EXE = ".exe" if os.name == "nt" else ""
B = REPO / "mtg/data.nosync/bridge"
H = REPO / "mtg/data.nosync/human"
REL = REPO / "mtg/target.nosync/release"
RUNS = REPO / "mtg/data.nosync/runs"
SEARCH = "sims=32,k=4,end=1,same=1,cs=0.3"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--job", required=True)
    ap.add_argument("--out", default=str(B / "final"))
    ap.add_argument("--threads", type=int, default=os.cpu_count())
    ap.add_argument("--deals", type=int, default=400)
    ap.add_argument("--rooms", type=int, default=1000)
    ap.add_argument("--search-deals", type=int, default=100)
    ap.add_argument("--mtg-bin", default=str(REL / f"mtg{EXE}"))
    ap.add_argument("--play-bin", default=str(REL / f"mtg-play{EXE}"))
    ap.add_argument("--final-play", help="override the run's final play net (smoke tests)")
    ap.add_argument("--final-draft", help="override the run's final drafter (smoke tests)")
    a = ap.parse_args()
    job, out = Path(a.job), Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    (job / "ppo.pid").write_text(str(os.getpid()))
    stop = job / "STOP"
    t = str(a.threads)

    accepted, drafts = resolve_nets()
    rows = [json.loads(l) for l in open(RUNS / "bridge/decisions.jsonl")]
    end = [r for r in rows if r.get("step") == "end" and "play" in r][-1]
    stem = lambda p: Path(p.replace("\\", "/")).stem
    final_play = a.final_play or str(accepted[int(stem(end["play"])[-2:])])
    final_draft = a.final_draft or str(drafts[int(stem(end["draft"])[-2:])])
    cfg = json.loads((B / "config.json").read_text())
    play0 = cfg["play0"].replace("{repo}", str(REPO))
    draft0 = cfg["draft0"].replace("{repo}", str(REPO))
    accepted = list(accepted.values())
    decks = REPO / "mtg/data.nosync/runs/bridge/decks/current.jsonl"
    env = dict(os.environ, MTG_FORMAT="set:FDN", MTG_HUMAN_DECKS=str(decks if decks.exists() else B / "decks0.jsonl"),
               MTG_DECK_MODEL=str(B / "s-current.json"))

    pieces = []  # (name, kind, args)
    for k, n in enumerate(accepted + [Path(play0)]):
        if str(n) != final_play:
            pieces.append((f"ladder-{'c%02d' % k if k < len(accepted) else 'start'}", "arena", (f"net:{n}", f"net:{final_play}", a.deals, 9100)))
    pieces.append(("bot", "arena", (f"net:{final_play}", "bot:heuristic", a.deals, 9200)))
    pieces.append(("search", "arena", (f"search:{final_play}@{SEARCH}", f"net:{final_play}", a.search_deals, 9300)))
    for nm, ph in (("phase", "phase:hard:play=1:hdraft"), ("phase-noeffect", "phase:hard:play=1:hdraft:noeffect")):
        pieces.append((nm, "rooms", (f"net:play={final_play}*4,{ph}*4", max(1, a.rooms * 3 // 10), 9400)))
    for nm, ag in (("pod-joint", f"net:pick={final_draft}+play={final_play}"), ("pod-final-hd", f"net:play={final_play}"),
                   ("pod-pre", f"net:pick={draft0}+play={play0}"), ("pod-gae08", f"net:play={play0}")):
        pieces.append((nm, "rooms", (f"{ag}*1,heuristic*7", a.rooms, 9500)))

    def status(note, k):
        st = {"run": job.name, "iter": k, "iters": len(pieces), "updated": time.strftime("%F %T"), "note": note}
        (job / "status.json.tmp").write_text(json.dumps(st)); os.replace(job / "status.json.tmp", job / "status.json")

    def run(cmd, logf):
        with open(logf, "a") as lf:
            kw = {"creationflags": 0x00000200} if os.name == "nt" else {"start_new_session": True}
            p = subprocess.Popen([str(c) for c in cmd], stdout=lf, stderr=subprocess.STDOUT, env=env, **kw)
            while p.poll() is None:
                if stop.exists():
                    if os.name == "nt":
                        subprocess.run(["taskkill", "/F", "/T", "/PID", str(p.pid)], capture_output=True)
                    else:
                        os.killpg(p.pid, signal.SIGKILL)
                    p.wait()
                    return None
                time.sleep(2)
            return p.returncode

    for k, (name, kind, args) in enumerate(pieces):
        res = out / f"{name}.json"
        if res.exists():
            continue
        if stop.exists():
            return status("paused", k)
        status(name, k)
        if kind == "arena":
            sa, sb, deals, seed = args
            rc = run([a.play_bin, "arena", "--a", sa, "--b", sb, "--deals", deals, "--players", 2,
                      "--threads", t, "--seed", seed, "--quiet"], out / f"{name}.log")
            if rc == 0:  # the result is arena's last stdout line
                last = [l for l in open(out / f"{name}.log") if l.startswith('{"a"')][-1]
                res.write_text(last)
        else:
            agents, rooms, seed = args
            f = out / f"{name}.jsonl"
            done = lambda: sum(1 for l in open(f) if l.strip().endswith("}")) if f.exists() else 0
            rc = 0
            while rc == 0 and done() < rooms:
                n = min(rooms, done() + 100)
                rc = run([a.mtg_bin, "run", "--format", "set:FDN", "--agents", agents, "--rooms", n,
                          "--seed", seed, "--threads", t, "--out", f], out / f"{name}.log")
                status(f"{name}: rooms {done()}/{rooms}", k)
            if rc == 0:
                res.write_text(json.dumps(room_wr(f)))
        if rc is None:
            return status("paused", k)
        if rc != 0:
            return status(f"{name} failed (exit {rc}); see {name}.log", k)
    summary(out, pieces, final_play, final_draft)
    status("finished", len(pieces))


def resolve_nets():
    """Each cycle's accepted play net and candidate drafter, {cycle: path}:
    bridge/nets/ if the driver's copy is here, else the run's own net (the
    driver copied it from there; a mirror of the run has it)."""
    play, draft, pulled = {}, {}, {}
    for line in open(RUNS / "bridge/decisions.jsonl"):
        r = json.loads(line); k = r["cycle"]
        if r["step"] == "pull":
            pulled[k] = Path(r["net"]).name
        elif r["step"] == "play" and r.get("accepted"):
            mine = B / f"nets/play-accepted-c{k:02d}.safetensors"
            play[k] = mine if mine.exists() else RUNS / "bridge-play/nets" / pulled[k]
        elif r["step"] == "draft":
            mine = B / f"nets/draft-c{k:02d}.safetensors"
            draft[k] = mine if mine.exists() else RUNS / "bridge-draft/nets" / r["net"]
    for p in [*play.values(), *draft.values()]:
        if not p.exists():
            sys.exit(f"missing net {p}")
    return play, draft


def room_wr(f: Path) -> dict:
    """Game win rate of each agent label against the other labels."""
    W = {}
    for line in open(f):
        r = json.loads(line); A = r["agents"]
        for m in r["matches"]:
            for g in m["games"]:
                if g.get("winner") is None:
                    continue
                s0, s1 = g["seats"]
                if A[s0] == A[s1]:
                    continue
                for s in (s0, s1):
                    w = W.setdefault(A[s], [0, 0]); w[0] += 1; w[1] += g["winner"] == s
    return {k: {"win": w / n, "ci95": 1.96 * math.sqrt(w / n * (1 - w / n) / n), "games": n} for k, (n, w) in W.items()}


def summary(out: Path, pieces, final_play, final_draft):
    s = {"final_play": final_play, "final_draft": final_draft, "pieces": {}}
    md = ["| piece | result |", "|---|---|"]
    for name, kind, args in pieces:
        r = json.loads((out / f"{name}.json").read_text())
        s["pieces"][name] = r
        if kind == "arena":
            md.append(f"| {name} | {r['win']:.3f} ±{r['win_ci95']:.3f} ({r['games']} games) |")
        else:
            me = next(v for k, v in r.items() if k.startswith("net"))
            md.append(f"| {name} | {me['win']:.3f} ±{me['ci95']:.3f} ({me['games']} games) |")
    (out / "summary.json").write_text(json.dumps(s, indent=1))
    (out / "summary.md").write_text("\n".join(md) + "\n")


if __name__ == "__main__":
    main()
