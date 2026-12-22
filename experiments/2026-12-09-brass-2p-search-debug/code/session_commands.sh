# Source: Claude Code session transcript d34fba56-b6c0-41b4-8a8f-9cf02094f368.jsonl
# (~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/), Bash tool calls copied verbatim.
# What: 2p search debugging: normalisation/lookahead variants, value-head check (vcheck.py), search vs pilot-a
# Timestamps are UTC (local time = UTC-5). Scratchpad paths under /private/tmp no longer exist.
# These commands were never committed; committed tools they call are cited in the README.

# ---- 2026-12-09T14:15:51Z  tool_use toolu_01C81eevM2VwcQQ5rN3Fng6i
python3 - <<'EOF'
p='src/search.rs'; t=open(p).read()
old='''    /// Cap on decisions played inside one simulation (safety).
    pub max_depth: usize,
}

impl Default for SearchCfg {
    fn default() -> Self {
        SearchCfg { sims: 64, k: 16, c_visit: 50.0, c_scale: 1.0, max_depth: 400 }
    }
}'''
new='''    /// Cap on decisions played inside one simulation (safety).
    pub max_depth: usize,
    /// How q enters sigma: 0 = the paper's min-max over the root's visited
    /// q (the best and worst always span [0, 1], however small the gap);
    /// > 0 = q / norm_scale (score units), so a gap counts by its size.
    pub norm_scale: f32,
    /// Common random numbers: all candidates of a root are simulated in the
    /// same sampled worlds, so their q differ by the action, not the luck.
    pub same_worlds: bool,
    /// Play every simulation to the end of the game (exact scores) instead
    /// of stopping at the mover's next turn and using the value head.
    pub to_end: bool,
}

impl Default for SearchCfg {
    fn default() -> Self {
        SearchCfg { sims: 64, k: 16, c_visit: 50.0, c_scale: 1.0, max_depth: 400, norm_scale: 0.0, same_worlds: false, to_end: false }
    }
}

impl SearchCfg {
    /// Parse `SIMS[,K]` or `key=value,...` (keys: sims, k, cv, cs, norm,
    /// same, end), on top of the defaults.
    pub fn parse(s: &str) -> Result<SearchCfg, String> {
        let mut c = SearchCfg::default();
        for (i, part) in s.split(',').filter(|p| !p.is_empty()).enumerate() {
            let (k, v) = match part.split_once('=') {
                Some(kv) => kv,
                None => (if i == 0 { "sims" } else { "k" }, part),
            };
            let bad = || format!("bad search option {part:?}");
            match k {
                "sims" => c.sims = v.parse().map_err(|_| bad())?,
                "k" => c.k = v.parse().map_err(|_| bad())?,
                "cv" => c.c_visit = v.parse().map_err(|_| bad())?,
                "cs" => c.c_scale = v.parse().map_err(|_| bad())?,
                "norm" => c.norm_scale = v.parse().map_err(|_| bad())?,
                "same" => c.same_worlds = v == "1",
                "end" => c.to_end = v == "1",
                _ => return Err(bad()),
            }
        }
        Ok(c)
    }
}'''
assert old in t; t=t.replace(old,new)
old='''            let per = (cfg.sims / (phases * r.cands.len().max(1))).max(1);
            for &c in &r.cands {
                for _ in 0..per {
                    let mut w = games[ri].determinize(r.p, rng);
                    w.to_move();
                    w.apply(r.legal[c]);
                    sims.push((ri, c, w));
                }
            }'''
new='''            let per = (cfg.sims / (phases * r.cands.len().max(1))).max(1);
            let worlds: Vec<G> = if cfg.same_worlds { (0..per).map(|_| games[ri].determinize(r.p, rng)).collect() } else { vec![] };
            for &c in &r.cands {
                for j in 0..per {
                    let mut w = if cfg.same_worlds { worlds[j].clone() } else { games[ri].determinize(r.p, rng) };
                    w.to_move();
                    w.apply(r.legal[c]);
                    sims.push((ri, c, w));
                }
            }'''
assert old in t; t=t.replace(old,new)
# normaliser
old='''            let qn = q_normaliser(r);
            let mv = *r.visits.iter().max().unwrap();'''
new='''            let qn = q_normaliser(r, cfg);
            let mv = *r.visits.iter().max().unwrap();'''
assert old in t; t=t.replace(old,new)
t=t.replace('''            let qn = q_normaliser(&r);''','''            let qn = q_normaliser(&r, cfg);''')
old='''fn q_normaliser(r: &Root) -> impl Fn(f32) -> f32 {
    let mut lo'''
new='''fn q_normaliser(r: &Root, cfg: &SearchCfg) -> Box<dyn Fn(f32) -> f32> {
    if cfg.norm_scale > 0.0 {
        let (base, s) = (r.root_value, cfg.norm_scale);
        return Box::new(move |q: f32| (q - base) / s);
    }
    let mut lo'''
assert old in t; t=t.replace(old,new)
t=t.replace('''    move |q: f32| ((q - lo) / span).clamp(0.0, 1.0)
}''','''    Box::new(move |q: f32| ((q - lo) / span).clamp(0.0, 1.0))
}''')
old='''                    let leaf = (m == p && g.decision_kind() == 0) || depth[i] >= cfg.max_depth;'''
new='''                    let leaf = (!cfg.to_end && m == p && g.decision_kind() == 0) || depth[i] >= cfg.max_depth;'''
assert old in t; t=t.replace(old,new)
t=t.replace("SearchCfg { sims: 64, k: 16, c_visit: 50.0, c_scale: 1.0, max_depth: 400,","SearchCfg { sims: 64, k: 16, c_visit: 50.0, c_scale: 1.0, max_depth: 1000,")
open(p,'w').write(t)

p='src/cli.rs'; t=open(p).read()
import re
s=t.index('''        } else if let Some(rest) = s.strip_prefix("search:") {''')
e=t.index('''        } else if let Some(name) = s.strip_prefix("bot:") {''')
t=t[:s]+'''        } else if let Some(rest) = s.strip_prefix("search:") {
            // search:PATH@SIMS[,K] or search:PATH@sims=64,k=8,norm=10,same=1,end=0
            let (path, opt) = rest.rsplit_once('@').unwrap_or((rest, "64"));
            let cfg = crate::search::SearchCfg::parse(opt).unwrap_or_else(|e| die(&format!("{e} in {s}")));
            let net = Net::load(path, spec).unwrap_or_else(|e| die(&e.to_string()));
            Agent::Search(net, cfg)
'''+t[e:]
t=t.replace('''//! `search:PATH@SIMS[,K]` (Gumbel root search, `search.rs`),''','''//! `search:PATH@SIMS[,K]` or `search:PATH@key=v,...` (Gumbel root search;
//! keys in `SearchCfg::parse`),''')
open(p,'w').write(t)
EOF
cd ../brass/ai && cargo build --release --offline 2>&1 | grep -E "^(warning|error)" -A7 | head -20; echo built

# ---- 2026-12-09T14:15:59Z  tool_use toolu_01VZ3ZvmiXsub4EnHR9aDRX5
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/brass && N=data.nosync/runs/pilot-b/nets/i02600.safetensors; for o in "sims=32,k=8" "sims=32,k=8,norm=50" "sims=32,k=8,same=1" "sims=32,k=8,same=1,norm=50" "sims=32,k=8,same=1,norm=200" "sims=32,k=8,end=1" "sims=128,k=4,same=1,norm=50"; do /usr/bin/time -p ai/target/release/brass-sp arena --a "search:$N@$o" --b net:$N --deals 200 --threads 12 --quiet 2>/tmp/t.$$ | python3 -c "import json,sys;d=json.load(sys.stdin);print(f'{\"$o\":32s} {d[\"margin\"]:+6.1f} ± {d[\"margin_ci95\"]:.1f}  win {d[\"win\"]:.2f}', end='')"; echo "  $(grep real /tmp/t.$$)"; done

# ---- 2026-12-09T14:19:20Z  tool_use toolu_01FMm4QotLrM3rTwnRZNPUua
A=data.nosync/runs/pilot-a/nets/i02550.safetensors; N=data.nosync/runs/pilot-b/nets/i02600.safetensors; for spec in "$A@sims=32,k=8,norm=50|$A" "$N@sims=32,k=8,norm=50,end=1|$N"; do a=${spec%|*}; b=${spec#*|}; ai/target/release/brass-sp arena --a "search:$a" --b net:$b --deals 200 --threads 12 --quiet | python3 -c "import json,sys;d=json.load(sys.stdin);print(f'{\"$a\".split(\"/\")[2]} {\"$a\".split(\"@\")[1]:28s} {d[\"margin\"]:+6.1f} ± {d[\"margin_ci95\"]:.1f}  win {d[\"win\"]:.2f}')"; done; S=/private/tmp/claude-501/s/849639340698/scratchpad/vcheck; rm -rf $S; ai/target/release/brass-sp collect --net $N --out $S --games 400 --players 2 --threads 8 --seed 99 >/dev/null 2>&1; ls $S | head -3

# ---- 2026-12-09T14:21:47Z  tool_use toolu_01ForaLwh6jJkte8MtDeJzjg
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/train && cat > /private/tmp/claude-501/s/849639340698/scratchpad/vcheck.py <<'EOF'
import json, subprocess, sys, numpy as np, torch
sys.path.insert(0, "/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/train")
from model import Net
from shards import load_iteration, Ragged
from pathlib import Path
R = Path("/Users/simonchervenak/Documents/GitHub/tzgolk-in/brass/data.nosync/runs/pilot-b")
cfg = json.loads((R / "config.json").read_text())
spec = json.loads(subprocess.check_output([str(R / "bin" / "brass-sp"), "spec"]))
st = torch.load(R / "state.pt", map_location="cpu", weights_only=False)
m = Net(spec, **st["arch"]); m.load_state_dict(st["model"]); m.eval()
b = load_iteration(Path("/private/tmp/claude-501/s/849639340698/scratchpad/vcheck"), spec)
n = len(b["act"]); sc = spec["score_scale"]
with torch.no_grad():
    z, v, c, _ = m(torch.from_numpy(b["obs"]), torch.from_numpy(b["hid"]), torch.from_numpy(b["base"]))
v, c = v.numpy() * sc, c.numpy() * sc
real = b["score_rel"][:, 0] - b["score_rel"][:, 1]
vm, cm = v[:, 0] - v[:, 1], c[:, 0] - c[:, 1]
bm = b["base"][:, 0] - b["base"][:, 1]
ev = lambda p: 1 - np.var(real - p) / np.var(real)
# progress through the game
gpos = np.zeros(n); 
for g in np.unique(b["game"]):
    ix = np.where(b["game"] == g)[0]; gpos[ix] = np.linspace(0, 1, len(ix))
print(f"records {n}, final-margin std {real.std():.1f} VP")
for name, p in [("public value", vm), ("critic (sees hidden)", cm), ("baseline only (VP if era ended)", bm)]:
    print(f"{name:34s} EV {ev(p):.3f}   rmse {np.sqrt(np.mean((real-p)**2)):.1f} VP")
for lo, hi in [(0, .25), (.25, .5), (.5, .75), (.75, 1.01)]:
    s = (gpos >= lo) & (gpos < hi)
    print(f"  game {lo:.2f}-{hi:.2f}: public EV {1-np.var(real[s]-vm[s])/np.var(real[s]):.3f}  rmse {np.sqrt(np.mean((real[s]-vm[s])**2)):5.1f}   critic EV {1-np.var(real[s]-cm[s])/np.var(real[s]):.3f}")
EOF
../../rs/train/.venv/bin/python /private/tmp/claude-501/s/849639340698/scratchpad/vcheck.py

# ---- 2026-12-09T14:25:24Z  tool_use toolu_01YKGT4xAHLC5DTh2D5HD42G
A=data.nosync/runs/pilot-a/nets/i02550.safetensors; N=data.nosync/runs/pilot-b/nets/i02600.safetensors; for a in "net:$N" "search:$N@sims=16,k=4,turns=10" "search:$N@sims=16,k=4,end=1"; do ai/target/release/brass-sp arena --a "$a" --b net:$A --deals 300 --threads 12 --quiet | python3 -c "import json,sys;d=json.load(sys.stdin);print(f'{\"$a\".split(\"/\")[0]:7s} {\"$a\".split(\"@\")[-1] if \"@\" in \"$a\" else \"raw policy\":24s} vs pilot-a net: {d[\"margin\"]:+6.1f} ± {d[\"margin_ci95\"]:.1f}  win {d[\"win\"]:.2f}')"; done; ai/target/release/brass-sp arena --a "search:$N@sims=16,k=4,turns=10" --b bot:greedy --deals 100 --threads 12 --quiet | python3 -c "import json,sys;d=json.load(sys.stdin);print(f'search turns=10 vs greedy: {d[\"margin\"]:+.1f} ± {d[\"margin_ci95\"]:.1f}')"

# ---- 2026-12-09T14:28:37Z  tool_use toolu_01PrH8xqxrq5Mqc2bpta8h3w
cd /Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay && python3 - <<'EOF'
p='src/search.rs'; t=open(p).read()
t=t.replace("SearchCfg { sims: 64, k: 16, c_visit: 50.0, c_scale: 1.0, max_depth: 1000, norm_scale: 0.0, same_worlds: false, to_end: false, turns: 1 }",
            "SearchCfg { sims: 16, k: 4, c_visit: 50.0, c_scale: 1.0, max_depth: 1000, norm_scale: 0.0, same_worlds: false, to_end: false, turns: 10 }")
old='''//! Every simulation of every lane in flight is batched through the network
//! together (`search_batch`).'''
new='''//! Every simulation of every lane in flight is batched through the network
//! together (`search_batch`).
//!
//! Measured on Brass 2p (pilot-b, iteration 2600; 2026-12-09). Margins are
//! VP per game over 200–300 paired deals.
//! - With the paper's min-max q normalisation, search *lost* 8.6 VP to its
//!   own raw policy: it stretches any gap, noise included, to the full
//!   range. Scaled by score_scale instead (the default now), a 1-turn
//!   lookahead is neutral (+0.2). The value head is too noisy to separate
//!   candidates one turn ahead: its error is about 10 VP against a 13 VP
//!   spread of outcomes.
//! - Deeper is better: 4 turns gives +8.9, 10 turns +14.1, and the game end
//!   +15.9 against the raw policy.
//! - Against its own net, search knows exactly how the opponent plays, so
//!   those gains are inflated. Against a net it can't predict (pilot-a):
//!   - the raw policy scores +8.1;
//!   - 10 turns scores +14.5, a real gain of about +6;
//!   - to the end scores +5.4, a loss.
//!   Evaluate search against a *different* opponent.
//!
//! The defaults (16 sims, k = 4, 10 turns) are the best setting measured.'''
assert old in t; t=t.replace(old,new); open(p,'w').write(t)
EOF
cargo test --release --offline 2>&1 | grep -E "test result: ok. [1-9]|FAILED|^error"; cd toy && cargo test --release --offline 2>&1 | grep -E "test result: ok. [1-9]|FAILED|^error"; cd ../../brass/ai && cargo build --release --offline 2>&1 | grep -E "^(warning|error)"; cd .. && ai/target/release/brass-sp arena --a "search:data.nosync/runs/pilot-b/nets/i02600.safetensors" --b net:data.nosync/runs/pilot-a/nets/i02550.safetensors --deals 100 --threads 12 --quiet | cut -c1-200
