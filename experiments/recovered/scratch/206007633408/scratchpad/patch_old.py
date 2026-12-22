import sys
p = sys.argv[1]
t = open(p).read()
R = [
# ---- css
("  @media (max-width: 700px) { .watch",
 """  .pbar { display: inline-block; width: 48px; height: 5px; border-radius: 3px; background: var(--line); margin-right: 5px; vertical-align: middle; overflow: hidden; }
  .pbar i { display: block; height: 100%; background: currentColor; opacity: .6; }
  tr.live .pbar i { background: #c80; opacity: 1; }
  .rails { display: flex; flex-wrap: wrap; gap: 4px 20px; margin: 4px 0 2px; }
  .rail { display: inline-flex; align-items: center; gap: 6px; }
  .rl { position: relative; display: inline-block; width: 96px; height: 6px; border-radius: 3px; background: var(--line); }
  .rl i { position: absolute; top: 0; bottom: 0; background: #2a24; border-left: 1px solid #2a28; border-right: 1px solid #2a28; }
  .rl em { position: absolute; top: -3px; width: 2px; height: 12px; margin-left: -1px; background: CanvasText; }
  .thist { display: flex; align-items: flex-end; gap: 2px; height: 110px; font-size: 9px; color: var(--dim); max-width: 520px; }
  .thist > div { flex: 1; min-width: 9px; height: 100%; display: flex; flex-direction: column; align-items: center; }
  .thist span { flex: 1; width: 100%; display: flex; align-items: flex-end; gap: 1px; color: CanvasText; }
  .thist i { flex: 1; background: currentColor; opacity: .55; }
  .thist i.h { opacity: .18; }
  .thist .m i:first-child { background: #c80; opacity: .9; }
  @media (max-width: 700px) { .watch"""),
# ---- html: warnings under computers, rails under health
('<div class="scroll"><table id="machines"></table></div>',
 '<div class="scroll"><table id="machines"></table></div>\n  <div class="health" id="mwarn" style="margin-top:4px"></div>'),
('<div class="health" id="health"></div>',
 '<div class="health" id="health"></div>\n  <div class="rails" id="rails"></div>'),
# ---- machine warnings
("""    svg.innerHTML = `<path d="${path(1)}" fill="none" stroke="currentColor" stroke-width="1"/><path d="${path(2)}" fill="none" stroke="currentColor" stroke-width="1" stroke-dasharray="2 2"/>`;
  }
}""",
"""    svg.innerHTML = `<path d="${path(1)}" fill="none" stroke="currentColor" stroke-width="1"/><path d="${path(2)}" fill="none" stroke="currentColor" stroke-width="1" stroke-dasharray="2 2"/>`;
  }
  // Things to act on: code that differs between computers (a switch refuses it), swap, full memory, missing stats.
  const ok = cluster.filter(m => !m.error), w = [], heads = {};
  for (const m of ok) for (const [k, v] of Object.entries(m.code || {})) (heads[k] ||= {})[m.name] = v.head.slice(0, 7) + (v.dirty ? "*" : "");
  for (const [k, hs] of Object.entries(heads)) if (Object.keys(hs).length > 1 && new Set(Object.values(hs)).size > 1)
    w.push(["warn", `${k} code differs: ${Object.entries(hs).map(([n, h]) => `${n} ${h}`).join(", ")} (sync-code before a switch)`]);
  for (const m of ok) {
    const lv = m.live || {};
    if (lv.swap_gb > 2) w.push(["warn", `${m.name}: ${lv.swap_gb} GB in swap`]);
    if (lv.mem_gb != null && lv.mem_total_gb && lv.mem_gb / lv.mem_total_gb > 0.9) w.push(["warn", `${m.name}: memory ${lv.mem_gb} of ${lv.mem_total_gb} GB`]);
    if (lv.t && lv.cpu == null && lv.mem_gb == null) w.push(["dim", `${m.name}: CPU and memory not sampled (its server predates the Windows fallback, or has no psutil)`]);
  }
  $("#mwarn").innerHTML = w.map(([c, s]) => `<span class="${c === "warn" ? "v-warn" : "dim"}">${c === "warn" ? "⚠" : "·"} ${esc(s)}</span>`).join("");
}"""),
# ---- owner fix
("""  const seen = {};  // one row per run, from its owner (mirrors hidden)
  for (const m of cluster) for (const r of (m.runs || []))
    if (r.owner === m.name || !seen[r.run]) seen[r.run] = { ...r, mirrors: [] };
  for (const m of cluster) for (const r of (m.runs || [])) if (r.owner !== m.name && seen[r.run]) seen[r.run].mirrors.push(m.name);""",
"""  // One row per run, from its owner (mirrors hidden). A run copied before it had
  // an OWNER file is claimed by both computers: keep the running or freshest copy.
  const seen = {}, rank = (r, own) => [own ? 1 : 0, r.running ? 1 : 0, r.updated || "", r.iter || 0];
  const better = (a, b) => { for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return a[i] > b[i]; return false; };
  for (const m of cluster) for (const r of (m.runs || [])) {
    const k = rank(r, r.owner === m.name);
    if (!seen[r.run] || better(k, seen[r.run]._k)) seen[r.run] = { ...r, _k: k, _on: m.name, mirrors: [] };
  }
  for (const m of cluster) for (const r of (m.runs || [])) if (seen[r.run] && seen[r.run]._on !== m.name) seen[r.run].mirrors.push(m.name);"""),
# ---- progress bar
("""        <td>${r.pct != null ? Math.round(r.pct) : (r.iters ? Math.round(100 * r.iter / r.iters) : "")}</td>""",
 """        <td>${(() => { const p = r.pct != null ? r.pct : (r.iters ? 100 * r.iter / r.iters : null); return p == null ? "" : `<span class="pbar"><i style="width:${Math.min(100, p)}%"></i></span>${Math.round(p)}`; })()}</td>"""),
("""      return `<tr data-run="${esc(r.run)}" class="${r.run === selected ? "sel" : ""}">""",
 """      return `<tr data-run="${esc(r.run)}" class="${r.run === selected ? "sel" : ""} ${r.running ? "live" : ""}">"""),
# ---- judge helper + rails
("""// The verdict on a series' latest stretch, as "✓ / ⚠ / ✖ value" markup.
function verdict(k, pts) {
  if (!pts.length) return "";
  const tail = pts.slice(/^(eval_|human_)/.test(k) ? -3 : -10).map(p => p[1]), v = tail.reduce((a, b) => a + b, 0) / tail.length;
  const g = guideFor(k);
  let s = null;
  if (typeof g?.judge === "function") s = g.judge(v, pts.length);
  else if (g?.judge === "falling" && pts.length >= 40) {
    const before = pts.slice(-40, -10).map(p => p[1]), b = before.reduce((a, c) => a + c, 0) / before.length;
    s = v > 1.25 * b ? "warn" : "ok";
  } else if (g?.judge === "entropy" && pts.length >= 20) s = v < 0.25 * pts[0][1] ? "warn" : "ok";""",
"""// The verdict on a series' latest stretch: [mean of the stretch, "ok" | "warn" | "bad" | null, stretch length].
function judge(k, pts) {
  const tail = pts.slice(/^(eval_|human_)/.test(k) ? -3 : -10).map(p => p[1]), v = tail.reduce((a, b) => a + b, 0) / tail.length;
  const g = guideFor(k);
  let s = null;
  if (typeof g?.judge === "function") s = g.judge(v, pts.length);
  else if (g?.judge === "falling" && pts.length >= 40) {
    const before = pts.slice(-40, -10).map(p => p[1]), b = before.reduce((a, c) => a + c, 0) / before.length;
    s = v > 1.25 * b ? "warn" : "ok";
  } else if (g?.judge === "entropy" && pts.length >= 20) s = v < 0.25 * pts[0][1] ? "warn" : "ok";
  return [v, s, tail.length];
}
// The same, as "✓ / ⚠ / ✖ value" markup.
function verdict(k, pts) {
  if (!pts.length) return "";
  const [v, s, n] = judge(k, pts), tail = { length: n };"""),
("""// ---- health
function health(rows, info) {""",
"""// ---- health rails: the latest value (mean of the last 10) against its healthy range (shaded)
const RAILS = [
  { k: ["kl"], name: "KL", lo: 0, hi: 0.06, band: [0.005, 0.03] },
  { k: ["clip"], name: "clip", lo: 0, hi: 0.4, band: [0.05, 0.2] },
  { k: ["critic_ev_hold", "critic_ev"], name: "critic EV", lo: -0.3, hi: 0.8, band: [0.1, 0.6] },
  { k: ["ent"], name: "entropy", ent: true },
  { k: ["parity_max_abs"], name: "parity", log: true, lo: -7, hi: -2, band: [-7, -5] },
];
function rails(rows) {
  return RAILS.map(R => {
    const k = R.k.find(k => rows.some(r => typeof r[k] === "number"));
    if (!k) return "";
    const pts = series(rows, k), [v, s] = judge(k, pts);
    let { lo, hi, band } = R;
    if (R.ent) { lo = 0; hi = Math.max(...pts.map(p => p[1])) * 1.05; band = [0.25 * pts[0][1], hi]; }
    const f = R.log ? x => Math.log10(Math.max(x, 1e-9)) : x => x, pos = x => Math.max(0, Math.min(100, (x - lo) / (hi - lo) * 100));
    const tip = `${k}: healthy ${R.log ? `below 1e${band[1]}` : R.ent ? "above a quarter of its start" : `${band[0]}–${band[1]}`}`;
    return `<span class="rail" title="${esc(tip)}">${esc(R.name)} <span class="rl"><i style="left:${pos(band[0])}%;width:${pos(band[1]) - pos(band[0])}%"></i><em style="left:${pos(f(v))}%"></em></span><span class="${s ? `v-${s}` : ""}">${num(v)}</span></span>`;
  }).join("");
}

// ---- health
function health(rows, info) {"""),
("""  $("#health").innerHTML = health(rows, info);""",
 """  $("#health").innerHTML = health(rows, info);
  $("#rails").innerHTML = rails(rows);"""),
# ---- eval charts: whiskers, peak, change since last eval
("""    panels.push({ key: `eval_win_${key}`, title: name, legend: "line: win rate · band: 95% interval", ser: [{ name: "win", pts: es.map(e => [e.iter, e.win]), dots: true,
      band: es.filter(e => typeof e.win_ci95 === "number").map(e => [e.iter, Math.max(0, e.win - e.win_ci95), Math.min(1, e.win + e.win_ci95)]) }], refs: [{ name: "even", y: 0.5 }], y0: 0, y1: 1 });
    panels.push({ key: `eval_margin_${key}`, title: name.replace("win", "score margin"), legend: "line: margin · band: 95% interval", ser: [{ name: "margin", pts: es.map(e => [e.iter, e.margin]), dots: true,
      band: es.filter(e => typeof e.margin_ci95 === "number").map(e => [e.iter, e.margin - e.margin_ci95, e.margin + e.margin_ci95]) }], refs: [{ name: "even", y: 0 }] });""",
"""    const chg = (f, unit) => { if (es.length < 2) return ""; const d = f(es[es.length - 1]) - f(es[es.length - 2]);
      return ` <span class="dim" title="change since the previous eval">${d >= 0 ? "▲" : "▼"} ${num(Math.abs(d))}${unit}</span>`; };
    panels.push({ key: `eval_win_${key}`, title: name, legend: "points: win rate · whiskers: 95% interval", delta: chg(e => 100 * e.win, " pts"), peak: vs !== "past",
      ser: [{ name: "win", pts: es.map(e => [e.iter, e.win]), dots: true,
      err: es.filter(e => typeof e.win_ci95 === "number").map(e => [e.iter, Math.max(0, e.win - e.win_ci95), Math.min(1, e.win + e.win_ci95)]) }], refs: [{ name: "even", y: 0.5 }], y0: 0, y1: 1 });
    panels.push({ key: `eval_margin_${key}`, title: name.replace("win", "score margin"), legend: "points: margin · whiskers: 95% interval", delta: chg(e => e.margin, ""),
      ser: [{ name: "margin", pts: es.map(e => [e.iter, e.margin]), dots: true,
      err: es.filter(e => typeof e.margin_ci95 === "number").map(e => [e.iter, e.margin - e.margin_ci95, e.margin + e.margin_ci95]) }], refs: [{ name: "even", y: 0 }] });"""),
("""  $("#learn").innerHTML = panels.length ? panels.map(p => chartBox(p.title, p.legend, true, guideFor(p.key)?.good, verdict(p.key, p.ser[0].pts))).join("") : `<span class="dim">no evals yet (every --eval-every iterations)</span>`;
  [...$("#learn").querySelectorAll("svg")].forEach((svg, i) => plot(svg, panels[i].ser, { refs: panels[i].refs, y0: panels[i].y0, y1: panels[i].y1 }));""",
"""  $("#learn").innerHTML = panels.length ? panels.map(p => chartBox(p.title, p.legend, true, guideFor(p.key)?.good, verdict(p.key, p.ser[0].pts) + (p.delta || ""))).join("") : `<span class="dim">no evals yet (every --eval-every iterations)</span>`;
  [...$("#learn").querySelectorAll("svg")].forEach((svg, i) => plot(svg, panels[i].ser, { refs: panels[i].refs, y0: panels[i].y0, y1: panels[i].y1, peak: panels[i].peak }));"""),
# plot: err whiskers + peak
("""  const all = ser.flatMap(s => s.pts.concat((s.band || []).flatMap(b => [[b[0], b[1]], [b[0], b[2]]])));""",
 """  const all = ser.flatMap(s => s.pts.concat((s.band || []).concat(s.err || []).flatMap(b => [[b[0], b[1]], [b[0], b[2]]])));"""),
("""    if (s.dots) for (const p of s.pts) h += `<circle cx="${X(p[0]).toFixed(1)}" cy="${Y(p[1]).toFixed(1)}" r="1.8" fill="currentColor"/>`;""",
 """    for (const b of s.err || []) { const x = X(b[0]).toFixed(1); h += `<path d="M${x},${Y(b[1]).toFixed(1)}V${Y(b[2]).toFixed(1)}M${x - 3},${Y(b[1]).toFixed(1)}h6M${x - 3},${Y(b[2]).toFixed(1)}h6" fill="none" stroke="currentColor" stroke-opacity=".45"/>`; }
    if (s.dots) for (const p of s.pts) h += `<circle cx="${X(p[0]).toFixed(1)}" cy="${Y(p[1]).toFixed(1)}" r="${s.err ? 2.4 : 1.8}" fill="currentColor"/>`;
    if (opt.peak && s.pts.length > 1) { const pk = s.pts.reduce((a, b) => b[1] > a[1] ? b : a), px = X(pk[0]), py = Y(pk[1]);
      h += `<path d="M${px},${py - 4}l-3,-5h6Z" fill="currentColor"/><text x="${Math.max(L + 20, Math.min(W - R - 20, px))}" y="${py - 11}" text-anchor="middle">best ${num(pk[1])} @ ${pk[0]}</text>`; }"""),
("""      const band = (s.band || []).find(b => b[0] === best[0]);""",
 """      const band = (s.band || s.err || []).find(b => b[0] === best[0]);"""),
# ---- turn histogram
("""    if (typeof x.mean_turns === "number") out.turns.push([x.mean_turns, x.games]);""",
 """    if (typeof x.mean_turns === "number") out.turns.push([x.mean_turns, x.games]);
    for (const [t, c] of Object.entries(x.turns || {})) (out.tdist ||= {})[t] = ((out.tdist ||= {})[t] || 0) + c;"""),
("""    h += `<table><tr><th class="l"></th><th>ours</th><th>17L</th></tr>
      <tr><td class="l">mean turns</td>""",
 """    h += turnHist(p.tdist, p.mean_turns, ref);
    h += `<table><tr><th class="l"></th><th>ours</th><th>17L</th></tr>
      <tr><td class="l">mean turns</td>"""),
("""function colorTable(ours, ref, what) {""",
 """// Game length: share of sampled games ending on each turn, ours (solid) beside 17Lands (faint); our mean turn in orange.
function turnHist(d, mean, ref) {
  if (!d) return "";
  const n = Object.values(d).reduce((a, b) => a + b, 0) || 1;
  const rs = (t) => ref?.turns?.[t] && ref.games ? ref.turns[t] / ref.games : 0;
  const ks = [...new Set([...Object.keys(d), ...Object.keys(ref?.turns || {}).filter(t => rs(t) > 0.005)].map(Number))].filter(t => t >= 3 && t <= 30).sort((a, b) => a - b);
  if (!ks.length) return "";
  const mx = Math.max(...ks.map(t => Math.max((d[t] || 0) / n, rs(t))), 0.01), mt = Math.round(mean ?? -1);
  return `<div><b>turns per game</b> <span class="dim">ours mean ${num(mean)}${ref ? ` · 17L ${num(ref.mean_turns)} (faint)` : ""}</span>
    <div class="thist">${ks.map(t => `<div class="${t === mt ? "m" : ""}" title="turn ${t}: ours ${(100 * (d[t] || 0) / n).toFixed(1)}%${ref ? `, 17L ${(100 * rs(t)).toFixed(1)}%` : ""}"><span><i style="height:${100 * (d[t] || 0) / n / mx}%"></i>${ref ? `<i class="h" style="height:${100 * rs(t) / mx}%"></i>` : ""}</span>${t}</div>`).join("")}</div></div>`;
}
function colorTable(ours, ref, what) {"""),
]
for a, b in R:
    if t.count(a) != 1:
        sys.exit(f"match count {t.count(a)} for: {a[:80]!r}")
    t = t.replace(a, b)
open(p, "w").write(t)
print("ok")
