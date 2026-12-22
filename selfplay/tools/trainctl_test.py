#!/usr/bin/env python3
"""Tests of trainctl.py and pc_update.py: two computers played on this one, each with its own folder, repositories,
settings and port. Nothing here touches the real server, its runs or its checkouts.

    python3.12 selfplay/tools/trainctl_test.py [-v] [TestName]      # about a minute

"mac" has all three checkouts, Antikythera as a shallow clone like the real one. "pc" starts without Antikythera and with
Git for Windows' line-ending setting. The programs, cargo and the trainer are small stand-ins.
"""
import contextlib
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
sys.path.insert(0, str(HERE))
import trainctl  # noqa: E402

OLD_TOOLS = "43ee0f9"  # the last commit whose trainctl.py knows two checkouts
BASE_ENV = {k: v for k, v in os.environ.items() if not k.startswith(("GIT_", "MTG_", "SELFPLAY_", "TRAINCTL"))}
WHO = {f"GIT_{a}_{b}": v for a in ("AUTHOR", "COMMITTER") for b, v in (("NAME", "test"), ("EMAIL", "test@example.invalid"))}
LONG = "cards/a/" + "a-card-with-a-very-long-name-" * 6 + ".card"


def git(p, *a, env=None):
    r = subprocess.run(["git", "-C", str(p), *a], capture_output=True, text=True, env={**BASE_ENV, **WHO, "GIT_CONFIG_GLOBAL": os.devnull, **(env or {})})
    if r.returncode:
        raise AssertionError(f"git {' '.join(a)}: {r.stderr}")
    return r.stdout.strip()


def commit(p, files: dict, msg="x"):
    for f, text in files.items():
        (p / f).parent.mkdir(parents=True, exist_ok=True)
        (p / f).write_bytes(text if isinstance(text, bytes) else text.encode())
    git(p, "add", "-A")
    git(p, "commit", "-qm", msg)
    return git(p, "rev-parse", "HEAD")


def free_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


CARGO = {
    "mtg/Cargo.toml": '[workspace]\nmembers = ["room", "ai", "aky"]\nexclude = ["phase.nosync", "antikythera.nosync"]\n\n[workspace.dependencies]\n'
                      'engine = { path = "phase.nosync/crates/engine" }\nantikythera-core = { path = "antikythera.nosync/crates/core" }\nserde = { version = "1" }\n',
    "mtg/room/Cargo.toml": '[package]\nname = "mtg-room"\n', "mtg/ai/Cargo.toml": '[package]\nname = "mtg-ai"\n', "mtg/aky/Cargo.toml": '[package]\nname = "mtg-aky"\n'}
CARGO_BEFORE = {"mtg/Cargo.toml": CARGO["mtg/Cargo.toml"].replace(', "aky"', "").replace(', "antikythera.nosync"', "").replace('antikythera-core = { path = "antikythera.nosync/crates/core" }\n', "")}
TRAINER = "import sys\nfrom pathlib import Path\nrd = Path(sys.argv[sys.argv.index('--run') + 1])\n(rd / 'started-with').write_text(sys.argv[sys.argv.index('--bin') + 1])\n"


def tools(rev=None) -> dict:
    names = ("trainctl.py", "trainctl.html", "pc_update.py")
    if rev:
        return {f"selfplay/tools/{n}": subprocess.run(["git", "-C", str(REPO), "show", f"{rev}:selfplay/tools/{n}"], capture_output=True, check=True).stdout for n in names}
    return {f"selfplay/tools/{n}": (HERE / n).read_bytes() for n in names}


class Computer:
    def __init__(self, base: Path, name: str, autocrlf=False):
        self.base, self.name = base / name, name
        self.repo = self.base / "tzgolk-in"
        self.phase, self.aky = self.repo / "mtg/phase.nosync", self.repo / "mtg/antikythera.nosync"
        self.runs = self.repo / "mtg/data.nosync/runs"
        self.port, self.server = free_port(), None
        self.base.mkdir(parents=True)
        (self.base / "gitconfig").write_text("[core]\n\tautocrlf = " + ("true" if autocrlf else "false") + "\n")
        self.fake = self.base / "bin"  # cargo
        self.fake.mkdir()
        (self.fake / "cargo").write_text(f"#!/bin/sh\necho \"$@\" >> '{self.base}/cargo.log'\nexit ${{CARGO_RC:-0}}\n")
        (self.fake / "cargo").chmod(0o755)
        self.env = {**BASE_ENV, **WHO, "TRAINCTL_CONFIG": str(self.base / "trainctl.json"), "GIT_CONFIG_GLOBAL": str(self.base / "gitconfig"),
                    "PATH": f"{self.fake}{os.pathsep}{os.environ['PATH']}", "PYTHONDONTWRITEBYTECODE": "1"}

    def config(self, *peers):
        (self.base / "trainctl.json").write_text(json.dumps({"name": self.name, "port": self.port, "runs": str(self.runs), "device": "cpu", "token": "t",
                                                             "threads": 1, "peers": {p.name: f"http://127.0.0.1:{p.port}" for p in peers}}))

    def ctl(self, *a, script="trainctl.py", **env):
        r = subprocess.run([sys.executable, str(self.repo / "selfplay/tools" / script), *map(str, a)], capture_output=True, text=True, cwd=self.repo,
                           env={**self.env, **env}, timeout=120)
        return r.returncode, r.stdout + r.stderr

    def serve(self):
        self.log = open(self.base / "serve.log", "a")
        self.server = subprocess.Popen([sys.executable, str(self.repo / "selfplay/tools/trainctl.py"), "serve", "--no-mirror", "--no-analyze"], cwd=self.repo,
                                       env=self.env, stdout=self.log, stderr=subprocess.STDOUT)
        for _ in range(100):
            with contextlib.suppress(OSError):
                socket.create_connection(("127.0.0.1", self.port), timeout=1).close()
                return
            time.sleep(0.1)
        raise AssertionError((self.base / "serve.log").read_text())

    def stop(self):
        if self.server:
            self.server.terminate()  # our own child
            self.server.wait(10)
            self.server = None
            self.log.close()

    def status(self):
        return trainctl.call(f"http://127.0.0.1:{self.port}", "status", {}, "t")

    def head(self, p):
        return git(p, "rev-parse", "HEAD")

    def program(self, name):
        p = self.repo / "mtg/target.nosync/release" / name
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(f"{name} of {self.name}")

    def run(self, name, cfg, **files):
        rd = self.runs / name
        rd.mkdir(parents=True)
        (rd / "config.json").write_text(json.dumps(cfg))
        (rd / "OWNER").write_text(self.name)
        for f, text in files.items():
            (rd / f).write_text(text)
        return rd


@unittest.skipIf(os.name == "nt", "the stand-ins are shell scripts")
class Two(unittest.TestCase):
    first_tools = None  # commit whose tools both computers start with; None: the ones being tested

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="trainctl-test-")).resolve()
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)
        self.mac, self.pc = Computer(self.tmp, "mac"), Computer(self.tmp, "pc", autocrlf=True)
        self.addCleanup(self.mac.stop)
        self.addCleanup(self.pc.stop)
        m, p = self.mac, self.pc
        m.config(p)
        p.config(m)
        m.repo.mkdir()
        git(m.repo, "init", "-qb", "main")
        commit(m.repo, {**tools(self.first_tools), **self.cargo(), "selfplay/train/ppo.py": TRAINER, ".gitignore": "*.nosync\n", "notes.txt": "one\n"})
        m.phase.mkdir()
        git(m.phase, "init", "-qb", "tzgolk/base")
        commit(m.phase, {"crates/engine/lib.rs": "1\n"})
        up = self.tmp / "upstream"
        up.mkdir()
        git(up, "init", "-qb", "main")
        for i in range(3):
            commit(up, {f"cards/{i}.card": f"card {i}\nline\n", LONG: f"{i}\n", "cards/a/andúril.card": "x\ny\n", "crates/core/Cargo.toml": f"# {i}\n"})
        self.up = up
        git(self.tmp, "clone", "-q", "--depth", "1", f"file://{up}", str(m.aky))
        git(m.aky, "checkout", "-qb", "tzgolk/base")
        commit(m.aky, {"crates/core/ours.rs": "our patch\n"})
        # As the real one: cloned by hand from the internet, then synced.
        git(self.tmp, "clone", "-q", str(m.repo), str(p.repo), env={"GIT_CONFIG_GLOBAL": str(p.base / "gitconfig")})
        git(self.tmp, "clone", "-q", str(m.phase), str(p.phase))
        m.serve()

    def cargo(self):
        return CARGO

    def same(self, *names):
        for n in names or ("repo", "phase", "aky"):
            self.assertEqual(self.mac.head(getattr(self.mac, n)), self.pc.head(getattr(self.pc, n)), n)
            self.assertEqual(git(getattr(self.pc, n), "status", "--porcelain", "-uno", env=self.pc.env), "", n)

    def sync(self, rc, *said):
        got, text = self.pc.ctl("sync-code", "mac")
        self.assertEqual(got, rc, text)
        for s in said:
            self.assertIn(s, text)
        return text


class SyncCode(Two):
    def test_missing_checkout_is_set_up(self):
        self.assertEqual(self.mac.status()["code"]["antikythera"]["shallow"], [git(self.up, "rev-parse", "HEAD")])
        t = self.sync(0, "main: up to date", "phase: up to date", "antikythera: set up at", "-p mtg-room -p mtg-ai -p mtg-aky")
        self.assertNotIn("NOT", t)
        self.same()
        a = self.pc.aky
        self.assertEqual(git(a, "rev-parse", "--abbrev-ref", "HEAD"), "tzgolk/base")
        self.assertEqual((git(a, "config", "--local", "core.autocrlf"), git(a, "config", "--local", "core.longpaths")), ("false", "true"))
        self.assertEqual((a / "cards/2.card").read_bytes(), b"card 2\nline\n", "line endings were changed")
        self.assertTrue((a / LONG).exists() and (a / "cards/a/andúril.card").exists())
        git(a, "fsck", "--strict")
        self.assertEqual(git(a, "log", "--format=%s").count("\n"), 1, "two commits: theirs without its parents, and ours")
        self.assertFalse(trainctl.setting_up(a).exists())
        self.sync(0, "antikythera: up to date")

    def test_later_commits_come_as_small_bundles(self):
        self.sync(0)
        commit(self.mac.aky, {"cards/2.card": "card 2, fixed\n"})
        commit(self.mac.phase, {"crates/engine/lib.rs": "2\n"})
        commit(self.mac.repo, {"notes.txt": "two\n"})
        self.sync(0, "main: now at", "phase: now at", "antikythera: now at")
        self.same()

    def test_first_attempt_cut_off(self):
        a = self.pc.aky
        # Killed at each point of the first attempt; every one must end in the same checkout.
        def nothing_but_a_folder():
            a.mkdir()

        def half_an_init():  # git would answer for the repository around it
            (a / ".git").mkdir(parents=True)

        def init():
            a.mkdir()
            git(a, "init", "-q")

        def marked():
            init()
            trainctl.setting_up(a).write_text("999999999")

        def half_a_checkout():
            self.sync(0)
            git(a, "update-ref", "-d", "HEAD")
            (a / ".git/index").unlink()
            (a / ".git/index.lock").write_text("")
            (a / "cards/2.card").write_text("hal")
            (a / LONG).unlink()
            trainctl.setting_up(a).write_text("not a number")

        def commit_without_its_history():  # the objects arrived, the list of missing parents didn't
            marked()
            shutil.copytree(self.mac.aky / ".git/objects", a / ".git/objects", dirs_exist_ok=True)

        for case in (nothing_but_a_folder, half_an_init, init, marked, half_a_checkout, commit_without_its_history):
            with self.subTest(case.__name__):
                shutil.rmtree(a, ignore_errors=True)
                case()
                before = git(self.pc.repo, "rev-parse", "HEAD"), git(self.pc.repo, "branch", "-a")
                self.assertNotIn("antikythera", self.versions_of_pc())
                self.sync(0, "antikythera: set up at")
                self.same()
                git(a, "fsck", "--strict")
                self.assertEqual(before, (git(self.pc.repo, "rev-parse", "HEAD"), git(self.pc.repo, "branch", "-a")), "the repository around it was changed")

    def versions_of_pc(self):
        code = "import sys, json; sys.path.insert(0, 'selfplay/tools'); import trainctl; print(json.dumps(trainctl.code_versions()))"
        r = subprocess.run([sys.executable, "-c", code], cwd=self.pc.repo, env=self.pc.env, capture_output=True, text=True, check=True)
        return json.loads(r.stdout)

    def test_a_setup_in_progress_is_left_alone(self):
        a = self.pc.aky
        a.mkdir()
        git(a, "init", "-q")
        trainctl.setting_up(a).write_text(str(os.getpid()))  # alive
        self.sync(1, "antikythera: NOT UPDATED: another sync-code is setting it up")

    def test_nothing_of_the_users_is_touched(self):
        a = self.pc.aky
        a.mkdir()
        (a / "mine.txt").write_text("mine")
        self.sync(1, "antikythera: NOT UPDATED", "is no git checkout")
        self.assertEqual([x.name for x in a.iterdir()], ["mine.txt"])
        git(a, "init", "-q")
        self.sync(1, "files that sync-code didn't put there")
        self.assertEqual((a / "mine.txt").read_text(), "mine")

    def test_own_commits_and_edits_stay(self):
        self.sync(0)
        a, theirs = self.pc.aky, commit(self.mac.aky, {"cards/2.card": "from the mac\n"})
        (a / "cards/1.card").write_text("an edit\n")
        self.sync(1, "antikythera: NOT UPDATED: local changes")
        self.assertEqual((a / "cards/1.card").read_text(), "an edit\n")
        own = commit(a, {"cards/1.card": "a commit\n"})
        self.sync(1, "antikythera: NOT UPDATED: tzgolk/base has commits mac doesn't")
        self.assertEqual(self.pc.head(a), own)
        # Only ahead: the mac's commit is here already, there is nothing to fetch.
        git(a, "rebase", "-q", theirs)
        ahead = self.pc.head(a)
        self.sync(1, "has commits mac doesn't")
        self.assertEqual(self.pc.head(a), ahead)
        # A commit on no branch at all.
        git(a, "checkout", "-q", "--detach")
        git(a, "branch", "-D", "tzgolk/base")
        self.sync(1, "is on no branch")
        self.assertEqual(self.pc.head(a), ahead)

    def test_one_failure_does_not_stop_the_others(self):
        self.sync(0)
        commit(self.pc.phase, {"crates/engine/lib.rs": "own\n"})
        commit(self.mac.phase, {"crates/engine/lib.rs": "2\n"})
        commit(self.mac.aky, {"cards/2.card": "from the mac\n"})
        self.sync(1, "phase: NOT UPDATED", "antikythera: now at")
        self.same("repo", "aky")

    def test_the_mac_takes_over_a_newer_upstream(self):
        """Another commit without parents reaches the mac: the pc has to be told about that one too."""
        self.sync(0)
        for i in (5, 6, 7):
            commit(self.up, {"cards/new.card": f"{i}\n"})
        git(self.mac.aky, "fetch", "-q", "--depth", "1", "origin", "main")
        git(self.mac.aky, "merge", "-q", "--allow-unrelated-histories", "-X", "theirs", "-m", "newer upstream", "FETCH_HEAD")
        self.assertEqual(len(self.mac.status()["code"]["antikythera"]["shallow"]), 2)
        self.sync(0, "antikythera: now at")
        self.same()
        git(self.pc.aky, "fsck", "--strict")

    def test_a_clone_made_by_hand(self):
        env = {"GIT_CONFIG_GLOBAL": str(self.pc.base / "gitconfig")}
        git(self.tmp, "clone", "-q", "--depth", "1", f"file://{self.up}", str(self.pc.aky), env=env)
        self.assertIn(b"\r\n", (self.pc.aky / "cards/2.card").read_bytes())
        for _ in range(2):  # it must not pass at the second try
            self.sync(1, "antikythera: NOT UPDATED: its files have Windows line endings")
        git(self.pc.aky, "config", "core.autocrlf", "false")  # what the message says
        git(self.pc.aky, "rm", "-rq", "--cached", ".")
        git(self.pc.aky, "reset", "-q", "--hard")
        self.sync(0, "antikythera: now at")
        self.same()
        self.assertEqual((self.pc.aky / "cards/2.card").read_bytes(), b"card 2\nline\n")

    def test_the_peer_lacks_a_checkout(self):
        self.mac.stop()
        self.mac.aky.rename(self.tmp / "away")
        self.mac.serve()
        self.sync(1, "antikythera: NOT UPDATED: mac doesn't report it", "needs a restart")

    def test_both_ways(self):
        self.sync(0)
        self.pc.serve()
        commit(self.pc.aky, {"cards/2.card": "from the pc\n"})
        rc, text = self.mac.ctl("sync-code", "pc")
        self.assertEqual(rc, 0, text)
        self.assertIn("antikythera: now at", text)
        self.same()


class FromTheOldTools(Two):
    """The real order: the pc's tools don't know Antikythera yet, and the crate comes later than the tools."""
    first_tools = OLD_TOOLS

    def cargo(self):
        return {**CARGO, **CARGO_BEFORE}

    def test_roll_out(self):
        m, p = self.mac, self.pc
        self.assertNotIn("antikythera", m.status()["code"])
        commit(m.repo, tools(), "new tools")
        # The mac's server is still the old one: nothing about Antikythera, and nothing breaks.
        self.sync(0, "main: now at")
        self.sync(0, "antikythera: mac doesn't report it", "Our programs don't need it yet", "-p mtg-room -p mtg-ai")
        m.stop()
        m.serve()
        self.sync(0, "antikythera: set up at")
        commit(m.repo, CARGO, "the crate")
        self.sync(0, "main: now at", "-p mtg-aky")
        self.same()

    def test_the_old_tools_need_two_calls(self):
        m = self.mac
        commit(m.repo, {**tools(), **CARGO})
        m.stop()
        m.serve()
        self.assertNotIn("antikythera", self.sync(0, "main: now at"))
        self.sync(0, "antikythera: set up at")
        self.same()


class NewTools(Two):
    def test_new_tools_take_over_in_the_same_call(self):
        self.pc.serve()
        self.assertFalse(self.pc.status()["stale"])
        t = tools()
        commit(self.mac.repo, {**t, "selfplay/tools/trainctl.py": t["selfplay/tools/trainctl.py"] + b"# newer\n"})
        text = self.sync(0, "trainctl.py itself has changed", "antikythera: set up at")
        self.assertEqual(text.count("rebuild:"), 1)
        self.assertTrue(self.pc.status()["stale"])
        self.assertIn("its server runs older code", self.pc.ctl("status")[1])


class PcUpdate(Two):
    def update(self, rc, *a, **env):
        rd = self.pc.runs / "pc-update"
        if not rd.exists():
            self.assertEqual(self.pc.ctl("setup", script="pc_update.py")[0], 0)
        got, text = self.pc.ctl("run", "--job", rd, *a, script="pc_update.py", **env)
        st = json.loads((rd / "status.json").read_text())
        self.assertEqual((got, st["rc"]), (rc, rc), text)
        return st

    def built(self):
        p = self.pc.base / "cargo.log"
        return p.read_text().splitlines() if p.exists() else []

    def test_everything(self):
        st = self.update(0)
        self.assertEqual(st["iter"], 2)
        for x in ("up to date at", "and built", "phase", "antikythera"):
            self.assertIn(x, st["note"])
        self.assertEqual(self.built(), ["build --release -p mtg-room -p mtg-ai -p mtg-aky"])
        self.same()

    def test_new_version_of_itself(self):
        t = tools()
        commit(self.mac.repo, {**t, "selfplay/tools/pc_update.py": t["selfplay/tools/pc_update.py"].replace(b"and {done}", b"and {done} by the new one")})
        self.assertIn("by the new one", self.update(0)["note"])
        self.assertEqual(len(self.built()), 1)

    def test_builds_nothing_when_a_checkout_was_left(self):
        self.pc.aky.mkdir()
        (self.pc.aky / "mine.txt").write_text("mine")
        st = self.update(3)
        self.assertIn("antikythera: NOT UPDATED", st["note"])
        self.assertEqual(self.built(), [])

    def test_engine_folder_that_is_not_shared(self):
        """mtg/Cargo.toml may name a working copy that only the mac has."""
        commit(self.mac.repo, {"mtg/Cargo.toml": CARGO["mtg/Cargo.toml"].replace('"antikythera.nosync/crates', '"antikythera-layer.nosync/crates')})
        self.assertIn("builds from antikythera-layer.nosync, which isn't on this computer", self.update(3)["note"])
        self.assertEqual(self.built(), [])

    def test_failed_build_and_mac_away(self):
        self.assertIn("failed while building", self.update(101, CARGO_RC="101")["note"])
        self.mac.stop()
        self.assertIn("nothing built", self.update(3)["note"])


class Runs(Two):
    def setUp(self):
        super().setUp()
        self.pc.serve()
        self.assertEqual(self.pc.ctl("sync-code", "mac")[0], 0)

    def switch(self, name):
        """How a switch ended. Through the server, as the command does, but without its waits of 3 s."""
        err, job = self.mac.runs / name / "trainctl.err", {}
        err.unlink(missing_ok=True)
        trainctl.call(f"http://127.0.0.1:{self.mac.port}", "switch", {"run": name, "to": "pc"}, "t")
        for _ in range(200):
            if err.exists():
                return {"state": "failed", "msg": err.read_text()}
            job = next(r for r in self.mac.status()["runs"] if r["run"] == name)["job"] or {}
            if job.get("state") == "done":
                return job
            time.sleep(0.1)
        self.fail(f"the switch never ended: {job}")

    def owners(self, name):
        return [(c.runs / name / "OWNER").read_text() if (c.runs / name / "OWNER").exists() else None for c in (self.mac, self.pc)]

    def test_a_run_moves_with_its_program(self):
        for c in (self.mac, self.pc):
            c.program("aky-play")
            c.program("mtg-play")
        self.mac.run("r", {"kind": "ppo", "bin": "/x/bin/aky-play", "iters": 5})
        self.assertEqual(self.mac.status()["runs"][0]["engine"], "antikythera")
        job = self.switch("r")
        self.assertEqual(job["state"], "done", job)
        self.assertEqual(self.owners("r"), ["pc", "pc"])
        for _ in range(50):
            if (self.pc.runs / "r/started-with").exists():
                break
            time.sleep(0.1)
        self.assertEqual((self.pc.runs / "r/started-with").read_text(), str(self.pc.repo / "mtg/target.nosync/release/aky-play"))

    def test_a_program_that_is_not_built_there(self):
        self.pc.program("mtg-play")
        self.mac.run("r", {"kind": "ppo", "bin": "C:\\x\\bin\\aky-play.exe", "iters": 5})
        q = self.mac.run("q", {"kind": "job", "cmd": ["{py}", "-c", "pass"]})
        (q / "queue/cpu").mkdir(parents=True)
        (q / "queue/cpu/001-a.json").write_text(json.dumps({"name": "a", "cmd": ["{bin:mtg-play}", "arena"]}))
        (q / "queue/cpu/002-b.json").write_text(json.dumps({"name": "b", "cmd": ["{bin:aky-play}", "arena"]}))
        for n in ("r", "q"):
            job = self.switch(n)
            self.assertEqual(job["state"], "failed")
            self.assertIn("no aky-play", job["msg"])
            self.assertEqual(self.owners(n), ["mac", "mac"], "both computers must still agree on the owner")
        (q / "queue/cpu/002-b.done").write_text("{}")  # done here: the pc won't need it
        self.assertEqual(self.switch("q")["state"], "done")

    def test_other_commits_and_missing_checkouts_are_refused(self):
        self.mac.run("q", {"kind": "job", "cmd": ["{py}", "-c", "pass"]})
        commit(self.mac.aky, {"cards/2.card": "newer\n"})
        self.assertIn("other commits (antikythera)", self.switch("q")["msg"])
        self.assertEqual(self.pc.ctl("sync-code", "mac")[0], 0)
        self.pc.aky.rename(self.tmp / "away")
        m = self.switch("q")["msg"]
        self.assertIn("pc doesn't report antikythera at all", m)
        self.assertIn("antikythera@none", self.mac.ctl("status")[1])
        (self.tmp / "away").rename(self.pc.aky)
        self.mac.aky.rename(self.tmp / "away")
        self.assertIn("mac doesn't report antikythera at all", self.switch("q")["msg"])


class Small(unittest.TestCase):
    def test_programs(self):
        for path, name, layer, engine in (("/a/bin/mtg-play", "mtg-play", "play", "phase"), ("C:\\src\\r\\bin\\aky-play.exe", "aky-play", "play", "antikythera"),
                                          ("/a/mtg-draft", "mtg-draft", "draft", "phase"), ("/a/wingspan", "wingspan", None, None), ("", "", None, None),
                                          ("/a/my-play", "my-play", None, None)):
            got = trainctl.program({"bin": path})
            self.assertEqual((got, trainctl.layer_of(got), trainctl.ENGINES.get(got)), (name, layer, engine))
        self.assertEqual(trainctl.program({}), "")

    def test_the_dashboard_knows_the_same_programs(self):
        node = shutil.which("node")
        if not node:
            self.skipTest("no node")
        page = (HERE / "trainctl.html").read_text(encoding="utf-8")
        lines = [l for l in page.splitlines() if l.startswith(("const layerOf", "const engineOf", "const capShare"))]
        self.assertEqual(len(lines), 3)
        names = [*trainctl.ENGINES, *(n + ".exe" for n in trainctl.ENGINES), "wingspan", "", "my-aky-play", "aky-draft"]
        js = "\n".join(lines) + f"\nconsole.log(JSON.stringify([{json.dumps(names)}.map(n => [layerOf(n) ?? null, engineOf(n).toLowerCase() || null]), capShare({{game_over: 0.5, time_cap: 0.25, step_cap: 0.125}})]))"
        got, cap = json.loads(subprocess.run([node, "-e", js], capture_output=True, text=True, check=True).stdout)
        strip = lambda n: n.removesuffix(".exe")
        self.assertEqual(got, [[trainctl.layer_of(strip(n)), trainctl.ENGINES.get(strip(n))] for n in names])
        self.assertEqual(cap, 0.375)
        script = page.split("<script>")[-1].split("</script>")[0]
        r = subprocess.run([node, "--check", "-"], input=script, capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)

    def test_a_foreign_card_folder_is_refused(self):
        os.environ["MTG_CARDS_DIR"] = "/somewhere"
        self.addCleanup(os.environ.pop, "MTG_CARDS_DIR")
        with self.assertRaises(SystemExit):
            trainctl.run_env()

    def test_this_repository_builds_all_its_crates(self):
        cmd = trainctl.build_command()
        for name in ("mtg-room", "mtg-ai"):
            self.assertIn(name, cmd)


if __name__ == "__main__":
    unittest.main()
