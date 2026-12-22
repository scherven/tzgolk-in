#!/usr/bin/env python3.12
r"""Does a changed phase engine play exactly the same games as the old one, and how much less CPU does it need?
Runs on Windows and on the Mac with Python 3.12 and numpy. It starts OLD and NEW and nothing else (no shell).
OLD is phase 14c2535128 (tzgolk/base, 0.149) with one fix, without which it differs from itself from run to run:
mtg/research/bridge2/patches/counter-keywords-in-a-fixed-order.patch. NEW is tzgolk/perf at 67b16c33ba (the fix is in it).
Both under our player of 1da4c42.

  py -3.12 mtg/tools/engine_check.py --old OLD --new NEW --data PACK --out DIR --threads 14
      --steps A,B       only these steps (default A,B,C,D,E)
      --cards PHASE     take the card files from PHASE/client/public (default: PACK/phase, or mtg/phase.nosync)
      --procs 8         at most 8 processes at once (default: one per thread; each needs 0.8 GB).
                        B, C and D then give each process more threads; self-play always uses one thread per process.
      --reps 2          rounds of step E
      --tiny            one or two games of everything: does it run here at all?
  py -3.12 mtg/tools/engine_check.py --pack DIR                                      collect the input files (Mac)
  py -3.12 mtg/tools/engine_check.py --workspace DIR --engine PHASE --variant old    sources to build OLD (or NEW) from
Relative paths count from the repo's root.

THE STEPS. A to D end in PASS or FAIL. OLD and NEW are `mtg-play` with my measuring hooks (build steps below).
  A  Self-play by both builds: 100 games x seeds 1-3 x FDN, DSK, KTK, ORI x combat mode 0 (phase's list) and 1 (one creature
     at a time). Every record file must be equal. Two things differ even between two runs of one build, because the
     encoder walks a randomly ordered map: the order of a decision's sparse ids (compared as sorted lists), and with it
     the last digits of logp (up to 1.3e-4 seen in 1,800 games of three sets; compared to 1e-3).
  B  4,800 games replayed by both: those that OLD played in step A, and as many that it plays only for this (seeds 4-6).
     Logs from before phase 0.149 aren't used, since other rules may not replay them. At every decision the legal moves
     and the net's inputs must be equal, and at the end the result and the whole state. In seed 6 the player has the
     engine try out every target first (MTG_CHECK_TARGETS=1), as it did until 2026-12-22. Games that replay on neither
     side are counted; more than one in a hundred of a log is a FAIL, because B then proves little.
  C  The 2,400 games of seeds 4-6, and sampled worlds, again on NEW with PHASE_PAYMENT_PLAN_AUDIT=1: the engine also
     works out the answer of every payment shortcut the long way and stops on a difference. Must be equal to the runs
     without.
  D  The whole state and the seat's view at every decision, forced ones included, for the first 30 games of the eight logs
     of seed 1; and sampled worlds from seed 4 played on by the heuristic, as a search would (positions the logs never
     reach). NEW runs twice: as in training, where what only a screen shows is left out of the comparison, and with
     MTG_DISPLAYED=1, where everything must be equal.
  E  CPU seconds, alone on the machine: old, new, old again, order reversed every other round. The start-up (measured
     with `spec`) is taken off. On the Mac also instructions and cycles.
Cost, an estimate from the Mac's timings of phase 0.146 (0.5 s for a game of self-play): in hours of CPU, A 0.5, B 1, C 0.5,
D 1; so 15 to 30 minutes on 14 threads. E takes 40 minutes, alone on the machine.
Not covered: phase's own AI as an opponent (it plays by the clock, so two runs of one build differ too), drafts, and
formats other than two-player games of these four sets.

STOP AND RESUME. Ctrl-C, SIGTERM or a file DIR/STOP end it; the same command goes on where it was. Every finished run is
written to DIR at once. DIR belongs to one pair of binaries and one set of card files. At the end: DIR/summary.json and
DIR/summary.txt, over all steps that DIR has results of. Exit code 0: nothing failed, 1: a FAIL, 130: stopped.

WHAT MUST BE ON DISK. The 12 files of the table below (nets and decks, 202 MB; ORI's nets are
FDN's, carried over with net_to_set.py --fill near), with these SHA-1s; they are checked first.
On the Mac they lie at the paths in the last column. And the card files: card-data.json, coverage-data.json and
draft-pools.json. They are made anew for each engine, so any will do, but both builds are pointed at the same ones: their
SHA-1s go into DIR/run.json and the summary, and the check stops if one of them changes while it runs or before it goes
on. It says so when phase's note beside them (card-data-meta.json) names another commit than OLD's. For another machine,
--pack copies everything into one folder (about 385 MB, with a manifest.json) and --data names that folder there. No
human data is among them.

ON THE PC. Nothing here touches the PC's own checkouts of this repo or of phase, or their target folders: git only gets new
objects and two new branches, and everything is checked out and built under C:\b. Don't use `trainctl.py sync-code` for it:
that one does move both checkouts.
  1. On the Mac, in the repo's root. A folder with a config.json under runs/ is mirrored to the PC by trainctl within a few
     minutes (385 MB), so config.json comes last:
       R=mtg/data.nosync/runs/engine-check
       python3.12 mtg/tools/engine_check.py --pack $R/pack
       git bundle create $R/pack/main.bundle a2af269..main
       git -C mtg/phase-wt.nosync/perf bundle create "$PWD/$R/pack/perf.bundle" b0bbee8ebc..tzgolk/perf
       printf mac > $R/OWNER; echo '{"kind": "job", "cmd": ["{py}", "-c", "pass"]}' > $R/config.json
  2. On the PC (PowerShell). The repo there must know a2af269 and phase b0bbee8ebc; if one is missing, `git fetch` says so
     and does nothing. (Phase was at b0bbee8ebc on 2026-12-22.)
       $P = "C:\src\tzgolk-in\mtg\data.nosync\runs\engine-check\pack"
       cd C:\src\tzgolk-in
       git fetch $P\main.bundle main:engine-check
       git -c core.autocrlf=false worktree add --detach C:\b\main engine-check
       git -C mtg\phase.nosync fetch $P\perf.bundle tzgolk/perf:tzgolk/perf
       git -C mtg\phase.nosync -c core.autocrlf=false worktree add --detach C:\b\phase-old 14c2535128
       git -C C:\b\phase-old apply C:\b\main\mtg\research\bridge2\patches\counter-keywords-in-a-fixed-order.patch
       git -C mtg\phase.nosync -c core.autocrlf=false worktree add --detach C:\b\phase-new tzgolk/perf   # 67b16c33ba
  3. The player's sources at 1da4c42, with the hooks, and with mtg/Cargo.toml pointed at that engine:
       cd C:\b\main
       py -3.12 mtg\tools\engine_check.py --workspace C:\b\old --engine C:\b\phase-old --variant old
       py -3.12 mtg\tools\engine_check.py --workspace C:\b\new --engine C:\b\phase-new --variant new
  4. Build. The toolchain is nightly-2026-11-19 (each workspace has its rust-toolchain.toml). No RUSTFLAGS or other settings:
       cd C:\b\old\mtg; cargo build --profile iter --bin mtg-play --target-dir C:\b\target
       copy C:\b\target\iter\mtg-play.exe C:\b\old.exe
       cd C:\b\new\mtg; cargo build --profile iter --bin mtg-play --target-dir C:\b\target
       copy C:\b\target\iter\mtg-play.exe C:\b\new.exe
     The engine crate is the big one: allow 8 to 10 GB for its compiler process (a guess; 14 GB with other settings).
  5. Run. The last one needs the machine for itself; the others only need its processor time:
       cd C:\b\main
       $A = "--old","C:\b\old.exe","--new","C:\b\new.exe","--data",$P
       py -3.12 mtg\tools\engine_check.py $A --out C:\b\tiny --threads 4 --tiny
       py -3.12 mtg\tools\engine_check.py $A --out C:\b\check --threads 14 --steps "A,B,C,D"
       py -3.12 mtg\tools\engine_check.py $A --out C:\b\check --threads 14 --steps E
     (Without the quotes PowerShell splits the list.) The verdict is in C:\b\check\summary.txt. Never give --out a folder
     under runs\: the mirror deletes what the Mac doesn't have.
  6. Afterwards, if the space is wanted: `git worktree remove` for the three checkouts, and the rest of C:\b by hand.
Never tried on the PC so far: steps 1 to 5 are written from trainctl's code and mtg/WINDOWS_SETUP.md.
The hooks are patches on 1da4c42, in experiments/2026-12-21-infra-engine-speedups/code/: harness-old.patch and
harness-new.patch. They differ in one thing: NEW applies actions with apply_ai_action_proposal_undisplayed. On systems
other than the Mac their instruction counters are zeros.

"""
import argparse, ctypes, hashlib, io, json, math, os, platform, re, shutil, signal, statistics, subprocess, sys, tarfile, time
from pathlib import Path

import numpy as np

REPO = Path(__file__).resolve().parents[2]
PATCHES = REPO / "experiments/2026-12-21-infra-engine-speedups/code"
PLAYER, ENGINE = "1da4c42", {"old": "14c2535128", "new": "67b16c33ba"}
WIN = os.name == "nt"
LAB = "mtg/data.nosync/lab/"
TABLE = """
6a8325be735584882c3da9f47dede2090e97d236  20136888 nets/FDN-0.safetensors   mtg/data.nosync/runs/bridge-play/nets/i01960.safetensors
b56be415616b733b18e57686c1caff9944a8b643  20284448 nets/FDN-1.safetensors   LAB/nets/steps-start.safetensors
0f3f1512aba47dfe6c41f45e67ad128f76a847f6  20136936 nets/DSK-0.safetensors   LAB/perfws/logs/in/c08-dsk-near.safetensors
7a6ba3cda33bc3d2cde5d4737573f6645c0a19ce  20284504 nets/DSK-1.safetensors   LAB/perfws/logs/in/steps-dsk-near.safetensors
a30b189e8432582abcdec79fc4a8a39fa38b028e  19415016 nets/KTK-0.safetensors   LAB/perfws/logs/in/c08-ktk-near.safetensors
85e787a84132d1b6476df7ce9b6bfa4de3a07c83  19562584 nets/KTK-1.safetensors   LAB/perfws/logs/in/steps-ktk-near.safetensors
ec798c96de4a034f6d1ee1e37dd03c157bfa5933  32521900 decks/FDN.jsonl          mtg/data.nosync/runs/bridge/decks/current.jsonl
19ca69397b5204d5cfa594eb2955ac98f377eabc   5317495 decks/DSK.jsonl          LAB/perfws/logs/in/heur-DSK.jsonl
2d1aaa2fb1dba5a25def7d1acdd783920aa48cf2   4900168 decks/KTK.jsonl          LAB/perfws/logs/in/heur-KTK.jsonl
6187fbb5d6c7af755b6a6bf17b8df3b823f07b75  19482696 nets/ORI-0.safetensors   LAB/perfws/e149/ori/ORI-0.safetensors
6d3158d31e8376259fcfd9c472bb2ea679809bf5  19630264 nets/ORI-1.safetensors   LAB/perfws/e149/ori/ORI-1.safetensors
7f54da278b08f294addf9089259de21eb42f10f3    255978 decks/ORI.jsonl          LAB/perfws/e149/ori/decks.jsonl
"""  # SHA-1, bytes, name in the packed folder, place in the repo on the Mac
FILES = {n: (h, int(b), src.replace("LAB/", LAB)) for h, b, n, src in map(str.split, TABLE.strip().splitlines())}
CARDS = ("card-data.json", "coverage-data.json", "draft-pools.json")  # not pinned: they are made anew for each engine
SETS, MODES = ("FDN", "DSK", "KTK", "ORI"), (0, 1)
# A log is a run of 100 games that OLD played: (set, combat mode, seed). Step A plays seeds 1 to 3 on both builds.
LOGS = [(s, m, k) for k in (1, 2, 3, 4, 5, 6) for s in SETS for m in MODES]
TRIED = 6  # in this seed's games the player has the engine try out every target first, as it did until 2026-12-22
AUDITED = [l for l in LOGS if l[2] > 3]
DEEP = [l for l in LOGS if l[2] == 1]
ROLL = [l for l in LOGS if l[2] == 4]
TIMED = [("FDN", 0, 1), ("FDN", 0, 2), ("DSK", 1, 1), ("KTK", 1, 1)]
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


def card_files(a):
    """-> the folder for MTG_PHASE, and the card files: --cards, else the packed folder, else phase's checkout in this repo."""
    root = at(a.cards) if a.cards else at(a.data) / "phase" if a.data else REPO / "mtg/phase.nosync"
    files = {n: root / "client/public" / n for n in CARDS}
    if not files["draft-pools.json"].is_file():
        files["draft-pools.json"] = REPO / "mtg/data/draft-pools.json"
    for f in files.values():
        if not f.is_file():
            sys.exit(f"{f} is missing")
    return root, files


def made_by(root):
    """The phase commit that made the card data, as phase's own note beside it says."""
    try:
        return json.loads((root / "client/public/card-data-meta.json").read_text(encoding="utf-8"))["commit"]
    except (OSError, ValueError, KeyError):
        return "unknown"


def pack(a):
    """Copy the files of FILES and the card files into one folder, with a manifest."""
    d, rows, (root, cards) = at(a.pack), [], card_files(a)
    for name, (h, size, src) in FILES.items():
        s, t = REPO / src, d / name
        if not s.is_file() or s.stat().st_size != size or sha1(s) != h:
            sys.exit(f"{s} is missing or not the file this script was written for (SHA-1 {h})")
        t.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(s, t)
        rows.append({"file": name, "bytes": size, "sha1": h, "from": src})
    (d / "phase/client/public").mkdir(parents=True, exist_ok=True)
    for name, s in [*cards.items(), ("card-data-meta.json", root / "client/public/card-data-meta.json")]:
        if s.is_file():
            t = d / "phase/client/public" / name
            shutil.copyfile(s, t)
            rows.append({"file": f"phase/client/public/{name}", "bytes": t.stat().st_size, "sha1": sha1(t), "from": str(s)})
    total = sum(r["bytes"] for r in rows)
    save(d / "manifest.json", {"files": rows, "bytes": total, "cards made by phase": made_by(root)})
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
    # mtg-room compiles one source file of phase's straight from `phase.nosync/` beside it (room/src/phase_agent.rs).
    suggest = "crates/draft-wasm/src/suggest.rs"
    (d / "mtg/phase.nosync" / suggest).parent.mkdir(parents=True)
    shutil.copyfile(engine / suggest, d / "mtg/phase.nosync" / suggest)
    if "fn grant_counter_keywords" not in (engine / "crates/engine/src/game/layers.rs").read_text(encoding="utf-8"):
        print("note: this engine puts keywords from counters in a random order, so it differs from itself. Apply\n  mtg/research/bridge2/patches/counter-keywords-in-a-fixed-order.patch")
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


def compare_records(a, b):
    """-> (what differs, facts) of two self-play folders."""
    names = [sorted(p.relative_to(d).as_posix() for p in d.rglob("*") if p.suffix in (".u8", ".u16", ".u32", ".f32", ".zst")) for d in (a, b)]
    bad = sorted(set(names[0]) ^ set(names[1])) + [n for n in names[0] if n in names[1] and not equal(a / n, b / n)]
    acts = sum(p.stat().st_size // 2 for p in a.rglob("act.u16"))
    return ([] if acts else ["no decisions recorded"]) + bad, {"games": json.loads((a / "done").read_text(encoding="utf-8"))["games"], "decisions": acts, "files": len(names[0])}


def compare_prints(a, b, skip):
    """-> (what differs, facts) of two fingerprint files (one line per game of a log), leaving out the fields `skip`.
    A game that replays on neither side shows nothing; more than one in a hundred of them is a failure too."""
    x, y = (p.read_text(encoding="utf-8").splitlines() for p in (a, b))
    field = lambda l, k: (re.search(rf" {k} ([0-9a-f]+)", l) or [0, ""])[1]
    clean = lambda l: re.sub(rf" (?:{'|'.join(skip)}) [0-9a-f]{{16}}", "", l) if skip else l
    bad = [f"{len(x)} and {len(y)} games"] if len(x) != len(y) or not x else []
    for l, m in zip(x, y):
        if clean(l) != clean(m):
            keys = [k for k in ("cand", "inputs", "bare", "vbare", "fbare", *SCREEN, "issued", "offered", "refused") if k not in skip and field(l, k) != field(m, k)]
            bad.append(f"{l.split()[0]}: {', '.join(keys) or 'result'} (first ...{l[-45:]} | second ...{m[-45:]})")
    broken = [l for l, m in zip(x, y) if " ok " not in l and " ok " not in m]
    bad += [f"{l.split()[0]} doesn't replay on either side: {l[-60:]}" for l in broken] if len(broken) * 100 > len(x) else []
    return bad, {"games": len(x), "decisions": sum(int(field(l, "issued") or 0) for l in x), "that replay on neither side": len(broken)}


class Check:
    def __init__(self, a):
        self.a, self.out, self.running, self.t0 = a, at(a.out), {}, time.time()
        self.bin = {k: at(v) for k, v in (("old", a.old), ("new", a.new))}
        self.data = at(a.data) if a.data else None
        self.phase, self.cards = card_files(a)
        self.procs = min(a.procs or a.threads, a.threads)
        self.runs, self.checks = {}, []  # name -> (command, environment, threads, the run it reads); (step, name, runs, compare)
        for d in ("runs", "checks"):
            (self.out / d).mkdir(parents=True, exist_ok=True)

    def file(self, name):
        return self.data / name if self.data else REPO / FILES[name][2]

    def ready(self):
        """Are all input files there, and does DIR belong to these two binaries and these card files?"""
        inputs = [*self.bin.values(), *self.cards.values(), *map(self.file, FILES)]
        for p in inputs:
            if not p.is_file():
                sys.exit(f"{p} is missing")
        self.seen = {p: (p.stat().st_size, p.stat().st_mtime_ns) for p in inputs}  # before the hashing, see `unchanged`
        for name, (h, size, _) in FILES.items():
            if self.seen[self.file(name)][0] != size or sha1(self.file(name)) != h:
                sys.exit(f"{self.file(name)} is not the file this check was written for (SHA-1 {h})")
        about = lambda p: {"path": str(p), "sha1": sha1(p)}
        me = {**{k: about(p) for k, p in self.bin.items()}, "tiny": self.a.tiny, "cards": {n: about(p) for n, p in self.cards.items()},
              "cards made by phase": made_by(self.phase)}
        if not me["cards made by phase"].startswith(ENGINE["old"]):
            print(f"note: the card data were made by phase {me['cards made by phase'][:10]}, not by {ENGINE['old']}")
        f, key = self.out / "run.json", lambda m: [m["old"]["sha1"], m["new"]["sha1"], m["tiny"], *(m["cards"][n]["sha1"] for n in CARDS)]
        if f.exists():
            if key(json.loads(f.read_text(encoding="utf-8"))) != key(me):
                sys.exit(f"{self.out} holds the results of other binaries, of other card data or of --tiny; choose another --out")
        else:
            said = {}
            for k, b in self.bin.items():
                # without a log, `perf` only complains, but in its own words; `spec` loads the cards and describes the game
                for args, sign in (["perf"], "--log"), (["spec"], "{"):
                    r = subprocess.run([str(b), *args], env=self.env("FDN", 1), capture_output=True, text=True, encoding="utf-8", errors="replace")
                    if sign not in (r.stderr if args == ["perf"] else r.stdout):
                        sys.exit(f"--{k} {b} doesn't start here, was built without the measuring hooks, or can't read these cards "
                                 f"(`{args[0]}`, exit code {r.returncode}):\n{(r.stderr + r.stdout)[-800:]}")
                said[k] = r.stdout
            if said["old"] != said["new"]:
                sys.exit("the two builds describe the game differently (`spec`)")
        save(f, me)
        self.me = me

    def unchanged(self):
        """Both builds must have read the same files, so a file that changes while we run ends the check."""
        for p, was in self.seen.items():
            now = p.stat() if p.is_file() else None
            if not now or (now.st_size, now.st_mtime_ns) != was:
                sys.exit(f"{p} changed while the check was running. What is done stays valid if the file comes back; else choose another --out.")

    def env(self, set_, seed, extra=None):
        """Only our own MTG_* settings, whatever the shell has set; the same files for both builds."""
        e = {k: v for k, v in os.environ.items() if not k.startswith(("MTG_", "PHASE_"))}
        return {**e, "MTG_PHASE": str(self.phase), "MTG_DRAFT_POOLS": str(self.cards["draft-pools.json"]),
                "MTG_FORMAT": f"set:{set_}", "MTG_HUMAN_DECKS": str(self.file(f"decks/{set_}.jsonl")), "MTG_CHECK_TARGETS": str(int(seed == TRIED)),
                "MTG_MAX_GAME_SECS": "1000",  # no game may end by the clock: the faster build would play on
                "RUST_MIN_STACK": str(64 << 20), **(extra or {})}

    def collect(self, build, set_, mode, seed, out):
        return [str(self.bin[build]), "collect", "--net", str(self.file(f"nets/{set_}-{mode}.safetensors")), "--out", str(out),
                "--games", str(2 if self.a.tiny else 100), "--threads", "1", "--lanes", "16", "--seed", str(seed)]

    def play(self, build, set_, mode, seed):
        """A run of self-play; returns its name. The games that OLD plays are the logs of B to E."""
        name = f"play-{set_}-{mode}-{seed}-{build}"
        self.runs[name] = (self.collect(build, set_, mode, seed, self.out / f"runs/{name}.part"), self.env(set_, seed), 1, None)
        return name

    def log(self, log):
        return self.out / f"runs/{self.play('old', *log)}.out/games-00.bin.zst"

    def prints(self, build, log, level, most=0, roll=False, audit=False, shown=False):
        """A run that fingerprints a log's games; returns its name."""
        name = f"{'-'.join(map(str, log))}-{'roll' if roll else f'level{level}'}-{build}{'-audit' * audit}{'-shown' * shown}"
        t = -(-self.a.threads // self.procs)  # rounded up: then fewer processes run at once
        cmd = [str(self.bin[build]), "perf", "--log", self.log(log).as_posix(), "--hash", str(level), "--threads", str(t),
               "--out", str(self.out / f"runs/{name}.part")]
        if most or self.a.tiny:
            cmd += ["--max", str(1 if self.a.tiny else most)]
        if roll:
            cmd += ["--mode", "rollout", "--every", "2", "--at", "16", "--worlds", "1", "--depth", "20"]
        extra = {**({"PHASE_PAYMENT_PLAN_AUDIT": "1"} if audit else {}), **({"MTG_DISPLAYED": "1"} if shown else {})}
        self.runs[name] = (cmd, self.env(log[0], log[2], extra), t, self.play("old", *log))
        return name

    def plan(self):
        """All runs and checks of A to D."""
        few = lambda logs: [("FDN", 1, 1)] if self.a.tiny else logs
        name = lambda step, log: f"{step}-{'-'.join(map(str, log))}"
        for l in few([l for l in LOGS if l[2] <= 3]):
            self.checks.append(("A", name("A", l), [self.play("old", *l), self.play("new", *l)], compare_records))
        pair = lambda step, name, runs, skip: self.checks.append((step, name, runs, lambda x, y: compare_prints(x, y, skip)))
        for l in few(LOGS):
            pair("B", name("B", l), [self.prints("old", l, 1), self.prints("new", l, 1)], SCREEN)
        for l in few(AUDITED):
            pair("C", name("C", l), [self.prints("new", l, 1), self.prints("new", l, 1, audit=True)], ())
        for l in few(ROLL):
            pair("C", name("C", l) + "-roll", [self.prints("new", l, 1, roll=True), self.prints("new", l, 1, roll=True, audit=True)], ())
        for l, roll in [(l, False) for l in few(DEEP)] + [(l, True) for l in few(ROLL)]:
            k = dict(roll=True) if roll else dict(most=30)
            old = self.prints("old", l, 1 if roll else 2, **k)
            pair("D", name("D", l) + "-roll" * roll, [old, self.prints("new", l, 1 if roll else 2, **k)], SCREEN)
            pair("D", name("D", l) + "-roll" * roll + "-shown", [old, self.prints("new", l, 1 if roll else 2, shown=True, **k)], ())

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
            if name.startswith("play-") and not any(name in runs for _, _, runs, _ in self.checks):
                self.games_only(name)
            return ""
        tail = log.read_text(encoding="utf-8", errors="replace").strip()[-600:]
        return f"exit code {p.returncode}: {tail or 'no output'}"

    def games_only(self, name):
        """A run of self-play has served; its games stay as a log, its record files go."""
        for s in self.result(name).glob("s[0-9]*"):
            shutil.rmtree(s, ignore_errors=True)

    def before(self):
        """The checks that DIR already has the verdict of."""
        return {f.stem: json.loads(f.read_text(encoding="utf-8")) for f in (self.out / "checks").glob("*.json")}

    def go(self, steps, verdict, more=()):
        """Do all runs that aren't done, `more` included, and every check of `steps` as soon as its runs are there; adds to `verdict`."""
        failed, checks = {}, [c for c in self.checks if c[0] in steps]
        need = [r for r in [*more, *(r for _, n, runs, _ in checks if n not in verdict for r in runs)] if not self.result(r)]
        logs = [self.runs[r][3] for r in need if self.runs[r][3] and not self.result(self.runs[r][3])]
        todo = list(dict.fromkeys(logs + need))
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
                if step == "A" and not bad:
                    for r in runs:
                        self.games_only(r)
            if not todo and not self.running:
                return
            self.stop_asked()
            for name in [n for n in todo if self.runs[n][3] in failed]:
                todo.remove(name)
                failed[name] = "the games to replay could not be played"
            self.unchanged()
            while len(self.running) < self.procs:
                used = sum(self.runs[n][2] for n in self.running)
                name = next((n for n in todo if used + self.runs[n][2] <= self.a.threads and (not self.runs[n][3] or self.result(self.runs[n][3]))), None)
                if not name:
                    break
                todo.remove(name)
                cmd, env, t, _ = self.runs[name]
                part = self.out / f"runs/{name}.part"
                shutil.rmtree(part, ignore_errors=True) if part.is_dir() else part.unlink(missing_ok=True)
                self.running[name] = (self.start(cmd, env, self.out / f"runs/{name}.log"), time.time())
            time.sleep(0.2)
            for name, (p, t) in list(self.running.items()):
                if p.poll() is not None:
                    del self.running[name]
                    done += 1
                    self.unchanged()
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
        work = [] if tiny else [("replay", "-".join(map(str, l)), l) for l in TIMED]
        work += [("self-play, mode 1", "FDN", 1)] + ([] if tiny else [("self-play, mode 1", "FDN", 2), ("self-play, mode 1", "DSK", 1),
                 ("self-play, mode 1", "KTK", 1), ("self-play, mode 0", "FDN", 1)])
        label = lambda w: f"{w[0]}: {w[1]}" + (f" seed {w[2]}" if w[0] != "replay" else "")
        arms, rounds = ("old", "new", "old again"), 1 if tiny else self.a.reps
        done = {}
        for l in f.read_text(encoding="utf-8").splitlines() if f.exists() else []:
            r = json.loads(l)
            done[r["arm"], r["work"], r["round"]] = r
        jobs = [(arm, "start-up", i) for i in range(1 if tiny else 3) for arm in arms[:2]]
        jobs += [(arm, w, i) for i in range(rounds) for k, w in enumerate(work) for arm in (arms if (i + k) % 2 == 0 else arms[::-1])]
        for arm, w, i in jobs:
            key = (arm, w if w == "start-up" else label(w), i)
            if key in done:
                continue
            if not run:
                return {}
            b = arm.split()[0]
            if w == "start-up":
                cmd, env = [str(self.bin[b]), "spec"], self.env("FDN", 1)
            elif w[0] == "replay":
                cmd, env = [str(self.bin[b]), "replay-check", "--log", self.log(w[2]).as_posix()], self.env(w[2][0], w[2][2])
            else:
                cmd, env = self.collect(b, w[1], int(w[0][-1]), w[2], part), self.env(w[1], w[2])
            shutil.rmtree(part, ignore_errors=True)
            self.unchanged()
            r = {"arm": arm, "work": key[1], "round": i, **self.measure(cmd, env)}
            self.unchanged()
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
                    for kind, key in ((w[0], label(w)) for w in work)]
            out[unit] = {k: {"new/old": interval([n / ((o + p) / 2) for q, n, o, p in rows if k in (q, "all")]),
                             "old again/old": interval([p / o for q, _, o, p in rows if k in (q, "all")])} for k in dict.fromkeys(["all", *(r[0] for r in rows)])}
        return out


def interval(x):
    """-> mean, half width of its 95% interval (t distribution), number of pairs"""
    t = [0, 12.71, 4.30, 3.18, 2.78, 2.57, 2.45, 2.36, 2.31, 2.26, 2.23, 2.20, 2.18, 2.16, 2.14, 2.13, 2.12, 2.11, 2.10, 2.09]
    n = len(x)
    return [statistics.fmean(x), t[min(n - 1, 19)] * statistics.stdev(x) / math.sqrt(n) if n > 1 else None, n]


ABOUT = {"A": "self-play, all record files", "B": "OLD's games replayed: moves, inputs, results", "C": "payment shortcuts against the long way",
         "D": "whole state and view; sampled worlds"}


def summary(c, verdict, times, stopped):
    s = {**c.me, "machine": f"{platform.platform()}, {platform.processor()}, {os.cpu_count()} threads",
         "written": time.strftime("%Y-%m-%d %H:%M"), "stopped": stopped, "steps": {}}
    lines = [f"engine_check {s['written']}{'  --tiny: proves nothing about the engine' if c.a.tiny else ''}", f"old {s['old']['path']}  {s['old']['sha1'][:10]}",
             f"new {s['new']['path']}  {s['new']['sha1'][:10]}", "cards " + ", ".join(f"{n} {x['sha1'][:10]}" for n, x in c.me["cards"].items()),
             f"      made by phase {c.me['cards made by phase'][:10]}, in {c.phase}", s["machine"], ""]
    for k in ABOUT:
        names = [n for st, n, _, _ in c.checks if st == k]
        v = [verdict[n] for n in names if n in verdict]
        word = "FAIL" if any(not x["pass"] for x in v) else "PASS" if len(v) == len(names) else "not finished" if v else "not run"
        add = {f: sum(x.get(f, 0) for x in v) for f in ("games", "decisions", "that replay on neither side")}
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
    p.add_argument("--cards", metavar="PHASE", help="folder whose client/public holds the card files (default: PACK/phase, or mtg/phase.nosync)")
    p.add_argument("--reps", type=int, default=2)
    p.add_argument("--tiny", action="store_true")
    p.add_argument("--pack", metavar="DIR")
    p.add_argument("--workspace", metavar="DIR")
    p.add_argument("--engine", metavar="PHASE")
    p.add_argument("--variant", choices=("old", "new"))
    a = p.parse_args()
    if a.pack:
        return pack(a)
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
        c.go(steps, verdict, [c.play("old", *l) for l in TIMED] if "E" in steps and not a.tiny else [])
        times = c.timing("E" in steps)
    except KeyboardInterrupt:
        stopped = True
    finally:
        c.kill()
    bad = summary(c, verdict, times, stopped)
    sys.exit(130 if stopped else 1 if bad else 0)


if __name__ == "__main__":
    main()
