"""standin.py TREE: a rough layer, start and look-ahead for a private copy (TREE/mtg/aky). See README.md."""
import re, sys
T = sys.argv[1] + "/mtg"
p=T+'/aky/src/layer.rs'; s=open(p).read()
def body(sig, new):
    global s
    i=s.index(sig); j=s.index('{\n',i)+2; k=s.index('\n    }\n',j) if s[s.rfind('\n',0,i)+1]==' ' else s.index('\n}\n',j)
    s=s[:j]+new.strip('\n')+s[k:]
body('pub fn settle(', '''
        use antikythera_core::decision::{DecisionKind as K, StepResult};
        loop {
            if !self.engine.is_over() { self.engine.list_options(); }
            let (kind, seat, n) = match self.engine.current() {
                StepResult::Over(antikythera_core::state::GameResult::Win { winner }) => return Status::Over(Some(winner.0)),
                StepResult::Over(_) => return Status::Over(None),
                StepResult::Decision(d) => (d.kind, d.player.0, d.options.len()),
            };
            if self.counts.steps >= most { return Status::TooLong; }
            let declares = matches!(kind, K::DeclareAttackers | K::DeclareBlockers);
            let moves = self.moves();
            let pass = kind == K::PriorityAction;
            let s = eng::shown(&self.engine);
            let nobody = s.step == antikythera_core::turn::Step::DeclareAttackers && s.combat.as_ref().is_none_or(|c| c.attackers.is_empty());
            let silent = !self.ahead && pass && s.stack.is_empty() && nobody;
            let ask = if self.ahead && pass { true } else if declares { n > 1 } else { moves.len() > 1 && !silent };
            if ask {
                if !self.ahead && self.opts.is_none() {
                    let StepResult::Decision(d) = self.engine.current() else { unreachable!() };
                    let w = self.waiting();
                    let list = if declares { vec![] } else { moves.into_iter().map(|mv| Opt { act: match &mv { Move::Engine(_) | Move::Pay(_) | Move::Way(_) => { let k = match &mv { Move::Engine(k) => *k, Move::Pay(v) | Move::Way(v) => v[0], _ => 0 }; act(self, d, &d.options[k as usize], w) }, Move::Damage(to) => Act::Damage { unblocked: false, to: to.iter().filter_map(|(t, n)| match t { Target::Object(o) => Some((self.id(s, *o)?, *n)), _ => None }).collect(), trample: to.iter().filter(|(t, _)| matches!(t, Target::Player(_))).map(|x| x.1).sum() }, _ => unreachable!() }, mv }).collect() };
                    self.opts = Some(list);
                }
                return Status::Ask(seat);
            }
            let mv = if declares { match self.engine.current() {
                // The one there is: not always nobody (a creature that has to attack).
                StepResult::Decision(d) => match d.options.first() {
                    Some(Choice::Attackers(ids)) => Move::Attack(ids.iter().map(|&i| (i, Target::Player(antikythera_core::ids::PlayerId(1 - seat)))).collect()),
                    Some(Choice::Blocks(b)) => Move::Block(b.clone()),
                    _ => if kind == K::DeclareBlockers { Move::Block(vec![]) } else { Move::Attack(vec![]) },
                },
                _ => unreachable!(),
            } } else if silent {
                let StepResult::Decision(d) = self.engine.current() else { unreachable!() };
                Move::Engine(d.options.iter().position(|c| *c == Choice::Pass).expect("pass") as u32)
            } else { moves[0].clone() };
            self.take(&mv).expect("a forced move");
        }
''')
body('pub fn waiting(&self)', '''
        use antikythera_core::decision::StepResult;
        let StepResult::Decision(d) = self.engine.current() else { panic!("over") };
        waiting(self, d).unwrap_or_else(|w| w)
''')
body('pub fn moves(&self)', '''
        use antikythera_core::decision::{DecisionKind as K, StepResult};
        let StepResult::Decision(d) = self.engine.current() else { panic!("over") };
        if matches!(d.kind, K::DeclareAttackers | K::DeclareBlockers) { return vec![]; }
        if let K::AssignCombatDamage { .. } = d.kind {
            let s = eng::shown(&self.engine);
            let q = eng::damage_question(s).expect("damage");
            let ob = |t: &Target| match t { Target::Object(o) => *o, _ => panic!("a player as a slot") };
            let split = crate::view::Split { source: self.id(s, q.source).expect("id"), power: q.power, slots: q.slots.iter().map(|(t, n)| (self.id(s, ob(t)).expect("id"), *n)).collect() };
            return crate::steps::splits(&split, false, q.through.is_some(), q.as_unblocked.is_some()).into_iter().map(|a| match a {
                Act::Damage { unblocked: true, .. } => Move::Damage(vec![(q.as_unblocked.unwrap(), q.power)]),
                Act::Damage { to, trample, .. } => {
                    let mut v: Vec<(Target, u32)> = to.into_iter().map(|(i, n)| (Target::Object(self.object(s, i).expect("object")), n)).filter(|x| x.1 > 0).collect();
                    if trample > 0 { v.push((q.through.unwrap(), trample)); }
                    Move::Damage(v)
                }
                a => panic!("{a:?}"),
            }).collect();
        }
        let s = self.engine.state();
        let mut out: Vec<(String, bool, Vec<u32>)> = Vec::new();
        for (k, c) in d.options.iter().enumerate() {
            let key = match c {
                Choice::Activate { source, ability, .. } => {
                    if crate::cards::cards().ability(*ability).mana { continue; }
                    format!("{source:?} {ability:?}")
                }
                _ => k.to_string(),
            };
            if let Some(x) = out.iter_mut().find(|x| x.0 == key) { x.2.push(k as u32) } else { out.push((key, false, vec![k as u32])) }
        }
        let _ = s;
        out.into_iter().map(|(_, _, v)| if v.len() == 1 { Move::Engine(v[0]) } else { Move::Pay(v) }).collect()
''')
body('pub fn take(&mut self', '''
        self.counts.steps += 1;
        self.opts = None;
        match mv {
            Move::Engine(k) => self.engine.step(*k).map(|_| ()).map_err(|e| e.to_string()),
            Move::Pay(v) | Move::Way(v) => self.engine.step(v[0]).map(|_| ()).map_err(|e| e.to_string()),
            Move::Damage(p) => eng::assign_damage(&mut self.engine, p).map_err(|e| e.to_string()),
            Move::Attack(a) => eng::declare_attackers(&mut self.engine, a).map_err(|e| e.to_string()),
            Move::Block(b) => eng::declare_blockers(&mut self.engine, b).map_err(|e| e.to_string()),
        }
''')
body('pub fn complete(&self', '''
        use antikythera_core::decision::{DecisionKind as K, StepResult};
        let StepResult::Decision(d) = self.engine.current() else { panic!("over") };
        let s = self.engine.state();
        let o = |id: Id| self.object(s, id).ok_or("no such card");
        if d.kind == K::DeclareAttackers {
            let opp = Target::Player(antikythera_core::ids::PlayerId(1 - d.player.0));
            let list = attacks.iter().map(|(x, t)| Ok((o(*x)?, t.map_or(Ok(opp), |t| o(t).map(Target::Object))?))).collect::<Result<Vec<_>, String>>()?;
            return eng::check_attackers(&self.engine, &list).map(|()| Move::Attack(list)).map_err(|e| e.to_string());
        }
        let list = blocks.iter().map(|(b, a)| Ok((o(*b)?, o(*a)?))).collect::<Result<Vec<_>, String>>()?;
        eng::check_blockers(&self.engine, &list).map(|()| Move::Block(list)).map_err(|e| e.to_string())
''')
body('pub fn declare(&mut self', '''
        let mv = self.complete(attacks, blocks)?;
        self.take(&mv)?;
        Ok(mv)
''')
body('pub fn deal(&self', '''
        let mut l = Layer { counts: Counts::default(), opts: None, ..self.clone() };
        l.engine.determinize(antikythera_core::ids::PlayerId(viewer), seed);
        match l.settle(100_000) { Status::Ask(_) => Ok(l), x => Err(format!("{x:?}")) }
''')
body('pub fn waiting(layer: &Layer, d', '''
    use antikythera_core::decision::DecisionKind as K;
    let _ = layer;
    Ok(match d.kind {
        K::Mulligan => Waiting::MulliganDecision,
        K::PriorityAction => Waiting::Priority,
        K::ChooseTarget { .. } => Waiting::TargetSelection,
        K::DeclareAttackers => Waiting::DeclareAttackers,
        K::DeclareBlockers => Waiting::DeclareBlockers,
        K::AssignCombatDamage { .. } => Waiting::AssignCombatDamage,
        K::Discard => Waiting::DiscardToHandSize,
        K::OrderTriggers => Waiting::OrderTriggers,
        K::ChooseReplacement => Waiting::ReplacementChoice,
        K::LegendRule => Waiting::ChooseLegend,
        K::ChooseMode { .. } => Waiting::ModeChoice,
        K::YouMay { .. } => Waiting::OptionalEffectChoice,
        K::ChooseX { .. } => Waiting::ChooseXValue,
        K::Kicker { .. } | K::OptionalCost { .. } => Waiting::OptionalCostChoice,
        K::Surveil { .. } => Waiting::SurveilChoice,
        K::Scry { .. } => Waiting::ScryChoice,
        K::SearchLibrary => Waiting::SearchChoice,
        _ => return Err(Waiting::EffectZoneChoice),
    })
''')
body('pub fn act(layer', '''
    let s = eng::shown(&layer.engine);
    let id = |o: &ObjId| layer.id(s, *o).expect("an id");
    let _ = (d, w);
    match choice {
        Choice::Pass => Act::Pass,
        Choice::PlayLand(o) => Act::PlayLand(id(o)),
        Choice::Cast(o) => Act::Cast(id(o)),
        Choice::Activate { source, ability, .. } => Act::Activate { source: id(source), index: crate::cards::ability_index(&s.characteristics(*source).expect("chars").abilities.iter().copied().collect::<Vec<_>>(), *ability) },
        Choice::Target(Target::Player(p)) => Act::Target(Some(crate::act::Tgt::Player(p.0))),
        Choice::Target(Target::Object(o)) => Act::Target(Some(crate::act::Tgt::Card(id(o)))),
        Choice::Done => Act::Target(None),
        Choice::X(n) => Act::X(*n),
        Choice::Mode(n) => Act::Modes(vec![*n as u32]),
        Choice::Accept => Act::Optional(true),
        Choice::Decline => Act::Optional(false),
        Choice::Color(c) => Act::ManaColor(*c as u8),
        _ => Act::Branch(d.options.iter().position(|c| c == choice).unwrap_or(0) as u32),
    }
''')
open(p,'w').write(s)
p=T+'/aky/src/game.rs'; s=open(p).read()
a='''        let _ = (layer, decks, seed);
        todo!("W4")'''
assert a in s
s=s.replace(a,'''        let first = eng::shown(&layer.engine).active_player.0;
        AkyGame { layer: Mutex::new(layer), undealt: Mutex::default(), rest: Rest {
            decks: decks.map(from_aky::deck), colors: [0; 2], seed, first, modes: [combat::STEPS; 2], pending: None, steps: 0, over: false, winner: None, end: "", turn: 0, life: [20; 2],
            tally: Default::default(), floor: Default::default(), trouble: Trouble::default(), notes: vec![], last_refused: false, refused: 0, unnamed: 0 } }''')
open(p,'w').write(s)
p=T+'/aky/src/floor/lookahead.rs'; s=open(p).read()
import re
s=s.replace('    let _ = (world, me);\n    todo!("W5")','    let _ = (world, me);\n    0.0').replace('    let _ = (world, me, mv, subject, trouble);\n    todo!("W5")','    let _ = (world, me, mv, subject, trouble);\n    None').replace('    let _ = (world, me, trouble);\n    todo!("W5")','    let _ = (world, me, trouble);\n    None').replace('    let _ = (scene, option, trouble);\n    todo!("W5")','    let _ = (scene, option, trouble);\n    false').replace('    let _ = (world, me, land, trouble);\n    todo!("W5")','    let _ = (world, me, land, trouble);\n    None')
assert 'todo!' not in s
open(p,'w').write(s)
