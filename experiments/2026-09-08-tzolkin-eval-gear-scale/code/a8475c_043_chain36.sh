# RECOVERED VERBATIM (not committed). Source: session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/subagents/agent-a8475c00f6a2bb5cd.jsonl
# Extracted from a Write tool call or a 'cat > FILE <<' heredoc in a Bash call; the next line gives the UTC timestamp and original path.
# Later in-place edits (Edit tool / sed) to this file are NOT reflected.
# 2026-09-08T09:39:56.026Z Bash -> $S/f3/chain36.sh
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad; cat > $S/f3/chain36.sh <<'EOF'
#!/bin/bash
S=/private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad
until grep -q ALLDONE $S/f3/wave34.log 2>/dev/null; do sleep 30; done
BIN=$S/f3/evalab-p19 GAMES=1600 AGENTS="mcts:256" RAYON_NUM_THREADS=3 $S/f3/run11.sh \
 'y_temple10@temple=1.0' 'y_temple14b@temple=1.45' 'y_board060@board=0.6' 'y_board050@board=0.5' \
 > $S/f3/wave36.log 2>&1
EOF
chmod +x $S/f3/chain36.sh; nohup $S/f3/chain36.sh >/dev/null 2>&1 & cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/rs && cat >> docs/FINDINGS-eval.md <<'EOF'

### F28d. Where the mass is now — `<scratch>/f3/terms_f28.txt`

`evalab --terms` on the landed evaluator, 3,000 turn roots x 4 seats:

```
        term      mean     mean|x|
      banked     2.132       3.889
 liquidation     3.459       3.459
        held     2.517       2.517
      temple    18.535      18.535
      engine     3.516       3.516
       board     3.171       3.171
    monument     0.159       0.159
      starve    -1.793       1.793
```

**`temple_outlook` is 18.5 points of a ~33-point estimate — five times the next
largest speculative term, and larger than every other one put together.** It is
also the term that drifts most through a turn (−1.33 to −3.86 in the depth
table). `TEMPLE_SCALE = 1.4` was fitted in F8/F9, two landings ago, against an
evaluator with a different `board`, a different `engine` and a `starvation_risk`
that forgave shortfalls. **It is the largest unexamined quantity in the file**
and the obvious next target; swept on the new table in `<scratch>/f3/ab/y_*`.

`monument_outlook` is **0.159**, a twentieth of the next smallest term. That is
the fifth independent statement that it does nothing, and it is now a statement
about the term's size rather than about a sweep of its scale: there is no
constant that makes 0.16 points matter. Delete it or rewrite it; measured as a
deletion in `<scratch>/f3/ab/zz_monu0*`.
EOF
echo ok; date +%H:%M