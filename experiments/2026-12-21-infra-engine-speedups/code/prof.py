"""Fresh profiles of bin2/{old,new}: self-play on one thread, combat one creature at a time, with macOS `sample` at 1 ms.
FDN, DSK and KTK, 40 s each and arm, one after the other. Files: prof/ARM-SET.txt; a file that is there is not made again."""
import argparse, os, shutil, subprocess, sys, time
from pathlib import Path
E = Path(__file__).resolve().parent; REPO = next(p for p in E.parents if (p / "mtg/tools/engine_check.py").is_file())
sys.path.insert(0, str(REPO / "mtg/tools")); sys.dont_write_bytecode = True
import engine_check as ec
class C(ec.Check):
    def __init__(s): s.a = argparse.Namespace(data=None, cards=str(E / "cards")); s.data = None; s.phase, s.cards = ec.card_files(s.a)
c = C(); O = E / "prof"; O.mkdir(exist_ok=True); SECS = int(sys.argv[1]) if len(sys.argv) > 1 else 40
for s in ("FDN", "DSK", "KTK"):
    for arm in ("old", "new"):
        f = O / f"{arm}-{s}.txt"
        if f.exists(): continue
        part = O / f"{arm}-{s}.part"; shutil.rmtree(part, ignore_errors=True)
        with open(O / f"{arm}-{s}.log", "w") as g:
            p = subprocess.Popen([str(E / "bin2" / arm), "collect", "--net", str(c.file(f"nets/{s}-1.safetensors")), "--out", str(part), "--games", "2000", "--threads", "1", "--lanes", "64", "--seed", "101"], env=c.env(s, 1), stdin=subprocess.DEVNULL, stdout=g, stderr=subprocess.STDOUT)
            try:
                time.sleep(15)  # past the start-up
                if p.poll() is not None: sys.exit(f"{f}: the program ended early, code {p.returncode}")
                subprocess.run(["/usr/bin/sample", str(p.pid), str(SECS), "1", "-file", f"{f}.tmp"], check=True, stdout=subprocess.DEVNULL)
            finally:
                p.terminate(); p.wait()
        shutil.rmtree(part, ignore_errors=True); os.replace(f"{f}.tmp", f); print(f.name, f.stat().st_size, flush=True)
