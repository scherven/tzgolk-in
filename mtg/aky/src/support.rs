//! What tests need: one description of a position, set up in both engines, with a
//! few moves in words; the whole of a decision's inputs, to compare; and the golden
//! file of the encoder.
//!
//! ## Positions
//!
//! A [`Position`] is played up to the question it is about in both engines, by the
//! same moves in words. Then the reader test does this:
//!
//! 1. Both are set up, before any move ([`Position::phase_start`],
//!    [`Position::engine`]). Both engines number the cards in an order of their own,
//!    and ties are broken by number everywhere, so the cards are paired by owner,
//!    zone, name, tapped or not, and place ([`pair`]), and our layer counts by phase's
//!    numbers from then on ([`crate::layer::Numbers`]).
//! 2. The moves are played in both.
//! 3. The view from phase is brought to what ours should be by
//!    [`crate::differences::agreed`], which applies the deliberate differences and
//!    nothing else and says which it used; the position names those it expects.
//! 4. The two must be equal field by field ([`diff`]).
//!
//! What this can't show: lands are tapped by the engine itself, in the order of its
//! own numbers where phase's rule leaves a tie (test decks of one basic have no tie
//! that shows).
//!
//! ## Data
//!
//! Tests that play phase games need the card data and decks (MTG_* variables as
//! `mtg-play`, see the README). They are `#[ignore]`d and run by name.

use std::collections::BTreeMap;
use std::sync::Arc;

use antikythera_core::card::{CardPool, CounterKind};
use antikythera_core::engine::{Engine, GameConfig, PlayerSetup, Setup, SetupPermanent};
use antikythera_core::ids::PlayerId;
use engine::types::game_state::GameState;
use mtg_ai::encoder::Encoder;
use mtg_ai::floor::Why;
use mtg_ai::play::{D_ACT, D_HIDDEN, D_OBS};
use mtg_room::puzzle::Side;
use serde::{Deserialize, Serialize};

use crate::act::{Act, Tgt};
use crate::differences::Difference;
use crate::encode::Decision;
use crate::layer::{Layer, Numbers, Status};
use crate::view::{Id, Step, View};
use crate::waiting::Waiting;
use crate::{eng, steps};

mod there;

/// A position and how to come to the question from it. JSON as in puzzles, so
/// `tests/positions.json` can be read and extended by hand.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Position {
    pub name: String,
    /// The question it leads to, by the engine's name (`DecisionKind`) and by
    /// phase's. The first is tested on the engine alone (`tests/positions.rs`), the
    /// second by the reader's test. A layer test may leave them out.
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub asks: Option<Waiting>,
    /// Seat 0's cards and seat 1's, as in a puzzle: life, hand, battlefield
    /// (tapped or not), graveyard, library (bottom first; 20 basics if not given).
    #[serde(default)]
    pub sides: [Side; 2],
    /// What a puzzle's side can't say.
    #[serde(default)]
    pub more: [More; 2],
    /// Instead of `sides`: a real game from its start, each deck 40 copies of this
    /// card, so that no shuffle shows. Seat 1 begins if `theirs`. For mulligans.
    #[serde(default)]
    pub opening: Option<[String; 2]>,
    #[serde(default = "five")]
    pub turn: u32,
    /// Seat 1 is active.
    #[serde(default)]
    pub theirs: bool,
    /// What each seat does from the first main phase on; when the list is done, the
    /// open question is the position. See [`Do`].
    #[serde(default)]
    pub moves: Vec<Do>,
    /// The moves on phase, where it asks for the same in another order (targets
    /// before kicker, X and extra costs) or asks less or more on the way.
    #[serde(default)]
    pub there: Option<Vec<Do>>,
    /// The deliberate differences that show at this question: exactly these.
    #[serde(default)]
    pub differs: Vec<Difference>,
    /// phase has no such question, for this reason: only our side is tested.
    #[serde(default)]
    pub only_here: Option<String>,
}

/// More of a side.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct More {
    /// Face up, nobody may play it.
    pub exile: Vec<String>,
    /// Counters on the first permanent of the side with this name: "+1/+1", "-1/-1",
    /// "loyalty", "stun".
    pub counters: Vec<(String, String, u32)>,
    /// (Aura or Equipment of this side, what it is on, whosever that is).
    pub attached: Vec<(String, String)>,
}

fn five() -> u32 {
    5
}

/// One move in words. A move that doesn't fit the open question is an error in the
/// test, with the question and its options in the message. Questions with one
/// option answer themselves, in both engines.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Do {
    /// Both players pass priority, and attack and block with nothing, until the
    /// turn is at this step ("Upkeep", "BeginCombat", ... as `view::Step`) and a
    /// question is open, however many turns that takes; nothing if it is so already.
    PassTo(String),
    /// Both pass priority while something is on the stack, until it is empty or
    /// anything else is asked. Whoever has nothing to do isn't asked at all, so this
    /// is safer than counting passes.
    Resolve,
    /// Once, by whoever is asked.
    Pass,
    Keep,
    Mulligan,
    /// Play a land, cast a card, use an ability of the card with this name (the
    /// n-th of its abilities offered, from 0: `ActivateNth`).
    Play(String),
    Cast(String),
    Activate(String),
    ActivateNth(String, usize),
    /// The target with this name; "me" (seat 0) and "opp" for players, "none".
    Target(String),
    /// Attack the player with these; or what each attacks ("player" or a name).
    Attack(Vec<String>),
    AttackAt(Vec<(String, String)>),
    /// Blocks: (blocker, attacker).
    Block(Vec<(String, String)>),
    /// Pick this card (discard, sacrifice, find, take, put on the bottom, keep as the
    /// legend, copy); of a scry or surveil: keep only this one on top. "none": no card.
    Select(String),
    /// Yes or no: may, pay, kick, top, cast for free.
    Yes,
    No,
    /// Mode, X, cost, way to cast, trigger or replacement number n, from 0.
    Number(u32),
    /// A colour or creature type.
    Named(String),
    /// Damage: how much to which creature, the rest to the player.
    Split(Vec<(String, u32)>),
}

impl Do {
    /// Whether this option is the move. `name`: a card's name by its id. The same
    /// for both engines, whose options are `Act`s in tests.
    pub fn fits(&self, act: &Act, name: &dyn Fn(Id) -> String) -> bool {
        let is = |id: &Id, n: &str| name(*id) == n;
        match (self, act) {
            (Do::Pass, Act::Pass) | (Do::Keep, Act::Mulligan { again: false }) | (Do::Mulligan, Act::Mulligan { again: true }) => true,
            (Do::Play(n), Act::PlayLand(id)) | (Do::Cast(n), Act::Cast(id)) => is(id, n),
            (Do::Activate(n) | Do::ActivateNth(n, _), Act::Activate { source: id, .. }) => is(id, n),
            (Do::Activate(n), Act::Crew { of, with: None } | Act::Saddle { of, with: None } | Act::Station { of, with: None }) => is(of, n),
            (Do::Target(n), Act::Target(t)) => match t {
                None => n == "none",
                Some(Tgt::Player(p)) => n == ["me", "opp"][*p as usize],
                Some(Tgt::Card(id)) => is(id, n),
            },
            (Do::Select(n), Act::Select(c)) => match c.as_slice() {
                [] => n == "none",
                [id] => is(id, n),
                _ => false,
            },
            (Do::Select(n), Act::Legend(id)) => is(id, n),
            (Do::Select(n), Act::Crew { with: Some(id), .. } | Act::Saddle { with: Some(id), .. } | Act::Station { with: Some(id), .. }) => is(id, n),
            (Do::Select(n), Act::FreeCast(c)) => c.as_ref().map_or(n == "none", |id| is(id, n)),
            (Do::Yes, Act::Optional(b) | Act::PayUnless(b) | Act::TopOrBottom(b) | Act::AlternativeCast(b)) => *b,
            (Do::No, Act::Optional(b) | Act::PayUnless(b) | Act::TopOrBottom(b) | Act::AlternativeCast(b)) => !*b,
            (Do::Yes, Act::OptionalCost(k)) => *k == 0,
            (Do::No, Act::OptionalCost(k)) => *k == 1,
            (Do::Number(n), Act::X(k) | Act::OptionalCost(k) | Act::CastVariant(k) | Act::Replacement(k) | Act::Branch(k)) => k == n,
            (Do::Number(n), Act::UnlessBranch(b)) => *b == Some(*n),
            (Do::No, Act::UnlessBranch(b)) => b.is_none(),
            (Do::Number(n), Act::Modes(m)) => m.as_slice() == [*n],
            (Do::Number(n), Act::OrderTriggers(o)) => o.first() == Some(n),
            (Do::Named(t), Act::Named(u)) => t == u.0,
            (Do::Split(want), Act::Damage { to, .. } | Act::BlockerDamage(to)) => {
                let to: Vec<_> = to.iter().filter(|x| x.1 > 0).collect();
                to.len() == want.len() && want.iter().all(|(n, k)| to.iter().any(|(id, j)| j == k && is(id, n)))
            }
            _ => false,
        }
    }
}

/// How many steps a position may take.
const MOST: u32 = 5_000;

impl Position {
    /// For tests in code: turn 5, seat 0 active, nothing special.
    pub fn new(me: Side, opp: Side, moves: Vec<Do>) -> Position {
        Position {
            name: "test".into(), kind: String::new(), asks: None, sides: [me, opp], more: Default::default(), opening: None, turn: 5, theirs: false, moves, there: None,
            differs: Vec::new(), only_here: None,
        }
    }

    /// A seat's deck, as names and as views hold it.
    pub fn names(&self, seat: u8) -> Vec<String> {
        match &self.opening {
            Some(decks) => vec![decks[seat as usize].clone(); 40],
            None => {
                let more = &self.more[seat as usize];
                mtg_room::puzzle::deck(&self.sides[seat as usize]).into_iter().chain(more.exile.iter().cloned()).collect()
            }
        }
    }

    pub fn deck(&self, seat: u8) -> Arc<Vec<(crate::names::Name, u32)>> {
        crate::from_aky::deck(&self.names(seat))
    }

    /// phase's state before the first move (unfiltered): `mtg_room::puzzle::build` (a
    /// real game, the cards moved into place) with `more` and the library in the order
    /// of the position, or for `opening` a game just started, at its first mulligan.
    pub fn phase_start(&self) -> Result<GameState, String> {
        there::start(self)
    }

    /// One move there: the candidate (`from_phase::act`) that [`Do::fits`], as in
    /// [`play`]; decisions with one option answered on the way.
    pub fn phase_play(state: &mut GameState, m: &Do) -> Result<(), String> {
        there::play(state, m)
    }

    /// phase's options at the open question, in its own words.
    pub fn phase_options(state: &GameState) -> Result<Vec<String>, String> {
        Ok(there::settle(&mut state.clone())?.unwrap_or_default().iter().map(|a| format!("{a:?}")).collect())
    }

    /// On to the next question there.
    pub fn phase_settle(state: &mut GameState) -> Result<(), String> {
        there::settle(state).map(|_| ())
    }

    /// phase's state at the question, and before the moves.
    pub fn to_phase(&self) -> Result<(GameState, GameState), String> {
        let start = self.phase_start()?;
        let mut s = start.clone();
        for (k, m) in self.there.as_ref().unwrap_or(&self.moves).iter().enumerate() {
            Position::phase_play(&mut s, m).map_err(|e| format!("phase, move {k} {m:?}: {e}"))?;
        }
        there::settle(&mut s).map_err(|e| format!("phase, at the end: {e}"))?;
        Ok((s, start))
    }

    /// Our engine before the first move.
    pub fn engine(&self, pool: &Arc<CardPool>) -> Result<Engine, String> {
        let card = |n: &String| pool.lookup(n).ok_or_else(|| format!("no card {n}"));
        let cards = |l: &[String]| l.iter().map(card).collect::<Result<Vec<_>, _>>();
        let first = PlayerId(self.theirs.into());
        if let Some(decks) = &self.opening {
            let decks = decks.iter().map(|n| Ok(vec![card(n)?; 40])).collect::<Result<_, String>>()?;
            let config = GameConfig { decks, starting_life: 20, seed: 1, logging: false, sideboards: Vec::new() };
            return Ok(eng::start(pool.clone(), &config, first));
        }
        let mut players = Vec::new();
        for (side, more) in self.sides.iter().zip(&self.more) {
            let mut battlefield = Vec::new();
            for c in &side.battlefield {
                battlefield.push(SetupPermanent { tapped: c.tapped(), ..SetupPermanent::new(card(&c.name().to_string())?) });
            }
            let on = |n: &String| side.battlefield.iter().position(|c| c.name() == n).ok_or_else(|| format!("no {n} on that side"));
            for (n, kind, k) in &more.counters {
                let kind = match kind.as_str() {
                    "+1/+1" => CounterKind::PlusOnePlusOne,
                    "-1/-1" => CounterKind::MinusOneMinusOne,
                    "loyalty" => CounterKind::Loyalty,
                    "stun" => CounterKind::Stun,
                    _ => return Err(format!("no counter {kind}")),
                };
                battlefield[on(n)?].counters.push((kind, *k));
            }
            for (n, to) in &more.attached {
                battlefield[on(n)?].attached_to = Some(to.clone());
            }
            players.push(PlayerSetup {
                life: side.life.unwrap_or(20),
                hand: cards(&side.hand)?,
                library: cards(&library(side))?,
                graveyard: cards(&side.graveyard)?,
                exile: cards(&more.exile)?,
                battlefield,
                ..PlayerSetup::default()
            });
        }
        let step = antikythera_core::turn::Step::PrecombatMain;
        let setup = Setup { players, turn_number: self.turn, active_player: first, step, seed: 1, logging: false, opening_hand: false };
        Ok(eng::start_from(pool.clone(), &setup))
    }

    /// Ours at the same question, settled. `there`: phase's state before the moves,
    /// by whose numbers our cards then go.
    pub fn to_aky(&self, there: Option<&GameState>) -> Result<Layer, String> {
        let mut layer = Layer::new(self.engine(&crate::cards::cards().pool)?);
        if let Some(there) = there {
            let numbers = pair(&placed(&layer.engine), &placed_there(there))?;
            layer.number(Numbers::new(numbers)?);
        }
        for (k, m) in self.moves.iter().enumerate() {
            play(&mut layer, m).map_err(|e| format!("move {k} {m:?}: {e}"))?;
        }
        match layer.settle(MOST) {
            Status::Ask(_) => Ok(layer),
            end => Err(format!("no question at the end: {end:?}")),
        }
    }
}

/// A side's library, bottom first.
fn library(side: &Side) -> Vec<String> {
    let n = side.hand.len() + side.battlefield.len() + side.graveyard.len();
    mtg_room::puzzle::deck(side).split_off(n)
}

/// A card of a position before the first move, by its printed name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub owner: u8,
    pub zone: crate::view::Zone,
    pub name: String,
    pub tapped: bool,
    /// The engine's number for it.
    pub id: u32,
}

/// The cards of our engine zone by zone, each zone in its own order, libraries
/// from the top.
pub fn placed(engine: &Engine) -> Vec<Placed> {
    use crate::view::Zone as Z;
    let s = engine.state();
    let mut out = Vec::new();
    for (owner, p) in s.players.iter().enumerate() {
        let field: Vec<_> = s.battlefield.iter().copied().filter(|&id| usize::from(s.objects[id].owner.0) == owner).collect();
        let library = p.library.iter().rev().copied().collect::<Vec<_>>();
        for (zone, ids) in [(Z::Hand, &p.hand), (Z::Battlefield, &field), (Z::Graveyard, &p.graveyard), (Z::Exile, &p.exile), (Z::Library, &library)] {
            out.extend(ids.iter().map(|&id| Placed { owner: owner as u8, zone, name: s.pool.get(s.objects[id].card).name.clone(), tapped: s.objects[id].tapped, id: s.objects[id].serial }));
        }
    }
    out
}

/// The same of phase's.
pub fn placed_there(state: &GameState) -> Vec<Placed> {
    use crate::view::Zone as Z;
    let mut out = Vec::new();
    for p in &state.players {
        let owned = |ids: Vec<engine::types::identifiers::ObjectId>| ids.into_iter().filter(|id| state.objects[id].owner == p.id).collect::<Vec<_>>();
        let zones = [
            (Z::Hand, owned(p.hand.iter().copied().collect())), (Z::Battlefield, owned(state.battlefield.iter().copied().collect())),
            (Z::Graveyard, owned(p.graveyard.iter().copied().collect())), (Z::Exile, owned(state.exile.iter().copied().collect())),
            (Z::Library, owned(p.library.iter().copied().collect())),
        ];
        for (zone, ids) in zones {
            out.extend(ids.iter().map(|id| {
                let o = &state.objects[id];
                Placed { owner: p.id.0, zone, name: o.base_name.clone(), tapped: o.tapped, id: u32::try_from(o.id.0).expect("a small id") }
            }));
        }
    }
    out
}

/// Pairs the numbers of two set-ups of one position: cards of the same owner, zone,
/// name and tapped or not go by their place. `Err`: they aren't the same cards, or
/// a library lies in another order.
pub fn pair(ours: &[Placed], theirs: &[Placed]) -> Result<Vec<(u32, u32)>, String> {
    let by = |cards: &[Placed]| {
        let mut groups: BTreeMap<(u8, crate::view::Zone, String, bool), Vec<u32>> = BTreeMap::new();
        for c in cards {
            groups.entry((c.owner, c.zone, c.name.clone(), c.tapped)).or_default().push(c.id);
        }
        groups
    };
    let library = |cards: &[Placed]| cards.iter().filter(|c| c.zone == crate::view::Zone::Library).map(|c| (c.owner, c.name.clone())).collect::<Vec<_>>();
    if library(ours) != library(theirs) {
        return Err("the libraries lie in another order".into());
    }
    let (a, b) = (by(ours), by(theirs));
    let sizes = |g: &BTreeMap<_, Vec<u32>>| g.iter().map(|(k, v)| (Clone::clone(k), v.len())).collect::<Vec<(_, usize)>>();
    let (x, y) = (sizes(&a), sizes(&b));
    if let Some(k) = x.iter().find(|k| !y.contains(k)).or_else(|| y.iter().find(|k| !x.contains(k))) {
        return Err(format!("not the same cards: {k:?}"));
    }
    Ok(a.into_values().flatten().zip(b.into_values().flatten()).collect())
}

/// One move on our layer.
pub fn play(l: &mut Layer, m: &Do) -> Result<(), String> {
    loop {
        let Status::Ask(_) = l.settle(MOST) else { return Err("the game is over".into()) };
        let w = l.waiting();
        let declares = matches!(w, Waiting::DeclareAttackers | Waiting::DeclareBlockers);
        if let Do::PassTo(step) = m {
            let step: Step = serde_json::from_value(step.as_str().into()).map_err(|e| e.to_string())?;
            if crate::from_aky::step(eng::shown(&l.engine).step) == step {
                return Ok(());
            }
            if declares {
                l.declare_nothing()?;
                continue;
            }
        }
        if *m == Do::Resolve && (w != Waiting::Priority || eng::shown(&l.engine).stack.is_empty()) {
            return Ok(());
        }
        let find = |name: &str, seat: u8| -> Result<Id, String> {
            let s = eng::shown(&l.engine);
            let c = s.battlefield.iter().find(|&&id| s.objects[id].controller.0 == seat && s.name_of(id) == name);
            c.and_then(|&id| l.id(s, id)).ok_or_else(|| format!("seat {seat} has no {name}"))
        };
        let active = eng::shown(&l.engine).active_player.0;
        let at_player = |names: &[String]| names.iter().map(|n| (n.clone(), "player".to_string())).collect::<Vec<_>>();
        let attacks = match m {
            Do::Attack(names) => Some(at_player(names)),
            Do::AttackAt(list) => Some(list.clone()),
            _ => None,
        };
        if let Some(list) = attacks {
            let list = list.iter().map(|(n, at)| Ok((find(n, active)?, if at == "player" { None } else { Some(find(at, 1 - active)?) }))).collect::<Result<Vec<_>, String>>()?;
            return l.declare(&list, &[]).map(|_| ());
        }
        if let Do::Block(list) = m {
            let list = list.iter().map(|(b, a)| Ok((find(b, 1 - active)?, find(a, active)?))).collect::<Result<Vec<_>, String>>()?;
            return l.declare(&[], &list).map(|_| ());
        }
        let s = eng::shown(&l.engine);
        let name = |id: Id| l.object(s, id).map_or("?".into(), |o| s.name_of(o).to_string());
        let on = matches!(m, Do::PassTo(_) | Do::Resolve);
        let want = if on { &Do::Pass } else { m };
        let nth = if let Do::ActivateNth(_, n) = m { *n } else { 0 };
        let Some(o) = l.options().iter().filter(|o| want.fits(&o.act, &name)).nth(nth) else {
            return Err(format!("at {w:?} there is only {:?}", l.options().iter().map(|o| &o.act).collect::<Vec<_>>()));
        };
        let mv = o.mv.clone();
        l.take(&mv)?;
        if !on {
            return Ok(());
        }
    }
}

/// Everything a net and the floor's user see of a decision, to compare two of them.
#[derive(Clone, Debug, PartialEq)]
pub struct Inputs {
    pub view: View,
    pub kind: u8,
    /// Per option, `u16::MAX` where it was taken off.
    pub ids: Vec<u16>,
    pub advice: Vec<Option<&'static str>>,
    pub obs: Vec<u8>,
    /// In the order they were written.
    pub sparse: Vec<u32>,
    pub rows: Vec<u8>,
    /// For the critic alone: may differ between worlds.
    pub hidden: Vec<u8>,
    pub hidden_sparse: Vec<u32>,
}

impl Inputs {
    pub fn of(d: &Decision) -> Inputs {
        let (mut legal, mut obs, mut sparse) = (Vec::new(), vec![0; D_OBS], Vec::new());
        d.legal(&mut legal);
        d.encode(&mut obs);
        d.encode_sparse(&mut sparse);
        let mut rows = vec![0; legal.len() * D_ACT];
        d.action_features(&legal, &mut rows);
        let (mut hidden, mut hidden_sparse) = (vec![0; D_HIDDEN], Vec::new());
        d.encode_hidden(&mut hidden);
        d.encode_hidden_sparse(&mut hidden_sparse);
        let advice = d.advice.iter().map(|w| w.map(Why::name)).collect();
        Inputs { view: View::clone(&d.view), kind: d.kind(), ids: d.ids.clone(), advice, obs, sparse, rows, hidden, hidden_sparse }
    }

    /// What differs, in words; the critic's inputs only if `hidden`.
    pub fn diff(&self, other: &Inputs, hidden: bool) -> Vec<String> {
        let (mut a, mut b) = (self.view.clone(), other.view.clone());
        if !hidden {
            (a.opp_hand, b.opp_hand) = (Vec::new(), Vec::new());
        }
        let mut out = Vec::new();
        if a != b {
            out = diff(&a, &b);
            if out.is_empty() {
                out.push("view: the numbers of the cards".into());
            }
        }
        let bytes = |x: &[u8], y: &[u8]| {
            let at: Vec<usize> = (0..x.len().max(y.len())).filter(|&i| x.get(i) != y.get(i)).collect();
            format!("{} bytes, the first at {:?}: {:?} | {:?}", at.len(), at.first(), at.first().map(|&i| x.get(i)), at.first().map(|&i| y.get(i)))
        };
        let mut add = |same: bool, what: &str, how: String| {
            if !same {
                out.push(format!("{what}: {how}"));
            }
        };
        add(self.kind == other.kind, "kind", format!("{} | {}", self.kind, other.kind));
        add(self.ids == other.ids, "ids", format!("{:?} | {:?}", self.ids, other.ids));
        add(self.advice == other.advice, "advice", format!("{:?} | {:?}", self.advice, other.advice));
        add(self.obs == other.obs, "observation", bytes(&self.obs, &other.obs));
        add(self.sparse == other.sparse, "sparse ids", format!("{:?} | {:?}", self.sparse, other.sparse));
        add(self.rows == other.rows, "rows", bytes(&self.rows, &other.rows));
        if hidden {
            add(self.hidden == other.hidden, "hidden", bytes(&self.hidden, &other.hidden));
            add(self.hidden_sparse == other.hidden_sparse, "hidden sparse ids", format!("{:?} | {:?}", self.hidden_sparse, other.hidden_sparse));
        }
        out
    }
}

/// The differences between two views, field by field in words, at most 20;
/// cards by name and rank. Empty: equal.
pub fn diff(a: &View, b: &View) -> Vec<String> {
    let (a, b) = (serde_json::to_value(a.ranked()).expect("a view is JSON"), serde_json::to_value(b.ranked()).expect("a view is JSON"));
    let mut out = Vec::new();
    walk("", &a, &b, &mut out);
    out.truncate(20);
    out
}

fn walk(at: &str, a: &serde_json::Value, b: &serde_json::Value, out: &mut Vec<String>) {
    use serde_json::Value::{Array, Object};
    match (a, b) {
        (Object(x), Object(y)) if x.keys().eq(y.keys()) => x.iter().for_each(|(k, v)| walk(&format!("{at}.{k}"), v, &y[k], out)),
        (Array(x), Array(y)) if a != b && cards_of(x) != cards_of(y) && x.iter().chain(y).all(|v| v.get("zone").is_some()) => {
            // Not the same cards in the same places: which is enough.
            let (mut only, mut there) = (cards_of(x), cards_of(y));
            only.retain(|c| there.iter().position(|d| d == c).map(|i| there.remove(i)).is_none());
            out.push(format!("{at}: {} cards, of them only there ({}) | {}, only here ({})", x.len(), only.join(", "), y.len(), there.join(", ")));
        }
        (Array(x), Array(y)) if x.len() == y.len() => x.iter().zip(y).enumerate().for_each(|(i, (v, w))| {
            let name = v.get("name").and_then(|n| n.as_str()).map_or(String::new(), |n| format!("({n})"));
            walk(&format!("{at}[{i}]{name}"), v, w, out)
        }),
        _ if a != b => out.push(format!("{at}: {a} | {b}")),
        _ => {}
    }
}

/// One decision with what phase's own encoder made of it: a line of
/// `tests/golden/encoder.jsonl`, written by `aky-play check golden`, so that a
/// change of the encoder shows without playing phase games. Bytes in hex, sparse
/// ids sorted (phase writes them in any order). It holds views made from phase, of about
/// 200 decisions of every kind, those with advice, with struck options and with rows
/// where phase drops a number ([`dropped_numbers`]) among them.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Golden {
    pub view: View,
    pub mode: u8,
    /// At an attack or block: the options taken in the steps before this one.
    pub steps: Vec<usize>,
    /// The floor's reason against each option (`Why::name`), or none; empty without
    /// a floor. Made by phase's floor: the encoder writes them, ours isn't asked.
    pub advice: Vec<Option<String>>,
    /// Options the floor took off: their `ids` are 65535.
    pub struck: Vec<usize>,
    pub kind: u8,
    pub ids: Vec<u16>,
    pub obs: String,
    pub sparse: Vec<u32>,
    pub rows: String,
    pub hidden: String,
    pub hidden_sparse: Vec<u32>,
}

impl Golden {
    /// The line for one of phase's decisions: its view and floor, its own bytes.
    pub fn of(d: &mtg_ai::play::PlayDecision, steps: &[usize]) -> Result<Golden, String> {
        let b = crate::check_encoder::Bytes::of(d);
        Ok(Golden {
            view: crate::from_phase::view(d)?,
            mode: d.mode,
            steps: steps.to_vec(),
            advice: d.advice.iter().map(|w| w.map(|w| w.name().to_string())).collect(),
            struck: (0..d.ids.len()).filter(|&i| d.ids[i] == u16::MAX).collect(),
            kind: d.kind(),
            ids: d.ids.clone(),
            obs: hex(&b.obs),
            sparse: b.sparse,
            rows: hex(&b.rows),
            hidden: hex(&b.hidden),
            hidden_sparse: b.hidden_sparse,
        })
    }

    /// Our decision from the view, with the steps, advice and strikes put on, and
    /// rows as phase writes them (`Decision::like_phase`).
    pub fn decision(&self) -> Result<Decision, String> {
        let mut step = None;
        if self.view.declare.is_some() {
            let mut d = steps::start(&self.view).ok_or("no creature to ask about")?;
            for &i in &self.steps {
                if !d.choose(i) {
                    return Err("the declaration ends before its last step".into());
                }
            }
            step = Some(d);
        }
        let mut d = Decision::new(Arc::new(self.view.clone()), self.mode, step);
        let why = |n: &String| Why::ALL.into_iter().find(|w| w.name() == n).ok_or_else(|| format!("no reason {n}"));
        d.advice = self.advice.iter().map(|w| w.as_ref().map(why).transpose()).collect::<Result<_, _>>()?;
        for &i in &self.struck {
            *d.ids.get_mut(i).ok_or("struck: no such option")? = u16::MAX;
        }
        d.like_phase = true;
        Ok(d)
    }

    /// What of our encoding isn't phase's; the view's own faults too.
    pub fn check(&self) -> Result<Vec<String>, String> {
        let mut out = self.view.faults();
        let mut x = Inputs::of(&self.decision()?);
        x.sparse.sort();
        x.hidden_sparse.sort();
        let mut add = |same: bool, what: &str| {
            if !same {
                out.push(what.to_string());
            }
        };
        add(x.kind == self.kind, "kind");
        add(x.ids == self.ids, "ids");
        add(hex(&x.obs) == self.obs, "observation");
        add(x.sparse == self.sparse, "sparse ids");
        add(hex(&x.rows) == self.rows, "rows");
        add(hex(&x.hidden) == self.hidden, "hidden");
        add(x.hidden_sparse == self.hidden_sparse, "hidden sparse ids");
        Ok(out)
    }
}

/// How many rows of a decision come out differently in a game than on phase,
/// because a number in the option happens to equal the id of a card it names
/// (`answers::answer`): the one known difference of bytes. `check encoder` counts
/// them, and wants all else equal to the byte.
pub fn dropped_numbers(d: &Decision) -> usize {
    let mut legal = Vec::new();
    d.legal(&mut legal);
    let rows = |like_phase: bool| {
        let mut out = vec![0; legal.len() * D_ACT];
        Decision { like_phase, ..d.clone() }.action_features(&legal, &mut out);
        out
    };
    rows(true).chunks(D_ACT).zip(rows(false).chunks(D_ACT)).filter(|(a, b)| a != b).count()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `tests/FILE` of this crate.
pub fn test_file(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(name)
}

/// The positions of `tests/positions.json`.
pub fn positions() -> Vec<Position> {
    let path = test_file("positions.json");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::Zone as Z;

    #[test]
    fn cards_are_paired_by_what_they_are_and_where() {
        let card = |zone, name: &str, tapped, id| Placed { owner: 0, zone, name: name.into(), tapped, id };
        let ours = [card(Z::Battlefield, "Bear", true, 5), card(Z::Battlefield, "Bear", false, 9), card(Z::Library, "Bear", false, 1), card(Z::Library, "Elf", false, 2)];
        let theirs = [card(Z::Library, "Bear", false, 70), card(Z::Library, "Elf", false, 60), card(Z::Battlefield, "Bear", false, 50), card(Z::Battlefield, "Bear", true, 40)];
        let mut p = pair(&ours, &theirs).expect("the same cards");
        p.sort();
        assert_eq!(p, [(1, 70), (2, 60), (5, 40), (9, 50)]);
        let mut other = theirs.clone();
        other.swap(0, 1);
        assert!(pair(&ours, &other).unwrap_err().contains("order"));
        assert!(pair(&ours[1..], &theirs).unwrap_err().contains("not the same"));
    }

    #[test]
    fn moves_in_words_find_their_options() {
        let name = |id: Id| ["Bear", "Elf"][id.0 as usize].to_string();
        let fits = |m: Do, a: Act| m.fits(&a, &name);
        assert!(fits(Do::Cast("Elf".into()), Act::Cast(Id(1))) && !fits(Do::Cast("Elf".into()), Act::Cast(Id(0))));
        assert!(fits(Do::Target("opp".into()), Act::Target(Some(Tgt::Player(1)))) && fits(Do::Target("none".into()), Act::Target(None)));
        assert!(fits(Do::No, Act::OptionalCost(1)) && fits(Do::Number(3), Act::X(3)) && !fits(Do::Number(3), Act::X(2)));
        let damage = Act::Damage { unblocked: false, to: vec![(Id(0), 2), (Id(1), 0)], trample: 3 };
        assert!(fits(Do::Split(vec![("Bear".into(), 2)]), damage.clone()) && !fits(Do::Split(vec![("Bear".into(), 1)]), damage));
        assert!(fits(Do::Select("none".into()), Act::Select(vec![])) && !fits(Do::Select("Bear".into()), Act::Select(vec![Id(0), Id(1)])));
    }
}

/// Zone and name of each, sorted.
fn cards_of(l: &[serde_json::Value]) -> Vec<String> {
    let text = |o: &serde_json::Value, k: &str| o.get(k).and_then(|v| v.as_str()).unwrap_or("?").to_string();
    let mut out: Vec<String> = l.iter().map(|o| format!("{} {}", text(o, "zone"), text(o, "name"))).collect();
    out.sort();
    out
}
