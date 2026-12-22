#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a2d4ead66e3f44dc1.jsonl
# line 134, 2026-09-07T23:04:00.759Z (UTC); written by heredoc to /private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/run.sh; version 1 of 1
# (scratchpad file, never committed)
# One planlab duel arm. Resumable: --resume skips seeds already on file, so a
# killed run continues where it stopped instead of starting over.
set -u
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs
R=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/runs
mkdir -p "$R"
name=$1; shift
./target/release/planlab duel --out "$R/$name.jsonl" --resume "$@" 2>/dev/null \
  | grep -E "blocks |centred score|win rate|candidate score|verdict" \
  | sed "s|^|$name |"
