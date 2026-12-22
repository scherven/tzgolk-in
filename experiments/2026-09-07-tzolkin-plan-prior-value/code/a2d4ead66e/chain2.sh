#!/bin/bash
# RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a2d4ead66e3f44dc1.jsonl
# line 470, 2026-09-07T23:42:37.353Z (UTC); written by heredoc to $R/chain2.sh; version 1 of 1
# (scratchpad file, never committed)
R=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
while pgrep -f chain.sh >/dev/null || pgrep -f "planlab duel" >/dev/null; do sleep 20; done
echo "### p6 starting $(date +%H:%M:%S)"
bash $R/p6.sh
echo "### p6 done $(date +%H:%M:%S)"
