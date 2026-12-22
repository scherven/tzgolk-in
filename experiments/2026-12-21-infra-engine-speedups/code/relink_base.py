#!/usr/bin/env python3.12
"""Builds mtg-play and mtg (iter profile) from the sources in lab/build, on top
of the engine libraries already compiled in mtg/target.nosync at 2026-12-21
20:02 (phase 996879e820, before the other session's merge began). Compiling the
engine again needs 7+ GB of memory, which this Mac does not have to spare
tonight; the crates built here need about 1 GB.

    mtg/data.nosync/lab/build/sync.sh && python3.12 mtg/data.nosync/lab/build/relink.py [check|test|bin ...]
"""
import glob, os, re, subprocess, sys, time

R = "/Users/simonchervenak/Documents/GitHub/tzgolk-in"
B = f"{R}/mtg/data.nosync/lab/perfws/basews/mtg"
T = f"{R}/mtg/target.nosync/iter/build"
OUT = f"{R}/mtg/data.nosync/lab/perfws/basews/relink.nosync"
os.makedirs(f"{OUT}/inc", exist_ok=True)
FIXED = {"engine": "phase-engine/446065ba8471f5da", "phase_ai": "phase-ai/eaef2de90c3b0a25", "draft_core": "draft-core/d1b2ff1b46d94ac6"}
FLAGS = ["-Z", "embed-metadata=no", "-C", "opt-level=3", "-C", "embed-bitcode=no", "-C", "codegen-units=256",
         "-C", "debuginfo=line-tables-only", "-C", "split-debuginfo=unpacked"]
MINE = {}


def version_of(d):
    for f in glob.glob(f"{d}/out/*.d"):
        m = re.search(r"index\.crates\.io-[0-9a-f]+/[\w-]+?-(\d+\.\d+\.\d+)", open(f).read())
        if m:
            return m[1]
    return ""


def unit(crate, want=""):
    """The newest compiled unit of a crate whose version starts with `want`."""
    if crate in FIXED:
        d = f"{T}/{FIXED[crate]}"
    else:
        c = [d for d in glob.glob(f"{T}/{crate.replace('_', '-')}/*") + glob.glob(f"{T}/{crate}/*")
             if glob.glob(f"{d}/out/lib*.rmeta") and version_of(d).startswith(want)]
        assert c, f"no compiled {crate} {want}"
        d = max(c, key=lambda d: os.path.getmtime(glob.glob(f"{d}/out/lib*.rmeta")[0]))
    return glob.glob(f"{d}/out/lib*.rmeta")[0], glob.glob(f"{d}/out/lib*.rlib")[0]


def rustc(crate, src, kind, deps, manifest, edition="2021", emit="metadata,link", extra=()):
    ex = []
    for name, (crate_, want) in deps.items():
        metas = MINE.get(crate_) or unit(crate_, want)
        for p in metas:
            ex += ["--extern", f"{name}={p}"]
    dirs = sorted({os.path.dirname(p) for p in glob.glob(f"{T}/*/*/out/lib*") if p.endswith((".rmeta", ".dylib"))})
    L = [x for d in [f"{OUT}"] + dirs for x in ("-L", f"dependency={d}")]
    L += [x for d in glob.glob(f"{T}/*/*/out") if glob.glob(f"{d}/*.a") for x in ("-L", f"native={d}")]
    cmd = ["nice", "-n", "10", "rustc", "-Zunstable-options", "--jobs-backend=4", "--crate-name", crate, f"--edition={edition}", src, "--crate-type", kind,
           f"--emit={emit}", *FLAGS, "-C", f"incremental={OUT}/inc", "--out-dir", OUT, *L, *ex, *extra]
    env = {**os.environ, "CARGO_MANIFEST_DIR": manifest, "CARGO_PKG_VERSION": "0.1.0", "CARGO_PKG_NAME": crate.replace("_", "-"),
           "CARGO_CRATE_NAME": crate, "CARGO_BIN_NAME": crate}
    t = time.time()
    r = subprocess.run(cmd, cwd=B, capture_output=True, text=True, env=env)
    print(f"{crate} ({kind}, {emit}): exit {r.returncode}, {time.time() - t:.0f} s", flush=True)
    if r.returncode or "warning" in r.stderr:
        print(r.stderr[-5000:], flush=True)
    if r.returncode:
        sys.exit(1)
    if kind == "lib":
        MINE[crate] = [f"{OUT}/lib{crate}.rmeta"] + ([f"{OUT}/lib{crate}.rlib"] if "link" in emit else [])


what = sys.argv[1:] or ["mtg-play", "mtg"]
emit = "metadata" if what == ["check"] else "metadata,link"
RND = {"rand": ("rand", "0.9"), "rand_chacha": ("rand_chacha", "0.9"), "serde": ("serde", "1"), "serde_json": ("serde_json", "1"),
       "mimalloc": ("mimalloc", "0.1")}
PH = {"engine": ("engine", ""), "draft_core": ("draft_core", ""), "phase_ai": ("phase_ai", "")}
SP = {"rand": ("rand", "0.8"), "serde_json": ("serde_json", "1"), "zstd": ("zstd", "0.13")}
ROOM = {**PH, **RND, "tracing_subscriber": ("tracing_subscriber", "0.3")}
AI = {**PH, **RND, "mtg_room": ("mtg_room", ""), "selfplay": ("selfplay", ""), "rand08": ("rand", "0.8")}
SPD = f"{B}/../selfplay"
rustc("selfplay", f"{SPD}/src/lib.rs", "lib", SP, SPD, emit=emit)
rustc("mtg_room", f"{B}/room/src/lib.rs", "lib", ROOM, f"{B}/room", emit=emit)
rustc("mtg_ai", f"{B}/ai/src/lib.rs", "lib", AI, f"{B}/ai", emit=emit)
if "test" in what:
    rustc("mtg_ai_test", f"{B}/ai/src/lib.rs", "bin", AI, f"{B}/ai", emit="link", extra=["--test"])
if "mtg-play" in what:
    rustc("mtg_play", f"{B}/ai/src/bin/mtg-play.rs", "bin", {**AI, "mtg_ai": ("mtg_ai", "")}, f"{B}/ai", emit="link")
if "mtg" in what:
    rustc("mtg", f"{B}/ai/src/bin/mtg.rs", "bin", {**AI, "mtg_ai": ("mtg_ai", "")}, f"{B}/ai", emit="link")
print("done")
