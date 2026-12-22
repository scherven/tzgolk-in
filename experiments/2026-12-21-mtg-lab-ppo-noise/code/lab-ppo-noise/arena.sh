# Copied verbatim from mtg/data.nosync/lab/ppo-noise/arena.sh on 2026-12-21 (uncommitted) for the experiment record.
#!/bin/bash
# arena.sh NAME A-SPEC B-SPEC [DEALS] [SEED] [PRIO]: queue a paired-deal arena on the cpu lane (same decks and command as the averaged-net arenas).
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in
python3.12 mtg/tools/lab_queue.py --lane cpu --prio ${6:-50} --add noise-arena-$1 --timeout 3600 --env MTG_FORMAT=set:FDN --env "MTG_HUMAN_DECKS={repo}/mtg/data.nosync/runs/bridge/decks/current.jsonl" -- mtg/data.nosync/lab/bin/mtg-play8 arena --a "$2" --b "$3" --deals ${4:-1500} --players 2 --threads "{threads}" --seed ${5:-12210} --quiet
