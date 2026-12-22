import json, time
S = '/private/tmp/claude-501/s/206007633408/scratchpad/'
t = open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/selfplay/tools/trainctl.html').read()
snap_t = json.loads(open(S + 'snap/data.js').read()[len('window.SNAP='):-2])['cluster'][0]['live']['t']
when = time.strftime('%-d %b %Y, %H:%M', time.localtime(snap_t))

def sub(a, b):
    global t
    assert t.count(a) == 1, a[:60]
    t = t.replace(a, b)

sub('<title>Training</title>', '<title>Training dashboard</title>\n<meta name="claude:search" content="A read-only snapshot of a self-play training dashboard with two pages: a runs page with computers, run progress, health checks and every training curve, and a gameplay page with evaluation win rates, sampled-game statistics and a comparison against 17Lands human draft data. Plain system-font tables and small line charts; good is green, warnings yellow, problems red.">')
sub('</style>', """  .banner { margin: 0 -12px 8px; padding: 8px 12px; background: #c801; border-bottom: 1px solid #c804; }
  .banner b { margin-right: 6px; }
  .tour { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 6px; }
  .tour button { padding: 4px 9px; min-height: 30px; border-radius: 6px; border: 1px solid var(--line); background: Canvas; color: CanvasText; cursor: pointer; }
  .tour button:hover { border-color: currentColor; }
  details.guide { margin: 8px 0 4px; padding: 6px 10px 8px; border: 1px solid var(--line); border-radius: 8px; max-width: 980px; }
  details.guide summary { cursor: pointer; font-weight: 600; }
  details.guide dl { display: grid; grid-template-columns: minmax(120px, 190px) minmax(0, 1fr); gap: 4px 14px; margin: 8px 0 0; }
  details.guide dt { font-weight: 600; }
  details.guide dd { margin: 0; color: var(--dim); }
  @media (max-width: 600px) { details.guide dl { grid-template-columns: minmax(0, 1fr); } details.guide dd { margin-bottom: 6px; } }
</style>""")
sub('<div class="top">\n  <b>Training</b>', f"""<div class="banner"><b>Snapshot</b>taken {when} from both computers. It is read-only: start, stop, switch, helpers and watch don't act here. Pick any run to see its views.
  <div class="tour"><span class="dim">Show me:</span>
    <button data-go="runs:fdn-play-gena">a run training now</button>
    <button data-go="runs:mac-play-dense">a finished play run</button>
    <button data-go="gameplay:mac-play-dense">play: evals and games</button>
    <button data-go="gameplay:fdn-draft-1">draft: human picks and pick order</button>
    <button data-go="gameplay:mac-draft-ent03">a short draft A/B arm</button>
    <button data-go="runs:scorer-gen-a">a job run (no curves)</button>
  </div></div>
<div class="top">
  <b>Training</b>""")

G = lambda title, items: ''  # guides dropped at the user's request
_G_old = lambda title, items: '<details class="guide" open><summary>' + title + '</summary><dl>' + ''.join(f'<dt>{a}</dt><dd>{b}</dd>' for a, b in items) + '</dl></details>'
sub('<section id="tab-runs">', '<section id="tab-runs">\n' + G('How to read the runs page: is each run healthy, and are the computers keeping up?', [
  ('Computers', 'One row per computer: CPU, GPU, memory and swap now; a last-hour sparkline; how many runs it owns and trains; benchmark iterations per hour for each layer; the speed of what it runs now; its code commits.'),
  ('Warnings', 'Under the table: code that differs between computers (a switch refuses it), swap over 2 GB, memory over 90%, or a computer whose CPU and memory are not sampled.'),
  ('Last hour', 'Per computer, CPU and GPU in % and memory and swap in GB, minutes ago on the x axis. A flat GPU line during training means the run is bound by game collection on the CPU.'),
  ('Runs', 'Every run once, from the computer that owns it. State, iteration and progress bar, seconds per iteration, time left, helper computers that play part of each iteration, mirrors, and the controls. Click a row to open it below.'),
  ('Run warnings', 'A line of problems: no iteration logged for 15 minutes, Rust and PyTorch disagreeing, KL or clip too high, entropy collapsed, a critic that explains nothing or memorises its games, an idle helper, games ending on a cap.'),
  ('Health rails', 'KL, clip, critic explained variance, entropy and parity: the mean of the last 10 iterations as a marker on its healthy range (shaded). Green inside, orange near, red outside.'),
  ('Latest iteration', 'Every number the last iteration logged.'),
  ('Training numbers', 'Every logged number as a chart, grouped: progress, critic, losses, policy health, speed, computers sharing the games, parity, arena evals. Each says what good looks like and judges the latest value. Dashed lines mark a switch between computers.'),
  ('Iterations', 'The whole log as a table, newest first.'),
]))
sub('<section id="tab-gameplay" hidden>', '<section id="tab-gameplay" hidden>\n' + G('How to read the gameplay page: is the agent drafting, building and playing better, and more like strong humans?', [
  ('Run and window', 'Pick a run; runs with games come first. The window sets how many recent analysed iterations the game statistics pool (the server replays a sample of every 5th iteration).'),
  ('Is it learning?', 'Arena evals: win rate and score margin against a fixed bot and against the run\'s own older net, with 95% whiskers, the best result marked and the change since the previous eval. Draft runs add agreement with held-out 17Lands human picks, against the pretrained net\'s 0.68.'),
  ('Sampled games: play', 'Turns per player over time and as a histogram beside 17Lands (ours is the game\'s turn counter halved), games ended by a cap, win rate on the play and on the draw (the gap matters; see the note under it), the trained seat\'s win rate, mulligans and how games ended.'),
  ('Sampled games: draft', 'How closely our pick order follows human drafters over time (Spearman ρ of average pick position), and the colour pairs our decks end up in.'),
  ('Sampled games: build', 'Lands per deck over time against the 17Lands mean, colour pairs and the mana curve. No build run exists yet, so no run here shows it.'),
  ('Against 17Lands', 'The human reference for the set: colour-pair shares and win rates (ours beside it for draft and build runs), land counts and curve, and every card\'s average pick position, ours against humans as a scatter and a sortable table.'),
]))
sub('<section id="tab-watch" hidden>', '<section id="tab-watch" hidden>\n<p class="dim">Watch plays a room with a run\'s newest net and replays it in the viewer beside this list. It needs the live server, so it is empty in this snapshot.</p>')

mock = """<script src="data.js"></script>
<script>
{
  // Serve the dashboard's API from the snapshot, and freeze its clock at the snapshot time.
  const S = window.SNAP, t0 = performance.now(), T0 = S.cluster[0].live.t * 1000;
  Date.now = () => T0 + (performance.now() - t0);
  try { localStorage.getItem("x"); } catch (e) {
    const m = {}; Object.defineProperty(window, "localStorage", { value: { getItem: k => m[k] ?? null, setItem: (k, v) => { m[k] = String(v); }, removeItem: k => { delete m[k]; } } });
  }
  if (!localStorage.getItem("trainctl-run")) localStorage.setItem("trainctl-run", "mac-play-dense");
  const json = v => Promise.resolve(new Response(JSON.stringify(v), { headers: { "Content-Type": "application/json" } }));
  const real = window.fetch;
  window.fetch = (url, opt = {}) => {
    const u = new URL(url, location.href), q = Object.fromEntries(u.searchParams), p = u.pathname;
    if (!/\\/api\\//.test(p)) return real(url, opt);
    if ((opt.method || "GET") === "POST") return json({ error: "this is a snapshot: controls don't act" });
    const api = p.slice(p.lastIndexOf("/") + 1);
    if (api === "cluster") return json(S.cluster);
    if (api === "log") { const l = S.log[q.run]; return json(Array.isArray(l) ? l.filter(r => r.iter > +(q.since || 0)) : []); }
    if (api === "evals") return json(S.evals[q.run] || []);
    if (api === "analysis") return json(S.analysis[q.run] || { games: [] });
    if (api === "reference") return json(S.reference[q.set] || { error: "no reference" });
    if (api === "watches") return json([]);
    return json({ error: "not in the snapshot" });
  };
}
</script>
<script>"""
sub('<div id="tip"></div>\n<script>', '<div id="tip"></div>\n' + mock)
sub('setTab(tab);\nrefresh();', """document.querySelectorAll(".tour button").forEach(b => b.onclick = () => { const [tb, run] = b.dataset.go.split(":"); setTab(tb); selectRun(run); scrollTo({ top: document.querySelector(tb === "runs" ? "#runTitle" : "#gTitle").offsetTop - 10, behavior: "smooth" }); });
setTab(tab);
refresh();""")
open(S + 'snap/index.html', 'w').write(t)
print('ok', when)
