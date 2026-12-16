#!/bin/bash
# Branch a ladder run: NEW starts where SRC stopped, with the same pinned
# binaries, ledger, nets and replay (hard links, no extra disk), and its own
# config overrides. Only the overrides differ, so the branch measures them.
#
#   tools/branch_run.sh SRC NEW key=value [key=value ...]
#
# SRC must be stopped (no live supervisor). Rerunnable: an existing NEW is refused.
set -euo pipefail
cd "$(dirname "$0")/.."
SRC="data/runs/$1"; NEW="data/runs/$2"; shift 2
if [ -e "$NEW" ]; then echo "branch_run: $NEW exists" >&2; exit 1; fi
if [ -e "$SRC/supervisor.pid" ] && kill -0 "$(cat "$SRC/supervisor.pid")" 2>/dev/null; then
  echo "branch_run: $SRC supervisor is still running" >&2; exit 1
fi
mkdir -p "$NEW"
cp -p "$SRC/config.json" "$SRC/ledger.jsonl" "$NEW/"
cp -Rp "$SRC/bin" "$NEW/bin"
cp -Rl "$SRC/nets" "$NEW/nets"
cp -Rl "$SRC/replay" "$NEW/replay"
# Earlier generations' external results carry over (same nets, same spec).
if [ -d "$SRC/xarena" ]; then
  mkdir -p "$NEW/xarena"
  cp -p "$SRC"/xarena/gen*.jsonl "$SRC"/xarena/gen*.summary.json "$NEW/xarena/" 2>/dev/null || true
fi
SETS=()
for kv in "$@"; do SETS+=(--set "$kv"); done
python3 tools/ladder.py config --run "$(basename "$NEW")" "${SETS[@]}" > /dev/null
echo "{\"branched_from\": \"$(basename "$SRC")\", \"at_gen\": $(python3 -c "import json;print(max(json.loads(l)['gen'] for l in open('$SRC/ledger.jsonl') if l.strip()))"), \"overrides\": \"$*\", \"when\": \"$(date '+%F %T')\"}" > "$NEW/BRANCH.json"
cat "$NEW/BRANCH.json"
