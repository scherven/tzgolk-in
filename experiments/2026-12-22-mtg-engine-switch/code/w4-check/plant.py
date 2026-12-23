"""plant.py TREE OUT.jsonl: plants one error after the other in game.rs (and layer.rs) of a private copy of the
repository, builds, runs W4's own tests, and says which notice. A second start goes on where it stopped; the file is put
back whatever happens. Needs the MTG_* variables; to be started through slots.py."""
import json, re, subprocess, sys, time
from pathlib import Path
TREE, OUT = Path(sys.argv[1]).resolve(), Path(sys.argv[2])
A = TREE / "mtg/aky/src"
G = "game.rs"
M = [
    ("none", G, "", ""),
    ("tokens_go_on", "layer.rs", "if self.engine.state().tokens_cut {", "if self.engine.state().tokens_cut && false {"),
    ("no_object_cap", G, "if objects > caps::objects() {", "if objects > caps::objects() && false {"),
    ("cap_before_the_end", G, " && !matches!(self.layer().engine.current(), StepResult::Over(_))", ""),
    ("no_decision_cap", G, "if self.rest.steps >= caps::DECISIONS && ", "if self.rest.steps == usize::MAX && "),
    ("worlds_say_nothing", G, "        if !self.dealt {\n            return self.guarded(what, f);", "        if !self.dealt || true {\n            return self.guarded(what, f);"),
    ("a_copied_world_says_nothing", G, "worlds, dealt: self.dealt }", "worlds, dealt: false }"),
    ("undealt_untold", G, ".undealt.add(why);", ".undealt.seen.remove(&why);"),
    ("same_world_always", G, "            let seed = rng.gen();", "            let seed = rng.gen::<u64>() & 1;"),
    ("critic_sees_the_true_hand", G, "view.opp_hand = from_aky::opp_hand(&world, observer);", ""),
    ("scores_swapped", G, "Some(0) => vec![1.0, -1.0],\n            Some(1) => vec![-1.0, 1.0],", "Some(1) => vec![1.0, -1.0],\n            Some(0) => vec![-1.0, 1.0],"),
    ("quick_spells_of_the_other", G, "&mut self.rest.tally[p.seat as usize];", "&mut self.rest.tally[1 - p.seat as usize];"),
    ("own_and_theirs_swapped", G, "(_, _, true, true) => &mut tally.instant_own,", "(_, _, true, true) => &mut tally.instant_opp,"),
    ("life_swapped", G, "self.rest.life = [0, 1].map(", "self.rest.life = [1, 0].map("),
    ("attacks_are_blocks", G, "is_some_and(|d| d.is_block())", "is_some_and(|d| !d.is_block())"),
    ("no_blocks_miscounted", G, "Move::Block(b) if b.is_empty()", "Move::Block(b) if !b.is_empty()"),
    ("forced_not_counted", G, "std::mem::take(&mut layer.counts.forced) as usize", "0 * std::mem::take(&mut layer.counts.forced) as usize"),
    ("floor_seed_without_the_step", G, "mix(mix(game ^ mix(decision as u64)) ^ step as u64)", "{ let _ = (decision, step); mix(game) }"),
    ("mode_of_the_other", G, "self.rest.modes[seat as usize] = mode;", "self.rest.modes[1 - seat as usize] = mode;"),
    ("places_run_out_early", "encode.rs", "(false, 1..N_POS as u16)", "(false, 1..9u16)"),
    ("mulligans_swapped", G, "(layer.memory.mulligans, layer.counts.clone())", "([layer.memory.mulligans[1], layer.memory.mulligans[0]], layer.counts.clone())"),
]
only = sys.argv[3:]
done = {json.loads(l)["name"] for l in OUT.read_text().splitlines()} if OUT.exists() else set()
for name, file, old, new in M:
    if name in done or only and name not in only: continue
    t, path = time.time(), A / file
    text = path.read_text()
    if old:
        if text.count(old) != 1: print("NOT PLANTED", name, text.count(old), flush=True); continue
        path.write_text(text.replace(old, new))
    try:
        r = subprocess.run(["cargo", "test", "--release", "--offline", "-p", "mtg-aky", "--no-fail-fast", "--lib", "--test", "game", "--test", "layer", "--", "--include-ignored", "--test-threads", "1",
                            "game::", "stat", "world", "winner", "sound", "replay", "hidden", "deal", "deck", "start", "tokens", "limit", "timed", "seat", "objects"], cwd=TREE / "mtg", capture_output=True, text=True, errors="replace")
    finally:
        path.write_text(text)
    out = r.stdout + r.stderr
    line = {"name": name, "built": "could not compile" not in out, "passed": sum(map(int, re.findall(r"(\d+) passed", out))),
            "noticed_by": sorted(set(re.findall(r"^test (\S+) .*FAILED$", out, re.M)) | set(re.findall(r"^    (\w[\w:]+)$", out, re.M))), "secs": round(time.time() - t)}
    if not line["built"] or name == "none" and r.returncode: line["end"] = out[-1500:]
    with OUT.open("a") as f: f.write(json.dumps(line) + "\n")
    print(json.dumps(line)[:900], flush=True)
