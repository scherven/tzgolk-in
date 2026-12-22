import sys
p = sys.argv[1]; t = open(p).read()
R = [
# tabs
('<a data-tab="overview" class="on">overview</a><a data-tab="17lands">17lands</a><a data-tab="watch">watch</a>',
 '<a data-tab="runs" class="on">runs</a><a data-tab="gameplay">gameplay</a><a data-tab="watch">watch</a>'),
# sections
("""<section id="tab-overview">
  <h2>Computers</h2>
  <div class="scroll"><table id="machines"></table></div>
  <div class="health" id="mwarn" style="margin-top:4px"></div>
  <h2>Runs</h2>
  <div class="scroll"><table id="runs"></table></div>
  <h2 id="runTitle"></h2>
  <div id="runView" hidden>
  <div class="health" id="health"></div>
  <div class="rails" id="rails"></div>
  <h3>Is it learning?</h3>
  <div class="charts big" id="learn"></div>
  <h3>Sampled games <span class="dim" id="gamesNote"></span></h3>
  <div id="games"></div>
  <h3>Latest iteration</h3>""",
"""<section id="tab-runs">
  <h2>Computers</h2>
  <div class="scroll"><table id="machines"></table></div>
  <div class="health" id="mwarn" style="margin-top:4px"></div>
  <div class="charts" id="machHist"></div>
  <h2>Runs</h2>
  <div class="scroll"><table id="runs"></table></div>
  <h2 id="runTitle"></h2>
  <div id="runView" hidden>
  <div class="health" id="health"></div>
  <div class="rails" id="rails"></div>
  <h3>Latest iteration</h3>"""),
("""<section id="tab-17lands" hidden>
  <div class="top" style="margin-top:6px"><span>run <select id="hRun"></select></span><span>our sample: last <select id="hLast"><option>5</option><option selected>20</option><option>100</option><option value="0">all</option></select> analysed iterations</span><span class="dim" id="hNote"></span></div>
  <div id="human"></div>
</section>""",
"""<section id="tab-gameplay" hidden>
  <div class="top" style="margin-top:6px"><span>run <select id="gRun"></select></span><span>sampled games: last <select id="hLast"><option>5</option><option selected>20</option><option>100</option><option value="0">all</option></select> analysed iterations</span></div>
  <h2 id="gTitle"></h2>
  <h3>Is it learning?</h3>
  <div class="charts big" id="learn"></div>
  <h3>Sampled games <span class="dim" id="gamesNote"></span></h3>
  <div id="games"></div>
  <h3>Against 17Lands <span class="dim" id="hNote"></span></h3>
  <div id="human"></div>
</section>"""),
# state + setTab
("""let cluster = [], selected = localStorage.getItem("trainctl-run"), logs = {}, tab = location.hash.slice(1) || "overview";""",
 """const TABS = { overview: "runs", "17lands": "gameplay" };  // old bookmarks
let cluster = [], selected = localStorage.getItem("trainctl-run"), logs = {}, tab = TABS[location.hash.slice(1)] || location.hash.slice(1) || "runs";"""),
("""  tab = t; location.hash = t;
  document.querySelectorAll(".top a").forEach(a => a.classList.toggle("on", a.dataset.tab === t));
  $("#tab-overview").hidden = t !== "overview"; $("#tab-watch").hidden = t !== "watch"; $("#tab-17lands").hidden = t !== "17lands";
  if (t === "watch") loadWatches();
  if (t === "17lands") loadHuman();""",
"""  tab = TABS[t] || t; if (!["runs", "gameplay", "watch"].includes(tab)) tab = "runs"; location.hash = tab;
  document.querySelectorAll(".top a").forEach(a => a.classList.toggle("on", a.dataset.tab === tab));
  for (const s of ["runs", "gameplay", "watch"]) $(`#tab-${s}`).hidden = s !== tab;
  if (tab === "watch") loadWatches();
  if (tab === "runs") drawMachines();
  if (tab !== "watch" && logs.run === selected) drawRun();"""),
("""  if (selected && tab === "overview") await loadLog();
  if (tab === "17lands") await loadHuman(true);""",
 """  drawGRun();
  if (selected && tab !== "watch") await loadLog();"""),
('addEventListener("resize", () => tab === "overview" && drawRun());',
 'addEventListener("resize", () => { if (tab !== "watch") { drawRun(); if (tab === "runs") drawMachines(); } });'),
# row click -> selectRun
("""  if (tr) { selected = tr.dataset.run; localStorage.setItem("trainctl-run", selected); logs = {}; drawRuns(); loadLog(); }""",
 """  if (tr) selectRun(tr.dataset.run);"""),
("""async function loadLog() {""",
 """function selectRun(run) { selected = run; localStorage.setItem("trainctl-run", selected); logs = {}; drawRuns(); drawGRun(); loadLog(); }
// The gameplay page's run picker: runs with games to look at first.
function drawGRun() {
  const rs = allRuns().sort((a, b) => (!!layerOf(b.bin) - !!layerOf(a.bin)) || (b.running - a.running) || a.run.localeCompare(b.run));
  $("#gRun").innerHTML = rs.map(r => `<option ${r.run === selected ? "selected" : ""} value="${esc(r.run)}">${esc(r.run)}${r.running ? " (training)" : ""}${layerOf(r.bin) ? "" : " · no games"}</option>`).join("");
}
async function loadLog() {"""),
# machine history charts
("""  $("#mwarn").innerHTML = w.map(""",
 """  // Last hour per computer: CPU and GPU in %, memory and swap in GB (x: minutes ago).
  if (tab === "runs") {
    const now = Date.now() / 1000, hs = ok.filter(m => (m.live_hist || []).length > 1), boxes = [];
    for (const m of hs) {
      const s = (i) => m.live_hist.filter(x => typeof x[i] === "number").map(x => [Math.round((x[0] - now) / 6) / 10, x[i]]);
      boxes.push({ title: `${m.name}: CPU and GPU %`, legend: "solid: CPU · dashed: GPU · x: minutes ago", ser: [{ name: "cpu", pts: s(1) }, { name: "gpu", pts: s(2), dash: true }], y0: 0, y1: 100 });
      boxes.push({ title: `${m.name}: memory and swap GB`, legend: `solid: memory${m.live?.mem_total_gb ? ` (of ${m.live.mem_total_gb})` : ""} · dashed: swap`, ser: [{ name: "mem", pts: s(3) }, { name: "swap", pts: s(4), dash: true }], y0: 0, y1: m.live?.mem_total_gb });
    }
    $("#machHist").innerHTML = boxes.map(b => chartBox(b.title, b.legend, false)).join("");
    [...$("#machHist").querySelectorAll("svg")].forEach((svg, i) => plot(svg, boxes[i].ser.filter(x => x.pts.length), { y0: boxes[i].y0, y1: boxes[i].y1 }));
  }
  $("#mwarn").innerHTML = w.map("""),
# drawRun: titles, gate by tab
("""  $("#runTitle").textContent = selected ? `${selected}: ${rows.length} iterations logged` + (ev.length ? ` · latest eval ${ev.join(" · ")}` : " · no eval yet") : "";
  $("#runView").hidden = !rows.length;
  if (!rows.length) { for (const id of ["#last", "#charts", "#table", "#learn", "#games", "#health"]) $(id).innerHTML = ""; return; }
  $("#health").innerHTML = health(rows, info);
  $("#rails").innerHTML = rails(rows);
  const span = +$("#smooth").value;
""",
"""  $("#runTitle").textContent = selected ? `${selected}: ${rows.length} iterations logged` + (ev.length ? ` · latest eval ${ev.join(" · ")}` : " · no eval yet") : "";
  $("#gTitle").textContent = selected ? `${selected}${info.bin ? ` · ${layerOf(info.bin) || info.bin}` : ""}${info.running ? " · training" : ""}` : "";
  $("#runView").hidden = !rows.length;
  if (tab === "gameplay") {
    drawHigh(evals, hp, games, info);
    return;
  }
  if (!rows.length) { for (const id of ["#last", "#charts", "#table", "#health", "#rails"]) $(id).innerHTML = ""; return; }
  $("#health").innerHTML = health(rows, info);
  $("#rails").innerHTML = rails(rows);
  const span = +$("#smooth").value;
"""),
("""  // Is it learning? Small multiples on one x axis (iterations), one scale each.
  const panels = [];""",
 """  drawLow(rows, span);
}

// ---- gameplay page: evals, held-out human picks, sampled games, 17Lands comparison
function drawHigh(evals, hp, games, info) {
  const rows = logs.rows || [];
  // Is it learning? Small multiples on one x axis (iterations), one scale each.
  const panels = [];"""),
("""  const ms = series(rows, "mean_score");
  if (ms.length) panels.push({ key: "mean_score", title: "training score", legend: span ? `faint: raw · solid: ${span}-iteration average` : "",
    ser: span ? [{ name: "raw", pts: ms, faint: true }, { name: `avg ${span}`, pts: ema(ms, span) }] : [{ name: "score", pts: ms }] });
""", ""),
("""  drawGames(games, info);
""",
 """  drawGames(games, info);
  drawHuman();
}

// ---- runs page: every logged number
function drawLow(rows, span) {
"""),
# gameplay run picker + hLast
("""$("#hRun").onchange = (e) => { hState.run = e.target.value; localStorage.setItem("trainctl-hrun", hState.run); hState.at = 0; loadHuman(); };
$("#hLast").onchange = () => drawHuman();""",
 """$("#gRun").onchange = (e) => selectRun(e.target.value);
$("#hLast").onchange = () => drawRun();"""),
# remove loadHuman, hState.run usage
("""let hState = { run: localStorage.getItem("trainctl-hrun"), sort: "d", an: {}, at: 0 };""",
 """let hState = { sort: "d" };"""),
("""async function loadHuman(tick) {
  const runs = allRuns().filter(r => layerOf(r.bin) && /^set:/.test(r.format || ""));
  if (!hState.run || !runs.some(r => r.run === hState.run)) hState.run = runs.find(r => r.run === selected)?.run || runs[0]?.run || "";
  $("#hRun").innerHTML = runs.map(r => `<option ${r.run === hState.run ? "selected" : ""}>${esc(r.run)}</option>`).join("") || `<option value="">(no set runs)</option>`;
  const r = runs.find(x => x.run === hState.run);
  if (tick && r && hState.an[r.run] && Date.now() - hState.at < 60000) return;  // analyses change slowly
  if (r) {
    hState.at = Date.now();
    const an = await api(`/api/analysis?machine=${encodeURIComponent(r.owner)}&run=${encodeURIComponent(r.run)}`).catch(() => null);
    hState.an[r.run] = an && !an.error ? an : { games: [] };
  }
  drawHuman();
}
""", ""),
("""  const r = allRuns().find(x => x.run === hState.run);
  const fmt = r?.format || "set:FDN", layer = layerOf(r?.bin);""",
 """  const r = allRuns().find(x => x.run === selected);
  const fmt = r?.format || "set:FDN", layer = layerOf(r?.bin);"""),
("""  const games = (hState.an[hState.run]?.games || []).filter(g => !g.error && g.games);""",
 """  const games = (logs.analysis?.games || []).filter(g => !g.error && g.games);"""),
# drop the Games block from 17L (the sampled games section has it, side by side)
("""  // Games.
  const tk = Object.keys(ref.turns).map(Number).filter(t => t >= 4 && t <= 16);
  h += `<div><h3>Games</h3><table><tr><th class="l"></th><th>17Lands</th>${layer === "play" ? "<th>ours</th>" : ""}</tr>
    <tr><td class="l">mean turns</td><td>${num(ref.mean_turns)}</td>${layer === "play" ? `<td>${num(p?.mean_turns)}</td>` : ""}</tr>
    <tr><td class="l">win on the play</td><td>${num(ref.win_on_play)}</td>${layer === "play" ? `<td>${num(p?.win_on_play)}</td>` : ""}</tr>
    <tr><td class="l">win on the draw</td><td>${num(ref.win_on_draw)}</td>${layer === "play" ? `<td>${num(p?.win_on_draw)}</td>` : ""}</tr>
    ${Object.entries(ref.mulligans).map(([k, v]) => `<tr><td class="l">${k} mulligans</td><td>${(100 * v).toFixed(1)}%</td>${layer === "play" ? "<td></td>" : ""}</tr>`).join("")}
    </table><table style="margin-top:4px"><tr><th class="l">turns</th>${tk.map(t => `<th>${t}</th>`).join("")}</tr>
    <tr><td class="l">17Lands</td>${tk.map(t => `<td>${(100 * ref.turns[t] / ref.games).toFixed(1)}</td>`).join("")}</tr></table>
    <span class="dim">17Lands players win more than half their games: they are better than the average Arena opponent.</span></div>`;
""", ""),
# sampled games: window from hLast, turns per player
("""  const p = poolGames(games, 5);""", """  const p = poolGames(games, +$("#hLast").value);"""),
("""    charts.push({ title: "turns per game", legend: ref ? "dashed: 17Lands mean" : "", ser: [{ name: "turns", pts: games.filter(g => g.mean_turns != null).map(g => [g.iter, g.mean_turns]), dots: true }], refs: ref ? [{ name: "17L", y: ref.mean_turns }] : [] });""",
 """    charts.push({ title: "turns per player", legend: `ours: the game's turn counter ÷ 2${ref ? " · dashed: 17Lands mean" : ""}`, ser: [{ name: "turns", pts: games.filter(g => g.mean_turns != null).map(g => [g.iter, g.mean_turns / 2]), dots: true }], refs: ref ? [{ name: "17L", y: ref.mean_turns }] : [] });"""),
("""    h += turnHist(p.tdist, p.mean_turns, ref);
    h += `<table><tr><th class="l"></th><th>ours</th><th>17L</th></tr>
      <tr><td class="l">mean turns</td><td>${num(p.mean_turns)}</td><td>${num(ref?.mean_turns)}</td></tr>
      <tr><td class="l">win on the play</td><td>${num(p.win_on_play)}</td><td>${num(ref?.win_on_play)}</td></tr>
      <tr><td class="l">win on the draw</td><td>${num(p.win_on_draw)}</td><td>${num(ref?.win_on_draw)}</td></tr>""",
 """    h += turnHist(p.tdist, p.mean_turns, ref);
    h += `<table><tr><th class="l"></th><th>ours</th><th>17L</th></tr>
      <tr><td class="l">mean turns per player</td><td>${num(p.mean_turns / 2)}</td><td>${num(ref?.mean_turns)}</td></tr>
      <tr><td class="l">win on the play</td><td>${num(p.win_on_play)}</td><td>${num(ref?.win_on_play)}</td></tr>
      <tr><td class="l">win on the draw</td><td>${num(p.win_on_draw)}</td><td>${num(ref?.win_on_draw)}</td></tr>
      <tr><td class="l dim" colspan="3" style="white-space:normal;max-width:340px">17L rates are the 17Lands player's own, and they win about ${ref ? Math.round(100 * (ref.win_on_play + ref.win_on_draw) / 2) : 54}% of games, so both sit above 0.5. Ours are both seats of one game, so they add up to 1; compare the gap between them.</td></tr>"""),
# turn histogram in per-player turns
("""function turnHist(d, mean, ref) {
  if (!d) return "";""",
 """function turnHist(game, gmean, ref) {
  if (!game) return "";
  // Ours count the game's turns; 17Lands counts the player's own turns: halve ours (rounding up).
  const d = {}; for (const [t, c] of Object.entries(game)) d[Math.ceil(t / 2)] = (d[Math.ceil(t / 2)] || 0) + c;
  const mean = gmean == null ? null : gmean / 2;"""),
("""  return `<div><b>turns per game</b> <span class="dim">ours mean ${num(mean)}""",
 """  return `<div><b>turns per player</b> <span class="dim">ours mean ${num(mean)}"""),
]
for a, b in R:
    if t.count(a) != 1: sys.exit(f"match count {t.count(a)} for: {a[:90]!r}")
    t = t.replace(a, b)
open(p, "w").write(t); print("ok")
