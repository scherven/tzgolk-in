//! What a seat may know at a question, and its options: plain data, with no
//! type of either rules engine.
//!
//! The encoder, the heuristic, the combat steps, the answer bytes and the
//! floor's simple rules read a [`View`] and nothing else. It is made from
//! Antikythera (`from_aky.rs`: the game) and from phase (`from_phase.rs`:
//! tests), and **both readers must give equal views for equal positions**.
//! So a field says what phase would show, not what Antikythera stores:
//!
//! - *A spell being announced* is in `stack` and its card is still in the zone
//!   it came from (hand, graveyard, exile), and counted there (inputs.md 3.1).
//! - *An activated ability being announced* is not in `stack`.
//! - *At a question raised while something resolves*, the spell or ability that
//!   resolves is not in `stack`, and the board is as it stands at the question
//!   (`Engine::shown_state`).
//! - *A legend rule or replacement* that comes up beside a resolution leaves the
//!   stack as it is: only what resolves is left out (`eng::resolving`).
//! - *A token being made* (asked about before it is on the battlefield) isn't
//!   there yet: of the command zone only emblems are in `objs`.
//! - *Phased-out permanents* count as on the battlefield.
//! - *Mulligans* are asked in turn 1.
//! - *The first-strike damage step* is `Step::CombatDamage`.
//!
//! Nothing hidden from `me` is in it, but for `opp_hand`, which only the
//! critic's inputs (`encode_hidden*`) may read.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::act::Act;
use crate::names::Name;
use crate::waiting::Waiting;

/// A card's or token's number for the whole game: Antikythera's serial
/// (patches.md 2), phase's `ObjectId` in views made from phase. It follows the
/// card through zones. Only the order of two ids and their equality mean
/// anything; the numbers of one position differ between the engines
/// ([`View::ranked`]).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub struct Id(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum Zone {
    /// Only for cards an option names (a card found by a search, a scry).
    Library,
    Hand,
    Battlefield,
    Graveyard,
    /// Cards, copies: `stack` holds the entries.
    Stack,
    Exile,
    Command,
}

/// phase's `Phase`: there is no first-strike damage step. The value is the
/// place in the one-hot at `obs[3..16]`, where place 7 (that step) stays empty.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[repr(u8)]
pub enum Step {
    Untap = 0,
    Upkeep = 1,
    Draw = 2,
    PreCombatMain = 3,
    BeginCombat = 4,
    DeclareAttackers = 5,
    DeclareBlockers = 6,
    /// Both damage steps.
    CombatDamage = 8,
    EndCombat = 9,
    PostCombatMain = 10,
    End = 11,
    Cleanup = 12,
}

impl Step {
    pub fn is_main(self) -> bool {
        matches!(self, Step::PreCombatMain | Step::PostCombatMain)
    }
}

/// Current card types after all effects.
#[derive(Clone, Copy, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
pub struct Types(pub u8);

impl Types {
    pub const LAND: u8 = 1;
    pub const CREATURE: u8 = 2;
    pub const ARTIFACT: u8 = 4;
    pub const ENCHANTMENT: u8 = 8;
    pub const PLANESWALKER: u8 = 16;
    pub const INSTANT: u8 = 32;
    pub const SORCERY: u8 = 64;
    pub const BATTLE: u8 = 128;
    const NAMES: [&'static str; 8] = ["Land", "Creature", "Artifact", "Enchantment", "Planeswalker", "Instant", "Sorcery", "Battle"];

    pub fn has(self, t: u8) -> bool {
        self.0 & t != 0
    }
}

/// The keywords any reader of a view asks for, after all effects.
#[derive(Clone, Copy, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
pub struct Keys(pub u16);

impl Keys {
    // Bits 0 to 7 in the order of the creature bytes 5 to 12.
    pub const FLYING: u16 = 1 << 0;
    pub const FIRST_STRIKE: u16 = 1 << 1;
    pub const DOUBLE_STRIKE: u16 = 1 << 2;
    pub const DEATHTOUCH: u16 = 1 << 3;
    pub const LIFELINK: u16 = 1 << 4;
    pub const VIGILANCE: u16 = 1 << 5;
    pub const TRAMPLE: u16 = 1 << 6;
    pub const REACH: u16 = 1 << 7;
    pub const INDESTRUCTIBLE: u16 = 1 << 8;
    pub const DEFENDER: u16 = 1 << 9;
    pub const MENACE: u16 = 1 << 10;
    pub const INFECT: u16 = 1 << 11;
    pub const FLASH: u16 = 1 << 12;
    const NAMES: [&'static str; 13] = [
        "Flying", "FirstStrike", "DoubleStrike", "Deathtouch", "Lifelink", "Vigilance", "Trample", "Reach", "Indestructible", "Defender", "Menace", "Infect",
        "Flash",
    ];

    pub fn has(self, k: u16) -> bool {
        self.0 & k != 0
    }
}

fn bit_names(bits: u32, names: &[&str]) -> String {
    let set: Vec<&str> = names.iter().enumerate().filter(|(k, _)| bits >> k & 1 == 1).map(|(_, n)| *n).collect();
    format!("[{}]", set.join(" "))
}

impl std::fmt::Debug for Types {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&bit_names(self.0.into(), &Types::NAMES))
    }
}

impl std::fmt::Debug for Keys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&bit_names(self.0.into(), &Keys::NAMES))
    }
}

/// A card, token or copy the seat can see (or an option names).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Obj {
    pub id: Id,
    /// The name phase shows `me` (`names.rs`): the current one, after copies and
    /// renamings; "Hidden Card" for a card `me` may not look at.
    pub name: Name,
    pub zone: Zone,
    /// Absolute seats.
    pub owner: u8,
    /// Off the battlefield the owner, but on the stack the caster.
    pub controller: u8,
    pub types: Types,
    pub keys: Keys,
    /// Bit k: untapped it gives the k-th basic colour in the side bytes 12 to
    /// 16: it has the k-th basic land's name or type (a gain land has none).
    pub basics: u8,
    /// It has the subtype Aura.
    pub aura: bool,
    /// Current power and toughness, not reduced by damage and not held above 0;
    /// both 0 without printed ones. An uncrewed Vehicle keeps its printed numbers.
    pub power: i32,
    pub toughness: i32,
    /// Damage marked.
    pub damage: u32,
    /// Of a planeswalker on the battlefield, else 0.
    pub loyalty: u32,
    /// Counters of all kinds together, loyalty included.
    pub counters: u32,
    /// Auras and Equipment on it.
    pub attachments: u32,
    /// X counts 0; 0 for a back face, a token without a cost and a copy without one (inputs.md 2.3).
    pub mana_value: u32,
    pub tapped: bool,
    /// phase's flag: on the battlefield and not controlled by the same player
    /// since that player's turn began. Set for any permanent, haste or not.
    pub sick: bool,
    /// A token, or a copy of a spell.
    pub token: bool,
    pub face_down: bool,

    // What the floor's simple rules ask (floor.md 4.7, 6.2, 8.9). The engines
    // hold rules texts differently, so these may differ for a card: each such card
    // is listed with its reason in `tests/reader.rs`.
    /// It has an ability that triggers on attacking or on dealing damage
    /// (`Fighter::triggers`).
    pub fight_trigger: bool,
    /// An effect keeps it from attacking at all (CR 508.1c), whatever else does:
    /// not tapped, sick, defender. phase's `creature_cant_attack`.
    pub pinned: bool,
    /// On the battlefield: it has an ability of its own to activate that is not a
    /// source of mana (loyalty abilities count; `AbilityInfo::activates`).
    pub activates: bool,
    /// On the battlefield: it has a rule of its own that combat arithmetic
    /// doesn't read: a static ability, or (unless it is a land) a triggered or
    /// replacement ability.
    pub rule: bool,
    /// In a graveyard or exile: something can be done with it from there: an
    /// ability used from another zone, flashback and the like.
    pub usable_there: bool,
    /// In exile: some effect lets a player cast or play it.
    pub permitted: bool,
}

impl Obj {
    pub fn is(&self, t: u8) -> bool {
        self.types.has(t)
    }

    pub fn is_creature(&self) -> bool {
        self.is(Types::CREATURE)
    }

    pub fn is_land(&self) -> bool {
        self.is(Types::LAND)
    }

    pub fn on_battlefield(&self) -> bool {
        self.zone == Zone::Battlefield
    }

    /// Castable at instant speed: an instant, or flash.
    pub fn is_quick(&self) -> bool {
        self.is(Types::INSTANT) || self.keys.has(Keys::FLASH)
    }

    /// Food, Clue, Treasure: made to be used up (`floor::trinket`).
    pub fn is_trinket(&self) -> bool {
        self.token && self.is(Types::ARTIFACT) && !self.is_creature()
    }
}

/// An object with nothing special about it, for tests and struct updates.
impl Obj {
    pub fn plain(id: Id, name: Name, zone: Zone, owner: u8) -> Obj {
        Obj {
            id, name, zone, owner, controller: owner, types: Types(0), keys: Keys(0), basics: name.basic, aura: false, power: 0, toughness: 0, damage: 0, loyalty: 0,
            counters: 0, attachments: 0, mana_value: 0, tapped: false, sick: false, token: false, face_down: false, fight_trigger: false, pinned: false,
            activates: false, rule: false, usable_there: false, permitted: false,
        }
    }
}

/// Something on the stack.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub controller: u8,
    /// The spell itself, or the ability's source; None once that has ceased to
    /// exist (a dead token). A source that changed zones is followed. None as well
    /// if it went where a view doesn't show it (a library, the opponent's hand):
    /// then `name` still says what the seat's view of phase calls it.
    pub source: Option<Id>,
    /// Its current name, where it is now.
    pub name: Option<Name>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Player {
    pub life: i32,
    pub poison: u32,
    /// Zone sizes; hand and graveyard with a card being announced (see above).
    pub library: u32,
    pub hand: u32,
    pub graveyard: u32,
}

/// An attacker as declared. Creatures that left are out; an attacker stays
/// `blocked` once it was.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attacker {
    pub id: Id,
    /// The planeswalker or battle attacked; None: the player. The one id that may be of no card
    /// in `objs`: of a token that has left while it was attacked.
    pub at: Option<Id>,
    pub blocked: bool,
    /// Ascending.
    pub blockers: Vec<Id>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Combat {
    /// Ascending by id.
    pub attackers: Vec<Attacker>,
    /// Every creature that is blocking, ascending: also one whose attacker has
    /// left the combat (phase's `blocker_to_attacker`).
    pub blockers: Vec<Id>,
    /// The blockers of this combat have been declared, even if there were none; false once
    /// no attacker is left (phase asks for no blocks then, and nothing reads it).
    pub blocks_declared: bool,
}

/// The attack or block to declare now: what the engine allows, one creature by
/// itself. Taxes, "at most" and "must" rules are settled when the finished
/// declaration is handed in (`steps::finish`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Declare {
    pub blocking: bool,
    /// My creatures that may attack or block and what each may do: attack the
    /// player (None) or a planeswalker or battle; block an attacker (Some).
    /// In the order of [`View::creatures`]; the player first, then ids
    /// ascending; attackers in the order of [`View::creatures`].
    pub asks: Vec<(Id, Vec<Option<Id>>)>,
    /// Per creature of mine (of theirs), in the order of [`View::creatures`]:
    /// which of the other side's first 128 could block it by the rules of the
    /// pair and the blocker's own (`can_block_pair`: tapped or not). When
    /// blocking, `stops_mine` is all 0 and `stops_theirs` is read off `asks`.
    #[serde(with = "bits")]
    pub stops_mine: Vec<u128>,
    #[serde(with = "bits")]
    pub stops_theirs: Vec<u128>,
    /// Attackers that take more than one blocker, and how many. When attacking:
    /// 2 for every creature with menace on either side and nothing else (as phase).
    /// By id.
    pub needs: Vec<(Id, u32)>,
}

/// Masks as lists of the places set: JSON numbers end at 64 bits.
mod bits {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(masks: &[u128], s: S) -> Result<S::Ok, S::Error> {
        masks.iter().map(|m| (0..128).filter(|b| m >> b & 1 == 1).collect::<Vec<u8>>()).collect::<Vec<_>>().serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u128>, D::Error> {
        let lists = Vec::<Vec<u8>>::deserialize(d)?;
        if lists.iter().flatten().any(|b| *b > 127) {
            return Err(serde::de::Error::custom("a mask has 128 places"));
        }
        Ok(lists.iter().map(|l| l.iter().fold(0, |m, b| m | 1 << b)).collect())
    }
}

/// The damage of an attacker (or a blocker of several) to be split.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Split {
    pub source: Id,
    /// What it deals in this step.
    pub power: u32,
    /// The creatures it can be split among, ascending by id, and what is lethal
    /// for each (damage already marked and deathtouch counted).
    pub slots: Vec<(Id, u32)>,
}

/// The question and what is particular to it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ask {
    pub waiting: Waiting,
    /// TargetSelection only: the last target chosen before for the same spell or
    /// activated ability that is a creature (wherever it is).
    pub before: Option<Id>,
    /// Mulligans `me` has taken so far (mulligan questions only, else 0).
    pub mulligans: u32,
    /// AssignCombatDamage and AssignBlockerDamage only.
    pub split: Option<Split>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct View {
    /// The seat that decides; seats are absolute (0, 1) everywhere.
    pub me: u8,
    pub turn: u32,
    pub active: u8,
    pub step: Step,
    pub players: [Player; 2],
    /// Everything `me` can see outside libraries, ascending by id, emblems too
    /// (zone `Command`), and what options name besides (library cards, revealed ones). The opponent's hand
    /// is not here unless revealed by the question.
    pub objs: Vec<Obj>,
    /// Each seat's creatures as places in `objs`, in the one order that the inputs
    /// and the combat steps use ([`creature_order`], which both readers call once).
    pub order: [Vec<u16>; 2],
    /// Bottom first.
    pub stack: Vec<Entry>,
    /// Set from the beginning of combat to its end.
    pub combat: Option<Combat>,
    pub ask: Ask,
    /// The options in phase's order; empty at an attack or block (`declare`).
    /// Every option is legal and none is missing (ENGINE_SWITCH.md), but for
    /// what `Layer` cuts and counts (creature types).
    pub options: Vec<Act>,
    pub declare: Option<Declare>,
    /// `me`'s deck, each name once with its count, sorted by text. Names as in
    /// the deck list ("A // B").
    pub deck: Arc<Vec<(Name, u32)>>,
    /// The opponent's true hand, sorted by text. For `encode_hidden*` only.
    pub opp_hand: Vec<Name>,
}

/// Each seat's creatures on the battlefield as places in `objs`: power, then
/// toughness (both without damage), strongest first, then the lower id
/// (`mtg_ai::combat::creatures`).
pub fn creature_order(objs: &[Obj]) -> [Vec<u16>; 2] {
    [0, 1].map(|seat| {
        let mut list: Vec<u16> = objs.iter().enumerate().filter(|(_, o)| o.controller == seat && o.on_battlefield() && o.is_creature()).map(|(i, _)| i as u16).collect();
        list.sort_by_key(|&i| {
            let o = &objs[i as usize];
            (std::cmp::Reverse(o.power), std::cmp::Reverse(o.toughness), o.id)
        });
        list
    })
}

impl View {
    pub fn opp(&self) -> u8 {
        1 - self.me
    }

    pub fn obj(&self, id: Id) -> Option<&Obj> {
        self.objs.binary_search_by_key(&id, |o| o.id).ok().map(|i| &self.objs[i])
    }

    pub fn my_turn(&self) -> bool {
        self.active == self.me
    }

    pub fn permanents(&self, seat: u8) -> impl Iterator<Item = &Obj> {
        self.objs.iter().filter(move |o| o.on_battlefield() && o.controller == seat)
    }

    pub fn lands_in_hand(&self) -> usize {
        self.objs.iter().filter(|o| o.zone == Zone::Hand && o.owner == self.me && o.is_land()).count()
    }

    /// A side's creatures, in the order of [`View::order`].
    pub fn creatures(&self, seat: u8) -> impl ExactSizeIterator<Item = &Obj> + Clone {
        self.order[seat as usize].iter().map(|&i| &self.objs[i as usize])
    }

    /// What is wrong with the view itself: orders, places, ids without a card.
    /// Both readers' tests want none for every view; nothing in a game calls it.
    pub fn faults(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.objs.windows(2).all(|w| w[0].id < w[1].id) {
            out.push("objs aren't ascending by id".to_string());
        }
        if self.order != creature_order(&self.objs) {
            out.push("order isn't creature_order(objs)".to_string());
        }
        if !self.deck.windows(2).all(|w| w[0].0.text < w[1].0.text) {
            out.push("deck isn't sorted by text".to_string());
        }
        if !self.opp_hand.windows(2).all(|w| w[0].text <= w[1].text) {
            out.push("opp_hand isn't sorted by text".to_string());
        }
        if let Some(c) = &self.combat {
            let up = |l: &[Id]| l.windows(2).all(|w| w[0] < w[1]);
            if !up(&c.attackers.iter().map(|a| a.id).collect::<Vec<_>>()) || !up(&c.blockers) || !c.attackers.iter().all(|a| up(&a.blockers)) {
                out.push("combat isn't ascending by id".to_string());
            }
        }
        if let Some(d) = &self.declare {
            let mine: Vec<Id> = self.creatures(self.me).map(|o| o.id).collect();
            let place = |id: &Id| mine.iter().position(|m| m == id);
            if !d.asks.windows(2).all(|w| place(&w[0].0) < place(&w[1].0)) || !d.asks.iter().all(|a| place(&a.0).is_some()) {
                out.push("declare.asks isn't in the order of my creatures".to_string());
            }
            if (d.stops_mine.len(), d.stops_theirs.len()) != (self.order[self.me as usize].len(), self.order[self.opp() as usize].len()) {
                out.push("declare.stops_* hasn't one mask per creature".to_string());
            }
            if !self.options.is_empty() {
                out.push("options at an attack or block".to_string());
            }
        }
        let mut lost = std::collections::BTreeSet::new();
        let mut v = self.clone();
        v.combat.iter_mut().flat_map(|c| &mut c.attackers).for_each(|a| a.at = None);
        v.each_id(&mut |id| {
            if self.obj(*id).is_none() {
                lost.insert(*id);
            }
        });
        if !lost.is_empty() {
            out.push(format!("ids without a card: {lost:?}"));
        }
        out
    }

    pub fn attackers(&self) -> &[Attacker] {
        self.combat.as_ref().map_or(&[], |c| &c.attackers)
    }

    /// The same view with every id replaced by its rank among the ids in use,
    /// so that views of one position from both engines can be compared.
    pub fn ranked(&self) -> View {
        let ids: Vec<Id> = self.objs.iter().map(|o| o.id).collect();
        let mut v = self.clone();
        v.each_id(&mut |id| {
            // An id no object has is kept recognisable, and equal in no other view.
            *id = ids.binary_search(id).map_or(Id(u32::MAX - id.0), |i| Id(i as u32));
        });
        // But for a token that was attacked and has left: each engine gave it its own number.
        for at in v.combat.iter_mut().flat_map(|c| &mut c.attackers).filter_map(|a| a.at.as_mut()) {
            if at.0 as usize >= ids.len() {
                *at = Id(u32::MAX);
            }
        }
        v
    }

    /// Every id in the view, by hand: a new field with an id goes here.
    pub(crate) fn each_id(&mut self, f: &mut dyn FnMut(&mut Id)) {
        self.objs.iter_mut().for_each(|o| f(&mut o.id));
        self.stack.iter_mut().filter_map(|e| e.source.as_mut()).for_each(&mut *f);
        for a in self.combat.iter_mut().flat_map(|c| &mut c.attackers) {
            f(&mut a.id);
            a.at.iter_mut().chain(&mut a.blockers).for_each(&mut *f);
        }
        self.combat.iter_mut().flat_map(|c| &mut c.blockers).for_each(&mut *f);
        self.ask.before.iter_mut().for_each(&mut *f);
        if let Some(s) = &mut self.ask.split {
            f(&mut s.source);
            s.slots.iter_mut().for_each(|x| f(&mut x.0));
        }
        if let Some(d) = &mut self.declare {
            for (id, to) in &mut d.asks {
                f(id);
                to.iter_mut().flatten().for_each(&mut *f);
            }
            d.needs.iter_mut().for_each(|x| f(&mut x.0));
        }
        self.options.iter_mut().for_each(|a| a.each_id(f));
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::names::tests::plain;

    /// Seat 0 to act on an empty board.
    pub(crate) fn empty() -> View {
        View {
            me: 0, turn: 1, active: 0, step: Step::PreCombatMain, players: [Player::default(); 2], objs: vec![], order: Default::default(), stack: vec![], combat: None,
            ask: Ask { waiting: Waiting::Priority, before: None, mulligans: 0, split: None }, options: vec![], declare: None, deck: Default::default(), opp_hand: vec![],
        }
    }

    #[test]
    fn creatures_stand_strongest_first_then_by_number() {
        let mut v = empty();
        let bear = |id, seat, power, toughness| Obj { types: Types(Types::CREATURE), power, toughness, ..Obj::plain(Id(id), plain("Bear"), Zone::Battlefield, seat) };
        v.objs = vec![bear(1, 0, 2, 2), bear(2, 1, 9, 9), bear(3, 0, 2, 3), bear(4, 0, 2, 2), bear(5, 0, -1, 5), bear(6, 0, 3, 1)];
        v.objs[3].zone = Zone::Graveyard;
        assert_eq!(v.faults(), ["order isn't creature_order(objs)"]);
        v.order = creature_order(&v.objs);
        assert_eq!(v.creatures(0).map(|o| o.id.0).collect::<Vec<_>>(), [6, 3, 1, 5]);
        assert_eq!(v.creatures(1).len(), 1);
        v.options = vec![Act::Cast(Id(9))];
        assert_eq!(v.faults(), ["ids without a card: {Id(9)}"]);
    }

    /// A token of a planeswalker that was attacked is gone altogether: no fault, and as good
    /// as any other number of such a token.
    #[test]
    fn an_attacked_token_that_left_has_no_card() {
        let fight = |at| {
            let mut v = empty();
            v.objs = vec![Obj { types: Types(Types::CREATURE), ..Obj::plain(Id(4), plain("Bear"), Zone::Battlefield, 0) }];
            v.order = creature_order(&v.objs);
            v.combat = Some(Combat { attackers: vec![Attacker { id: Id(4), at, blocked: false, blockers: vec![] }], ..Combat::default() });
            v
        };
        let gone = fight(Some(Id(110)));
        assert_eq!(gone.faults(), Vec::<String>::new());
        assert_eq!(gone.ranked(), fight(Some(Id(200))).ranked());
        assert_ne!(gone.ranked(), fight(None).ranked());
        assert_ne!(gone.ranked(), fight(Some(Id(4))).ranked());
        let mut v = gone;
        v.combat.as_mut().expect("a fight").blockers.push(Id(110));
        assert_eq!(v.faults(), ["ids without a card: {Id(110)}"]);
    }

    fn declare(n: usize) -> Declare {
        Declare { blocking: false, asks: vec![(Id(1), vec![None])], stops_mine: vec![1 << 100 | 1, 0], stops_theirs: vec![u128::MAX; n], needs: vec![] }
    }

    #[test]
    fn masks_of_more_than_64_creatures_are_json() {
        let d = declare(70);
        let v = serde_json::to_value(&d).expect("JSON");
        assert_eq!(v["stops_mine"], serde_json::json!([[0, 100], []]));
        assert_eq!(serde_json::from_value::<Declare>(v).expect("a Declare"), d);
        assert!(serde_json::from_str::<Declare>(r#"{"blocking":false,"asks":[],"stops_mine":[[128]],"stops_theirs":[],"needs":[]}"#).is_err());
    }
}
