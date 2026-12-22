"""Carry the perf harness over to the player sources of commit 2c5bee4 (what mtg-play8 was built from)."""
import re
S = "/private/tmp/claude-501/s/742755005323/scratchpad/engine/ref/"
W = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/lab/perfws/mtg/ai/src/play.rs"
s = open(S + "play_2c5.rs").read()
mine = open(S + "play_mine.rs").read()

def sub(old, new):
    global s
    assert s.count(old) == 1, (s.count(old), old[:80])
    s = s.replace(old, new)

sub("    ai_decision_state, apply_ai_action_proposal, candidate_actions,", "    ai_decision_state, apply_ai_action_proposal_undisplayed, candidate_actions,")
sub('''            let contract = issue(&self.full, owner, actor);
            if t.elapsed().as_secs_f64() > SLOW_CALL_SECS {
                let waiting = format!("{:.120}", format!("{:?}", self.full.waiting_for));
                self.note_slow("issue", t, Site::of(&self.full), Some(waiting), None);
            }
''', '''            let m0 = meter::now();
            let contract = issue(&self.full, owner, actor);
            meter::issued(m0, &self.full, owner, &contract);
            if t.elapsed().as_secs_f64() > SLOW_CALL_SECS {
                let waiting = format!("{:.120}", format!("{:?}", self.full.waiting_for));
                self.note_slow("issue", t, Site::of(&self.full), Some(waiting), None);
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
''', '''        meter::focus_apply(&self.full, &p.contract, p.actor, &action, forced);
        let label = meter::apply_label(&self.full, &action, forced);
        let m0 = meter::now();
        let applied = apply_ai_action_proposal_undisplayed(&mut self.full, &p.contract, p.actor, action.clone(), 0);
        meter::add(m0, || label.unwrap_or_default());
''')
i = mine.index("/// Perf harness (scratch copy only)")
mods = mine[i:]
old = '''    /// The variant name of an enum value, from the start of its Debug output.
'''
assert mods.count(old) == 1
mods = mods.replace(old, '''    /// The kind of an action about to be applied, while metering.
    pub fn apply_label(state: &GameState, action: &GameAction, forced: bool) -> Option<String> {
        ON.with(|o| o.get()).then(|| {
            let quiet = matches!(state.waiting_for, WaitingFor::Priority { .. }) && state.stack.is_empty();
            format!("apply {} {}{}", if forced { "forced" } else { "chosen" }, name(action), if quiet { "" } else { " (stack or prompt)" })
        })
    }
''' + old)
s = s.rstrip("\n") + "\n\n" + mods
open(W, "w").write(s)
print("ported", len(s))
