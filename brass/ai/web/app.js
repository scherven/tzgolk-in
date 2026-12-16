// Brass Lab: the page's controller.
"use strict";

let S = null;          // static board data
let NETS = [];         // trained nets found by the server
let cur = null;        // the position being viewed (server JSON)
let LOG = null;        // the line's log
let TRACE = null;      // advisor values per position
let TRACE_VP = null;   // actual VP per position
let pos = 0;           // viewed position
let follow = true;     // keep viewing the end as the game advances
let showAll = false, hoverI = null, boardFilter = null, auto = null, busy = false, pendingI = null;
const thinkCache = new Map();
// Diagnosis state (cleared whenever the line changes).
const CHECKS = new Map();   // "pos|advisor" -> {base, n, rows: {action: row}}
const PLAYOUTS = new Map(); // "pos|advisor" -> play-out of the position
let checking = false;
const DIAG = { scan: null, checks: {}, scanning: false, checkingAll: false, showAllScan: false };
let lineVer = 0;       // bumps whenever the line changes

const $ = (id) => document.getElementById(id);

async function api(path, params = {}, method = "GET") {
  const qs = new URLSearchParams(params).toString();
  const r = await fetch(path + (qs ? "?" + qs : ""), { method });
  const j = await r.json();
  if (j.error) throw new Error(j.error);
  return j;
}
function showErr(e) { $("err").textContent = e ? String(e.message || e) : ""; }

// ---------------------------------------------------------------- agents

function netLabel(path) {
  const m = /runs\/([^/]+)\/nets\/i0*(\d+)\.safetensors/.exec(path);
  if (m) return `${m[1]} #${m[2]}`;
  const l = /runs\/([^/]+)\/nets\/latest/.exec(path);
  return l ? `${l[1]} latest` : path.split("/").pop();
}
function agentLabel(spec) {
  if (!spec) return "?";
  if (spec === "you" || spec === "human") return "you";
  if (spec === "random") return "random";
  if (spec.startsWith("bot:")) return spec.slice(4) + " bot";
  if (spec.startsWith("bz:")) return "BrassZero #" + spec.slice(3);
  if (spec.startsWith("net:")) return "net " + netLabel(spec.slice(4).split("@")[0]);
  if (spec.startsWith("search:")) return "search " + netLabel(spec.slice(7).split("@")[0]);
  return spec;
}
const SEARCH_OPTS = "sims=16,k=4,turns=10";
function agentOptions(withPlain) {
  let o = withPlain ? `<option value="human">You (human)</option><option value="bot:greedy">Greedy bot</option><option value="random">Random</option>` : "";
  const runs = {};
  for (const n of NETS) (runs[n.run] = runs[n.run] || []).push(n);
  for (const [run, ns] of Object.entries(runs)) {
    o += `<optgroup label="${run} (${ns[0].players}p-trained)">`;
    for (const n of ns) {
      const it = +n.iter.slice(1);
      o += `<option value="net:${n.path}">${run} ${n.latest ? "latest (now #" + it + ")" : "#" + it} · policy</option>`;
      if (n.latest) o += `<option value="search:${n.path}@${SEARCH_OPTS}">${run} #${it} · + search</option>`;
    }
    o += `</optgroup>`;
  }
  return o;
}
function defaultNet() {
  const pick = NETS.find((n) => n.run === "4p-b" && n.latest) || NETS.find((n) => n.latest);
  return pick ? "net:" + pick.path : "bot:greedy";
}
function buildSeatSelects() {
  const n = +$("np").value;
  const old = [...document.querySelectorAll(".seat")].map((s) => s.value);
  let o = "";
  for (let s = 0; s < n; s++) o += `<label title="${S.seat_names[s]}"><span class="seatdot" style="background:${SEAT_COLOR[s]}"></span><select class="seat seatsel">${agentOptions(true)}</select></label>`;
  $("seatsels").innerHTML = o;
  document.querySelectorAll(".seat").forEach((sel, i) => { sel.value = old[i] || defaultNet(); if (!sel.value) sel.value = "bot:greedy"; sel.onchange = changeSeats; });
}
async function changeSeats() {
  if (!cur) return;
  const seats = [...document.querySelectorAll(".seat")].map((s) => s.value);
  if (seats.length !== cur.state.n) return;
  try { await api("/api/seats", { seats: seats.join("|") }, "POST"); showErr(); } catch (e) { showErr(e); }
}

// ---------------------------------------------------------------- loading

function hideParam() {
  if ($("showhands").checked || !cur) return "";
  // Show only the hands of human seats.
  return (cur.seats || []).map((s, i) => (s === "human" ? -1 : i)).filter((i) => i >= 0).join(",");
}
async function loadPos(p) {
  const j = await api("/api/position", { pos: p, hide: hideParam() });
  cur = j; pos = j.pos;
  render();
  maybeThink();
}
async function afterChange(j) {
  lineVer++; thinkCache.clear(); TRACE = null;
  CHECKS.clear(); PLAYOUTS.clear(); DIAG.scan = null; DIAG.checks = {};
  LOG = await api("/api/log");
  if (follow || pos > j.len) pos = j.len;
  await loadPos(pos);
  loadTrace();
}
async function mutate(path, params = {}) {
  if (busy) return;
  busy = true;
  try { const j = await api(path, params, "POST"); showErr(); await afterChange(j); return j; }
  catch (e) { showErr(e); stopAuto(); }
  finally { busy = false; }
}

async function newGame() {
  stopAuto();
  const seats = [...document.querySelectorAll(".seat")].map((s) => s.value);
  const params = { n: $("np").value, seats: seats.join("|") };
  if ($("deal").value.trim()) params.deal = $("deal").value.trim();
  follow = true;
  const j = await mutate("/api/new", params);
  if (j) $("deal").placeholder = "deal " + j.deal;
}

// The analysis shown: the decider's own, else the advisor's (fetched).
function thinkFor(c) {
  if (!c || c.state.over) return null;
  if (c.taken && c.taken.think) return c.taken.think;
  return thinkCache.get(c.pos + "|" + $("advisor").value) || null;
}
let thinking = false;
async function maybeThink() {
  const adv = $("advisor").value;
  if (!cur || cur.state.over || (cur.taken && cur.taken.think) || !adv) return;
  const k = cur.pos + "|" + adv, ver = lineVer;
  if (thinkCache.has(k)) return;
  thinking = true; render();
  try {
    const th = await api("/api/think", { pos: cur.pos, advisor: adv });
    if (ver === lineVer) thinkCache.set(k, th);
  } catch (e) { showErr(e); }
  thinking = false;
  render();
}
let traceTimer = null;
function loadTrace() {
  clearTimeout(traceTimer);
  traceTimer = setTimeout(async () => {
    const adv = $("advisor").value;
    if (!adv || !LOG) return;
    try { const j = await api("/api/trace", { advisor: adv }); TRACE = j.values; TRACE_VP = j.vp; renderChartPanel(); renderDiagPanel(); } catch (e) { showErr(e); }
  }, 300);
}

// ---------------------------------------------------------------- rendering

function render() {
  if (!cur) return;
  const st = cur.state;
  const th = thinkFor(cur);
  const dist = distOf(th, $("heat").value);
  const ov = overlayOf(cur.legal, dist);
  const marks = [];
  if (cur.taken) { const a = cur.legal.find((x) => x.id === cur.taken.action); if (a) marks.push({ target: a.target, cls: "chosen" }); }
  if (hoverI !== null && cur.legal[hoverI]) marks.push({ target: cur.legal[hoverI].target, cls: "hov" });
  $("boardwrap").innerHTML = renderBoard(S, st, ov, marks);
  $("status").innerHTML = statusHtml(st);
  $("players").innerHTML = st.players.map((pl, s) => playerHtml(st, pl, s, ov)).join("");
  renderThinkPanel(th);
  renderTimeline();
  renderLog();
  renderChartPanel();
  renderDiagPanel();
  wireBoard();
}

function canPlayHere() {
  if (!cur || cur.state.over) return false;
  return true; // at the end: play the move; earlier: explore a branch
}
function renderThinkPanel(th) {
  const atEnd = cur.pos === cur.len;
  const ui = { showAll, heat: $("heat").value, loading: thinking, canPlay: canPlayHere(),
    playLabel: atEnd ? "play this move" : "explore this move instead (starts a branch)",
    filter: boardFilter, pending: pendingI, checking };
  if (th) {
    const k = cur.pos + "|" + th.advisor;
    ui.checks = CHECKS.get(k) || null;
    ui.playout = PLAYOUTS.get(k) || null;
    ui.checkBase = checkBase(th);
  }
  $("think").innerHTML = renderThink(cur, th, ui) + (boardFilter ? `<div class="note">Filtered to one board target · <a href="#" id="clearfilter">show all</a></div>` : "");
  const sa = $("showall"); if (sa) sa.onclick = (e) => { e.preventDefault(); showAll = true; render(); };
  const cf = $("clearfilter"); if (cf) cf.onclick = (e) => { e.preventDefault(); boardFilter = null; render(); };
  const tp = $("test-pred"); if (tp) tp.onclick = () => th && testPrediction(th);
  const ct = $("check-top"); if (ct) ct.onclick = () => th && checkMoves(th, topMoves(th));
  document.querySelectorAll("button.tst[data-test]").forEach((b) => (b.onclick = (e) => { e.stopPropagation(); checkMoves(th, [cur.legal[+b.dataset.test].id]); }));
  const ey = $("explore-yes"); if (ey) ey.onclick = () => { const i = pendingI; pendingI = null; playIdx(i, true); };
  const en = $("explore-no"); if (en) en.onclick = () => { pendingI = null; render(); };
  document.querySelectorAll("table.cand tr[data-i]").forEach((tr) => {
    const i = +tr.dataset.i;
    tr.onmouseenter = () => { hoverI = i; renderBoardOnly(); };
    tr.onmouseleave = () => { hoverI = null; renderBoardOnly(); };
    tr.onclick = () => playIdx(i);
  });
}
// The move other moves are measured against: the one played, else the net's choice.
function checkBase(th) {
  if (cur.taken) return cur.taken.action;
  return th.legal[th.net_choice];
}
function topMoves(th) {
  const p = cur.state.mover, idx = th.legal.map((_, i) => i);
  const byPrior = [...idx].sort((a, b) => th.prior[b] - th.prior[a]).slice(0, 5);
  const g = (i) => (th.after[i] ? margin(th.after[i], p) : -Infinity);
  const byGuess = [...idx].sort((a, b) => g(b) - g(a))[0];
  return [...new Set([...byPrior, byGuess, th.net_choice])].map((i) => th.legal[i]);
}
async function checkMoves(th, actions) {
  if (checking) return;
  const pos0 = cur.pos, k = pos0 + "|" + th.advisor, base = checkBase(th), ver = lineVer;
  checking = true; render();
  try {
    const j = await api("/api/check", { pos: pos0, advisor: th.advisor, base, actions: actions.join(","), n: 200 });
    if (ver === lineVer) {
      const prev = CHECKS.get(k) || { base, n: j.n, rows: {} };
      for (const r of j.rows) prev.rows[r.action] = r;
      CHECKS.set(k, prev);
    }
  } catch (e) { showErr(e); }
  checking = false; render();
}
async function testPrediction(th) {
  const pos0 = cur.pos, ver = lineVer;
  try {
    const j = await api("/api/playout", { pos: pos0, advisor: th.advisor, n: 400 });
    if (ver === lineVer) PLAYOUTS.set(pos0 + "|" + th.advisor, j);
  } catch (e) { showErr(e); }
  render();
}

// ---------------------------------------------------------------- diagnose

function renderDiagPanel() {
  const d = { ...DIAG, advisor: $("advisor").value, trace: TRACE, log: LOG, pos };
  $("diag").innerHTML = renderDiag(d);
  const on = (id, f) => { const el = $(id); if (el) el.onclick = (e) => { e.preventDefault(); f(); }; };
  on("scan", scanGame); on("rescan", scanGame);
  on("scan-all", () => { DIAG.showAllScan = true; renderDiagPanel(); });
  on("check-scan", () => checkScan(DIAG.scan.rows.slice(0, 10)));
  document.querySelectorAll("#diag button[data-check]").forEach((b) => (b.onclick = (e) => {
    e.stopPropagation(); checkScan(DIAG.scan.rows.filter((r) => r.pos === +b.dataset.check));
  }));
  document.querySelectorAll("#diag tr.jump").forEach((tr) => (tr.onclick = () => { follow = false; go(+tr.dataset.pos); }));
}
async function scanGame() {
  const adv = $("advisor").value;
  if (!adv) return;
  DIAG.scanning = true; renderDiagPanel();
  const ver = lineVer;
  try {
    const j = await api("/api/scan", { advisor: adv });
    if (ver === lineVer) { DIAG.scan = j; DIAG.checks = {}; DIAG.showAllScan = false; }
  } catch (e) { showErr(e); }
  DIAG.scanning = false; renderDiagPanel();
}
// Settle disagreements: value head's move vs the policy's, paired play-outs.
async function checkScan(rows) {
  if (DIAG.checkingAll || !DIAG.scan) return;
  DIAG.checkingAll = true; renderDiagPanel();
  const ver = lineVer, adv = DIAG.scan.advisor;
  for (const r of rows) {
    if (DIAG.checks[r.pos]) continue;
    try {
      const j = await api("/api/check", { pos: r.pos, advisor: adv, base: r.policy.action, actions: r.value.action, n: 200 });
      if (ver !== lineVer) break;
      const v = j.rows.find((x) => x.action === r.value.action);
      DIAG.checks[r.pos] = { ...v, n: j.n };
      renderDiagPanel();
    } catch (e) { showErr(e); break; }
  }
  DIAG.checkingAll = false; renderDiagPanel();
}

function renderBoardOnly() {
  const th = thinkFor(cur);
  const ov = overlayOf(cur.legal, distOf(th, $("heat").value));
  const marks = [];
  if (cur.taken) { const a = cur.legal.find((x) => x.id === cur.taken.action); if (a) marks.push({ target: a.target, cls: "chosen" }); }
  if (hoverI !== null && cur.legal[hoverI]) marks.push({ target: cur.legal[hoverI].target, cls: "hov" });
  $("boardwrap").innerHTML = renderBoard(S, cur.state, ov, marks);
  $("players").innerHTML = cur.state.players.map((pl, s) => playerHtml(cur.state, pl, s, ov)).join("");
  wireBoard();
}
async function playIdx(i, sure) {
  const a = cur.legal[i];
  if (!a) return;
  if (cur.pos < cur.len && !sure) { pendingI = i; render(); return; }
  follow = true; boardFilter = null; showAll = false;
  await mutate("/api/play", { pos: cur.pos, action: a.id });
}
function wireBoard() {
  // Clicking a board target filters the candidate list to moves that use it.
  document.querySelectorAll("svg.board [data-slot]").forEach((el) => {
    el.style.cursor = "pointer";
    el.onclick = () => { const s = +el.dataset.slot; boardFilter = (a) => a.target.slot === s; showAll = true; render(); };
  });
  document.querySelectorAll("svg.board path[data-link]").forEach((el) => {
    el.style.cursor = "pointer";
    el.onclick = () => { const l = +el.dataset.link; boardFilter = (a) => a.target.link === l; showAll = true; render(); };
  });
}

function marketHtml(count, cap, cls) {
  let o = `<span class="market">`;
  for (let k = 0; k < cap; k++) o += `<span class="sp ${k >= cap - count ? cls : ""}"></span>`;
  return o + `</span>`;
}
function statusHtml(st) {
  const order = st.order.map((s) => `<span class="seatdot" style="background:${SEAT_COLOR[s]}" title="${S.seat_names[s]}"></span>`).join("→");
  let o = `<span class="big">${st.era === 0 ? "Canal" : "Rail"} era · round ${st.round}</span>`;
  o += `<span>turn order ${order}</span><span>${st.actions} action${st.actions === 1 ? "" : "s"} left this turn</span>`;
  o += `<span>${icon("card", 16)} deck ${st.deck}</span>`;
  o += `<span>${icon("cube-coal", 16)} ${marketHtml(st.coal, S.coal_cap, "c")} £${st.coal_price}</span>`;
  o += `<span>${icon("cube-iron", 16)} ${marketHtml(st.iron, S.iron_cap, "i")} £${st.iron_price}</span>`;
  if (st.over) o += `<span class="big">Final: ${st.scores.map((v, s) => `<span style="color:${s === 3 ? "#777" : SEAT_COLOR[s]}">${v}</span>`).join(" · ")}</span>`;
  return o;
}

function cardHtml(c, n, ov) {
  const name = S.cards[c];
  const hot = ov && ov.card && ov.card[c] ? ` hot" title="discard: ${Math.round(100 * ov.card[c])}%` : "";
  const ic = c < 20 ? icon("card", 13) : c === 25 || c === 26 ? icon("wild", 13) : c === 24 ? icon("cotton", 13) + icon("manu", 13) : indIcon({ 20: 2, 21: 1, 22: 4, 23: 5 }[c], 13);
  const short = name.replace(" card", "").replace("Cotton/Manufacturer", "Cotton/Manu");
  return `<span class="card${c >= 25 ? " wild" : ""}${hot}">${ic}${esc(short)}${n > 1 ? " ×" + n : ""}${ov && ov.card && ov.card[c] ? " <b>" + Math.round(100 * ov.card[c]) + "%</b>" : ""}</span>`;
}
function playerHtml(st, pl, s, ov) {
  const spec = (cur.seats || [])[s];
  const mover = st.mover === s;
  let o = `<div class="panel player${mover ? " mover" : ""}" style="--pc:${SEAT_COLOR[s] === "#e9e6df" ? "#9b968c" : SEAT_COLOR[s]}">`;
  o += `<div class="phead"><span class="who" style="color:${s === 3 ? "#6b675f" : SEAT_COLOR[s]}">${S.seat_names[s]}</span><span class="agent">${agentLabel(spec)}</span><span class="vp">${icon("vp", 18)} ${pl.vp}</span></div>`;
  o += `<div class="stats"><span class="chip" title="money">${icon("money", 15)} £${pl.money}</span>`;
  o += `<span class="chip" title="income level (track space ${pl.inc})">${icon("income", 15)} ${pl.income >= 0 ? "+" : ""}${pl.income}</span>`;
  o += `<span class="chip" title="spent this round (decides turn order)">spent £${pl.spent}</span>`;
  o += `<span class="chip" title="links on the board">${icon(st.era === 0 ? "canal" : "rail", 15)} ${pl.links}</span>`;
  o += `<span class="chip" title="VP if the era were scored right now">${icon("vp", 13)} era-end ${pl.vp_if_era_ended}</span></div>`;
  o += `<div class="mat">`;
  for (let i = 0; i < 6; i++) {
    const m = pl.mat[i], nx = m.next;
    const hot = ov && ov.ind && ov.ind[i] && mover ? `box-shadow:0 0 0 2px var(--hot)` : "";
    const tip = nx ? `${S.ind_names[i]} ${ROMAN[nx.level]}: £${nx.cost}${nx.coal ? ", " + nx.coal + " coal" : ""}${nx.iron ? ", " + nx.iron + " iron" : ""}${nx.beer ? ", sells for " + nx.beer + " beer" : ""}; flipped: ${nx.vp} VP, +${nx.income} income, ${nx.link} link VP${nx.canal && !nx.rail ? "; canal era only" : ""}${!nx.canal ? "; rail era only" : ""}${!nx.dev ? "; can't be developed" : ""}` : "none left";
    o += `<div class="m${nx ? "" : " out"}" title="${tip}" style="${hot}">${indIcon(i, 20)}<br><b>${nx ? ROMAN[nx.level] : "–"}</b> <span class="note">×${m.left}</span>${hot ? `<br><b style="color:#b45a00">${Math.round(100 * ov.ind[i])}%</b>` : ""}</div>`;
  }
  o += `</div><div class="hand">`;
  if (pl.hand.length) o += pl.hand.map((h) => cardHtml(h.card, h.n, mover ? ov : null)).join("");
  else o += `<span class="note">${pl.hand_size} cards (hidden)</span>`;
  if (pl.facedown !== null && pl.facedown !== undefined) o += `<span class="card" title="face-down discard (hidden from everyone)" style="opacity:.6">${icon("card", 13)}↓ ${esc(S.cards[pl.facedown])}</span>`;
  return o + `</div></div>`;
}

function renderTimeline() {
  const sl = $("slider");
  sl.max = cur.len; sl.value = cur.pos;
  const st = cur.state;
  $("poslabel").textContent = `position ${cur.pos} / ${cur.len} · ${st.era === 0 ? "Canal" : "Rail"} r${st.round}${cur.pos === cur.len ? " (latest)" : ""}`;
  const b = $("branch");
  if (cur.branch) {
    b.style.display = "inline-block";
    b.innerHTML = `Exploring a branch from position ${cur.branch.at} <button id="b-main">Back to the game</button>`;
    $("b-main").onclick = async () => { follow = false; const j = await mutate("/api/main"); if (j && j.result) await loadPos(j.result.at); };
  } else b.style.display = "none";
}
function renderLog() {
  if (!LOG) return;
  let o = "", last = null;
  if (LOG.start_events.length) o += `<div class="sub">${LOG.start_events.length} setup events</div>`;
  LOG.rows.forEach((r, i) => {
    const key = r.era + "/" + r.round;
    if (key !== last) { o += `<div class="rnd">${r.era === 0 ? "Canal" : "Rail"} era · round ${r.round}</div>`; last = key; }
    const main = r.kind === 0;
    o += `<div class="row${i === pos ? " cur" : ""}" data-i="${i}"><span class="n">${i}</span><span class="seatdot" style="background:${SEAT_COLOR[r.actor]}"></span><span class="${main ? "" : "sub"}">${r.thought ? "💭 " : ""}${esc(r.text)}</span></div>`;
  });
  if (cur.state.over) o += `<div class="rnd">Game over</div>`;
  const el = $("log");
  const atBottom = el.scrollTop + el.clientHeight >= el.scrollHeight - 30;
  el.innerHTML = o;
  el.querySelectorAll(".row").forEach((r) => (r.onclick = () => { follow = false; loadPos(+r.dataset.i); }));
  const c = el.querySelector(".row.cur");
  if (c) c.scrollIntoView({ block: "nearest" }); else if (atBottom) el.scrollTop = el.scrollHeight;
}
function renderChartPanel() {
  $("chart").innerHTML = renderChart(TRACE, LOG && LOG.rows, pos, cur ? cur.state.n : 4, TRACE_VP);
  const svg = $("chartsvg");
  if (svg && TRACE) svg.onclick = (e) => {
    const r = svg.getBoundingClientRect();
    const x = ((e.clientX - r.left) / r.width) * 460;
    const i = Math.round(((x - 30) / (460 - 34)) * (TRACE.length - 1));
    follow = false; loadPos(Math.max(0, Math.min(TRACE.length - 1, i)));
  };
}

// ---------------------------------------------------------------- navigation

function go(p) { follow = p >= (cur ? cur.len : 0); showAll = false; boardFilter = null; pendingI = null; return loadPos(Math.max(0, Math.min(cur.len, p))); }
function mainAction(dir) {
  if (!LOG) return;
  let i = pos + dir;
  while (i >= 0 && i < LOG.rows.length && LOG.rows[i].kind !== 0) i += dir;
  go(Math.max(0, Math.min(cur.len, i)));
}
function stopAuto() { if (auto) { clearInterval(auto); auto = null; $("b-auto").classList.remove("on"); $("b-auto").textContent = "Auto ▶"; } }
function toggleAuto() {
  if (auto) return stopAuto();
  follow = true;
  $("b-auto").classList.add("on"); $("b-auto").textContent = "Auto ❚❚";
  auto = setInterval(async () => {
    if (busy) return;
    const j = await mutate("/api/run", { until: "action" });
    if (!j || !j.result || j.result.steps === 0 || j.state.over) stopAuto();
  }, 700);
}

// Games recorded by the BrassZero bridge, replayed in our engine.
async function loadReplayList() {
  try {
    const rs = (await api("/api/replays")).replays;
    if (!rs.length) return;
    const sel = $("replay");
    sel.style.display = "";
    sel.innerHTML = `<option value="">Replays vs BrassZero…</option>` + rs.map((r) => {
      const who = r.seats.map((s, k) => `${S.seat_names[k]}: ${s.startsWith("ours:") ? "ours" : agentLabel(s)} ${r.vp[k]}`).join(", ");
      return `<option value="${r.i}">#${r.i} deal ${r.deal}: ${who}</option>`;
    }).join("");
    sel.onchange = async () => {
      if (sel.value === "") return;
      stopAuto(); follow = false;
      const j = await mutate("/api/load", { i: sel.value });
      if (j) await go(0);
    };
  } catch (e) { showErr(e); }
}

async function init() {
  S = await api("/api/static");
  NETS = (await api("/api/nets")).nets;
  $("advisor").innerHTML = `<option value="">(none)</option>` + agentOptions(false);
  $("advisor").value = defaultNet().startsWith("net:") ? defaultNet() : "";
  buildSeatSelects();
  $("np").onchange = buildSeatSelects;
  $("newgame").onclick = newGame;
  loadReplayList();
  $("b-step").onclick = () => mutate("/api/step");
  for (const u of ["action", "turn", "round", "end"]) $("b-" + u).onclick = () => { follow = true; mutate("/api/run", { until: u }); };
  $("b-auto").onclick = toggleAuto;
  $("advisor").onchange = () => { TRACE = null; DIAG.scan = null; DIAG.checks = {}; render(); maybeThink(); loadTrace(); };
  $("heat").onchange = render;
  $("showhands").onchange = () => loadPos(pos);
  $("slider").oninput = (e) => go(+e.target.value);
  $("t-start").onclick = () => go(0);
  $("t-end").onclick = () => go(cur.len);
  $("t-prev").onclick = () => go(pos - 1);
  $("t-next").onclick = () => go(pos + 1);
  $("t-pa").onclick = () => mainAction(-1);
  $("t-na").onclick = () => mainAction(1);
  document.addEventListener("keydown", (e) => {
    if (e.target.tagName === "INPUT" || e.target.tagName === "SELECT") return;
    const k = e.key;
    if (k === "ArrowLeft") { e.shiftKey ? mainAction(-1) : go(pos - 1); e.preventDefault(); }
    else if (k === "ArrowRight") { e.shiftKey ? mainAction(1) : go(pos + 1); e.preventDefault(); }
    else if (k === "Home") go(0);
    else if (k === "End") go(cur.len);
    else if (k === "s") mutate("/api/step");
    else if (k === "a") mutate("/api/run", { until: "action" });
    else if (k === "t") mutate("/api/run", { until: "turn" });
    else if (k === "r") mutate("/api/run", { until: "round" });
    else if (k === "e") mutate("/api/run", { until: "end" });
    else if (k === " ") { toggleAuto(); e.preventDefault(); }
  });
  try {
    const j = await api("/api/position");
    cur = j; pos = j.len;
    LOG = await api("/api/log");
    render(); maybeThink(); loadTrace();
  } catch (e) {
    await newGame();
  }
}
init().catch(showErr);
