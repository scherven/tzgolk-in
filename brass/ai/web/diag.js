// The Diagnose panel: whole-game views that point at positions worth a look.
// - disagreements: where the value head's best guess isn't the policy's move,
//   each settled on demand by paired play-outs;
// - surprises: played moves the advisor's policy thought unlikely;
// - swings: actions after which the mover's predicted margin moved most.
"use strict";

function verdict(ck) {
  if (!ck) return "";
  const sig = Math.abs(ck.diff) > ck.ci;
  const txt = !sig ? "can't tell" : ck.diff > 0 ? "value head right" : "policy right";
  return `<span class="${!sig ? "note" : ck.diff > 0 ? "qpos" : "qneg"}" title="value head's move minus policy's move: ${sgn(ck.diff)} ± ${f1(ck.ci)} VP over ${ck.n} paired play-outs">${sgn(ck.diff)}<span class="ci">±${f1(ck.ci)}</span><br>${txt}</span>`;
}

function dot(s) { return `<span class="seatdot" style="background:${SEAT_COLOR[s]}"></span>`; }
function when(r) { return `${r.era === 0 ? "C" : "R"}${r.round}`; }

// Mover's predicted-margin change over each main action (from the trace).
function swings(trace, log) {
  if (!trace || !log) return [];
  const rows = log.rows, out = [];
  for (let i = 0; i < rows.length; i++) {
    if (rows[i].kind !== 0) continue;
    let j = i + 1;
    while (j < rows.length && rows[j].kind !== 0) j++;
    if (!trace[i] || !trace[j]) continue;
    const s = rows[i].actor;
    out.push({ pos: i, actor: s, text: rows[i].text, era: rows[i].era, round: rows[i].round, d: margin(trace[j], s) - margin(trace[i], s) });
  }
  return out;
}

function renderDiag(d) {
  let o = `<h2>Diagnose <span class="r note">${d.advisor ? "advisor: " + esc(agentLabel(d.advisor)) : "pick an advisor"}</span></h2>`;
  if (!d.advisor) return o + `<p class="note">These tools need an advisor net.</p>`;

  // Disagreements.
  o += `<h3>Policy vs value head</h3>`;
  if (!d.scan) {
    o += `<div class="tools"><button id="scan">Scan this game</button><span class="note">${d.scanning ? "analysing every decision…" : "find decisions where the value head's guess prefers another move"}</span></div>`;
  } else {
    const rows = d.scan.rows;
    const done = rows.filter((r) => d.checks[r.pos]);
    const right = done.filter((r) => d.checks[r.pos].diff > d.checks[r.pos].ci).length;
    const wrong = done.filter((r) => d.checks[r.pos].diff < -d.checks[r.pos].ci).length;
    o += `<div class="note">${rows.length} of ${d.scan.decisions} main decisions (${Math.round((100 * rows.length) / Math.max(1, d.scan.decisions))}%) have a value-head favourite other than the policy's move.`;
    if (done.length) o += ` Checked ${done.length}: value head right <b class="qpos">${right}</b>, policy right <b class="qneg">${wrong}</b>, can't tell ${done.length - right - wrong}.`;
    o += `</div><div class="tools"><button id="check-scan">${d.checkingAll ? "Playing out…" : "Play out the top 10"}</button><button id="rescan">Rescan</button></div>`;
    o += `<table><tr><th></th><th>Policy's move</th><th>Value head's move</th><th title="predicted gap (value guess)">gap</th><th>played out</th></tr>`;
    for (const r of rows.slice(0, d.showAllScan ? rows.length : 10)) {
      const ck = d.checks[r.pos];
      o += `<tr class="jump${r.pos === d.pos ? " here" : ""}" data-pos="${r.pos}"><td>${r.pos}<br>${dot(r.mover)}${when(r)}</td>
        <td>${esc(r.policy.text)}<br><span class="note">${(100 * r.policy.prior).toFixed(0)}% · guess ${sgn(r.policy.guess)}</span></td>
        <td>${esc(r.value.text)}<br><span class="note">${(100 * r.value.prior).toFixed(1)}% · guess ${sgn(r.value.guess)}</span></td>
        <td class="num">${sgn(r.gap)}</td>
        <td class="num">${ck ? verdict(ck) : `<button class="tst" data-check="${r.pos}">test</button>`}</td></tr>`;
    }
    o += `</table>`;
    if (rows.length > 10 && !d.showAllScan) o += `<div class="note"><a href="#" id="scan-all">show all ${rows.length}</a></div>`;

    // Surprises.
    // Nets' own low-probability picks (temperature-1 samples) first; bots
    // and humans don't follow the policy, so theirs are expected.
    const isNet = (r) => /^(net|search):/.test(r.by);
    const sp = [...d.scan.surprises].sort((a, b) => isNet(b) - isNet(a) || a.prior - b.prior);
    o += `<h3>Surprising moves <span class="note">played moves the advisor's policy gave under 5%</span></h3>`;
    if (!sp.length) o += `<div class="note">None.</div>`;
    else {
      o += `<table>`;
      for (const r of sp.slice(0, 8)) o += `<tr class="jump${r.pos === d.pos ? " here" : ""}" data-pos="${r.pos}"><td>${r.pos}<br>${dot(r.mover)}${when(r)}</td><td>${esc(r.text)}<br><span class="note">by ${esc(agentLabel(r.by))}</span></td><td class="num">${(100 * r.prior).toFixed(1)}%</td></tr>`;
      o += `</table>`;
      if (sp.length > 8) o += `<div class="note">…and ${sp.length - 8} more.</div>`;
    }
  }

  // Swings.
  const sw = swings(d.trace, d.log);
  if (sw.length) {
    const drops = [...sw].sort((a, b) => a.d - b.d).slice(0, 6);
    const gains = [...sw].sort((a, b) => b.d - a.d).slice(0, 4);
    o += `<h3>Biggest swings <span class="note">mover's predicted margin across one action, cards drawn included</span></h3><table>`;
    for (const r of [...drops, ...gains]) o += `<tr class="jump${r.pos === d.pos ? " here" : ""}" data-pos="${r.pos}"><td>${r.pos}<br>${dot(r.actor)}${when(r)}</td><td>${esc(r.text)}</td><td class="num ${r.d >= 0 ? "qpos" : "qneg"}">${sgn(r.d)}</td></tr>`;
    o += `</table>`;
  }
  return o;
}
