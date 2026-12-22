# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-aee5cd089ea9a0723.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T10:42:49.300Z Bash -> $S/f4/drive.sh
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
cat > $S/f4/drive.sh <<'EOF'
#!/bin/bash
# drive.sh <jobfile> <parallel> <threads>  ; jobfile lines: name|spec|agent|games
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
JF=$1; P=${2:-6}; T=${3:-2}
while IFS='|' read -r n s a g; do
  [ -z "$n" ] && continue
  case "$n" in \#*) continue;; esac
  while [ "$(jobs -rp | wc -l)" -ge "$P" ]; do sleep 5; done
  $S/f4/nq.sh "$n" "$s" "$a" "$g" head $S/f3/evalab-p23 $T &
done < "$JF"
wait
echo "JOBFILE $JF ALLDONE $(date +%H:%M:%S)"
EOF
chmod +x $S/f4/drive.sh
nohup $S/f4/drive.sh $S/f4/n1.jobs 6 2 > $S/f4/n1.log 2>&1 &
sleep 25; cat $S/f4/n1.log; echo "--- running:"; ps -eo command | grep 'evalab-p23 --ab' | grep -v grep | grep -v 'time -p' | sed 's|.*--ab |--ab |;s|--out /private[^ ]*/ab/|--out |' | head -20