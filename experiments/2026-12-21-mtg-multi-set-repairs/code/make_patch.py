#!/usr/bin/env python3.12
"""Writes multi-set-repairs.patch against the main tree as it is now.

base/ is the main tree as it was when this copy was made, mtg/ the copy with
the repairs. Each file changed here is merged with what the main tree holds
now (git merge-file), so edits others made since then stay as they are and
are not part of the patch. Stops at a conflict and touches nothing but the
patch file. Compiles nothing. Runs from the folder it was written for,
mtg/data.nosync/lab/ext-ws (this copy is for the record).

usage: python3.12 make_patch.py [--merged DIR]     DIR gets the merged files (for compiling the result)
"""
import pathlib, shutil, subprocess, sys, tempfile

X = pathlib.Path(__file__).resolve().parent
R = pathlib.Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in")
OUT = R / "mtg/research/bridge2/patches/multi-set-repairs.patch"
PARTS = {"ai": "ai", "room": "room", "tools/set_check.py": "tools/set_check.py"}


def files(top):
    return {p.relative_to(top) for p in top.rglob("*") if p.is_file() and "__pycache__" not in p.parts} if top.is_dir() else {pathlib.Path()}


changed, moved = [], []
with tempfile.TemporaryDirectory() as t:
    t = pathlib.Path(t)
    for part in PARTS:
        base, mine, now = X / "base" / part, X / "mtg" / part, R / "mtg" / part
        assert files(base) <= files(mine), "a file was deleted here"
        for f in sorted(files(mine)):
            b, m, n = base / f, mine / f, now / f
            if b.exists() and b.read_bytes() == m.read_bytes():
                continue
            rel = pathlib.Path("mtg") / part / f
            a_, b_ = t / "a" / rel, t / "b" / rel
            b_.parent.mkdir(parents=True, exist_ok=True)
            if not b.exists():
                assert not n.exists(), f"{rel} is new here and in the main tree"
                shutil.copy(m, b_)
            else:
                a_.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy(n, a_)
                r = subprocess.run(["git", "merge-file", "-p", m, b, n], capture_output=True)
                if r.returncode:
                    sys.exit(f"{rel}: {r.returncode} conflicts with the main tree")
                b_.write_bytes(r.stdout)
                if n.read_bytes() != b.read_bytes():
                    moved.append(str(rel))
            changed.append(str(rel))
    patch = subprocess.run(["git", "diff", "--no-index", "--no-prefix", "a", "b"], cwd=t, capture_output=True).stdout
    if "--merged" in sys.argv:
        shutil.copytree(t / "b", sys.argv[sys.argv.index("--merged") + 1], dirs_exist_ok=True)
OUT.parent.mkdir(parents=True, exist_ok=True)
OUT.write_bytes(patch)
r = subprocess.run(["git", "-C", R, "apply", "--check", OUT], capture_output=True, text=True)
print(f"{OUT.relative_to(R)}: {len(changed)} files, {patch.count(b'\n+') - patch.count(b'\n+++')} lines added, {patch.count(b'\n-') - patch.count(b'\n---')} removed")
print("changed in the main tree since the copy, merged:", ", ".join(moved) or "none")
print("git apply --check:", r.stderr.strip() or "clean")
