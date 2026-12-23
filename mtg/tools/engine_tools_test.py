#!/usr/bin/env python3
"""Do the tools keep the two rules engines apart? (mtg-play is phase's program, aky-play Antikythera's.)

    python3.12 mtg/tools/engine_tools_test.py [-v] [TestName]      # a few seconds

Stand-ins for both programs in temporary folders: no game is played, no run or job is started.
"""
import collections
import contextlib
import functools
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import types
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
sys.path[:0] = [str(HERE), str(REPO / "selfplay/tools")]
import game_length_check  # noqa: E402
import holiday_report  # noqa: E402
import model_tests  # noqa: E402
import run_analyze  # noqa: E402
import lab_queue  # noqa: E402
import trainctl  # noqa: E402
sys.path.insert(0, str(REPO / "selfplay/train"))
import shared_collect  # noqa: E402

SPEC = {"game": "mtg-play:set:FDN", "encoder_version": 1, "d_obs": 576, "d_action": 192, "d_hidden": 4, "n_actions": 2360, "n_sparse": 4018, "max_players": 2}
RULES = {"mtg-play": 1, "aky-play": 1001}


@functools.cache
def _state(root: Path, paths: tuple) -> dict:
    return trainctl_code_state(root, list(paths))


# Once for all tests: somebody may be editing the real checkouts while they run.
trainctl_code_state, trainctl.code_state = trainctl.code_state, lambda root, paths: _state(root, tuple(paths))


@functools.cache
def sources(name: str) -> dict:
    """What a program of this name would say it is built from, had it been built from the checkouts here just now."""
    paths = {"phase": trainctl.CODE["phase"], "main": ["mtg/ai/src"], **({"antikythera": trainctl.CODE["antikythera"]} if name == "aky-play" else {})}
    at = trainctl.repos()
    return {k: {"folder": "." if k == "main" else f"mtg/{at[k].name}", "paths": v, "branch": "x", **trainctl.code_state(at[k], v)} for k, v in paths.items()}


def older(name: str) -> dict:
    """The same, from another state of the engine."""
    src = json.loads(json.dumps(sources(name)))
    k = trainctl.ENGINES[name]
    src[k].update(commit="0" * 40, code="1" * 40)
    return src


def fake(p: Path, **over):
    """A program that knows `built`, `spec`, and `stats`: it says who it is and that every game of the log ended by its limit.
    Its sources are those of the checkouts here, unless `sources` says otherwise; None: a build from before programs said it."""
    name = p.name
    p.parent.mkdir(parents=True, exist_ok=True)
    src = over.pop("sources", sources(name))
    built = f"built) echo '{json.dumps(src)}';; " if src else ""
    spec = json.dumps({**SPEC, "rules_version": RULES[name], **({"sources": src} if src else {}), **over})
    game = json.dumps({"i": 0, "scores": [0, 0], "policies": [0, 0], "game": {"turns": 9, "first": 0, "winner": None, "end": "step_cap", "mulligans": [0, 1], "who": name}})
    p.write_text(f"#!/bin/sh\n# usage: ... | stats (see the module text)\ncase $1 in {built}spec) echo '{spec}';; stats) echo '{game}'; echo {name} >> '{p.parent}/called';; *) exit 9;; esac\n")
    p.chmod(0o755)


def quiet(f, *a):
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        f(*a)
    return out.getvalue()


@unittest.skipIf(os.name == "nt", "the stand-ins are shell scripts")
class Case(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="engine-tools-")).resolve()
        self.addCleanup(shutil.rmtree, self.tmp, ignore_errors=True)
        (self.tmp / "cfg.json").write_text(json.dumps({"name": "mac", "port": 1, "runs": str(self.tmp / "runs"), "token": "t", "device": "cpu", "peers": {}}))
        for w in (mock.patch.object(trainctl, "CONFIG", self.tmp / "cfg.json"), mock.patch.object(model_tests, "RUNS", self.tmp / "runs"),
                  mock.patch.object(model_tests, "OLD", self.tmp / "old.safetensors"), mock.patch.object(run_analyze, "MTG", self.tmp / "mtg")):
            w.start()
            self.addCleanup(w.stop)
        (self.tmp / "old.safetensors").write_text("old")
        (self.tmp / "runs").mkdir()

    def run_dir(self, name, program, rows=(), notes=()):
        rd = self.tmp / "runs" / name
        rd.mkdir(parents=True)
        (rd / "config.json").write_text(json.dumps({"kind": "ppo", "bin": f"C:\\there\\bin\\{program}.exe", "players": 2, "games": 1, "iters": 5, "device": "cpu"}))
        (rd / "env.json").write_text(json.dumps({"MTG_FORMAT": "set:FDN"}))
        (rd / "log.jsonl").write_text("".join(json.dumps(r) + "\n" for r in rows))
        (rd / "notes").mkdir()
        (rd / "notes/i00000.jsonl").write_text("".join(n + "\n" for n in notes))
        return rd


class Analyze(Case):
    def test_each_run_is_replayed_by_its_own_program(self):
        for n in ("mtg-play", "aky-play"):
            fake(self.tmp / "mtg/target.nosync/release" / n)
        for n, engine in (("mtg-play", "phase"), ("aky-play", "antikythera")):
            for pinned in (False, True):
                rd = self.run_dir(f"{n}-{pinned}", n)
                if pinned:
                    fake(rd / "bin" / n)
                (rd / "games").mkdir()
                (rd / "games/i00000.bin.zst").write_text("")
                self.assertEqual(run_analyze.one_pass(rd, 10, 5, 60)["games"], 1)
                got = json.loads((rd / "analysis/games/i00000.json").read_text())
                self.assertEqual((got["program"], got["pinned"], got["layer"], got["ends"], got["games"]), (n, pinned, "play", {"step_cap": 1.0}, 1))
                self.assertEqual((rd / "bin/called" if pinned else self.tmp / "mtg/target.nosync/release/called").read_text().splitlines()[-1], n)

    def test_the_other_program_is_no_substitute(self):
        fake(self.tmp / "mtg/target.nosync/release/mtg-play")
        rd = self.run_dir("r", "aky-play")
        (rd / "games").mkdir()
        (rd / "games/i00000.bin.zst").write_text("")
        got = run_analyze.one_pass(rd, 10, 5, 60)
        self.assertEqual(got["games"], 0)
        self.assertIn("no aky-play", got["not_analysed"])
        self.assertFalse((rd / "analysis/games").exists())

    def test_games_that_end_otherwise_than_in_training(self):
        rows = [{"game": {"turns": 5, "end": "unknown"}, "unfinished": True}, {"game": {"turns": 5, "end": "game_over"}}]
        self.assertEqual(run_analyze.aggregate("play", rows, "phase")["ends"], {"time_cap": 0.5, "game_over": 0.5})
        self.assertEqual(run_analyze.aggregate("play", rows, "antikythera")["ends"], {"unfinished": 0.5, "game_over": 0.5})

    def test_other_games_have_no_layer(self):
        rd = self.run_dir("w", "wingspan")
        self.assertEqual(run_analyze.one_pass(rd, 10, 5, 60), {"humanpick": 0, "games": 0})


class ModelTests(Case):
    def args(self, **k):
        return types.SimpleNamespace(**{"job": self.tmp / "job", "engine": "antikythera", "prefix": "new", "games": 1000, "iters": 60, "deals": 40, "program": [], **k})

    def steps(self):
        return {p.stem[4:]: json.loads(p.read_text()) for p in sorted((self.tmp / "job/queue/cpu").glob("*.json"))}

    def plan(self, engine):
        a = self.args(engine=engine)
        quiet(model_tests.make, a)
        program = {"phase": "mtg-play", "antikythera": "aky-play"}[engine]
        for n in ("mtg-play", "aky-play"):
            fake(self.tmp / "job/bin" / n)
        with self.assertRaises(SystemExit):  # `programs` hasn't passed
            quiet(model_tests.plan, a)
        need = ["aky-play", "mtg-play"] if engine == "antikythera" else ["mtg-play"]
        quiet(model_tests.programs, self.args(program=[str(self.tmp / "job/bin" / n) for n in need]))
        for arm, secs in (("a", 100), ("b", 25), ("d", 100)):
            self.run_dir(f"new-pilot{arm}", program, [{"collect_s": secs, "update_s": 0, "games": 1000}] * 4)
        quiet(model_tests.plan, a)
        return a, program

    def test_which_engine_plays_what(self):
        for engine in ("antikythera", "phase"):
            with self.subTest(engine):
                shutil.rmtree(self.tmp / "job", ignore_errors=True)
                shutil.rmtree(self.tmp / "runs")
                (self.tmp / "runs").mkdir()
                a, program = self.plan(engine)
                on = json.loads((a.job / "arms.json").read_text())["played_on"]
                seen = 0
                for name, s in self.steps().items():
                    text = " ".join(s["cmd"])
                    used = set(re.findall(r"\{bin:([\w-]+)\}", text))
                    if name == "programs":
                        self.assertEqual(used, {program, "mtg-play"})
                    elif "-vs-" in name:
                        seen += 1
                        phase = "-vs-phase-" in name or "-vs-old-" in name
                        self.assertEqual(used, {"mtg-play" if phase else program}, name)
                        self.assertEqual(on[name], "phase" if phase else engine, name)
                        self.assertEqual("bot:phase" in text, "-vs-phase-" in name)
                    elif "run_step.py" in text:
                        self.assertEqual(used, {program}, name)
                    else:
                        self.assertEqual(used, set(), name)
                self.assertEqual((seen, len(on)), (24, 24))
                self.assertEqual(trainctl.needed_programs(a.job), {program, "mtg-play"})

    def test_arms_are_the_old_ones(self):
        """Apart from the program, `make` and `plan` write what they wrote before there was a choice of engine."""
        old = types.ModuleType("old_model_tests")
        old.__file__ = str(HERE / "model_tests.py")
        exec(compile(subprocess.run(["git", "-C", str(REPO), "show", "43ee0f9:mtg/tools/model_tests.py"], capture_output=True, text=True, check=True).stdout, "old", "exec"), old.__dict__)
        a, _ = self.plan("phase")
        new = self.steps()
        shutil.rmtree(a.job)
        old.OLD, home = self.tmp / "old.safetensors", self.tmp / "home"
        (home / "mtg/data.nosync").mkdir(parents=True)
        (home / "mtg/data.nosync/runs").symlink_to(self.tmp / "runs")
        old.REPO = home
        quiet(old.make, a)
        quiet(old.plan, a)
        before = self.steps()
        self.assertEqual(set(new) - set(before), {"programs"})
        self.assertEqual({k: v for k, v in new.items() if k != "programs"}, before)

    def test_programs_that_differ_stop_the_plan(self):
        a = self.args()
        quiet(model_tests.make, a)
        both = [str(self.tmp / "job/bin" / n) for n in ("aky-play", "mtg-play")]
        for over, said in (({"n_actions": 2361}, "n_actions"), ({"rules_version": 1}, "same rules_version"), ({"kind_names": ["x"]}, "kind_names")):
            fake(Path(both[0]), **over)
            fake(Path(both[1]))
            with self.assertRaises(SystemExit) as e:
                quiet(model_tests.programs, self.args(program=both))
            self.assertIn(said, str(e.exception))
        with self.assertRaises(SystemExit):
            quiet(model_tests.programs, self.args(program=both[1:]))
        self.assertFalse((a.job / "programs.json").exists())
        for src, said in ((None, "doesn't say what it was built from"), (older("aky-play"), "antikythera was 0000000000, now it is")):
            fake(Path(both[0]), sources=src)
            with self.assertRaises(SystemExit) as e:
                quiet(model_tests.programs, self.args(program=both))
            self.assertIn(said, str(e.exception))
        self.assertFalse((a.job / "programs.json").exists())
        fake(Path(both[0]))
        quiet(model_tests.programs, self.args(program=both))
        self.assertEqual(json.loads((a.job / "programs.json").read_text())["aky-play"], {"rules_version": 1001, "sources": sources("aky-play")})

    def test_older_runs_on_the_computer_that_plays_stop_the_plan(self):
        """`make` saw only the runs on the computer it ran on."""
        a = self.args()
        quiet(model_tests.make, a)
        both = [str(self.tmp / "job/bin" / n) for n in ("aky-play", "mtg-play")]
        for b in both:
            fake(Path(b))
        rd = self.run_dir("new-a1", "aky-play")
        with self.assertRaises(SystemExit) as e:
            quiet(model_tests.programs, self.args(program=both))
        self.assertIn("older runs named new-* (new-a1)", str(e.exception))
        cfg = json.loads((rd / "config.json").read_text())
        (rd / "config.json").write_text(json.dumps({**cfg, "first_start": time.time()}))  # this job's own: a second try
        quiet(model_tests.programs, self.args(program=both))

    def test_the_hints_are_those_of_the_training(self):
        """aky-play always looks ahead in full, so its nets get the full look-ahead in phase too."""
        for engine, quick in (("antikythera", "0"), ("phase", "2")):
            shutil.rmtree(self.tmp / "job", ignore_errors=True)
            shutil.rmtree(self.tmp / "runs")
            (self.tmp / "runs").mkdir()
            self.plan(engine)
            seen = collections.Counter(s["env"]["MTG_FLOOR_QUICK"] for s in self.steps().values() if "arena" in s["cmd"] or "mtg/tools/run_step.py" in s["cmd"])
            self.assertEqual(seen, {quick: 24 + 8 + 3}, engine)

    def test_every_stopped_game_is_counted(self):
        rd = self.run_dir("w", "aky-play", [{"games": 100}], [json.dumps({"kind": k}) for k in ("panic", "stuck", "rejected", "decision_cap", "time_cap", "slow_call", "unnamed")])
        self.assertEqual(model_tests.cut_off(rd), 0.05)
        # Both programs' ends that aren't by the rules are among them.
        text = "".join((REPO / f).read_text(encoding="utf-8") for f in ("mtg/ai/src/play.rs", "mtg/aky/src/game.rs"))
        ends = set(re.findall(r'\.stop\("(\w+)"[,)]', text))
        self.assertLessEqual({"stuck", "rejected", "panic"}, ends)
        self.assertEqual({e for e in ends if not e.endswith("_cap") and e not in model_tests.CUT}, set())

    def test_an_engine_and_a_new_prefix_must_be_named(self):
        for k in ({"engine": None}, {"prefix": None}):
            with self.assertRaises(SystemExit):
                quiet(model_tests.make, self.args(**k))
        self.run_dir("new-a1", "mtg-play")
        with self.assertRaises(SystemExit) as e:
            quiet(model_tests.make, self.args())
        self.assertIn("new-a1", str(e.exception))
        self.assertFalse((self.tmp / "job").exists())

    def test_a_pilot_of_the_other_engine_stops_the_plan(self):
        a, _ = self.plan("antikythera")
        (self.tmp / "runs/new-pilotb/config.json").write_text(json.dumps({"bin": "/x/mtg-play"}))
        with self.assertRaises(SystemExit) as e:
            quiet(model_tests.plan, a)
        self.assertIn("arm B was played by mtg-play", str(e.exception))

    def test_report(self):
        a, _ = self.plan("antikythera")
        cap = lambda k: json.dumps({"kind": k})
        for arm in "abcd":
            for s in "12":
                notes = [cap("step_cap"), cap("object_cap"), cap("slow_call"), json.dumps({"source": "play", "waiting": "x"})] if arm == "b" else []
                self.run_dir(f"new-{arm}{s}", "aky-play", [{"games": 100, "collect_s": 60, "update_s": 0, "parity_max_abs": 1e-6}], notes)
        row = lambda d, w: "".join(json.dumps({"deal": d, "a_seat": x, "scores": [0, 0] if w is None else [1, -1] if (x == 0) == w else [-1, 1]}) + "\n" for x in (0, 1))
        for s in "12":
            (a.job / f"results/B-vs-A-s{s}.jsonl").write_text("".join(row(d, None if d < 4 else d > 8) for d in range(40)))
            (a.job / f"results/B-vs-phase-s{s}.jsonl").write_text("".join(row(d, d % 2 == 0) for d in range(10)))
        (a.job / "results/other.jsonl").write_text(row(1, True) + row(2, True))
        out = quiet(model_tests.report, a)
        rep = json.loads((a.job / "report.json").read_text())
        self.assertEqual(rep["runs"]["new-b1"]["cut_off"], 0.02)
        self.assertEqual(rep["runs"]["new-b1"]["notes"], {"step_cap": 1, "object_cap": 1, "slow_call": 1, "refusal": 1})
        self.assertEqual(rep["runs"]["new-a1"]["cut_off"], 0)
        m = rep["matches"]
        self.assertEqual((m["B-vs-A-s1"]["engine"], m["B-vs-phase-s1"]["engine"], m["other"]["engine"]), ("antikythera", "phase", "unknown"))
        self.assertEqual((m["B-vs-A-s1"]["drawn"], m["B-vs-A-s1"]["win"]), (0.1, round((31 + 2) / 40, 4)))
        self.assertIn("on antikythera: better (cut off in training: B 2.0%, A 0.0%; drawn in these matches: 10.0%)", rep["verdicts"]["B"])
        self.assertEqual(rep["verdicts"]["C"], "not finished")
        self.assertIn("trained on antikythera", out)
        (self.tmp / "runs/new-c1/config.json").write_text(json.dumps({"bin": "/x/mtg-play"}))
        with self.assertRaises(SystemExit):
            quiet(model_tests.report, a)


class Trainer(Case):
    """A run stays with the program it was made with."""
    def refused(self, *cmd):
        env = {**os.environ, "TRAINCTL_CONFIG": str(self.tmp / "cfg.json")}
        r = subprocess.run([sys.executable, *map(str, cmd)], capture_output=True, text=True, env=env, timeout=120)
        self.assertNotEqual(r.returncode, 0)
        return r.stderr

    def test_run_step(self):
        rd = self.run_dir("r", "mtg-play")
        fake(self.tmp / "aky-play")
        for b in (["--bin", self.tmp / "aky-play"], [f"--bin={self.tmp / 'aky-play'}"]):
            self.assertIn("was made with mtg-play, this step is for aky-play", self.refused(HERE / "run_step.py", rd, "--threads", 1, *b, "--iters", 1))
        self.assertFalse((rd / "ppo.out").exists())

    def test_ppo(self):
        rd = self.run_dir("r", "mtg-play")
        fake(self.tmp / "aky-play")
        self.assertIn("was made with mtg-play; it can't go on with aky-play", self.refused(REPO / "selfplay/train/ppo.py", "--run", rd, "--bin", self.tmp / "aky-play", "--device", "cpu"))
        self.assertFalse((rd / "bin").exists(), "the other program was pinned beside the run's own")

    def test_a_refusal_leaves_a_running_trainer_alone(self):
        rd = self.run_dir("r", "aky-play")
        for n in ("aky-play", "mtg-play"):
            fake(self.tmp / n)
        (rd / "ppo.pid").write_text(str(os.getpid()))
        (rd / "STOP").write_text("after")
        (rd / "spec.json").write_text(json.dumps({**SPEC, "rules_version": 1001, "n_actions": 7}))
        fake(rd / "bin/aky-play", n_actions=7)
        before = {p: p.read_bytes() for p in rd.rglob("*") if p.is_file()}
        ppo = [REPO / "selfplay/train/ppo.py", "--run", rd, "--device", "cpu"]
        self.assertIn("can't go on with mtg-play", self.refused(*ppo, "--bin", self.tmp / "mtg-play"))
        self.assertIn("spec changed since this run started: n_actions 7 -> 2360", self.refused(*ppo, "--bin", self.tmp / "aky-play", "--repin"))
        self.assertEqual({p: p.read_bytes() for p in rd.rglob("*") if p.is_file()}, before)

    def test_a_trainer_writes_down_its_program(self):
        """The real ppo.py, up to where it wants a real game."""
        fake(self.tmp / "aky-play", score_scale=1.0, action_scale=[], obs_scale=[1.0] * 576, hidden_scale=[1.0] * 4, aux_names=[], kind_names=["turn"])
        rd = self.tmp / "runs/new"
        self.refused(REPO / "selfplay/train/ppo.py", "--run", rd, "--bin", self.tmp / "aky-play", "--device", "cpu", "--iters", 1)
        cfg = json.loads((rd / "config.json").read_text())
        self.assertEqual(cfg["program"]["sources"], sources("aky-play"))
        self.assertNotIn("repin", cfg)
        self.assertIn("program aky-play: phase", (rd / "ppo.log").read_text())
        fake(self.tmp / "aky-play", sources=older("aky-play"), score_scale=1.0, action_scale=[], obs_scale=[1.0] * 576, hidden_scale=[1.0] * 4, aux_names=[], kind_names=["turn"])
        self.refused(REPO / "selfplay/train/ppo.py", "--run", rd, "--bin", self.tmp / "aky-play", "--device", "cpu")
        self.assertNotIn("changes", json.loads((rd / "config.json").read_text()), "the run's own copy")
        self.refused(REPO / "selfplay/train/ppo.py", "--run", rd, "--bin", self.tmp / "aky-play", "--device", "cpu", "--repin")
        ch = json.loads((rd / "config.json").read_text())["changes"]
        self.assertEqual([x["program"]["to"]["sources"]["antikythera"]["commit"] for x in ch], ["0" * 40])
        self.assertIn("THE PROGRAM CHANGED", (rd / "ppo.log").read_text())
        self.assertIn("isn't what the checkouts here would give now: antikythera was 0000000000", (rd / "ppo.log").read_text())

    def test_what_a_helper_is_asked_for(self):
        """The code behind the program goes along; trainctl_test.py has the other end."""
        fake(self.tmp / "aky-play")
        spec = json.loads(subprocess.run([str(self.tmp / "aky-play"), "spec"], capture_output=True, text=True).stdout)
        rd, sent = self.run_dir("r", "aky-play"), []
        with mock.patch.object(trainctl, "remote_collect", lambda h, payload, timeout: sent.append(payload)):
            s = shared_collect.start(rd, [str(self.tmp / "aky-play"), "collect"], 1, 1, 10, spec, ["pc"], lambda m: None)
            [t.join() for t in s.threads]
        self.assertEqual(sent[0]["spec"]["sources"], sources("aky-play"))

    def test_a_queue_names_the_program_it_plays_with(self):
        for d, src in (("release", older("aky-play")), ("iter", sources("aky-play"))):
            fake(self.tmp / "mtg/target.nosync" / d / "aky-play", sources=src)
        os.utime(self.tmp / "mtg/target.nosync/iter/aky-play", (1e9, 1e9))
        with mock.patch.object(lab_queue, "REPO", self.tmp), mock.patch.object(trainctl, "current_build", functools.partial(
                trainctl.current_build, dirs=[str(self.tmp / "mtg/target.nosync" / d) for d in ("release", "iter")])):
            for job, wrong in (("a", False), ("b", True)):
                (self.tmp / job).mkdir()
                notes = []
                lab_queue.pinned("aky-play", self.tmp / job, notes)
                self.assertEqual(any("NOT THE CODE IN THE CHECKOUTS" in n for n in notes), wrong)
                self.assertIn("antikythera 0000000000" if wrong else trainctl.describe(sources("aky-play")), notes[-1])
                (self.tmp / "mtg/target.nosync/iter/aky-play").unlink(missing_ok=True)

    def test_game_length_check(self):
        rd = self.run_dir("r", "aky-play")
        (rd / "nets").mkdir()
        (rd / "nets/i00001.safetensors").write_text("")
        out = self.tmp / "out"
        (out / "bots").mkdir(parents=True)
        (out / "bots/result.json").write_text("{}")
        self.assertIn("holds games of mtg-play, not aky-play", self.refused(HERE / "game_length_check.py", "--run", rd, "--out", out))
        (out / "program.txt").write_text("aky-play")
        fake(self.tmp / "mtg-play")
        self.assertIn("holds games of aky-play, not mtg-play", self.refused(HERE / "game_length_check.py", "--run", rd, "--out", out, "--bin", self.tmp / "mtg-play"))

    def test_game_length_check_leaves_nothing_when_it_cannot_play(self):
        rd, out = self.run_dir("r", "aky-play"), self.tmp / "out"
        fake(self.tmp / "aky-play")
        call = [HERE / "game_length_check.py", "--run", rd, "--out", out, "--bin"]
        self.assertIn("doesn't exist", self.refused(*call, self.tmp / "gone/aky-play"))
        self.assertIn("no nets in", self.refused(*call, self.tmp / "aky-play"))
        self.assertFalse(out.exists())


class Report(Case):
    def test_other_games_are_left_out(self):
        row = lambda run, b, running, age: {"run": run, "bin": b, "running": running, "since_update_s": age}
        s = {"machines": {"mac": {"answers": True, "runs": [row("4p-expert", "brass-sp", True, 1), row("queue", "", True, 2), row("m", "aky-play", False, 50)]}}}
        with mock.patch.object(holiday_report, "log_of", lambda cfg, m, run: [] if run == "queue" else [{"iter": 1, "games": 1}]):
            self.assertEqual(holiday_report.current({}, s)[1]["run"], "m")

    def test_the_engine_is_on_every_row(self):
        files = {("r", "config.json"): json.dumps({"bin": "C:\\x\\aky-play.exe"}), ("w", "config.json"): json.dumps({"bin": "/x/wingspan"})}
        with mock.patch.object(holiday_report, "run_file", lambda cfg, m, run, name: files.get((run, name), "")):
            self.assertEqual(holiday_report.engine_of({}, "pc", "r"), "Antikythera")
            for run in ("w", "gone"):  # unknown is an error, not phase
                with self.assertRaises((KeyError, ValueError)):
                    holiday_report.engine_of({}, "pc", run)
        log = [{"iter": 1, "games": 10, "collect_s": 1, "update_s": 1}]
        now, prog = holiday_report.run_rows("pc", {"run": "r", "running": False, "iters": 1, "updated": "x"}, log, [{"iter": 1, "vs": "bot_heuristic", "win": 0.5}], "Antikythera")
        self.assertEqual((now["engine"], prog[0]["engine"]), ("Antikythera", "Antikythera"))


if __name__ == "__main__":
    unittest.main()
