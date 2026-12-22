"""Put the player's sources (perfws/src-snap: the main tree of 2026-12-21 21:18) with my measuring hooks into a scratch workspace.
usage: port_hooks3.py DEST new|base     DEST: perfws or perfws/basews (relative to mtg/data.nosync/lab)
new: the engine with my changes; actions are applied undisplayed unless MTG_DISPLAYED=1. base: the unmodified engine."""
import subprocess, sys
L = "/private/tmp/claude-501/s/742755005323/scratchpad/engine/hooks/"
dest, engine = L + sys.argv[1].rstrip("/") + "/", sys.argv[2]
assert engine in ("new", "base") and True
SNAP = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/perfws/src-snap/"
REF = "/private/tmp/claude-501/s/742755005323/scratchpad/engine/ref/ws_2c5bee4/"
for d in ("mtg/ai", "mtg/room", "selfplay"):
    subprocess.run(["rsync", "-a", "--delete", SNAP + d + "/", dest + d + "/"], check=True)

p = dest + "mtg/ai/src/play.rs"
s = open(p).read()
mine = open(REF + "ai/src/play.rs").read()


def sub(old, new, text=None):
    global s
    t = s if text is None else text
    assert t.count(old) == 1, (t.count(old), old[:80])
    t = t.replace(old, new)
    if text is None:
        s = t
    return t


if engine == "new":
    sub("    ai_decision_state, apply_ai_action_proposal, candidate_actions,", "    ai_decision_state, apply_ai_action_proposal, apply_ai_action_proposal_undisplayed, candidate_actions,")
    call = "if probe::displayed() { apply_ai_action_proposal(&mut self.full, &p.contract, p.actor, action.clone(), 0) } else { apply_ai_action_proposal_undisplayed(&mut self.full, &p.contract, p.actor, action.clone(), 0) }"
else:
    call = "apply_ai_action_proposal(&mut self.full, &p.contract, p.actor, action.clone(), 0)"
sub('''            let mut contract = issue(&self.full, owner, actor);
''', '''            let m0 = meter::now();
            let mut contract = issue(&self.full, owner, actor);
            meter::issued(m0, &self.full, owner, &contract);
''')
sub('''                self.note_slow("issue", t, Site::of(&self.full), Some(waiting), None);
            }
''', '''                self.note_slow("issue", t, Site::of(&self.full), Some(waiting), None);
            }
            probe::issued(&self.full, owner, actor, &contract);
''')
sub('''            let view = filter_state_for_viewer(&self.full, actor);
            let opp = PlayerId(1 - actor.0.min(1));
''', '''            let m0 = meter::now();
            let view = filter_state_for_viewer(&self.full, actor);
            meter::add(m0, || "view".to_string());
            probe::view(&view);
            let opp = PlayerId(1 - actor.0.min(1));
''')
sub('''        let applied = apply_ai_action_proposal(&mut self.full, &p.contract, p.actor, action.clone(), 0);
''', f'''        meter::focus_apply(&self.full, &p.contract, p.actor, &action, forced);
        let label = meter::apply_label(&self.full, &action, forced);
        let m0 = meter::now();
        let applied = {call};
        meter::add(m0, || label.unwrap_or_default());
''')
mods = mine[mine.index("/// Perf harness (scratch copy only)"):]
if engine == "new":
    mods = mods.replace("black_box(apply_ai_action_proposal(", "black_box(apply_ai_action_proposal_undisplayed(")
else:
    mods = mods.replace("black_box(apply_ai_action_proposal_undisplayed(", "black_box(apply_ai_action_proposal(")
# state and view also without the fields only a screen reads
mods = sub('''        /// The net's inputs.
        pub inputs: u64,
''', '''        /// `state` and `view` without the fields only a screen reads.
        pub bare: u64,
        pub vbare: u64,
        /// The net's inputs.
        pub inputs: u64,
''', mods)
mods = sub("Trace { cand: 0, state: 0, view: 0, inputs: 0,", "Trace { cand: 0, state: 0, view: 0, bare: 0, vbare: 0, inputs: 0,", mods)
mods = sub('''                js = json(state);
                t.state = mix(t.state, js);
''', '''                js = json(&undisplayed(state));
                t.bare = mix(t.bare, js);
                t.state = mix(t.state, json(state));
''', mods)
mods = sub('''                let h = json(view);
                t.view = mix(t.view, h);
''', '''                let h = json(&undisplayed(view));
                t.vbare = mix(t.vbare, h);
                t.view = mix(t.view, json(view));
''', mods)
mods = sub('''    pub fn final_state(g: &PlayGame) -> u64 {
        json(&g.full)
    }
''', '''    pub fn final_state(g: &PlayGame) -> (u64, u64) {
        (json(&g.full), json(&undisplayed(&g.full)))
    }

    /// `state` without what only a screen reads (what `derive_card_and_identity_display` writes).
    fn undisplayed(state: &GameState) -> GameState {
        let mut s = state.clone();
        for (_, o) in s.objects.iter_mut() {
            o.unimplemented_mechanics.clear();
            o.has_summoning_sickness = false;
            o.devotion = None;
            o.has_mana_ability = false;
            o.mana_ability_index = None;
            o.available_mana_pips.clear();
            o.blocked_abilities.clear();
            o.commander_tax = None;
        }
        for p in s.players.iter_mut() {
            p.commander_color_identity.clear();
        }
        s
    }

    /// `MTG_DISPLAYED=1`: apply actions with everything a screen shows worked out, as the unmodified player does.
    #[allow(dead_code)]
    pub fn displayed() -> bool {
        static D: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *D.get_or_init(|| std::env::var_os("MTG_DISPLAYED").is_some())
    }
''', mods)
s = s.rstrip("\n") + "\n\n" + mods
open(p, "w").write(s)

p = dest + "mtg/ai/src/bin/mtg-play.rs"
s = open(p).read()
old = open(REF + "ai/src/bin/mtg-play.rs").read()
perf = old[old.index("mod perf {"):old.index("fn main() {")]
perf = perf.replace("PlayGame::new(lg.n_players, lg.deal)", "lg.start::<PlayGame>()")
assert perf.count("lg.start::<PlayGame>()") == 2
perf = sub('''Ok(Ok((g, s))) => format!("ok {:?} final {:016x} refused {} sum {s:016x}", g.scores(), probe::final_state(&g), probe::refused(&g)),''',
           '''Ok(Ok((g, s))) => {
                                let (all, bare) = probe::final_state(&g);
                                format!("ok {:?} final {all:016x} fbare {bare:016x} refused {} sum {s:016x}", g.scores(), probe::refused(&g))
                            }''', perf)
perf = sub('''state {:016x} view {:016x} inputs {:016x} issued''', '''state {:016x} view {:016x} bare {:016x} vbare {:016x} inputs {:016x} issued''', perf)
perf = sub('''t.cand, t.state, t.view, t.inputs,''', '''t.cand, t.state, t.view, t.bare, t.vbare, t.inputs,''', perf)
sub('''//! The format and data come from''', '''//! Scratch copy with an engine speed/equality harness (`perf`), see `mod perf`.
//! The format and data come from''')
sub('''
#[global_allocator]
''', '''#![recursion_limit = "1024"]

#[global_allocator]
''')
sub("fn main() {\n", perf + "fn main() {\n")
sub('Some("stats" | "extras")', 'Some("stats" | "extras" | "perf")')
sub('''    selfplay::cli::main::<mtg_ai::play::PlayGame>();
''', '''    if args.first().map(String::as_str) == Some("perf") {
        return perf::main(&selfplay::cli::Args::parse(&args[1..]));
    }
    selfplay::cli::main::<mtg_ai::play::PlayGame>();
''')
open(p, "w").write(s)
print("ported to", dest, "for the", engine, "engine")
