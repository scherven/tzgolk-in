"""Plants one error after the other in a private copy of the repository and says which tests notice.
usage: python3 plant.py TREE OUT.jsonl   (TREE: a git worktree with the engine folders linked in; its own CARGO_TARGET_DIR)
Results are appended as they come; a second start goes on where it stopped."""
import json, os, re, subprocess, sys
from pathlib import Path
TREE, OUT = Path(sys.argv[1]).resolve(), Path(sys.argv[2])
SLOTS = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/tools/slots.py")
A = TREE / "mtg/aky/src"
S, R, L, D, G, W = "floor/spent.rs", "floor/rules.rs", "floor/lookahead.rs", "floor/doom.rs", "game.rs", "layer.rs"
FLOOR = ["--lib", "--test", "floor", "--test", "tables"]
M = [
    ("none", S, "", "", ["--lib", "--test", "floor", "--test", "tables", "--test", "layer", "--test", "reader", "--test", "doom", "--test", "game", "--test", "puzzles", "--test", "rules"]),
    ("spent_ban_always", R, " && !ahead.of_use(view, i)", "", FLOOR),
    ("spent_whatever_is_spent", R, "self.with(leaves).flatten().unwrap_or(true)", "{ let _ = self.with(leaves); true }", FLOOR),
    ("spent_source_never_leaves", L, "self.leaves |= self.start.leaves(&after);", "let _ = self.start.leaves(&after);", FLOOR),
    ("spent_no_deck", S, "view.deck.iter().any(|(n, _)| by_name(*n)) || ", "", FLOOR),
    ("spent_no_battlefield_of_theirs", S, " || o.on_battlefield()", "", FLOOR),
    ("spent_all_of_theirs", S, "mine(o) && object(o)", "{ let _ = mine(o); object(o) }", FLOOR),
    ("spent_into_a_graveyard", S, " || passive())", " || { let _ = passive(); false })", FLOOR),
    ("spent_a_keyword", S, '"flashback", ', '"flashbacks", ', FLOOR),
    ("omniscience_order", W, 'kinds.sort_by_key(|g| g.0 .1 != Some(Way::Permitted("free")));', "", ["--test", "layer", "--test", "reader"]),
    ("things_unsorted", "floor/lookahead/start.rs", "order.sort_unstable_by_key(|x| x.0);", "order.reverse();", FLOOR),
    ("says_nothing_enters", "layer/asks.rs", '&["Battlefield", "CreateTokenCopy", "Dig {"]', '&["CreateTokenCopy"]', ["--test", "layer", "--test", "reader"]),
    ("says_no_unless", "layer/asks.rs", '&["UnlessPays", "UnlessSacrifices"]', '&["UnlessPays"]', ["--test", "layer", "--test", "reader"]),
    ("doom_draw_is_a_loss", D, "is_some_and(|w| w != me) { Fate::Dead }", "is_none_or(|w| w != me) { Fate::Dead }", ["--test", "doom"]),
    ("doom_x_cut_off", D, "(!known || cut)", "{ let _ = cut; !known }", ["--test", "doom"]),
    ("stops_too_early", G, "pub const STEPS: u32 = 50_000;", "pub const STEPS: u32 = 1_500;", ["--lib", "--test", "game"]),
    ("tokens_go_on", W, "if self.engine.state().tokens_cut {", "if self.engine.state().tokens_cut && false {", ["--lib", "--test", "game", "--test", "layer"]),
    ("free_attack_from_none", "../../puzzles/floor.json", '"tapped": true}, "Centaur Courser"]', '"tapped": true}]', ["--test", "puzzles"]),
]
done = {json.loads(l)["name"] for l in OUT.read_text().splitlines()} if OUT.exists() else set()
for name, file, old, new, tests in M:
    if name in done: continue
    path = A / file
    text = path.read_text()
    if old:
        assert text.count(old) == 1, (name, text.count(old))
        path.write_text(text.replace(old, new))
    try:
        r = subprocess.run([sys.executable, str(SLOTS), "1", "cargo", "test", "--release", "--offline", "-p", "mtg-aky", "--no-fail-fast", *tests, "--", "--include-ignored", "--skip", "random_boards", "--test-threads", "1"], cwd=TREE / "mtg", capture_output=True, text=True, env={**os.environ, "BOARDS": "100", "MTG_GAMES": "200"})
    finally:
        path.write_text(text)
    out = r.stdout + r.stderr
    failed = sorted(set(re.findall(r"^test (\S+) .*FAILED$", out, re.M)))
    built = "could not compile" not in out
    passed = sum(int(x) for x in re.findall(r"(\d+) passed", out))
    line = {"name": name, "built": built, "passed": passed, "noticed_by": failed}
    if not built or (not failed and r.returncode): line["end"] = out[-1500:]
    with OUT.open("a") as f: f.write(json.dumps(line) + "\n")
    print(json.dumps(line)[:600], flush=True)
