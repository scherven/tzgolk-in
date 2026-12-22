"""Do the tests of the run tools notice the faults they were written for? Puts each one back, one at a time, in a clone of the
last commit, and runs the tests that should fail.   python3.12 mutate.py NEW_FOLDER"""
import subprocess, sys
from pathlib import Path
REPO, R = Path(__file__).resolve().parents[4], Path(sys.argv[1]).resolve()
subprocess.run(["git", "clone", "-q", "--shared", str(REPO), str(R)], check=True)
sys.path.insert(0, str(REPO / "selfplay/tools"))
import trainctl
for k, p in trainctl.repos().items():
    if k != "main":
        (R / "mtg" / p.name).symlink_to(p)
T, E = "selfplay/tools/trainctl_test.py", "mtg/tools/engine_tools_test.py"
C, PR = "selfplay/tools/trainctl.py", "selfplay/train/program.py"
M = [
 ("1 fixed folder", C, 'REPO / "mtg" / folder[c] for k, c', 'REPO / "mtg" / ("antikythera.nosync" if k == "antikythera" else folder[c]) for k, c', T, "SyncCode.test_status_and_sync_follow_the_engine_that_is_built SyncCode.test_missing_checkout_is_set_up"),
 ("1 unknown folder", C, "    if unknown := sorted(", "    if unknown := 0 and sorted(", T, "Runs.test_a_folder_the_tools_dont_know_is_said PcUpdate.test_engine_folder_that_is_not_shared"),
 ("2 helper without sources", "selfplay/train/shared_collect.py", '"n_actions", "sources")', '"n_actions")', E, "Trainer.test_what_a_helper_is_asked_for"),
 ("2 helper takes any", C, "only_want=True, also=(own,)", "only_want=False, also=(own,)", T, "Runs.test_a_helper_plays_only_with_the_same_code"),
 ("3 any build", C, "        if not (w := behind(p)):\n            return p", "        return p", T, "Runs.test_old_program_after_a_failed_build Runs.test_a_trial_build_is_not_picked"),
 ("4 start repins", C, "if pinned.exists() and not rebuilt and (not last", "if False and (not last", T, "Runs.test_a_failed_switch_keeps_the_program"),
 ("4 change unsaid", PR, '            cfg.setdefault("changes"', '            {}.setdefault("changes"', T, "Runs.test_a_failed_switch_keeps_the_program"),
 ("5 switch ignores edits", C, "        if edited:\n            raise", "        if 0:\n            raise", T, "Runs.test_edits_are_refused"),
 ("5 sync ignores edits", C, "        if mine and head == want:", "        if 0:", T, "SyncCode.test_edits_at_the_same_commit"),
 ("5 rebase", C, "        if what := unfinished(p):\n            raise", "        if 0:\n            raise", T, "SyncCode.test_a_rebase_under_way"),
 ("6 quick", "mtg/tools/model_tests.py", '"antikythera": "0"}', '"antikythera": "2"}', E, "ModelTests.test_the_hints_are_those_of_the_training"),
 ("7 ignored file", C, '"-f" if fresh else "--no-overwrite-ignore"', '*(["-f"] if fresh else [])', T, "SyncCode.test_an_ignored_file_of_the_users"),
 ("8 marker", C, "    fresh = not head\n", "    fresh = not head or had\n", T, "SyncCode.test_work_after_a_setup_that_left_its_marker"),
 ("9 refusal", "selfplay/train/ppo.py", "    prog, pinned, spec = check_program(run", '    (run / "ppo.pid").write_text("1"); (run / "STOP").unlink(missing_ok=True)\n    prog, pinned, spec = check_program(run', E, "Trainer.test_a_refusal_leaves_a_running_trainer_alone"),
 ("10 cut off", "mtg/tools/model_tests.py", 'or k in CUT)', ')', E, "ModelTests.test_every_stopped_game_is_counted"),
 ("11 equals", "mtg/tools/run_step.py", 'asked = trainctl.given(ppo_args, "--bin")', 'asked = ppo_args[ppo_args.index("--bin") + 1] if "--bin" in ppo_args else None', E, "Trainer.test_run_step"),
 ("12 other games", "mtg/tools/holiday_report.py", ' if not r["bin"] or r["bin"] in trainctl.ENGINES', '', E, "Report.test_other_games_are_left_out"),
 ("13 trace", "mtg/tools/game_length_check.py", "    # An arm that is done", "    out.mkdir(parents=True, exist_ok=True)\n    # An arm that is done", E, "Trainer.test_game_length_check_leaves_nothing_when_it_cannot_play"),
 ("14 cp1252", C, '        f.reconfigure(encoding="utf-8", errors="replace")', "        pass", T, "SyncCode.test_names_that_windows_cant_print"),
 ("15 advice", C, 'commit them, then run sync-code again" if mine else', 'commit them, then run sync-code again" if 0 else', T, "SyncCode.test_a_clone_made_by_hand"),
 ("16 own run", C, 'if (rd / "config.json").exists() and self.owner(rd) == self.name:', 'if 0:', T, "Runs.test_a_run_of_its_own_is_not_overwritten"),
 ("16 older runs", "mtg/tools/model_tests.py", '        if old:  # run_step', '        if 0:  # run_step', E, "ModelTests.test_older_runs_on_the_computer_that_plays_stop_the_plan"),
 ("3 update believes cargo", "selfplay/tools/pc_update.py", "        if bad:", "        if 0:", T, "PcUpdate.test_a_build_that_changes_nothing_is_not_built"),
 ("stamp differs", "mtg/built_from.rs", 'format!("{id} {p}\\n")', 'format!("{p} {id}\\n")', T, "Small.test_programs_say_what_they_are_built_from"),
]
for name, f, old, new, test, which in M:
    p = R / f; t = p.read_text(encoding="utf-8")
    if t.count(old) != 1: print("??", name, t.count(old)); continue
    m = t.replace(old, new)
    if name == "8 marker": m = m.replace("    if mark.exists():\n        try:", "    had = mark.exists()\n    if mark.exists():\n        try:")
    p.write_text(m, encoding="utf-8")
    r = subprocess.run([sys.executable, str(R / test), *which.split()], capture_output=True, text=True, cwd=R)
    p.write_text(t, encoding="utf-8")
    print("caught" if r.returncode else "MISSED", name, [l for l in r.stderr.splitlines() if l.startswith(("FAIL:", "ERROR:"))][:3], flush=True)
