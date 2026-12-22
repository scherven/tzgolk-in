#!/bin/bash
# rustfmt every changed or new Rust file in the sweep worktree
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/cards-a || exit 1
(git diff --name-only; git ls-files --others --exclude-standard) | grep '\.rs$' | while read -r f; do
  rustfmt --edition 2021 "$f" 2>&1 | head -8
done
git status --short
