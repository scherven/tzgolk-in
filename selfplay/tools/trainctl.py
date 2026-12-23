#!/usr/bin/env python3
"""Run self-play training on several computers on one network, and move a
run between them (macOS, Linux, Windows; python standard library only).

Each computer runs a small server:

    python selfplay/tools/trainctl.py init --name mac          # once per computer
    python selfplay/tools/trainctl.py pair pc http://PC-IP:8765 # once, on each side
    python selfplay/tools/trainctl.py serve                     # leave running

and the dashboard is at http://THIS-IP:8765/?t=TOKEN, from any computer or
phone on the network. From it, or the command line:

    trainctl.py new RUN -- --bin mtg/target.nosync/release/mtg-play --players 2 ...
    trainctl.py status
    trainctl.py switch RUN pc          # stop here, copy to pc, resume there
    trainctl.py helpers RUN pc         # pc plays part of every iteration of RUN (shared training)
    trainctl.py stop RUN [--now]
    trainctl.py start RUN [--rebuilt]  # --rebuilt: with this computer's newest build instead of the run's own program
    trainctl.py sync-code mac          # fetch this repo, phase and Antikythera from mac
    trainctl.py sync-data mac [--all]  # copy card data and human data from mac

How it works
- Runs live in ROOT/RUN (config "runs"). ppo.py saves everything needed to
  resume each iteration; `trainctl` restarts it with this computer's own build
  of its program, thread count and torch device (those are not part of the run).
- A run has one owner (ROOT/RUN/OWNER). Only the owner trains it; other
  computers keep a mirror that they refresh every few minutes, so a switch
  copies only what changed since.
- switch: the owner asks ppo to stop (ROOT/RUN/STOP; "now" interrupts the
  current iteration, otherwise it finishes it), waits for it to exit, and
  tells the target to adopt it. The target pulls the changed files (and the
  data files the run's environment names), takes ownership and starts. Both
  computers must be on the same commits, without uncommitted edits in code. If
  anything fails the run stays with the old owner, which restarts it.
- The environment a run was created with (MTG_* and SELFPLAY_* variables) is
  kept in ROOT/RUN/env.json with paths relative to the repository, so it
  means the same on every computer.
- Every request needs the token (the dashboard keeps it after the first
  ?t=); only computers on the network that know it can control training.
- Magic runs on two rules engines, each with its own program: phase
  (mtg-play, and mtg-draft and mtg-build) and Antikythera (aky-play). Nothing
  here swaps one for the other.
- Those programs say what they were built from (`aky-play built`): the commits
  of the engine and of this repository, and the content of their sources. A run
  keeps its build, also after a failed switch. It changes only with `start
  --rebuilt`, or by moving to a computer that hasn't the same one; ppo.py then
  writes the change into the run's log and config.json ("changes"). A build
  that isn't what the checkouts here would give now (a failed or forgotten
  build, somebody's trial) is never taken for that.
- The engines' checkouts are the folders mtg/Cargo.toml builds from.
- A server knows only the code it was started with. After sync-code has
  changed trainctl.py, `status` says which server needs a restart.
"""
from __future__ import annotations

import argparse
import functools
import http.server
import io
import json
import os
import secrets
import shutil
import re
import signal
import socket
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
import tomllib
import urllib.parse
import urllib.request
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
PPO = REPO / "selfplay" / "train" / "ppo.py"
CONFIG = Path(os.environ.get("TRAINCTL_CONFIG") or Path.home() / ".trainctl.json")
EXE = ".exe" if os.name == "nt" else ""
SKIP_DIRS = {"bin"}  # per-machine (the game binary is rebuilt for each OS)
SKIP_FILES = {"STOP", "ppo.pid", "OWNER", "ppo.out", "trainctl.err"}
ENV_PREFIXES = ("MTG_", "SELFPLAY_")
MIRROR_EVERY = 300  # seconds
# Generated data `sync-data` copies (paths relative to the repository). The
# rest (17Lands downloads, pretraining shards) only with --all.
DATA = ["mtg/phase.nosync/client/public/card-data.json", "mtg/phase.nosync/client/public/coverage-data.json",
        "mtg/phase.nosync/client/public/draft-pools.json", "mtg/data.nosync/draft-pools.json",
        "mtg/data.nosync/cubes/*", "mtg/data.nosync/human/*.json", "mtg/data.nosync/human/*.jsonl",
        "mtg/data.nosync/pretrain/*/*",
        # The first held-out shard of each 17Lands pick import, with its spec
        # and entities: run_analyze scores draft nets on it (never trained on).
        "mtg/data.nosync/human/*-premier/*.json", "mtg/data.nosync/human/*-premier/entities.f32",
        "mtg/data.nosync/human/*-premier/test/s000/*"]
DATA_ALL = ["mtg/data.nosync/17lands/*", "mtg/data.nosync/human/*/*",
            # The bridge run's state and data, for moving it to the other computer (sync-data --all).
            "mtg/data.nosync/bridge/*", "mtg/data.nosync/bridge/*/*", "mtg/data.nosync/bridge/*/*/*",
            "mtg/data.nosync/bridge/*/*/*/*", "mtg/data.nosync/runs/bridge/*", "mtg/data.nosync/runs/bridge/*/*",
            "mtg/data.nosync/runs/bridge/*/*/*"]


# ---------------------------------------------------------------- programs

# The rules engine under each Magic program, by the name of its checkout in REPOS.
ENGINES = {"mtg-draft": "phase", "mtg-build": "phase", "mtg-play": "phase", "aky-play": "antikythera"}


def program(cfg: dict) -> str:
    """The game program of a run ("aky-play"), from its config.json. The path in it was written by the computer that
    made the run, so on a mirror it can be the other system's."""
    return re.split(r"[\\/]", cfg.get("bin") or "")[-1].removesuffix(".exe")


def layer_of(name: str) -> str | None:
    """What a Magic program trains (draft, build or play); None for the other games."""
    return name.split("-")[1] if name in ENGINES else None


def given(args: list, option: str) -> str | None:
    """The value of an option in a list of arguments for ppo.py, written as `--bin X` or `--bin=X`; None if it isn't there."""
    p = argparse.ArgumentParser(add_help=False)
    p.add_argument(option, dest="x")
    return p.parse_known_args(args)[0].x


_built: dict = {}


def built_from(prog: Path) -> dict | None:
    """What a Magic program says it was built from (mtg/built_from.rs has the format). None if it doesn't say: a build older
    than 2026-12-22 17:30, or a program that doesn't run here."""
    s = prog.stat()
    key = (str(prog), s.st_size, s.st_mtime_ns)
    if key not in _built:
        try:
            r = subprocess.run([str(prog), "built"], capture_output=True, encoding="utf-8", errors="replace", timeout=300, stdin=subprocess.DEVNULL)
            d = json.loads(r.stdout) if r.returncode == 0 else None
        except (OSError, ValueError, subprocess.TimeoutExpired):
            d = None
        _built[key] = d if isinstance(d, dict) and d and "unknown" not in d else None
    return _built[key]


def same_code(a: dict | None, b: dict | None) -> bool:
    """Were two programs built from the same text? Commits don't matter: one may have been built just before its commit."""
    return bool(a and b) and {k: v["code"] for k, v in a.items()} == {k: v["code"] for k, v in b.items()}


def few(names: list, n: int = 3) -> str:
    return ", ".join(names[:n]) + (f" and {len(names) - n} more" if len(names) > n else "")


def at(s: dict) -> str:
    """One checkout in words: its commit, and what was edited."""
    return s["commit"][:10] + (f" with edits to {few(s['edits'])}" if s["edits"] else "")


def describe(src: dict | None) -> str:
    return ", ".join(f"{k} {at(s)}" for k, s in src.items()) if src else "an unknown state (the program doesn't say)"


def behind(prog: Path) -> str:
    """Why PROG isn't what the checkouts here would give if it were built now. Empty if it is."""
    src = built_from(prog)
    if not src:
        return "it doesn't say what it was built from"
    now_at, why = repos(), []
    for k, s in src.items():
        folder = "." if k == "main" else f"mtg/{now_at[k].name}" if k in now_at else "nowhere"
        if s["folder"] != folder:
            why.append(f"{k} was built from {s['folder']}, now it is {folder}")
            continue
        now = code_state(now_at[k], s["paths"])
        if now["code"] != s["code"]:
            why.append(f"{k} was {at(s)}, now it is {at(now)}")
    return "; ".join(why)


def current_build(name: str, dirs: list | None = None, want: dict | None = None, also: tuple = (), only_want=False) -> Path:
    """This computer's build of a program (default: in mtg's release and iter folders). A Magic program must be what the
    checkouts would give now; with WANT, first one built from the same text as that (also looked for among ALSO)."""
    dirs = dirs or [str(REPO / "mtg" / "target.nosync" / d) for d in ("release", "iter")]
    found = [Path(d) / (name + EXE) for d in dirs if (Path(d) / (name + EXE)).exists()]
    found.sort(key=lambda p: -p.stat().st_mtime)
    if name in ENGINES and want:
        for p in (*also, *found):
            if same_code(built_from(p), want):
                return p
        if only_want:
            raise RuntimeError(f"no {name}{EXE} here is built from {describe(want)}: " + ("; ".join(f"{p} is from {describe(built_from(p))}" for p in found) or f"none in {', '.join(dirs)}"))
    if not found:
        raise RuntimeError(f"no {name}{EXE} in {', '.join(dirs)}: build it here first")
    if name not in ENGINES:
        return found[0]
    why = []
    for p in found:
        if not (w := behind(p)):
            return p
        why.append(f"{p}: {w}")
    raise RuntimeError(f"{name}{EXE} is not built from the code in the checkouts here. Build it first ({'; '.join(why)})")


# ---------------------------------------------------------------- config

def load_cfg() -> dict:
    if not CONFIG.exists():
        sys.exit(f"no {CONFIG}: run `trainctl.py init --name NAME` first")
    return json.loads(CONFIG.read_text())


def device() -> str:
    """This computer's training device, read fresh from the config each time,
    so editing ~/.trainctl.json needs no server restart."""
    try:
        return json.loads(CONFIG.read_text()).get("device", "cpu")
    except (OSError, ValueError):
        return "cpu"


def save_cfg(cfg: dict):
    tmp = CONFIG.with_suffix(".tmp")
    tmp.write_text(json.dumps(cfg, indent=1) + "\n")
    os.replace(tmp, CONFIG)


def atomic_write(path: Path, text: str):
    tmp = path.with_name(path.name + ".tmp")
    tmp.write_text(text)
    os.replace(tmp, path)


def open_shared(p: Path):
    """Open a file to read it out (a mirror or helper copying it) without
    stopping its writer. Windows refuses to replace or delete a file another
    process has open unless that process allowed it (FILE_SHARE_DELETE), which
    a plain open() doesn't: ppo's state.pt save and old-net cleanup failed
    while a peer copied the file. The reader keeps the content it opened."""
    if os.name != "nt":
        return open(p, "rb")
    import ctypes
    import msvcrt
    from ctypes import wintypes
    k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    k32.CreateFileW.restype = wintypes.HANDLE
    k32.CreateFileW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, wintypes.LPVOID,
                                wintypes.DWORD, wintypes.DWORD, wintypes.HANDLE]
    GENERIC_READ, SHARE_ALL, OPEN_EXISTING = 0x80000000, 0x1 | 0x2 | 0x4, 3
    h = k32.CreateFileW(str(p), GENERIC_READ, SHARE_ALL, None, OPEN_EXISTING, 0x80, None)
    if h in (None, wintypes.HANDLE(-1).value):
        raise ctypes.WinError(ctypes.get_last_error())
    return os.fdopen(msvcrt.open_osfhandle(h, os.O_RDONLY | os.O_BINARY), "rb")


def send_file(handler, p: Path):
    """Stream a file as the response (size from the handle actually opened)."""
    with open_shared(p) as f:
        handler.send_response(200)
        handler.send_header("Content-Type", "application/octet-stream")
        handler.send_header("Content-Length", str(os.fstat(f.fileno()).st_size))
        handler.end_headers()
        shutil.copyfileobj(f, handler.wfile, 1 << 20)


# ---------------------------------------------------------------- processes

def pid_alive(pid: int) -> bool:
    if pid <= 0:
        return False
    if os.name == "nt":
        import ctypes
        k = ctypes.windll.kernel32
        h = k.OpenProcess(0x1000, False, pid)  # PROCESS_QUERY_LIMITED_INFORMATION
        if not h:
            return False
        code = ctypes.c_ulong()
        ok = k.GetExitCodeProcess(h, ctypes.byref(code))
        k.CloseHandle(h)
        return bool(ok) and code.value == 259  # STILL_ACTIVE
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        return True
    return True


CHILDREN: dict[str, subprocess.Popen] = {}


def running(rd: Path) -> bool:
    p = CHILDREN.get(rd.name)
    if p is not None:
        if p.poll() is None:
            return True
        CHILDREN.pop(rd.name, None)
        return False
    try:
        pid = int((rd / "ppo.pid").read_text())
    except (OSError, ValueError):
        return False
    # A pid file is only trusted while the run is writing status (pids get reused).
    st = rd / "status.json"
    fresh = st.exists() and time.time() - st.stat().st_mtime < 6 * 3600
    return fresh and pid_alive(pid)


# ---------------------------------------------------------------- live machine

class Live:
    """CPU, memory, swap and GPU use, sampled every 10 s (the last hour kept)."""

    def __init__(self):
        self.hist: list[dict] = []
        self.lock = threading.Lock()

    @staticmethod
    def gpu() -> dict:
        try:
            if sys.platform == "darwin":
                out = subprocess.run(["ioreg", "-r", "-d", "1", "-c", "IOAccelerator"], capture_output=True, text=True, timeout=5).stdout
                m = re.search(r'"Device Utilization %"=(\d+)', out)
                u = re.search(r'"In use system memory"=(\d+)', out)
                return {"gpu": int(m.group(1)) if m else None, "gpu_mem_gb": round(int(u.group(1)) / 1e9, 2) if u else None}
            if shutil.which("nvidia-smi"):
                out = subprocess.run(["nvidia-smi", "--query-gpu=utilization.gpu,memory.used,memory.total",
                                      "--format=csv,noheader,nounits"], capture_output=True, text=True, timeout=5).stdout
                g, used, tot = [float(x) for x in out.splitlines()[0].split(",")]
                return {"gpu": int(g), "gpu_mem_gb": round(used / 1024, 2), "gpu_mem_total_gb": round(tot / 1024, 1)}
        except Exception:
            pass
        return {}

    _win_prev = None  # last GetSystemTimes (idle, kernel, user), for CPU % between samples

    def win_sample(self) -> dict:
        """CPU, memory and swap on Windows without psutil, through kernel32."""
        import ctypes
        from ctypes import wintypes

        class MEMSTAT(ctypes.Structure):
            _fields_ = [("dwLength", wintypes.DWORD), ("dwMemoryLoad", wintypes.DWORD),
                        ("ullTotalPhys", ctypes.c_ulonglong), ("ullAvailPhys", ctypes.c_ulonglong),
                        ("ullTotalPageFile", ctypes.c_ulonglong), ("ullAvailPageFile", ctypes.c_ulonglong),
                        ("ullTotalVirtual", ctypes.c_ulonglong), ("ullAvailVirtual", ctypes.c_ulonglong),
                        ("ullAvailExtendedVirtual", ctypes.c_ulonglong)]
        k32 = ctypes.windll.kernel32
        d = {}
        m = MEMSTAT(); m.dwLength = ctypes.sizeof(MEMSTAT)
        if k32.GlobalMemoryStatusEx(ctypes.byref(m)):
            used = m.ullTotalPhys - m.ullAvailPhys
            # The page-file figures are the commit charge (RAM + page file); what
            # is committed beyond RAM in use is roughly what sits in the page file.
            commit = m.ullTotalPageFile - m.ullAvailPageFile
            d.update({"mem_gb": round(used / 1e9, 1), "mem_total_gb": round(m.ullTotalPhys / 1e9, 1),
                      "swap_gb": round(max(0, commit - used) / 1e9, 1)})
        ft = [wintypes.FILETIME() for _ in range(3)]
        if k32.GetSystemTimes(*[ctypes.byref(f) for f in ft]):
            idle, kern, user = [f.dwHighDateTime << 32 | f.dwLowDateTime for f in ft]  # kernel includes idle
            if self._win_prev:
                di, dk, du = idle - self._win_prev[0], kern - self._win_prev[1], user - self._win_prev[2]
                if dk + du > 0:
                    d["cpu"] = round(100 * (dk + du - di) / (dk + du), 1)
            self._win_prev = (idle, kern, user)
        return d

    def sample(self) -> dict:
        d = {"t": round(time.time())}
        try:
            import psutil
            vm, sw = psutil.virtual_memory(), psutil.swap_memory()
            d.update({"cpu": psutil.cpu_percent(interval=None), "mem_gb": round(vm.used / 1e9, 1),
                      "mem_total_gb": round(vm.total / 1e9, 1), "swap_gb": round(sw.used / 1e9, 1)})
        except Exception:
            if sys.platform == "win32":
                try:
                    d.update(self.win_sample())
                except Exception:
                    pass
            elif hasattr(os, "getloadavg"):
                d["cpu"] = round(100 * os.getloadavg()[0] / (os.cpu_count() or 1), 1)
        if hasattr(os, "getloadavg"):
            d["load"] = round(os.getloadavg()[0], 1)
        d.update(self.gpu())
        return d

    def loop(self):
        try:
            import psutil
            psutil.cpu_percent(interval=None)  # primes the counter
        except Exception:
            pass
        while True:
            time.sleep(10)
            d = self.sample()
            with self.lock:
                self.hist = (self.hist + [d])[-360:]

    def latest(self) -> dict:
        with self.lock:
            return self.hist[-1] if self.hist else {}

    def history(self) -> list:
        with self.lock:
            return [[h.get("t"), h.get("cpu"), h.get("gpu"), h.get("mem_gb"), h.get("swap_gb"), h.get("load")] for h in self.hist[::3]]


LIVE = Live()


# ---------------------------------------------------------------- runs

def when(p: Path) -> str:
    """When a build was made."""
    return time.strftime("%b %d %H:%M", time.localtime(p.stat().st_mtime))


def iteration(rd: Path) -> int:
    """The last iteration a run has finished; 0 if it hasn't said."""
    try:
        return int(json.loads((rd / "status.json").read_text()).get("iter", 0))
    except (OSError, ValueError):
        return 0


def since(f: Path):
    try:
        return round(time.time() - f.stat().st_mtime)
    except OSError:
        return None


class Node:
    def __init__(self, cfg: dict):
        self.cfg = cfg
        self.name = cfg["name"]
        self.root = Path(cfg["runs"]).expanduser()
        self.root.mkdir(parents=True, exist_ok=True)
        self.jobs: dict[str, dict] = {}  # run -> {"what", "state", "msg", "time"}
        self.collect_lock = threading.Lock()  # one helper collect at a time
        self.lock = threading.Lock()

    # -- info
    def owner(self, rd: Path) -> str:
        try:
            return (rd / "OWNER").read_text().strip()
        except OSError:
            return self.name  # runs made before trainctl belong to the computer they are on

    def run_dir(self, run: str) -> Path:
        if not run or "/" in run or "\\" in run or run.startswith("."):
            raise ValueError(f"bad run name {run!r}")
        return self.root / run

    def run_info(self, rd: Path) -> dict:
        def j(name):
            try:
                return json.loads((rd / name).read_text())
            except (OSError, ValueError):
                return None
        st = j("status.json") or {}
        cfg = j("config.json") or {}
        iters = st.get("iters", cfg.get("iters"))
        stop_at = st.get("stop_at") or cfg.get("stop_at")
        first = st.get("first_start") or cfg.get("first_start")
        if stop_at and first and stop_at > first:
            # A run that stops on the clock: progress is time, not iterations.
            pct = 100 * min(1.0, max(0.0, (time.time() - first) / (stop_at - first)))
            if not running(rd) and st.get("iter", 0) and time.time() >= stop_at:
                pct = 100.0
        elif iters:
            pct = 100 * st.get("iter", 0) / iters
        else:
            pct = None
        return {"run": rd.name, "owner": self.owner(rd), "running": running(rd),
                "pct": pct, "stop_at": stop_at,
                "stopping": (rd / "STOP").exists(), "iter": st.get("iter", 0),
                "iters": st.get("iters", cfg.get("iters")), "updated": st.get("updated"),
                "sec_per_iter": st.get("sec_per_iter"), "eta_s": st.get("eta_s"),
                "bin": program(cfg), "engine": ENGINES.get(program(cfg)),
                "built": describe(src) if (src := (cfg.get("program") or {}).get("sources")) else None, "players": cfg.get("players"),
                "helpers": (j("helpers.json") or {}).get("helpers", []),
                "format": load_env(rd).get("MTG_FORMAT"),
                "job": self.jobs.get(rd.name), **self.speed(rd),
                "since_update_s": since(rd / "status.json")}

    _speed_cache: dict = {}

    def speed(self, rd: Path) -> dict:
        """Seconds per iteration from log.jsonl (collect_s + update_s): the last
        60, and a baseline (the 25th percentile over the whole run), so the
        dashboard can flag a run that has slowed down."""
        f = rd / "log.jsonl"
        try:
            size = f.stat().st_size
        except OSError:
            return {}
        hit = self._speed_cache.get(str(f))
        if hit and hit[0] == size:
            return hit[1]
        secs = []
        try:
            with open(f, encoding="utf-8") as fh:
                for line in fh:
                    try:
                        r = json.loads(line)
                    except ValueError:
                        continue
                    if "collect_s" in r:
                        secs.append(round(float(r["collect_s"]) + float(r.get("update_s") or 0), 1))
        except OSError:
            return {}
        out = {}
        if secs:
            srt = sorted(secs)
            out = {"speed": secs[-60:], "speed_base": srt[len(srt) // 4]}
        self._speed_cache[str(f)] = (size, out)
        return out

    def status(self, fresh=False) -> dict:
        runs = [self.run_info(rd) for rd in sorted(self.root.iterdir())
                if rd.is_dir() and (rd / "config.json").exists()]
        bench = None
        bd = Path(self.cfg.get("bench", REPO / "mtg" / "data.nosync" / "bench"))
        bf = bd / f"{socket.gethostname()}.json"
        if bf.exists():
            try:
                b = json.loads(bf.read_text())
                bench = {"time": b.get("time"), "estimate": b.get("estimate"), "train": b.get("train"),
                         "machine": b.get("machine")}
            except ValueError:
                pass
        real = None
        rf = bd / f"{socket.gethostname()}-real.json"
        if rf.exists():
            try:
                b = json.loads(rf.read_text())
                real = {"time": b.get("time"), "estimate": b.get("estimate"), "shape": b.get("real_shape")}
            except ValueError:
                pass
        load = None
        if hasattr(os, "getloadavg"):
            load = round(os.getloadavg()[0], 1)
        return {"name": self.name, "host": socket.gethostname(), "os": sys.platform, "cpus": os.cpu_count(),
                "load": load, "threads": self.threads(), "device": device(),
                "code": code_versions(fresh), "code_error": known_repos()[1], "stale": Path(__file__).read_bytes() != SOURCE, "runs": runs, "bench": bench, "bench_real": real, "time": time.time(),
                "live": LIVE.latest(), "live_hist": LIVE.history(),
                "jobs": {k: v for k, v in self.jobs.items()}}

    # -- analyses (mtg/tools/run_analyze.py), for the runs this computer owns
    def analyze_loop(self, every: float = 120):
        script = REPO / "mtg" / "tools" / "run_analyze.py"
        while script.exists():
            for rd in sorted(self.root.iterdir()):
                try:
                    if not (rd / "config.json").exists() or self.owner(rd) != self.name:
                        continue
                    st = rd / "status.json"
                    if not (running(rd) or (st.exists() and time.time() - st.stat().st_mtime < 3600)):
                        continue
                    if not layer_of(program(json.loads((rd / "config.json").read_text()))):
                        continue
                    subprocess.run([sys.executable, str(script), str(rd), "--budget", "240"], cwd=str(REPO),
                                   stdout=open(rd / "analysis.log", "a"), stderr=subprocess.STDOUT, timeout=1800)
                except Exception as e:  # never let one run's analysis stop the loop
                    print(f"analyze {rd.name}: {e}", flush=True)
            time.sleep(every)

    def analysis(self, run: str) -> dict:
        an = self.run_dir(run) / "analysis"
        out = {}
        for kind in ("humanpick", "games"):
            rows = []
            for p in sorted((an / kind).glob("i*.json")) if (an / kind).is_dir() else []:
                try:
                    rows.append(json.loads(p.read_text()))
                except (OSError, ValueError):
                    pass
            out[kind] = rows
        return out

    def threads(self) -> int:
        """Game threads: ~/.trainctl.json "threads" (read fresh, like the
        device), else every core (best on the Mac: 2026-12-16 A/B)."""
        try:
            t = json.loads(CONFIG.read_text()).get("threads")
        except (OSError, ValueError):
            t = None
        return int(t or os.cpu_count() or 1)

    # -- files
    def manifest(self, run: str) -> dict:
        rd = self.run_dir(run)
        files = {}
        for p in rd.rglob("*"):
            rel = p.relative_to(rd)
            if not p.is_file() or rel.parts[0] in SKIP_DIRS or rel.name in SKIP_FILES or p.name.endswith(".tmp"):
                continue
            s = p.stat()
            files[rel.as_posix()] = [s.st_size, int(s.st_mtime)]
        aux = {}
        for rel in env_files(rd):
            p = REPO / rel
            if p.is_file():
                s = p.stat()
                aux[rel] = [s.st_size, int(s.st_mtime)]
        return {"files": files, "aux": aux}

    def file_path(self, run: str, path: str, aux: bool) -> Path:
        rd = self.run_dir(run)
        if aux:
            if path not in env_files(rd):
                raise PermissionError("not a file this run's environment names")
            return REPO / path
        p = (rd / path).resolve()
        if rd.resolve() not in p.parents:
            raise PermissionError("outside the run")
        return p

    # -- control
    def stop(self, run: str, now: bool):
        rd = self.run_dir(run)
        atomic_write(rd / "STOP", "now" if now else "after")

    def wait_stopped(self, run: str, timeout: float) -> bool:
        rd = self.run_dir(run)
        t = time.time()
        while running(rd):
            if time.time() - t > timeout:
                return False
            time.sleep(2)
        return True

    def local_bin(self, name: str, **kw) -> Path:
        """`current_build` in this computer's folders (config "bin_dirs"). Builds are per computer, never copied."""
        return current_build(name, self.cfg.get("bin_dirs"), **kw)

    def pick_program(self, rd: Path, cfg: dict, rebuilt=False) -> tuple[Path, bool, str]:
        """(the program a run goes on with here, whether ppo.py has to take it into the run first, what to tell the user).
        The run's own program stays, unless REBUILT, or unless the copy in its folder is another one than it last played with:
        then the run was away, and the same one is looked for here."""
        name = program(cfg)
        pinned = rd / "bin" / (name + EXE)
        last = (cfg.get("program") or {}).get("sources")
        if pinned.exists() and not rebuilt and (not last or same_code(built_from(pinned), last)):
            said = ""
            try:
                new = self.local_bin(name)
                other = not same_code(built_from(new), built_from(pinned)) if name in ENGINES else \
                    (new.stat().st_size, int(new.stat().st_mtime)) != (pinned.stat().st_size, int(pinned.stat().st_mtime))
                if other:
                    said = f"; it keeps its own {name}. The build of {when(new)} here is another one: `start {rd.name} --rebuilt` takes that"
            except RuntimeError:
                pass  # nothing newer to offer: the run's own is all it needs
            return pinned, False, said
        new = self.local_bin(name, want=None if rebuilt else last, also=(pinned,) if pinned.exists() and not rebuilt else ())
        src = built_from(new) if name in ENGINES else None
        if last and src and same_code(src, last):
            return new, new != pinned, ""
        return new, True, f"; it goes on with the {name} of {when(new)}" + (f", built from {describe(src)}; before: {describe(last)}" if src else "")

    def set_helpers(self, run: str, helpers: list) -> str:
        rd = self.run_dir(run)
        if self.owner(rd) != self.name:
            raise RuntimeError(f"{run} is owned by {self.owner(rd)}")
        known = set(self.cfg.get("peers", {}))
        bad = [h for h in helpers if h not in known]
        if bad:
            raise ValueError(f"unknown computers: {', '.join(bad)}")
        atomic_write(rd / "helpers.json", json.dumps({"helpers": helpers}))
        return f"{run}: helpers {', '.join(helpers) or 'none'} (from its next iteration)"

    def helper_collect(self, a: dict) -> bytes:
        """Play a share of another computer's iteration (ppo.py, through
        shared_collect.py): fetch the files the collect command names from the
        owner, run it with this computer's binary and threads, and return the
        output directory as a tar."""
        run, owner, it = a["run"], a["owner"], int(a["iter"])
        url, tok = self.peer_url(owner), self.cfg["token"]
        rd = self.run_dir(run)
        rd.mkdir(parents=True, exist_ok=True)
        refs = set(re.findall(r"\{run\}/([^,~\s]+)", " ".join(a["args"])))
        for rel in sorted(refs | {"env.json"}):
            dest = rd / rel
            if dest.exists() and (rel.startswith("nets/") or rel == "env.json"):
                continue  # nets never change once written
            fetch(url, tok, {"run": run, "path": rel, "aux": 0}, dest)
        # Data files the run's environment names (e.g. a decks file the owner
        # rebuilds as it goes): fetched when missing or a different size.
        for rel, (size, _mtime) in call(url, "manifest", {"run": run}, tok).get("aux", {}).items():
            dest = REPO / rel
            if not dest.exists() or dest.stat().st_size != size:
                fetch(url, tok, {"run": run, "path": rel, "aux": 1}, dest)
        want = dict(a["spec"])
        src, magic = want.pop("sources", None), a["bin"] in ENGINES
        want.pop("engine", None)  # said in "sources" (servers from before 2026-12-22 sent it)
        if magic and not src:
            raise RuntimeError(f"{owner}'s {a['bin']} doesn't say what it was built from, so {self.name} can't tell if its own is the same: start the run with a new build (start {run} --rebuilt)")
        own = rd / "bin" / (a["bin"] + EXE)
        # Only the same build: two engines or two encoders must not play one iteration.
        local = self.local_bin(a["bin"], want=src, only_want=True, also=(own,) if own.exists() else ())
        env = dict(os.environ, **load_env(rd))
        spec = json.loads(subprocess.run([str(local), "spec"], capture_output=True, text=True, check=True,
                                         env=env).stdout)
        for k, v in want.items():
            if spec.get(k) != v:
                raise RuntimeError(f"{self.name}'s {a['bin']} differs from {owner}'s: {k} {spec.get(k)} != {v} (sync-code and rebuild)")
        out = rd / "helper" / f"i{it:05d}-{a['seed']}"
        shutil.rmtree(out, ignore_errors=True)
        out.parent.mkdir(parents=True, exist_ok=True)
        args = [x.replace("{run}", str(rd)) for x in a["args"]]
        cmd = [str(local), "collect", *args, "--out", str(out), "--games", str(a["games"]),
               "--seed", str(a["seed"]), "--threads", str(self.threads())]
        with self.collect_lock:
            self.job(run, f"helping {owner}", "collecting", f"iteration {it}: {a['games']} games")
            r = subprocess.run(cmd, env=env, capture_output=True, text=True)
        if r.returncode != 0 or not (out / "done").exists():
            self.job(run, f"helping {owner}", "failed", r.stderr[-300:])
            raise RuntimeError(f"collect failed on {self.name}: {r.stderr[-1000:]}")
        buf = io.BytesIO()
        with tarfile.open(fileobj=buf, mode="w") as t:
            for p in sorted(out.iterdir()):
                t.add(p, arcname=p.name)
        shutil.rmtree(out, ignore_errors=True)
        self.job(run, f"helping {owner}", "done", f"iteration {it}: {a['games']} games")
        return buf.getvalue()

    def start(self, run: str, force=False, rebuilt=False) -> str:
        rd = self.run_dir(run)
        if self.owner(rd) != self.name and not force:
            raise RuntimeError(f"{run} is owned by {self.owner(rd)}: switch it here instead")
        if running(rd):
            return "already running"
        cfg = json.loads((rd / "config.json").read_text())
        if cfg.get("kind") == "job":
            return self.start_job(rd, cfg)
        prog, repin, said = self.pick_program(rd, cfg, rebuilt)
        env = dict(os.environ, **load_env(rd), TRAINCTL_MACHINE=self.name)
        (rd / "STOP").unlink(missing_ok=True)
        cmd = [sys.executable, str(PPO), "--run", str(rd), "--bin", str(prog),
               "--threads", str(self.threads()), "--device", device(), *(["--repin"] if repin else [])]
        out = open(rd / "ppo.out", "ab")
        kw = {"creationflags": 0x00000200 | 0x00000008} if os.name == "nt" else {"start_new_session": True}
        CHILDREN[run] = subprocess.Popen(cmd, cwd=str(REPO), env=env, stdout=out, stderr=subprocess.STDOUT,
                                         stdin=subprocess.DEVNULL, **kw)
        atomic_write(rd / "OWNER", self.name)
        return f"started (pid {CHILDREN[run].pid}){said}"

    def start_job(self, rd: Path, cfg: dict) -> str:
        """A run of kind "job": any resumable command (e.g. scorer_gen.py
        --job RUN) shown and controlled like a training run. config.json
        {"kind": "job", "cmd": [...]}; in cmd, {py} is this Python, {threads}
        this computer's thread count, {run} the run directory. The command
        writes RUN/ppo.pid and RUN/status.json, and stops at RUN/STOP
        ("after": at its next checkpoint, "now": at once)."""
        env = dict(os.environ, **load_env(rd), TRAINCTL_MACHINE=self.name)
        (rd / "STOP").unlink(missing_ok=True)
        sub = {"{py}": sys.executable, "{threads}": str(self.threads()), "{run}": str(rd)}
        cmd = [functools.reduce(lambda x, kv: x.replace(*kv), sub.items(), str(c)) for c in cfg["cmd"]]
        out = open(rd / "ppo.out", "ab")
        kw = {"creationflags": 0x00000200 | 0x00000008} if os.name == "nt" else {"start_new_session": True}
        CHILDREN[rd.name] = subprocess.Popen(cmd, cwd=str(REPO), env=env, stdout=out, stderr=subprocess.STDOUT,
                                             stdin=subprocess.DEVNULL, **kw)
        atomic_write(rd / "OWNER", self.name)
        return f"started job (pid {CHILDREN[rd.name].pid})"

    # -- copying
    def pull(self, run: str, peer: str, mirror: bool) -> dict:
        """Copy RUN from PEER: only files whose size or time differ. A mirror
        also deletes files the peer no longer has."""
        url = self.peer_url(peer)
        m = call(url, "manifest", {"run": run}, self.cfg["token"])
        rd = self.run_dir(run)
        rd.mkdir(exist_ok=True)
        got = 0
        for aux, table in ((False, m["files"]), (True, m["aux"])):
            for rel, (size, mtime) in table.items():
                dest = (REPO / rel) if aux else rd / rel
                if dest.exists():
                    s = dest.stat()
                    if s.st_size == size and int(s.st_mtime) == mtime:
                        continue
                    if aux and s.st_size == size:
                        continue  # same data file under another time stamp
                dest.parent.mkdir(parents=True, exist_ok=True)
                tmp = dest.with_name(dest.name + ".part")
                q = urllib.parse.urlencode({"run": run, "path": rel, "aux": int(aux)})
                req = urllib.request.Request(f"{url}/api/file?{q}", headers={"X-Token": self.cfg["token"]})
                with urllib.request.urlopen(req, timeout=60) as r, open(tmp, "wb") as f:
                    shutil.copyfileobj(r, f, 1 << 20)
                if tmp.stat().st_size != size:
                    tmp.unlink()
                    raise RuntimeError(f"{rel}: size changed while copying (is the run still going?)")
                os.utime(tmp, (mtime, mtime))
                os.replace(tmp, dest)
                got += size
        removed = 0
        if mirror:
            for p in list(rd.rglob("*")):
                rel = p.relative_to(rd)
                if p.is_file() and rel.parts[0] not in SKIP_DIRS and rel.name not in SKIP_FILES \
                        and rel.as_posix() not in m["files"]:
                    p.unlink()
                    removed += 1
        return {"bytes": got, "removed": removed}

    def peer_url(self, peer: str) -> str:
        peers = self.cfg.get("peers", {})
        if peer not in peers:
            raise ValueError(f"unknown computer {peer!r} (known: {', '.join(peers) or 'none'}; see `pair`)")
        return peers[peer].rstrip("/")

    def job(self, run: str, what: str, state: str, msg: str = ""):
        self.jobs[run] = {"what": what, "state": state, "msg": msg, "time": time.strftime("%H:%M:%S")}

    def switch(self, run: str, to: str, now: bool):
        """Owner side. Runs in a thread; progress shows in status."""
        rd = self.run_dir(run)
        if self.owner(rd) != self.name:
            raise RuntimeError(f"{run} is owned by {self.owner(rd)}: ask it to switch")
        url = self.peer_url(to)
        mine, theirs = code_versions(fresh=True), call(url, "status", {"fresh": 1}, self.cfg["token"])["code"]
        diff = [k for k in {**mine, **theirs} if mine.get(k, {}).get("head") != theirs.get(k, {}).get("head")]
        if diff:
            raise RuntimeError(f"{to} is on other commits ({', '.join(diff)}): run `trainctl.py sync-code {self.name}` on {to}, and rebuild"
                               + "".join(f". {n} doesn't report {k} at all: it has no checkout, or its server is older than that checkout and needs a restart"
                                         for n, c in ((to, theirs), (self.name, mine)) for k in diff if k not in c))
        edited = [f"{n} in {k} ({few(e)})" for n, c in ((self.name, mine), (to, theirs)) for k, v in c.items() if (e := edits_that_count(k, v))]
        if edited:
            raise RuntimeError(f"the commits are the same, the code isn't: uncommitted edits on {'; '.join(edited)}. Commit them, sync-code and rebuild, or undo them")
        # A job not yet started (or stopped) moves like a run: copied, then
        # started there. A running one is not interrupted from here.
        if json.loads((rd / "config.json").read_text()).get("kind") == "job" and running(rd):
            raise RuntimeError(f"{run} is a running job: stop it here first, then switch it")
        was_running = running(rd)
        self.job(run, f"switch to {to}", "stopping")
        try:
            if was_running:
                self.stop(run, now)
                if not self.wait_stopped(run, 3600):
                    raise RuntimeError("ppo did not stop within an hour")
            self.job(run, f"switch to {to}", "copying")
            msg = call(url, "adopt", {"run": run, "from": self.name}, self.cfg["token"], timeout=7200)["ok"]
            atomic_write(rd / "OWNER", to)
            self.job(run, f"switch to {to}", "done", f"now training on {to}: {msg}")
        except Exception as e:
            why = str(e)
            (rd / "STOP").unlink(missing_ok=True)
            if was_running and self.owner(rd) == self.name:
                try:
                    why += f". It goes on here: {self.start(run)}"
                except Exception as e2:
                    why += f". And it could not be started again here: {e2}"
            self.job(run, f"switch to {to}", "failed", why)
            raise RuntimeError(why) from e

    def adopt(self, run: str, frm: str) -> str:
        rd = self.run_dir(run)
        if rd.exists() and running(rd):
            raise RuntimeError(f"{run} is already running here")
        if (rd / "config.json").exists() and self.owner(rd) == self.name:
            # Copying would delete it. A mirror of the other's run names the other as its owner.
            raise RuntimeError(f"{self.name} has a run {run} of its own (iteration {iteration(rd)}): rename its folder there, or give this run another name")
        self.job(run, f"adopt from {frm}", "copying")
        rd.mkdir(parents=True, exist_ok=True)
        atomic_write(rd / "OWNER", frm)  # a folder without one counts as this computer's
        try:
            r = self.pull(run, frm, mirror=True)
            cfg = json.loads((rd / "config.json").read_text())
            # A run from before runs wrote down their program: a copy left in the folder here may be of any age.
            rebuilt = cfg.get("kind") != "job" and not (cfg.get("program") or {}).get("sources")
            if cfg.get("kind") == "job":
                for name in needed_programs(rd):
                    self.local_bin(name)  # raises if it isn't built here
            else:
                self.pick_program(rd, cfg, rebuilt)  # the same, before the run changes hands
            atomic_write(rd / "OWNER", self.name)
            msg = self.start(run, rebuilt=rebuilt)
        except Exception as e:
            atomic_write(rd / "OWNER", frm)
            self.job(run, f"adopt from {frm}", "failed", str(e))
            raise
        self.job(run, f"adopt from {frm}", "done", f"copied {r['bytes'] / 1e6:.1f} MB; {msg}")
        return msg

    # -- watching (mtg runs: a traced room with the run's newest net)
    def watches(self) -> list:
        """Event files the viewer can open: each run's watch/ rooms, and room
        files at the top of the runs folder."""
        out = []
        for p in sorted(self.root.glob("*.jsonl")):
            out.append({"run": "", "file": p.name, "size": p.stat().st_size, "mtime": p.stat().st_mtime})
        for p in sorted(self.root.glob("*/watch/*.jsonl")):
            out.append({"run": p.parent.parent.name, "file": p.name, "size": p.stat().st_size, "mtime": p.stat().st_mtime})
        return sorted(out, key=lambda r: -r["mtime"])

    def events_path(self, run: str, file: str) -> Path:
        if "/" in file or "\\" in file or not file.endswith(".jsonl"):
            raise PermissionError("bad file")
        return (self.run_dir(run) / "watch" / file) if run else self.root / file

    def watch(self, run: str) -> str:
        """Play one traced room: the run's newest net in seat 0 for its layer,
        heuristic seats elsewhere. Runs in the background; the file appears
        in watches when the room is done. The room is always phase's, also for
        a run on Antikythera: the net reads and answers the same there."""
        rd = self.run_dir(run)
        cfg = json.loads((rd / "config.json").read_text())
        name = program(cfg)
        key = {"draft": "pick", "build": "build", "play": "play"}.get(layer_of(name))
        if not key:
            raise RuntimeError(f"{run}: watching needs a Magic run (draft, build or play), not {name}")
        where = "" if ENGINES[name] == "phase" else " (the room plays on phase, the run trains on Antikythera)"
        nets = sorted((rd / "nets").glob("i*.safetensors"))
        if not nets:
            raise RuntimeError(f"{run}: no net yet")
        net = nets[-1]
        it = int(net.stem[1:])
        dirs = self.cfg.get("bin_dirs") or [str(REPO / "mtg" / "target.nosync" / d) for d in ("release", "iter")]
        found = [Path(d) / ("mtg" + EXE) for d in dirs if (Path(d) / ("mtg" + EXE)).exists()]
        if not found:
            raise RuntimeError("no mtg binary: cargo build --release -p mtg-ai --bin mtg")
        mtg = max(found, key=lambda p: p.stat().st_mtime)
        fmt = run_format(rd)
        env = {**os.environ, **load_env(rd), "MTG_FORMAT": fmt}
        if ENGINES[name] != "phase":
            env["MTG_FLOOR_QUICK"] = "0"  # aky-play always looks ahead in full: the net learned from those hints, not from the rougher ones
        seed = secrets.randbelow(1 << 31)
        (rd / "watch").mkdir(exist_ok=True)
        out = rd / "watch" / f"i{it:05d}-{seed}.jsonl"
        players = 8  # a full pod: the net drafts, builds or plays in seat 0
        cmd = [str(mtg), "run", "--format", fmt, "--agents", f"net:{key}={net},heuristic*{players - 1}",
               "--rooms", "1", "--seed", str(seed), "--trace", "--threads", "1",
               "--out", str(out.with_suffix(".part"))]

        def go():
            self.job(run, "watch", "playing", f"iteration {it}, seed {seed}{where}")
            r = subprocess.run(cmd, env=env, capture_output=True, text=True, cwd=str(REPO / "mtg"))
            part = out.with_suffix(".part")
            if r.returncode == 0 and part.exists() and part.stat().st_size:
                os.replace(part, out)
                self.job(run, "watch", "done", out.name + where)
            else:
                part.unlink(missing_ok=True)
                self.job(run, "watch", "failed", (r.stderr or "")[-300:])
        threading.Thread(target=go, daemon=True).start()
        return f"playing a room with iteration {it}'s net{where}"

    def watch_human(self, run: str) -> str:
        """Replay one random held-out 17Lands draft with the draft run's
        newest net: the human's picks beside the net's probabilities
        (mtg-17l replay). Same watch/ folder and viewer as watch()."""
        rd = self.run_dir(run)
        cfg = json.loads((rd / "config.json").read_text())
        if layer_of(program(cfg)) != "draft":
            raise RuntimeError(f"{run}: human drafts need a draft run, not {program(cfg)}")
        nets = sorted((rd / "nets").glob("i*.safetensors"))
        if not nets:
            raise RuntimeError(f"{run}: no net yet")
        net = nets[-1]
        it = int(net.stem[1:])
        dirs = self.cfg.get("bin_dirs") or [str(REPO / "mtg" / "target.nosync" / d) for d in ("release", "iter")]
        found = [Path(d) / ("mtg-17l" + EXE) for d in dirs if (Path(d) / ("mtg-17l" + EXE)).exists()]
        if not found:
            raise RuntimeError("no mtg-17l binary: cargo build --profile iter -p mtg-ai --bin mtg-17l")
        tool = max(found, key=lambda p: p.stat().st_mtime)
        fmt = run_format(rd)
        env = {**os.environ, **load_env(rd), "MTG_FORMAT": fmt}
        set_ = fmt.removeprefix("set:")
        data = REPO / "mtg" / "data.nosync"
        csv = data / "17lands" / f"draft_data_public.{set_}.PremierDraft.csv.gz"
        imp = data / "human" / f"{set_.lower()}-premier" / "import.json"
        if not csv.exists() or not imp.exists():
            raise RuntimeError(f"no held-out 17Lands drafts for {set_} on this computer")
        info = json.loads(imp.read_text())
        nth = secrets.randbelow(int(info["test"]["drafts"]))
        sp = info["split"]
        (rd / "watch").mkdir(exist_ok=True)
        out = rd / "watch" / f"human-i{it:05d}-{nth}.jsonl"
        part = out.with_suffix(".part")
        cmd = [str(tool), "replay", "--net", str(net), "--cards", str(data / "17lands" / "cards.csv"), "--set", set_,
               "--holdout-from", sp["holdout_from"], "--holdout-every", str(sp["holdout_every"]),
               "--nth", str(nth), "--out", str(part)]

        def go():
            import gzip
            self.job(run, "watch", "playing", f"held-out human draft #{nth}, iteration {it}'s net")
            pr = subprocess.Popen(cmd, env=env, stdin=subprocess.PIPE, stderr=subprocess.PIPE, cwd=str(REPO / "mtg"))
            err = b""
            try:
                with gzip.open(csv, "rb") as f:  # the tool stops reading once it has the draft
                    while chunk := f.read(1 << 20):
                        pr.stdin.write(chunk)
            except (BrokenPipeError, OSError):
                pass
            finally:
                try:
                    pr.stdin.close()
                except OSError:
                    pass
                err = pr.stderr.read()
                pr.wait()
            if pr.returncode == 0 and part.exists() and part.stat().st_size:
                os.replace(part, out)
                self.job(run, "watch", "done", err.decode(errors="replace").strip()[-200:] or out.name)
            else:
                part.unlink(missing_ok=True)
                self.job(run, "watch", "failed", err.decode(errors="replace")[-300:])
        threading.Thread(target=go, daemon=True).start()
        return f"replaying held-out human draft #{nth} with iteration {it}'s net"

    def mirror_loop(self):
        while True:
            time.sleep(MIRROR_EVERY)
            for peer in list(self.cfg.get("peers", {})):
                try:
                    st = call(self.peer_url(peer), "status", {}, self.cfg["token"])
                except Exception:
                    continue
                for r in st["runs"]:
                    if r["owner"] != peer:
                        continue
                    rd = self.run_dir(r["run"])
                    if rd.exists() and self.owner(rd) == self.name:
                        continue  # both claim it: leave it for a person to sort out
                    try:
                        self.pull(r["run"], peer, mirror=True)
                        atomic_write(rd / "OWNER", peer)
                    except Exception as e:
                        (self.root / f"{r['run']}.mirror-error").write_text(str(e), encoding="utf-8")


# ---------------------------------------------------------------- environment

def to_portable(v: str) -> str:
    try:
        return "{repo}/" + Path(v).resolve().relative_to(REPO).as_posix()
    except (ValueError, OSError):
        return v


def load_env(rd: Path) -> dict:
    try:
        env = json.loads((rd / "env.json").read_text())
    except (OSError, ValueError):
        return {}
    return {k: v.replace("{repo}", str(REPO)) for k, v in env.items()}


def run_format(rd: Path) -> str:
    """The card list an mtg run plays, written as MTG_FORMAT ("set:DSK",
    "cube:NAME:LIST"): from its env.json, else from its spec, which names a set
    in full. A run that names none is an error, never FDN."""
    env = load_env(rd).get("MTG_FORMAT") or ""
    try:
        spec = json.loads((rd / "spec.json").read_text())["game"].partition(":")[2]
    except (OSError, ValueError, KeyError):
        spec = ""
    if env and spec and ":".join(env.split(":")[:2]).lower() != spec.lower():
        raise RuntimeError(f"{rd.name}: env.json says {env}, but the run was started with {spec}")
    if env or spec.startswith("set:"):
        return env or spec
    raise RuntimeError(f"{rd.name}: no MTG_FORMAT in its env.json, so its card list is unknown")


def run_env() -> dict:
    """This shell's MTG_* and SELFPLAY_* variables, as a new run's env.json keeps them."""
    if os.environ.get("MTG_CARDS_DIR"):
        # Antikythera's own switch for reading its cards from a folder instead of the ones compiled in: a run would play
        # other cards than its program holds, and the folder isn't copied to the other computer.
        sys.exit("MTG_CARDS_DIR is set: Antikythera would play the cards in that folder, not the ones built into aky-play. Unset it for a training run.")
    return {k: ",".join(to_portable(x) if os.path.exists(x) else x for x in v.split(","))
            for k, v in os.environ.items() if k.startswith(ENV_PREFIXES)}


def needed_programs(rd: Path) -> set:
    """The programs a run, or the steps a queue still has to do, will ask this computer for."""
    cfg = json.loads((rd / "config.json").read_text())
    if cfg.get("kind") != "job":
        return {program(cfg)}
    steps = [p.read_text(encoding="utf-8") for p in rd.glob("queue/*/*.json") if not p.with_suffix(".done").exists()]
    return set(re.findall(r"\{bin:([\w-]+)\}", " ".join([json.dumps(cfg), *steps])))


def env_files(rd: Path) -> list[str]:
    try:
        env = json.loads((rd / "env.json").read_text())
    except (OSError, ValueError):
        return []
    out = []
    for v in env.values():
        for part in v.split(","):
            if part.startswith("{repo}/"):
                out.append(part[len("{repo}/"):])
    return out


# ---------------------------------------------------------------- code

def git(repo: Path, *args, check=True) -> str:
    return subprocess.run(["git", "-C", str(repo), *args], capture_output=True, encoding="utf-8", errors="replace", check=check).stdout.strip()


# The engines, each by a crate that mtg/Cargo.toml builds from its checkout.
CHECKOUTS = {"phase": "engine", "antikythera": "antikythera-core"}
SET_UP = {"antikythera"}  # sync-code makes these itself on a computer that has none; phase is cloned once by hand
SOURCE = Path(__file__).read_bytes()  # what this process runs, to tell when the file has moved on
CODE = {"main": ["selfplay", "mtg"], "phase": ["crates", "Cargo.toml"], "antikythera": ["crates", "cards", "Cargo.toml"]}


def repos() -> dict:
    """The checkouts both computers keep on the same commits, this repository first (sync-code goes in this order), then the
    engines in the folders that mtg/Cargo.toml names now: a sync can change them."""
    deps = tomllib.loads((REPO / "mtg" / "Cargo.toml").read_text(encoding="utf-8"))["workspace"].get("dependencies", {})
    folder = {k: d["path"].split("/")[0] for k, d in deps.items() if isinstance(d, dict) and "path" in d}
    out = {"main": REPO, **{k: REPO / "mtg" / folder[c] for k, c in CHECKOUTS.items() if c in folder}}
    if unknown := sorted(set(folder.values()) - {p.name for p in out.values()}):
        raise RuntimeError(f"mtg/Cargo.toml builds from {', '.join(unknown)}, a checkout that trainctl.py doesn't keep in step (CHECKOUTS)")
    return out


def known_repos() -> tuple[dict, str | None]:
    """`repos`, or only this repository and what is wrong with mtg/Cargo.toml: status must still answer."""
    try:
        return repos(), None
    except (OSError, ValueError, KeyError, RuntimeError) as e:  # a TOML error is a ValueError
        return {"main": REPO}, str(e) or repr(e)


def beside(path: str) -> bool:
    """Never part of a program: texts, and the date phase's card download leaves behind. As in mtg/built_from.rs."""
    return path.endswith(".md") or path.endswith("/mtgjson-vintage")


def git_text(root: Path, *args, text: str = "") -> str:
    """git's answer as it is (paths in UTF-8 and unquoted with -z)."""
    r = subprocess.run(["git", "-C", str(root), *args], input=text.encode(), capture_output=True)
    if r.returncode:
        raise RuntimeError(f"git {args[0]} in {root}: {r.stderr.decode(errors='replace').strip()[-400:]}")
    return r.stdout.decode()


def edited(root: Path, paths: list) -> list:
    """Files under PATHS that aren't as committed, new ones too."""
    out = git_text(root, "status", "--porcelain=v1", "-z", "--no-renames", "--untracked-files=all", "--", *paths)
    return sorted(p for l in out.split("\0") if l and not beside(p := l[3:]))


def code_state(root: Path, paths: list) -> dict:
    """Commit, edits and content of what lies under PATHS in a checkout: the same as a program's own account of it. Any change
    here belongs in `state` of mtg/built_from.rs too (trainctl_test.py compares them)."""
    files = {}
    for line in git_text(root, "ls-tree", "-r", "-z", "HEAD", "--", *paths).split("\0"):
        meta, _, path = line.partition("\t")
        if path and not beside(path):
            files[path] = meta.rsplit(" ", 1)[1]
    touched = edited(root, paths)
    here = [p for p in touched if (root / p).is_file()]
    edits = [p for p in touched if p not in here and files.pop(p, None)]
    ids = git_text(root, "hash-object", "--stdin-paths", text="".join(p + "\n" for p in here)).split() if here else []
    if len(ids) != len(here):
        raise RuntimeError(f"git hash-object in {root}: not one line for each file")
    for p, i in zip(here, ids):
        if files.get(p) != i:
            edits.append(p)
        files[p] = i
    # In the order of the bytes, as Rust sorts them.
    text = "".join(f"{i} {p}\n" for p, i in sorted(files.items(), key=lambda x: x[0].encode()))
    return {"commit": git(root, "rev-parse", "HEAD"), "edits": sorted(edits, key=str.encode), "code": git_text(root, "hash-object", "--stdin", text=text).strip()}


def unfinished(p: Path) -> str | None:
    """A merge, rebase or the like that somebody began in a checkout and hasn't ended."""
    for f, what in (("rebase-merge", "rebase"), ("rebase-apply", "rebase"), ("MERGE_HEAD", "merge"), ("CHERRY_PICK_HEAD", "cherry-pick"), ("REVERT_HEAD", "revert")):
        if (p / git(p, "rev-parse", "--git-path", f, check=False)).exists():
            return what
    return None


def edits_that_count(k: str, v: dict) -> list:
    """The uncommitted edits in one checkout (an entry of `code_versions`) that would make a run go on differently after a
    switch. Not those in this repository's Rust code: they reach a run through its program only, and that says what is in it."""
    if v.get("dirty") and "edits" not in v:
        return ["its server is older and doesn't say which: restart it"]
    return [f for f in v.get("edits", []) if k != "main" or not re.match(r"selfplay/(?!train/|tools/)|mtg/(?!tools/|train/)", f)]


_edits: dict = {}


def code_versions(fresh=False) -> dict:
    """The commit of each checkout here, and what is edited in it. One that is missing, or still being set up, is left out.
    Without FRESH the edits can be up to a minute old."""
    out = {}
    for k, p in known_repos()[0].items():
        if not (p / ".git").exists() or setting_up(p).exists():
            continue
        # The folder too: inside a broken checkout git answers for the repository around it.
        got = git(p, "rev-parse", "--show-toplevel", "HEAD", "--abbrev-ref", "HEAD", check=False).splitlines()
        if len(got) != 3 or Path(got[0]).resolve() != p.resolve():
            continue
        _, head, branch = got
        # Antikythera has 33,000 files to look at, and every dashboard asks for this every few seconds.
        t, h, dirty, edits = _edits.get(str(p), (0, "", False, []))
        if fresh or h != head or time.time() - t > 60:
            dirty = any(not beside(l) for l in git(p, "status", "--porcelain", "--untracked-files=no", check=False).splitlines())
            edits = edited(p, CODE[k]) + ([f"a {what} is under way"] if (what := unfinished(p)) else [])
            _edits[str(p)] = (time.time(), head, dirty, edits)
        out[k] = {"head": head, "branch": branch, "dirty": dirty or bool(edits), "edits": edits[:200], "folder": p.name}
        f = shallow_file(p)
        if f.is_file():
            out[k]["shallow"] = f.read_text().split()
    return out


def bundle(repo: str, have: list[str]) -> Path:
    p = repos()[repo]
    out = Path(tempfile.mkdtemp()) / f"{repo}.bundle"
    known = [h for h in have if commit_here(p, h)]
    git(p, "bundle", "create", str(out), "HEAD", *[f"^{h}" for h in known])
    return out


def data_manifest(all_: bool) -> dict:
    out = {}
    for g in DATA + (DATA_ALL if all_ else []):
        for p in REPO.glob(g):
            if p.is_file() and not p.name.endswith((".tmp", ".part")):
                s = p.stat()
                out[p.relative_to(REPO).as_posix()] = [s.st_size, int(s.st_mtime)]
    return out


def sync_data(node: Node, peer: str, all_: bool):
    url = node.peer_url(peer)
    tok = node.cfg["token"]
    m = call(url, "datamanifest", {"all": int(all_)}, tok, timeout=120)
    todo = {k: v for k, v in m.items() if not ((REPO / k).exists() and (REPO / k).stat().st_size == v[0])}
    total = sum(v[0] for v in todo.values())
    print(f"{len(m)} files, {len(todo)} to copy ({total / 1e9:.2f} GB)", flush=True)
    done = 0
    for rel, (size, mtime) in sorted(todo.items()):
        dest = REPO / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        tmp = dest.with_name(dest.name + ".part")
        req = urllib.request.Request(f"{url}/api/datafile?{urllib.parse.urlencode({'path': rel})}", headers={"X-Token": tok})
        with urllib.request.urlopen(req, timeout=120) as r, open(tmp, "wb") as f:
            shutil.copyfileobj(r, f, 1 << 20)
        if tmp.stat().st_size != size:
            tmp.unlink()
            sys.exit(f"{rel}: incomplete copy; rerun to resume")
        os.utime(tmp, (mtime, mtime))
        os.replace(tmp, dest)  # finished files stay: rerunning resumes
        done += size
        print(f"  {rel} ({size / 1e6:.1f} MB)  {100 * done / max(total, 1):.0f}%", flush=True)


def works(p: Path, *args) -> bool:
    return subprocess.run(["git", "-C", str(p), *args], capture_output=True).returncode == 0


def commit_here(p: Path, c: str) -> bool:
    return works(p, "cat-file", "-e", c + "^{commit}")


def setting_up(p: Path) -> Path:
    """This file is in a checkout from its `git init` until its first commit is checked out: it holds nobody's work."""
    return p / ".git" / "tzgolk-setup"


def shallow_file(p: Path) -> Path:
    """Where git lists the commits whose parents it was never given (a clone with --depth)."""
    return p / git(p, "rev-parse", "--git-path", "shallow", check=False)


def fetch_bundle(p: Path, file: Path, ref: str, shallow: list):
    """Fetch a bundle's HEAD into REF. SHALLOW: commits whose parents the sender lacks too. git refuses such a bundle
    until it is told, so those we don't have in full go into our own list first."""
    f = shallow_file(p)
    old = f.read_bytes() if f.is_file() else None

    def whole(c):
        parents = re.findall(r"^parent (\w+)$", git(p, "cat-file", "-p", c, check=False).partition("\n\n")[0], re.M)
        return commit_here(p, c) and all(commit_here(p, x) for x in parents)
    listed = (old or b"").decode().split()
    new = [c for c in shallow if re.fullmatch(r"[0-9a-f]{40,64}", c) and c not in listed and not whole(c)]
    if new:
        f.write_bytes("".join(c + "\n" for c in listed + new).encode())
    try:
        git(p, "fetch", "-q", str(file), f"+HEAD:{ref}")
    except subprocess.CalledProcessError:
        if new:
            f.unlink() if old is None else f.write_bytes(old)
        raise


class Left(Exception):
    """Why sync-code left a checkout as it is."""


def sync_repo(k: str, p: Path, node: Node, peer: str, theirs: dict | None) -> str:
    """Bring one checkout to PEER's commit, or raise Left. Never drops a commit or a change made here."""
    if not theirs:
        raise Left(f"{peer} doesn't report it: it has no checkout at {p.name} there, or its server is older than that checkout and needs a restart")
    if theirs.get("folder", p.name) != p.name and k != "main":
        raise Left(f"{peer} builds it from {theirs['folder']}, this computer from {p.name}: their mtg/Cargo.toml differ")
    want, br = theirs["head"], theirs["branch"]
    # Said each time: what is compiled here is then not what is compiled there.
    lacks = f". NOT IN IT: {peer} has edits there that it hasn't committed ({few(e)})" if (e := theirs.get("edits")) else ""
    if br == "HEAD":
        raise Left(f"{peer} has no branch checked out there")
    if not (p / ".git").exists():
        if k not in SET_UP:
            raise Left(f"no checkout at {p}; clone it first (phase: git clone https://github.com/phase-rs/phase {p})")
        if p.exists() and any(p.iterdir()):
            raise Left(f"{p} has files in it but is no git checkout: move them away first")
        p.mkdir(parents=True, exist_ok=True)
        git(p, "init", "-q")
    only_git = [x.name for x in p.iterdir()] == [".git"]
    top = lambda: Path(git(p, "rev-parse", "--show-toplevel", check=False) or "/").resolve()
    if top() != p.resolve() and only_git:
        git(p, "init", "-q")  # an init that was cut off: until it is whole, git would take the repository around it instead
    if top() != p.resolve():
        raise Left(f"{p / '.git'} is not a working git repository")

    head = git(p, "rev-parse", "-q", "--verify", "HEAD", check=False)
    mark = setting_up(p)
    if not head and not mark.exists() and not only_git:
        raise Left(f"{p} is a repository without a commit, with files that sync-code didn't put there")
    if mark.exists():
        try:
            pid = int(mark.read_text())
        except (OSError, ValueError):
            pid = 0
        if pid != os.getpid() and pid_alive(pid):
            raise Left(f"another sync-code is setting it up (process {pid})")
        if head:
            # git sets HEAD last, so the first checkout was complete. What differs from it by now is somebody's work.
            mark.unlink()
    fresh = not head
    if fresh:
        mark.write_text(str(os.getpid()))
        for lock in (p / ".git").rglob("*.lock"):
            lock.unlink()  # left by a first attempt that was cut off
        # Its card files are compiled in byte for byte, and its longest path is 222 characters: Windows stops at 260 in all.
        git(p, "config", "core.autocrlf", "false")
        git(p, "config", "core.longpaths", "true")
    else:
        if what := unfinished(p):
            raise Left(f"a {what} is under way in it: end or abort it first")
        mine = edited(p, CODE[k])
        if k in SET_UP:
            # Someone else's clone, with Git for Windows' own setting.
            if re.search(r"^i/lf\s+w/(crlf|mixed)", git(p, "ls-files", "--eol"), re.M):
                raise Left("its files have Windows line endings, which would be compiled into the cards"
                           + (f". It also has edits that the cure would delete ({few(mine)}): commit them, then run sync-code again" if mine else
                              f". In {p}: git config core.autocrlf false, git rm -r -q --cached . and git reset --hard; then again. (That deletes edits; there are none now.)"))
            git(p, "config", "core.autocrlf", "false")
            git(p, "config", "core.longpaths", "true")
        if mine and head == want:
            raise Left(f"local changes ({few(mine)}): the commit is {peer}'s ({want[:10]}), the code isn't. Commit them or undo them")

    if head == want and not fresh:
        on = git(p, "rev-parse", "--abbrev-ref", "HEAD")
        return f"up to date ({want[:10]}{'' if on == br else f', on {on}'}){lacks}"
    # Not only the commit but all it needs: a fetch that failed can leave the commit alone behind.
    if not works(p, "rev-list", "--objects", "--quiet", want, "--not", "--all"):
        have = git(p, "rev-list", "--max-count=50", "HEAD").split() if head else []
        req = urllib.request.Request(f"{node.peer_url(peer)}/api/bundle?{urllib.parse.urlencode({'repo': k, 'have': ','.join(have)})}",
                                     headers={"X-Token": node.cfg["token"]})
        with tempfile.TemporaryDirectory() as d:
            tmp = Path(d) / f"{k}.bundle"
            try:
                with urllib.request.urlopen(req, timeout=600) as r, open(tmp, "wb") as f:
                    shutil.copyfileobj(r, f)
            except urllib.error.HTTPError as e:
                raise Left(f"{peer} couldn't send it: {e.read().decode(errors='replace')[:300]}") from None
            fetch_bundle(p, tmp, f"refs/remotes/{peer}/{br}", theirs.get("shallow") or [])
    if not fresh:
        if git(p, "status", "--porcelain", "--untracked-files=no"):
            raise Left(f"local changes ({few(git_text(p, 'diff', '--name-only', '-z', 'HEAD').strip(chr(0)).split(chr(0)))}); fetched {peer}'s {br} but did not merge")
        if mine:
            raise Left(f"local changes: new files ({few(mine)}); fetched {peer}'s {br} but did not merge")
        # Only a fast-forward: commits made here and not on the peer would
        # otherwise vanish from the branch (checkout -B resets it).
        tip = git(p, "rev-parse", "-q", "--verify", f"refs/heads/{br}", check=False)
        if tip and not works(p, "merge-base", "--is-ancestor", tip, want):
            raise Left(f"{br} has commits {peer} doesn't; fetched {peer}'s {br} but did not move {br} "
                       f"(merge it, or have {peer} sync-code from here first)")
        if git(p, "rev-parse", "--abbrev-ref", "HEAD") == "HEAD" and not works(p, "merge-base", "--is-ancestor", head, want):
            raise Left(f"a commit that is on no branch and that {peer} doesn't have is checked out")
    was = git(p, "rev-parse", "--abbrev-ref", "HEAD", check=False) if head else br
    # -f only in a checkout being set up: a first attempt that was cut off may have written some of the files. In others git
    # must also spare files that .gitignore names (results, logs), which it overwrites without a word otherwise.
    git(p, "checkout", "-q", "-f" if fresh else "--no-overwrite-ignore", "-B", br, want)
    if git(p, "rev-parse", "HEAD") != want or git(p, "status", "--porcelain", "--untracked-files=no"):
        raise Left("the checkout is not what the commit says" + (f". Nothing in {p} is anybody's work yet: delete the folder and run sync-code again" if fresh else "; run sync-code again"))
    if fresh:
        mark.unlink()
    left = "" if was in (br, "HEAD") else f"; it was on {was}, which is still there"
    return f"{'set up' if fresh else 'now'} at {want[:10]} ({br}{left}){lacks}"


def build_command() -> list:
    """Builds every crate of mtg/'s workspace; aky-play's is one of them once it is there."""
    load = lambda p: tomllib.loads(p.read_text(encoding="utf-8"))
    # Without one of the engines cargo builds nothing at all, and says so in a way nobody understands.
    away = sorted(p.name for p in repos().values() if not p.is_dir())
    if away:
        raise RuntimeError(f"mtg/Cargo.toml builds from {', '.join(away)}, which isn't on this computer")
    members = load(REPO / "mtg" / "Cargo.toml")["workspace"]["members"]
    return ["cargo", "build", "--release", *(x for m in members for x in ("-p", load(REPO / "mtg" / m / "Cargo.toml")["package"]["name"]))]


def sync_code(node: Node, peer: str) -> int:
    """All checkouts to PEER's commits. 0: they are there."""
    theirs = call(node.peer_url(peer), "status", {"fresh": 1}, node.cfg["token"])["code"]
    left = 0

    def bring(k, p):
        nonlocal left
        try:
            print(f"{k}: {sync_repo(k, p, node, peer, theirs.get(k))}", flush=True)
        except (Left, OSError, RuntimeError, subprocess.CalledProcessError) as e:
            left += 1
            print(f"{k}: NOT UPDATED: {(getattr(e, 'stderr', None) or str(e)).strip()[-600:]}", flush=True)

    bring("main", REPO)
    if Path(__file__).read_bytes() != SOURCE:
        print("trainctl.py itself has changed: going on with the new one (its server here needs a restart)", flush=True)
        return subprocess.run([sys.executable, __file__, "sync-code", peer]).returncode
    try:
        engines = repos()  # only now: the first step may have changed the folders they are in
    except (OSError, ValueError, KeyError, RuntimeError) as e:
        print(f"NOT READY TO BUILD: {e}", flush=True)
        return 1
    for k, p in engines.items():
        if k != "main":
            bring(k, p)
    if not left:
        try:
            print("rebuild: cd mtg && " + " ".join(build_command()))
        except RuntimeError as e:
            left = 1
            print(f"NOT READY TO BUILD: {e}")
    return 1 if left else 0


# ---------------------------------------------------------------- http

def call(url: str, action: str, args: dict, token: str, timeout: float = 30):
    if action in ("status", "manifest", "log", "datamanifest", "evals", "analysis"):
        req = urllib.request.Request(f"{url}/api/{action}?{urllib.parse.urlencode(args)}", headers={"X-Token": token})
    else:
        req = urllib.request.Request(f"{url}/api/{action}", data=json.dumps(args).encode(), method="POST",
                                     headers={"X-Token": token, "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            return json.loads(r.read())
    except urllib.error.HTTPError as e:
        raise RuntimeError(f"{url}: {e.read().decode(errors='replace')}") from None


def fetch(url: str, tok: str, q: dict, dest: Path):
    """GET /api/file into dest, atomically."""
    dest.parent.mkdir(parents=True, exist_ok=True)
    tmp = dest.with_name(dest.name + ".part")
    req = urllib.request.Request(f"{url}/api/file?{urllib.parse.urlencode(q)}", headers={"X-Token": tok})
    with urllib.request.urlopen(req, timeout=120) as r, open(tmp, "wb") as f:
        shutil.copyfileobj(r, f, 1 << 20)
    os.replace(tmp, dest)


def remote_collect(peer: str, payload: dict, timeout: float) -> bytes:
    """Ask PEER to play a share of an iteration (see Node.helper_collect);
    returns its output directory as a tar. Used by train/shared_collect.py."""
    cfg = load_cfg()
    url = cfg["peers"][peer].rstrip("/")
    req = urllib.request.Request(f"{url}/api/collect", data=json.dumps(payload).encode(), method="POST",
                                 headers={"X-Token": cfg["token"], "Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            return r.read()
    except urllib.error.HTTPError as e:
        raise RuntimeError(e.read().decode(errors="replace")) from None


def read_log(rd: Path, since: int) -> list:
    rows = []
    try:
        with open(rd / "log.jsonl") as f:
            for line in f:
                try:
                    r = json.loads(line)
                except ValueError:
                    continue
                if r.get("iter", 0) > since:
                    keep = {k: v for k, v in r.items() if isinstance(v, (int, float, str)) or k == "groups"}
                    rows.append(keep)
    except OSError:
        pass
    return rows


EVAL_NAME = re.compile(r"^i(\d+)-vs-(.+)\.json$")


def read_evals(rd: Path) -> list:
    """The run's arena results (RUN/eval/iNNNNN-vs-X.json, written by ppo.py
    every --eval-every iterations): one row per file, oldest first. An eval
    against an earlier iterate of the run (vs-iMMMMM) is reported as "past"."""
    rows = []
    d = rd / "eval"
    if not d.is_dir():
        return rows
    for p in d.iterdir():
        m = EVAL_NAME.match(p.name)
        if not m:
            continue
        try:
            r = json.loads(p.read_text())
        except (OSError, ValueError):
            continue
        vs = m.group(2)
        row = {"iter": int(m.group(1)), "vs": "past" if re.fullmatch(r"i\d+", vs) else vs}
        if row["vs"] == "past":
            row["past_iter"] = int(vs[1:])
        for k in ("win", "win_ci95", "margin", "margin_ci95", "games"):
            if isinstance(r.get(k), (int, float)):
                row[k] = r[k]
        rows.append(row)
    rows.sort(key=lambda r: (r["iter"], r["vs"]))
    return rows


def make_handler(node: Node):
    here = Path(__file__).with_name("trainctl.html")
    viewer = REPO / "mtg" / "viewer" / "index.html"

    class H(http.server.BaseHTTPRequestHandler):
        def log_message(self, *a):
            pass

        def send(self, code, body, ctype="application/json"):
            if not isinstance(body, (bytes, str)):
                body = json.dumps(body)
            if isinstance(body, str):
                body = body.encode()
            self.send_response(code)
            self.send_header("Content-Type", ctype)
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(body)

        def authed(self, q) -> bool:
            t = self.headers.get("X-Token") or q.get("t", [""])[0]
            return secrets.compare_digest(t, node.cfg["token"])

        def do_GET(self):
            u = urllib.parse.urlparse(self.path)
            q = urllib.parse.parse_qs(u.query)
            arg = lambda k, d="": q.get(k, [d])[0]
            if u.path in ("/", "/index.html"):
                # utf-8 explicitly: Windows' default (cp1252) can't read these pages.
                return self.send(200, here.read_text(encoding="utf-8"), "text/html; charset=utf-8")
            if u.path in ("/viewer", "/viewer/", "/viewer/index.html") and viewer.exists():
                return self.send(200, viewer.read_text(encoding="utf-8"), "text/html; charset=utf-8")
            if not self.authed(q):
                return self.send(403, {"error": "token"})
            try:
                if u.path == "/api/status":
                    return self.send(200, node.status(fresh=arg("fresh") == "1"))
                if u.path == "/api/cluster":
                    out = [node.status()]
                    for peer, url in node.cfg.get("peers", {}).items():
                        try:
                            out.append(call(url.rstrip("/"), "status", {}, node.cfg["token"], timeout=5))
                        except Exception as e:
                            out.append({"name": peer, "error": str(e)})
                    return self.send(200, out)
                if u.path == "/api/log":
                    m, run = arg("machine", node.name), arg("run")
                    if m != node.name:
                        return self.send(200, call(node.peer_url(m), "log", {"run": run, "since": arg("since", "0")},
                                                   node.cfg["token"]))
                    return self.send(200, read_log(node.run_dir(run), int(arg("since", "0"))))
                if u.path == "/api/analysis":
                    m, run = arg("machine", node.name), arg("run")
                    if m != node.name:
                        return self.send(200, call(node.peer_url(m), "analysis", {"run": run}, node.cfg["token"], timeout=60))
                    return self.send(200, node.analysis(run))
                if u.path == "/api/reference":
                    # The 17Lands reference for a set (mtg/tools/human_reference.py).
                    st = re.sub(r"[^a-z0-9]", "", arg("set").lower())
                    f = REPO / "mtg" / "data.nosync" / "human" / f"{st}-17l-reference.json"
                    if not f.exists():
                        return self.send(404, {"error": f"no 17Lands reference for {st or '?'}: run mtg/tools/human_reference.py --set {st.upper() or 'SET'}"})
                    return self.send(200, f.read_bytes(), "application/json")
                if u.path == "/api/evals":
                    m, run = arg("machine", node.name), arg("run")
                    if m != node.name:
                        return self.send(200, call(node.peer_url(m), "evals", {"run": run}, node.cfg["token"]))
                    return self.send(200, read_evals(node.run_dir(run)))
                m = arg("machine", node.name)
                if u.path in ("/api/watches", "/api/events") and m != node.name:
                    # Another computer's files, through this server.
                    q2 = {k: v[0] for k, v in q.items() if k not in ("machine", "t")}
                    req = urllib.request.Request(f"{node.peer_url(m)}{u.path}?{urllib.parse.urlencode(q2)}",
                                                 headers={"X-Token": node.cfg["token"]})
                    with urllib.request.urlopen(req, timeout=120) as r:
                        return self.send(200, r.read(), r.headers.get("Content-Type", "application/json"))
                if u.path == "/api/watches":
                    return self.send(200, node.watches())
                if u.path == "/api/events":
                    return self.send(200, node.events_path(arg("run"), arg("file")).read_bytes(), "text/plain; charset=utf-8")
                if u.path == "/api/datamanifest":
                    return self.send(200, data_manifest(arg("all") == "1"))
                if u.path == "/api/datafile":
                    rel = arg("path")
                    if rel not in data_manifest(True):
                        return self.send(403, {"error": "not a shared data file"})
                    return send_file(self, REPO / rel)
                if u.path == "/api/manifest":
                    return self.send(200, node.manifest(arg("run")))
                if u.path == "/api/file":
                    return send_file(self, node.file_path(arg("run"), arg("path"), arg("aux") == "1"))
                if u.path == "/api/bundle":
                    b = bundle(arg("repo"), [h for h in arg("have").split(",") if h])
                    data = b.read_bytes()
                    shutil.rmtree(b.parent, ignore_errors=True)
                    return self.send(200, data, "application/octet-stream")
                return self.send(404, {"error": "no such page"})
            except Exception as e:
                return self.send(500, {"error": str(e)})

        def do_POST(self):
            u = urllib.parse.urlparse(self.path)
            if not self.authed({}):
                return self.send(403, {"error": "token"})
            n = int(self.headers.get("Content-Length") or 0)
            a = json.loads(self.rfile.read(n) or b"{}")
            try:
                m = a.get("machine", node.name)
                if m != node.name:  # the dashboard of one computer controls the others through it
                    return self.send(200, call(node.peer_url(m), u.path.rsplit("/", 1)[1],
                                               {k: v for k, v in a.items() if k != "machine"}, node.cfg["token"]))
                act = u.path.rsplit("/", 1)[1]
                run = a.get("run", "")
                if act == "stop":
                    node.stop(run, bool(a.get("now")))
                    return self.send(200, {"ok": f"stopping {run}" + (" now" if a.get("now") else " after this iteration")})
                if act == "start":
                    return self.send(200, {"ok": node.start(run, rebuilt=bool(a.get("rebuilt")))})
                if act == "switch":
                    node.peer_url(a["to"])

                    def go():
                        try:
                            node.switch(run, a["to"], bool(a.get("now")))
                        except Exception as e:
                            (node.run_dir(run) / "trainctl.err").write_text(str(e), encoding="utf-8")
                    threading.Thread(target=go, daemon=True).start()
                    return self.send(200, {"ok": f"switching {run} to {a['to']}"})
                if act == "collect":
                    return self.send(200, node.helper_collect(a), "application/x-tar")
                if act == "helpers":
                    return self.send(200, {"ok": node.set_helpers(run, list(a.get("helpers") or []))})
                if act == "watch":
                    return self.send(200, {"ok": node.watch(run)})
                if act == "watch_human":
                    return self.send(200, {"ok": node.watch_human(run)})
                if act == "adopt":
                    return self.send(200, {"ok": node.adopt(run, a["from"])})
                return self.send(404, {"error": f"no action {act}"})
            except Exception as e:
                return self.send(500, {"error": str(e)})

    return H


# ---------------------------------------------------------------- cli

def lan_ip() -> str:
    try:
        s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        s.connect(("10.255.255.255", 1))  # no packet is sent; picks the LAN interface
        ip = s.getsockname()[0]
        s.close()
        return ip
    except OSError:
        return "127.0.0.1"


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("init", help="set up this computer")
    p.add_argument("--name", required=True)
    p.add_argument("--port", type=int, default=8765)
    p.add_argument("--runs", default=str(REPO / "mtg" / "data.nosync" / "runs"))
    p.add_argument("--threads", type=int, help="collect threads (default: cores - 2)")
    p.add_argument("--device", default="cpu", help="torch device for updates (see mtg/tools/bench.py)")
    p.add_argument("--token", help="the shared token (default: copy the other computer's, or make one)")
    p = sub.add_parser("pair", help="add another computer")
    p.add_argument("name")
    p.add_argument("url")
    p = sub.add_parser("serve", help="run the server and dashboard")
    p.add_argument("--no-mirror", action="store_true")
    p.add_argument("--no-analyze", action="store_true", help="don't run mtg/tools/run_analyze.py on this computer's runs")
    sub.add_parser("status")
    for c in ("stop", "start"):
        p = sub.add_parser(c)
        p.add_argument("run")
        p.add_argument("--machine")
        if c == "stop":
            p.add_argument("--now", action="store_true", help="interrupt the current iteration")
        else:
            p.add_argument("--rebuilt", action="store_true", help="go on with this computer's newest build instead of the run's own program; ppo.py writes the change down")
    p = sub.add_parser("switch", help="move a run to another computer and resume it there")
    p.add_argument("run")
    p.add_argument("to")
    p.add_argument("--now", action="store_true", help="interrupt the current iteration instead of finishing it")
    p = sub.add_parser("helpers", help="let other computers play part of each iteration of RUN: trainctl.py helpers RUN pc [mac2 ...] (none: stop sharing)")
    p.add_argument("run")
    p.add_argument("names", nargs="*")
    p = sub.add_parser("new", help="start a new run owned by this computer: trainctl.py new RUN -- PPO ARGS")
    p.add_argument("run")
    p.add_argument("ppo_args", nargs=argparse.REMAINDER)
    p = sub.add_parser("sync-data", help="copy generated card data and human data from another computer (resumable)")
    p.add_argument("peer")
    p.add_argument("--all", action="store_true", help="also the 17Lands downloads and pretraining shards (~8 GB)")
    p = sub.add_parser("sync-code", help="fetch this repo, phase and Antikythera from another computer (fast-forward only; sets Antikythera up if it isn't there)")
    p.add_argument("peer")
    a = ap.parse_args()
    for f in (sys.stdout, sys.stderr):
        f.reconfigure(encoding="utf-8", errors="replace")  # Windows' own (cp1252) lacks letters that card names have

    if a.cmd == "init":
        cfg = json.loads(CONFIG.read_text()) if CONFIG.exists() else {}
        cfg.update({"name": a.name, "port": a.port, "runs": a.runs, "device": a.device,
                    "token": a.token or cfg.get("token") or secrets.token_urlsafe(16)})
        if a.threads:
            cfg["threads"] = a.threads
        cfg.setdefault("peers", {})
        save_cfg(cfg)
        print(f"{CONFIG} written. Token (give it to the other computer's init --token): {cfg['token']}")
        return
    cfg = load_cfg()
    node = Node(cfg)
    if a.cmd == "pair":
        cfg.setdefault("peers", {})[a.name] = a.url.rstrip("/")
        save_cfg(cfg)
        try:
            st = call(a.url.rstrip("/"), "status", {}, cfg["token"], timeout=5)
            print(f"paired with {st['name']} ({st['host']}, {st['os']}, {st['cpus']} threads)")
        except Exception as e:
            print(f"saved, but {a.url} did not answer yet ({e})")
        return
    if a.cmd == "serve":
        if not a.no_mirror:
            threading.Thread(target=node.mirror_loop, daemon=True).start()
        threading.Thread(target=LIVE.loop, daemon=True).start()
        if not a.no_analyze:
            threading.Thread(target=node.analyze_loop, daemon=True).start()
        # Another server on the port (even on 127.0.0.1 only) would silently
        # take this computer's own requests: refuse instead.
        try:
            socket.create_connection(("127.0.0.1", cfg["port"]), timeout=1).close()
            sys.exit(f"port {cfg['port']} is already in use on this computer (another trainctl serve, or another server); stop it or change the port with init --port")
        except OSError:
            pass
        srv = http.server.ThreadingHTTPServer(("0.0.0.0", cfg["port"]), make_handler(node))
        print(f"{node.name}: dashboard at http://{lan_ip()}:{cfg['port']}/?t={cfg['token']}", flush=True)
        try:
            srv.serve_forever()
        except KeyboardInterrupt:
            print("server stopped (training runs keep going)")
        return

    url = f"http://127.0.0.1:{cfg['port']}"
    tok = cfg["token"]
    if a.cmd == "status":
        ms = cluster(url, tok)
        known = list(dict.fromkeys(k for m in ms for k in m.get("code", {})))
        for m in ms:
            if "error" in m:
                print(f"{m['name']}: unreachable ({m['error']})")
                continue
            code = " ".join(f"{k}@{v['head'][:8]}{'*' if v['dirty'] else ''}" if (v := m["code"].get(k)) else f"{k}@none" for k in known)
            print(f"{m['name']} ({m['host']}, {m['cpus']} threads, load {m['load']}) {code}"
                  + ("  [its server runs older code: restart it]" if m.get("stale") else ""))
            if m.get("code_error"):
                print(f"  ENGINES UNKNOWN: {m['code_error']}")
            for k, v in m["code"].items():
                if v.get("edits"):
                    print(f"  {k} isn't as committed: {few(v['edits'], 5)}")
            for r in m["runs"]:
                if r["owner"] != m["name"]:
                    continue
                state = "running" if r["running"] else "stopped"
                print(f"  {r['run']:24} {state:8} iteration {r['iter']}/{r['iters']}"
                      + (f"  {r['sec_per_iter']:.0f}s/it" if r.get("sec_per_iter") else "")
                      + (f"  [{r['job']['what']}: {r['job']['state']} {r['job']['msg']}]" if r.get("job") else ""))
        return
    if a.cmd == "new":
        rd = node.run_dir(a.run)
        if rd.exists():
            sys.exit(f"{rd} exists: use start")
        env = run_env()
        args = [x for x in a.ppo_args if x != "--"]
        prog = Path(given(args, "--bin") or "")
        if program({"bin": str(prog)}) in ENGINES and prog.is_file() and (why := behind(prog)):
            print(f"note: {prog.name} isn't what the checkouts would give now: {why}")
        rd.mkdir(parents=True)
        atomic_write(rd / "env.json", json.dumps(env, indent=1))
        atomic_write(rd / "OWNER", node.name)
        # The first launch writes config.json; later starts go through `start`.
        cmd = [sys.executable, str(PPO), "--run", str(rd), *args]
        if not given(args, "--threads"):
            cmd += ["--threads", str(node.threads())]
        if not given(args, "--device"):
            cmd += ["--device", device()]
        kw = {"creationflags": 0x00000200 | 0x00000008} if os.name == "nt" else {"start_new_session": True}
        p = subprocess.Popen(cmd, cwd=str(REPO), env=dict(os.environ, TRAINCTL_MACHINE=node.name), stdout=open(rd / "ppo.out", "ab"), stderr=subprocess.STDOUT,
                             stdin=subprocess.DEVNULL, **kw)
        print(f"started {a.run} (pid {p.pid}); log in {rd / 'ppo.out'}")
        return
    if a.cmd == "helpers":
        owner = next((r["owner"] for m in cluster(url, tok) if "runs" in m for r in m["runs"]
                      if r["run"] == a.run and r["owner"] == m["name"]), node.name)
        print(call(url, "helpers", {"machine": owner, "run": a.run, "helpers": a.names}, tok).get("ok"))
        return
    if a.cmd == "sync-data":
        sync_data(node, a.peer, a.all)
        return
    if a.cmd == "sync-code":
        sys.exit(sync_code(node, a.peer))
    body = {"run": a.run}
    if getattr(a, "machine", None):
        body["machine"] = a.machine
    if a.cmd == "stop":
        body["now"] = a.now
    if a.cmd == "start":
        body["rebuilt"] = a.rebuilt
    if a.cmd == "switch":
        body.update(to=a.to, now=a.now)
    print(call(url, a.cmd, body, tok).get("ok"))
    if a.cmd == "switch":
        last = None
        while True:
            time.sleep(3)
            r = next((x for x in call(url, "status", {}, tok)["runs"] if x["run"] == a.run), {})
            job = r.get("job") or {}
            now = f"  {job.get('state', '?')} {job.get('msg', '')}"
            if now != last:
                print(now, flush=True)
                last = now
            if job.get("state") in ("done", "failed"):
                break


def cluster(url, tok):
    req = urllib.request.Request(f"{url}/api/cluster", headers={"X-Token": tok})
    with urllib.request.urlopen(req, timeout=15) as r:
        return json.loads(r.read())


if __name__ == "__main__":
    signal.signal(signal.SIGINT, signal.default_int_handler)
    main()
