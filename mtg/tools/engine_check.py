#!/usr/bin/env python3.12
r"""Does a changed phase engine play exactly the same games as the old one, and how much less CPU does it need?
Runs on Windows and on the Mac with Python 3.12 and numpy. It starts OLD and NEW and nothing else (no shell).

  py -3.12 mtg/tools/engine_check.py --old OLD --new NEW --data PACK --out DIR --threads 14
      --steps A,B       only these steps (default A,B,C,D,E)
      --procs 8         at most 8 processes at once (default: one per thread; each needs 0.8 GB).
                        B, C and D then give each process more threads; A always uses one thread per process.
      --reps 2          rounds of step E
      --tiny            one or two games of everything: does it run here at all?
  py -3.12 mtg/tools/engine_check.py --pack DIR                                      collect the input files (Mac)
  py -3.12 mtg/tools/engine_check.py --workspace DIR --engine PHASE --variant old    sources to build OLD (or NEW) from
Relative paths count from the repo's root.

THE STEPS. A to D end in PASS or FAIL. OLD and NEW are `mtg-play` with my measuring hooks (build steps below).
  A  Self-play by both builds: 100 games x seeds 1-3 x FDN, DSK, KTK x combat mode 0 (phase's list) and 1 (one creature
     at a time). Every record file must be equal. Two things differ even between two runs of one build, because the
     encoder walks a randomly ordered map: the order of a decision's sparse ids (compared as sorted lists), and with it
     the last digits of logp (up to 1.3e-4 seen in 1,800 games; compared to 1e-3).
  B  About 3,700 logged games replayed by both. At every decision the legal moves and the net's inputs must be equal,
     and at the end the result and the whole state. Every game must also replay on OLD, or B proves little (the logs
     come from the Mac). One failure is known and allowed: fdn-01, game 68.
  C  About 2,000 of these games, and sampled worlds, again on NEW with PHASE_PAYMENT_PLAN_AUDIT=1: the engine also works
     out the answer of every payment shortcut the long way and stops on a difference. Must be equal to the runs without.
  D  The whole state and the seat's view at every decision, forced ones included, for the first 30 games of six logs;
     and sampled worlds played on by the heuristic, as a search would (positions the logs never reach). NEW runs twice:
     as in training, where what only a screen shows is left out of the comparison, and with MTG_DISPLAYED=1, where
     everything must be equal.
  E  CPU seconds, alone on the machine: old, new, old again, order reversed every other round. The start-up (measured
     with `spec`) is taken off. On the Mac also instructions and cycles.
Cost, estimated from the Mac's timings of the old build: A to D about 2 hours of CPU together, E half an hour alone.

STOP AND RESUME. Ctrl-C, SIGTERM or a file DIR/STOP end it; the same command goes on where it was. Every finished run is
written to DIR at once. DIR belongs to one pair of binaries. At the end: DIR/summary.json and DIR/summary.txt, over all
steps that DIR has results of. Exit code 0: nothing failed, 1: a FAIL, 130: stopped.

WHAT MUST BE ON DISK. The 39 files of the table below (cards, nets, decks, game logs), with these SHA-1s; they are checked
first. On the Mac they lie at the paths in the last column. For another machine, --pack copies them into one folder (384
MB, with a manifest.json) and --data names that folder there. No human data is among them.

BUILD STEPS FOR THE PC (PowerShell; C:\b is any short folder, PACK the packed folder)
  0. On the Mac, once: the engine branch isn't pushed anywhere, so it travels as a bundle.
       git -C mtg/phase-wt.nosync/perf bundle create PACK/perf.bundle 996879e820..tzgolk/perf
  1. In C:\src\tzgolk-in. The repo must hold this script and commit 9d5e774, phase must hold 996879e820. If not:
     `py -3.12 selfplay\tools\trainctl.py sync-code mac`.
       git -C mtg\phase.nosync fetch PACK\perf.bundle tzgolk/perf:tzgolk/perf
       git -C mtg\phase.nosync worktree add --detach C:\b\phase-old 996879e820
       git -C mtg\phase.nosync worktree add C:\b\phase-new tzgolk/perf          (HEAD 7d0f60c181)
  2. The player's sources at 9d5e774, with the hooks, and with mtg/Cargo.toml's `phase.nosync/` paths pointed at that
     engine (what lab/build/sync.sh does on the Mac):
       py -3.12 mtg\tools\engine_check.py --workspace C:\b\old --engine C:\b\phase-old --variant old
       py -3.12 mtg\tools\engine_check.py --workspace C:\b\new --engine C:\b\phase-new --variant new
  3. The toolchain is nightly-2026-11-19 (each workspace has the rust-toolchain.toml). No RUSTFLAGS, no other settings:
       cd C:\b\old\mtg; cargo build --profile iter --bin mtg-play --target-dir C:\b\target
       copy C:\b\target\iter\mtg-play.exe C:\b\old.exe
       cd C:\b\new\mtg; cargo build --profile iter --bin mtg-play --target-dir C:\b\target
       copy C:\b\target\iter\mtg-play.exe C:\b\new.exe
     The engine crate is the big one: allow 8 to 10 GB for its compiler process (a guess; 14 GB with other settings).
  4. First `--tiny`, then the real run.
The hooks are patches on 9d5e774, in experiments/2026-12-21-infra-engine-speedups/code/: harness-old.patch and
harness-new.patch. They differ in one thing: NEW applies actions with apply_ai_action_proposal_undisplayed. On systems
other than the Mac their instruction counters are zeros.

"""
import argparse, ctypes, hashlib, io, json, math, os, platform, re, shutil, signal, statistics, subprocess, sys, tarfile, time
from pathlib import Path

import numpy as np

REPO = Path(__file__).resolve().parents[2]
PATCHES = REPO / "experiments/2026-12-21-infra-engine-speedups/code"
PLAYER, ENGINE = "9d5e774", {"old": "996879e820", "new": "7d0f60c181"}
WIN = os.name == "nt"
LAB = "mtg/data.nosync/lab/"
TABLE = """
bc473d5000ab07cd6f980b3d793ab51ef2170e93 101919131 phase/client/public/card-data.json     LAB/perfws/phase-data/client/public/card-data.json
fcfce92bcdc5d028dbf025bf38e7a27533e1b976  69216493 phase/client/public/coverage-data.json LAB/perfws/phase-data/client/public/coverage-data.json
c4f87d6a776171669f9ba2f755070633d0179b1b  49840723 phase/client/public/draft-pools.json   mtg/data.nosync/draft-pools.json
6a8325be735584882c3da9f47dede2090e97d236  20136888 nets/FDN-0.safetensors   mtg/data.nosync/runs/bridge-play/nets/i01960.safetensors
b56be415616b733b18e57686c1caff9944a8b643  20284448 nets/FDN-1.safetensors   LAB/nets/steps-start.safetensors
0f3f1512aba47dfe6c41f45e67ad128f76a847f6  20136936 nets/DSK-0.safetensors   LAB/perfws/logs/in/c08-dsk-near.safetensors
7a6ba3cda33bc3d2cde5d4737573f6645c0a19ce  20284504 nets/DSK-1.safetensors   LAB/perfws/logs/in/steps-dsk-near.safetensors
a30b189e8432582abcdec79fc4a8a39fa38b028e  19415016 nets/KTK-0.safetensors   LAB/perfws/logs/in/c08-ktk-near.safetensors
85e787a84132d1b6476df7ce9b6bfa4de3a07c83  19562584 nets/KTK-1.safetensors   LAB/perfws/logs/in/steps-ktk-near.safetensors
ec798c96de4a034f6d1ee1e37dd03c157bfa5933  32521900 decks/FDN.jsonl          mtg/data.nosync/runs/bridge/decks/current.jsonl
19ca69397b5204d5cfa594eb2955ac98f377eabc   5317495 decks/DSK.jsonl          LAB/perfws/logs/in/heur-DSK.jsonl
2d1aaa2fb1dba5a25def7d1acdd783920aa48cf2   4900168 decks/KTK.jsonl          LAB/perfws/logs/in/heur-KTK.jsonl
e439067d63d6771136879be78cde1331a269e4f3     17294 logs/fdn-00.bin.zst      LAB/sp-c08/c000/games-00.bin.zst
119b8fe736c26a926f43e48d3ac322f5eb457956     16225 logs/fdn-01.bin.zst      LAB/sp-c08/c000/games-01.bin.zst
38c2bab0b2e25515ca6d4c5dac031f29d1ac9998     15695 logs/fdn-02.bin.zst      LAB/sp-c08/c000/games-02.bin.zst
63dbd5cf9e6091bf3900ee74c6744e96bd7806e7     16486 logs/fdn-03.bin.zst      LAB/sp-c08/c000/games-03.bin.zst
96c36e43fe794ad767ac72726a23c21ea28572f2     16851 logs/fdn-04.bin.zst      LAB/sp-c08/c000/games-04.bin.zst
a16b3ba7c1192a1eb01a7bde2c532cc82bba6331     16357 logs/fdn-05.bin.zst      LAB/sp-c08/c000/games-05.bin.zst
28da256dba3da1f6bc819920031b3cac58ecb690     16471 logs/fdn-06.bin.zst      LAB/sp-c08/c001/games-00.bin.zst
8db5f22ff6efa4879f917723b21176b18e10f4ab     16252 logs/fdn-07.bin.zst      LAB/sp-c08/c001/games-01.bin.zst
be59deefc360ccebb6b7af090580c632b3d4ab2e     16211 logs/fdn-08.bin.zst      LAB/sp-c08/c001/games-02.bin.zst
ae94a6e781bfeac9781792f1d095746d0111deb8     16581 logs/fdn-09.bin.zst      LAB/sp-c08/c001/games-03.bin.zst
26292f84dc5a30006ec92d819f8a0fc95f0875a7     16142 logs/fdn-10.bin.zst      LAB/sp-c08/c001/games-04.bin.zst
fa74267a18d0f6203786e6d7958ca5a32d33f268     16336 logs/fdn-11.bin.zst      LAB/sp-c08/c001/games-05.bin.zst
5c4006329dac448dbd59019813b9d241a649b1fa      5449 logs/dsk-a0.bin.zst      LAB/perfws/logs/dsk-a/games-00.bin.zst
77caaa34ae8f4b5c37712a0d71f4a30fd658a705      5141 logs/dsk-a1.bin.zst      LAB/perfws/logs/dsk-a/games-01.bin.zst
a65a5d5f7564b41b7dd49cb0cab731a83c2b645e     31359 logs/dsk-b.bin.zst       LAB/perfws/logs/dsk-b/games-00.bin.zst
90a20671c4aca2474f0502f6dca328eff8b188b1      5874 logs/ktk-a0.bin.zst      LAB/perfws/logs/ktk-a/games-00.bin.zst
e1bcf7260f12daa6524af0b901a781b577460f29      6022 logs/ktk-a1.bin.zst      LAB/perfws/logs/ktk-a/games-01.bin.zst
a67604de0b6d5906a7bbfec103e3cee2708d131c     33007 logs/ktk-b.bin.zst       LAB/perfws/logs/ktk-b/games-00.bin.zst
53f2674a3ae5a03eb3f9c68a71a1eaa0361cc2ac     13283 logs/fdn-steps1.bin.zst  LAB/perfws/ab/same/FDN-steps-start-1-100-old-mtg-play11/games-00.bin.zst
d323fefcff47e0704ece0e9c6f3107b30828c583     12901 logs/fdn-steps2.bin.zst  LAB/perfws/ab/same/FDN-steps-start-2-100-old-mtg-play11/games-00.bin.zst
80830ece86ae864b2d9f309a54a7486cb6865871     13942 logs/fdn-steps3.bin.zst  LAB/perfws/ab/same/FDN-steps-start-3-100-old-mtg-play11/games-00.bin.zst
0e8c609e3685f342a2ff7e7228544a5a5c187d69     14886 logs/dsk-steps1.bin.zst  LAB/perfws/ab/same/DSK-steps-dsk-near-1-100-old-mtg-play11/games-00.bin.zst
37117dd6eb39c5e89c172e7d4a1024fc04e051b2     14586 logs/dsk-steps2.bin.zst  LAB/perfws/ab/same/DSK-steps-dsk-near-2-100-old-mtg-play11/games-00.bin.zst
57f272afa25084ea042dd6d2c9d15cf7efd59a1e     15327 logs/dsk-steps3.bin.zst  LAB/perfws/ab/same/DSK-steps-dsk-near-3-100-old-mtg-play11/games-00.bin.zst
e94435453a4f2b6ceef1564726eaac239dceb21c     15245 logs/ktk-steps1.bin.zst  LAB/perfws/ab/same/KTK-steps-ktk-near-1-100-old-mtg-play11/games-00.bin.zst
98264f868926284df075853ae84430904daf1b82     13731 logs/ktk-steps2.bin.zst  LAB/perfws/ab/same/KTK-steps-ktk-near-2-100-old-mtg-play11/games-00.bin.zst
5e10dc80f053af4f635350415907c0fa7b9c577a     15473 logs/ktk-steps3.bin.zst  LAB/perfws/ab/same/KTK-steps-ktk-near-3-100-old-mtg-play11/games-00.bin.zst
"""  # SHA-1, bytes, name in the packed folder, place in the repo on the Mac
FILES = {n: (h, int(b), src.replace("LAB/", LAB)) for h, b, n, src in map(str.split, TABLE.strip().splitlines())}
SETS = ("FDN", "DSK", "KTK")
LOGS = [n[5:-8] for n in FILES if n.startswith("logs/")]
STEPS = [l for l in LOGS if "-steps" in l]  # mode 1
AUDITED = ["fdn-00", "fdn-01", "fdn-02", "dsk-b", "ktk-b", *STEPS]
DEEP = ["fdn-00", "dsk-a0", "ktk-a0", "fdn-steps1", "dsk-steps1", "ktk-steps1"]
ROLL = ["fdn-02", "dsk-a0", "ktk-a0", "fdn-steps2", "dsk-steps2", "ktk-steps2"]
KNOWN = {("fdn-01", "68")}  # the unmodified engine can't replay this game either
SCREEN = ("state", "view", "final")  # fingerprints that include what only a screen shows


def at(p):
    """A path from the command line."""
    return (REPO / p).resolve()


def move(a, b):
    """Rename, over whatever is at `b`. Windows refuses while a virus scanner still reads the new files, so try for a while."""
    for k in range(20):
        try:
            if b.is_dir():
                shutil.rmtree(b)
            return os.replace(a, b)
        except PermissionError:
            if k == 19:
                raise
            time.sleep(0.5)


def sha1(p):
    with open(p, "rb") as f:
        return hashlib.file_digest(f, "sha1").hexdigest()


def save(p, value):
    t = Path(f"{p}.tmp")
    t.write_text(value if isinstance(value, str) else json.dumps(value, indent=1), encoding="utf-8")
    move(t, Path(p))


def pack(d):
    """Copy the files of FILES into one folder, with a manifest."""
    d, rows = at(d), []
    for name, (h, size, src) in FILES.items():
        s, t = REPO / src, d / name
        if not s.is_file() or s.stat().st_size != size or sha1(s) != h:
            sys.exit(f"{s} is missing or not the file this script was written for (SHA-1 {h})")
        t.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(s, t)
        rows.append({"file": name, "bytes": size, "sha1": h, "from": src})
    total = sum(r["bytes"] for r in rows)
    save(d / "manifest.json", {"files": rows, "bytes": total})
    print(f"{len(rows)} files, {total / 1e6:.0f} MB in {d}")


def workspace(d, engine, variant):
    """The player's sources at PLAYER with the hooks, to be built on the engine at `engine`."""
    d, engine = at(d), at(engine)
    if d.exists() and any(d.iterdir()):
        sys.exit(f"{d} isn't empty")
    if not (engine / "crates/engine/Cargo.toml").is_file():
        sys.exit(f"{engine} is not a phase checkout")
    head = subprocess.run(["git", "-C", str(engine), "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    if not head.startswith(ENGINE[variant]):
        print(f"note: the engine is at {head[:10]}, not at {ENGINE[variant]}")
    tar = subprocess.run(["git", "-C", str(REPO), "-c", "core.autocrlf=false", "-c", "core.eol=lf", "archive", PLAYER, "mtg/ai", "mtg/room",
                          "mtg/Cargo.toml", "mtg/Cargo.lock", "mtg/rust-toolchain.toml", "selfplay"], stdout=subprocess.PIPE, check=True).stdout
    d.mkdir(parents=True, exist_ok=True)
    with tarfile.open(fileobj=io.BytesIO(tar)) as t:
        t.extractall(d, filter="data")
    toml = d / "mtg/Cargo.toml"
    text = toml.read_text(encoding="utf-8")
    if text.count('path = "phase.nosync/') != 3:
        sys.exit("mtg/Cargo.toml names the engine in another way than expected")
    toml.write_text(text.replace('path = "phase.nosync/', f'path = "{engine.as_posix()}/'), encoding="utf-8", newline="\n")
    patch = (PATCHES / f"harness-{variant}.patch").read_bytes().replace(b"\r\n", b"\n")
    # The ceiling keeps git from taking a repository around `d` for the one to patch (it would then skip every file).
    subprocess.run(["git", "-c", "core.autocrlf=false", "apply", "--whitespace=nowarn", "-"], cwd=d, input=patch, check=True,
                   env={**os.environ, "GIT_CEILING_DIRECTORIES": str(d.parent)})
    play = (d / "mtg/ai/src/play.rs").read_text(encoding="utf-8")
    if "pub mod probe" not in play or ("apply_ai_action_proposal_undisplayed" in play) != (variant == "new"):
        sys.exit("the patch was not applied")
    print(f"{d} is ready:\n  cd {d / 'mtg'}\n  cargo build --profile iter --bin mtg-play --target-dir TARGET")


def equal(a, b):
    """Is one record file the same in both runs? (sparse ids without order, logp to 1e-3; see step A)"""
    x, y = a.read_bytes(), b.read_bytes()
    if x == y:
        return True
    if len(x) != len(y):
        return False
    if a.name in ("sp.u32", "hsp.u32"):
        n, m = (np.fromfile(p.with_name(f"n{p.stem}.u16"), "<u2") for p in (a, b))
        p, q = np.frombuffer(x, "<u4"), np.frombuffer(y, "<u4")
        row = np.repeat(np.arange(len(n)), n)
        return np.array_equal(n, m) and len(row) == len(p) and np.array_equal(p[np.lexsort((p, row))], q[np.lexsort((q, row))])
    if a.name == "logp.f32":
        return bool(np.max(np.abs(np.frombuffer(x, "<f4") - np.frombuffer(y, "<f4"))) < 1e-3)
    return False


def compare_records(a, b, games):
    """-> (what differs, facts) of two self-play folders."""
    names = [sorted(p.relative_to(d).as_posix() for p in d.rglob("*") if p.suffix in (".u8", ".u16", ".u32", ".f32", ".zst")) for d in (a, b)]
    bad = sorted(set(names[0]) ^ set(names[1])) + [n for n in names[0] if n in names[1] and not equal(a / n, b / n)]
    acts = sum(p.stat().st_size // 2 for p in a.rglob("act.u16"))
    return ([] if acts else ["no decisions recorded"]) + bad, {"games": games, "decisions": acts, "files": len(names[0])}


def compare_prints(a, b, skip, log):
    """-> (what differs, facts) of two fingerprint files (one line per game of `log`), leaving out the fields `skip`."""
    x, y = (p.read_text(encoding="utf-8").splitlines() for p in (a, b))
    field = lambda l, k: (re.search(rf" {k} ([0-9a-f]+)", l) or [0, ""])[1]
    clean = lambda l: re.sub(rf" (?:{'|'.join(skip)}) [0-9a-f]{{16}}", "", l) if skip else l
    bad = [f"{len(x)} and {len(y)} games"] if len(x) != len(y) or not x else []
    for l, m in zip(x, y):
        if clean(l) != clean(m):
            keys = [k for k in ("cand", "inputs", "bare", "vbare", "fbare", *SCREEN, "issued", "offered", "refused") if k not in skip and field(l, k) != field(m, k)]
            bad.append(f"{l.split()[0]}: {', '.join(keys) or 'result'} (first ...{l[-45:]} | second ...{m[-45:]})")
    broken = [l for l, m in zip(x, y) if " ok " not in l and " ok " not in m]
    bad += [f"{l.split()[0]} doesn't replay on either side: {l[-60:]}" for l in broken if (log, l.split()[0].split("#")[1]) not in KNOWN]
    return bad, {"games": len(x), "decisions": sum(int(field(l, "issued") or 0) for l in x), "known to fail": len(broken) if not bad else 0}


class Check:
    def __init__(self, a):
        self.a, self.out, self.running, self.t0 = a, at(a.out), {}, time.time()
        self.bin = {k: at(v) for k, v in (("old", a.old), ("new", a.new))}
        self.data = at(a.data) if a.data else None
        self.procs = min(a.procs or a.threads, a.threads)
        self.runs, self.checks = {}, []  # name -> (command, environment, threads); (step, name, runs, compare)
        for d in ("runs", "checks"):
            (self.out / d).mkdir(parents=True, exist_ok=True)

    def file(self, name):
        return self.data / name if self.data else REPO / FILES[name][2]

    def ready(self):
        """Are all input files the right ones, and does DIR belong to these two binaries?"""
        for name, (h, size, _) in FILES.items():
            p = self.file(name)
            if not p.is_file():
                sys.exit(f"{p} is missing")
            if p.stat().st_size != size or sha1(p) != h:
                sys.exit(f"{p} is not the file this check was written for (SHA-1 {h})")
        me = {**{k: {"path": str(p), "sha1": sha1(p)} for k, p in self.bin.items()}, "tiny": self.a.tiny}
        f = self.out / "run.json"
        if f.exists():
            was = json.loads(f.read_text(encoding="utf-8"))
            if [was[k]["sha1"] for k in ("old", "new")] + [was["tiny"]] != [me[k]["sha1"] for k in ("old", "new")] + [me["tiny"]]:
                sys.exit(f"{self.out} holds the results of other binaries or of --tiny; choose another --out")
        for k, b in self.bin.items() if not f.exists() else []:  # without a log, `perf` only complains, but in its own words
            r = subprocess.run([str(b), "perf"], env=self.env("FDN", "0"), capture_output=True, text=True, encoding="utf-8", errors="replace")
            if "--log" not in r.stderr:
                sys.exit(f"--{k} {b} doesn't start here, or was built without the measuring hooks (exit code {r.returncode}):\n{(r.stderr + r.stdout)[-800:]}")
        save(f, me)
        self.me = me

    def env(self, set_, check_targets, extra=None):
        """Only our own MTG_* settings, whatever the shell has set."""
        e = {k: v for k, v in os.environ.items() if not k.startswith(("MTG_", "PHASE_"))}
        cards = self.file("phase/client/public/card-data.json")
        return {**e, "MTG_PHASE": str(cards.parents[2]), "MTG_DRAFT_POOLS": str(self.file("phase/client/public/draft-pools.json")),
                "MTG_FORMAT": f"set:{set_}", "MTG_HUMAN_DECKS": str(self.file(f"decks/{set_}.jsonl")), "MTG_CHECK_TARGETS": check_targets,
                "MTG_MAX_GAME_SECS": "1000",  # no game may end by the clock: the faster build would play on
                "RUST_MIN_STACK": str(64 << 20), **(extra or {})}

    def log_env(self, log, extra=None):
        # logs of older players were recorded with every target tried out first
        return self.env(log[:3].upper(), "1" if re.fullmatch(r"fdn-\d\d|...-a\d", log) else "0", extra)

    def collect(self, build, set_, mode, seed, games, out):
        return [str(self.bin[build]), "collect", "--net", str(self.file(f"nets/{set_}-{mode}.safetensors")), "--out", str(out),
                "--games", str(games), "--threads", "1", "--lanes", "16", "--seed", str(seed)]

    def prints(self, build, log, level, most=0, roll=False, audit=False, shown=False):
        """A run that fingerprints a log's games; returns its name."""
        name = f"{log}-{'roll' if roll else f'level{level}'}-{build}{'-audit' * audit}{'-shown' * shown}"
        t = -(-self.a.threads // self.procs)  # rounded up: then fewer processes run at once
        cmd = [str(self.bin[build]), "perf", "--log", self.file(f"logs/{log}.bin.zst").as_posix(), "--hash", str(level), "--threads", str(t),
               "--out", str(self.out / f"runs/{name}.part")]
        if most or self.a.tiny:
            cmd += ["--max", str(1 if self.a.tiny else most)]
        if roll:
            cmd += ["--mode", "rollout", "--every", "2", "--at", "16", "--worlds", "1", "--depth", "20"]
        extra = {**({"PHASE_PAYMENT_PLAN_AUDIT": "1"} if audit else {}), **({"MTG_DISPLAYED": "1"} if shown else {})}
        self.runs[name] = (cmd, self.log_env(log, extra), t)
        return name

    def plan(self):
        """All runs and checks of A to D."""
        tiny = self.a.tiny
        for s, mode, seed in [("FDN", 1, 1)] if tiny else [(s, m, k) for k in (1, 2, 3) for s in SETS for m in (0, 1)]:
            names = []
            for b in ("old", "new"):
                names.append(f"A-{s}-mode{mode}-seed{seed}-{b}")
                self.runs[names[-1]] = (self.collect(b, s, mode, seed, 2 if tiny else 100, self.out / f"runs/{names[-1]}.part"), self.env(s, "0"), 1)
            self.checks.append(("A", f"A-{s}-mode{mode}-seed{seed}", names, lambda x, y: compare_records(x, y, 2 if tiny else 100)))
        pair = lambda step, name, runs, skip: self.checks.append((step, f"{step}-{name}", runs, lambda x, y: compare_prints(x, y, skip, re.sub("-(roll|shown)", "", name))))
        for l in STEPS[:1] if tiny else LOGS:
            pair("B", l, [self.prints("old", l, 1), self.prints("new", l, 1)], SCREEN)
        for l in STEPS[:1] if tiny else AUDITED:
            pair("C", l, [self.prints("new", l, 1), self.prints("new", l, 1, audit=True)], ())
        for l in ROLL[3:4] if tiny else ROLL:
            pair("C", f"{l}-roll", [self.prints("new", l, 1, roll=True), self.prints("new", l, 1, roll=True, audit=True)], ())
        for l, roll in [(l, r) for r, ls in ((False, DEEP), (True, ROLL)) for l in ([x for x in ls if x.startswith("fdn-steps")] if tiny else ls)]:
            k = dict(roll=True) if roll else dict(most=30)
            old = self.prints("old", l, 1 if roll else 2, **k)
            pair("D", f"{l}{'-roll' * roll}", [old, self.prints("new", l, 1 if roll else 2, **k)], SCREEN)
            pair("D", f"{l}{'-roll' * roll}-shown", [old, self.prints("new", l, 1 if roll else 2, shown=True, **k)], ())

    def say(self, text):
        print(f"[{time.time() - self.t0:5.0f}s] {text}", flush=True)

    def start(self, cmd, env, log, alone=False):
        # Windows may put low-priority work on slower cores, so what is timed runs at the normal priority there
        kw = {"creationflags": 0 if alone else subprocess.BELOW_NORMAL_PRIORITY_CLASS} if WIN else {"start_new_session": True, "preexec_fn": lambda: os.nice(10)}
        with open(log, "w") as f:
            return subprocess.Popen(cmd, env=env, stdin=subprocess.DEVNULL, stdout=f, stderr=subprocess.STDOUT, **kw)

    def stop_asked(self):
        if (self.out / "STOP").exists():
            (self.out / "STOP").unlink()  # it has served; the next start goes on
            raise KeyboardInterrupt

    def kill(self):
        for p in [r[0] for r in self.running.values()]:
            if p.poll() is None:
                p.terminate() if WIN else os.killpg(p.pid, signal.SIGTERM)
                p.wait()
        self.running.clear()

    def result(self, name):
        """The finished output (file or folder) of a run, or None."""
        return self.out / f"runs/{name}.out" if (self.out / f"runs/{name}.json").exists() else None

    def finish(self, name, p, t):
        part, log = self.out / f"runs/{name}.part", self.out / f"runs/{name}.log"
        if p.returncode == 0 and part.exists():
            move(part, self.out / f"runs/{name}.out")
            save(self.out / f"runs/{name}.json", {"rc": 0, "seconds": round(t, 1)})
            return ""
        tail = log.read_text(encoding="utf-8", errors="replace").strip()[-600:]
        return f"exit code {p.returncode}: {tail or 'no output'}"

    def before(self):
        """The checks that DIR already has the verdict of."""
        return {f.stem: json.loads(f.read_text(encoding="utf-8")) for f in (self.out / "checks").glob("*.json")}

    def go(self, steps, verdict):
        """Do all runs that aren't done, and every check of `steps` as soon as its runs are there; adds to `verdict`."""
        failed, checks = {}, [c for c in self.checks if c[0] in steps]
        need = [r for _, n, runs, _ in checks if n not in verdict for r in runs]
        todo = [r for r in dict.fromkeys(need) if not self.result(r)]
        total, done = len(todo), 0
        self.say(f"{len(checks)} checks, {sum(n in verdict for _, n, _, _ in checks)} done before; {total} runs to do, up to {self.procs} at a time")
        while True:
            for step, name, runs, compare in checks:
                if name in verdict or not all(self.result(r) or r in failed for r in runs):
                    continue
                broken = [f"{r}: {failed[r]}" for r in runs if r in failed]
                bad, facts = (broken, {}) if broken else compare(*map(self.result, runs))
                verdict[name] = {"step": step, "pass": not bad, "different": bad[:20], "count": len(bad), **facts}
                if not broken:  # a run that broke is tried again next time
                    save(self.out / f"checks/{name}.json", verdict[name])
                self.say(f"{name}: " + ("equal, " + ", ".join(f"{v:,} {k}" for k, v in facts.items() if v) if not bad else f"DIFFERENT ({len(bad)}): {bad[0]}"))
                if step == "A" and not bad:  # the records have served; only the games stay
                    for r in runs:
                        for s in self.result(r).glob("s[0-9]*"):
                            shutil.rmtree(s, ignore_errors=True)
            if not todo and not self.running:
                return
            self.stop_asked()
            used = sum(self.runs[n][2] for n in self.running)
            while todo and len(self.running) < self.procs and used + self.runs[todo[0]][2] <= self.a.threads:
                name = todo.pop(0)
                cmd, env, t = self.runs[name]
                part = self.out / f"runs/{name}.part"
                shutil.rmtree(part, ignore_errors=True) if part.is_dir() else part.unlink(missing_ok=True)
                self.running[name] = (self.start(cmd, env, self.out / f"runs/{name}.log"), time.time())
                used += t
            time.sleep(0.2)
            for name, (p, t) in list(self.running.items()):
                if p.poll() is not None:
                    del self.running[name]
                    done += 1
                    problem = self.finish(name, p, time.time() - t)
                    if problem:
                        failed[name] = problem
                    self.say(f"{done}/{total} {name}: {problem or f'{time.time() - t:.0f} s'}")

    def measure(self, cmd, env):
        """Run alone; -> {"cpu": seconds, and on the Mac "ins", "cyc"}."""
        log, mac = self.out / "runs/E.log", sys.platform == "darwin"
        if not WIN:
            import resource
            use = lambda: sum(resource.getrusage(resource.RUSAGE_CHILDREN)[:2])
            before = use()
        p = self.start((["/usr/bin/time", "-l"] if mac else []) + cmd, env, log, alone=True)
        self.running["E"] = (p, time.time())
        while p.poll() is None:
            self.stop_asked()
            time.sleep(0.1)
        del self.running["E"]
        text = log.read_text(encoding="utf-8", errors="replace")
        if p.returncode and "games replayed" not in text:
            sys.exit(f"step E: exit code {p.returncode}: {text[-600:]}")
        if WIN:
            from ctypes import wintypes
            t = [wintypes.FILETIME() for _ in range(4)]  # created, ended, kernel, user; in 100 ns
            if not ctypes.windll.kernel32.GetProcessTimes(wintypes.HANDLE(int(p._handle)), *map(ctypes.byref, t)):
                raise ctypes.WinError()
            cpu = sum((x.dwHighDateTime << 32 | x.dwLowDateTime) / 1e7 for x in t[2:])
        else:
            cpu = use() - before
        num = lambda what: float((re.search(rf"(\d+)\s+{what}", text) or [0, "nan"])[1])
        return {"cpu": cpu, **({"ins": num("instructions retired"), "cyc": num("cycles elapsed"), "mem": num("peak memory footprint")} if mac else {})}

    def timing(self, run):
        """Step E, or with `run` false only what an earlier one found."""
        tiny, f, part = self.a.tiny, self.out / "E.jsonl", self.out / "runs/E.part"
        work = [] if tiny else [("replay", l, None) for l in ("fdn-00", "fdn-02", "dsk-steps1", "ktk-steps1")]
        work += [("self-play, mode 1", "FDN", 1)] + ([] if tiny else [("self-play, mode 1", "FDN", 2), ("self-play, mode 1", "DSK", 1),
                 ("self-play, mode 1", "KTK", 1), ("self-play, mode 0", "FDN", 1)])
        arms, rounds = ("old", "new", "old again"), 1 if tiny else self.a.reps
        done = {}
        for l in f.read_text(encoding="utf-8").splitlines() if f.exists() else []:
            r = json.loads(l)
            done[r["arm"], r["work"], r["round"]] = r
        jobs = [(arm, "start-up", i) for i in range(1 if tiny else 3) for arm in arms[:2]]
        jobs += [(arm, w, i) for i in range(rounds) for k, w in enumerate(work) for arm in (arms if (i + k) % 2 == 0 else arms[::-1])]
        for arm, w, i in jobs:
            key = (arm, w if w == "start-up" else f"{w[0]}: {w[1]} {w[2] or ''}".strip(), i)
            if key in done:
                continue
            if not run:
                return {}
            b = arm.split()[0]
            if w == "start-up":
                cmd, env = [str(self.bin[b]), "spec"], self.env("FDN", "0")
            elif w[0] == "replay":
                cmd, env = [str(self.bin[b]), "replay-check", "--log", str(self.file(f"logs/{w[1]}.bin.zst"))], self.log_env(w[1])
            else:
                cmd, env = self.collect(b, w[1], int(w[0][-1]), w[2], 2 if tiny else 100, part), self.env(w[1], "0")
            shutil.rmtree(part, ignore_errors=True)
            r = {"arm": arm, "work": key[1], "round": i, **self.measure(cmd, env)}
            done[key] = r
            with open(f, "a", encoding="utf-8") as g:
                g.write(json.dumps(r) + "\n")
            self.say(f"E {key[1]} round {i + 1} {arm}: {r['cpu']:.1f} s" + (f", {r['ins'] / 1e9:.1f}G instructions, {r['cyc'] / 1e9:.1f}G cycles, {r['mem'] / 1e9:.2f} GB" if "ins" in r else ""))
        shutil.rmtree(part, ignore_errors=True)
        out = {}
        for unit in [k for k in ("cpu", "cyc", "ins") if all(k in r for r in done.values())]:
            first = {b: statistics.median(r[unit] for (arm, w, _), r in done.items() if w == "start-up" and arm == b) for b in arms[:2]}
            net = lambda arm, key, i: done[arm, key, i][unit] - first[arm.split()[0]]
            rows = [(kind, net("new", key, i), net("old", key, i), net("old again", key, i)) for i in range(rounds)
                    for kind, key in ((w[0], f"{w[0]}: {w[1]} {w[2] or ''}".strip()) for w in work)]
            out[unit] = {k: {"new/old": interval([n / ((o + p) / 2) for q, n, o, p in rows if k in (q, "all")]),
                             "old again/old": interval([p / o for q, _, o, p in rows if k in (q, "all")])} for k in dict.fromkeys(["all", *(r[0] for r in rows)])}
        return out


def interval(x):
    """-> mean, half width of its 95% interval (t distribution), number of pairs"""
    t = [0, 12.71, 4.30, 3.18, 2.78, 2.57, 2.45, 2.36, 2.31, 2.26, 2.23, 2.20, 2.18, 2.16, 2.14, 2.13, 2.12, 2.11, 2.10, 2.09]
    n = len(x)
    return [statistics.fmean(x), t[min(n - 1, 19)] * statistics.stdev(x) / math.sqrt(n) if n > 1 else None, n]


ABOUT = {"A": "self-play, all record files", "B": "logged games replayed: moves, inputs, results", "C": "payment shortcuts against the long way",
         "D": "whole state and view; sampled worlds"}


def summary(c, verdict, times, stopped):
    s = {"old": c.me["old"], "new": c.me["new"], "tiny": c.a.tiny, "machine": f"{platform.platform()}, {platform.processor()}, {os.cpu_count()} threads",
         "written": time.strftime("%Y-%m-%d %H:%M"), "stopped": stopped, "steps": {}}
    lines = [f"engine_check {s['written']}{'  --tiny: proves nothing about the engine' if c.a.tiny else ''}", f"old {s['old']['path']}  {s['old']['sha1'][:10]}",
             f"new {s['new']['path']}  {s['new']['sha1'][:10]}", s["machine"], ""]
    for k in ABOUT:
        names = [n for st, n, _, _ in c.checks if st == k]
        v = [verdict[n] for n in names if n in verdict]
        word = "FAIL" if any(not x["pass"] for x in v) else "PASS" if len(v) == len(names) else "not finished" if v else "not run"
        add = {f: sum(x.get(f, 0) for x in v) for f in ("games", "decisions", "known to fail")}
        s["steps"][k] = {"verdict": word, "checks": len(names), "done": len(v), **add, "failed": {n: verdict[n]["different"] for n in names if n in verdict and not verdict[n]["pass"]}}
        lines.append(f"{k}  {word:<12} {f'{sum(x['pass'] for x in v)} of {len(names)} equal' if v else '':<17} {ABOUT[k]}" + "".join(f", {n:,} {f}" for f, n in add.items() if n))
        lines += [f"     {n}: {d[0][:200]}" for n, d in list(s["steps"][k]["failed"].items())[:6]]
    if times and c.a.tiny:
        lines.append("E  ran (two games are no measurement)")
    elif times:
        s["steps"]["E"] = times
        pm = lambda r: f"{r[0]:.3f} +- {r[1]:.3f} (n {r[2]})" if r[1] is not None else f"{r[0]:.3f} (n 1)"
        for unit, kinds in times.items():
            lines += [f"E  {({'cpu': 'CPU seconds', 'cyc': 'cycles', 'ins': 'instructions'})[unit]:<13} {k:<18} new/old {pm(r['new/old'])}   old/old {pm(r['old again/old'])}" for k, r in kinds.items()]
    failed = [k for k, x in s["steps"].items() if x.get("verdict") == "FAIL"]
    passed = [k for k, x in s["steps"].items() if x.get("verdict") == "PASS"]
    s["result"] = "FAIL" if failed else "stopped" if stopped else "PASS" if passed else "timing only"
    lines += ["", *(["STOPPED before the end; the same command goes on."] if stopped else []), f"RESULT: {s['result']}" + (f" ({', '.join(failed or passed)})" if failed or passed else "")]
    save(c.out / "summary.json", s)
    save(c.out / "summary.txt", "\n".join(lines) + "\n")
    print("\n" + "\n".join(lines), flush=True)
    return bool(failed)


def main():
    p = argparse.ArgumentParser(description=f"{__doc__}FILES: SHA-1, bytes, name in the packed folder, place on the Mac (LAB = {LAB[:-1]})\n{TABLE}", formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--old")
    p.add_argument("--new")
    p.add_argument("--threads", type=int, default=4)
    p.add_argument("--procs", type=int, default=0)
    p.add_argument("--steps", default="A,B,C,D,E")
    p.add_argument("--out")
    p.add_argument("--data", help="the packed folder (default: the files' places in this repo, on the Mac)")
    p.add_argument("--reps", type=int, default=2)
    p.add_argument("--tiny", action="store_true")
    p.add_argument("--pack", metavar="DIR")
    p.add_argument("--workspace", metavar="DIR")
    p.add_argument("--engine", metavar="PHASE")
    p.add_argument("--variant", choices=("old", "new"))
    a = p.parse_args()
    if a.pack:
        return pack(a.pack)
    if a.workspace:
        if not a.engine or not a.variant:
            p.error("--workspace needs --engine and --variant")
        return workspace(a.workspace, a.engine, a.variant)
    steps = [s for s in "ABCDE" if s in a.steps.upper().split(",")]
    if not (a.old and a.new and a.out and steps):
        p.error("--old, --new and --out are needed, and --steps from A,B,C,D,E")

    def stop(*_):
        raise KeyboardInterrupt
    signal.signal(signal.SIGTERM, stop)
    sys.stdout.reconfigure(errors="replace")  # a card's name in an error must not stop a Windows console
    c = Check(a)
    c.ready()
    c.plan()
    verdict, times, stopped = c.before(), {}, False
    try:
        if steps != ["E"]:
            c.go(steps, verdict)
        times = c.timing("E" in steps)
    except KeyboardInterrupt:
        stopped = True
    finally:
        c.kill()
    bad = summary(c, verdict, times, stopped)
    sys.exit(130 if stopped else 1 if bad else 0)


if __name__ == "__main__":
    main()
