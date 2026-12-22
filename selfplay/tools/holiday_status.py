#!/usr/bin/env python3
"""Post this computer's training status to a private GitHub repository, once an
hour, without Claude (macOS and Windows; standard library, git and gh's login).

    holiday_status.py show                 # print the status, post nothing
    holiday_status.py post                 # write it to the repository and push
    holiday_status.py install REPO_URL     # clone, then run `post` every hour
    holiday_status.py uninstall
    holiday_status.py sweep                # is the card sweep alive? (exit code 0: yes, 3: no)
    holiday_status.py health               # write report/health.json for the report page
    holiday_status.py sweep --note TEXT    # the sweep agent says it is at work

Each computer writes only its own NAME.json; README.md is drawn again from all
of them on every post, so two computers never conflict: a refused push fetches,
resets to the remote and writes again. The README is what a phone shows when
the repository is opened. If a computer goes quiet, its "last heard from" time
stops moving while the other's goes on.

It reads trainctl's own status (127.0.0.1), so it also reports runs on the
other computer when that one answers. It never writes the token, addresses or
paths. The repository must be private: `install` and `post` refuse one that
isn't.

LOG.md in mtg/data.nosync/holiday (written by the check-ins) is copied along.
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
CLONE = HOLIDAY / "status-repo"
CONFIG = Path(os.environ.get("TRAINCTL_CONFIG") or Path.home() / ".trainctl.json")
LABEL = "com.selfplay.holiday-status"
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
        try:
            s["sweep"]["note"] = json.loads((HOLIDAY / "sweep.json").read_text())["note"]
        except (OSError, ValueError, KeyError):
            pass
    return s


# ---------------------------------------------------------------- card sweep

QUIET_H = 3  # a sweep with nothing queued and no sign of work for this long has stopped


def sweep_alive() -> tuple:
    """(alive, why). Waiting hours for a queued batch without a commit or a log
    is normal, so an unfinished batch counts as alive while its queue runs."""
    night = REPO / "mtg/data.nosync/runs/night"
    q = night / "queue/cpu"
    batches = [p for g in ("306-cardfix-*.json", "307-shelved-*.json") for p in q.glob(g)]
    waiting = sorted(p.stem for p in batches if not p.with_suffix(".done").exists())
    try:
        os.kill(int((night / "ppo.pid").read_text()), 0)
        running = True
    except (OSError, ValueError):
        running = False
    if waiting and running:
        try:
            note = json.loads((night / "status.json").read_text())["note"]
        except (OSError, ValueError, KeyError):
            note = ""
        return True, "waiting for " + ", ".join(waiting) + (f"; the queue is {note}" if note.startswith("stuck") else "")
    signs = {}
    for b in ("tzgolk/fix-sweep", "tzgolk/fix-shelved"):
        t = sh("git", "log", "-1", "--format=%ct", b, "--", cwd=REPO / "mtg/phase.nosync")
        if t.isdigit():
            signs[f"commit on {b}"] = int(t)
    for name, files in (("batch log", [f for f in q.glob("30[67]-*") if f.suffix in (".log", ".done", ".json")]),
                        ("sweep folder", list((REPO / "mtg/data.nosync/sweep").glob("*"))),
                        ("sweep note", [HOLIDAY / "sweep.json"])):
        ts = [f.stat().st_mtime for f in files if f.exists()]
        if ts:
            signs[name] = max(ts)
    # Source files being edited now, not committed yet.
    wt = REPO / "mtg/phase-wt.nosync/sweep"
    ts = [(wt / l[3:]).stat().st_mtime for l in sh("git", "status", "--porcelain", cwd=wt).splitlines() if (wt / l[3:]).exists()]
    if ts:
        signs["edited source"] = max(ts)
    if not signs:
        return False, "no sign of it at all"
    what, t = max(signs.items(), key=lambda kv: kv[1])
    h = (time.time() - t) / 3600
    stuck = f"; not finished and the night job isn't running: {', '.join(waiting)}" if waiting else ""
    return h < QUIET_H, f"last sign {h:.1f} h ago ({what}){stuck}"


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
            o.append(f"\nCard sweep: {'at work' if w['alive'] else 'stopped'}, {w['why']}." + (f" {w['note']}" if w.get("note") else ""))
    return "\n".join(o) + "\n"


# ---------------------------------------------------------------- post

def require_private(where: Path):
    url = sh("git", "remote", "get-url", "origin", cwd=where, check=True)
    slug = re.sub(r"^.*github\.com[:/]|\.git$", "", url)
    for wait in (0, 10, 30):  # the network drops now and then
        time.sleep(wait)
        said = sh("gh", "repo", "view", slug, "--json", "isPrivate", "--jq", ".isPrivate")
        if said == "true":
            return
        if said == "false":
            sys.exit("the status repository is PUBLIC: nothing posted")
    sys.exit("gh can't tell whether the status repository is private: nothing posted")


def post():
    if not (CLONE / ".git").exists():
        sys.exit("no status repository here yet: run install REPO_URL")
    require_private(CLONE)
    s = collect()
    for attempt in range(4):
        sh("git", "fetch", "-q", "origin", cwd=CLONE, check=True)
        if sh("git", "ls-remote", "--heads", "origin", "main", cwd=CLONE):
            sh("git", "reset", "-q", "--hard", "origin/main", cwd=CLONE, check=True)
        (CLONE / f"{s['name']}.json").write_text(json.dumps(s, indent=1), encoding="utf-8")
        if (HOLIDAY / "LOG.md").exists():
            shutil.copy2(HOLIDAY / "LOG.md", CLONE / "LOG.md")
        all_ = [json.loads(f.read_text(encoding="utf-8")) for f in sorted(CLONE.glob("*.json"))]
        (CLONE / "README.md").write_text(draw(all_), encoding="utf-8")
        sh("git", "add", "-A", cwd=CLONE, check=True)
        sh("git", "commit", "-q", "-m", f"{s['name']} {s['time']}", cwd=CLONE)
        try:
            sh("git", "push", "-q", "origin", "HEAD:main", cwd=CLONE, check=True)
            print(f"{now()} posted {s['name']}")
            return
        except RuntimeError as e:
            print(f"{now()} push {attempt + 1} failed: {e}")
            time.sleep(5 + 10 * attempt)
    sys.exit("not posted")


def health():
    """One row per computer, for the report page the check-ins keep."""
    s, rows = collect(), []
    for n, m in s["machines"].items():
        going = [r for r in m.get("runs", []) if r["running"]]
        rows.append({"computer": n, "checked": s["time"], "answers": "yes" if m["answers"] else "no",
                     "running": ", ".join(r["run"] for r in going) or "nothing",
                     "progress": ", ".join(f"{r['iter']} of {r['iters']}" if r["iters"] else str(r["iter"]) for r in going) or "none",
                     "disk_free_gb": s["disk_free_gb"] if n == s["name"] else None})
    out = HOLIDAY / "report" / "health.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(rows, indent=1))
    print(out)


# ---------------------------------------------------------------- hourly

def plist() -> Path:
    return Path.home() / "Library/LaunchAgents" / f"{LABEL}.plist"


def install(url: str):
    HOLIDAY.mkdir(parents=True, exist_ok=True)
    if not (CLONE / ".git").exists():
        sh("git", "clone", "-q", url, CLONE, check=True)
        sh("git", "checkout", "-q", "-B", "main", cwd=CLONE)
    require_private(CLONE)
    me = Path(__file__).resolve()
    if WINDOWS:
        # At every hour while signed in; pythonw shows no window.
        py = Path(sys.executable).with_name("pythonw.exe")
        sh("schtasks", "/Create", "/F", "/SC", "HOURLY", "/TN", LABEL, "/TR", f'"{py}" "{me}" post', check=True)
    else:
        import plistlib
        log = str(HOLIDAY / "status.log")
        plist().write_bytes(plistlib.dumps({
            "Label": LABEL, "ProgramArguments": ["/usr/local/bin/python3.12", str(me), "post"],
            "StartInterval": 3600, "RunAtLoad": True, "StandardOutPath": log, "StandardErrorPath": log,
            "EnvironmentVariables": {"PATH": "/usr/local/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin"}}))
        sh("launchctl", "bootout", f"gui/{os.getuid()}/{LABEL}")
        sh("launchctl", "bootstrap", f"gui/{os.getuid()}", plist(), check=True)
    print("installed: posts every hour")


def uninstall():
    if WINDOWS:
        sh("schtasks", "/Delete", "/F", "/TN", LABEL)
    else:
        sh("launchctl", "bootout", f"gui/{os.getuid()}/{LABEL}")
        plist().unlink(missing_ok=True)
    print("uninstalled (the repository and its clone are kept)")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    for c in ("show", "post", "health", "uninstall"):
        sub.add_parser(c)
    sub.add_parser("install").add_argument("url")
    sub.add_parser("sweep").add_argument("--note")
    a = ap.parse_args()
    if a.cmd == "show":
        s = collect()
        print(json.dumps(s, indent=1))
        print(draw([s]))
    elif a.cmd == "sweep":
        if a.note:
            HOLIDAY.mkdir(parents=True, exist_ok=True)
            (HOLIDAY / "sweep.json").write_text(json.dumps({"updated": now(), "note": a.note}))
        alive, why = sweep_alive()
        print("alive:" if alive else "stopped:", why)
        sys.exit(0 if alive else 3)
    elif a.cmd == "install":
        install(a.url)
    else:
        {"post": post, "health": health, "uninstall": uninstall}[a.cmd]()


if __name__ == "__main__":
    main()
