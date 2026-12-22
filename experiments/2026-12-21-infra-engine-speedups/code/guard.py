#!/usr/bin/env python3.12
"""Run a command and stop it (its own process group only) if one of its processes uses too much memory.
usage: guard.py LIMIT_GB LOG -- CMD ARGS...     footprint = what `top` calls MEM, compressed pages included
Prints the peak per process name, the exit code and the wall time. Ctrl-C and SIGTERM stop the command too."""
import collections, ctypes, os, signal, subprocess, sys, time

limit, log = float(sys.argv[1]) * 1e9, sys.argv[2]
cmd = sys.argv[sys.argv.index("--") + 1:]
lib = ctypes.CDLL("/usr/lib/libproc.dylib")


def footprint(pid):
    """ri_phys_footprint from proc_pid_rusage (rusage_info_v0: uuid 16 bytes, then u64 fields)."""
    buf = (ctypes.c_uint64 * 32)()
    if lib.proc_pid_rusage(pid, 0, ctypes.byref(buf)) != 0:
        return 0
    return buf[2 + 7]  # user, system, pkg_idle, interrupt wakeups, pageins, wired, resident, phys_footprint


def group(pgid):
    out = subprocess.run(["ps", "-axo", "pid=,pgid=,comm="], capture_output=True, text=True).stdout
    for l in out.splitlines():
        p, g, c = l.split(None, 2)
        if int(g) == pgid:
            yield int(p), os.path.basename(c)


p = subprocess.Popen(cmd, start_new_session=True)
for s in (signal.SIGINT, signal.SIGTERM):
    signal.signal(s, lambda *_: os.killpg(p.pid, signal.SIGTERM))
t0, peak, why, last = time.time(), collections.Counter(), "", 0
with open(log, "a") as f:
    while p.poll() is None:
        now = [(footprint(i), i, c) for i, c in group(p.pid)]
        for m, i, c in now:
            peak[c] = max(peak[c], m)
        top = max(now, default=(0, 0, ""))
        if time.time() - last > 15:
            last = time.time()
            print(f"{last - t0:6.0f}s  {top[0] / 1e9:5.2f} GB  {top[2]} {top[1]}", file=f, flush=True)
        if top[0] > limit and not why:
            why = f"stopped: {top[2]} (pid {top[1]}) reached {top[0] / 1e9:.2f} GB, limit {limit / 1e9:.1f}"
            os.killpg(p.pid, signal.SIGTERM)
        time.sleep(1)
print("peak footprint", {k: f"{v / 1e9:.2f} GB" for k, v in peak.most_common(4)}, f"rc {p.returncode} {time.time() - t0:.0f}s", why)
sys.exit(p.returncode if p.returncode >= 0 else 1)
