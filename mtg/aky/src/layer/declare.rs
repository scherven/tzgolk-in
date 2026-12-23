//! Attacks and blocks: which are made without a question, and how a declaration
//! against the rules is put right (combat.md 4.3 and 4.5).

use antikythera_core::decision::DecisionKind;
use antikythera_core::ids::{ObjId, PlayerId};
use antikythera_core::state::{GameState, Target};

use super::{Layer, Move};
use crate::eng::{self, DeclareError};
use crate::view::Id;

type Attack = (ObjId, Target);
/// (blocker, attacker)
type Block = (ObjId, ObjId);

/// So many declarations of blocks are compared one by one, as in the engine.
const ALL: usize = 1024;

impl Layer {
    /// The declaration phase makes of the one given (combat.md 4.5), as a move;
    /// nothing happens. It is the one given, if that is legal (which means that it obeys
    /// as many demands as can be obeyed) and costs no mana (`eng::attack_tax`,
    /// `block_tax`: phase never pays in steps). Else the smallest declaration that is all
    /// this, to which each attacker of the one given (each attacker's blockers together) is
    /// added in turn if the whole stays so. Blockers of an attacker with too few of them
    /// stay out from the start. Only if there is none without mana may it cost some.
    ///
    /// What is declared is sorted by object, so that equal declarations are equal moves.
    /// `Err`: a card that isn't there, or no legal declaration was found, which no
    /// position should bring about.
    pub fn complete(&self, attacks: &[(Id, Option<Id>)], blocks: &[(Id, Id)]) -> Result<Move, String> {
        let state = self.engine.state();
        let object = |id: Id| self.object(state, id).ok_or_else(|| format!("no card {}", id.0));
        match self.engine.current().decision().map(|d| d.kind) {
            Some(DecisionKind::DeclareAttackers) if blocks.is_empty() => {
                let you = Target::Player(state.opponent(state.active_player));
                let wish = attacks.iter().map(|(x, at)| Ok((object(*x)?, at.map_or(Ok(you), |at| object(at).map(Target::Object))?))).collect::<Result<Vec<_>, String>>()?;
                self.attack(&wish).map(Move::Attack)
            }
            Some(DecisionKind::DeclareBlockers) if attacks.is_empty() => {
                let wish = blocks.iter().map(|(b, a)| Ok((object(*b)?, object(*a)?))).collect::<Result<Vec<_>, String>>()?;
                self.block(&wish).map(Move::Block)
            }
            kind => Err(format!("{} attackers and {} blocks declared at {kind:?}", attacks.len(), blocks.len())),
        }
    }

    /// Hands in a finished attack or block: `complete`, then `take`. Counted in
    /// `counts.repaired` when it isn't the one given. Returns what was declared.
    pub fn declare(&mut self, attacks: &[(Id, Option<Id>)], blocks: &[(Id, Id)]) -> Result<Move, String> {
        let mv = self.complete(attacks, blocks)?;
        let state = self.engine.state();
        let id = |o: ObjId| self.id(state, o);
        let same = match &mv {
            Move::Attack(made) => {
                made.len() == attacks.len()
                    && made.iter().all(|(x, at)| {
                        let at = if let Target::Object(o) = at { id(*o) } else { None };
                        attacks.iter().any(|a| Some(a.0) == id(*x) && a.1 == at)
                    })
            }
            Move::Block(made) => made.len() == blocks.len() && made.iter().all(|(b, a)| blocks.iter().any(|x| Some(x.0) == id(*b) && Some(x.1) == id(*a))),
            _ => unreachable!("{mv:?} is no declaration"),
        };
        self.take(&mv)?;
        self.counts.repaired += u32::from(!same);
        Ok(mv)
    }

    /// The declaration to be made without asking, if all of phase's proposals come to
    /// it, and any two creatures together, which may do what neither can alone ("can't
    /// attack or block alone"; phase doesn't think of it). A declaration that can't be completed is left to be asked for, and fails there.
    pub(super) fn forced_declaration(&self) -> Option<Move> {
        let state = self.engine.state();
        if self.engine.current().decision().is_some_and(|d| d.kind == DecisionKind::DeclareAttackers) {
            let singles: Vec<Attack> = creatures(state, state.active_player)
                .filter(|id| eng::can_attack(state, *id))
                .flat_map(|id| eng::attack_targets(state, id).into_iter().map(move |at| (id, at)))
                .collect();
            let Some(first) = singles.first() else { return self.attack(&[]).ok().map(Move::Attack) };
            if eng::must_attack(state).is_empty() && self.attack_ok(&[*first]) {
                return None;
            }
            let mut at: Vec<Target> = Vec::new();
            singles.iter().for_each(|s| if !at.contains(&s.1) { at.push(s.1) });
            let all = at.iter().map(|t| singles.iter().filter(|s| s.1 == *t).copied().collect());
            let proposals = std::iter::once(Vec::new()).chain(singles.iter().map(|s| vec![*s])).chain(all).chain(two_at_once(&singles));
            return same(proposals.map(|p: Vec<Attack>| self.attack(&p))).map(Move::Attack);
        }
        let attackers = attackers(state);
        let pairs: Vec<Block> = creatures(state, state.opponent(state.active_player))
            .filter(|id| eng::can_block(state, *id))
            .flat_map(|b| attackers.iter().filter(move |a| eng::can_block_pair(state, b, **a)).map(move |a| (b, *a)))
            .collect();
        if pairs.is_empty() {
            return self.block(&[]).ok().map(Move::Block);
        }
        // With too few blockers for a menace attacker the question is the steps' own.
        let asks = |p: &Block| match eng::check_blockers(&self.engine, &[*p]) {
            Ok(()) => eng::block_tax(state, &[*p]) == 0,
            Err(e) => matches!(e, DeclareError::WrongNumber { .. }),
        };
        if eng::block_demands(state).is_empty() && pairs.iter().any(asks) {
            return None;
        }
        let groups = attackers.iter().filter(|a| eng::min_blockers(state, **a) > 1).flat_map(|a| {
            let by: Vec<Block> = pairs.iter().filter(|p| p.1 == *a).copied().collect();
            choose(&by, eng::min_blockers(state, *a))
        });
        let proposals = std::iter::once(Vec::new()).chain(pairs.iter().map(|p| vec![*p])).chain(groups).chain(two_at_once(&pairs));
        same(proposals.map(|p| self.block(&p))).map(Move::Block)
    }

    /// Cards in the order of their numbers.
    fn by_number(&self, cards: impl Iterator<Item = ObjId>) -> Vec<ObjId> {
        let mut v: Vec<ObjId> = cards.collect();
        v.sort_by_key(|id| self.id(self.engine.state(), *id));
        v
    }

    fn attack_ok(&self, set: &[Attack]) -> bool {
        eng::attack_tax(self.engine.state(), set) == 0 && eng::check_attackers(&self.engine, set).is_ok()
    }

    fn block_ok(&self, set: &[Block]) -> bool {
        eng::block_tax(self.engine.state(), set) == 0 && eng::check_blockers(&self.engine, set).is_ok()
    }

    fn attack(&self, wish: &[Attack]) -> Result<Vec<Attack>, String> {
        let mut wish = wish.to_vec();
        wish.sort_unstable_by_key(|a| a.0);
        if self.attack_ok(&wish) {
            return Ok(wish);
        }
        let mut made = self.least_attack()?;
        for a in &wish {
            if made.iter().all(|m| m.0 != a.0) {
                let mut more = made.clone();
                more.push(*a);
                if self.attack_ok(&more) {
                    made = more;
                }
            }
        }
        made.sort_unstable_by_key(|a| a.0);
        Ok(made)
    }

    /// The fewest attackers that are legal: those that must attack, each at the player if it
    /// can without mana (whatever the wish says of it, as on phase), and as many more as it
    /// takes ("can't attack alone"), those with the lowest numbers.
    fn least_attack(&self) -> Result<Vec<Attack>, String> {
        let state = self.engine.state();
        let fits = |set: &[Attack], free: bool| if free { self.attack_ok(set) } else { eng::check_attackers(&self.engine, set).is_ok() };
        let must = eng::must_attack(state);
        // What a creature attacks: first what costs nothing.
        let targets = |id: ObjId| {
            let mut t = eng::attack_targets(state, id);
            t.sort_by_key(|t| eng::attack_tax(state, &[(id, *t)]));
            t
        };
        let base: Vec<Attack> = must.iter().filter_map(|id| targets(*id).first().map(|t| (*id, *t))).collect();
        let more = creatures(state, state.active_player).filter(|id| !must.contains(id) && eng::can_attack(state, *id));
        let others: Vec<Attack> = self.by_number(more)
            .into_iter()
            .flat_map(|id| targets(id).into_iter().map(move |t| (id, t)))
            .collect();
        for free in [true, false] {
            // Where not all that must can attack together, some of them, down to none.
            let mut sets: Vec<Vec<Attack>> = vec![base.clone()];
            for n in 1..=2 {
                sets.extend(choose(&others, n).into_iter().map(|more| [base.clone(), more].concat()));
            }
            // One that must may have to attack something else (one attacker only for a planeswalker).
            for i in 0..base.len() {
                for t in targets(base[i].0) {
                    let mut other = base.clone();
                    other[i].1 = t;
                    sets.push(other);
                }
            }
            for n in (0..base.len()).rev() {
                sets.extend(choose(&base, n));
            }
            if let Some(set) = sets.into_iter().find(|s| fits(s, free)) {
                return Ok(set);
            }
        }
        Err(format!("no legal attack found: {} creatures must attack", must.len()))
    }

    fn block(&self, wish: &[Block]) -> Result<Vec<Block>, String> {
        let state = self.engine.state();
        let mut wish = wish.to_vec();
        wish.sort_unstable();
        let of = |set: &[Block], a: ObjId| set.iter().filter(|b| b.1 == a).copied().collect::<Vec<_>>();
        let all = wish.clone();
        wish.retain(|(_, a)| of(&all, *a).len() >= eng::min_blockers(state, *a));
        if self.block_ok(&wish) {
            return Ok(wish);
        }
        let mut made = self.least_block()?;
        for a in attackers(state) {
            let group: Vec<Block> = of(&wish, a).into_iter().filter(|b| !made.contains(b)).collect();
            if !group.is_empty() {
                let more = [made.clone(), group].concat();
                if self.block_ok(&more) {
                    made = more;
                }
            }
        }
        made.sort_unstable();
        Ok(made)
    }

    /// The fewest blocks that obey as many demands as can be obeyed; of equals, by the
    /// numbers of the cards.
    fn least_block(&self) -> Result<Vec<Block>, String> {
        let state = self.engine.state();
        if self.block_ok(&[]) {
            return Ok(Vec::new());
        }
        let demands = eng::block_demands(state);
        let attackers = self.by_number(attackers(state).into_iter());
        let blockers: Vec<(ObjId, Vec<ObjId>, usize)> = self.by_number(creatures(state, state.opponent(state.active_player)).filter(|b| eng::can_block(state, *b)))
            .into_iter()
            .map(|b| (b, attackers.iter().filter(|a| eng::can_block_pair(state, b, **a)).copied().collect(), eng::block_capacity(state, b)))
            .collect();
        let mut sets: Vec<Vec<Block>> = vec![Vec::new()];
        for (b, can, cap) in &blockers {
            let ways: Vec<Vec<Block>> = (0..=can.len().min(*cap)).flat_map(|n| choose(&can.iter().map(|a| (*b, *a)).collect::<Vec<_>>(), n)).take(ALL + 1).collect();
            if sets.len() * ways.len() > ALL {
                sets.clear();
                break;
            }
            sets = sets.iter().flat_map(|s| ways.iter().map(|w| [s.clone(), w.clone()].concat())).collect();
        }
        if !sets.is_empty() {
            // Each set is in the order of the numbers of its cards.
            let numbers = |s: &[Block]| s.iter().map(|(b, a)| (self.id(state, *b), self.id(state, *a))).collect::<Vec<_>>();
            sets.sort_by_cached_key(|s| (std::cmp::Reverse(demands.obeyed(s)), s.len(), numbers(s)));
            let found = sets.iter().find(|s| self.block_ok(s)).or_else(|| sets.iter().find(|s| eng::check_blockers(&self.engine, s).is_ok()));
            return found.cloned().ok_or_else(|| "no legal block found".into());
        }
        // Too many to list: step by step, as the engine judges those.
        let free = |s: &[Block]| eng::block_tax(state, s) == 0 && matches!(eng::check_blockers(&self.engine, s), Ok(()) | Err(DeclareError::MustBlock));
        let mut now: Vec<Block> = Vec::new();
        while !self.block_ok(&now) {
            let mut next: Option<Vec<Block>> = None;
            for (b, can, cap) in &blockers {
                for a in can.iter().filter(|a| !now.contains(&(*b, **a))) {
                    let mut set = now.clone();
                    if set.iter().filter(|x| x.0 == *b).count() >= *cap {
                        let last = set.iter().rposition(|x| x.0 == *b).expect("it blocks");
                        set.remove(last);
                    }
                    set.push((*b, *a));
                    for (c, can, _) in &blockers {
                        if set.iter().filter(|x| x.1 == *a).count() >= eng::min_blockers(state, *a) {
                            break;
                        }
                        if can.contains(a) && set.iter().all(|x| x.0 != *c) {
                            set.push((*c, *a));
                        }
                    }
                    let worth = |s: &[Block]| (demands.obeyed(s), std::cmp::Reverse(s.len()));
                    if demands.obeyed(&set) > demands.obeyed(&now) && next.as_ref().is_none_or(|n| worth(&set) > worth(n)) && free(&set) {
                        next = Some(set);
                    }
                }
            }
            now = next.ok_or("no legal block found")?;
        }
        Ok(now)
    }
}

/// The one declaration all proposals come to.
fn same<T: PartialEq>(mut proposals: impl Iterator<Item = Result<Vec<T>, String>>) -> Option<Vec<T>> {
    let first = proposals.next()?.ok()?;
    proposals.all(|p| p.is_ok_and(|p| p == first)).then_some(first)
}

/// What two different creatures do together.
fn two_at_once<T: Copy>(singles: &[(ObjId, T)]) -> impl Iterator<Item = Vec<(ObjId, T)>> + '_ {
    singles.iter().enumerate().flat_map(move |(i, x)| singles[i + 1..].iter().filter(move |y| y.0 != x.0).map(move |y| vec![*x, *y]))
}

fn creatures(state: &GameState, of: PlayerId) -> impl Iterator<Item = ObjId> + '_ {
    state.battlefield.iter().copied().filter(move |id| state.objects[*id].controller == of)
}

fn attackers(state: &GameState) -> Vec<ObjId> {
    state.combat.as_ref().map(|c| c.attackers.iter().map(|a| a.id).collect()).unwrap_or_default()
}

/// Every choice of `n` of them, in order.
fn choose<T: Copy>(from: &[T], n: usize) -> Vec<Vec<T>> {
    match (n, from) {
        (0, _) => vec![Vec::new()],
        (_, []) => Vec::new(),
        (_, [first, rest @ ..]) => {
            let with = choose(rest, n - 1).into_iter().map(|mut c| {
                c.insert(0, *first);
                c
            });
            with.chain(choose(rest, n)).collect()
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_choice_once() {
        assert_eq!(super::choose(&[1, 2, 3], 2), [[1, 2], [1, 3], [2, 3]]);
        assert_eq!((super::choose(&[1, 2], 0), super::choose(&[1], 2)), (vec![vec![]], vec![]));
    }
}
