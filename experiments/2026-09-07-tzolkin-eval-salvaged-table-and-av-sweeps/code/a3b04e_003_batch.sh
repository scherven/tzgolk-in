# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a3b04e991bee6808b.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-07T22:41:53.586Z Bash -> lab/batch.sh
SP=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad; cd $SP/evalx; cat > lab/batch.sh <<'EOF'
#!/bin/bash
# Sequential variant sweep: patch, build, A/B, next.  Sequential because every
# variant shares one `src/eval.rs` and one target dir.
#   lab/batch.sh <agent> <games> <listfile>
# Each line of <listfile> is "<tag> <variant...>".  A tag whose out file already
# has the full block count is skipped, so a kill and a restart lose nothing.
set -u
cd "$(dirname "$0")/.."
agent=$1; games=$2; list=$3
want=$(( games / 4 ))
mkdir -p out
while read -r tag rest; do
  [ -z "$tag" ] && continue
  case "$tag" in \#*) continue;; esac
  have=$(wc -l < "out/$tag.jsonl" 2>/dev/null || echo 0)
  if [ "$have" -ge "$want" ]; then echo "[skip] $tag ($have blocks)"; continue; fi
  echo "[run ] $tag <- $rest"
  python3 lab/patch.py $rest > /dev/null || { echo "[FAIL patch] $tag"; continue; }
  if cargo build --release --bin evalab 2>&1 | grep -q '^error'; then
    echo "[FAIL build] $tag"; continue
  fi
  ./target/release/evalab --ab --agent "$agent" --games "$games" \
      --out "out/$tag.jsonl" --resume 2>/dev/null | tail -6 | sed "s/^/[$tag] /"
  echo "[done] $tag $(wc -l < out/$tag.jsonl) blocks  $(date +%H:%M:%S)"
done < "$list"
echo "BATCH COMPLETE $(date +%H:%M:%S)"
EOF
chmod +x lab/batch.sh
cat > lab/dec.list <<'EOF'
dec-n_tik n_tik
dec-n_pal n_pal
dec-n_yax n_yax
dec-n_uxm n_uxm
dec-n_chi n_chi
dec-scale1.32 scale1.32
dec-scale1.56 scale1.56
dec-nogates nogates
dec-tabletempo table TEMPO_PER_ROUND=1.6
dec-tablediff table diff
EOF
echo ok