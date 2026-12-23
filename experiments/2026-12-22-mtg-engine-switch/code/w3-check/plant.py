"""Plants errors in the layer, one at a time, and runs its two tests on each.

No copy of the tree: the compiler's own command lines (cargo -vv, build-layer.txt and
build-deeds.txt) are run again on a copy of mtg/aky/src and tests, into a private folder.
One line per error in planted.jsonl; a run that was stopped goes on where it was.
usage: plant.py lines | plant.py run [names...]
"""
import json, os, re, shlex, shutil, subprocess, sys, time

W = os.path.dirname(os.path.abspath(__file__))
P = f"{W}/plant"
MTG = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg"
OUT = f"{W}/planted.jsonl"
L, A, D = "layer.rs", "layer/asks.rs", "layer/declare.rs"
FAULTS = [
    # name, file, old, new
    ("silent_draw_always", L, "Step::Draw => s.turn_number == 1,", "Step::Draw => true,"),
    ("silent_attack_died", L, "c.attackers.is_empty() && c.left_attackers.is_empty()", "c.attackers.is_empty()"),
    ("silent_with_stack", L, "s.stack.is_empty()\n        && match s.step", "true\n        && match s.step"),
    ("silent_end_combat", L, "            Step::Draw => s.turn_number == 1,", "            Step::Draw => s.turn_number == 1,\n            Step::EndOfCombat => true,"),
    ("cut_forced_uncounted", L, "                self.count_cut(1);", "                self.count_cut(1000);"),
    ("unsorted", L, "opts.sort_by(|a, b| a.act.cmp(&b.act));", ""),
    ("numbers_not_kept", L, "        world.keep_numbers(self);\n", ""),
    ("numbers_kept_one_way", L, "x.1 = if x.1 == old { new } else if x.1 == new { old } else { x.1 };", "x.1 = if x.1 == new { old } else { x.1 };"),
    ("mana_offered", L, "Choice::Activate { ability, .. } if table.ability(*ability).mana => continue,", ""),
    ("payments_lost", L, "                    left.push(k);\n", "                    if left.len() < 3 { left.push(k); }\n"),
    ("ways_lost", L, "Move::Pay(both) } else { Move::Way(both) }", "Move::Pay(both) } else { Move::Engine(*first) }"),
    ("payment_other_card", L, "Choice::Activate { sacrifice, discard, .. } => if p.discard { *discard } else { *sacrifice },\n        c => unreachable!(\"{c:?} is no payment\"),\n    };\n    together", "Choice::Activate { sacrifice, discard, .. } => if p.discard { *sacrifice } else { *discard },\n        c => unreachable!(\"{c:?} is no payment\"),\n    };\n    together"),
    ("mulligans_uncounted", L, "self.memory.mulligans[seat] += 1;", "self.memory.mulligans[seat] += u32::from(seat == 0);"),
    ("order_not_remembered", L, "                self.memory.order.push(place);\n", "                self.memory.order.push(k);\n"),
    ("order_not_begun_anew", L, "self.memory.triggers != self.memory.order.len() as u32 + left", "self.memory.triggers == 0"),
    ("attack_count_other_seat", L, "self.counts.attackers[seat] += attacks.len() as u32;", "self.counts.attackers[1 - seat] += attacks.len() as u32;"),
    ("doing_kept", L, "            self.memory.doing = None;\n", ""),
    ("forced_takes_first", L, "if moves.len() == 1 { moves.pop() } else { None }", "if moves.len() == 1 || moves.len() == 2 && matches!(self.decision().kind, DecisionKind::Kicker { .. }) { moves.pop() } else { None }"),
    ("target_kind_swapped", A, "if is_trigger(eng::shown(&layer.engine), spell) { Waiting::TriggerTargetSelection } else { Waiting::TargetSelection }", "if is_trigger(eng::shown(&layer.engine), spell) { Waiting::TargetSelection } else { Waiting::TriggerTargetSelection }"),
    ("lowest_copy_true_one", A, ".map(|c| id(layer, *c)).min().unwrap_or_else(|| id(layer, found))", ".map(|c| id(layer, *c)).max().unwrap_or_else(|| id(layer, found))"),
    ("modes_by_engine", A, "parts(&modes[i].text).map(|p| printed.iter().position(|x| *x == p).expect(\"just listed\") as u32).collect()", "vec![i as u32]"),
    ("scry_the_other_way", A, "all.contains(o) && !leave.contains(o)", "all.contains(o) && leave.contains(o)"),
    ("scry_order", A, "Act::Select(library.iter().rev().filter(", "Act::Select(library.iter().filter("),
    ("divide_first_targets", A, "targets[targets.len() - parts.len()..].iter()", "targets[..parts.len()].iter().rev()"),
    ("pays_life_is_discard", A, "                3 => Some(2),\n", "                3 => Some(1),\n"),
    ("pays_none_is_life", A, "                2 => None,\n                3 => Some(2),", "                2 => Some(2),\n                3 => None,"),
    ("optional_cost_reversed", A, "Act::OptionalCost(u32::from(!yes))", "Act::OptionalCost(u32::from(yes))"),
    ("unless_reversed", A, "Act::PayUnless(yes)", "Act::PayUnless(!yes)"),
    ("may_reversed", A, "Act::Optional(yes)", "Act::Optional(!yes)"),
    ("top_is_bottom", A, "Act::TopOrBottom(yes)", "Act::TopOrBottom(!yes)"),
    ("face_free_cast", A, "pick(yes.then_some(o))", "pick((!yes).then_some(o))"),
    ("order_last_wrong", A, "order.push((0..layer.memory.triggers).sum::<u32>() - order.iter().sum::<u32>());", "order.push(0);"),
    ("ability_index_zero", A, "index: ability_index(&has, *ability) }", "index: 0 }"),
    ("types_not_mine", A, "groups[if mine { 1 } else { 2 }]", "groups[if mine { 2 } else { 1 }]"),
    ("gone_target_named", A, "Choice::Target(Target::Object(o)) if w == Waiting::CopyRetarget && layer", "Choice::Target(Target::Object(o)) if false && layer"),
    ("types_of_the_decider", A, "whose(layer, d));\n    let name = |k", "d.player);\n    let name = |k"),
    ("found_twice", L, "DecisionKind::SearchLibrary => asks::found(self, d),", ""),
    ("dig_merged", A, "if waiting(layer, d) != Ok(Waiting::SearchChoice) {", "if false {"),
    ("land_face_refused", L, "if let Choice::PlayLand(id) = c { Some(*id) } else { cast_of(c) }", "cast_of(c)"),
    ("types_fewer", A, "const MOST_TYPES: usize = 63;", "const MOST_TYPES: usize = 4;"),
    ("door_swapped", A, "right: *door == 1", "right: *door == 0"),
    ("dread_named_other", A, "return Ok(Waiting::ManifestDreadChoice);", "return Ok(Waiting::EffectZoneChoice);"),
    ("trample_lost", A, "            if *trample > 0 {", "            if *trample > 1 {"),
    ("host_not_told", A, "_ if hosts(layer, d) => Waiting::ReturnAsAuraTarget,", ""),
    ("arrange_after_table", A, "                _ if arranges(layer, d) => Waiting::LibraryTopArrangement,\n                Some(w) => w,", "                Some(w) => w,\n                _ if arranges(layer, d) => Waiting::LibraryTopArrangement,"),
    ("crew_twice", A, "match crew(ability).filter(|_| first())", "match crew(ability)"),
    ("two_blocks_not_thought_of", D, ".chain(groups).chain(two_at_once(&pairs))", ".chain(groups)"),
    ("menace_groups_forgotten", D, "Err(e) => matches!(e, DeclareError::WrongNumber { .. }),", "Err(_) => false,"),
    ("block_silently_none", D, "        if eng::block_demands(state).is_empty() && pairs.iter().any(asks) {\n            return None;", "        if eng::block_demands(state).is_empty() && pairs.len() > 1 && pairs.iter().any(asks) {\n            return None;"),
    ("attack_silently_none", D, "if eng::must_attack(state).is_empty() && self.attack_ok(&[*first]) {\n                return None;", "if eng::must_attack(state).is_empty() && singles.len() > 1 && self.attack_ok(&[*first]) {\n                return None;"),
    ("repaired_uncounted", D, "self.counts.repaired += u32::from(!same);", ""),
    ("repaired_always", D, "u32::from(!same)", "1"),
    ("tax_ignored", D, "eng::attack_tax(self.engine.state(), set) == 0 && eng::check_attackers", "eng::check_attackers"),
    ("wish_dropped", D, "        if self.block_ok(&wish) {\n            return Ok(wish);\n        }\n", "        if self.block_ok(&wish) {\n            wish.pop();\n            return Ok(wish);\n        }\n"),
    ("attack_added", D, "        made.sort_unstable_by_key(|a| a.0);\n        Ok(made)\n    }\n\n    /// The fewest attackers", "        made.sort_unstable_by_key(|a| a.0);\n        made.pop();\n        Ok(made)\n    }\n\n    /// The fewest attackers"),
]


def lines():
    """The three command lines, from cargo's own output."""
    got = {}
    for what, crate in (("lib", "mtg_aky"), ("layer", "layer"), ("deeds", "deeds"), ("declare", "declare")):
        for f in (f"{W}/build-layer.txt", f"{W}/build-deeds.txt", f"{W}/build-declare.txt"):
            for l in open(f):
                m = re.match(r"\s*Running `(.*)`\s*$", l)
                if m and f"--crate-name {crate} " in m[1] and ("--test" in m[1]) == (what != "lib"):
                    got[what] = m[1]
    json.dump(got, open(f"{W}/lines.json", "w"), indent=1)
    print({k: len(v) for k, v in got.items()})


def compile_(what, extern):
    cmd = shlex.split(json.load(open(f"{W}/lines.json"))[what])
    env = dict(os.environ)
    while re.match(r"^[A-Za-z_][-A-Za-z0-9_]*=", cmd[0]):
        k, v = cmd.pop(0).split("=", 1)
        env[k] = v
    out, i = [], 0
    while i < len(cmd):
        a = cmd[i]
        if a == "--out-dir":
            out += [a, P]; i += 2; continue
        if a.startswith("incremental=") and out[-1] == "-C":
            out.pop(); i += 1; continue
        if a.startswith("aky/"):
            a = f"{P}/{a}"
        if a.startswith("mtg_aky="):
            out += [f"mtg_aky={extern}", "--extern", f"mtg_aky={extern[:-5]}.rmeta"]; i += 1; continue
        out.append(a); i += 1
    r = subprocess.run(out, cwd=MTG, env=env, capture_output=True, text=True)
    if r.returncode:
        return None, "\n".join(x for x in r.stderr.splitlines() if not x.startswith("{"))[-1500:] or r.stderr[-1500:]
    pre = {"lib": "libmtg_aky", "layer": "layer", "deeds": "deeds", "declare": "declare"}[what]
    ext = ".rlib" if what == "lib" else ""
    c = [f for f in os.listdir(P) if f.startswith(pre) and f.endswith(ext) and "." not in f[len(pre):].replace(".rlib", "")]
    return f"{P}/{max(c, key=lambda f: os.path.getmtime(f'{P}/{f}'))}", ""


def clean():
    for f in os.listdir(P):
        p = f"{P}/{f}"
        shutil.rmtree(p) if os.path.isdir(p) else os.remove(p)


def go(name, file, old, new):
    clean()
    shutil.copytree(f"{MTG}/aky", f"{P}/aky")
    if old:
        p = f"{P}/aky/src/{file}"
        s = open(p).read()
        if s.count(old) != 1:
            return dict(name=name, error=f"{s.count(old)} places")
        open(p, "w").write(s.replace(old, new))
    lib, e = compile_("lib", "")
    if not lib:
        return dict(name=name, error="lib: " + e)
    # The tests need the metadata beside it, which is in the rlib too.
    got = dict(name=name)
    for t in ("layer", "deeds"):
        exe, e = compile_(t, lib)
        if not exe:
            return dict(name=name, error=f"{t}: " + e)
        if t == "layer":
            runs = [({"MTG_GAMES": "200"}, [])]
        elif t == "declare":
            runs = [({"BOARDS": "300"}, ["--include-ignored"])]
        else:
            runs = [({"GAMES": "400", "FROM": "500"}, ["options"]), ({"GAMES": "300", "FROM": "500", "DECKS": "any", "MTG_FORMAT": "set:DSK"}, ["options"]),
                    ({"GAMES": "300", "FROM": "500", "BOARDS": "1"}, ["options"])]
        red = []
        for env, args in runs:
            try:
                r = subprocess.run([exe, *args], cwd=f"{MTG}/aky", env={**os.environ, **env}, capture_output=True, text=True, timeout=100)
                red += re.findall(r"^test (\S+) .*FAILED", r.stdout, re.M) if t != "deeds" else re.findall(r"^(FAULT.*|UNKNOWN.*)$", r.stdout, re.M)[:3]
                if r.returncode and not red:
                    red.append((r.stdout + r.stderr)[-300:])
            except subprocess.TimeoutExpired:
                red.append("no end")
                break
        got[t] = red
    got["noticed"] = bool(got.get("layer") or got.get("deeds") or got.get("declare"))
    return got


if __name__ == "__main__":
    if sys.argv[1] == "lines":
        lines(); sys.exit()
    os.makedirs(P, exist_ok=True)
    done = {json.loads(l)["name"] for l in open(OUT)} if os.path.exists(OUT) else set()
    todo = [f for f in [("none", "", "", "")] + FAULTS if (f[0] in sys.argv[2:] if len(sys.argv) > 2 else f[0] not in done)]
    for f in todo:
        if os.path.exists(f"{W}/plant.stop"):
            break
        t = time.time()
        r = go(*f)
        r["seconds"] = round(time.time() - t)
        with open(OUT, "a") as o:
            o.write(json.dumps(r) + "\n")
        print(json.dumps(r)[:600], flush=True)
    clean()
