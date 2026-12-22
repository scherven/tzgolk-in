"""Build mtg-play of one arm (old or new) with the build setting of setting.json. usage: build.py ARM [JOBS]
setting.json: {"name": "units16", "profile": "iter", "env": {"CARGO_PROFILE_ITER_CODEGEN_UNITS": "16"}, "args": []}; both arms must use the same.
Each setting has its own target folder, so a stopped build goes on where it was. Skips an arm that is built with this setting.
Ends its own compile when swap passes 11 GB or free memory falls under 12%. Copies the program to bin/ARM. Runs again safely."""
import collections, ctypes, json, os, re, shutil, signal, subprocess, sys, time
E = os.path.dirname(os.path.abspath(__file__))
BIN = f"{E}/{os.environ.get('BIN', 'bin')}"  # where the programs go
os.makedirs(BIN, exist_ok=True)
arm, jobs = sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else "4"
if os.path.exists(f"{E}/HOLD-{arm}"):
    sys.exit(f"{arm}: held, not built (HOLD-{arm})")
try:
    SET = json.load(open(f"{E}/setting.json"))
except OSError:
    sys.exit("setting.json is missing: choose the build setting first")
TARGET, NOTE = f"{E}/target-{SET['name']}.nosync", f"{BIN}/{arm}.setting"
if os.path.exists(f"{BIN}/{arm}") and os.path.exists(NOTE) and json.load(open(NOTE)) == SET:
    sys.exit(print(f"{arm}: already built with {SET['name']}"))
lib = ctypes.CDLL("/usr/lib/libproc.dylib")
def footprint(pid):
    b = (ctypes.c_uint64 * 32)()
    return b[9] if lib.proc_pid_rusage(pid, 0, ctypes.byref(b)) == 0 else 0
def ctl(k): return subprocess.run(["sysctl", "-n", k], capture_output=True, text=True).stdout
log = open(f"{E}/build-{arm}.log", "w")
env = {k: v for k, v in os.environ.items() if k not in ("RUSTFLAGS", "CARGO_INCREMENTAL") and not k.startswith("CARGO_PROFILE_")} | SET["env"]
cmd = ["cargo", "build", "--offline", "-j", jobs, "--profile", SET["profile"], "--bin", "mtg-play", "--target-dir", TARGET] + SET.get("args", [])
p = subprocess.Popen(cmd, cwd=f"{E}/{arm}{os.environ.get('SRC', '')}/mtg", env={**env, "CARGO_TERM_COLOR": "never"}, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
stop = lambda *_: os.killpg(p.pid, signal.SIGTERM)
signal.signal(signal.SIGINT, stop); signal.signal(signal.SIGTERM, stop)
t0, peak, topswap, minfree, why, last = time.time(), 0, 0, 100, "", 0
while p.poll() is None:
    ps = [l.split() for l in subprocess.run(["ps", "-axo", "pid=,pgid="], capture_output=True, text=True).stdout.splitlines()]
    peak_now = max([footprint(int(a)) for a, g in ps if int(g) == p.pid] or [0])
    swap, free = float(re.search(r"used = ([\d.]+)M", ctl("vm.swapusage"))[1]), int(ctl("kern.memorystatus_level"))
    peak, topswap, minfree = max(peak, peak_now), max(topswap, swap), min(minfree, free)
    if time.time() - last > 20:
        last = time.time(); print(f"{last - t0:5.0f}s biggest {peak_now / 1e9:.1f} GB, swap {swap / 1024:.1f} GB, free {free}%", file=open(f"{E}/build-{arm}.mem", "a"), flush=True)
    if not why and (swap > 11 * 1024 or free < 12):
        why = f"stopped by me: swap {swap / 1024:.1f} GB, free {free}%"; stop()
    time.sleep(2)
print(f"{arm}: exit code {p.returncode}, {time.time() - t0:.0f} s, biggest process {peak / 1e9:.1f} GB, highest swap {topswap / 1024:.1f} GB, lowest free {minfree}% {why}")
if p.returncode == 0:
    shutil.copy2(f"{TARGET}/{SET['profile']}/mtg-play", f"{BIN}/{arm}.tmp"); os.replace(f"{BIN}/{arm}.tmp", f"{BIN}/{arm}"); json.dump(SET, open(NOTE, "w"))
else:
    print(open(f"{E}/build-{arm}.log").read()[-1500:])
sys.exit(p.returncode if p.returncode >= 0 else 1)
