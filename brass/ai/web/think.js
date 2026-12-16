// "What was the AI thinking": the decision panel, the board overlay of its
// candidate moves, and the value chart.
"use strict";

const FAM_COLOR = { build: "#5d82ab", network: "#3f7fb3", develop: "#7b5aa6", sell: "#2e9a52", loan: "#c0392b",
  scout: "#2f6f5e", pass: "#8d877b", stop: "#8d877b", discard: "#a08a5c", coal: "#3b3b3b", iron: "#c46a2b",
  beer: "#c99a2e", gloucester: "#7b5aa6", shortfall: "#b03a2e" };
const FAM_NAME = { build: "Build", network: "Network", develop: "Develop", sell: "Sell", loan: "Loan", scout: "Scout",
  pass: "Pass", stop: "Stop", discard: "Discard", coal: "Coal from", iron: "Iron from", beer: "Beer from",
  gloucester: "Bonus develop", shortfall: "Remove tile" };
const KIND_HELP = { act: "choose an action", discard: "choose the card to discard", coal: "choose where the coal comes from",
  iron: "choose where the iron comes from", beer: "choose which beer to use", network_more: "second rail link?",
  develop_more: "develop a second tile?", sell_more: "sell another tile?", gloucester: "Gloucester bonus develop",
  shortfall: "can't pay income: remove a tile" };

const f1 = (x) => (x === null || x === undefined ? "–" : (Math.round(x * 10) / 10).toFixed(1));
const sgn = (x) => (x === null || x === undefined ? "–" : (x >= 0 ? "+" : "") + f1(x));

function margin(v, p) {
  if (!v) return null;
  const others = v.filter((_, i) => i !== p);
  return v[p] - others.reduce((a, b) => a + b, 0) / others.length;
}

// The distribution drawn on the board: the search's improved policy, or the prior.
function distOf(th, mode) {
  if (!th || mode === "none") return null;
  if (mode === "search" && th.search) return th.search.improved;
  return th.prior;
}

function overlayOf(legal, dist) {
  const ov = { slot: {}, link: {}, ms: {}, card: {}, ind: {} };
  if (!dist) return ov;
  const add = (m, k, p) => { m[k] = (m[k] || 0) + p; };
  legal.forEach((a, i) => {
    const p = dist[i] || 0, t = a.target;
    if (p < 0.005) return;
    if (t.link !== undefined) add(ov.link, t.link, p);
    if (t.slot !== undefined) add(ov.slot, t.slot, p);
    if (t.mspace !== undefined) add(ov.ms, t.mspace, p);
    if (t.card !== undefined && a.fam === "discard") add(ov.card, t.card, p);
    if (t.ind !== undefined && (a.fam === "develop" || a.fam === "gloucester")) add(ov.ind, t.ind, p);
  });
  return ov;
}

function valueBars(st, th, po) {
  const n = st.n, v = th.value;
  const top = Math.max(...v, ...st.players.map((p) => p.vp), ...(po ? po.mean.map((x, s) => x + po.ci[s]) : []), 1);
  let o = `<div class="vbars">`;
  for (let s = 0; s < n; s++) {
    o += `<span style="--pc:${SEAT_COLOR[s]}"><span class="seatdot" style="background:${SEAT_COLOR[s]}"></span> ${S.seat_names[s]}</span>
      <div class="vbar" style="--pc:${SEAT_COLOR[s]}" title="predicted final ${f1(v[s])} VP; now ${st.players[s].vp} VP (black line)"><i style="width:${(100 * v[s]) / top}%"></i><u style="left:${(100 * st.players[s].vp) / top}%"></u>${po ? `<b style="left:${(100 * (po.mean[s] - po.ci[s])) / top}%;width:${Math.max(0.6, (200 * po.ci[s]) / top)}%" title="played out ${po.n}×: ${f1(po.mean[s])} ± ${f1(po.ci[s])}"></b>` : ""}</div>
      <span class="num">${f1(v[s])} <span class="note">(${sgn(margin(v, s))})</span>${po ? `<br><span class="po" title="actual mean final score over ${po.n} play-outs, 95% interval">real ${f1(po.mean[s])}</span>` : ""}</span>`;
  }
  o += `</div>`;
  if (po) {
    const err = margin(v, st.mover) - po.margin;
    o += `<div class="note">Played out ${po.n}× by ${agentLabel(po.advisor)} (all seats): ${S.seat_names[st.mover]}'s real margin ${sgn(po.margin)} ± ${f1(po.margin_ci)}, predicted ${sgn(margin(v, st.mover))}; ` +
      (Math.abs(err) > po.margin_ci ? `<b class="${err > 0 ? "qneg" : "qpos"}">the value head is ${err > 0 ? "over" : "under"}-rating the mover by ${f1(Math.abs(err))} VP here</b>` : `prediction within the noise`) +
      `. Wins ${Math.round(100 * po.win_rate)}%.</div>`;
  }
  return o;
}

function famBar(legal, dist) {
  if (!dist) return "";
  const fam = {};
  legal.forEach((a, i) => { fam[a.fam] = (fam[a.fam] || 0) + (dist[i] || 0); });
  const keys = Object.keys(fam).filter((k) => fam[k] > 0.001).sort((a, b) => fam[b] - fam[a]);
  if (keys.length < 2) return "";
  return `<div class="fams">` + keys.map((k) => `<div style="width:${100 * fam[k]}%;background:${FAM_COLOR[k] || "#999"}" title="${FAM_NAME[k] || k}: ${Math.round(100 * fam[k])}%">${fam[k] > 0.08 ? (FAM_NAME[k] || k) + " " + Math.round(100 * fam[k]) + "%" : ""}</div>`).join("") + `</div>`;
}

// The decision panel. ui: {showAll, filter, canPlay, playLabel}
function renderThink(cur, th, ui) {
  const st = cur.state, taken = cur.taken;
  let o = "";
  const rnd = `${st.era === 0 ? "Canal" : "Rail"} era, round ${st.round}`;
  if (st.over) {
    o += `<h2>Game over</h2><div class="note">${rnd}</div>`;
    return o;
  }
  const p = st.mover;
  o += `<h2>Decision ${cur.pos} <span class="r">${rnd}</span></h2>`;
  o += `<div class="who"><span class="seatdot" style="background:${SEAT_COLOR[p]}"></span> ${S.seat_names[p]} to move: ${KIND_HELP[st.kind] || st.kind}</div>`;
  if (taken) {
    o += `<div style="margin:4px 0">★ <b>${agentLabel(taken.by)}</b> chose <b>${esc(taken.text)}</b></div>`;
    if (taken.events.length) o += `<div class="events">${taken.events.map(esc).join("<br>")}</div>`;
  }
  if (!th) {
    o += `<p class="note">${ui.loading ? "Thinking…" : "No analysis here: this player isn't a net. Pick an <b>Advisor</b> above to see what a net would think."}</p>`;
    if (ui.canPlay) o += candTable(cur, null, ui);
    return o;
  }
  const mine = taken && taken.think;
  o += `<div class="note" style="margin-top:6px">${mine ? "What it was thinking" : "What the advisor thinks"} (${agentLabel(th.advisor)}). Predicted final scores, margin over the others' average in brackets:</div>`;
  o += valueBars(st, th, ui.playout);
  o += `<div class="tools"><button id="test-pred" title="Play this position out to the end many times (hidden cards re-dealt from the mover's view, every seat playing the advisor's policy) and compare with the prediction">${ui.playout ? "Predictions tested ✓" : "Test these predictions"}</button></div>`;
  const dist = distOf(th, ui.heat === "none" ? "prior" : ui.heat);
  o += famBar(cur.legal, dist);
  o += candTable(cur, th, ui);
  return o;
}

function candTable(cur, th, ui) {
  const legal = cur.legal, st = cur.state, p = st.mover;
  const srch = th && th.search;
  const rootM = th ? margin(th.value, p) : null;
  let idx = legal.map((_, i) => i);
  const key = (i) => (srch ? srch.improved[i] * 10 + srch.visits[i] : th ? th.prior[i] : 0);
  if (th) idx.sort((a, b) => key(b) - key(a));
  if (ui.filter) idx = idx.filter((i) => ui.filter(legal[i]));
  const chosen = cur.taken ? legal.findIndex((a) => a.id === cur.taken.action) : -1;
  const shown = ui.showAll ? idx : idx.slice(0, 18);
  if (chosen >= 0 && !shown.includes(chosen) && idx.includes(chosen)) shown.push(chosen);
  let o = "";
  if (ui.pending !== null && ui.pending !== undefined && legal[ui.pending]) {
    o += `<div class="explore">Explore <b>${esc(legal[ui.pending].text)}</b> instead of what was played? This starts a branch from here; the game is kept and you can return to it.
      <button id="explore-yes">Explore ▶</button> <button id="explore-no">Cancel</button></div>`;
  }
  o += `<table class="cand"><tr><th></th><th>Action (${legal.length} legal)</th>`;
  if (th) o += `<th title="the net's policy: how likely it is to pick this">policy</th>`;
  if (srch) o += `<th title="search visits">n</th><th title="search: mean margin found">Q</th><th title="improved policy after search">srch</th>`;
  if (th) o += `<th title="The value head's GUESS of the margin change after this move (averaged over 6 re-dealt hands). Not a recommendation: it is unreliable for moves the policy rarely plays (dimmed), and the best of many guesses is biased upward.">value guess</th>`;
  if (th) o += `<th title="Measured: this move played out to the end, in the same re-dealt worlds as the baseline move, minus the baseline's result (VP of margin, 95% interval)">played out</th>`;
  o += `</tr>`;
  for (const i of shown) {
    const a = legal[i];
    const mark = i === chosen ? "★" : th && i === th.net_choice && chosen !== i ? "◆" : "";
    o += `<tr data-i="${i}" class="${i === chosen ? "taken" : ""}${i === ui.pending ? " pending" : ""}" title="${ui.canPlay ? ui.playLabel : ""}"><td>${mark}</td><td><span class="seatdot" style="background:${FAM_COLOR[a.fam] || "#999"};border-radius:2px"></span> ${esc(a.text)}</td>`;
    if (th) { const pr = th.prior[i]; o += `<td class="num"><span class="pbar" style="width:${Math.round(40 * pr)}px"></span>${(100 * pr).toFixed(pr < 0.1 ? 1 : 0)}%</td>`; }
    if (srch) {
      const q = srch.q[i];
      o += `<td class="num">${srch.visits[i] || ""}</td><td class="num ${q === null ? "" : q - rootM >= 0 ? "qpos" : "qneg"}">${q === null ? "" : sgn(q)}</td><td class="num">${(100 * srch.improved[i]).toFixed(0)}%</td>`;
    }
    if (th) {
      const af = th.after[i];
      const m = af ? margin(af, p) : null;
      const off = th.prior[i] < 0.01;
      const sp = th.spread && th.spread[i];
      const tip = af ? `predicted final: ${af.map(f1).join(" / ")}; spread across re-deals ±${f1(sp)}` + (off ? `. The policy almost never plays this, so the value head has seen little of what follows: treat as a guess.` : "") : "not evaluated (outside the policy's top 12)";
      o += `<td class="num vg${off ? " off" : ""}" title="${tip}">${m === null ? "" : sgn(m - rootM)}${m !== null && off ? "?" : ""}</td>`;
      const ck = ui.checks && ui.checks.rows[a.id];
      if (ck && a.id === ui.checks.base) o += `<td class="num note" title="baseline (${f1(ck.margin)} ± ${f1(ck.margin_ci)} final margin over ${ui.checks.n} play-outs); other rows are measured against it">base</td>`;
      else if (ck) {
        const sig = Math.abs(ck.diff) > ck.ci;
        o += `<td class="num ${sig ? (ck.diff > 0 ? "qpos" : "qneg") : "note"}" title="final margin ${f1(ck.margin)} ± ${f1(ck.margin_ci)}; vs baseline ${sgn(ck.diff)} ± ${f1(ck.ci)} over ${ui.checks.n} paired play-outs${sig ? "" : " (not distinguishable)"}">${sgn(ck.diff)}<span class="ci">±${f1(ck.ci)}</span></td>`;
      } else o += `<td class="num"><button class="tst" data-test="${i}" title="play this move out against the baseline">test</button></td>`;
    }
    o += `</tr>`;
  }
  o += `</table>`;
  if (idx.length > shown.length) o += `<div class="note"><a href="#" id="showall">show all ${idx.length}</a></div>`;
  o += `<div class="note" style="margin-top:4px">★ played · ◆ the net's own top choice · hover a row to see it on the board${ui.canPlay ? " · click to " + ui.playLabel : ""}</div>`;
  if (th) {
    const base = ui.checkBase !== null && ui.checkBase !== undefined ? legal.find((a) => a.id === ui.checkBase) : null;
    o = `<div class="tools"><button id="check-top" title="Play the policy's top 5, the value head's favourite and the played move out to the end, 200× each, in the same re-dealt worlds">Play out the top moves</button> <span class="note">vs ${base ? "<b>" + esc(base.text) + "</b>" : "baseline"}${ui.checking ? " · playing out…" : ""}</span></div>` + o;
  }
  return o;
}

// Value chart: predicted final score of every seat at every position.
function renderChart(values, log, pos, n, vp) {
  if (!values || !values.length) return `<h2>Predicted final scores</h2><p class="note">Pick an advisor net to chart how its predictions evolve.</p>`;
  const W = 460, H = 190, L = 30, B = 16;
  let lo = Infinity, hi = -Infinity;
  for (const v of values) for (const x of v) { lo = Math.min(lo, x); hi = Math.max(hi, x); }
  for (const v of vp || []) for (const x of v) { lo = Math.min(lo, x); hi = Math.max(hi, x); }
  lo = Math.floor(lo / 10) * 10; hi = Math.ceil(hi / 10) * 10 + 1;
  const X = (i) => L + ((W - L - 4) * i) / Math.max(1, values.length - 1);
  const Y = (v) => H - B - ((H - B - 6) * (v - lo)) / (hi - lo);
  let o = `<h2>Predicted final scores <span class="r note">solid: predicted · dashed: VP so far · click to jump</span></h2><svg viewBox="0 0 ${W} ${H}" id="chartsvg">`;
  for (let t = lo; t <= hi; t += Math.max(10, Math.round((hi - lo) / 5 / 10) * 10)) o += `<line x1="${L}" x2="${W}" y1="${Y(t)}" y2="${Y(t)}" stroke="#eee6d6"/><text x="${L - 3}" y="${Y(t) + 3}" font-size="9" text-anchor="end" fill="#999">${t}</text>`;
  let last = null;
  (log || []).forEach((r, i) => {
    const key = r.era + "/" + r.round;
    if (key !== last) { o += `<line x1="${X(i)}" x2="${X(i)}" y1="4" y2="${H - B}" stroke="${r.round === 1 ? "#b9a77f" : "#f0e9da"}"/>`; if (r.round === 1) o += `<text x="${X(i) + 2}" y="${H - 4}" font-size="9" fill="#8b7a5c">${r.era === 0 ? "Canal" : "Rail"}</text>`; last = key; }
  });
  for (let s = 0; s < n; s++) {
    const d = values.map((v, i) => `${i ? "L" : "M"}${X(i).toFixed(1)},${Y(v[s]).toFixed(1)}`).join("");
    o += `<path d="${d}" fill="none" stroke="${s === 3 ? "#8f8a80" : SEAT_COLOR[s]}" stroke-width="1.6"/>`;
  }
  if (vp) for (let s = 0; s < n; s++) {
    const d = vp.map((v, i) => `${i ? "L" : "M"}${X(i).toFixed(1)},${Y(v[s]).toFixed(1)}`).join("");
    o += `<path d="${d}" fill="none" stroke="${s === 3 ? "#8f8a80" : SEAT_COLOR[s]}" stroke-width="1" stroke-dasharray="3 3" opacity=".8"/>`;
  }
  o += `<line x1="${X(pos)}" x2="${X(pos)}" y1="0" y2="${H - B}" stroke="#ff8c1a" stroke-width="2"/>`;
  return o + `</svg>`;
}

function esc(s) { return String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c])); }
