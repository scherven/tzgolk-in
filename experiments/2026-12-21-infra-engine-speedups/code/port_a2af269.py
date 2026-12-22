"""Move the hook patches from the player at 9d5e774 to the one at a2af269.
usage: port_a2af269.py REPO OLD_PATCHES DEST     writes DEST/harness-{old,new}.patch and leaves the trees in DEST/{a,old,new}
Two hunks of the old patches no longer fit: the import line, and the modules `probe` and `meter`, which go to the end of the file."""
import io, re, shutil, subprocess, sys, tarfile
from pathlib import Path

repo, patches, dest = map(Path, sys.argv[1:])
FILES = ("mtg/ai/src/bin/mtg-play.rs", "mtg/ai/src/play.rs")
tar = subprocess.run(["git", "-C", repo, "archive", "a2af269", *FILES], stdout=subprocess.PIPE, check=True).stdout
for v in ("a", "old", "new"):
    shutil.rmtree(dest / v, ignore_errors=True)
    tarfile.open(fileobj=io.BytesIO(tar)).extractall(dest / v, filter="data")
for v in ("old", "new"):
    text = (patches / f"harness-{v}.patch").read_text()
    head, play = text.split("--- a/mtg/ai/src/play.rs\n")
    lines = play.split("\n")
    at = [i for i, l in enumerate(lines) if l.startswith("@@")] + [len(lines)]
    hunks = ["\n".join(lines[i:j]).rstrip("\n") + "\n" for i, j in zip(at, at[1:])]
    keep = [h for h in hunks if "apply_ai_action_proposal_undisplayed, candidate_actions" not in h and "+pub mod probe {" not in h]
    assert len(hunks) - len(keep) == (2 if v == "new" else 1)
    text = head + "--- a/mtg/ai/src/play.rs\n" + lines[0] + "\n" + "".join(keep)
    subprocess.run(["patch", "-p1", "--no-backup-if-mismatch"], cwd=dest / v, input=text.encode(), check=True)
    p = dest / v / FILES[1]
    s = p.read_text()
    if v == "new":
        a = "    ai_decision_state, apply_ai_action_proposal, candidate_actions,"
        assert s.count(a) == 1
        s = s.replace(a, a.replace(" candidate_actions", " apply_ai_action_proposal_undisplayed, candidate_actions"))
    mods = [l[1:] for l in next(h for h in hunks if "+pub mod probe {" in h).split("\n") if l.startswith("+")]
    p.write_text(s.rstrip("\n") + "\n" + "\n".join(mods) + "\n")
    assert not list((dest / v).rglob("*.rej"))
    out = b""
    for f in FILES:
        r = subprocess.run(["diff", "-u", "--label", f"a/{f}", "--label", f"b/{f}", f"a/{f}", f"{v}/{f}"], cwd=dest, stdout=subprocess.PIPE)
        assert r.returncode == 1
        out += r.stdout
    (dest / f"harness-{v}.patch").write_bytes(out)
    print(v, out.count(b"\n"), "lines")
