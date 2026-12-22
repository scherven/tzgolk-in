#!/usr/bin/env python3
"""This computer's training status, for the holiday check-ins and the report
page they keep (macOS and Windows; standard library and git).

    holiday_status.py show                 # print the status and any warnings
    holiday_status.py sweep                # are the card sweep's writers and tester alive? (exit code 0: yes, 3: names what stopped)
    holiday_status.py health               # write report/health.json for the report page, print the warnings
    holiday_status.py sweep --note TEXT --writer a   # writer a says it is at work

It reads trainctl's own status (127.0.0.1), so it also reports runs on the
other computer when that one answers. It never prints the token, addresses or
paths.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
HOLIDAY = REPO / "mtg" / "data.nosync" / "holiday"
CONFIG = Path(os.environ.get("TRAINCTL_CONFIG") or Path.home() / ".trainctl.json")
WINDOWS = os.name == "nt"
NEW_RUN_H = 72  # finished runs older than this are left out


def sh(*cmd, cwd=None, check=False, timeout=120) -> str:
    env = dict(os.environ, GIT_TERMINAL_PROMPT="0")
    kw = {"creationflags": 0x08000000} if WINDOWS else {}
    r = subprocess.run([str(c) for c in cmd], cwd=cwd, env=env, capture_output=True, text=True,
                       encoding="utf-8", errors="replace", timeout=timeout, **kw)
    if check and r.returncode:
        raise RuntimeError(f"{cmd[0]} {cmd[1] if len(cmd) > 1 else ''}: {(r.stderr or r.stdout).strip()[-300:]}")
    return r.stdout.strip()


def now() -> str:
    return time.strftime("%Y-%m-%d %H:%M")


# ---------------------------------------------------------------- collect

def cluster(cfg: dict):
    req = urllib.request.Request(f"http://127.0.0.1:{cfg['port']}/api/cluster", headers={"X-Token": cfg["token"]})
    with urllib.request.urlopen(req, timeout=40) as r:
        return json.loads(r.read())


def run_line(r: dict) -> dict:
    return {k: r.get(k) for k in ("run", "running", "stopping", "iter", "iters", "updated", "sec_per_iter",
                                  "eta_s", "since_update_s", "pct")}


def machine_runs(m: dict) -> dict:
    if "error" in m:
        # The message can hold an address: say only that it didn't answer.
        return {"answers": False}
    mine = [run_line(r) for r in m["runs"] if r.get("owner") == m["name"]]
    keep = [r for r in mine if r["running"] or (r["since_update_s"] or 1e9) < NEW_RUN_H * 3600]
    keep.sort(key=lambda r: (not r["running"], r["since_update_s"] or 0))
    return {"answers": True, "load": m.get("load"), "threads": m.get("threads"), "runs": keep[:12],
            "code": {k: v["head"][:8] for k, v in (m.get("code") or {}).items()}}


def tail(path: Path, size: int) -> str:
    try:
        with open(path, "rb") as f:
            f.seek(max(0, path.stat().st_size - size))
            return f.read().decode("utf-8", "replace")
    except OSError:
        return ""


def claude_state() -> dict:
    """Is the Claude app open and signed in? (macOS: from the app's own log.)"""
    if WINDOWS:
        return {"app_open": "claude.exe" in sh("tasklist", "/FI", "IMAGENAME eq claude.exe").lower()}
    out = {"app_open": bool(sh("pgrep", "-ax", "Claude"))}  # -a: also when it is our own ancestor
    text = tail(Path.home() / "Library/Logs/Claude/main.log", 8_000_000)
    bad = [m.start() for m in re.finditer(r"session_stale_relogin", text)]
    good = [m.start() for m in re.finditer(r"clearing latched session_stale_relogin|dropped the stored session_stale", text)]
    out["signed_in"] = not bad or (bool(good) and good[-1] >= bad[-1] - 2000)
    return out


def collect() -> dict:
    cfg = json.loads(CONFIG.read_text())
    s = {"name": cfg["name"], "time": now(), "epoch": time.time()}
    s["disk_free_gb"] = round(shutil.disk_usage(REPO).free / 1e9)
    if sys.platform == "darwin":
        m = re.search(r"total = ([\d.]+)M\s+used = ([\d.]+)M", sh("sysctl", "-n", "vm.swapusage"))
        if m:
            s["swap_gb"] = [round(float(m[2]) / 1024, 1), round(float(m[1]) / 1024, 1)]
        b = re.search(r"sec = (\d+)", sh("sysctl", "-n", "kern.boottime"))
        s["up_since"] = time.strftime("%Y-%m-%d %H:%M", time.localtime(int(b[1]))) if b else None
    s["claude"] = claude_state()
    try:
        for wait in (0, 10, 30):  # one missed answer says little
            time.sleep(wait)
            got = cluster(cfg)
            if not any("error" in m for m in got):
                break
        s["machines"] = {m["name"]: machine_runs(m) for m in got}
    except Exception as e:
        s["machines"] = {}
        s["trainctl_error"] = type(e).__name__
    log = HOLIDAY / "LOG.md"
    if log.exists():
        s["last_checkin"] = time.strftime("%Y-%m-%d %H:%M", time.localtime(log.stat().st_mtime))
    if (REPO / "mtg/phase-wt.nosync/sweep").exists():
        alive, why = sweep_alive()
        s["sweep"] = {"alive": alive, "why": why}
    return s


# ---------------------------------------------------------------- card sweep

QUIET_H = 3  # a writer without a sign of work for this long has stopped


def writer_sign(w: str) -> tuple:
    """(epoch, what) of the last thing writer w did itself. What the tester writes doesn't count: it goes on alone."""
    d, wt = REPO / "mtg/data.nosync/sweep", REPO / f"mtg/phase-wt.nosync/cards-{w}"
    signs = [(0, "no sign of it at all")]
    t = sh("git", "log", "-1", "--format=%ct", f"tzgolk/cards-{w}", "--", cwd=REPO / "mtg/phase.nosync")
    if t.isdigit():
        signs.append((int(t), "commit"))
    for f in [*d.glob(f"inbox/{w}-*.json"), *d.glob(f"reports/{w}-*.json")]:
        try:
            signs.append((json.loads(f.read_text())["at"], "hand-over"))
        except (OSError, ValueError, KeyError):
            pass
    for f, what in ((d / f"writer-{w}.md", "its note"), (HOLIDAY / f"sweep-{w}.json", "says it is at work")):
        if f.exists():
            signs.append((f.stat().st_mtime, what))
    if wt.exists():  # source being edited now, not committed yet
        for l in sh("git", "status", "--porcelain", cwd=wt).splitlines():
            if (wt / l[3:]).exists():
                signs.append(((wt / l[3:]).stat().st_mtime, "edited source"))
    return max(signs)


def sweep_alive() -> tuple:
    """(alive, why): two writers and the tester (mtg/SWEEP_PLAN.md), and the night queue while the tester waits for it."""
    import trainctl
    runs, ok, bad = REPO / "mtg/data.nosync/runs", [], []

    def note(run):
        try:
            return json.loads((runs / run / "status.json").read_text())["note"]
        except (OSError, ValueError, KeyError):
            return "no status"

    for w in "ab":
        f = REPO / f"mtg/data.nosync/sweep/writer-{w}.md"
        if f.exists() and f.read_text(errors="replace").startswith("FINISHED"):
            ok.append(f"writer {w} has finished its sets")
            continue
        t, what = writer_sign(w)
        h = (time.time() - t) / 3600
        (ok if h < QUIET_H else bad).append(f"writer {w}: " + (f"last sign {h:.1f} h ago ({what})" if t else what))
    (ok if trainctl.running(runs / "cards") else bad).append(f"tester: {note('cards')}")
    q = runs / "night/queue/cpu"
    waiting = sorted(p.stem for g in ("*cardfix*.json", "*shelved*.json") for p in q.glob(g) if not p.with_suffix(".done").exists())
    if waiting:
        (ok if trainctl.running(runs / "night") else bad).append(f"night queue: {', '.join(waiting)} unfinished, {note('night')}")
    return not bad, "; ".join(bad or ok)


# ---------------------------------------------------------------- draw

def warnings(s: dict) -> list:
    w = []
    if s.get("trainctl_error"):
        w.append(f"The training server on {s['name']} doesn't answer.")
    for n, m in s.get("machines", {}).items():
        if not m["answers"]:
            w.append(f"{s['name']} can't reach the training server on {n}.")
            continue
        for r in m["runs"]:
            if r["running"] and (r["since_update_s"] or 0) > max(5400, 4 * (r["sec_per_iter"] or 0)):
                w.append(f"{r['run']} on {n} says it is running but has not reported for {(r['since_update_s']) // 3600} h.")
    if s["disk_free_gb"] < 50:
        w.append(f"{s['name']} has only {s['disk_free_gb']} GB of disk left.")
    if "stuck" in s.get("sweep", {}).get("why", ""):
        w.append("The card sweep is stuck: the Mac's memory is too full to compile. Restarting it helps.")
    if not s["claude"].get("app_open"):
        w.append(f"The Claude app is not open on {s['name']}.")
    if s["claude"].get("signed_in") is False:
        w.append(f"Claude on {s['name']} needs someone to sign in again.")
    return w


def draw(all_: list) -> str:
    o = ["# Training status", ""]
    ws = [w for s in all_ for w in warnings(s)]
    o += (["**Needs attention**", ""] + [f"- {w}" for w in dict.fromkeys(ws)] if ws else ["No warnings."]) + [""]
    o += ["| Computer | Last heard from | Disk free | Claude app |", "|---|---|---|---|"]
    for s in all_:
        c = s["claude"]
        app = ("open" if c.get("app_open") else "closed") + (", signed out" if c.get("signed_in") is False else "")
        o.append(f"| {s['name']} | {s['time']} | {s['disk_free_gb']} GB | {app} |")
    # Each machine's runs, from the newest report that could see it.
    seen = {}
    for s in sorted(all_, key=lambda s: s["epoch"]):
        for n, m in s.get("machines", {}).items():
            if m["answers"]:
                seen[n] = (s["time"], m)
    for n, (t, m) in sorted(seen.items()):
        o += ["", f"## Runs on {n}", "", f"As of {t}.", ""]
        if not m["runs"]:
            o.append(f"Nothing in the last {NEW_RUN_H} hours.")
            continue
        o += ["| Run | State | Progress | Last update |", "|---|---|---|---|"]
        for r in m["runs"]:
            of = f" of {r['iters']}" if r["iters"] else ""
            state = "stopping" if r["running"] and r["stopping"] else "running" if r["running"] else "stopped"
            o.append(f"| {r['run']} | {state} | {r['iter']}{of} | {r['updated'] or ''} |")
    o += [""]
    for s in all_:
        if s.get("last_checkin"):
            o.append(f"Last Claude check-in: {s['last_checkin']} ([log](LOG.md)).")
        if s.get("sweep"):
            w = s["sweep"]
            o.append(f"\nCard sweep: {'at work' if w['alive'] else 'stopped'}, {w['why']}.")
    return "\n".join(o) + "\n"


def health_rows(s: dict) -> list:
    """One row per computer, for the report page the check-ins keep."""
    rows = []
    for n, m in s["machines"].items():
        going = [r for r in m.get("runs", []) if r["running"]]
        rows.append({"computer": n, "checked": s["time"], "answers": "yes" if m["answers"] else "no",
                     "running": ", ".join(r["run"] for r in going) or "nothing",
                     "progress": ", ".join(f"{r['iter']} of {r['iters']}" if r["iters"] else str(r["iter"]) for r in going) or "none",
                     "disk_free_gb": s["disk_free_gb"] if n == s["name"] else None})
    return rows


def health():
    s = collect()
    rows = health_rows(s)
    out = HOLIDAY / "report" / "health.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(rows, indent=1))
    print(out)
    for w in warnings(s):
        print("warning:", w)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    for c in ("show", "health"):
        sub.add_parser(c)
    p = sub.add_parser("sweep")
    p.add_argument("--note")
    p.add_argument("--writer", choices=("a", "b"))
    a = ap.parse_args()
    if a.cmd == "show":
        s = collect()
        print(json.dumps(s, indent=1))
        print(draw([s]))
    elif a.cmd == "sweep":
        if bool(a.note) != bool(a.writer):
            ap.error("--note and --writer go together")
        if a.note:
            HOLIDAY.mkdir(parents=True, exist_ok=True)
            (HOLIDAY / f"sweep-{a.writer}.json").write_text(json.dumps({"updated": now(), "note": a.note}))
        alive, why = sweep_alive()
        print("alive:" if alive else "stopped:", why)
        sys.exit(0 if alive else 3)
    else:
        health()


if __name__ == "__main__":
    main()
