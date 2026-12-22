#!/usr/bin/env bash
# The per-track research-shape experiment. docs/FINDINGS-track-shape.md
#
#   ./run.sh check      patches apply, tables agree, working tree clean   (no games)
#   ./run.sh build      pristine archive + harness.patch -> a pinned binary (no games)
#   ./run.sh all        check, build, then every arm in the registered order
#   ./run.sh run ARM N  one arm, N blocks, resumable
#   ./run.sh status     what is on disk
#
# ONE COMMAND STARTS THE WHOLE THING:
#
#   /private/tmp/.../scratchpad/ts/run.sh all
#
# Two standing rules, both of which this script enforces rather than asks for:
#
#  1. THE WORKING TREE IS NEVER PATCHED. Every build happens inside
#     `$WORK/tree`, a `git archive` of the pinned rev plus the one file this
#     workstream owns. `src/eval.rs` in the repo is never written to, so there
#     is no "revert" step that can be forgotten or interrupted.
#  2. ONE WRITER PER --out FILE. `bin/trackrace` takes a pid lock beside its
#     output and refuses a second writer (FINDINGS-eval.md F52a: a pkill left
#     an xargs alive and two processes appended to one file).
set -uo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO="/Users/simonchervenak/Documents/GitHub/tzgolk-in"
WORK="$HERE"
TREE="$WORK/tree"
TARGET="$WORK/target-harness"
BIN="$WORK/bin"
OUT="$WORK/out"
LOGS="$WORK/logs"
PATCHES="$WORK/patches"
PIN="$(cat "$WORK/PINNED_REV")"

# ---- the registered programme ------------------------------------------
# arm      blocks  agent                             why
#
# The order is the cut order read backwards: everything below a line can be
# dropped without invalidating what is above it. NEVER cut null, both, mirror.
AGENT_DECIDES="mcts:2048:heuristic:cp=0.06"
AGENT_CONFIRM="mcts:8192:heuristic:deeper"
CONC="${TRACKRACE_CONC:-4}"
SEED0=4000000

PROGRAMME=(
  "head    100  $AGENT_DECIDES   platform check: the null is not assumed, it is measured"
  "both    400  $AGENT_DECIDES   the primary arm: redistribute AND delete the lvl==2 step"
  "mirror  400  $AGENT_DECIDES   the anti-shape control; without it the primary arm is uninterpretable"
  "redist  400  $AGENT_DECIDES   decomposition: the redistribution alone"
  "nostep2 400  $AGENT_DECIDES   decomposition: deleting the lvl==2 step alone"
  "step2x  200  $AGENT_DECIDES   anti-control for nostep2: double the step instead"
)
# Run by hand, on the winner only, once the above has decided:
#   ./run.sh run <winner> 200 "$AGENT_CONFIRM"

say() { printf '\n=== %s ===\n' "$*"; }
die() { printf '\nFATAL: %s\n' "$*" >&2; exit 1; }

# =======================================================================
cmd_check() {
  say "check: HEAD, working tree, patches, tables"
  local head
  head="$(git -C "$REPO" rev-parse HEAD)"
  echo "pinned rev : $PIN"
  echo "repo HEAD  : $head"
  [ "$head" = "$PIN" ] || echo "WARNING: HEAD has moved since the pin. Patches are diffed against \$PIN; re-run gen.py if they no longer apply."

  echo
  echo "-- src/eval.rs in the working tree must be untouched --"
  if [ -n "$(git -C "$REPO" diff --name-only -- rs/src/eval.rs)" ]; then
    die "rs/src/eval.rs is dirty. This experiment never edits it; something else did."
  fi
  echo "git diff rs/src/eval.rs : EMPTY  (clean)"

  echo
  echo "-- every patch applies to HEAD, and is left unapplied --"
  local p ok=1
  for p in "$PATCHES"/*.patch; do
    if git -C "$REPO" apply --check "$p" 2>/dev/null; then
      printf '  %-22s applies clean\n' "$(basename "$p")"
    else
      printf '  %-22s DOES NOT APPLY\n' "$(basename "$p")"; ok=0
    fi
  done
  [ "$ok" = 1 ] || die "at least one patch does not apply to HEAD"
  if [ -n "$(git -C "$REPO" diff --name-only -- rs/src/eval.rs)" ]; then
    die "rs/src/eval.rs became dirty during --check. That must never happen."
  fi
  echo "  git diff rs/src/eval.rs after all checks : EMPTY"

  echo
  echo "-- the twelve constants agree in all three places --"
  # (1) bin/trackrace's table, (2) harness.patch, (3) each landing patch.
  python3 "$WORK/tables.py" || die "table cross-check failed"
}

# =======================================================================
cmd_build() {
  say "build: pristine archive of $PIN + harness.patch -> $BIN/trackrace-harness"
  rm -rf "$TREE"
  mkdir -p "$TREE" "$BIN" "$OUT" "$LOGS"
  git -C "$REPO" archive "$PIN" | tar -x -C "$TREE" || die "git archive failed"
  # The one file this workstream owns. Untracked, so the archive has no copy.
  cp "$REPO/rs/src/bin/trackrace.rs" "$TREE/rs/src/bin/trackrace.rs" || die "no trackrace.rs"
  echo "$PIN" > "$TREE/PINNED_REV"

  # `git apply` wants a repo; the archive is not one, so use plain patch(1).
  ( cd "$TREE" && patch -p1 --batch --forward < "$PATCHES/harness.patch" >/dev/null ) \
    || die "harness.patch did not apply inside the archive"
  echo "harness.patch applied inside $TREE (NOT in the repo)"

  ( cd "$TREE/rs" && CARGO_TARGET_DIR="$TARGET" RUSTFLAGS="--cfg trackarm" \
      cargo build --release --bin trackrace ) || die "harness build failed"
  cp "$TARGET/release/trackrace" "$BIN/trackrace-harness" || die "no binary"

  # And a HEAD-only build, for the null run and as a second opinion.
  ( cd "$REPO/rs" && CARGO_TARGET_DIR="$WORK/target" \
      cargo build --release --bin trackrace ) || die "HEAD build failed"
  cp "$WORK/target/release/trackrace" "$BIN/trackrace-head" || die "no HEAD binary"

  {
    echo "built            $(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "pinned rev       $PIN"
    echo "tree             $TREE  (git archive of \$PIN + src/bin/trackrace.rs + harness.patch)"
    echo "rustc            $(rustc --version)"
    echo "harness binary   $BIN/trackrace-harness"
    echo "  sha256         $(shasum -a 256 "$BIN/trackrace-harness" | cut -d' ' -f1)"
    echo "head binary      $BIN/trackrace-head"
    echo "  sha256         $(shasum -a 256 "$BIN/trackrace-head" | cut -d' ' -f1)"
    for p in "$PATCHES"/*.patch; do
      echo "patch            $(basename "$p")  sha256 $(shasum -a 256 "$p" | cut -d' ' -f1)"
    done
    echo "trackrace.rs     sha256 $(shasum -a 256 "$REPO/rs/src/bin/trackrace.rs" | cut -d' ' -f1)"
  } > "$BIN/PROVENANCE"
  cat "$BIN/PROVENANCE"

  say "self-checks on the pinned binary (no measurement games)"
  "$BIN/trackrace-harness" --table | tail -1
  echo
  echo "-- the arms are not no-ops: eval::heuristic under each, one position, no games --"
  "$BIN/trackrace-harness" --probe | tee "$LOGS/probe.txt"
  echo

  # `heuristic:8`, not `heuristic:full`: `Candidates::All` goes through
  # `eval::rank_all_within` under a 2,500 ms WALL-CLOCK budget
  # (`eval::FULL_BUDGET`) and falls back to sampled top-ups when it trips, so on
  # a loaded machine two runs of one seed can diverge. That is R17.5's known
  # noise and it is not a property of this driver. `Candidates::Sampled` draws
  # from the passed rng and has no deadline, so it is reproducible.
  "$BIN/trackrace-harness" --verify 6 --agent heuristic:8 > "$LOGS/verify-harness.txt" \
    || die "harness --verify disagreed with record::play_game"
  "$BIN/trackrace-head"    --verify 6 --agent heuristic:8 > "$LOGS/verify-head.txt" \
    || die "HEAD --verify disagreed with record::play_game"
  tail -1 "$LOGS/verify-harness.txt"

  # THE check that matters: arm 0 in the patched binary must play the same
  # games as the unpatched one, score for score.
  if diff -q "$LOGS/verify-harness.txt" "$LOGS/verify-head.txt" >/dev/null; then
    echo "arm 0 == HEAD: the two binaries produce identical scores on every seed."
  else
    diff "$LOGS/verify-harness.txt" "$LOGS/verify-head.txt" | head
    die "arm 0 is NOT bit-identical to HEAD. The harness has changed the null."
  fi
}

# =======================================================================
cmd_run() {
  local arm="$1" blocks="$2" agent="${3:-$AGENT_DECIDES}"
  local bin="$BIN/trackrace-harness"
  [ "$arm" = head ] && bin="$BIN/trackrace-head"
  [ -x "$bin" ] || die "no $bin — run ./run.sh build first"
  local tag; tag="$arm-$(echo "$agent" | tr ':,/' '___')"
  local out="$OUT/$tag.jsonl"
  say "arm $arm, $blocks blocks, $agent -> $out"
  "$bin" --arm "$arm" --agent "$agent" --blocks "$blocks" --seed "$SEED0" \
         --concurrency "$CONC" --resume --out "$out" 2>&1 | tee -a "$LOGS/$tag.log"
}

cmd_all() {
  cmd_check || exit 1
  cmd_build || exit 1
  local line arm blocks agent why
  for line in "${PROGRAMME[@]}"; do
    arm=$(awk '{print $1}' <<<"$line")
    blocks=$(awk '{print $2}' <<<"$line")
    why=$(awk '{$1="";$2="";$3="";print}' <<<"$line" | sed 's/^ *//')
    say "PROGRAMME: $arm  ($why)"
    cmd_run "$arm" "$blocks" "$AGENT_DECIDES"
    python3 "$WORK/an.py" "$OUT" || true
  done
  say "done. Final read:"
  python3 "$WORK/an.py" "$OUT"
}

cmd_status() {
  say "on disk"
  ls -la "$OUT" 2>/dev/null
  echo
  for f in "$OUT"/*.jsonl; do
    [ -e "$f" ] || continue
    printf '%-40s %6d blocks\n' "$(basename "$f")" "$(wc -l < "$f")"
  done
  echo
  python3 "$WORK/an.py" "$OUT" 2>/dev/null || echo "(no data yet)"
}

case "${1:-}" in
  check)  cmd_check ;;
  build)  cmd_build ;;
  run)    shift; cmd_run "$@" ;;
  all)    cmd_all ;;
  status) cmd_status ;;
  *) sed -n '2,30p' "${BASH_SOURCE[0]}" ;;
esac
