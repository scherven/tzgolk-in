#!/usr/bin/env python3.12
"""Times our build under different settings, on a private copy of the sources. Resumable (one JSON line per measured step).

  compile_bench.py [--variants release,iter,...] [--jobs 8] [--engine PHASE_WORKTREE] [--tag TAG]

For each variant, in a target folder of its own (removed at the end; the binaries stay in OUT/bin-VARIANT):
  cold         everything from nothing, all seven programs (cargo's own per-crate times are kept)
  edit-ours    after a one-function change in mtg/ai/src/play.rs
  edit-engine  after a one-function change in the engine's src/game/combat.rs
Per step: wall seconds, CPU seconds of everything, the largest rustc's memory, the most swap used.
A guard ends the build above 11.5 GB of swap (before the queue's own limit of 12); that step is then tried once more with half the jobs. OUT/STOP or Ctrl-C ends it; the next start repeats the step that was cut.
"""
import argparse, json, os, re, shutil, signal, subprocess, sys, time
from pathlib import Path

REPO = next(p for p in Path(__file__).resolve().parents if (p / "selfplay").is_dir() and (p / "mtg").is_dir())
OUT = REPO / "mtg/data.nosync/lab/compile"
P = "CARGO_PROFILE_ITER_"
I0 = {P + "DEBUG": "none"}
AST_S = ["--config", 'profile.iter.package.phase-ast.opt-level="s"']  # the type crate: mostly derived code
VARIANTS = {  # name: (profile, environment[, more cargo arguments])
    "release": ("release", {}),
    "iter": ("iter", {}),
    "nodebug": ("iter", I0),
    "threads": ("iter", {**I0, "RUSTFLAGS": "-Zthreads=8"}),
    "opt2": ("iter", {**I0, "RUSTFLAGS": "-Zthreads=8", P + "OPT_LEVEL": "2"}),
    "noincr": ("iter", {**I0, "RUSTFLAGS": "-Zthreads=8", P + "INCREMENTAL": "false", P + "CODEGEN_UNITS": "64"}),
    # fewer code units: derived clones, comparisons and drop code are compiled again in every unit that uses them
    "units16": ("iter", {**I0, "RUSTFLAGS": "-Zthreads=8", P + "CODEGEN_UNITS": "16"}),
    "units32": ("iter", {**I0, "RUSTFLAGS": "-Zthreads=8", P + "CODEGEN_UNITS": "32"}),
    "units16-share": ("iter", {**I0, "RUSTFLAGS": "-Zthreads=8 -Zshare-generics=y", P + "CODEGEN_UNITS": "16"}),
    "units32-share": ("iter", {**I0, "RUSTFLAGS": "-Zthreads=8 -Zshare-generics=y", P + "CODEGEN_UNITS": "32"}),
    "units256-share": ("iter", {**I0, "RUSTFLAGS": "-Zthreads=8 -Zshare-generics=y"}),
    # today's release build, only without optimising the engine again into every program
    "nolto": ("release", {"CARGO_PROFILE_RELEASE_DEBUG": "none", "RUSTFLAGS": "-Zthreads=8"}, ["--config", "profile.release.lto=false"]),
    "ast-s": ("iter", {**I0, "RUSTFLAGS": "-Zthreads=8"}, AST_S),
    "inline50": ("iter", {**I0, "RUSTFLAGS": "-Zthreads=8 -Cllvm-args=-inline-threshold=50"}),
}
BINS = ["room", "mtg-cards", "mtg-draft", "mtg-build", "mtg-play", "mtg", "mtg-17l"]


def sh(*c):
    return subprocess.run(c, capture_output=True, text=True).stdout


def swap():
    m = re.search(r"used = ([\d.]+)M", sh("sysctl", "-n", "vm.swapusage"))
    return float(m[1]) / 1024


def workspace(engine):
    """A copy of mtg/{room,ai} and selfplay whose phase paths point at `engine`."""
    w = OUT / "ws"
    if (w / "mtg/Cargo.toml").exists():   # the same sources for every setting, though main moves on; delete ws for new ones
        return w / "mtg"
    (w / "mtg").mkdir(parents=True, exist_ok=True)
    for a in ("mtg/ai", "mtg/room"):
        subprocess.run(["rsync", "-a", "--delete", f"{REPO / a}/", f"{w / a}/"], check=True)
    subprocess.run(["rsync", "-a", "--delete", "--exclude", "target*", "--exclude", "*.nosync", "--exclude", "toy", f"{REPO}/selfplay/", f"{w}/selfplay/"], check=True)
    for f in ("rust-toolchain.toml", "Cargo.lock"):
        shutil.copy2(REPO / "mtg" / f, w / "mtg" / f)
    (w / "mtg/Cargo.toml").write_text((REPO / "mtg/Cargo.toml").read_text().replace('path = "phase.nosync/', f'path = "{engine}/'))
    (w / "mtg/data").symlink_to(REPO / "mtg/data")   # the programs look for draft-pools.json beside their sources
    link = w / "mtg/phase.nosync"
    if link.is_symlink():
        link.unlink()
    link.symlink_to(engine)
    return w / "mtg"


def step(ws, name, kind, profile, env, more, jobs, n):
    if kind != "cold":
        f = ws / "ai/src/play.rs" if kind == "edit-ours" else (ws / "phase.nosync").resolve() / "crates/engine/src/game/combat.rs"
        old = f.read_bytes()
        f.write_bytes(old + f"\npub fn compile_bench_{n}(x: u32) -> u32 {{ x.wrapping_mul({n}).rotate_left(3) }}\n".encode())
    target = OUT / f"target-{name}"
    cmd = ["cargo", "build", "--offline", "--profile", profile, "-j", str(jobs), "--target-dir", str(target), "--timings"] + [x for b in BINS for x in ("--bin", b)] + more
    log = open(OUT / f"{name}-{kind}.log", "w")
    t0, r0 = time.time(), os.times()
    c = subprocess.Popen(["nice", "-n", "5", *cmd], cwd=ws, env={**os.environ, **env}, stdout=log, stderr=log, start_new_session=True)
    rss, sw, why = 0, 0, None
    try:
        while c.poll() is None:
            for l in sh("ps", "-axo", "pgid=,rss=,comm=").splitlines():
                g, r, comm = l.split(None, 2)
                if int(g) == c.pid and comm.endswith("rustc"):
                    rss = max(rss, int(r) / 1048576)
            sw = max(sw, swap())
            if sw > 11.5 or (OUT / "STOP").exists():
                why = "swap above 11.5 GB" if sw > 11.5 else "stopped"
                os.killpg(c.pid, signal.SIGTERM)
                c.wait()
            time.sleep(1)
    except BaseException:
        os.killpg(c.pid, signal.SIGTERM)
        c.wait()
        raise
    finally:
        if kind != "cold":
            f.write_bytes(old)
    r1 = os.times()
    cpu = (r1.children_user - r0.children_user) + (r1.children_system - r0.children_system)
    return {"variant": name, "step": kind, "rc": c.returncode, "wall": round(time.time() - t0, 1), "cpu": round(cpu, 1), "rustc_gb": round(rss, 2),
            "swap_gb": round(sw, 2), "why": why, "jobs": jobs, "ended": time.strftime("%F %T")}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--variants", default=",".join(VARIANTS))
    ap.add_argument("--jobs", type=int, default=8)
    ap.add_argument("--engine", type=Path, default=REPO / "mtg/phase-wt.nosync/lean")
    ap.add_argument("--tag", default="")
    ap.add_argument("--steps", default="cold,edit-ours,edit-engine")
    a = ap.parse_args()
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(143))
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "STOP").unlink(missing_ok=True)
    res = OUT / "steps.jsonl"
    done = {(r["variant"], r["step"]) for r in map(json.loads, open(res)) if r["rc"] == 0} if res.exists() else set()
    ws = workspace(a.engine.resolve())
    for v in a.variants.split(","):
        profile, env, more = (*VARIANTS[v], [])[:3]
        name = v + a.tag
        for n, kind in enumerate(("cold", "edit-ours", "edit-engine"), 1):
            if (name, kind) in done or kind not in a.steps.split(","):
                continue
            if kind == "cold":
                shutil.rmtree(OUT / f"target-{name}", ignore_errors=True)
            print(time.strftime("%T"), name, kind, flush=True)
            r = step(ws, name, kind, profile, env, more, a.jobs, n)
            if r["why"] == "stopped":
                sys.exit("stopped")
            print(r, flush=True)
            open(res, "a").write(json.dumps(r) + "\n")
            if r["rc"] and r["why"]:   # out of memory: once more, with half the jobs (cargo keeps the finished crates, so a cold build starts over)
                if kind == "cold":
                    shutil.rmtree(OUT / f"target-{name}", ignore_errors=True)
                for _ in range(60):
                    if swap() < 9:
                        break
                    time.sleep(5)
                r = step(ws, name, kind, profile, env, more, a.jobs // 2, n)
                if r["why"] == "stopped":
                    sys.exit("stopped")
                print(r, flush=True)
                open(res, "a").write(json.dumps(r) + "\n")
            if r["rc"]:
                break
            if kind == "cold":
                b = OUT / f"bin-{name}"
                b.mkdir(exist_ok=True)
                for x in BINS:
                    shutil.copy2(OUT / f"target-{name}" / profile / x, b / x)
                t = sorted((OUT / f"target-{name}/cargo-timings").glob("cargo-timing-*.html"))
                if t:
                    shutil.copy2(t[-1], OUT / f"{name}-timing.html")
        else:
            shutil.rmtree(OUT / f"target-{name}", ignore_errors=True)


if __name__ == "__main__":
    main()
