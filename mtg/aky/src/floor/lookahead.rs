//! Playing one option out (`mtg_ai::floor::explore` and what it is made of):
//! floor.md 3 line by line, with 8.2 to 8.6, 8.8 and 8.10 for this engine.
//!
//! `world` is always one made by `Layer::deal`, at the question judged: what was
//! there "before" is read from its `eng::shown`. Lines are played on copies of it
//! (`Layer::look_ahead`), whose ends (priority with an empty stack, or the game
//! over) are read from `engine.state()`; choices on the way are `Layer::moves`.
//! Cards are followed by serial. All limits count questions of the layer
//! (`Status::Ask`), not steps of the engine, so silent windows, second passes and
//! payments one after the other cost nothing extra:
//! [`BUDGET`] 48 options tried, 2 responses, depth 6, 48 rounds of passing.
//!
//! - A response: pass first, then casts and abilities; no lands, no mana
//!   abilities. None at all when the player holds nothing quick and controls no
//!   ability (`respond_options`).
//! - A payment (`Move::Pay`) is a question of its own, the best payment counts.
//! - Cards discarded, sacrificed, found or taken one by one are one question on phase
//!   ("two of these"): each set of them is counted once, against the budget and the depth,
//!   and tried once where the order can't matter ([`Picked`]). So is each order of triggers.
//!   Where all there are have to go it is no question.
//! - An attack, block or damage split that comes up inside a line: attack and
//!   block none; the split is phase's own, the first of `steps::splits`.
//! - "Is the stack empty" and "before" leave out an activated ability being
//!   announced and what is resolving (floor.md 8.3).
//! - Steps the engine refuses and lines without an end can't happen; if they do they are
//!   counted in `Trouble`, and the option is unknown.
//! - More careful than phase with wins, which may be played by force: one on whose way an
//!   answer of the opponent couldn't be read is none, and one that a card of a library or
//!   chance has a part in is not sure ([`wins_surely`]).
//! - Playing past the end of the turn isn't expected; ids that are gone then
//!   count as gone.

mod fields;
mod start;

use antikythera_core::card::{AbilityDef, CardType, Keyword};
use antikythera_core::decision::{Choice, DecisionKind, StepResult};
use antikythera_core::ids::ObjId;
use antikythera_core::state::{GameResult, GameState, Target};
use mtg_ai::floor::{Effect, Outcome};

pub(super) use self::start::chance;
use self::start::{After, Start};
use super::spent::Traces;
use super::{rules, Scene, Trouble};
use crate::layer::{Layer, Move, Status};
use crate::view::{Id, View};
use crate::waiting::Waiting;
use crate::{cards, eng};
use crate::eng::Serial;

/// Options tried per option looked at.
pub const BUDGET: u32 = 48;
/// Responses along one line, of both players together.
pub const RESPONSES: u32 = 2;
/// Choices one after the other along one line.
const DEPTH: u32 = 6;
/// Passes in a row.
const ROUNDS: u32 = 48;
/// Passes until a land's triggers have resolved.
const LAND_ROUNDS: u32 = 16;
/// Steps of the engine along one line: never met, there to end a runaway.
const STEPS: u32 = 20_000;
/// Worlds a win must come in besides the first, and what their seeds are mixed with:
/// others than doom's.
const WORLDS: u64 = 3;
const SALT: u64 = 0x3A1D;

/// How well `me` stands on this board, in rough points (`mtg_ai::floor::value`):
/// creatures' power plus toughness left (each held above 0), 2 per other nonland
/// permanent, 1 per land, half a point per life point; theirs against. A won game
/// is 1e6, a lost one -1e6, a draw 0.
/// Read from `eng::shown`: at the question judged, or at the end of a line.
pub fn value(world: &Layer, me: u8) -> f32 {
    match world.engine.current() {
        StepResult::Over(GameResult::Win { winner }) => start::won(Some(winner.0), me),
        StepResult::Over(GameResult::Draw) => start::won(None, me),
        StepResult::Decision(_) => start::worth(eng::shown(&world.engine), me),
    }
}

/// The ways one option can play out, on a copy of `world`. `subject` as
/// `Act::subject`: the card cast, or the ability's source. None: nothing could be
/// resolved. Steps the engine refuses go to `trouble`.
pub fn explore(world: &Layer, me: u8, mv: &Move, subject: Option<(Id, bool)>, trouble: &mut Trouble) -> Option<Outcome> {
    explore_within(world, me, mv, subject, (BUDGET, RESPONSES), trouble)
}

/// [`explore`] with other limits than [`BUDGET`] and [`RESPONSES`], for tests.
pub fn explore_within(world: &Layer, me: u8, mv: &Move, subject: Option<(Id, bool)>, limits: (u32, u32), trouble: &mut Trouble) -> Option<Outcome> {
    play_out(world, me, mv, subject, limits, trouble).map(|p| p.out)
}

/// Whether an option that wins here does so without a card of a library having been seen
/// or moved and without chance: then it wins in every world, whatever is hidden (what the
/// opponent holds is `rules::can_answer`'s). Else three more worlds
/// ([`wins_anyway`]) make it likely, not certain.
///
/// How many responses of its own to itself it needs at least: of two wins the one that needs
/// fewer has to be played. An option that does nothing for it "wins" as well, by what is done
/// in response, and playing only such ones the win never comes.
pub fn wins_surely(world: &Layer, me: u8, mv: &Move, subject: Option<(Id, bool)>, trouble: &mut Trouble) -> Option<u32> {
    (0..=RESPONSES).find(|r| play_out(world, me, mv, subject, (BUDGET, *r), trouble).is_some_and(|p| p.out.wins && p.sure))
}

/// What an option leaves behind that does nothing else: whether a spell is cast, or the
/// card used lies in its owner's graveyard or in exile afterwards and didn't before (sacrificed, or
/// discarded, as the cost of its own ability); and what happened on the way. None: it can't
/// be played out.
pub fn leaves_behind(world: &Layer, me: u8, mv: &Move, subject: Option<(Id, bool)>, trouble: &mut Trouble) -> Option<(bool, Traces)> {
    let cast = subject.is_some_and(|s| s.1);
    play_out(world, me, mv, subject, (BUDGET, RESPONSES), trouble).map(|p| (cast || p.leaves, p.traces))
}

/// How an option came out.
struct Played {
    out: Outcome,
    /// Its win is sure ([`wins_surely`]).
    sure: bool,
    /// The card used lies in the graveyard or in exile on some line, and what happened on any of
    /// them ([`leaves_behind`]).
    leaves: bool,
    traces: Traces,
}

fn play_out(world: &Layer, me: u8, mv: &Move, subject: Option<(Id, bool)>, (budget, responses): (u32, u32), trouble: &mut Trouble) -> Option<Played> {
    let start = Start::new(world, me, subject.map(|s| s.0));
    let cast = subject.is_some_and(|s| s.1);
    let mut first = world.look_ahead();
    if !take(&mut first, mv, trouble) {
        return None;
    }
    let mut e = Explorer { me, start: &start, cast, budget, responses, effect: Effect::None, gains: false, leaves: false, traces: 0, unknown: false, picks: 0, trouble };
    let Line::Ends(end) = e.node(first, 0, 0, true, None) else { return None };
    let out = Outcome {
        wins: end.wins,
        nothing: e.effect <= Effect::Shield && !e.unknown && !end.wins && start.alone(),
        effect: e.effect,
        best: end.score,
        board: end.board,
        gains: e.gains,
        paid: end.paid,
        complete: !e.unknown,
    };
    Some(Played { out, sure: end.sure, leaves: e.leaves, traces: e.traces })
}

/// The score (`Start::score`) of passing at a stack that isn't empty: what a
/// spell must not fall below. None when it can't be played out.
pub fn passing(world: &Layer, me: u8, trouble: &mut Trouble) -> Option<f32> {
    let pass = (0..).zip(options(world)).find(|(_, c)| **c == Choice::Pass)?.0;
    explore(world, me, &Move::Engine(pass), None, trouble).map(|o| o.best)
}

/// Whether the option also wins in three more worlds dealt from the game
/// (seeds from `scene.seed`; `mtg_ai::floor::wins_anyway`).
pub fn wins_anyway(scene: &Scene, option: usize, trouble: &mut Trouble) -> bool {
    let subject = scene.view.options[option].subject();
    (0..WORLDS).all(|k| {
        let Some(world) = rules::deal(scene, crate::speed::mix(scene.seed ^ SALT ^ k), trouble) else { return false };
        explore(&world, scene.view.me, &world.options()[option].mv, subject, trouble).is_some_and(|o| o.wins)
    })
}

/// How many different cards `me` could cast after playing this land, its enters
/// triggers resolved; None when that needs a choice (`castable_after`). Two copies
/// of a card count twice, as on phase.
pub fn castable_after(world: &Layer, me: u8, land: &Move, trouble: &mut Trouble) -> Option<usize> {
    let mut l = world.look_ahead();
    if !take(&mut l, land, trouble) {
        return None;
    }
    for _ in 0..=LAND_ROUNDS {
        let seat = match settle(&mut l, trouble) {
            Some(Status::Ask(seat)) if l.waiting() == Waiting::Priority => seat,
            _ => return None,
        };
        if l.engine.state().stack.is_empty() {
            if seat != me {
                return None;
            }
            let mut cards: Vec<ObjId> = l.moves().iter().filter_map(|m| casts(&l, m)).collect();
            cards.sort_unstable();
            cards.dedup();
            return Some(cards.len());
        }
        let pass = pass(&l, trouble)?;
        if !take(&mut l, &pass, trouble) {
            return None;
        }
    }
    None
}

/// The engine's options at the open question.
fn options(l: &Layer) -> &[Choice] {
    match l.engine.current() {
        StepResult::Decision(d) => &d.options,
        StepResult::Over(_) => &[],
    }
}

/// The engine's option a move stands for; of several that differ in the payment or the
/// way, the first.
fn choice<'a>(l: &'a Layer, mv: &Move) -> Option<&'a Choice> {
    let k = match mv {
        Move::Engine(k) => *k,
        Move::Pay(all) | Move::Way(all) => *all.first()?,
        _ => return None,
    };
    options(l).get(k as usize)
}

fn pass(l: &Layer, trouble: &mut Trouble) -> Option<Move> {
    let k = options(l).iter().position(|c| *c == Choice::Pass);
    if k.is_none() {
        trouble.add("look-ahead: priority without a pass");
    }
    k.map(|k| Move::Engine(k as u32))
}

/// Options are legal: a refusal is a fault of ours.
fn take(l: &mut Layer, mv: &Move, trouble: &mut Trouble) -> bool {
    l.take(mv).map_err(|why| trouble.add(format!("step refused: {why}"))).is_ok()
}

/// None: a line without end.
fn settle(l: &mut Layer, trouble: &mut Trouble) -> Option<Status> {
    match l.settle(STEPS) {
        // More tokens than a game may have: the game ends there undecided, no outcome.
        Status::TooMany => None,
        Status::TooLong => {
            trouble.add("look-ahead: a line without end");
            None
        }
        s => Some(s),
    }
}

/// The card a move casts, if it is phase's `CastSpell`: in whatever way and from
/// wherever, but not face down, and a land's face is played, not cast.
fn casts(l: &Layer, mv: &Move) -> Option<ObjId> {
    use Choice::*;
    let s = l.engine.state();
    match choice(l, mv)? {
        CastFace { card, face } => {
            let pool = &s.pool;
            let face = pool.get(pool.get(s.objects[*card].def).faces[usize::from(*face)]);
            (!face.types.contains(CardType::Land)).then_some(*card)
        }
        Cast(card) | CastEvoke(card) | CastDash(card) | CastWarp(card) | CastPermitted(card) | CastFree(card) | CastSneak(card) | CastImpending(card) | CastWebSlinging(card)
        | CastAlt(card) | CastBestow(card) | CastMutate(card) | CastOverload(card) | CastAwaken(card) | CastDisturb(card) | CastHarmonize { card, .. } => Some(*card),
        _ => None,
    }
}

/// phase's `ActivateAbility`, no mana ability: plotting and suspending are such there,
/// crewing and saddling aren't. (Nor is stationing, which never comes with something on
/// the stack.)
fn activates(l: &Layer, mv: &Move) -> bool {
    match choice(l, mv) {
        Some(Choice::Activate { ability, .. }) => !matches!(cards::cards().pool.ability(*ability), AbilityDef::Activated(a) if a.cost.crew > 0 || a.saddles()),
        Some(Choice::Plot(_) | Choice::Suspend(_)) => true,
        _ => false,
    }
}

/// What the player with priority could do with something on the stack besides letting it
/// resolve (`respond_options`): passing first, then casts, then abilities. Empty when
/// there is nothing but passing. Like phase's it doesn't look at all where the player
/// holds nothing quick and controls no ability: a card castable from elsewhere is
/// missed then.
fn responses(l: &Layer, seat: u8, trouble: &mut Trouble) -> Option<Vec<Move>> {
    let s = l.engine.state();
    if !quick(s, seat) && !able(s, seat) {
        return Some(Vec::new());
    }
    let mut all = l.moves();
    // phase lists casts before abilities.
    let (mut out, mut rest) = (vec![pass(l, trouble)?], Vec::new());
    for m in all.drain(..) {
        if casts(l, &m).is_some() {
            out.push(m);
        } else if activates(l, &m) {
            rest.push(m);
        }
    }
    out.append(&mut rest);
    if out.len() == 1 {
        out.clear();
    }
    Some(out)
}

/// An instant or a card with flash in hand.
fn quick(s: &GameState, seat: u8) -> bool {
    s.players[usize::from(seat)].hand.iter().any(|&id| s.characteristics(id).is_some_and(|c| c.types.contains(CardType::Instant) || c.keywords.contains(Keyword::Flash)))
}

/// A permanent with an activated ability that isn't for mana.
fn able(s: &GameState, seat: u8) -> bool {
    let chars = s.battlefield_chars();
    let table = cards::cards();
    s.battlefield.iter().map(|&id| (id, &s.objects[id])).filter(|(_, o)| o.controller.0 == seat).any(|(id, o)| {
        chars.get(id, o).is_some_and(|c| c.abilities.iter().map(|a| table.ability(*a)).any(|a| a.activates && !a.mana))
    })
}

/// Where a line of play ends up.
#[derive(Clone, Copy)]
struct End {
    score: f32,
    board: f32,
    wins: bool,
    /// A win that hangs on nothing hidden.
    sure: bool,
    paid: bool,
}

/// What comes of a line.
enum Line {
    Ends(End),
    /// It couldn't be read: a limit, or a fault.
    Lost,
    /// The same cards picked in another order, tried elsewhere.
    Again,
}

/// One of several cards picked, or of several triggers put in order.
struct Picked {
    kind: DecisionKind,
    seat: u8,
    /// Only which ones counts, not the order: all go the same way (discarded, sacrificed,
    /// taken from the top of the library). Of cards searched for the first may be meant for
    /// another place than the second.
    alike: bool,
    /// Of many triggers ([`orders`]): they go on as listed (true) or the other way round.
    straight: Option<bool>,
    /// What was offered besides it, and of that what was offered after it; sorted.
    others: Vec<Serial>,
    after: Vec<Serial>,
}

impl Picked {
    fn new(l: &Layer, seat: u8, moves: &[Move], k: usize) -> Option<Picked> {
        let StepResult::Decision(d) = l.engine.current() else { return None };
        let alike = match d.kind {
            DecisionKind::Discard | DecisionKind::Edict => true,
            DecisionKind::SearchLibrary => l.waiting() == Waiting::DigChoice,
            DecisionKind::OrderTriggers => {
                let straight = (moves.len() < d.options.len()).then(|| moves[k] == Move::Engine(0));
                return Some(Picked { kind: DecisionKind::OrderTriggers, seat, alike: false, straight, others: vec![], after: vec![] });
            }
            _ => return None,
        };
        card(l, &moves[k])?;
        let of = |m: &[Move]| {
            let mut c: Vec<Serial> = m.iter().filter_map(|m| card(l, m)).collect();
            c.sort_unstable();
            c
        };
        let after = of(&moves[k + 1..]);
        let mut others = of(&moves[..k]);
        others.extend(&after);
        others.sort_unstable();
        Some(Picked { kind: d.kind.clone(), seat, alike, straight: None, others, after })
    }

    /// Whether `l`, the question right after, asks for the next of them.
    fn goes_on(&self, l: &Layer, seat: u8) -> bool {
        matches!(l.engine.current(), StepResult::Decision(d) if d.kind == self.kind) && seat == self.seat
    }

    /// Whether what was offered before the card picked needn't be picked after it: that set
    /// is tried in the other order. The same is offered as before, less the card.
    fn in_any_order(&self, l: &Layer, moves: &[Move]) -> bool {
        let mut offered: Vec<Serial> = moves.iter().filter_map(|m| card(l, m)).collect();
        offered.sort_unstable();
        self.alike && offered == self.others
    }
}

/// `l` with every card on offer discarded or sacrificed, if as many have to go: the engine asks
/// for each, phase for none.
fn all_go(l: &Layer, seat: u8, trouble: &mut Trouble) -> Option<Layer> {
    let StepResult::Decision(d) = l.engine.current() else { return None };
    // An offer to stop is a choice.
    let cards = d.options.iter().all(|c| matches!(c, Choice::Discard { .. } | Choice::Sacrifice(_)));
    if !matches!(d.kind, DecisionKind::Discard | DecisionKind::Edict) || !cards || d.options.len() < 2 {
        return None;
    }
    let mut l = l.clone();
    for left in (1..d.options.len()).rev() {
        if !take(&mut l, &Move::Engine(0), trouble) {
            return None;
        }
        let goes_on = matches!(l.engine.current(), StepResult::Decision(now) if now.kind == d.kind && now.options.len() == left);
        if !goes_on || eng::seat(&l.engine) != Some(seat) {
            return None;
        }
    }
    Some(l)
}

/// The triggers to go on with: each of up to four; of more only the order they are listed in
/// and its reverse are tried, as on phase (`order_triggers_candidates`), which asks for a
/// whole order at once.
fn orders(moves: &mut Vec<Move>, straight: Option<bool>) {
    let last = moves.len() - 1;
    match straight {
        Some(true) => moves.truncate(1),
        Some(false) => drop(moves.drain(..last)),
        None if moves.len() > 4 => drop(moves.drain(1..last)),
        None => {}
    }
}

/// The card a move discards, sacrifices or takes from a library.
fn card(l: &Layer, mv: &Move) -> Option<Serial> {
    match choice(l, mv)? {
        Choice::Discard { card, .. } | Choice::Sacrifice(card) | Choice::Target(Target::Object(card)) => eng::serial(eng::shown(&l.engine), *card),
        _ => None,
    }
}

struct Explorer<'a, 'w> {
    me: u8,
    start: &'a Start<'w>,
    /// A cast: the card becoming a permanent is its effect (CR 608.3).
    cast: bool,
    budget: u32,
    responses: u32,
    effect: Effect,
    gains: bool,
    leaves: bool,
    traces: Traces,
    unknown: bool,
    /// How many cards more of the same set the line read last went on to pick, asked or not.
    picks: usize,
    trouble: &'a mut Trouble,
}

impl Explorer<'_, '_> {
    fn lost(&mut self) -> Line {
        self.unknown = true;
        Line::Lost
    }

    fn end(&mut self, l: &Layer, over: Option<Option<u8>>, clean: bool) -> End {
        let after = After::new(l.engine.state(), over);
        // Only a line without a response of the seat's own says what the option did.
        if clean && self.effect < Effect::Seen {
            let seen = over.is_some() || self.cast && after.entered(self.start.skip());
            self.effect = if seen { Effect::Seen } else { self.effect.max(self.start.effect(&after)) };
        }
        self.gains |= self.start.gains(&after);
        self.leaves |= self.start.leaves(&after);
        self.traces |= self.start.traces(&after);
        let wins = over == Some(Some(self.me));
        End { score: self.start.score(&after), board: after.value(self.me), wins, sure: wins && !self.start.chance(&after), paid: self.start.paid(&after) }
    }

    /// Plays `l` on until the stack is empty, everyone passing priority; at each choice
    /// along the way, every option (within the budget). None when nothing could be
    /// resolved. `clean`: no response of the seat's own on this line. `picked`: what the
    /// last answer was, if it is one of a set.
    fn node(&mut self, l: Layer, depth: u32, responded: u32, clean: bool, picked: Option<Picked>) -> Line {
        let mut picks = 0;
        let line = self.play(l, depth, responded, clean, picked, &mut picks);
        self.picks = picks;
        line
    }

    fn play(&mut self, mut l: Layer, depth: u32, responded: u32, clean: bool, mut picked: Option<Picked>, picks: &mut usize) -> Line {
        // The last card there is to pick isn't asked for.
        let last = |p: &Picked| matches!(l.engine.current(), StepResult::Decision(d) if d.kind == p.kind && d.options.len() == 1) && eng::seat(&l.engine) == Some(p.seat);
        *picks = usize::from(picked.as_ref().is_some_and(last));
        for _ in 0..ROUNDS {
            let seat = match settle(&mut l, self.trouble) {
                None | Some(Status::TooLong | Status::TooMany) => return self.lost(),
                Some(Status::Over(winner)) => return Line::Ends(self.end(&l, Some(winner), clean)),
                Some(Status::Ask(seat)) => seat,
            };
            let picked = picked.take();
            let next = match l.waiting() {
                Waiting::Priority => {
                    if l.engine.state().stack.is_empty() {
                        return Line::Ends(self.end(&l, None, clean));
                    }
                    if responded < self.responses && self.budget > 0 {
                        let Some(quick) = responses(&l, seat, self.trouble) else { return self.lost() };
                        if !quick.is_empty() {
                            return self.choose(l, seat, depth, responded, clean, &quick, true, false);
                        }
                    }
                    pass(&l, self.trouble)
                }
                // Fights aren't looked into: nobody is sent, damage is split as phase does.
                Waiting::DeclareAttackers | Waiting::DeclareBlockers => l.complete(&[], &[]).map_err(|why| self.trouble.add(format!("step refused: {why}"))).ok(),
                Waiting::AssignCombatDamage => l.moves().into_iter().next(),
                _ => {
                    let more = picked.filter(|p| p.goes_on(&l, seat));
                    if let (true, Some(gone)) = (more.is_none(), all_go(&l, seat, self.trouble)) {
                        l = gone;
                        continue;
                    }
                    if depth > DEPTH && more.is_none() {
                        return self.lost();
                    }
                    let mut moves = l.moves();
                    if moves.is_empty() {
                        self.trouble.add(format!("look-ahead: no answer at {}", l.waiting().name()));
                        return self.lost();
                    }
                    if l.waiting() == Waiting::OrderTriggers {
                        orders(&mut moves, more.as_ref().and_then(|p| p.straight));
                    }
                    let set = more.as_ref().filter(|p| p.in_any_order(&l, &moves));
                    if let Some(p) = set {
                        moves.retain(|m| card(&l, m).is_none_or(|c| p.after.binary_search(&c).is_ok()));
                    }
                    let whole_set = set.is_some();
                    let line = self.choose(l, seat, depth, responded, clean, &moves, false, more.is_some());
                    if whole_set {
                        *picks = self.picks;
                    }
                    return match line {
                        Line::Lost => self.lost(),
                        end => end,
                    };
                }
            };
            if !next.is_some_and(|m| take(&mut l, &m, self.trouble)) {
                return self.lost();
            }
        }
        self.lost()
    }

    /// A choice among `moves`: the seat's own at its best for the seat, the opponent's at
    /// its worst. At priority they are responses (`moves[0]` is passing): each but
    /// passing counts toward `responses`. `more`: the next card of a set, whose first
    /// way on is paid for by the card before.
    #[allow(clippy::too_many_arguments)]
    fn choose(&mut self, l: Layer, seat: u8, depth: u32, responded: u32, clean: bool, moves: &[Move], at_priority: bool, more: bool) -> Line {
        let mine = seat == self.me;
        let mut got: Option<End> = None;
        let (mut seen, mut again, mut free, mut unread) = (0, 0, more, false);
        // As many are picked of each set: one that begins with a card too few follow is tried
        // in the other order.
        let mut further = None;
        let whole = !at_priority && moves.iter().all(|m| card(&l, m).is_some());
        // Orders of triggers cost no depth: phase doesn't ask for those of triggers that are
        // alike, and after many deaths no line came to its end.
        let deeper = u32::from(!more && l.waiting() != Waiting::OrderTriggers);
        let mut left = Some(l);
        for (k, m) in moves.iter().enumerate() {
            if whole && further.is_some_and(|n| moves.len() - k - 1 < n) {
                (seen, again) = (seen + 1, again + 1);
                continue;
            }
            let respond = at_priority && k > 0;
            // Passing on a stack costs no budget: it is the line explored anyway.
            let costs = (respond || !at_priority) && !std::mem::take(&mut free);
            if costs {
                if self.budget == 0 {
                    // Out of budget among responses the line read so far stands, but no win is
                    // certified; among answers the best may be missed.
                    self.unknown |= !at_priority;
                    break;
                }
                self.budget -= 1;
            }
            seen += 1;
            let l = left.as_ref().expect("only the last option takes it");
            let picked = if at_priority { None } else { Picked::new(l, seat, moves, k) };
            // The last goes on with this copy itself.
            let mut branch = if k + 1 == moves.len() { left.take().expect("still there") } else { l.clone() };
            let end = if take(&mut branch, m, self.trouble) {
                let line = self.node(branch, depth + deeper, responded + u32::from(respond), clean && !(respond && mine), picked);
                further.get_or_insert(self.picks);
                line
            } else {
                self.lost()
            };
            let e = match end {
                Line::Ends(e) => e,
                Line::Again => {
                    // Nothing was tried.
                    again += 1;
                    if costs {
                        self.budget += 1;
                    } else {
                        free = more;
                    }
                    continue;
                }
                Line::Lost => {
                    // The opponent may take the option we couldn't read.
                    self.unknown |= !mine && !at_priority;
                    unread = true;
                    continue;
                }
            };
            got = Some(match got {
                None => e,
                Some(b) => {
                    let both = |x: bool, y: bool| if mine { x || y } else { x && y };
                    let (wins, sure) = (both(b.wins, e.wins), both(b.sure, e.sure));
                    let better = if mine { e.score > b.score } else { e.score < b.score };
                    End { wins, sure, ..if better { e } else { b } }
                }
            });
            if mine && e.wins {
                break;
            }
        }
        self.picks = further.map_or(0, |n| n + 1);
        // A win the opponent could still avoid on an option not looked at, or not read to its
        // end, isn't one. (phase lets the second pass.)
        if !mine && (unread || seen < moves.len()) {
            got = got.map(|e| End { wins: false, sure: false, ..e });
        }
        match got {
            Some(e) => Line::Ends(e),
            // Nothing left to pick that isn't picked first elsewhere.
            None if more && again == moves.len() => Line::Again,
            None => Line::Lost,
        }
    }
}

/// `Outcome::harmful`: clearly worse than `base`, a plain loss (more than 0.5) or,
/// with something gained, a bad trade (more than 3) while nothing else is going on.
pub fn harmful(o: &Outcome, view: &View, base: f32) -> bool {
    let quiet = view.stack.is_empty() && view.attackers().is_empty();
    let most = match (o.gains, quiet) {
        (false, _) => 0.5,
        (true, true) => 3.0,
        (true, false) => return false,
    };
    o.complete && o.best < base - most
}
