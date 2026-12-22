# Bash tool inputs (commands, inline scripts and code edits) recovered from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/ 70fd10a3-2358-434a-988c-466f8bf991fc.jsonl
# between 2026-12-07T02:50 and 2026-12-07T06:00 UTC (matching ['bird_value.py', 'ppo.py --run ppo4', 'native_birdlog']); verbatim, in order. Paths under data/ are the data.nosync symlink. Code edits shown here were later committed (see the record).
# Never committed. Copied by the 2026-12-21 Wingspan backfill.

# ---- 2026-12-07T03:03:11 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan; python3 - <<'EOF'
p='train/ppo.py'; s=open(p).read()
def rep(a,b,cnt=1):
    global s
    assert s.count(a)==cnt,(a,s.count(a)); s=s.replace(a,b)
rep("""           [--eval-every 25] [--eval-pairs 50] [--device mps] [--threads 12]
""","""           [--eval-every 25] [--eval-pairs 50] [--device mps] [--threads 12]
           [--players 2] [--sets core] [--eval-baseline SPEC]
""")
rep("""     margin / 100 at its last decision, V = predicted margin (score head).
     The value head is also trained (cross-entropy to sigmoid(margin/25)) so
     the net can still drive a search later.
  4. every --eval-every iterations: xarena, the argmax policy vs bmboucher's
     net (benchmark only, never training data), in the background.
""","""     margin / 100 at its last decision, V = predicted margin (score head).
     Margin = the seat's score minus the mean of the other seats' (2 players:
     the plain difference). The value head is also trained (cross-entropy to
     softmax over seats of score/25; 2 players: sigmoid(margin/25)) so the net
     can still drive a search later.
  4. every --eval-every iterations, in the background: 2 players: xarena, the
     argmax policy vs bmboucher's net (benchmark only, never training data);
     more players: arena, the argmax policy in one seat vs --eval-baseline in
     the others (centred score, seats rotated).
  5. more than 2 players: each iteration's bird log (ppo_collect birds-*.jsonl,
     per-seat dealt/kept/drawn/played birds and scores) is kept, gzipped, in
     birdlog/ for bird rankings (tools/bird_value.py).
""")
rep("""def gae(b: dict, v_margin: np.ndarray, lam: float):
    \"\"\"Per seat's own decision sequence in each game: reward = final margin /
    100 at its last decision. Returns (advantages, returns).\"\"\"
    real = (b["score"][:, 0] - b["score"][:, 1]) / 100.0
""","""def margin(score: np.ndarray, n_players: np.ndarray) -> np.ndarray:
    \"\"\"Relative-seat scores (mover = 0) -> mover's score minus the mean of the
    other present seats (2 players: score[0] - score[1]).\"\"\"
    present = np.arange(score.shape[1])[None, :] < n_players[:, None]
    others = (score * present).sum(1) - score[:, 0]
    return score[:, 0] - others / np.maximum(n_players - 1, 1)


def gae(b: dict, v_margin: np.ndarray, lam: float):
    \"\"\"Per seat's own decision sequence in each game: reward = final margin /
    100 at its last decision. Returns (advantages, returns).\"\"\"
    real = margin(b["score"], b["n_players"]) / 100.0
""")
rep("""def run_eval(run_dir: Path, it: int, net: Path, pairs: int, log: Path):
    \"\"\"xarena: argmax policy vs their net, detached (benchmark only).\"\"\"
    out = run_dir / "eval" / f"i{it:05d}.jsonl"
    if out.with_suffix(".summary.json").exists():
        return
    out.parent.mkdir(exist_ok=True)
""","""def run_eval(run_dir: Path, it: int, net: Path, pairs: int, log: Path, cfg: dict | None = None):
    \"\"\"xarena: argmax policy vs their net, detached (benchmark only); more
    than 2 players: arena vs cfg["eval_baseline"].\"\"\"
    out = run_dir / "eval" / f"i{it:05d}.jsonl"
    if out.with_suffix(".summary.json").exists():
        return
    out.parent.mkdir(exist_ok=True)
    if cfg and cfg.get("players", 2) > 2:
        cmd = [str(run_dir / "bin" / "arena"), "--candidate", f"policy:{net},blas=1", "--baseline", cfg["eval_baseline"],
               "--blocks", str(pairs), "--players", str(cfg["players"]), "--sets", cfg.get("sets", "core"),
               "--threads", "2", "--beta", "1", "--temp", "25", "--out", str(out)]
        with open(run_dir / "eval" / "arena.log", "a") as f:
            subprocess.Popen(cmd, cwd=ROOT, stdout=f, stderr=f, start_new_session=True)
        say(f"eval i{it:05d}: arena started ({pairs} blocks)", log)
        return
""")
rep("""    ap.add_argument("--seed", type=int, default=1)
""","""    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--players", type=int, default=2)
    ap.add_argument("--sets", default="core")
    ap.add_argument("--eval-baseline", default=None,
                    help="arena baseline SPEC for the eval when --players > 2")
""")
rep("""    for b in ("ppo_collect", "xarena"):""","""    for b in ("ppo_collect", "xarena", "arena"):""")
rep("""                   "--threads", str(a.threads), "--seed", str(cfg["seed"] * 1_000_003 + it)]""","""                   "--threads", str(a.threads), "--seed", str(cfg["seed"] * 1_000_003 + it),
                   "--players", str(cfg.get("players", 2)), "--sets", cfg.get("sets", "core")]""")
rep("""        real_m = (b["score"][:, 0] - b["score"][:, 1])
""","""        real_m = margin(b["score"], b["n_players"])
""")
rep("""                v_m[sl] = (sp[:, 0] - sp[:, 1]).cpu().numpy()""","""                v_m[sl] = margin(sp.cpu().numpy(), b["n_players"][sl])""")
rep("""        t_u = torch.from_numpy((1.0 / (1.0 + np.exp(-real_m / 25.0))).astype(np.float32))
""","""        # Value-head target: softmax over present seats of score/25 (2 players:
        # sigmoid(margin/25) on seat 0).
        z = np.where(seats, b["score"] / 25.0, -np.inf)
        z = np.exp(z - z.max(1, keepdims=True))
        t_u = torch.from_numpy((z / z.sum(1, keepdims=True)).astype(np.float32))
""")
rep("""                u = t_u[sl].to(dev)
                lv = F.log_softmax(vl[:, :2], dim=1)
                uloss = -(u * lv[:, 0] + (1 - u) * lv[:, 1]).mean()""","""                u = t_u[sl].to(dev)
                lv = F.log_softmax(vl.masked_fill(~ss, -1e9), dim=1)
                uloss = -(u * lv.masked_fill(~ss, 0)).sum(1).mean()""")
rep("""        shutil.rmtree(d)
        if it % 10 == 0 or it == 1:""","""        if cfg.get("players", 2) > 2:
            import gzip
            (run_dir / "birdlog").mkdir(exist_ok=True)
            bl = run_dir / "birdlog" / f"i{it - 1:05d}.jsonl.gz"
            with gzip.open(bl.with_name(bl.name + ".tmp"), "wt") as f:
                for bf in sorted(d.glob("birds-*.jsonl")):
                    f.write(bf.read_text())
            os.replace(bl.with_name(bl.name + ".tmp"), bl)
        shutil.rmtree(d)
        if it % 10 == 0 or it == 1:""")
rep("""            run_eval(run_dir, it, enet, cfg["eval_pairs"], log)""","""            run_eval(run_dir, it, enet, cfg["eval_pairs"], log, cfg)""")
open(p,'w').write(s)
EOF
grep -n "eval_baseline\|players" train/ppo.py | head

# ---- 2026-12-07T03:04:06 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan; mkdir -p data/runs/ppo4; cp data/runs/v2-core-c2c/nets/gen0025.safetensors data/runs/ppo4/eval-baseline-c2c-gen0025.safetensors; B="policy:$PWD/data/runs/ppo4/eval-baseline-c2c-gen0025.safetensors,blas=1"; nohup python3 train/ppo.py --run ppo4 --players 4 --sets core --width 512 --blocks 8 --games 500 --threads 12 --eval-baseline "$B" >> data/runs/ppo4.out 2>&1 &
sleep 150; tail -4 data/runs/ppo4.out; tail -2 data/runs/ppo4/log.jsonl | cut -c1-260

# ---- 2026-12-07T03:07:57 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan; python3 - <<'EOF'
p='tools/bird_value.py'; s=open(p).read()
s=s.replace("""random), with controls for the number of blind draws in each round. Each is
the value of that bird vs an average blind draw in that round.""","""random). Each is centred on the draw-weighted mean of its round, so it is
the value of that bird vs an average blind draw in that round (how many
cards a seat draws is its own choice and sits in that mean).""")
s=s.replace("""        # columns: dealt[nb], draw r0..r3 [4*nb], seat order dummies [np-1], blind-draw counts per round [4]
        self.k = n_birds * 5 + (n_players - 1) + 4""","""        # columns: dealt[nb], draw r0..r3 [4*nb], seat order dummies [np-1]
        self.k = n_birds * 5 + (n_players - 1)""")
s=s.replace("""            cnt = [0, 0, 0, 0]
            for b, r, src in seat["drawn"]:
                if src == 0:
                    cols.append(nb * (1 + r) + b); vals.append(1.0)
                    cnt[r] += 1""","""            for b, r, src in seat["drawn"]:
                if src == 0:
                    cols.append(nb * (1 + r) + b); vals.append(1.0)""")
s=s.replace("""            for r in range(4):
                if cnt[r]:
                    cols.append(nb * 5 + (n - 1) + r); vals.append(float(cnt[r]))
""","")
open(p,'w').write(s)
EOF
D=data/experiments/birdvalue-pilot; mkdir -p $D; python3 tools/bird_value.py collect --net $PWD/data/runs/v2-core-c2c/nets/gen0025.safetensors --games 20000 --dir $D/c2c-g25 --threads 6 2>&1 | tail -1; time python3 tools/bird_value.py rank --files $D/c2c-g25 --out pilot-c2c-g25 --show 8

# ---- 2026-12-07T03:10:15 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan; date +%T; tail -1 data/runs/ppo4/log.jsonl | cut -c1-40; pgrep -f "ppo.py --run ppo4" >/dev/null && echo running; tail -3 data/runs/ppo4/ppo.log

# ---- 2026-12-07T03:10:27 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan; python3 - <<'EOF'
p='RUNS.md'; L=open(p).read().split('\n')
i=max(k for k,l in enumerate(L) if l.startswith('| ppo-b4 '))
L.insert(i+1,"| ppo4 | core | 4 | 4-player core PPO for bird rankings (pure self-play): the agent whose games give the core bird values (tools/bird_value.py, randomised-deal regression). Bigger net for long-run accuracy | as ppo1 but --players 4 --width 512 --blocks 8 --games 500 (about ppo1's records per update), from scratch; margin = score minus mean of others, value head softmax(score/25) over seats; eval every 25 iterations: arena, argmax policy vs 3 seats of c2c gen 25's policy (eval-baseline-c2c-gen0025.safetensors); every iteration's bird log kept in birdlog/ | 2026-12-06 22:04 |")
open(p,'w').write('\n'.join(L))
EOF
python3 tools/explog.py add --id birdvalue-pilot --tier 1 --hypothesis "Randomised-deal regression (value of being dealt a bird at setup) resolves 4p core bird values with tens of thousands of games" --metric "spread (sd) of dealt values vs their 95% CI" --result 2.22 --ci 0.63 --decision accept --n 20000 --note "Pilot: 20k 4p core games of c2c gen 25's policy in every seat (tools/bird_value.py collect/rank, data/experiments/birdvalue-pilot). Dealt values span +9.6 (Eastern Kingbird) to -2.2 (Canada Goose), sd 2.2 pt; median 95% CI +-0.63; reliability ~0.98. Blind-draw values per round are noisier (CI ~1.4-1.7, sd 2.1 in round 1 down to 0.7 in round 4). Seat order vs first player: +0.1, +0.3, -0.6. This agent is weak; the ranking itself is for ppo4." | tail -1
cat >> /Users/simonchervenak/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/memory/training-campaign.md <<'EOF'
- 2026-12-06 22:04: user's END GOAL = ranking of birds for 4-player core (2p doesn't matter). Started ppo4 (4p core PPO, 512x8, 500 games/iter, from scratch, eval vs c2c gen25 policy via arena). Bird ranking method: tools/bird_value.py = regression of seat margin on setup-dealt birds (random deal -> causal), game-clustered CIs; ppo_collect writes per-seat bird log (birds-*.jsonl; --birds-only for big ranking runs); ppo4 keeps birdlog/iNNNNN.jsonl.gz. Pilot (c2c policy, 20k games): value sd 2.2 vs CI +-0.63. Plan: stability windows over training, then a large dedicated run with the final net.
EOF

# ---- 2026-12-07T03:10:30 UTC ----
cd /Users/simonchervenak/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/memory; python3 - <<'EOF'
p='MEMORY.md'; s=open(p).read()
s=s.replace("- [Training campaign](training-campaign.md) — self-play ladder run by train_forever supervisor; small net converging ~gen25, MAIN swap (--size main, from-scratch retrain) prepared and smoke-tested","- [Training campaign](training-campaign.md) — END GOAL: 4-player core bird ranking (2p irrelevant); ppo4 run + tools/bird_value.py; history of ladder/PPO runs")
open(p,'w').write(s)
EOF
grep -n "Training campaign" MEMORY.md

# ---- 2026-12-07T04:27:08 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan; D=data/experiments/birdvalue-bmb; rm -f $D/test*.jsonl; PY=~/Documents/GitHub/ext.nosync/bmboucher-wingspan/.venv/bin/python
cat > $D/run.sh <<EOF
#!/bin/bash
# bmboucher's net, greedy, self-play in their engine, 2 players: bird log for
# tools/bird_value.py. 6 processes, 100k games; resumable (rerun). Stop: pkill -INT -f native_birdlog
cd "\$(dirname "\$0")/../../.."
for k in 0 1 2 3 4 5; do
  $PY -I tools/xbridge/native_birdlog.py --games 100000 --players 2 --shard \$k --shards 6 --ids $D/ids.json --out $D/games-\$k.jsonl 2>> $D/log.txt &
done
wait
echo done >> $D/log.txt
EOF
chmod +x $D/run.sh; nohup $D/run.sh > /dev/null 2>&1 &
D2=data/experiments/birdvalue-ppo1; mkdir -p $D2; python3 tools/bird_value.py collect --net $PWD/data/runs/ppo1/nets/i03230.safetensors --games 200000 --players 2 --dir $D2/i3230 --threads 4 2>&1 | tail -1; wc -l $D/games-*.jsonl | tail -1

# ---- 2026-12-07T05:00:11 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan; tail -3 data/experiments/birdvalue-bmb/log.txt; nohup data/experiments/birdvalue-bmb/run.sh > /dev/null 2>&1 &
sleep 2; pgrep -f native_birdlog | wc -l; pgrep -f "ppo.py --run ppo4" >/dev/null && echo ppo4 running; tail -1 data/runs/ppo4/log.jsonl | cut -c1-20

# ---- 2026-12-07T05:00:17 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan; nohup python3 tools/bird_value.py collect --net $PWD/data/runs/ppo1/nets/i03230.safetensors --games 150000 --players 2 --dir data/experiments/birdvalue-ppo1/i3230-b --seed 8 --threads 4 > data/experiments/birdvalue-ppo1/collect-b.log 2>&1 &
python3 tools/bird_value.py rank --files data/experiments/birdvalue-ppo1/i3230 --players 2 --out ppo1-2p-partial --show 5

# ---- 2026-12-07T05:02:25 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan; python3 - <<'EOF'
p='tools/bird_value.py'; s=open(p).read()
def rep(a,b):
    global s
    assert s.count(a)==1,a; s=s.replace(a,b)
rep("""    python3 tools/bird_value.py stability --run ppo4 --windows 500-700,700-900
""","""    python3 tools/bird_value.py stability --run ppo4 --windows 500-700,700-900
    python3 tools/bird_value.py compare NAME NAME ... [old:v2-core-c2c/gen0025]
    python3 tools/bird_value.py watch --run ppo4 [--every 100] [--refs NAME,...]

compare: rank agreement (Spearman) between saved rankings (data/birdrank/value/
NAME.json; old:RUN/NET = the earlier search-preference rating's "overall"),
the top-20 overlap, and within each ranking how well the agent's own keep
rate follows the measured value.

watch: the development of a run's ranking. Every --every iterations of the
run's bird log, ranks that window alone (NAME-iA-B) and appends a row to
data/birdrank/value/RUN-timeline.jsonl and .md: games, noise, agreement with
the previous window and with --refs, keep-vs-value agreement, the top 10.
Checks every 10 minutes; Ctrl-C stops between windows (finished windows stay).
""")
rep("""def cmd_rank(a) -> int:
    files = files_of(a.files) if a.files else run_files(a.run, a.lo, a.hi)""","""def cmd_rank(a) -> int:
    files = files_of(a.files) if a.files else run_files(a.run, a.lo, a.hi)
    return rank_files(files, a)


def rank_files(files, a) -> int:""")
s=s.replace("""def spearman(x, y) -> float:""","""def load_rank(name: str) -> dict:
    \"\"\"{bird id: value} of a saved ranking; old:RUN/NET = the earlier composite.\"\"\"
    if name.startswith("old:"):
        d = json.loads((ROOT / "data" / "birdrank" / name[4:] / "ranking.json").read_text())
        return {int(k): v["overall"] for k, v in d["birds"].items()}
    d = json.loads((OUT / f"{name}.json").read_text())
    return {r["id"]: r["dealt"] for r in d["birds"]}


def agreement(a: dict, b: dict) -> tuple[float, int]:
    ids = sorted(set(a) & set(b))
    top_a = set(sorted(ids, key=lambda k: -a[k])[:20]); top_b = set(sorted(ids, key=lambda k: -b[k])[:20])
    return spearman([a[k] for k in ids], [b[k] for k in ids]), len(top_a & top_b)


def keep_agreement(name: str) -> float | None:
    if name.startswith("old:"):
        return None
    d = json.loads((OUT / f"{name}.json").read_text())["birds"]
    return spearman([r["dealt"] for r in d], [r["keep"] for r in d])


def cmd_compare(a) -> int:
    rs = {n: load_rank(n) for n in a.names}
    w = max(len(n) for n in a.names)
    print("Spearman (top-20 overlap) between rankings")
    print(" " * w + "".join(f"  {n[:14]:>14s}" for n in a.names))
    for x in a.names:
        cells = []
        for y in a.names:
            if x == y:
                cells.append(f"  {'—':>14s}")
            else:
                r, o = agreement(rs[x], rs[y])
                cells.append(f"  {r:8.2f} ({o:2d})")
        print(f"{x:{w}s}" + "".join(cells))
    print("\\nwithin each ranking: Spearman of the agent's keep rate vs the measured dealt value")
    for n in a.names:
        k = keep_agreement(n)
        if k is not None:
            print(f"  {n:{w}s} {k:5.2f}")
    return 0


def cmd_watch(a) -> int:
    import signal
    import time
    stop = {"n": 0}
    signal.signal(signal.SIGINT, lambda *_: stop.__setitem__("n", 1))
    refs = [r for r in (a.refs or "").split(",") if r]
    tl = OUT / f"{a.run}-timeline.jsonl"
    OUT.mkdir(parents=True, exist_ok=True)
    while not stop["n"]:
        have = {int(f.name[1:6]) for f in (ROOT / "data" / "runs" / a.run / "birdlog").glob("i*.jsonl.gz")}
        rows = [json.loads(l) for l in open(tl)] if tl.exists() else []
        done = {r["from"] for r in rows}
        k = 0
        while not stop["n"]:
            lo, hi = k * a.every, (k + 1) * a.every
            if hi - 1 not in have:
                break
            k += 1
            if lo in done:
                continue
            name = f"{a.run}-i{lo:05d}-{hi:05d}"
            ns = argparse.Namespace(files=None, run=a.run, lo=lo, hi=hi, sets=a.sets, players=a.players, out=name, show=0)
            rank_files(run_files(a.run, lo, hi), ns)
            cur = load_rank(name)
            meta = json.loads((OUT / f"{name}.json").read_text())
            row = {"from": lo, "to": hi, "name": name, "made": time.strftime("%F %T"), "games": meta["meta"]["games"],
                   "median_ci95": meta["meta"]["median_dealt_ci95"], "keep_vs_value": round(keep_agreement(name), 3),
                   "top10": [r["name"] for r in meta["birds"][:10]]}
            if rows:
                r, o = agreement(load_rank(rows[-1]["name"]), cur)
                row["vs_previous"] = {"spearman": round(r, 3), "top20_overlap": o}
            for ref in refs:
                try:
                    r, o = agreement(load_rank(ref), cur)
                    row.setdefault("vs_refs", {})[ref] = {"spearman": round(r, 3), "top20_overlap": o}
                except FileNotFoundError:
                    pass
            # Agent strength at the end of the window, when the run evaluated there.
            ev = ROOT / "data" / "runs" / a.run / "eval" / f"i{hi:05d}.summary.json"
            if ev.exists():
                e = json.loads(ev.read_text())
                row["eval_points"] = round(e.get("points_vs_baseline", float("nan")), 2)
            with open(tl, "a") as f:
                f.write(json.dumps(row) + "\\n")
            rows.append(row)
            write_timeline_md(a.run, rows, refs)
            print(f"{time.strftime('%T')} {name}: {row['games']} games, ±{row['median_ci95']}, "
                  f"vs previous {row.get('vs_previous', {}).get('spearman')}", flush=True)
        for _ in range(60):
            if stop["n"]:
                break
            time.sleep(10)
    print("bird_value watch: stopped")
    return 0


def write_timeline_md(run: str, rows: list, refs: list):
    with open(OUT / f"{run}-timeline.md", "w") as f:
        f.write(f"# {run}: bird ranking as training goes\\n\\nEach row ranks one window of training games alone. "
                "Spearman = rank agreement (1 = same order); (n) = top-20 overlap.\\n\\n")
        f.write("| iterations | games | ± (median 95%) | eval pts | vs previous | " + " | ".join(f"vs {r}" for r in refs)
                + " | keep vs value | top 5 |\\n|" + "---|" * (6 + len(refs)) + "\\n")
        for r in rows:
            vp = r.get("vs_previous"); vr = r.get("vs_refs", {})
            cells = [f"{vr[x]['spearman']:.2f} ({vr[x]['top20_overlap']})" if x in vr else "" for x in refs]
            f.write(f"| {r['from']}–{r['to']} | {r['games']} | {r['median_ci95']:.2f} | {r.get('eval_points', '')} | "
                    + (f"{vp['spearman']:.2f} ({vp['top20_overlap']})" if vp else "") + " | " + " | ".join(cells)
                    + f" | {r['keep_vs_value']:.2f} | {', '.join(r['top10'][:5])} |\\n")


def spearman(x, y) -> float:""")
rep("""    a = ap.parse_args()
    return {"rank": cmd_rank, "stability": cmd_stability, "collect": cmd_collect}[a.cmd](a)""","""    m = sub.add_parser("compare")
    m.add_argument("names", nargs="+")
    w = sub.add_parser("watch")
    w.add_argument("--run", required=True); w.add_argument("--every", type=int, default=100)
    w.add_argument("--refs", default=""); w.add_argument("--players", type=int, default=4)
    w.add_argument("--sets", default="core")
    a = ap.parse_args()
    return {"rank": cmd_rank, "stability": cmd_stability, "collect": cmd_collect,
            "compare": cmd_compare, "watch": cmd_watch}[a.cmd](a)""")
open(p,'w').write(s)
EOF
python3 tools/bird_value.py compare pilot-c2c-g25 ppo1-2p-partial old:v2-core-c2c/gen0025

# ---- 2026-12-07T05:02:29 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan; nohup python3 tools/bird_value.py watch --run ppo4 --every 100 --refs pilot-c2c-g25,ppo1-2p,bmb-2p,old:v2-core-c2c/gen0025 >> data/birdrank/value/ppo4-watch.log 2>&1 &
echo $! > data/birdrank/value/ppo4-watch.pid; sleep 90; cat data/birdrank/value/ppo4-watch.log; cat data/birdrank/value/ppo4-timeline.md

# ---- 2026-12-07T05:04:25 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan; for i in $(seq 1 20); do pgrep -f "bird_value.py watch" >/dev/null || break; sleep 5; done; pgrep -f "bird_value.py watch" || echo stopped; tail -2 data/birdrank/value/ppo4-watch.log | cut -c1-150
nohup python3 tools/bird_value.py watch --run ppo4 --every 100 --refs pilot-c2c-g25,ppo1-2p,bmb-2p,old:v2-core-c2c/gen0025 >> data/birdrank/value/ppo4-watch.log 2>&1 &
echo $! > data/birdrank/value/ppo4-watch.pid; sleep 60; tail -3 data/birdrank/value/ppo4-watch.log | cut -c1-200; tail -3 data/birdrank/value/ppo4-timeline.md

# ---- 2026-12-07T05:15:39 UTC ----
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/wingspan; nohup bash -c 'until grep -q "^done" data/experiments/birdvalue-bmb/log.txt; do sleep 120; done; python3 tools/bird_value.py rank --files data/experiments/birdvalue-bmb --players 2 --out bmb-2p --show 0 > data/experiments/birdvalue-bmb/rank.log 2>&1' > /dev/null 2>&1 &
python3 tools/explog.py add --id birdvalue-refs --tier 1 --hypothesis "Strong independent agents agree on dealt-bird values; earlier rankings serve as references for ppo4's" --metric "Spearman / top-20 overlap of dealt values" --result 0.54 --decision info --n 200647 --note "ppo1-2p: 200k 2p core games of ppo1 i3230 (+-0.27 per bird); top: Franklin's Gull +14.9, Killdeer +14.0, Common/Chihuahuan Raven ~+10. bmb-2p: bmboucher's net, greedy, 2p self-play in their engine (tools/xbridge/native_birdlog.py; their net is 2-player only, its encoder rejects 4p), 100k games running (12k so far, +-1.1). ppo1 vs bmb at 12k: Spearman 0.54, top-20 overlap 17/20: the two strongest 2p agents agree on the top. Old c2c composite ranking (search preferences) agrees with neither (0.23 / 0.08). ppo4 watcher: bird_value.py watch ranks each 100-iteration window (data/birdrank/value/ppo4-timeline.md); i100-200 vs ppo1-2p 0.63." | tail -1
echo "- 2026-12-07 00:10: bird ranking refs: ppo1-2p (200k games), bmb-2p (bmboucher 2p only — their encoder rejects 4p; 100k games running, data/experiments/birdvalue-bmb, auto-ranks to bmb-2p when done), pilot-c2c-g25, old composite. ppo1 vs bmb top-20 overlap 17/20. ppo4 snapshot watcher: bird_value.py watch (pid in data/birdrank/value/ppo4-watch.pid), timeline at data/birdrank/value/ppo4-timeline.md." >> /Users/simonchervenak/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/memory/training-campaign.md

