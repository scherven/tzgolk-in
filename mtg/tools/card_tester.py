#!/usr/bin/env python3
"""Tests card fixes handed over by the fixing agents, and reports back. Runs as the trainctl job `cards`.

usage: python3.12 mtg/tools/card_tester.py --job RUN_DIR        # the tester itself
       python3.12 mtg/tools/card_tester.py hand WRITER COMMIT --cards "A; B" --tests "4:my_test 2:other" [--note TEXT]
       python3.12 mtg/tools/card_tester.py reports WRITER [--all] # that writer's unread reports
       python3.12 mtg/tools/card_tester.py claim WRITER [SET]     # take the newest free set (or SET), print it
       python3.12 mtg/tools/card_tester.py loops                  # check the loop tests at the next chance
       python3.12 mtg/tools/card_tester.py status

Nobody waits for anybody. A writer commits on its own branch, hands the commit over and starts the next card. The
tester takes everything that has arrived:

  quick   merge it on top of what passed before; parser tests; card data and fixtures; the tests named in the hand-over
  full    once nothing new waits, or 8 hand-overs or 2 hours have piled up: the whole workspace, and no card may have
          lost support. If it passes, tzgolk/fix-sweep moves forward to it. The slow infinite-loop tests are left out.
  loops   once 12 cards have been accepted since the last time (or on `card_tester.py loops`): those loop tests. They
          take most of the time of a whole run and a card fix rarely touches them. If one fails, the accepted
          hand-overs are searched by halves for the one that broke it, and its writer gets a report. The fix goes on top.

When something fails, the hand-overs are added one at a time to find the guilty one. That one goes back to its writer with the
failing tests; the rest go on. Generated lists (card fixtures, confirmed-misparses) are merged entry by entry, so two
writers don't collide there. A writer may hand over again under a new commit after fixing.

--tests: SHARD:FILTER for phase-engine's integration tests. The parser tests always run.

Files, in mtg/data.nosync/sweep: inbox/ID.json, reports/ID.json, reports/ID.log, tester.json (state), claims.json.
Everything is on disk, so the job can stop at any time and go on later. Compiles one thing at a time, and only while
no other cargo runs and no card batch waits in the night queue; the queue's memory and disk rules apply.
"""
import argparse
import fcntl
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import time
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
MTG = REPO / "mtg"
D = Path(os.environ.get("CARD_TESTER_DIR") or MTG / "data.nosync/sweep")
TREE = Path(os.environ.get("CARD_TESTER_TREE") or MTG / "phase-wt.nosync/ori-build")   # the tester's own worktree
HOME = Path(os.environ.get("CARD_TESTER_HOME") or MTG / "phase-wt.nosync/sweep")       # has BRANCH checked out
BRANCH = "tzgolk/fix-sweep"
NIGHT = Path(os.environ.get("CARD_TESTER_NIGHT") or MTG / "data.nosync/runs/night/queue/cpu")
FIX = "crates/engine/tests/fixtures/integration_cards"
MIS = "crates/phase-ast/data/confirmed-misparses.toml"
JOBS, FULL_ITEMS, FULL_EVERY = 6, 8, 2 * 3600
LOOP_CARDS = int(os.environ.get("CARD_TESTER_LOOP_CARDS") or 12)
# Measured 2026-12-22: these take nearly 90% of the slowest test program's time.
LOOPS = ["mandatory_loop_draws", "loop_shortcut", "loop_period", "fantastic_four_bounded_loop", "committed_dump_walk"]
# Fail on the base engine too, or (skipped) kill the whole test program.
KNOWN = {"tactical_gate::tests::all_futile_affordable_x_counter_domain_is_rejected_before_fallback",
         "tactical_gate::tests::concrete_x_activation_uses_selected_index_and_its_pay_cost_carrier"}
SKIP = ["game_state_stack_budget"]
ENV = {"CARGO_TARGET_DIR": str(MTG / "target.nosync"), "CARGO_BUILD_JOBS": str(JOBS), "RUSTFLAGS": "",
       "CARGO_PROFILE_DEV_DEBUG": "none", "CARGO_PROFILE_TOOL_DEBUG": "none", "MTGJSON_SKIP_REFRESH": "1",
       # phase's scripts and one of its tests call plain python3, and macOS's own (3.9) is too old for them.
       "PATH": f"{Path(sys.base_prefix) / 'bin'}:{os.environ.get('PATH', '')}"}


class Stop(Exception):
    pass


def read(p: Path, default=None):
    try:
        return json.loads(p.read_text())
    except FileNotFoundError:
        return default


def write(p: Path, x):
    p.parent.mkdir(parents=True, exist_ok=True)
    t = p.with_name(f".{p.name}.{os.getpid()}")
    t.write_text(json.dumps(x, indent=1))
    os.replace(t, p)


def git(*a, tree=None, check=True) -> str:
    r = subprocess.run(["git", "-C", str(tree or TREE), *a], capture_output=True, text=True)
    if check and r.returncode:
        raise RuntimeError(f"git {' '.join(a)}: {r.stderr.strip()[:500]}")
    return r.stdout.strip()


# ---------------------------------------------------------------- merging

KEY = re.compile(r'(?:\{ key = |\{"key":)"((?:[^"\\]|\\.)*)"')
HUNK = re.compile(r"^<<<<<<< [^\n]*\n(.*?)^=======\n(.*?)^>>>>>>> [^\n]*\n", re.S | re.M)


def rows(text: str) -> dict:
    out = {}
    for line in text.splitlines(True):
        m = KEY.search(line[:300])
        if m:
            out.setdefault(m[1], line)
    return out


def merge_list(path: str):
    """Settle a conflict in a generated list, entry by entry against the common ancestor (ours wins a real clash)."""
    base, ours, theirs = (rows(git("show", f":{n}:{path}", check=False)) for n in (1, 2, 3))

    def pick(m):
        out = []
        for k in sorted(set(rows(m[1])) | set(rows(m[2]))):
            line = theirs.get(k) if ours.get(k) == base.get(k) else ours.get(k)
            if line:
                out.append(line)
        return "".join(out)
    f = TREE / path
    f.write_text(HUNK.sub(pick, f.read_text()))
    git("add", path)


def clean():
    git("merge", "--abort", check=False)
    git("checkout", "-q", "-f", "HEAD")


def merge(item: dict) -> list:
    """Merge a hand-over on top of the worktree's commit. Returns the files that clash (then nothing is merged)."""
    r = subprocess.run(["git", "-C", str(TREE), "-c", "merge.conflictStyle=merge", "merge", "--no-ff", "--no-commit", item["commit"]], capture_output=True, text=True)
    bad = [p for p in git("diff", "--name-only", "--diff-filter=U").splitlines() if not (p.startswith(FIX) or p == MIS)]
    if bad:
        clean()
        return bad
    for p in git("diff", "--name-only", "--diff-filter=U").splitlines():
        merge_list(p)
    if r.returncode and not (Path(git("rev-parse", "--absolute-git-dir")) / "MERGE_HEAD").exists():
        clean()
        return [f"merge failed: {(r.stderr or r.stdout).strip()[:300]}"]
    if git("diff", "--cached", "--name-only") or (Path(git("rev-parse", "--absolute-git-dir")) / "MERGE_HEAD").exists():
        git("commit", "-q", "-m", f"cards {item['id']}: {'; '.join(item['cards'])[:150]}")
    return []


# ---------------------------------------------------------------- running tests

class Tester:
    def __init__(self, job: Path):
        self.job, self.halt, self.child = job, False, None
        self.st = read(D / "tester.json", {"cand": None, "passed": [], "full_at": time.time()})

    def save(self):
        write(D / "tester.json", self.st)

    def note(self, text):
        n = len(list((D / "reports").glob("*.json")))
        write(self.job / "status.json", {"run": self.job.name, "iter": n, "iters": n + len(self.waiting()),
                                         "updated": time.strftime("%F %T"), "note": text})

    def waiting(self) -> list:
        return sorted((read(p) for p in (D / "inbox").glob("*.json")), key=lambda x: x["at"])

    def stopping(self) -> bool:
        return self.halt or (self.job / "STOP").exists()

    def room(self):
        """Wait until a compile may start."""
        from lab_queue import no_room, swap_gb
        why = "x"
        while why:
            if self.stopping():
                raise Stop
            cards = [p for p in NIGHT.glob("*.json") if re.search(r"cardfix|shelved", p.name) and not p.with_suffix(".done").exists()]
            cargo = subprocess.run(["pgrep", "-x", "cargo"], capture_output=True, text=True).stdout.split()
            why = no_room() or ("waiting: swap above 10 GB" if swap_gb() > 10 else None) \
                or ("waiting for the night queue's card batches" if cards else None) or ("waiting for another compile" if cargo else None)
            if why:
                self.note(why)
                time.sleep(10)

    def run(self, cmd: list, log: Path) -> tuple:
        """Run one command in the worktree; (exit code, its output). Starts it again if memory ran short."""
        from lab_queue import no_room
        while True:
            self.room()
            with open(log, "a") as f:
                f.write(f"# {time.strftime('%F %T')} {' '.join(cmd)}\n")
                f.flush()
                start = f.tell()
                c = self.child = subprocess.Popen(["nice", "-n", "15", *cmd], cwd=TREE, stdout=f, stderr=subprocess.STDOUT,
                                                  env={**{k: v for k, v in os.environ.items() if k != "MTG_PHASE"}, **ENV}, start_new_session=True)
                why = None
                while c.poll() is None:
                    time.sleep(2)
                    why = no_room()
                    if why or self.stopping():
                        os.killpg(c.pid, signal.SIGTERM)
                        try:
                            c.wait(20)
                        except subprocess.TimeoutExpired:
                            os.killpg(c.pid, signal.SIGKILL)
                            c.wait()
                        break
                self.child = None
                if self.stopping():
                    raise Stop
                if why:
                    f.write(f"# stopped: {why}\n")
                    continue
            with open(log, errors="replace") as f:
                f.seek(start)
                return c.returncode, f.read()

    def threads(self) -> str:
        """The night queue and the tester share 8 threads."""
        busy = any(not p.with_suffix(".done").exists() for p in NIGHT.glob("*.json"))
        return "4" if busy else "8"

    def test(self, args: list, filters: list, log: Path, skip=SKIP) -> list:
        """Failing tests of one cargo test call, as dicts; [] if all pass. Known failures don't count."""
        rc, out = self.run(["cargo", "test", "-j", str(JOBS), *args, "--no-fail-fast", "--", "--test-threads", self.threads(), *filters,
                            *(x for k in skip for x in ("--skip", k))], log)
        if rc == 0:
            return []
        names = sorted(set(re.findall(r"^test (\S+)(?: - should panic)? \.\.\. FAILED", out, re.M)))
        new = [n for n in names if n not in KNOWN]
        crash = re.search(r"overflowed its stack|signal: \d+|process didn't exit successfully", out)
        errors = re.findall(r"^error(?:\[E\d+\])?: .*(?:\n .*){0,12}", out, re.M)
        if names and not new and not (crash and "overflowed its stack" in crash[0]):
            return []
        targets = sorted(set(re.findall(r"`(-p \S+ --\S+(?: [\w-]+)?)`", out)))
        what = []
        for n in new[:40]:
            m = re.search(rf"^---- {re.escape(n)} stdout ----\n(.*?)(?=^---- |\Z)", out, re.M | re.S)
            what.append({"test": n, "says": m[1].strip()[:900] if m else ""})
        if not what:
            compile_errors = [e for e in errors if not e.startswith(("error: test failed", "error: could not", "error: "+"1 target"))]
            what = [{"test": "(does not compile)" if compile_errors else "(test program died)",
                     "says": "\n".join(compile_errors[:6])[:3000] or out[-1500:]}]
        for w in what:
            w["targets"] = targets
        return what

    def card_data(self, log: Path, base_cov: Path) -> tuple:
        """Regenerate card data and fixtures; (failures, coverage file). Fixture changes are committed."""
        rc, out = self.run(["./scripts/gen-card-data.sh"], log)
        if rc:
            return [{"test": "(card data)", "says": out[-2500:]}], None
        cov = TREE / "client/public/coverage-data.json"
        r = subprocess.run([sys.executable, "scripts/gen-test-fixture.py"], cwd=TREE, capture_output=True, text=True)
        if r.returncode:
            return [{"test": "(card fixtures)", "says": (r.stderr or r.stdout)[-1500:]}], cov
        git("add", FIX)
        if git("diff", "--cached", "--name-only"):
            git("commit", "-q", "-m", "card fixtures regenerated by the tester")
        if base_cov.exists():
            sup = lambda p: {c["card_name"] for c in json.loads(p.read_text())["cards"] if c["supported"]}
            lost = sorted(sup(base_cov) - sup(cov))
            if lost:
                return [{"test": "(cards that lost support)", "says": "; ".join(lost)[:2500]}], cov
        return [], cov

    # ------------------------------------------------------------ the two stages

    def build(self, base: str, items: list) -> list:
        """Check out base with the items merged; items that clash are reported and left out."""
        clean()
        git("checkout", "-q", "-f", "--detach", base)
        ok = []
        for x in items:
            bad = merge(x)
            if bad:
                self.report(x, "clash", [{"test": "(merge)", "says": f"clashes with {BRANCH} or an earlier hand-over in: {', '.join(bad)}. "
                                          f"Merge {base[:10]} into your branch, settle it and hand over again."}])
            else:
                ok.append(x)
        return ok

    def quick(self, items: list, log: Path) -> list:
        bad = self.test(["-p", "phase-parser", "--lib"], [], log)
        if bad:
            return bad
        bad, _ = self.card_data(log, D / "baseline/coverage-data.json")
        if bad:
            return bad
        by = {}
        for x in items:
            for t in x["tests"]:
                shard, _, name = t.partition(":")
                by.setdefault(shard, set()).add(name)
        for shard, names in sorted(by.items()):
            bad += self.test(["-p", "phase-engine", "--test", f"integration_{shard}"], sorted(names), log)
        return bad

    def culprits(self, base: str, items: list, probe) -> dict:
        """Add the items one at a time; whichever breaks what was good so far is guilty: {id: failures}."""
        if len(items) == 1:
            return {}
        out, kept = {}, []
        for x in items:
            self.note(f"looking for the cause: {x['id']}")
            if x["id"] not in [y["id"] for y in self.build(base, kept + [x])]:
                continue
            bad = probe(kept + [x])
            if bad:
                out[x["id"]] = bad + ([{"test": "(tested on top of)", "says": ", ".join(y["id"] for y in kept)}] if kept else [])
            else:
                kept.append(x)
        return out

    def report(self, x: dict, result: str, bad: list, commit=None):
        write(D / f"reports/{x['id']}.json", {**x, "result": result, "failures": bad, "tested": commit,
                                              "done": time.strftime("%F %T"), "read": False})
        (D / f"inbox/{x['id']}.json").unlink(missing_ok=True)
        with open(D / "tester-log.jsonl", "a") as f:
            f.write(json.dumps({"at": time.strftime("%F %T"), "id": x["id"], "result": result, "cards": x["cards"],
                                "failures": [b["test"] for b in bad]}) + "\n")

    def settle(self, base: str, items: list, bad: list, probe, stage: str):
        """Send the guilty items back and return the others."""
        guilty = self.culprits(base, items, probe) or {x["id"]: bad for x in items}
        own_fault = base == self.st.get("good") and not any(b["test"] in ("(card data)", "(card fixtures)", "(test program died)") for b in bad)
        if len(guilty) == len(items) and not own_fault:
            self.note("everything failed: testing the base alone")
            self.build(base, [])
            broken = probe([])
            if broken:
                for x in items:
                    self.report(x, f"not judged: {base[:10]} fails without it too", broken)
                return []
        for x in items:
            if x["id"] in guilty:
                self.report(x, f"failed {stage}", guilty[x["id"]])
        return [x for x in items if x["id"] not in guilty]

    def quick_stage(self):
        self.room()   # before touching the worktree: a night batch may be using it
        base = self.st["cand"] or git("rev-parse", BRANCH)
        items = self.build(base, self.waiting()[:FULL_ITEMS])
        while items:
            self.note("quick: " + ", ".join(x["id"] for x in items))
            log = D / f"reports/quick-{items[0]['id']}.log"
            bad = self.quick(items, log)
            if not bad:
                self.st["cand"] = self.st["good"] = git("rev-parse", "HEAD")
                self.st["passed"] += items
                self.save()
                for x in items:
                    self.report(x, "passed quick, full run to come", [], self.st["cand"])
                return
            items = self.build(base, self.settle(base, items, bad, lambda i: self.quick(i, log), "quick"))

    def full_stage(self):
        self.room()
        base, items = git("rev-parse", BRANCH), self.st["passed"]
        if git("merge-base", BRANCH, self.st["cand"]) != base:   # someone else moved the branch: start again from it
            for x in items:
                write(D / f"inbox/{x['id']}.json", x)
            self.st.update(cand=None, passed=[])
            return self.save()
        clean()
        git("checkout", "-q", "-f", "--detach", self.st["cand"])
        self.note("full: " + ", ".join(x["id"] for x in items))
        log = D / f"reports/full-{time.strftime('%m%d-%H%M')}.log"
        bad = self.test(["--workspace"], [], log, SKIP + LOOPS)
        if not bad:
            bad, cov = self.card_data(log, D / "baseline/coverage-data.json")
        self.st["full_at"] = time.time()
        if not bad:
            new = git("rev-parse", "HEAD")
            if git("status", "--porcelain", "--untracked-files=no", tree=HOME):
                raise RuntimeError(f"{HOME} has uncommitted changes; {BRANCH} can't move")
            git("merge", "-q", "--ff-only", new, tree=HOME)
            self.st["good"] = new
            (D / "baseline").mkdir(exist_ok=True)
            for n in ("coverage-data.json", "card-data.json"):
                shutil.copy(TREE / "client/public" / n, D / "baseline" / n)
            for x in items:
                self.report(x, "accepted", [], new)
            self.st["unlooped"] = self.st.get("unlooped", []) + [c for x in items for c in x["cards"]]
        else:
            def probe(one):
                if any(b["test"] in ("(card data)", "(card fixtures)", "(cards that lost support)") for b in bad):
                    return self.card_data(log, D / "baseline/coverage-data.json")[0]
                names = [b["test"] for b in bad if not b["test"].startswith("(")]
                out = []
                for t in bad[0].get("targets") or ["--workspace"]:
                    out += self.test(t.split(), names, log)
                return out
            rest = self.settle(base, items, bad, probe, "full")
            for x in rest:   # go through again without the guilty ones
                write(D / f"inbox/{x['id']}.json", x)
        self.st.update(cand=None, passed=[])
        self.save()

    def loop_stage(self):
        """The slow loop tests on the accepted branch; if some fail, find the hand-over that broke them."""
        self.room()
        head, good = git("rev-parse", BRANCH), self.st["loops_ok"]
        log = D / f"reports/loops-{time.strftime('%m%d-%H%M')}.log"

        def probe(commit, args, names):
            clean()
            git("checkout", "-q", "-f", "--detach", commit)
            return self.test(args, names, log)
        self.note("loop tests")
        bad = probe(head, ["--workspace"], LOOPS)
        names = sorted(b["test"] for b in bad)
        if not bad:
            self.st.update(loops_ok=head, loops_passed=True)
        elif names != self.st.get("loops_bad"):   # new failures: search the accepted hand-overs by halves
            merges = git("rev-list", "--first-parent", "--reverse", "--grep", "^cards [a-z]*-[0-9]*:", f"{good}..{head}").split()
            args = [w for t in bad[0]["targets"] for w in t.split()] if len(bad[0]["targets"]) == 1 else ["--workspace"]
            real = [n for n in names if not n.startswith("(")] or LOOPS
            lo, hi = 0, len(merges) - 1
            while lo < hi:
                mid = (lo + hi) // 2
                self.note(f"loop tests failed: {hi - lo + 1} hand-overs left to search")
                lo, hi = (lo, mid) if probe(merges[mid], args, real) else (mid + 1, hi)
            if merges:
                i = re.match(r"cards (\S+):", git("log", "-1", "--format=%s", merges[lo]))[1]
                self.report(read(D / f"reports/{i}.json"), "accepted, but breaks loop tests: hand over a fix on top", bad, merges[lo])
        self.st.update(unlooped=[], loops_bad=names, loops_at=time.strftime("%F %T"))
        (D / "loops-now").unlink(missing_ok=True)
        self.save()

    def main(self):
        (self.job / "ppo.pid").write_text(str(os.getpid()))
        for s in (signal.SIGTERM, signal.SIGINT):
            signal.signal(s, lambda *_: setattr(self, "halt", True))
        for n in ("inbox", "reports"):
            (D / n).mkdir(parents=True, exist_ok=True)
        self.st.setdefault("loops_ok", git("rev-parse", BRANCH))
        self.save()
        try:
            while not self.stopping():
                n = len(self.st["passed"])
                due = n and (n >= FULL_ITEMS or time.time() - self.st["full_at"] > FULL_EVERY)
                # After a failure, look again as soon as anything new was accepted.
                loops = len(self.st.get("unlooped", [])) >= (1 if self.st.get("loops_bad") else LOOP_CARDS) or (D / "loops-now").exists()
                if loops and not n:
                    self.loop_stage()
                elif self.waiting() and not due:
                    self.quick_stage()
                elif n:
                    self.full_stage()
                else:
                    self.st["full_at"] = time.time()
                    self.note("idle: nothing handed over")
                    time.sleep(5)
        except Stop:
            pass
        self.note("paused")


# ---------------------------------------------------------------- for the writers

def locked(name):
    D.mkdir(parents=True, exist_ok=True)
    f = open(D / name, "a")
    fcntl.flock(f, fcntl.LOCK_EX)
    return f


def hand(a):
    commit = git("rev-parse", "--verify", a.commit + "^{commit}", tree=".")   # HEAD means the writer's own folder
    if git("merge-base", commit, BRANCH) == commit:
        sys.exit(f"{commit[:10]} is already in {BRANCH}: nothing new to test. Run this in your own worktree, after committing.")
    if git("status", "--porcelain", "--untracked-files=no", tree="."):
        print("note: this folder has uncommitted changes; they are not part of the hand-over")
    for t in a.tests.split():
        if not re.fullmatch(r"\d:\w[\w:]*", t):
            sys.exit(f"--tests wants SHARD:FILTER, not {t!r}")
    with locked("hand.lock"):
        n = 1 + max([int(p.name.split("-")[1].split(".")[0]) for d in ("inbox", "reports") for p in (D / d).glob(f"{a.writer}-[0-9]*.json")], default=0)
        x = {"id": f"{a.writer}-{n:03d}", "writer": a.writer, "commit": commit, "cards": [c.strip() for c in a.cards.split(";") if c.strip()],
             "tests": a.tests.split(), "note": a.note, "at": time.time()}
        write(D / f"inbox/{x['id']}.json", x)
    print(f"handed over as {x['id']}. Don't wait for it: start the next card.")


def reports(a):
    for p in sorted((D / "reports").glob(f"{a.writer}-[0-9]*.json")):
        x = read(p)
        if x["read"] and not a.all:
            continue
        print(f"{x['id']} {x['result']} ({'; '.join(x['cards'])}) {x['done']}")
        for b in x["failures"]:
            print(f"  {b['test']}\n    " + b["says"].replace("\n", "\n    "))
        write(p, {**x, "read": True})


def claim(a):
    with locked("claims.lock"):
        c = read(D / "claims.json", {})
        order = read(D / "set-order.json", [])
        s = a.set or next((x for x in order if x not in c), None)
        if not s:
            sys.exit("no free set")
        if c.get(s, {}).get("writer", a.writer) != a.writer:
            sys.exit(f"{s} is taken by {c[s]['writer']}")
        c[s] = {"writer": a.writer, "since": time.strftime("%F %T")}
        write(D / "claims.json", c)
    print(s)


def loops(_):
    (D / "loops-now").touch()
    print("the loop tests run at the next chance")


def status(_):
    print(json.dumps(read(MTG / "data.nosync/runs/cards/status.json", {})))
    print("waiting:", ", ".join(p.stem for p in sorted((D / "inbox").glob("*.json"))) or "nothing")
    print("claims:", {k: v["writer"] for k, v in read(D / "claims.json", {}).items()})
    st = read(D / "tester.json", {})
    said = f"failing: {', '.join(st['loops_bad'])}" if st.get("loops_bad") else "passing"
    print("loop tests: " + (f"last run {st['loops_at']}, {said}" if st.get("loops_at") else "not run yet")
          + f"; {len(st.get('unlooped', []))} cards accepted since; good up to {st['loops_ok'][:10] if st.get('loops_passed') else 'nothing yet'}")
    try:
        print("last results:\n" + "".join(open(D / "tester-log.jsonl").readlines()[-12:]))
    except FileNotFoundError:
        pass


def main():
    if "--job" in sys.argv:
        return Tester(Path(sys.argv[sys.argv.index("--job") + 1])).main()
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("hand")
    p.add_argument("writer"), p.add_argument("commit"), p.add_argument("--cards", required=True), p.add_argument("--tests", default=""), p.add_argument("--note", default="")
    p = sub.add_parser("reports")
    p.add_argument("writer"), p.add_argument("--all", action="store_true")
    p = sub.add_parser("claim")
    p.add_argument("writer"), p.add_argument("set", nargs="?")
    sub.add_parser("status")
    sub.add_parser("loops")
    a = ap.parse_args()
    {"hand": hand, "reports": reports, "claim": claim, "status": status, "loops": loops}[a.cmd](a)


if __name__ == "__main__":
    main()
