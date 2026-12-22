# Bash tool inputs (commands, inline scripts and code edits) recovered from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/ 70fd10a3-2358-434a-988c-466f8bf991fc.jsonl
# between 2026-12-05T21:58 and 2026-12-06T00:30 UTC (matching ['ppo.py --run ppo1', 'ppo.py --run ppo-e']); verbatim, in order. Paths under data/ are the data.nosync symlink. Code edits shown here were later committed (see the record).
# Never committed. Copied by the 2026-12-21 Wingspan backfill.

# ---- 2026-12-05T23:05:20 UTC ----
pgrep -f "ppo-smoke" >/dev/null && sleep 5; rm -rf data/runs/ppo-smoke && (nohup python3 train/ppo.py --run ppo1 --games 1000 --threads 10 --ent 0.01 --eval-every 25 --eval-pairs 50 >> data/runs/ppo1.out 2>&1 &); sleep 60; cat data/runs/ppo1/ppo.log; tail -2 data/runs/ppo1/log.jsonl | cut -c1-260

# ---- 2026-12-05T23:06:27 UTC ----
python3 - <<'EOF'
p='RUNS.md'; s=open(p).read()
i=s.index("| c4a |"); j=s.index("\n",i)
row="\n| ppo1 | core | 2 | PPO baseline (reports/Self play setups for board games.md, P2): pure self-play by sampling the policy, no search, from scratch. train/ppo.py + src/bin/ppo_collect.rs; checked every 25 iterations as an argmax policy vs their net (eval/) | not a ladder run: 1000 games/iteration, PPO clip 0.2, 3 epochs, entropy 0.01, GAE 0.95 on margin/100, score head as critic, 20% of games vs a past net (every 10th iteration); w256 b6 | 2026-12-05 |"
s=s[:j]+row+s[j:]
open(p,'w').write(s)
EOF
echo "- 2026-12-05 18:05: ppo1 started: train/ppo.py (PPO, policy sampling, no search, from scratch) with src/bin/ppo_collect.rs; ~12 s per 1000-game iteration; not supervised by train_forever/watchdog — restart with: nohup python3 train/ppo.py --run ppo1 >> data/runs/ppo1.out 2>&1 & (resumes from state.pt). Stop: kill -INT \$(cat data/runs/ppo1/ppo.pid)." >> ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/memory/training-campaign.md; tail -2 data/experiments/value-fit/log.txt

# ---- 2026-12-06T00:26:00 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan; python3 tools/explog.py add --id value-fit-c4a --tier 1 --hypothesis "c4a's value head is underfit (R2 0.72/0.86 in rounds 3/4 vs ceiling 0.98/1.00); more value weight, no dropout, per-game weighting, a bigger net or longer training will close the gap" --flag "train.py arms on c4a replay g0000-g0006, test g0007" --baseline "base 20k steps (= c4a settings)" --metric "R2 of real final margin by round (r1..r4)" --result "all arms 0.23/0.53/0.71/0.85 within 0.01 of base; drop0 slightly worse (0.22/0.51/0.69/0.83); long 60k 0.23/0.53/0.72/0.86" --ci 0.01 --threshold "+0.05 R2 in r3 or r4" --decision reject --note "Not capacity or optimisation: the fit is at the limit of the data/inputs. Value and score heads give identical R2. Gap to ceiling is about the information in the position encoding or the amount/diversity of data, not the training recipe." 2>&1 | tail -3
python3 tools/explog.py add --id ppo1-baseline --tier 1 --hypothesis "Policy-only PPO self-play (margin reward, no search) learns faster than MCTS self-play on Wingspan 2p core" --flag "train/ppo.py --run ppo1 --games 1000 --ent 0.01" --baseline "c4a: raw policy -29.1, 200-sim search -18.2 vs bmboucher net" --metric "argmax policy margin vs bmboucher net, 100 games" --result "-19.1 at iter 275 (275k games, ~1.4 h); -49.2 i25, -32.4 i100, -22.9 i200, -18.5 i225" --ci 2.9 --threshold "" --decision measured --note "Raw policy already matches c4a with 200-sim search; still climbing slowly" 2>&1 | tail -3

