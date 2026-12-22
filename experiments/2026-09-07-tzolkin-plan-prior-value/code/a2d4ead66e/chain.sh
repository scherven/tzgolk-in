#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a2d4ead66e3f44dc1.jsonl
# line 333, 2026-09-07T23:35:48.027Z (UTC); written by heredoc to $R/chain.sh; version 1 of 1
# (scratchpad file, never committed)
# Sequential driver. A *script file* rather than an inline -c string, so
# `pgrep -f p1.sh` cannot match this process's own command line -- which is
# exactly how the first set of waiters ended up waiting on themselves.
R=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
wait_for () { while pgrep -f "$1" | grep -qv "^$$\$"; do sleep 15; done; }
wait_for p1.sh
wait_for pg.sh
for s in p2 p4 p3 p5; do
  echo "### $s starting $(date +%H:%M:%S)"
  bash $R/$s.sh
  echo "### $s done $(date +%H:%M:%S)"
done
