# Recovered verbatim from session transcript 4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl (Bash tool call at 2026-12-19T04:46:42.341Z UTC).
# Build of the fair-play binary (uncommitted phase_agent.rs edit at the time) and a 2-room probe.
cargo build -q --profile iter -p mtg-ai --bin mtg 2>&1 | grep -E "^error" -A5 | head; S=/private/tmp/claude-501/s/619014157578/scratchpad/phase; cp target.nosync/iter/mtg $S/mtg-fair; time $S/mtg-fair run --format set:FDN --agents "phase:hard:play=1*4,heuristic*4" --rooms 2 --seed 4242 --threads 2 --out $S/fairprobe.jsonl 2>&1 | tail -1
