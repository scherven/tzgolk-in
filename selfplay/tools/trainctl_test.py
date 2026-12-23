#!/usr/bin/env python3
"""Tests of trainctl.py and pc_update.py: two computers played on this one, each with its own folder, repositories,
settings and port. Nothing here touches the real server, its runs or its checkouts.

    python3.12 selfplay/tools/trainctl_test.py [-v] [TestName]      # about a minute

"mac" has all three checkouts, Antikythera as a shallow clone like the real one, in the folder that the real mtg/Cargo.toml
names (beside another one, if that is our working copy). "pc" starts without Antikythera and with Git for Windows' line-ending
setting. cargo, the programs and the trainer are small stand-ins; the programs answer `built` as the real ones do, and the
trainer uses the real train/program.py.
"""
import contextlib
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import textwrap
import time
import tomllib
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


def cargo_toml(engine: str) -> str:
    """mtg/Cargo.toml with Antikythera in this folder; like the real one, it names the other folders too."""
    return ('[workspace]\nmembers = ["room", "ai", "aky"]\nexclude = ["phase.nosync", "antikythera.nosync", "antikythera-layer.nosync"]\n\n[workspace.dependencies]\n'
            f'engine = {{ path = "phase.nosync/crates/engine" }}\nantikythera-core = {{ path = "{engine}/crates/core" }}\nserde = {{ version = "1" }}\n')


# The folder our programs are really built from now: antikythera-layer.nosync until that branch is merged.
ENGINE = tomllib.loads((REPO / "mtg/Cargo.toml").read_text(encoding="utf-8"))["workspace"]["dependencies"]["antikythera-core"]["path"].split("/")[0]
CARGO = {
    "mtg/Cargo.toml": cargo_toml(ENGINE),
    "mtg/room/Cargo.toml": '[package]\nname = "mtg-room"\n', "mtg/ai/Cargo.toml": '[package]\nname = "mtg-ai"\n', "mtg/aky/Cargo.toml": '[package]\nname = "mtg-aky"\n'}
CARGO_BEFORE = {"mtg/Cargo.toml": CARGO["mtg/Cargo.toml"].replace(', "aky"', "").replace(f'antikythera-core = {{ path = "{ENGINE}/crates/core" }}\n', "")}
# Pins its program and writes it down as ppo.py does, then "trains" until it is told to stop.
TRAINER = textwrap.dedent("""
    import json, os, sys, time
    from pathlib import Path
    from program import check_program, take_program
    arg = lambda k: sys.argv[sys.argv.index(k) + 1]
    run = Path(arg("--run"))
    prog, pinned, spec = check_program(run, Path(arg("--bin")), "--repin" in sys.argv)
    (run / "ppo.pid").write_text(str(os.getpid()))
    def say(m):
        with open(run / "ppo.log", "a", encoding="utf-8") as f:
            f.write(m + "\\n")
    take_program(run, prog, pinned, spec, say)
    with open(run / "plays", "a") as f:
        f.write(json.dumps(spec["who"]) + "\\n")
    for i in range(400):
        (run / "status.json").write_text(json.dumps({"iter": 3}))
        if (run / "STOP").exists():
            break
        time.sleep(0.05)
    """)
# What cargo leaves behind: the programs, each with the state of the code it was "built" from.
BUILD = textwrap.dedent("""
    import json, os, sys
    from pathlib import Path
    sys.path.insert(0, "selfplay/tools")
    import trainctl
    def build(name, who, out="release"):
        parts = {"phase": ["crates", "Cargo.toml"], "main": ["mtg/Cargo.toml", "mtg/room", "mtg/ai"]}
        if name == "aky-play":
            parts = {"antikythera": ["crates", "cards", "Cargo.toml"], **parts, "main": parts["main"] + ["mtg/aky"]}
        at = trainctl.repos()
        src = {k: {"folder": "." if k == "main" else "mtg/" + at[k].name, "paths": v, "branch": "x", **trainctl.code_state(at[k], v)} for k, v in parts.items()}
        spec = {"game": "mtg", "rules_version": 1001 if name == "aky-play" else 1, "encoder_version": 1, "d_obs": 1, "d_hidden": 1, "n_actions": 1, "max_players": 2, "who": who, "sources": src}
        p = Path("mtg/target.nosync") / out / name
        p.parent.mkdir(parents=True, exist_ok=True)
        text = "#!/bin/sh\\ncase $1 in built) cat <<'E'\\n" + json.dumps(src) + "\\nE\\n;; spec) cat <<'E'\\n" + json.dumps(spec) + "\\nE\\n;; *) exit 9;; esac\\n"
        p.with_suffix(".new").write_text(text)
        p.with_suffix(".new").chmod(0o755)
        os.replace(p.with_suffix(".new"), p)
    if __name__ == "__main__":
        have = "antikythera" in trainctl.repos()
        for n in trainctl.ENGINES:
            if have or n != "aky-play":
                build(n, os.environ.get("WHO", "cargo"))
    """)


def tools(rev=None) -> dict:
    names = ("trainctl.py", "trainctl.html", "pc_update.py")
    if rev:
        return {f"selfplay/tools/{n}": subprocess.run(["git", "-C", str(REPO), "show", f"{rev}:selfplay/tools/{n}"], capture_output=True, check=True).stdout for n in names}
    return {**{f"selfplay/tools/{n}": (HERE / n).read_bytes() for n in names}, "selfplay/train/program.py": (HERE.parent / "train/program.py").read_bytes()}


class Computer:
    def __init__(self, base: Path, name: str, autocrlf=False):
        self.base, self.name = base / name, name
        self.repo = self.base / "tzgolk-in"
        self.phase, self.aky = self.repo / "mtg/phase.nosync", self.repo / "mtg" / ENGINE
        self.runs = self.repo / "mtg/data.nosync/runs"
        self.port, self.server = free_port(), None
        self.base.mkdir(parents=True)
        (self.base / "gitconfig").write_text("[core]\n\tautocrlf = " + ("true" if autocrlf else "false") + "\n")
        self.fake = self.base / "bin"  # cargo
        self.fake.mkdir()
        (self.base / "build.py").write_text(BUILD)
        (self.fake / "cargo").write_text(f"#!/bin/sh\necho \"$@\" >> '{self.base}/cargo.log'\n[ -n \"$CARGO_RC\" ] && exit $CARGO_RC\n[ -n \"$CARGO_IDLE\" ] && exit 0\ncd .. && PYTHONPATH= exec '{sys.executable}' '{self.base}/build.py'\n")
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

    def py(self, code):
        """Runs code with this computer's trainctl, settings and checkouts; what it prints, as JSON."""
        r = subprocess.run([sys.executable, "-c", f"import sys, json; sys.path[:0] = ['selfplay/tools', '{self.base}']; import trainctl\n{code}"],
                           cwd=self.repo, env=self.env, capture_output=True, text=True)
        if r.returncode:
            raise AssertionError(r.stderr)
        return json.loads(r.stdout or "null")

    def build(self, *names, who=None, out="release"):
        """Builds stand-ins of these programs from this computer's code. WHO tells builds of the same code apart."""
        self.py(f"import build\nfor n in {names!r}: build.build(n, {who or 'of ' + self.name!r}, {out!r})")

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
        commit(m.repo, {**tools(self.first_tools), **self.cargo(), "selfplay/train/ppo.py": TRAINER, ".gitignore": "*.nosync\n*.log\n", "notes.txt": "one\n"})
        m.phase.mkdir()
        git(m.phase, "init", "-qb", "tzgolk/base")
        commit(m.phase, {"crates/engine/lib.rs": "1\n"})
        up = self.tmp / "upstream"
        up.mkdir()
        git(up, "init", "-qb", "main")
        for i in range(3):
            commit(up, {f"cards/{i}.card": f"card {i}\nline\n", LONG: f"{i}\n", "cards/a/andúril.card": "x\ny\n", "crates/core/Cargo.toml": f"# {i}\n"})
        self.up = up
        base = m.repo / "mtg/antikythera.nosync"
        git(self.tmp, "clone", "-q", "--depth", "1", f"file://{up}", str(base))
        git(base, "checkout", "-qb", "tzgolk/base")
        self.branch = "tzgolk/base"
        if base != m.aky:  # our working copy is a worktree of it, on a branch of its own
            commit(base, {"crates/core/rules.rs": "a rules fix\n"})
            self.branch = "tzgolk/layer"
            git(base, "worktree", "add", "-q", "-b", self.branch, str(m.aky))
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
        self.assertEqual(git(a, "rev-parse", "--abbrev-ref", "HEAD"), self.branch)
        self.assertEqual((git(a, "config", "--local", "core.autocrlf"), git(a, "config", "--local", "core.longpaths")), ("false", "true"))
        self.assertEqual((a / "cards/2.card").read_bytes(), b"card 2\nline\n", "line endings were changed")
        self.assertTrue((a / LONG).exists() and (a / "cards/a/andúril.card").exists())
        git(a, "fsck", "--strict")
        self.assertEqual(git(a, "log", "--format=%H"), git(self.mac.aky, "log", "--format=%H"), "theirs without its parents, and ours")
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
            shutil.copytree(self.mac.aky / git(self.mac.aky, "rev-parse", "--git-common-dir") / "objects", a / ".git/objects", dirs_exist_ok=True)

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
        return self.pc.py("print(json.dumps(trainctl.code_versions()))")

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
        self.sync(1, f"antikythera: NOT UPDATED: {self.branch} has commits mac doesn't")
        self.assertEqual(self.pc.head(a), own)
        # Only ahead: the mac's commit is here already, there is nothing to fetch.
        git(a, "rebase", "-q", theirs)
        ahead = self.pc.head(a)
        self.sync(1, "has commits mac doesn't")
        self.assertEqual(self.pc.head(a), ahead)
        # A commit on no branch at all.
        git(a, "checkout", "-q", "--detach")
        git(a, "branch", "-D", self.branch)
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
        card = self.pc.aky / "cards/1.card"
        was = card.read_bytes()
        card.write_bytes(b"an edit\r\n")
        t = self.sync(1, "its files have Windows line endings", "edits that the cure would delete (cards/1.card)")
        self.assertNotIn("reset --hard", t)
        card.write_bytes(was)
        for _ in range(2):  # it must not pass at the second try
            self.sync(1, "antikythera: NOT UPDATED: its files have Windows line endings", "reset --hard")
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
        self.sync(1, "antikythera: NOT UPDATED: mac doesn't report it", ENGINE, "needs a restart")

    def test_status_and_sync_follow_the_engine_that_is_built(self):
        """The commit that counts is the one of the folder in mtg/Cargo.toml, whichever else lies beside it."""
        self.sync(0)
        self.assertEqual(self.mac.status()["code"]["antikythera"]["folder"], ENGINE)
        for folder in ("antikythera-layer.nosync", "antikythera.nosync"):  # as after a merge, or the other way round
            if folder == ENGINE:
                continue
            p = self.mac.repo / "mtg" / folder
            if not p.exists():
                git(self.mac.aky, "worktree", "add", "-q", "-b", "other", str(p))
            new = commit(p, {"crates/core/merged.rs": "the merge\n"})
            commit(self.mac.repo, {"mtg/Cargo.toml": cargo_toml(folder)})
            self.assertEqual(self.mac.status()["code"]["antikythera"]["head"], new)
            self.sync(0, "main: now at", f"antikythera: set up at {new[:10]}")
            self.assertEqual(self.pc.head(self.pc.repo / "mtg" / folder), new)

    def test_edits_at_the_same_commit(self):
        self.sync(0)
        (self.mac.aky / "cards/2.card").write_text("an edit on the mac\n")
        self.sync(0, "antikythera: up to date", "NOT IN IT: mac has edits there that it hasn't committed (cards/2.card)")
        (self.pc.aky / "cards/1.card").write_text("an edit\n")
        self.sync(1, "antikythera: NOT UPDATED: local changes (cards/1.card)")
        git(self.pc.aky, "checkout", "--", "cards/1.card")
        (self.pc.aky / "cards/mine.card").write_text("a new card is compiled in too\n")
        self.sync(1, "antikythera: NOT UPDATED: local changes (cards/mine.card)")
        self.assertIn("antikythera isn't as committed: cards/mine.card", self.pc_status())

    def pc_status(self):
        self.pc.serve()
        return self.pc.ctl("status")[1]

    def test_a_rebase_under_way(self):
        self.sync(0)
        a = self.pc.aky
        commit(a, {"cards/1.card": "own\n"})
        commit(self.mac.aky, {"cards/1.card": "mac's\n"})
        git(a, "fetch", "-q", str(self.mac.aky), "HEAD")
        subprocess.run(["git", "-C", str(a), "rebase", "FETCH_HEAD"], capture_output=True, env=self.pc.env)
        self.sync(1, "antikythera: NOT UPDATED: a rebase is under way")
        self.assertIn("a rebase is under way", self.versions_of_pc()["antikythera"]["edits"])

    def test_an_ignored_file_of_the_users(self):
        (self.pc.repo / "keep.log").write_text("the user's own results\n")
        (self.mac.repo / "keep.log").write_text("mac's\n")
        git(self.mac.repo, "add", "-f", "keep.log")
        git(self.mac.repo, "commit", "-qm", "a log")
        before = self.pc.head(self.pc.repo)
        self.sync(1, "main: NOT UPDATED", "keep.log")
        self.assertEqual((self.pc.repo / "keep.log").read_text(), "the user's own results\n")
        self.assertEqual(self.pc.head(self.pc.repo), before)

    def test_work_after_a_setup_that_left_its_marker(self):
        self.sync(0)
        a, card = self.pc.aky, self.pc.aky / "cards/1.card"
        trainctl.setting_up(a).write_text("999999999")
        card.write_text("an edit\n")
        self.sync(1, "antikythera: NOT UPDATED: local changes")
        self.assertEqual(card.read_text(), "an edit\n")
        trainctl.setting_up(a).write_text("999999999")
        own = commit(a, {"cards/1.card": "a commit\n"})
        self.sync(1, "has commits mac doesn't")
        self.assertEqual(self.pc.head(a), own)
        self.assertIn(self.branch, git(a, "branch", "--contains", own))
        self.assertFalse(trainctl.setting_up(a).exists())

    def test_moved_off_another_branch(self):
        self.sync(0)
        git(self.pc.aky, "checkout", "-qb", "work")
        self.sync(0, "on work")
        own = commit(self.pc.aky, {"cards/1.card": "own\n"})
        commit(self.mac.aky, {"cards/2.card": "newer\n"})
        self.sync(0, "it was on work, which is still there")
        self.assertEqual(git(self.pc.aky, "rev-parse", "work"), own)

    def test_names_that_windows_cant_print(self):
        self.sync(0)
        commit(self.mac.aky, {"cards/Łódź.card": "x\n"})
        commit(self.mac.phase, {"crates/engine/lib.rs": "2\n"})
        (self.pc.aky / "cards/Łódź.card").write_text("mine\n")
        rc, text = self.pc.ctl("sync-code", "mac", PYTHONIOENCODING="cp1252")
        self.assertEqual(rc, 1, text)
        self.assertIn("antikythera: NOT UPDATED: local changes: new files (cards/Łódź.card)", text)
        self.same("phase")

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
        t = self.sync(0, "phase: up to date", "-p mtg-room -p mtg-ai")
        self.assertNotIn("antikythera", t, "nothing is built from it yet")
        commit(m.repo, CARGO, "the crate")
        self.sync(1, "main: now at", "antikythera: NOT UPDATED: mac doesn't report it")
        m.stop()
        m.serve()
        self.sync(0, "antikythera: set up at", "-p mtg-aky")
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
        self.assertEqual(self.pc.py("print(json.dumps([trainctl.behind(trainctl.current_build(n)) for n in trainctl.ENGINES]))"), [""] * 4)

    def test_a_build_that_changes_nothing_is_not_built(self):
        self.assertEqual(self.pc.ctl("sync-code", "mac")[0], 0)
        self.pc.build(*trainctl.ENGINES)
        commit(self.mac.aky, {"cards/2.card": "newer\n"})
        st = self.update(4, CARGO_IDLE="1")
        self.assertIn("its programs aren't from this code. aky-play: antikythera was", st["note"])

    def test_edits_of_the_peer_are_named(self):
        (self.mac.aky / "cards/2.card").write_text("not committed\n")
        self.assertIn("mac has edits there that it hasn't committed (cards/2.card)", self.update(0)["note"])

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
        """mtg/Cargo.toml may name a checkout that the tools don't know."""
        commit(self.mac.repo, {"mtg/Cargo.toml": CARGO["mtg/Cargo.toml"] + 'other = { path = "other.nosync/crates/x" }\n'})
        self.assertIn("builds from other.nosync, a checkout that trainctl.py doesn't keep in step", self.update(3)["note"])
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

    def ask(self, c, action, **a):
        return trainctl.call(f"http://127.0.0.1:{c.port}", action, a, "t")["ok"]

    def until(self, what, f):
        for _ in range(200):
            if x := f():
                return x
            time.sleep(0.05)
        self.fail(f"never happened: {what}")

    def plays(self, c, n=1, name="r"):
        """The programs a run has played with on this computer, once there are N."""
        p = c.runs / name / "plays"
        lines = self.until(f"{name} starts", lambda: p.exists() and len(x := p.read_text().splitlines()) >= n and x)
        return [json.loads(l) for l in lines]

    def end(self, c, name="r"):
        self.ask(c, "stop", run=name)
        self.until(f"{name} stops", lambda: not next(r for r in c.status()["runs"] if r["run"] == name)["running"])

    def owners(self, name):
        return [(c.runs / name / "OWNER").read_text() if (c.runs / name / "OWNER").exists() else None for c in (self.mac, self.pc)]

    def test_a_run_moves_with_its_program(self):
        for c in (self.mac, self.pc):
            c.build("aky-play", "mtg-play")
        self.mac.run("r", {"kind": "ppo", "bin": "/x/bin/aky-play", "iters": 5})
        self.assertEqual(self.mac.status()["runs"][0]["engine"], "antikythera")
        job = self.switch("r")
        self.assertEqual(job["state"], "done", job)
        self.assertEqual(self.owners("r"), ["pc", "pc"])
        self.assertEqual(self.plays(self.pc), ["of pc"])
        self.assertTrue((self.pc.runs / "r/bin/aky-play").exists())
        self.end(self.pc)

    def test_a_program_that_is_not_built_there(self):
        self.pc.build("mtg-play")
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

    # ---- one test for each fault an outside check of 2026-12-22 found

    def test_a_folder_the_tools_dont_know_is_said(self):
        self.mac.run("q", {"kind": "job", "cmd": ["{py}", "-c", "pass"]})
        (self.mac.repo / "mtg/Cargo.toml").write_text(CARGO["mtg/Cargo.toml"] + 'other = { path = "other.nosync/crates/x" }\n')
        self.assertIn("other.nosync", self.mac.status()["code_error"])
        self.assertIn("ENGINES UNKNOWN", self.mac.ctl("status")[1])
        self.assertIn("mac doesn't report", self.switch("q")["msg"])

    def test_old_program_after_a_failed_build(self):
        for c in (self.mac, self.pc):
            c.build("aky-play")
        commit(self.mac.aky, {"crates/core/ours.rs": "a new rule\n"})
        self.mac.build("aky-play")
        self.pc.ctl("setup", script="pc_update.py")
        self.assertEqual(self.pc.ctl("run", "--job", self.pc.runs / "pc-update", script="pc_update.py", CARGO_RC="101")[0], 101)
        self.mac.run("r", {"kind": "ppo", "bin": "/x/bin/aky-play", "iters": 5})
        m = self.switch("r")["msg"]
        self.assertIn("aky-play is not built from the code in the checkouts here", m)
        self.assertIn("antikythera was ", m)
        self.assertEqual(self.owners("r"), ["mac", "mac"])
        self.assertFalse((self.pc.runs / "r/plays").exists())

    def test_a_trial_build_is_not_picked(self):
        self.mac.build("aky-play", who="right")
        (self.mac.aky / "cards/2.card").write_text("a trial\n")
        self.mac.build("aky-play", who="trial", out="iter")
        git(self.mac.aky, "checkout", "--", "cards/2.card")
        self.mac.run("r", {"kind": "ppo", "bin": "/x/bin/aky-play", "iters": 5})
        self.ask(self.mac, "start", run="r")
        self.assertEqual(self.plays(self.mac), ["right"])
        self.end(self.mac)
        (self.mac.repo / "mtg/target.nosync/release/aky-play").unlink()
        self.mac.run("s", {"kind": "ppo", "bin": "/x/bin/aky-play", "iters": 5})
        with self.assertRaises(RuntimeError) as e:
            self.ask(self.mac, "start", run="s")
        self.assertIn("with edits to cards/2.card", str(e.exception))

    def test_a_failed_switch_keeps_the_program(self):
        rd = self.mac.run("r", {"kind": "ppo", "bin": "/x/bin/aky-play", "iters": 5})
        self.mac.build("aky-play", who="first")
        self.ask(self.mac, "start", run="r")
        self.plays(self.mac)
        commit(self.mac.aky, {"crates/core/ours.rs": "a new rule\n"})
        self.assertEqual(self.pc.ctl("sync-code", "mac")[0], 0)
        self.mac.build("aky-play", who="somebody's")
        m = self.switch("r")["msg"]  # it isn't built on the pc
        self.assertIn("no aky-play", m)
        self.assertIn("It goes on here: started", m)
        self.assertIn(m, self.mac.status()["jobs"]["r"]["msg"])
        self.assertEqual(self.plays(self.mac, 2), ["first", "first"])
        self.end(self.mac)
        # An ordinary start keeps it too, and says that there is another.
        said = self.ask(self.mac, "start", run="r")
        self.assertIn("it keeps its own aky-play", said)
        self.assertEqual(self.plays(self.mac, 3)[-1], "first")
        self.end(self.mac)
        self.assertNotIn("changes", json.loads((rd / "config.json").read_text()))
        # Only when asked, and then it is written down.
        self.assertEqual(self.mac.ctl("start", "r", "--rebuilt")[0], 0)
        self.assertEqual(self.plays(self.mac, 4)[-1], "somebody's")
        self.end(self.mac)
        ch = json.loads((rd / "config.json").read_text())["changes"]
        self.assertEqual((len(ch), ch[0]["iter"]), (1, 3))
        self.assertNotEqual(*(ch[0]["program"][k]["sources"]["antikythera"]["commit"] for k in ("from", "to")))
        self.assertEqual((rd / "ppo.log").read_text().count("THE PROGRAM CHANGED at iteration 3"), 1)
        self.assertEqual([p.name for p in (rd / "bin").iterdir()], ["aky-play"])

    def test_a_switch_takes_the_same_program_or_writes_the_change(self):
        for c in (self.mac, self.pc):
            c.build("aky-play")
        self.mac.run("r", {"kind": "ppo", "bin": "/x/bin/aky-play", "iters": 5})
        self.ask(self.mac, "start", run="r")
        self.plays(self.mac)
        job = self.switch("r")
        self.assertEqual(job["state"], "done")
        self.plays(self.pc)
        self.end(self.pc)
        rd = self.pc.runs / "r"
        self.assertNotIn("changes", json.loads((rd / "config.json").read_text()), "the same code on both computers is no change")
        # Newer code everywhere: the run on the pc keeps its build, the mac no longer has it.
        commit(self.mac.aky, {"crates/core/ours.rs": "a new rule\n"})
        self.assertEqual(self.pc.ctl("sync-code", "mac")[0], 0)
        for c in (self.mac, self.pc):
            c.build("aky-play", who=f"new, {c.name}")
        shutil.rmtree(self.mac.runs / "r/bin")
        self.ask(self.pc, "switch", run="r", to="mac")
        self.assertEqual(self.plays(self.mac, 3)[-1], "new, mac")
        self.end(self.mac)
        self.until("the pc hears of it", lambda: "it goes on with the aky-play of" in self.pc.status()["jobs"]["r"]["msg"])
        self.assertEqual(len(json.loads((self.mac.runs / "r/config.json").read_text())["changes"]), 1)

    def test_edits_are_refused(self):
        for c in (self.mac, self.pc):
            c.build("aky-play")
        self.mac.run("r", {"kind": "ppo", "bin": "/x/bin/aky-play", "iters": 5})
        for c, f, text in ((self.mac, self.mac.aky / "crates/core/ours.rs", "uncommitted\n"), (self.pc, self.pc.aky / "cards/new.card", "a new file\n"),
                           (self.mac, self.mac.repo / "selfplay/train/ppo.py", TRAINER + "# edited\n")):
            old = f.read_bytes() if f.exists() else None
            f.write_text(text)
            m = self.switch("r")["msg"]
            self.assertIn(f"uncommitted edits on {c.name} in ", m)
            self.assertIn(f.name, m)
            f.unlink() if old is None else f.write_bytes(old)
        # Texts don't count, nor does Rust code of this repository: that reaches a run through its program only.
        (self.mac.repo / "mtg/README.md").write_text("x\n")
        (self.mac.repo / "mtg/aky/src").mkdir()
        (self.mac.repo / "mtg/aky/src/lib.rs").write_text("x\n")
        self.assertEqual(self.switch("r")["state"], "done")
        self.plays(self.pc)
        self.end(self.pc)

    def test_a_run_of_its_own_is_not_overwritten(self):
        for c in (self.mac, self.pc):
            c.build("aky-play")
        self.mac.run("r", {"kind": "ppo", "bin": "/x/bin/aky-play", "iters": 5})
        own = self.pc.run("r", {"kind": "ppo", "bin": "/x/bin/aky-play", "iters": 9}, **{"state.pt": "its own training"})
        self.assertIn("pc has a run r of its own", self.switch("r")["msg"])
        self.assertEqual((own / "state.pt").read_text(), "its own training")
        self.assertEqual(self.owners("r"), ["mac", "pc"])

    def test_a_helper_plays_only_with_the_same_code(self):
        for c in (self.mac, self.pc):
            c.build("aky-play")
        self.mac.run("r", {"kind": "ppo", "bin": "/x/bin/aky-play", "iters": 5}, **{"env.json": "{}"})
        spec = json.loads(subprocess.run([str(self.mac.repo / "mtg/target.nosync/release/aky-play"), "spec"], capture_output=True, text=True, check=True).stdout)
        want = {k: spec[k] for k in ("game", "rules_version", "sources")}
        def help(want):
            with self.assertRaises(RuntimeError) as e:
                trainctl.call(f"http://127.0.0.1:{self.pc.port}", "collect", {"run": "r", "owner": "mac", "iter": 1, "bin": "aky-play", "args": [], "games": 1, "seed": 1, "spec": want}, "t")
            return str(e.exception)
        self.assertIn("collect failed on pc", help(want), "the same code: it plays (the stand-in can't)")
        self.assertIn("rules_version 1001 != 1", help({**want, "rules_version": 1}))
        self.assertIn("doesn't say what it was built from", help({"game": "mtg", "rules_version": 1001}))
        commit(self.mac.aky, {"crates/core/ours.rs": "a new rule\n"})
        self.mac.build("aky-play")
        want["sources"] = self.mac.py("print(json.dumps(trainctl.built_from(trainctl.current_build('aky-play'))))")
        self.assertIn("no aky-play here is built from antikythera", help(want))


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

    def test_programs_say_what_they_are_built_from(self):
        """mtg/built_from.rs, which is compiled into the programs, and trainctl.code_state agree."""
        rustc = shutil.which("rustc")
        if not rustc:
            self.skipTest("no rustc")
        d = Path(tempfile.mkdtemp(prefix="built-from-")).resolve()
        self.addCleanup(shutil.rmtree, d, ignore_errors=True)
        (d / "main.rs").write_text(f'include!("{REPO}/mtg/built_from.rs");\nfn main() {{ let a: Vec<String> = std::env::args().collect(); '
                                   'println!("{}", built_from(Path::new(&a[1]), &[Part { key: "x", folder: a[2].clone(), paths: vec!["crates", "cards", "Cargo.toml", "not-there"] }])); }\n')
        subprocess.run([rustc, "--edition", "2021", "-o", str(d / "say"), str(d / "main.rs")], check=True, capture_output=True, cwd=REPO / "mtg")
        r = d / "repo"
        r.mkdir()
        git(r, "init", "-qb", "main")
        said = lambda folder=".": json.loads(subprocess.run([str(d / "say"), str(r), folder], capture_output=True, text=True, check=True).stdout)
        self.assertIn("unknown", said())
        first = commit(r, {"crates/a.rs": "a\n", "crates/b.rs": "b\n", "cards/x/andúril.card": "x\n", "cards/y z.card": "y\n", "Cargo.toml": "1\n", "crates/a.md": "text\n", "else.rs": "1\n"})
        self.assertIn("unknown", said("crates"), "a folder inside a repository is no checkout")
        seen = []
        def check(edits):
            a, b = said()["x"], trainctl.code_state(r, ["crates", "cards", "Cargo.toml", "not-there"])
            self.assertEqual({k: a[k] for k in b}, b)
            self.assertEqual((a["edits"], a["branch"]), (edits, "main"))
            seen.append(a["code"])
        check([])
        (r / "crates/a.md").write_text("texts don't count\n")
        (r / "else.rs").write_text("nor does what isn't in the list\n")
        check([])
        (r / "crates/a.rs").write_text("edited\n")
        (r / "crates/b.rs").unlink()
        (r / "cards/Łódź.card").write_text("new\n")
        (r / "cards/andere.card").write_text("new\n")
        check(["cards/andere.card", "cards/Łódź.card", "crates/a.rs", "crates/b.rs"])
        git(r, "add", "-A", "cards")
        check(["cards/andere.card", "cards/Łódź.card", "crates/a.rs", "crates/b.rs"])
        self.assertNotEqual(commit(r, {}), first)
        check([])
        self.assertEqual(seen[0], seen[1])
        self.assertNotEqual(seen[1], seen[2])
        self.assertEqual(len(set(seen[2:])), 1, "committing changes the commit, not the code")

    def test_options_with_an_equals_sign(self):
        for args, want in ((["--bin", "x"], "x"), (["--a", "--bin=x"], "x"), (["--a"], None), (["--bin=x", "--bin", "y"], "y"), (["--blocks", "3"], None)):
            self.assertEqual(trainctl.given(args, "--bin"), want)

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
