"""Move the scratch player to the sources of lab/build (main tree at 8f6bbd0) with the measuring hooks carried over.
usage: port_hooks2.py [plain|undisplayed]     which apply call play.rs makes (undisplayed needs change 6 of the engine branch)"""
import os, re, shutil, subprocess, sys
L = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/"
B, W = L + "build/", L + "perfws/"
REF = "/private/tmp/claude-501/s/742755005323/scratchpad/engine/ref/ws_2c5bee4/"
apply_fn = "apply_ai_action_proposal_undisplayed" if (sys.argv[1:] or ["plain"])[0] == "undisplayed" else "apply_ai_action_proposal"
for d in ("mtg/ai", "mtg/room"):
    subprocess.run(["rsync", "-a", "--delete", B + d + "/", W + d + "/"], check=True)
subprocess.run(["rsync", "-a", "--delete", "--exclude", "target*", "--exclude", "*.nosync", "--exclude", "toy", "--exclude", "tools", "--exclude", "train", "--exclude", "*.md", "--exclude", ".gitignore", B + "selfplay/", W + "selfplay/"], check=True)

# play.rs: hooks around issue, view and apply, and the two harness modules at the end
p = W + "mtg/ai/src/play.rs"
s = open(p).read()
mine = open(REF + "ai/src/play.rs").read()
def sub(old, new):
    global s
    assert s.count(old) == 1, (s.count(old), old[:80])
    s = s.replace(old, new)
if apply_fn != "apply_ai_action_proposal":
    sub("    ai_decision_state, apply_ai_action_proposal, candidate_actions,", f"    ai_decision_state, {apply_fn}, candidate_actions,")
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
        let applied = {apply_fn}(&mut self.full, &p.contract, p.actor, action.clone(), 0);
        meter::add(m0, || label.unwrap_or_default());
''')
mods = mine[mine.index("/// Perf harness (scratch copy only)"):]
mods = mods.replace("apply_ai_action_proposal_undisplayed", apply_fn)
s = s.rstrip("\n") + "\n\n" + mods
open(p, "w").write(s)

# the program: the `perf` command
p = W + "mtg/ai/src/bin/mtg-play.rs"
s = open(p).read()
old = open(REF + "ai/src/bin/mtg-play.rs").read()
perf = old[old.index("mod perf {"):old.index("fn main() {")]
perf = perf.replace("PlayGame::new(lg.n_players, lg.deal)", "lg.start::<PlayGame>()")
assert perf.count("lg.start::<PlayGame>()") == 2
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
print("ported with", apply_fn)
