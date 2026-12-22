"""Sample every rustc of the running build: crate, wall, CPU, peak footprint, threads. Writes crates.json; ends when cargo does."""
import ctypes, json, os, re, subprocess, sys, time
E = os.path.dirname(os.path.abspath(__file__)); cargo = int(sys.argv[1]); out = f"{E}/crates-{sys.argv[2]}.json"
lib = ctypes.CDLL("/usr/lib/libproc.dylib")
def footprint(pid):
    b = (ctypes.c_uint64 * 32)()
    return b[9] if lib.proc_pid_rusage(pid, 0, ctypes.byref(b)) == 0 else 0
def secs(t):
    p = [float(x) for x in re.split("[:]", t.replace("-", ":"))]; r = 0
    for x in p: r = r * 60 + x
    return r
seen, curve = {}, []
while True:
    try: os.kill(cargo, 0)
    except OSError: break
    now = time.time()
    for l in subprocess.run(["ps", "-axo", "pid=,ppid=,time=,etime=,args="], capture_output=True, text=True).stdout.splitlines():
        pid, pp, cpu, el, args = l.split(None, 4)
        if int(pp) != cargo or "--crate-name" not in args: continue
        name = re.search(r"--crate-name (\S+)", args)[1] + (" (bin)" if "--crate-type bin" in args else "")
        m = footprint(int(pid)); d = seen.setdefault(pid, {"crate": name, "peak": 0}); d["peak"] = max(d["peak"], m); d["cpu"] = secs(cpu); d["wall"] = secs(el)
        curve.append([round(now), name, round(m / 1e9, 2), d["cpu"], d["wall"]])
    json.dump({"crates": sorted(seen.values(), key=lambda d: -d["cpu"]), "curve": curve}, open(out + ".tmp", "w")); os.replace(out + ".tmp", out)
    time.sleep(3)
