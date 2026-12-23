//! Combat declared one creature at a time, and what the fights come to.
//!
//! phase lists only part of the legal combat moves: attack with nobody, one
//! creature or everybody; block with nobody or with one creature
//! (`engine::ai_support::candidates`; phase's own AI plans combat elsewhere,
//! see [`planned`]). A seat in mode [`STEPS`] is asked about its creatures in
//! turn instead, strongest first: does this one attack, and whom (CR 508.1a);
//! does this one block, and which attacker (CR 509.1a)? The engine completes
//! and checks the finished declaration, so a seat can reach every legal set of
//! attackers and blockers (except bands and creatures that block twice).
//!
//! A step's inputs also say what the rules make of each option (`facts`): who
//! dies, how much damage gets through, what the counter-attack could do. A net
//! predicts how a block turns out far better from these than from both
//! creatures' numbers (mtg/research/bridge2/04-net-study.md).

use std::collections::HashMap;
use std::sync::Arc;

use engine::ai_support::{ActionMetadata, CandidateAction, TacticalClass};
use engine::game::combat::{can_block_pair, creature_cant_attack, complete_attacker_proposals, complete_blocker_proposals, AttackTarget, CombatTaxPosture};
use engine::game::game_object::GameObject;
use engine::game::object_reads::Reader;
use engine::types::ability::TargetRef;
use engine::types::actions::GameAction;
use engine::types::card_type::CoreType;
use engine::types::game_state::{DamageSlot, GameState, WaitingFor};
use engine::types::identifiers::ObjectId;
use engine::types::keywords::Keyword;
use engine::types::player::PlayerId;
use engine::types::zones::Zone;

use crate::encoder::bytes;
use crate::play::CRE_SLOTS;

/// Seat modes (`selfplay::Game::set_mode`): choose from phase's list, ...
pub const LISTED: u8 = 0;
/// ... declare combat one creature at a time, with the combat inputs filled ...
pub const STEPS: u8 = 1;
/// ... let phase's AI declare combat for the seat (for comparisons) ...
pub const PLANNED: u8 = 2;
/// ... or let phase's AI play the seat (`bot:phase`) ...
pub const PHASE: u8 = 3;
/// ... or declare in steps, with the floor (`crate::floor`) playing the
/// obvious moves and striking the bad ones: the seat is asked only where two
/// or more options are left.
pub const FLOOR: u8 = 4;
/// ... or declare in steps, but open an attack with a menu of whole attacks
/// ([`Declaration::with_menu`]; experiments/2026-12-22-mtg-attack-sets).
pub const SETS: u8 = 5;

/// Whether a seat in `mode` declares combat one creature at a time.
pub fn in_steps(mode: u8) -> bool {
    mode == STEPS || mode == FLOOR || mode == SETS
}

/// Life left after an unblocked combat from which a chump block isn't needed.
pub const CHUMP_LIFE: i32 = 10;

/// Bytes per option (`Declaration::facts`).
pub const FACTS: usize = 32;
const PER_SLOT: usize = 5;
/// Bytes of [`encode`].
pub const OBS: usize = 2 * CRE_SLOTS * PER_SLOT + 8;

/// A player's creatures in the order the encoder and the steps use.
pub fn creatures(view: &GameState, p: PlayerId) -> Vec<&GameObject> {
    let is = |o: &&GameObject| o.zone == Zone::Battlefield && o.controller == p && o.card_types.core_types.contains(&CoreType::Creature);
    let mut list: Vec<&GameObject> = view.objects.values().filter(is).collect();
    list.sort_by_key(|o| (std::cmp::Reverse(o.power(Reader::Outside).unwrap_or(0)), std::cmp::Reverse(o.toughness(Reader::Outside).unwrap_or(0)), o.id.0));
    list
}

fn other(p: PlayerId) -> PlayerId {
    PlayerId(1 - p.0.min(1))
}

fn life(view: &GameState, p: PlayerId) -> i32 {
    view.players.iter().find(|x| x.id == p).map_or(0, |x| x.life)
}

/// A signed number as an input byte, `offset` added.
pub fn signed(n: i32, offset: i32) -> u8 {
    (n + offset).clamp(0, 255) as u8
}

/// A creature as combat sees it. Plain numbers: the maths below is shared with
/// the layer on the other engine (`mtg/aky`), where `id` is a card's serial.
#[derive(Clone, Debug, PartialEq)]
pub struct Fighter {
    pub id: ObjectId,
    pub power: i32,
    /// Toughness minus marked damage.
    pub left: i32,
    pub mana: i32,
    pub first: bool,
    pub double: bool,
    pub deathtouch: bool,
    pub trample: bool,
    pub indestructible: bool,
    pub vigilance: bool,
    pub defender: bool,
    pub menace: bool,
    pub lifelink: bool,
    /// Its damage to a player is poison, not life (CR 702.90b).
    pub infect: bool,
    /// It has an ability that triggers on attacking or on dealing damage.
    pub triggers: bool,
    pub tapped: bool,
}

impl Fighter {
    pub fn new(o: &GameObject) -> Fighter {
        let has = |k| o.has_keyword(&k);
        Fighter {
            id: o.id,
            power: o.power(Reader::Outside).unwrap_or(0).max(0),
            left: o.toughness(Reader::Outside).unwrap_or(0) - o.damage_marked(Reader::Outside) as i32,
            mana: o.mana_cost.mana_value() as i32,
            first: has(Keyword::FirstStrike),
            double: has(Keyword::DoubleStrike),
            deathtouch: has(Keyword::Deathtouch),
            trample: has(Keyword::Trample),
            indestructible: has(Keyword::Indestructible),
            vigilance: has(Keyword::Vigilance),
            defender: has(Keyword::Defender),
            menace: has(Keyword::Menace),
            lifelink: has(Keyword::Lifelink),
            infect: has(Keyword::Infect),
            triggers: o.trigger_definitions.iter_unchecked().any(|t| { let m = format!("{:?}", t.definition.mode); m.contains("Attack") || m.contains("Damage") }),
            tapped: o.tapped,
        }
    }

    /// Damage to a player when nothing blocks (CR 702.4b: double strike hits twice).
    pub fn hits(&self) -> i32 {
        self.power * if self.double { 2 } else { 1 }
    }

    /// Damage that tramples over blockers with this much toughness (CR 702.19b).
    pub fn over(&self, toughness: i32) -> i32 {
        let need = if self.deathtouch { toughness.min(1) } else { toughness };
        if self.trample { (self.hits() - need.max(0)).max(0) } else { 0 }
    }

    /// Whether it deals damage in the first-strike or the regular step (CR 510.4).
    pub fn strikes(&self, first: bool) -> bool {
        if first { self.first || self.double } else { !self.first || self.double }
    }
}

/// Whether an attacker and each creature blocking it die (CR 510.1, 510.4,
/// 702.2b deathtouch, 702.12b indestructible). The attacker aims at the
/// blockers in order.
pub fn fight(a: &Fighter, blockers: &[&Fighter]) -> (bool, Vec<bool>) {
    let (mut a_left, mut a_dies) = (a.left, false);
    let mut left: Vec<i32> = blockers.iter().map(|b| b.left).collect();
    let mut dies = vec![false; blockers.len()];
    for first in [true, false] {
        let striking = |i: &usize| !dies[*i] && blockers[*i].power > 0 && blockers[*i].strikes(first);
        let hit: i32 = (0..blockers.len()).filter(striking).map(|i| blockers[i].power).sum();
        let touched = (0..blockers.len()).filter(striking).any(|i| blockers[i].deathtouch);
        let mut damage = if !a_dies && a.strikes(first) { a.power } else { 0 };
        for i in 0..blockers.len() {
            if dies[i] || blockers[i].indestructible || damage <= 0 {
                continue;
            }
            let need = if a.deathtouch { 1 } else { left[i].max(1) };
            let dealt = damage.min(need);
            damage -= dealt;
            left[i] -= dealt;
            dies[i] = dealt == need;
        }
        a_left -= hit;
        a_dies |= !a.indestructible && hit > 0 && (a_left <= 0 || touched);
    }
    (a_dies, dies)
}

/// One attacker for [`least_through`]: the damage if unblocked and if blocked,
/// who can block it (a bit per blocker), and how many blockers that takes.
pub struct Threat {
    pub open: i32,
    pub blocked: i32,
    pub by: u128,
    pub needs: u32,
}

/// The least damage a defender can hold these attackers to when each of
/// `blockers` stops at most one of them. Serving the attackers in order of
/// damage saved is exact: the sets of attackers that can all be blocked are
/// the independent sets of a matroid. (An attacker that takes two blockers
/// counts as taking one if two could block it.)
pub fn least_through(mut threats: Vec<Threat>, blockers: u128) -> i32 {
    fn place(t: usize, threats: &[Threat], blockers: u128, seen: &mut u128, holds: &mut [usize; 128]) -> bool {
        let mut by = threats[t].by & blockers;
        while by != 0 {
            let b = by.trailing_zeros() as usize;
            by &= by - 1;
            if *seen >> b & 1 == 1 {
                continue;
            }
            *seen |= 1 << b;
            if holds[b] == usize::MAX || place(holds[b], threats, blockers, seen, holds) {
                holds[b] = t;
                return true;
            }
        }
        false
    }
    threats.sort_by_key(|t| t.blocked - t.open);
    let mut holds = [usize::MAX; 128];
    let mut total = 0;
    for t in 0..threats.len() {
        let can = threats[t].blocked < threats[t].open && (threats[t].by & blockers).count_ones() >= threats[t].needs;
        let stopped = can && place(t, &threats, blockers, &mut 0, &mut holds);
        total += if stopped { threats[t].blocked } else { threats[t].open };
    }
    total
}

/// What one option does with the creature asked about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    Stay,
    Attack(AttackTarget),
    Block(ObjectId),
    /// Menu: go through the creatures one at a time.
    Steps,
    /// Menu: this whole attack (a slot of [`Declaration::with_menu`]).
    Set(u8),
}

/// The parts of a declaration that don't change from step to step, as plain
/// numbers: read from phase in [`Declaration::start`], from the other engine
/// in `mtg/aky`.
#[derive(Debug)]
pub struct Prompt {
    pub me: PlayerId,
    pub blocking: bool,
    /// The creatures to ask about and what each may do, besides staying out:
    /// in the order of `mine`; the player before planeswalkers, and those by
    /// id; attackers in the order of `theirs`.
    pub asks: Vec<(ObjectId, Vec<To>)>,
    /// All creatures of each side, in the order of [`creatures`].
    pub mine: Vec<Fighter>,
    pub theirs: Vec<Fighter>,
    /// Per creature of one side: which of the other side's could block it, as
    /// bits over the first 128.
    pub stops_mine: Vec<u128>,
    pub stops_theirs: Vec<u128>,
    /// Attackers that take more than one blocker (CR 702.111b): how many.
    pub needs: HashMap<ObjectId, u32>,
    /// Creatures attacking me rather than a planeswalker of mine.
    pub at_me: Vec<ObjectId>,
    /// All attackers I may have to block.
    pub attackers: Vec<ObjectId>,
    /// Their creatures an effect keeps from attacking (CR 508.1c).
    pub pinned: Vec<ObjectId>,
    /// Loyalty of planeswalkers that may be attacked.
    pub loyalty: HashMap<ObjectId, u32>,
    pub my_life: i32,
    pub their_life: i32,
}

/// A declaration of attackers or blockers in progress.
#[derive(Clone, Debug)]
pub struct Declaration {
    prompt: Arc<Prompt>,
    at: usize,
    attacks: Vec<(ObjectId, AttackTarget)>,
    blocks: Vec<(ObjectId, ObjectId)>,
    /// Whole attacks offered before the first step (slot, attackers); empty: none.
    menu: Vec<(u8, Vec<(ObjectId, AttackTarget)>)>,
}

impl Declaration {
    /// Open this attack with a menu of whole attacks at the player, each a
    /// slot: 1 nobody, 2 everybody, 3 creatures nothing can block, 4 creatures
    /// no blocker kills, 5 creatures no blocker kills and survives, 6 everybody
    /// less the best blockers until the counter-attack no longer kills. Sets
    /// equal to an earlier slot are left out. Unchanged if this is a block, a
    /// step past the first, or there are fewer than two creatures to ask about.
    pub fn with_menu(mut self) -> Declaration {
        let p = Arc::clone(&self.prompt);
        let open: Vec<usize> = (self.at..p.asks.len()).filter(|&i| p.asks[i].1.iter().any(|t| matches!(t, To::Attack(AttackTarget::Player(_))))).collect();
        if p.blocking || !self.attacks.is_empty() || open.len() < 2 {
            return self;
        }
        let at_player = |i: usize| p.asks[i].1.iter().find_map(|t| if let To::Attack(a @ AttackTarget::Player(_)) = t { Some((p.asks[i].0, *a)) } else { None });
        let all: Vec<(ObjectId, AttackTarget)> = open.iter().filter_map(|&i| at_player(i)).collect();
        // One creature's duels don't depend on who else attacks.
        let duel: Vec<[u8; FACTS]> = open.iter().map(|&i| {
            let mut d = self.clone();
            d.at = i;
            d.facts_of(To::Attack(all.iter().find(|a| a.0 == p.asks[i].0).map_or(AttackTarget::Player(other(p.me)), |a| a.1)))
        }).collect();
        let pick = |keep: &dyn Fn(&[u8; FACTS]) -> bool| -> Vec<(ObjectId, AttackTarget)> { all.iter().zip(&duel).filter(|(_, f)| keep(f)).map(|(a, _)| *a).collect() };
        let mut held = self.clone();
        held.attacks = all.clone();
        while !held.attacks.is_empty() && held.counter_attack(&[]).1 >= p.my_life {
            let best = |a: &(ObjectId, AttackTarget)| p.mine.iter().find(|m| m.id == a.0).map_or((true, 0), |m| (m.vigilance, -m.left));
            let Some(k) = (0..held.attacks.len()).min_by_key(|&k| best(&held.attacks[k])) else { break };
            held.attacks.remove(k);
        }
        let sets = [Vec::new(), all.clone(), pick(&|f| f[10] == 0), pick(&|f| f[7] == 0), pick(&|f| f[30] == 0), held.attacks];
        for (k, set) in sets.into_iter().enumerate() {
            if !self.menu.iter().any(|m| m.1 == set) {
                self.menu.push((k as u8 + 1, set));
            }
        }
        self
    }

    /// What the whole attack of menu slot `slot` comes to (`FACTS` bytes): 0
    /// total power (+1); 9 attackers some blocker kills; 10 their untapped
    /// creatures; 12 attackers; 14–22 as in [`Declaration::facts`]; 23 nobody
    /// attacks; 24 damage if nothing is blocked; 26, 28 power + toughness and
    /// mana value (+1) of the attackers some blocker kills; 30 attackers some
    /// blocker kills and survives; 31 the slot.
    fn set_facts(&self, slot: u8) -> [u8; FACTS] {
        let p = &*self.prompt;
        let mut f = [0u8; FACTS];
        let after = self.with(To::Set(slot));
        let blockers = p.theirs.iter().take(128).enumerate().filter(|(_, m)| !m.tapped).fold(0u128, |m, (i, _)| m | 1 << i);
        let tallest = |by: u128| p.theirs.iter().take(128).enumerate().filter(|(k, _)| by >> k & 1 == 1).map(|(_, m)| m.left).max().unwrap_or(0);
        let (mut threats, mut open, mut power, mut risk, mut free, mut size, mut mana) = (Vec::new(), 0, 0, 0, 0, 0, 0);
        for (id, _) in &after.attacks {
            let Some(i) = p.mine.iter().position(|m| m.id == *id) else { continue };
            let (a, by) = (&p.mine[i], p.stops_mine[i] & blockers);
            threats.push(Threat { open: a.hits(), blocked: a.over(tallest(by)), by, needs: if a.menace { 2 } else { 1 } });
            open += a.hits();
            power += a.power;
            let duels: Vec<(bool, bool)> = p.theirs.iter().take(128).enumerate().filter(|(k, _)| by >> k & 1 == 1).map(|(_, b)| fight(a, &[b])).map(|(x, b)| (x, b[0])).collect();
            if duels.iter().any(|d| d.0) {
                risk += 1;
                size += a.power + a.left.max(0);
                mana += a.mana;
            }
            free += usize::from(duels.iter().any(|d| d.0 && !d.1));
        }
        let least = least_through(threats, blockers);
        let open = open.max(least);
        let (home, back) = after.counter_attack(&[]);
        (f[0], f[9], f[10], f[12]) = (signed(power, 1), bytes(risk), bytes(blockers.count_ones() as usize), bytes(after.attacks.len()));
        (f[14], f[15]) = (signed(open, 0), signed(least, 0));
        (f[16], f[17]) = (signed(p.their_life - open, 20), signed(p.their_life - least, 20));
        (f[18], f[19]) = (u8::from(open >= p.their_life), u8::from(least >= p.their_life));
        (f[20], f[21], f[22]) = (bytes(home.count_ones() as usize), signed(back, 0), u8::from(back >= p.my_life));
        (f[23], f[24]) = (u8::from(after.attacks.is_empty()), signed(open, 0));
        (f[26], f[28], f[30], f[31]) = (signed(size, 0), signed(mana, 1), bytes(free), slot);
        f
    }

    /// The first step of the declaration `me` has to make, if that is what the
    /// game waits for and there is anything to choose.
    pub fn start(view: &GameState, me: PlayerId) -> Option<Declaration> {
        let (blocking, mut asks): (bool, Vec<(ObjectId, Vec<To>)>) = match &view.waiting_for {
            WaitingFor::DeclareAttackers { player, valid_attacker_ids, valid_attack_targets, valid_attack_targets_by_attacker, .. } if *player == me => {
                let of = |id: &ObjectId| match valid_attack_targets_by_attacker {
                    Some(by) => by.get(id).cloned().unwrap_or_default(),
                    None => valid_attack_targets.clone(),
                };
                (false, valid_attacker_ids.iter().map(|id| (*id, of(id).into_iter().map(To::Attack).collect())).collect())
            }
            WaitingFor::DeclareBlockers { player, valid_blocker_ids, valid_block_targets, .. } if *player == me => {
                let of = |id: &ObjectId| valid_block_targets.get(id).cloned().unwrap_or_default();
                (true, valid_blocker_ids.iter().map(|id| (*id, of(id).into_iter().map(To::Block).collect())).collect())
            }
            _ => return None,
        };
        let (mine, theirs) = (creatures(view, me), creatures(view, other(me)));
        let rank = |list: &[&GameObject], id: ObjectId| list.iter().position(|o| o.id == id).unwrap_or(usize::MAX);
        asks.sort_by_key(|(id, _)| (rank(&mine, *id), id.0));
        for (_, to) in &mut asks {
            to.sort_by_key(|t| match t {
                To::Attack(AttackTarget::Player(p)) => (0, p.0 as u64),
                To::Attack(AttackTarget::Planeswalker(id) | AttackTarget::Battle(id)) => (1, id.0),
                To::Block(a) => (rank(&theirs, *a), a.0),
                To::Stay | To::Steps | To::Set(_) => (0, 0),
            });
            to.dedup();
        }
        // Who could block whom: their untapped creatures mine, and mine theirs
        // (now, or in the counter-attack).
        let mask = |attacker: &GameObject, side: &[&GameObject]| {
            let can = |b: &&GameObject| can_block_pair(view, b.id, attacker.id);
            side.iter().take(128).enumerate().filter(|(_, b)| can(b)).fold(0u128, |m, (i, _)| m | 1 << i)
        };
        let stops_mine = if blocking { vec![0; mine.len()] } else { mine.iter().map(|a| mask(a, &theirs)).collect() };
        let stops_theirs = if blocking {
            theirs
                .iter()
                .map(|a| {
                    let can = |b: &&GameObject| asks.iter().any(|(id, to)| *id == b.id && to.contains(&To::Block(a.id)));
                    mine.iter().take(128).enumerate().filter(|(_, b)| can(b)).fold(0u128, |m, (i, _)| m | 1 << i)
                })
                .collect()
        } else {
            theirs.iter().map(|a| mask(a, &mine)).collect()
        };
        let needs = match &view.waiting_for {
            WaitingFor::DeclareBlockers { block_requirements, .. } => block_requirements.iter().map(|(id, r)| (*id, r.count)).collect(),
            _ => mine.iter().chain(&theirs).filter(|o| o.has_keyword(&Keyword::Menace)).map(|o| (o.id, 2)).collect(),
        };
        let attacking = |only_me: bool| -> Vec<ObjectId> {
            let list = view.combat.as_ref().map(|c| &c.attackers[..]).unwrap_or_default();
            list.iter().filter(|a| a.defending_player == me && (!only_me || matches!(a.attack_target, AttackTarget::Player(_)))).map(|a| a.object_id).collect()
        };
        let (at_me, attackers) = if blocking { (attacking(true), attacking(false)) } else { Default::default() };
        let loyalty = view.objects.values().filter_map(|o| Some((o.id, o.loyalty(Reader::Outside)?))).collect();
        let prompt = Prompt {
            me,
            blocking,
            asks,
            mine: mine.iter().map(|o| Fighter::new(o)).collect(),
            theirs: theirs.iter().map(|o| Fighter::new(o)).collect(),
            stops_mine,
            stops_theirs,
            needs,
            at_me,
            attackers,
            pinned: theirs.iter().filter(|o| creature_cant_attack(view, o.id)).map(|o| o.id).collect(),
            loyalty,
            my_life: life(view, me),
            their_life: life(view, other(me)),
        };
        Declaration::of(prompt)
    }

    /// The first step of the declaration `prompt` describes, if there is
    /// anything to choose.
    pub fn of(prompt: Prompt) -> Option<Declaration> {
        let mut d = Declaration { prompt: Arc::new(prompt), at: 0, attacks: Vec::new(), blocks: Vec::new(), menu: Vec::new() };
        d.skip_idle();
        d.asked().map(|_| d)
    }

    pub fn prompt(&self) -> &Prompt {
        &self.prompt
    }

    /// The attacks chosen so far.
    pub fn attacks(&self) -> &[(ObjectId, AttackTarget)] {
        &self.attacks
    }

    /// The blocks chosen so far (blocker, attacker), without the test of
    /// [`Declaration::finish`] that each attacker has enough of them.
    pub fn blocks(&self) -> &[(ObjectId, ObjectId)] {
        &self.blocks
    }

    /// Those of them that count: too few blockers for an attacker are none
    /// (CR 702.111b).
    pub fn enough_blocks(&self) -> Vec<(ObjectId, ObjectId)> {
        self.blocks.iter().filter(|b| self.blockers_of(b.1).count() >= self.needed(b.1) as usize).copied().collect()
    }

    pub fn is_block(&self) -> bool {
        self.prompt.blocking
    }

    /// The creature this step asks about.
    pub fn asked(&self) -> Option<ObjectId> {
        self.prompt.asks.get(self.at).map(|a| a.0)
    }

    /// Creatures still to ask about after this one.
    fn later(&self) -> &[(ObjectId, Vec<To>)] {
        &self.prompt.asks[(self.at + 1).min(self.prompt.asks.len())..]
    }

    /// This step's options: stay out first. An attacker that takes several
    /// blockers is offered only while enough creatures are left to block it.
    pub fn options(&self) -> Vec<To> {
        if !self.menu.is_empty() {
            return std::iter::once(To::Steps).chain(self.menu.iter().map(|m| To::Set(m.0))).collect();
        }
        let mut out = vec![To::Stay];
        let Some((_, to)) = self.prompt.asks.get(self.at) else { return out };
        out.extend(to.iter().copied().filter(|t| match t {
            To::Block(a) => {
                let later = self.later().iter().filter(|(_, to)| to.contains(&To::Block(*a))).count();
                self.blockers_of(*a).count() + 1 + later >= self.needed(*a) as usize
            }
            _ => true,
        }));
        out
    }

    fn needed(&self, attacker: ObjectId) -> u32 {
        self.prompt.needs.get(&attacker).copied().unwrap_or(1)
    }

    fn blockers_of(&self, attacker: ObjectId) -> impl Iterator<Item = ObjectId> + '_ {
        self.blocks.iter().filter(move |b| b.1 == attacker).map(|b| b.0)
    }

    fn skip_idle(&mut self) {
        while self.at < self.prompt.asks.len() && self.options().len() < 2 {
            self.at += 1;
        }
    }

    /// The declaration so far with option `to` for the creature asked about.
    fn with(&self, to: To) -> Declaration {
        let mut d = self.clone();
        match (to, self.asked()) {
            (To::Attack(t), Some(id)) => d.attacks.push((id, t)),
            (To::Block(a), Some(id)) => d.blocks.push((id, a)),
            (To::Set(slot), _) => d.attacks = self.menu.iter().find(|m| m.0 == slot).map(|m| m.1.clone()).unwrap_or_default(),
            _ => {}
        }
        if matches!(to, To::Steps | To::Set(_)) {
            d.menu.clear();
        }
        d
    }

    /// Take option `k`; true if there is another creature to ask about.
    pub fn choose(&mut self, k: usize) -> bool {
        let to = self.options()[k];
        *self = self.with(to);
        match to {
            To::Steps => return self.asked().is_some(),
            To::Set(_) => {
                self.at = self.prompt.asks.len();
                return false;
            }
            _ => {}
        }
        self.at += 1;
        self.skip_idle();
        self.asked().is_some()
    }

    fn action(&self) -> GameAction {
        if self.prompt.blocking {
            GameAction::DeclareBlockers { assignments: self.blocks.clone() }
        } else {
            GameAction::DeclareAttackers { attacks: self.attacks.clone(), bands: Vec::new() }
        }
    }

    /// This step's options as candidates: the declaration so far, plus theirs.
    pub fn candidates(&self) -> Vec<CandidateAction> {
        let class = || if self.prompt.blocking { TacticalClass::Block } else { TacticalClass::Attack };
        let of = |to| CandidateAction { action: self.with(to).action(), metadata: ActionMetadata::for_actor(Some(self.prompt.me), class()) };
        self.options().into_iter().map(of).collect()
    }

    /// The finished declaration, legal on `state`: what was chosen, or if the
    /// engine doesn't take that, as much of it as fits the rules.
    pub fn finish(&self, state: &GameState) -> GameAction {
        if self.prompt.blocking {
            legal_blocks(state, self.prompt.me, self.enough_blocks())
        } else {
            legal_attacks(state, self.attacks.clone())
        }
    }

    /// What option `to` means, by the rules (`FACTS` bytes). X is the creature
    /// asked about, A the attacker it blocks; "+n" says what is added so that
    /// 0 stays "doesn't apply".
    ///
    /// | bytes | a block | an attack |
    /// |---|---|---|
    /// | 0–2 | X's power, toughness left, mana value (+1) | same |
    /// | 3–5 | A's power, toughness left, mana value (+1) | 5: loyalty of the planeswalker attacked (+1) |
    /// | 6 | | X attacks a planeswalker or battle |
    /// | 7 | A can kill X | some possible blocker kills X |
    /// | 8 | A dies to its blockers | every possible blocker would die to X |
    /// | 9 | A dies to X alone | possible blockers that kill X |
    /// | 10 | blockers already on A | possible blockers |
    /// | 11 | blockers A still needs (menace) | possible blockers that die to X |
    /// | 12, 13 | creatures declared with this option; still to ask about | same |
    /// | 14, 15 | damage if nothing else is blocked; if the defender does its best | same |
    /// | 16, 17 | the defender's life after each (+20) | same |
    /// | 18, 19 | whether each kills the defender | same |
    /// | 20 | my creatures dying in the blocks so far | my creatures left to block |
    /// | 21, 22 | attackers dying so far; | least damage of the counter-attack; it kills me |
    /// | 23 | staying out | same |
    /// | 24 | damage this option stops | adds |
    /// | 25, 26 | power + toughness this fight kills, loses | 26: X's, if a blocker kills it |
    /// | 27, 28 | mana value this fight kills, loses (+1) | 28: X's, if a blocker kills it (+1) |
    /// | 29 | the attack kills if nothing more is blocked | same, without X |
    /// | 30 | | possible blockers that kill X and live |
    ///
    /// [`other_facts`] uses some of the same bytes for other decisions.
    pub fn facts(&self, to: To) -> [u8; FACTS] {
        match to {
            To::Set(slot) => return self.set_facts(slot),
            To::Steps => {
                let mut f = [0u8; FACTS];
                f[13] = bytes(self.prompt.asks.len() - self.at.min(self.prompt.asks.len()));
                return f;
            }
            _ => {}
        }
        let mut f = self.facts_of(to);
        let without = if to == To::Stay { f } else { self.facts_of(To::Stay) };
        f[24] = f[14].abs_diff(without[14]);
        f[29] = without[18];
        f
    }

    /// The counter-attack against this declaration of attackers: my creatures
    /// left to block (a bit each), and the least damage it does. Everything
    /// they have, less `pinned`, against what stays untapped here (attacking
    /// taps, CR 508.1f; creatures not asked about yet count as staying).
    fn counter_attack(&self, pinned: &[ObjectId]) -> (u128, i32) {
        let p = &*self.prompt;
        let gone = |m: &Fighter| m.tapped || (!m.vigilance && self.attacks.iter().any(|a| a.0 == m.id));
        let home = p.mine.iter().take(128).enumerate().filter(|(_, m)| !gone(m)).fold(0u128, |m, (i, _)| m | 1 << i);
        let tallest = |by: u128| p.mine.iter().take(128).enumerate().filter(|(k, _)| by >> k & 1 == 1).map(|(_, m)| m.left).max().unwrap_or(0);
        let back: Vec<Threat> = p
            .theirs
            .iter()
            .enumerate()
            .filter(|(_, a)| !a.defender && !pinned.contains(&a.id))
            .map(|(i, a)| {
                let by = p.stops_theirs[i] & home;
                Threat { open: a.hits(), blocked: a.over(tallest(by)), by, needs: if a.menace { 2 } else { 1 } }
            })
            .collect();
        (home, least_through(back, home))
    }

    // What the floor asks. None of it is claimed with infect about: the life
    // totals here don't count poison. `facts` leaves out lifelink and creatures that
    // can't attack; nets are trained on those bytes, so they stay as they are.

    /// With option `to` the attack kills however they block, also counting the
    /// life their blockers could gain (CR 702.15b: lifelink gains it as the
    /// damage is dealt, before anyone is checked for 0 life).
    pub fn surely_kills(&self, to: To) -> bool {
        let p = &*self.prompt;
        let f = self.facts_of(to);
        let after = self.with(to);
        let blocks = |k: usize| after.attacks.iter().filter_map(|a| p.mine.iter().position(|m| m.id == a.0)).any(|i| p.stops_mine[i] >> k & 1 == 1);
        let gain: i32 = p.theirs.iter().take(128).enumerate().filter(|(k, b)| b.lifelink && !b.tapped && blocks(*k)).map(|(_, b)| b.hits()).sum();
        let infect = p.mine.iter().any(|m| m.infect && after.attacks.iter().any(|a| a.0 == m.id));
        !infect && f[19] == 1 && i32::from(f[15]) >= p.their_life + gain
    }

    /// With option `to` no blocks still to come keep me alive, also counting
    /// the life my blockers could gain.
    pub fn surely_dead(&self, to: To) -> bool {
        let p = &*self.prompt;
        let f = self.facts_of(to);
        let after = self.with(to);
        let may_block = |id: ObjectId| after.blocks.iter().any(|b| b.0 == id) || self.later().iter().any(|l| l.0 == id);
        let gain: i32 = p.mine.iter().filter(|m| m.lifelink && may_block(m.id)).map(Fighter::hits).sum();
        let infect = p.theirs.iter().any(|t| t.infect && p.attackers.contains(&t.id));
        !infect && f[19] == 1 && i32::from(f[15]) >= p.my_life + gain
    }

    /// With option `to` the counter-attack kills me: by creatures that can
    /// attack, and after the life my creatures gain, attacking or blocking.
    /// Not said of an attack with triggers of its own (it makes blockers,
    /// kills theirs, drains): what those do isn't looked at.
    pub fn swing_back_kills(&self, to: To) -> bool {
        let p = &*self.prompt;
        let after = self.with(to);
        if p.theirs.iter().any(|t| t.infect) || p.mine.iter().any(|m| m.triggers && after.attacks.iter().any(|a| a.0 == m.id)) {
            return false;
        }
        let gain: i32 = p.mine.iter().filter(|m| m.lifelink).map(Fighter::hits).sum();
        after.counter_attack(&p.pinned).1 >= p.my_life + gain
    }

    // Advice from one fight's numbers (experiments/2026-12-22-mtg-floor-combat-advice).
    // None of it knows tricks, tapping or triggers of theirs.

    /// A block by the creature asked about alone that leaves it alive.
    pub fn free_block(&self, to: To) -> bool {
        let To::Block(a) = to else { return false };
        let f = self.facts(to);
        self.needed(a) <= 1 && f[3] > 0 && f[7] == 0
    }

    /// A block that loses the creature asked about, doesn't kill the attacker,
    /// and isn't needed: unblocked, this combat leaves [`CHUMP_LIFE`] or more.
    pub fn needless_chump(&self, to: To) -> bool {
        let To::Block(a) = to else { return false };
        let (f, stay) = (self.facts(to), self.facts(To::Stay));
        self.needed(a) <= 1 && f[7] == 1 && f[8] == 0 && i32::from(stay[16]) - 20 >= CHUMP_LIFE
    }

    /// An attack on the player that none of their creatures could block, by a
    /// creature with power, that makes the counter-attack no worse.
    pub fn free_attack(&self, to: To) -> bool {
        if !matches!(to, To::Attack(AttackTarget::Player(_))) {
            return false;
        }
        let f = self.facts(to);
        f[0] > 1 && f[10] == 0 && self.with(to).counter_attack(&self.prompt.pinned).1 <= self.counter_attack(&self.prompt.pinned).1
    }

    /// An attack by a creature that every possible blocker kills without
    /// dying, when the attack isn't surely lethal and they have a possible
    /// blocker for each attacker so far. Not said of a creature with triggers.
    pub fn lost_attacker(&self, to: To) -> bool {
        if !matches!(to, To::Attack(_)) {
            return false;
        }
        let p = &*self.prompt;
        let f = self.facts(to);
        let triggers = self.asked().and_then(|id| p.mine.iter().find(|m| m.id == id)).is_some_and(|m| m.triggers);
        !triggers && f[10] > 0 && f[9] == f[10] && f[11] == 0 && f[19] == 0 && usize::from(f[10]) >= self.with(to).attacks.len()
    }

    fn facts_of(&self, to: To) -> [u8; FACTS] {
        let p = &*self.prompt;
        let mut f = [0u8; FACTS];
        let Some(x) = self.asked().and_then(|id| p.mine.iter().find(|m| m.id == id)) else { return f };
        let after = self.with(to);
        (f[0], f[1], f[2]) = (signed(x.power, 1), signed(x.left, 1), signed(x.mana, 1));
        f[13] = bytes(self.later().len());
        f[23] = u8::from(to == To::Stay);
        let size = |c: &Fighter| signed(c.power + c.left.max(0), 0);
        let (mut open, least, life);
        if p.blocking {
            if let To::Block(a) = to {
                let on: Vec<ObjectId> = after.blockers_of(a).collect();
                if let Some(a) = p.theirs.iter().find(|t| t.id == a) {
                    (f[3], f[4], f[5]) = (signed(a.power, 1), signed(a.left, 1), signed(a.mana, 1));
                    // Aim at the creature asked about first: can this fight cost it?
                    let mut with = vec![x];
                    with.extend(p.mine.iter().filter(|m| m.id != x.id && on.contains(&m.id)));
                    let (a_dies, dies) = fight(a, &with);
                    f[7] = u8::from(dies[0]);
                    f[8] = u8::from(a_dies);
                    if a_dies {
                        (f[25], f[27]) = (size(a), signed(a.mana, 1));
                    }
                    if dies[0] {
                        (f[26], f[28]) = (size(x), signed(x.mana, 1));
                    }
                    f[9] = u8::from(fight(a, &[x]).0);
                    f[10] = bytes(on.len() - 1);
                    f[11] = bytes((self.needed(a.id) as usize).saturating_sub(on.len()));
                }
            }
            f[12] = bytes(after.blocks.len());
            let mut threats = Vec::new();
            (open, life) = (0, p.my_life);
            let (mut lost, mut killed) = (0, 0);
            for id in &p.attackers {
                let Some(i) = p.theirs.iter().position(|t| t.id == *id) else { continue };
                let (a, by) = (&p.theirs[i], p.stops_theirs[i]);
                let on: Vec<&Fighter> = p.mine.iter().filter(|m| after.blockers_of(*id).any(|b| b == m.id)).collect();
                let at_me = p.at_me.contains(id);
                if on.len() < self.needed(*id) as usize {
                    if at_me {
                        let tallest = p.mine.iter().take(128).enumerate().filter(|(k, _)| by >> k & 1 == 1).map(|(_, m)| m.left).max().unwrap_or(0);
                        threats.push(Threat { open: a.hits(), blocked: a.over(tallest), by, needs: self.needed(*id) - on.len() as u32 });
                        open += a.hits();
                    }
                } else {
                    let (a_dies, dies) = fight(a, &on);
                    killed += usize::from(a_dies);
                    lost += dies.iter().filter(|d| **d).count();
                    if at_me {
                        let through = a.over(on.iter().map(|b| b.left).sum());
                        threats.push(Threat { open: through, blocked: through, by: 0, needs: 1 });
                        open += through;
                    }
                }
            }
            let later = p.mine.iter().take(128).enumerate().filter(|(_, m)| self.later().iter().any(|l| l.0 == m.id)).fold(0u128, |m, (i, _)| m | 1 << i);
            least = least_through(threats, later);
            f[20] = bytes(lost);
            f[21] = bytes(killed);
        } else {
            if let To::Attack(t) = to {
                let i = p.mine.iter().position(|m| m.id == x.id).unwrap_or(0);
                let can: Vec<&Fighter> = p.theirs.iter().take(128).enumerate().filter(|(k, b)| !b.tapped && p.stops_mine[i] >> k & 1 == 1).map(|(_, b)| b).collect();
                let duels: Vec<(bool, bool)> = can.iter().map(|b| fight(x, &[b])).map(|(x_dies, b_dies)| (x_dies, b_dies[0])).collect();
                let kills_x = duels.iter().filter(|d| d.0).count();
                let dies = duels.iter().filter(|d| d.1).count();
                f[30] = bytes(duels.iter().filter(|d| d.0 && !d.1).count());
                f[7] = u8::from(kills_x > 0);
                f[8] = u8::from(!can.is_empty() && dies == can.len());
                if kills_x > 0 {
                    (f[26], f[28]) = (size(x), signed(x.mana, 1));
                }
                (f[9], f[10], f[11]) = (bytes(kills_x), bytes(can.len()), bytes(dies));
                if let AttackTarget::Planeswalker(id) | AttackTarget::Battle(id) = t {
                    f[6] = 1;
                    f[5] = signed(p.loyalty.get(&id).copied().unwrap_or(0) as i32, 1);
                }
            }
            f[12] = bytes(after.attacks.len());
            // CR 509.1a: only untapped creatures block.
            let untapped = |side: &[Fighter]| side.iter().take(128).enumerate().filter(|(_, m)| !m.tapped).fold(0u128, |m, (i, _)| m | 1 << i);
            let tallest = |side: &[Fighter], by: u128| side.iter().take(128).enumerate().filter(|(k, _)| by >> k & 1 == 1).map(|(_, m)| m.left).max().unwrap_or(0);
            let mut threats = Vec::new();
            (open, life) = (0, p.their_life);
            let blockers = untapped(&p.theirs);
            for (id, t) in &after.attacks {
                let Some(i) = p.mine.iter().position(|m| m.id == *id) else { continue };
                let (a, by) = (&p.mine[i], p.stops_mine[i] & blockers);
                if matches!(t, AttackTarget::Player(_)) {
                    threats.push(Threat { open: a.hits(), blocked: a.over(tallest(&p.theirs, by)), by, needs: if a.menace { 2 } else { 1 } });
                    open += a.hits();
                }
            }
            least = least_through(threats, blockers);
            let (home, back) = after.counter_attack(&[]);
            f[20] = bytes(home.count_ones() as usize);
            f[21] = signed(back, 0);
            f[22] = u8::from(back >= p.my_life);
        }
        open = open.max(least);
        (f[14], f[15]) = (signed(open, 0), signed(least, 0));
        (f[16], f[17]) = (signed(life - open, 20), signed(life - least, 20));
        (f[18], f[19]) = (u8::from(open >= life), u8::from(least >= life));
        f
    }
}

/// The blockers an attacker's damage could kill instead of the ones the
/// engine's split does: it goes through them in one fixed order (CR 510.1c lets
/// the attacker's controller choose). One split per other set of blockers that
/// can't be enlarged; what is left over goes to the next one.
pub fn other_kills(total: u32, slots: &[DamageSlot]) -> Vec<Vec<(ObjectId, u32)>> {
    let n = slots.len().min(8);
    let cost = |set: u32| (0..n).filter(|i| set >> i & 1 == 1).map(|i| slots[i].lethal_minimum).sum::<u32>();
    if slots.len() < 2 || cost((1 << n) - 1) <= total {
        return Vec::new();
    }
    let (mut left, mut fixed) = (total, 0u32);
    for (i, s) in slots.iter().enumerate().take(n) {
        if s.lethal_minimum <= left {
            fixed |= 1 << i;
        }
        left -= left.min(s.lethal_minimum);
    }
    let full = |set: &u32| cost(*set) <= total && (0..n).all(|i| set >> i & 1 == 1 || cost(*set | 1 << i) > total);
    (1..1u32 << n)
        .filter(full)
        .filter(|set| *set != fixed)
        .take(8)
        .map(|set| {
            let mut left = total - cost(set);
            let mut amount = |(i, s): (usize, &DamageSlot)| {
                if i < n && set >> i & 1 == 1 {
                    return (s.blocker_id, s.lethal_minimum);
                }
                let rest = left.min(s.lethal_minimum);
                left -= rest;
                (s.blocker_id, rest)
            };
            slots.iter().enumerate().map(&mut amount).collect()
        })
        .collect()
}

/// Damage splits to offer besides phase's own at this prompt.
pub fn more_splits(state: &GameState) -> Vec<CandidateAction> {
    let WaitingFor::AssignCombatDamage { player, total_damage, blockers, .. } = &state.waiting_for else { return Vec::new() };
    other_kills(*total_damage, blockers)
        .into_iter()
        .map(|assignments| CandidateAction {
            action: GameAction::AssignCombatDamage { mode: Default::default(), assignments, trample_damage: 0, controller_damage: 0 },
            metadata: ActionMetadata::for_actor(Some(*player), TacticalClass::Selection),
        })
        .collect()
}

/// `Declaration::facts` for decisions that aren't declarations, in the same
/// bytes: a damage split (X the attacker, 12 how many blockers it kills, 24
/// damage trampling over, 25 and 27 their size and mana value); a target (A
/// the target, X the creature chosen before it, as in a fight, 7 and 8 whether
/// each one's power kills the other); 31 which ability of a card (+1).
pub fn other_facts(view: &GameState, action: &GameAction) -> [u8; FACTS] {
    let mut f = [0u8; FACTS];
    let fighter = |id: &ObjectId| view.objects.get(id).filter(|o| o.card_types.core_types.contains(&CoreType::Creature)).map(Fighter::new);
    let target = match action {
        GameAction::AssignCombatDamage { assignments, trample_damage, .. } => {
            let WaitingFor::AssignCombatDamage { attacker_id, blockers, .. } = &view.waiting_for else { return f };
            let dies = |id: &ObjectId, n: u32| blockers.iter().any(|b| b.blocker_id == *id && n >= b.lethal_minimum);
            let dead: Vec<Fighter> = assignments.iter().filter(|(id, n)| dies(id, *n)).filter_map(|(id, _)| fighter(id)).collect();
            return split_facts(fighter(attacker_id).as_ref(), &dead, *trample_damage);
        }
        GameAction::ActivateAbility { ability_index, .. } => {
            f[31] = bytes(ability_index + 1);
            return f;
        }
        GameAction::ChooseTarget { target: Some(TargetRef::Object(id)) } => id,
        GameAction::SelectTargets { targets } => match targets.first() {
            Some(TargetRef::Object(id)) => id,
            _ => return f,
        },
        _ => return f,
    };
    let before = match &view.waiting_for {
        WaitingFor::TargetSelection { selection, .. } => selection.selected_slots.iter().flatten().filter_map(|t| match t {
            TargetRef::Object(id) => fighter(id),
            _ => None,
        }).last(),
        _ => None,
    };
    target_facts(fighter(target).as_ref(), before.as_ref())
}

/// [`other_facts`] of a damage split: the attacker, the blockers dealt lethal
/// damage (indestructible ones don't count), and the damage trampling over.
pub fn split_facts(attacker: Option<&Fighter>, dealt_lethal: &[Fighter], trample: u32) -> [u8; FACTS] {
    let mut f = [0u8; FACTS];
    if let Some(x) = attacker {
        (f[0], f[1], f[2]) = (signed(x.power, 1), signed(x.left, 1), signed(x.mana, 1));
    }
    let dead: Vec<&Fighter> = dealt_lethal.iter().filter(|b| !b.indestructible).collect();
    f[12] = bytes(dead.len());
    f[24] = bytes(trample as usize);
    f[25] = signed(dead.iter().map(|b| b.power + b.left.max(0)).sum(), 0);
    f[27] = signed(dead.iter().map(|b| b.mana + 1).sum(), 0);
    f
}

/// [`other_facts`] of a target (None: no creature), and while a spell or an
/// activated ability is announced, the last creature targeted before it.
pub fn target_facts(target: Option<&Fighter>, before: Option<&Fighter>) -> [u8; FACTS] {
    let mut f = [0u8; FACTS];
    let kills = |a: &Fighter, b: &Fighter| !b.indestructible && a.power > 0 && (a.deathtouch || a.power >= b.left);
    let Some(a) = target else { return f };
    (f[3], f[4], f[5]) = (signed(a.power, 1), signed(a.left, 1), signed(a.mana, 1));
    if let Some(x) = before {
        (f[0], f[1], f[2]) = (signed(x.power, 1), signed(x.left, 1), signed(x.mana, 1));
        (f[7], f[8]) = (u8::from(kills(a, x)), u8::from(kills(x, a)));
    }
    f
}

/// Factors for the bytes of `facts`.
pub fn facts_scale() -> [f32; FACTS] {
    let mut s = [1.0; FACTS];
    for k in [0, 1, 2, 3, 4, 5, 10, 11, 12, 13, 20, 21, 25, 26, 27, 28, 30, 31] {
        s[k] = 1.0 / 6.0;
    }
    (s[14], s[15], s[24]) = (0.1, 0.1, 0.1);
    (s[16], s[17]) = (0.05, 0.05);
    s
}

/// The attack nearest to `want` that the engine takes (CR 508.1c–d): `want`
/// itself, or the declaration the rules force plus the attackers that fit it.
fn legal_attacks(state: &GameState, want: Vec<(ObjectId, AttackTarget)>) -> GameAction {
    let ask = |x: &Vec<(ObjectId, AttackTarget)>| match complete_attacker_proposals(state, std::slice::from_ref(x), CombatTaxPosture::Refuse).pop() {
        Some(GameAction::DeclareAttackers { attacks, .. }) => attacks,
        _ => Vec::new(),
    };
    let mut got = ask(&want);
    if got != want {
        for a in want {
            if got.iter().all(|g| g.0 != a.0) {
                let mut more = got.clone();
                more.push(a);
                if ask(&more) == more {
                    got = more;
                }
            }
        }
    }
    GameAction::DeclareAttackers { attacks: got, bands: Vec::new() }
}

/// The same for blocks (CR 509.1b–c), adding all blockers of an attacker at once.
fn legal_blocks(state: &GameState, me: PlayerId, want: Vec<(ObjectId, ObjectId)>) -> GameAction {
    let ask = |x: &Vec<(ObjectId, ObjectId)>| match complete_blocker_proposals(state, me, std::slice::from_ref(x), CombatTaxPosture::Refuse).pop() {
        Some(GameAction::DeclareBlockers { assignments }) => assignments,
        _ => Vec::new(),
    };
    let mut got = ask(&want);
    if got != want {
        let mut attackers: Vec<ObjectId> = Vec::new();
        for b in &want {
            if !attackers.contains(&b.1) {
                attackers.push(b.1);
            }
        }
        for a in attackers {
            let mut more = got.clone();
            more.extend(want.iter().filter(|b| b.1 == a && got.iter().all(|g| g.0 != b.0)));
            if more != got && ask(&more) == more {
                got = more;
            }
        }
    }
    GameAction::DeclareBlockers { assignments: got }
}

/// The declaration phase's own AI (at "hard", without its lookahead) would
/// make at this prompt, or None if the game waits for something else.
pub fn planned(view: &GameState, me: PlayerId) -> Option<GameAction> {
    use phase_ai::combat_ai::{choose_attackers_with_targets_with_profile, choose_blockers_with_profile, CombatLookahead};
    use phase_ai::config::{create_config, AiDifficulty, Platform};
    let profile = || create_config(AiDifficulty::Hard, Platform::Native).profile;
    match &view.waiting_for {
        WaitingFor::DeclareAttackers { player, valid_attacker_ids, valid_attack_targets, .. } if *player == me => {
            let want = choose_attackers_with_targets_with_profile(
                view, me, &profile(), CombatLookahead::Disabled, Some(valid_attacker_ids), Some(valid_attack_targets), None);
            Some(legal_attacks(view, want))
        }
        WaitingFor::DeclareBlockers { player, valid_block_targets, .. } if *player == me => {
            let attackers: Vec<ObjectId> = view.combat.as_ref().map(|c| c.attackers.iter().map(|a| a.object_id).collect()).unwrap_or_default();
            Some(legal_blocks(view, me, choose_blockers_with_profile(view, me, &attackers, &profile(), Some(valid_block_targets))))
        }
        _ => None,
    }
}

/// The combat part of the dense observation (`OBS` bytes), from the combat on
/// `view` and the declaration in progress. Per creature slot, mine then the
/// opponent's: in combat; power and toughness it faces; asked about now; still
/// to be asked about (mine) or open to a block by the creature asked about
/// (theirs). Then: 1 attack or 2 block step, creatures left to ask about,
/// attackers, damage getting through as things stand, the defender's life
/// after it (+20), whether that kills, blocks declared, blockers.
pub fn encode(view: &GameState, me: PlayerId, step: Option<&Declaration>, out: &mut [u8]) {
    if step.is_none() && view.combat.as_ref().is_none_or(|c| c.attackers.is_empty()) {
        return;
    }
    let declared = view.combat.iter().flat_map(|c| {
        c.attackers.iter().map(|a| Fight {
            attacker: a.object_id,
            at_player: matches!(a.attack_target, AttackTarget::Player(_)),
            blocked: a.blocked,
            by: c.blocker_assignments.get(&a.object_id).cloned().unwrap_or_default(),
        })
    }).collect();
    let sides = [me, other(me)].map(|p| creatures(view, p).into_iter().map(|o| o.id).collect());
    let fighter = |id: &ObjectId| view.objects.get(id).map(Fighter::new);
    let blocks_declared = view.combat.as_ref().is_some_and(|c| !c.blockers_declared_by.is_empty());
    encode_fights(declared, step, &sides, &fighter, life(view, other(view.active_player)), blocks_declared, out);
}

/// An attacker on the board and its blockers.
pub struct Fight {
    pub attacker: ObjectId,
    /// It attacks the player, not a planeswalker or battle.
    pub at_player: bool,
    /// It has been blocked, even if no blocker is left.
    pub blocked: bool,
    pub by: Vec<ObjectId>,
}

/// [`encode`] from plain data: the attackers on the board, both sides' creatures
/// in the order of [`creatures`] (mine first), what is known of a creature by
/// its id, the defending player's life (the one whose turn it isn't), and whether
/// blockers have been declared (also if there were none).
pub fn encode_fights(
    declared: Vec<Fight>, step: Option<&Declaration>, sides: &[Vec<ObjectId>; 2], fighter: &dyn Fn(&ObjectId) -> Option<Fighter>, defender: i32,
    blocks_declared: bool, out: &mut [u8],
) {
    let at_player = |t: &AttackTarget| matches!(t, AttackTarget::Player(_));
    let fights: Vec<Fight> = match step {
        Some(d) if !d.is_block() => d.attacks.iter().map(|(id, t)| Fight { attacker: *id, at_player: at_player(t), blocked: false, by: Vec::new() }).collect(),
        _ => declared
            .into_iter()
            .map(|mut f| {
                f.by.extend(step.iter().flat_map(|d| d.blockers_of(f.attacker)));
                f.blocked |= !f.by.is_empty();
                f
            })
            .collect(),
    };
    if fights.is_empty() && step.is_none() {
        return;
    }
    let now: Vec<To> = step.map(|d| d.options()).unwrap_or_default();
    for (s, side) in sides.iter().enumerate() {
        for (k, &o) in side.iter().take(CRE_SLOTS).enumerate() {
            let r = &mut out[(s * CRE_SLOTS + k) * PER_SLOT..][..PER_SLOT];
            let faces: Vec<ObjectId> = fights
                .iter()
                .flat_map(|f| if f.attacker == o { f.by.clone() } else if f.by.contains(&o) { vec![f.attacker] } else { Vec::new() })
                .collect();
            r[0] = u8::from(fights.iter().any(|f| f.attacker == o || f.by.contains(&o)));
            r[1] = signed(faces.iter().filter_map(fighter).map(|f| f.power).sum(), 0);
            r[2] = signed(faces.iter().filter_map(fighter).map(|f| f.left).sum(), 0);
            if let Some(d) = step {
                r[3] = u8::from(d.asked() == Some(o));
                r[4] = u8::from(if s == 0 { d.later().iter().any(|l| l.0 == o) } else { now.contains(&To::Block(o)) });
            }
        }
    }
    let g = &mut out[2 * CRE_SLOTS * PER_SLOT..];
    let through: i32 = fights
        .iter()
        .filter(|f| f.at_player)
        .filter_map(|f| {
            let a = fighter(&f.attacker)?;
            Some(if !f.blocked { a.hits() } else if f.by.is_empty() { 0 } else { a.over(f.by.iter().filter_map(fighter).map(|b| b.left).sum()) })
        })
        .sum();
    g[0] = step.map_or(0, |d| if d.is_block() { 2 } else { 1 });
    g[1] = bytes(step.map_or(0, |d| d.later().len()));
    g[2] = bytes(fights.len());
    g[3] = signed(through, 0);
    g[4] = signed(defender - through, 20);
    g[5] = u8::from(through >= defender);
    g[6] = u8::from(blocks_declared);
    g[7] = bytes(fights.iter().map(|f| f.by.len()).sum());
}

/// Factors for the bytes of `encode`.
pub fn encode_scale() -> [f32; OBS] {
    let mut s = [0.25; OBS];
    (s[OBS - 5], s[OBS - 4]) = (0.1, 0.05);
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn creature(power: i32, left: i32) -> Fighter {
        Fighter { id: ObjectId(0), power, left, mana: 0, first: false, double: false, deathtouch: false, trample: false, indestructible: false, vigilance: false, defender: false, menace: false, lifelink: false, infect: false, triggers: false, tapped: false }
    }

    #[test]
    fn fights_follow_the_combat_damage_rules() {
        let bear = creature(2, 2);
        assert_eq!(fight(&bear, &[&bear]), (true, vec![true]));
        let first = Fighter { first: true, ..bear.clone() };
        assert_eq!(fight(&first, &[&bear]), (false, vec![true]));
        assert_eq!(fight(&bear, &[&first]), (true, vec![false]));
        let touch = Fighter { deathtouch: true, ..creature(1, 1) };
        assert_eq!(fight(&creature(5, 5), &[&touch]), (true, vec![true]));
        assert_eq!(fight(&creature(4, 4), &[&bear, &bear]), (true, vec![true, true]));
        assert_eq!(fight(&creature(3, 5), &[&bear, &bear]), (false, vec![true, false]));
        let solid = Fighter { indestructible: true, ..creature(3, 3) };
        assert_eq!(fight(&creature(9, 9), &[&solid]), (false, vec![false]));
        // Double strike kills in the first step and again in the second.
        let double = Fighter { double: true, ..bear.clone() };
        assert_eq!(fight(&double, &[&bear, &bear]), (true, vec![true, true]));
        assert_eq!(fight(&double, &[&bear]), (false, vec![true]));
        // No power, no damage: neither dies.
        let wall = creature(0, 4);
        assert_eq!(fight(&bear, &[&wall]), (false, vec![false]));
    }

    #[test]
    fn blockers_go_where_they_save_the_most() {
        let t = |open, by| Threat { open, blocked: 0, by, needs: 1 };
        assert_eq!(least_through(vec![t(2, 0b1), t(5, 0b1)], 0b1), 2);
        // One blocker reaches both, the other only the small one.
        assert_eq!(least_through(vec![t(2, 0b11), t(5, 0b01)], 0b11), 0);
        assert_eq!(least_through(vec![t(3, 0b11), t(3, 0b11), t(1, 0b11)], 0b11), 1);
        assert_eq!(least_through(vec![t(4, 0)], 0b11), 4);
        assert_eq!(least_through(vec![Threat { needs: 2, ..t(4, 0b1) }], 0b1), 4);
        assert_eq!(least_through(vec![Threat { blocked: 3, ..t(5, 0b1) }], 0b1), 3);
        assert_eq!(least_through(vec![], 0b1), 0);
    }

    #[test]
    fn damage_can_go_to_any_set_of_blockers_it_kills() {
        let slots = |need: &[u32]| -> Vec<DamageSlot> { need.iter().enumerate().map(|(i, n)| DamageSlot { blocker_id: ObjectId(i as u64), lethal_minimum: *n }).collect() };
        let kills = |total, need: &[u32]| -> Vec<Vec<u32>> { other_kills(total, &slots(need)).into_iter().map(|s| s.into_iter().map(|x| x.1).collect()).collect() };
        // Enough for all, or only one blocker: nothing to choose.
        assert!(kills(5, &[2, 3]).is_empty() && kills(1, &[3]).is_empty());
        // The engine kills the first; the second is the other choice.
        assert_eq!(kills(3, &[2, 3]), vec![vec![0, 3]]);
        assert_eq!(kills(4, &[2, 3]), vec![vec![1, 3]]);
        // Two of three small ones, or the big one.
        assert_eq!(kills(4, &[2, 2, 4]), vec![vec![0, 0, 4]]);
        assert_eq!(kills(4, &[2, 2, 2]), vec![vec![2, 0, 2], vec![0, 2, 2]]);
        // Can't kill any: phase's split is as good.
        assert!(kills(1, &[2, 3]).is_empty());
        assert!(other_kills(4, &slots(&[2, 2, 2])).iter().all(|s| s.iter().map(|x| x.1).sum::<u32>() == 4));
    }

    #[test]
    fn trample_and_double_strike_count_in_the_damage() {
        let big = Fighter { trample: true, ..creature(6, 6) };
        assert_eq!((big.over(2), big.over(9), creature(6, 6).over(1)), (4, 0, 0));
        assert_eq!(Fighter { deathtouch: true, ..big }.over(4), 5);
        assert_eq!(Fighter { double: true, ..creature(3, 3) }.hits(), 6);
    }
}
