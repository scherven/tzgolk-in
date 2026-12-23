"""Run `mtg-play extras` on every finished chunk of a gen_selfplay folder (skips chunks already done).
usage: python extras_all.py BIN DATA_DIR THREADS"""
import subprocess, sys
from pathlib import Path
bin_, data, threads = sys.argv[1], Path(sys.argv[2]), sys.argv[3]
for d in sorted(data.glob("c[0-9][0-9][0-9]")):
    if not (d / "done").exists() or (d / "extras.done").exists():
        continue
    subprocess.run([bin_, "extras", "--dir", str(d), "--threads", threads], check=True, stdout=subprocess.DEVNULL)
    (d / "extras.done").write_text("ok")
    print(d.name, "extras done", flush=True)
