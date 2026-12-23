"""Plants errors in a private copy of the reader (mtg/aky/src) and runs the reader's tests on each:
which of them notice. An error none notices is a hole in the tests, or no error.

  python3 plant.py build TREE/mtg               puts them all into one build, chosen by PLANT=number
  python3 plant.py run TREE/mtg OUT.jsonl       runs what isn't in OUT yet (so: stop and go on as you like)

TREE: a copy of the repository's mtg folder with its own target folder. The errors in from_aky.rs
are copies of that file, `read`, `view` and `object` go to the chosen one; those in cards.rs
are asked for where they are. Needs the MTG_* variables (mtg/aky/README.md); run it through mtg/tools/slots.py."""
import json, os, re, subprocess, sys

ERRORS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "planted.json")
TESTS = (("reader", "tables"), ("boards",), ("games", "reading"))  # the quick ones first; the next only if they say nothing

def build(tree):
    a, c = (os.path.join(tree, "aky/src", f) for f in ("from_aky.rs", "cards.rs"))
    src, cards = open(a).read(), open(c).read()
    assert "planted()" not in src + cards, "planted already"
    os.makedirs(os.path.join(tree, "aky/src/planted"), exist_ok=True)
    mods, arms = [], {"read": [], "view": [], "object": []}
    for k, (name, file, old, new) in enumerate(json.load(open(ERRORS)), 1):
        text = src if file == "from_aky.rs" else cards
        assert text.count(old) == 1, f"{name}: its text is there {text.count(old)} times"
        if file == "cards.rs":
            continue
        open(os.path.join(tree, f"aky/src/planted/p{k}.rs"), "w").write(src.replace(old, new))
        mods.append(f'#[allow(warnings)]\n#[path = "planted/p{k}.rs"]\nmod p{k};\n')
        arms["read"].append(f"{k} => return crate::p{k}::read(layer, waiting, options, deck),")
        arms["view"].append(f"{k} => return crate::p{k}::view(layer, deck),")
        arms["object"].append(f"{k} => return crate::p{k}::object(layer, state, id, me),")
    for f, l in arms.items():
        m = re.search(rf"^pub fn {f}\(.*\{{\n", src, re.M)
        src = src[:m.end()] + "    match crate::planted() {\n        " + "\n        ".join(l) + "\n        _ => {}\n    }\n" + src[m.end():]
    open(a, "w").write(src)
    for k, (name, file, old, new) in enumerate(json.load(open(ERRORS)), 1):
        if file == "cards.rs":
            assert cards.count(old) == 1, name
            cards = cards.replace(old, new.replace("PLANTED", f"(crate::planted() == {k})"))
    open(c, "w").write(cards)
    lib = os.path.join(tree, "aky/src/lib.rs")
    s = open(lib).read()
    s += "\n" + "".join(mods) + '''
/// Which error is planted.
pub fn planted() -> u32 {
    static K: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *K.get_or_init(|| std::env::var("PLANT").map_or(0, |v| v.parse().expect("a number")))
}
'''
    open(lib, "w").write(s)

def run(tree, out):
    done = {json.loads(l)["name"] for l in open(out)} if os.path.exists(out) else set()
    for k, (name, *_) in enumerate([["nothing"]] + json.load(open(ERRORS))):
        if name in done:
            continue
        r = {"name": name, "caught_by": []}
        for tests in TESTS:
            env = dict(os.environ, GAMES=os.environ.get("GAMES", "600"), BOARDS="1000", PLANT=str(k))
            p = subprocess.run(["cargo", "test", "--release", "-p", "mtg-aky", "--no-fail-fast"] + [x for t in tests for x in ("--test", t)]
                               + ["--", "--include-ignored"], cwd=tree, env=env, capture_output=True, text=True)
            t = p.stdout + p.stderr
            assert "could not compile" not in t, t[-3000:]
            # From the list at the end: printed output may stand between a name and its verdict.
            r["caught_by"] = sorted(set(re.findall(r"^    (\w+)$", t, re.M)))
            if r["caught_by"]:
                break
        with open(out, "a") as f:
            f.write(json.dumps(r) + "\n")
        print(json.dumps(r), flush=True)

if sys.argv[1] == "build":
    build(sys.argv[2])
else:
    run(sys.argv[2], sys.argv[3])
