"""Fresh copies {old,new}-cancel of the player workspaces (after fix_sources.py), with a third way to run `perf`: --mode cancel.
At every decision where a cast is half paid and phase's undo list isn't empty, a copy of the game cancels the cast and the heuristic plays on for DEPTH decisions."""
import shutil, subprocess
from pathlib import Path
E = Path(__file__).resolve().parent
for a in ("old", "new"):
    src, dst = E / a, E / f"{a}-cancel"
    assert "fn bare(" in (src / "mtg/ai/src/play.rs").read_text(), "fix_sources.py first"
    if dst.exists(): shutil.rmtree(dst)
    subprocess.run(["cp", "-cR", str(src), str(dst)], check=True)
    def edit(f, x, y):
        s = (dst / f).read_text(); assert s.count(x) == 1, (f, s.count(x), x); (dst / f).write_text(s.replace(x, y))
    edit("mtg/ai/src/play.rs", "    pub fn refused(g: &PlayGame) -> u32 {", '''    /// The legal id that cancels a cast whose undo list has entries, and how many of them are screen fields.
    pub fn half_paid_cancel(g: &PlayGame, legal: &[u16]) -> Option<(u16, usize)> {
        let p = g.pending();
        let id = *legal.iter().find(|&&id| p.decision.index_of(id).and_then(|i| p.contract.candidates.get(i)).is_some_and(|c| matches!(c.action, GameAction::CancelCast)))?;
        let v = serde_json::to_value(&g.full).ok()?;
        let undo = v.get("spell_cast_reversal")?.get("undo")?.as_array()?;
        let screen = undo.iter().filter(|e| {
            e.as_object().and_then(|e| e.values().next()).and_then(|e| e["path"].get(2)).and_then(|f| f.as_str())
                .is_some_and(|f| ["has_mana_ability", "mana_ability_index", "available_mana_pips", "has_summoning_sickness", "devotion", "blocked_abilities", "unimplemented_mechanics", "commander_tax"].contains(&f))
        }).count();
        (!undo.is_empty()).then_some((id, screen))
    }

    pub fn refused(g: &PlayGame) -> u32 {''')
    f = "mtg/ai/src/bin/mtg-play.rs"
    edit(f, "    pub fn main(a: &Args) {", '''    /// See cancel_sources.py. Returns the number of cancels as the sum; prints how many undo lists held screen fields.
    fn cancel(lg: &LoggedGame, depth: usize) -> Result<(PlayGame, u64), String> {
        let mut g = lg.start::<PlayGame>();
        let mut legal = Vec::new();
        let (mut n, mut with, mut back) = (0u64, 0, 0);
        for (i, &a) in lg.actions.iter().enumerate() {
            if g.to_move().is_none() {
                return Err(format!("over before action {i}"));
            }
            legal.clear();
            g.legal(&mut legal);
            if let Some((id, screen)) = probe::half_paid_cancel(&g, &legal) {
                n += 1;
                with += usize::from(screen > 0);
                let mut w = g.clone();
                let before = probe::refused(&w);
                w.apply(id);
                back += usize::from(probe::refused(&w) == before);
                for _ in 0..depth {
                    if w.to_move().is_none() {
                        break;
                    }
                    let mut l = Vec::new();
                    w.legal(&mut l);
                    probe::offered(&w, &l);
                    let k = probe::heuristic_choice(&w, &l);
                    w.apply(l[k]);
                }
            }
            if !legal.contains(&a) {
                return Err(format!("action {i} ({a}) is not legal"));
            }
            g.apply(a);
        }
        eprintln!("CANCELS deal {} {n} accepted {back} with-screen-fields {with}", lg.deal);
        Ok((g, n))
    }

    pub fn main(a: &Args) {''')
    edit(f, 'if mode == "rollout" { rollout(lg, at, worlds, depth) } else', 'if mode == "rollout" { rollout(lg, at, worlds, depth) } else if mode == "cancel" { cancel(lg, depth) } else')
print("copies made")
