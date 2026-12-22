"""Changes to the exported sources of both arms for the second check; does nothing where they are in already.
1. engine, old and new: counter-keywords-in-a-fixed-order.patch (the same fix in both, so the arms stay comparable)
2. player, old and new: the fingerprints without screen fields also leave those fields out of the undo lists of a cast or an activation in progress
3. player, old and new: the heuristic no longer looks up a candidate that isn't there when combat is declared one creature at a time"""
import subprocess
from pathlib import Path
E = Path(__file__).resolve().parent; REPO = next(p for p in E.parents if (p / "mtg/tools/engine_check.py").is_file())
for a in ("old", "new"):
    if "fn grant_counter_keywords" not in (E / f"phase-{a}/crates/engine/src/game/layers.rs").read_text():
        subprocess.run(["patch", "-p1", "-s", "-i", str(REPO / "mtg/research/bridge2/patches/counter-keywords-in-a-fixed-order.patch")], cwd=E / f"phase-{a}", check=True)
    p = E / f"{a}/mtg/ai/src/play.rs"; s = p.read_text()
    if "fn bare(" in s: print(a, "done before"); continue
    def sub(x, y, n=1):
        global s
        assert s.count(x) == n, (a, s.count(x), x); s = s.replace(x, y)
    sub("json(&undisplayed(state))", "bare(state)"); sub("json(&undisplayed(view))", "bare(view)"); sub("json(&undisplayed(&g.full))", "bare(&g.full)")
    sub("    /// `state` without what only a screen reads (what", '''    /// The fingerprint of `state` without what only a screen reads. The undo lists of a cast or an activation in
    /// progress hold every changed value, screen fields included: those entries are left out as well.
    fn bare(state: &GameState) -> u64 {
        const SCREEN: [&str; 8] = ["unimplemented_mechanics", "has_summoning_sickness", "devotion", "has_mana_ability", "mana_ability_index", "available_mana_pips", "blocked_abilities", "commander_tax"];
        let s = undisplayed(state);
        let mut text = match serde_json::to_string(&s) {
            Ok(t) => t,
            Err(e) => return self::text(&e.to_string()),
        };
        if text.contains("\\"spell_cast_reversal\\":{") || text.contains("\\"activation_reversal\\":{") {
            let mut v: serde_json::Value = serde_json::from_str(&text).expect("the state is JSON");
            for (k, l) in [("spell_cast_reversal", "undo"), ("spell_cast_reversal", "comparison_undo"), ("activation_reversal", "undo")] {
                if let Some(list) = v.get_mut(k).and_then(|r| r.get_mut(l)).and_then(|l| l.as_array_mut()) {
                    list.retain(|edit| {
                        let path = edit.as_object().and_then(|e| e.values().next()).and_then(|e| e["path"].as_array());
                        !path.is_some_and(|p| p.len() >= 3 && p[0] == "objects" && p[2].as_str().is_some_and(|f| SCREEN.contains(&f)))
                    });
                }
            }
            text = v.to_string();
        }
        let mut h = Fnv(0xcbf2_9ce4_8422_2325);
        std::io::Write::write_all(&mut h, text.as_bytes()).expect("hashing can't fail");
        h.0
    }

    /// `state` without what only a screen reads (what''')
    sub('''d.index_of(legal[k]).is_some_and(|i| matches!(p.contract.candidates[i].action,
            GameAction::ChooseStartingPlayer { player } if player == p.actor))''', '''d.index_of(legal[k]).and_then(|i| p.contract.candidates.get(i)).is_some_and(|c| matches!(c.action,
            GameAction::ChooseStartingPlayer { player } if player == p.actor))''')
    p.write_text(s); print(a, "changed")
