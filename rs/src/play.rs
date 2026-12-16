//! Assembling a turn by hand.
//!
//! A `Move` is not a thing you can pick off a list. `legal_moves` runs to six
//! figures in a wide position and the retrieval half of it is 88% of that, so
//! the way a person plays this game is the way the generator builds it: one
//! decision at a time, against a live state. [`Draft`] is that walk, made
//! interruptible — it holds the same probe state `place_rec` and `retrieve_rec`
//! carry down their recursions, and every step it accepts is a step one of
//! those would have taken.
//!
//! Which is the point: nothing here re-states a rule. What may be placed comes
//! from `lowest_free`, what a retrieved worker may do comes from
//! `choices_for_worker`, and the finished move is handed to `check_move` before
//! it is played. A bug in this module can refuse a legal move or mis-price one;
//! it cannot invent one the engine would not.

use std::time::Instant;

use ratatui::prelude::*;
use ratatui::style::Color as Tc;
use ratatui::widgets::{Paragraph, Wrap};

use crate::data::tiles::TILES;
use crate::effect::{Choice, Effect};
use crate::eval::Ranking;
use crate::ids::*;
use crate::moves::{self, Move, MoveKind, Placement, Placements, Retrievals};
use crate::state::GameState;
use crate::ui::App;

// ---- naming board spaces -----------------------------------------------

/// A space named the way a person names it: a gear, and optionally the number
/// printed on the space.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spot {
    Gear(Gear, Option<u8>),
    First,
}

/// A gear by name or by any prefix of one.
///
/// The five gears begin with five different letters, so `p y t u c` is a
/// complete and unambiguous spelling of the board — which is the whole reason
/// this is a prefix match and not a table of nicknames.
pub fn gear_named(w: &str) -> Option<Gear> {
    let w = w.trim().to_ascii_lowercase().replace(' ', "");
    if w.is_empty() {
        return None;
    }
    Gear::ALL
        .into_iter()
        .find(|g| g.name().to_ascii_lowercase().replace(' ', "").starts_with(&w))
}

pub fn temple_named(w: &str) -> Option<Temple> {
    let w = w.trim().to_ascii_lowercase();
    match w.as_str() {
        "b" | "brown" => Some(Temple::Brown),
        "y" | "yellow" => Some(Temple::Yellow),
        "g" | "green" => Some(Temple::Green),
        _ => None,
    }
}

/// `tikal:3`, `tikal`, `t3`, `first`.
pub fn parse_spot(w: &str) -> Result<Spot, String> {
    let w = w.trim().trim_matches(|c| c == '[' || c == ']' || c == ',');
    let low = w.to_ascii_lowercase();
    if low == "first" || low == "fp" || low == "firstplayer" || low == "first-player" {
        return Ok(Spot::First);
    }
    // `name:pos` first, then the run-together `t3`, so a gear whose name ends
    // in a digit could never be mistaken for one — none do, but the order is
    // the statement that the explicit form wins.
    let (name, pos) = match low.split_once(':') {
        Some((n, p)) => {
            let n = n.to_string();
            let p = p
                .trim()
                .parse::<u8>()
                .map_err(|_| format!("{w:?}: {p:?} is not a space number"))?;
            (n, Some(p))
        }
        None => match low.find(|c: char| c.is_ascii_digit()) {
            Some(i) => (
                low[..i].to_string(),
                Some(
                    low[i..]
                        .parse::<u8>()
                        .map_err(|_| format!("{w:?}: {:?} is not a space number", &low[i..]))?,
                ),
            ),
            None => (low.clone(), None),
        },
    };
    match gear_named(&name) {
        Some(g) => {
            if let Some(v) = pos {
                if v >= g.size() {
                    return Err(format!(
                        "{} has spaces 0..{}, so there is no {}:{v}",
                        g.name(),
                        g.size() - 1,
                        g.name()
                    ));
                }
            }
            Ok(Spot::Gear(g, pos))
        }
        None => Err(format!(
            "{w:?} is not a gear — try palenque, yaxchilan, tikal, uxmal, chichen (or p y t u c), or `first`"
        )),
    }
}

// ---- the move under construction ---------------------------------------

/// One decision already taken this turn. The list of them *is* the draft: undo
/// pops one and replays the rest, so there is no second, invertible copy of
/// every rule to get wrong.
#[derive(Clone)]
enum Taken {
    Beg(Temple),
    Place(WorkerId, Placement),
    Pick(WorkerId, Choice),
}

/// A worker lifted off the board, waiting to be told what it does.
pub struct Pending {
    pub w: WorkerId,
    pub gear: Gear,
    pub pos: Pos,
    /// Everything that worker may do, straight out of `choices_for_worker` —
    /// the step-downs it can buy and the free `skip` included — reordered as
    /// [`Pending::order`] describes. Nothing is dropped.
    pub choices: Vec<Choice>,
    /// `eval::margin` of the position each option reaches, in the same order.
    pub scores: Vec<f32>,
}

impl Pending {
    /// Options, `skip` pinned to 0 and the rest best-first by one-ply margin.
    ///
    /// The generator's own order is a walk of the step-down fees, which is a
    /// fact about how the list was built and nothing about what is worth
    /// taking. A worker on a free-choice space can have well over a thousand
    /// options — Uxmal's mirror sells any action on any gear — and no-one is
    /// going to page through eighty screens of them. So they are sorted, and
    /// the panel says the number it sorted on, right beside every row: this is
    /// the same one-ply `eval::margin` the viewer puts against every move, it
    /// is shallow, and a reader can see it disagreeing with itself.
    ///
    /// `skip` stays at 0 whatever it scores. It is the one option that is legal
    /// at every space in the game, and it is worth being able to type without
    /// reading anything.
    fn order(g: &GameState, p: PlayerId, w: WorkerId, raw: Vec<Choice>) -> (Vec<Choice>, Vec<f32>) {
        let mut scored: Vec<(Choice, f32)> = raw
            .into_iter()
            .map(|c| {
                let mut after = *g;
                c.apply(&mut after, p);
                after.retrieve_worker(w);
                let s = crate::eval::margin(&after, p);
                (c, s)
            })
            .collect();
        scored.sort_by(|a, b| {
            b.0.is_skip()
                .cmp(&a.0.is_skip())
                .then(b.1.total_cmp(&a.1))
        });
        scored.into_iter().unzip()
    }
}

/// Which half of the move space this turn has committed to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Half {
    Undecided,
    Placing,
    Retrieving,
}

pub struct Draft {
    pub p: PlayerId,
    /// The position as the turn began. Every replay starts here, and every
    /// legality question about begging is asked of it.
    start: GameState,
    taken: Vec<Taken>,
    /// `start` with `taken` applied: the state the *next* option list is
    /// generated against, exactly as the generator's recursion carries it.
    pub probe: GameState,
    pub beg: Option<Temple>,
    /// Corn spent on placement so far, and the most that may be.
    pub cost: u8,
    pub budget: u8,
    placements: Placements,
    retrievals: Retrievals,
    pub pending: Option<Pending>,
}

impl Draft {
    pub fn new(g: &GameState, p: PlayerId) -> Draft {
        let mut d = Draft {
            p,
            start: *g,
            taken: Vec::new(),
            probe: *g,
            beg: None,
            cost: 0,
            budget: g.players[p.idx()].corn,
            placements: Placements::new(),
            retrievals: Retrievals::new(),
            pending: None,
        };
        d.rebuild();
        d
    }

    pub fn half(&self) -> Half {
        if !self.placements.is_empty() {
            Half::Placing
        } else if !self.retrievals.is_empty() || self.pending.is_some() {
            Half::Retrieving
        } else {
            Half::Undecided
        }
    }

    pub fn is_empty(&self) -> bool {
        self.placements.is_empty() && self.retrievals.is_empty() && self.pending.is_none()
    }

    /// Nothing at all has been decided, begging included.
    pub fn untouched(&self) -> bool {
        self.taken.is_empty() && self.pending.is_none()
    }

    pub fn start(&self) -> &GameState {
        &self.start
    }

    // ---- replay --------------------------------------------------------

    /// Recompute everything derived from `taken`.
    ///
    /// The steps were legal when they were accepted and the walk is
    /// deterministic, so this re-applies without re-checking. Undo is therefore
    /// `pop` and replay: there is no inverse of `place_worker` or of
    /// `Choice::apply` anywhere in this module, and so no way for one to be
    /// subtly wrong.
    fn rebuild(&mut self) {
        self.probe = self.start;
        self.beg = None;
        self.cost = 0;
        self.budget = self.start.players[self.p.idx()].corn;
        self.placements.clear();
        self.retrievals.clear();
        for t in &self.taken {
            match t {
                Taken::Beg(temple) => {
                    self.beg = Some(*temple);
                    self.probe.players[self.p.idx()].corn = 3;
                    self.probe.temple_step(self.p, *temple, -1);
                    self.budget = 3;
                }
                Taken::Place(w, spot) => {
                    self.cost += self.placements.len() as u8 + spot.space_cost();
                    match *spot {
                        Placement::Gear(g, pos) => self.probe.place_worker(*w, g, pos),
                        Placement::FirstPlayer => self.probe.place_on_first_player(*w),
                    }
                    self.placements.push((*w, *spot));
                }
                Taken::Pick(w, c) => {
                    c.apply(&mut self.probe, self.p);
                    self.probe.retrieve_worker(*w);
                    self.retrievals.push((*w, c.clone()));
                }
            }
        }
    }

    pub fn undo(&mut self) -> Result<String, String> {
        if let Some(pd) = self.pending.take() {
            return Ok(format!("put w{} back on {}:{}", pd.w.0, pd.gear.name(), pd.pos.0));
        }
        match self.taken.pop() {
            Some(t) => {
                let what = match &t {
                    Taken::Beg(temple) => format!("stopped begging on the {} temple", temple.letter()),
                    Taken::Place(w, Placement::Gear(g, pos)) => {
                        format!("took w{} back off {}:{}", w.0, g.name(), pos.0)
                    }
                    Taken::Place(w, Placement::FirstPlayer) => {
                        format!("took w{} back off the first player space", w.0)
                    }
                    Taken::Pick(w, c) => format!("put w{} back — undid [{c}]", w.0),
                };
                self.rebuild();
                Ok(what)
            }
            None => Err("nothing to undo".into()),
        }
    }

    pub fn clear(&mut self) {
        self.taken.clear();
        self.pending = None;
        self.rebuild();
    }

    // ---- the three decisions -------------------------------------------

    pub fn beg(&mut self, t: Temple) -> Result<String, String> {
        if !self.untouched() {
            return Err("begging happens before anything else — `undo` back to an empty move first".into());
        }
        let corn = self.start.players[self.p.idx()].corn;
        if corn >= 3 {
            return Err(format!("begging is only for a player under 3 corn; you have {corn}"));
        }
        if !self.start.can_temple_step(self.p, t, -1) {
            return Err(format!(
                "you are already at the bottom of the {} temple",
                t.letter()
            ));
        }
        self.taken.push(Taken::Beg(t));
        self.rebuild();
        Ok(format!(
            "begged on the {} temple: down one step, corn set to 3",
            t.letter()
        ))
    }

    pub fn place(&mut self, spot: Spot) -> Result<String, String> {
        if let Some(pd) = &self.pending {
            return Err(format!(
                "w{} is in your hand off {}:{} — say what it does first, or `undo`",
                pd.w.0,
                pd.gear.name(),
                pd.pos.0
            ));
        }
        if self.half() == Half::Retrieving {
            return Err("this turn already takes workers off; a turn either places or retrieves, never both".into());
        }
        let Some(w) = self.probe.available(self.p).next() else {
            return Err("no workers left in hand".into());
        };

        // The space is not the player's to choose past the gear: a worker
        // always enters on the lowest free one. A number that disagrees is a
        // misunderstanding worth naming rather than silently correcting.
        let placement = match spot {
            Spot::Gear(g, want) => {
                let Some(pos) = self.probe.lowest_free(g) else {
                    return Err(format!("{} is full", g.name()));
                };
                if let Some(v) = want {
                    if v != pos.0 {
                        return Err(format!(
                            "workers enter on the lowest free space, which on {} is now {}, not {v}",
                            g.name(),
                            pos.0
                        ));
                    }
                }
                Placement::Gear(g, pos)
            }
            Spot::First => {
                if self.probe.first_player_space.is_some() {
                    return Err("the first player space is already taken".into());
                }
                Placement::FirstPlayer
            }
        };

        // The nth worker placed this turn costs n extra corn on top of the
        // space's own number. Spelled out in the error, because the surcharge
        // is the one price on this board that is not printed on it.
        let extra = self.placements.len() as u8;
        let step = extra + placement.space_cost();
        if self.cost + step > self.budget {
            return Err(format!(
                "that costs {step} corn ({} for the space + {extra} for the {} worker this turn) and you have {} of your {} left",
                placement.space_cost(),
                ordinal(self.placements.len() + 1),
                self.budget - self.cost,
                self.budget
            ));
        }
        self.taken.push(Taken::Place(w, placement));
        self.rebuild();
        Ok(match placement {
            Placement::Gear(g, pos) => {
                format!("w{} to {}:{} for {step} corn", w.0, g.name(), pos.0)
            }
            Placement::FirstPlayer => format!("w{} to the first player space", w.0),
        })
    }

    /// Lift a worker off the board. Its options are listed, not applied — that
    /// is [`Draft::pick`].
    pub fn take(&mut self, spot: Spot) -> Result<String, String> {
        if let Some(pd) = &self.pending {
            return Err(format!(
                "w{} is already in your hand off {}:{} — pick one of its options first",
                pd.w.0,
                pd.gear.name(),
                pd.pos.0
            ));
        }
        if self.half() == Half::Placing {
            return Err("this turn already places workers; a turn either places or retrieves, never both".into());
        }
        let Spot::Gear(g, want) = spot else {
            return Err("a worker on the first player space comes back on its own at the end of the round — there is nothing to retrieve".into());
        };

        let mine: Vec<(WorkerId, Pos)> = self
            .probe
            .on_board(self.p)
            .filter_map(|w| match self.probe.loc(w).on_board() {
                Some((gear, pos)) if gear == g => Some((w, pos)),
                _ => None,
            })
            .collect();
        if mine.is_empty() {
            return Err(format!("you have no worker on {}", g.name()));
        }
        let (w, pos) = match want {
            Some(v) => *mine
                .iter()
                .find(|(_, pos)| pos.0 == v)
                .ok_or_else(|| {
                    format!(
                        "your workers on {} are on {}",
                        g.name(),
                        list(&mine.iter().map(|(_, p)| p.0.to_string()).collect::<Vec<_>>())
                    )
                })?,
            None if mine.len() == 1 => mine[0],
            None => {
                return Err(format!(
                    "you have {} workers on {} — say which, e.g. {}:{}",
                    mine.len(),
                    g.name(),
                    short(g),
                    mine[0].1 .0
                ))
            }
        };

        let raw = moves::choices_for_worker(&self.probe, self.p, g, pos);
        let (choices, scores) = Pending::order(&self.probe, self.p, w, raw);
        let n = choices.len();
        self.pending = Some(Pending { w, gear: g, pos, choices, scores });
        Ok(format!(
            "w{} off {}:{} — {n} option{} below; type its number",
            w.0,
            g.name(),
            pos.0,
            if n == 1 { "" } else { "s" }
        ))
    }

    /// Resolve the pending worker with option `i`.
    pub fn pick(&mut self, i: usize) -> Result<String, String> {
        let Some(pd) = &self.pending else {
            return Err("no worker in hand — `take <gear>` picks one up".into());
        };
        let Some(c) = pd.choices.get(i).cloned() else {
            return Err(format!(
                "w{} has options 0..{}, and {i} is not one of them",
                pd.w.0,
                pd.choices.len() - 1
            ));
        };
        let w = pd.w;
        self.pending = None;
        self.taken.push(Taken::Pick(w, c.clone()));
        self.rebuild();
        Ok(format!("w{} — {}", w.0, describe(&c, &self.start)))
    }

    // ---- the finished move ---------------------------------------------

    /// The move as it stands, whether or not it is finished. This is what the
    /// board marks and the diff preview are drawn from, so it exists for a
    /// half-built turn too.
    pub fn partial(&self) -> Option<Move> {
        let kind = if !self.placements.is_empty() {
            MoveKind::Place(self.placements.clone())
        } else if !self.retrievals.is_empty() {
            MoveKind::Retrieve(self.retrievals.clone())
        } else {
            return None;
        };
        Some(Move { kind, beg: self.beg, corn_cost: self.cost })
    }

    /// The move, checked against the engine's own rules.
    pub fn finish(&self) -> Result<Move, String> {
        if let Some(pd) = &self.pending {
            return Err(format!(
                "w{} is still in your hand — pick one of its options, or `undo`",
                pd.w.0
            ));
        }
        let Some(m) = self.partial() else {
            return Err("you have not done anything yet — `place <gear>` or `take <gear>`".into());
        };
        // The last word belongs to the engine, not to this module. Anything it
        // refuses is a bug here, and saying so is more use than a clean
        // rejection that reads like a rules message.
        moves::check_move(&self.start, self.p, &m)
            .map_err(|e| format!("the engine refused that move — this is a bug in bin/play: {e}"))?;
        Ok(m)
    }
}

fn short(g: Gear) -> &'static str {
    match g {
        Gear::Palenque => "palenque",
        Gear::Yaxchilan => "yaxchilan",
        Gear::Tikal => "tikal",
        Gear::Uxmal => "uxmal",
        Gear::Chichen => "chichen",
    }
}

fn ordinal(n: usize) -> &'static str {
    match n {
        1 => "first",
        2 => "second",
        3 => "third",
        4 => "fourth",
        5 => "fifth",
        _ => "next",
    }
}

fn list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [a] => a.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

// ---- saying what a choice does -----------------------------------------

/// A choice in words, with the cards named.
///
/// `Choice`'s own `Display` is the log format and prints `build #17`, which is
/// the right thing for a log a developer greps and the wrong thing for a person
/// deciding whether to take it. Everything else is deferred to that Display, so
/// the two cannot describe different effects — this only ever *replaces* the
/// two card tokens with what the card is.
pub fn describe(c: &Choice, _g: &GameState) -> String {
    if c.is_skip() {
        return "nothing — just take the worker back".into();
    }
    let parts: Vec<String> = c
        .0
        .iter()
        .map(|e| match *e {
            Effect::Build(id) => {
                let d = crate::data::buildings::def(id);
                format!("build #{} ({} {})", id.0, blocks(d.cost), d.color.letter())
            }
            // A monument hands you nothing now and scores once at the end, so
            // unlike a building — whose payoff is chained into this very choice
            // and therefore already on the line — there is nothing else here to
            // tell you what you are buying.
            Effect::TakeMonument(id) => {
                format!("monument #{} — {}", id.0, crate::ui::monument_text(id))
            }
            other => other.to_string(),
        })
        .collect();
    parts.join(", ")
}

// ---- parsed commands ---------------------------------------------------

pub enum Cmd {
    Place(Vec<Spot>),
    /// A pickup, and optionally the option to take with it: `take tikal:3/2`.
    Take(Vec<(Spot, Option<usize>)>),
    Beg(Temple),
    Pick(usize),
    Undo,
    Clear,
    Go,
    /// Rank the position: what would a search play here.
    Hint,
    /// Play the nth row of the hint list outright.
    PlayRow(usize),
    /// Keep two starting tiles, by the numbers shown.
    Keep(usize, usize),
    /// Read the cards: the face-up rows, one named card, or your own.
    Cards(Option<String>),
    /// Pin the Board panel to a gear, step to the next one, or unpin it.
    Board(Option<String>),
    Yes,
    No,
    Scroll(isize),
    Filter(String),
    Help,
    Quit,
}

/// One line of input. Errors are the user's to read, so they name the fix.
pub fn parse(line: &str) -> Result<Cmd, String> {
    let line = line.trim();
    if line.is_empty() {
        return Ok(Cmd::Go);
    }
    let mut words = line.split_whitespace();
    let head = words.next().unwrap().to_ascii_lowercase();
    let rest: Vec<&str> = words.collect();

    // A bare number is the commonest input in the whole interface — it picks an
    // option for the worker in hand — so it is checked before any keyword.
    if let Ok(n) = head.parse::<usize>() {
        if rest.is_empty() {
            return Ok(Cmd::Pick(n));
        }
    }

    match head.as_str() {
        "place" | "p" | "put" => {
            if rest.is_empty() {
                return Err("place what? e.g. `place palenque tikal` or `place p:0 t:1`".into());
            }
            rest.iter().map(|w| parse_spot(w)).collect::<Result<_, _>>().map(Cmd::Place)
        }
        "take" | "t" | "get" | "retrieve" => {
            if rest.is_empty() {
                return Err("take from where? e.g. `take tikal` or `take tikal:3`".into());
            }
            rest.iter()
                .map(|w| match w.split_once('/') {
                    Some((s, n)) => {
                        let n = n
                            .parse::<usize>()
                            .map_err(|_| format!("{n:?} is not an option number"))?;
                        Ok((parse_spot(s)?, Some(n)))
                    }
                    None => Ok((parse_spot(w)?, None)),
                })
                .collect::<Result<_, _>>()
                .map(Cmd::Take)
        }
        "beg" | "b" => {
            let w = rest.first().ok_or("beg on which temple? brown, yellow or green")?;
            temple_named(w)
                .map(Cmd::Beg)
                .ok_or_else(|| format!("{w:?} is not a temple — brown, yellow or green"))
        }
        "skip" | "nothing" => Ok(Cmd::Pick(0)),
        "undo" | "u" => Ok(Cmd::Undo),
        "clear" | "reset" => Ok(Cmd::Clear),
        "go" | "done" | "end" | "ok" => Ok(Cmd::Go),
        "hint" | "?" => Ok(Cmd::Hint),
        "play" => {
            let n = rest
                .first()
                .ok_or("play which row of the hint list? e.g. `play 1`")?
                .parse::<usize>()
                .map_err(|_| "play takes a row number from the hint list".to_string())?;
            Ok(Cmd::PlayRow(n))
        }
        "keep" => {
            let n: Vec<usize> = rest
                .iter()
                .filter_map(|w| w.trim_matches(',').parse::<usize>().ok())
                .collect();
            match n.as_slice() {
                [a, b] => Ok(Cmd::Keep(*a, *b)),
                _ => Err("keep two of the four, by number: e.g. `keep 1 3`".into()),
            }
        }
        "yes" | "y" => Ok(Cmd::Yes),
        "no" | "n" => Ok(Cmd::No),
        "more" | "next" => Ok(Cmd::Scroll(1)),
        "back" | "prev" => Ok(Cmd::Scroll(-1)),
        "find" | "filter" => Ok(Cmd::Filter(rest.join(" "))),
        "board" | "gear" | "wheel" | "wheels" => Ok(Cmd::Board(
            (!rest.is_empty()).then(|| rest.join(" ")),
        )),
        "cards" | "card" | "c" => Ok(Cmd::Cards(
            (!rest.is_empty()).then(|| rest.join(" ")),
        )),
        "help" | "h" => Ok(Cmd::Help),
        "quit" | "q" | "exit" => Ok(Cmd::Quit),
        other => Err(format!(
            "{other:?} is not a command — `help` lists them; `place`, `take`, `undo` and `go` are most of it"
        )),
    }
}

/// A block cost as the letters on the card: `WWSG`, plus `!` for a skull.
fn blocks(cost: Bundle) -> String {
    let mut s = String::new();
    for r in Resource::BLOCKS {
        for _ in 0..cost[r.idx()] {
            s.push(r.letter());
        }
    }
    if cost[Resource::Skull.idx()] > 0 {
        s.push('!');
    }
    if s.is_empty() {
        s.push_str("free");
    }
    s
}

/// The move list the hint command fills in, as an empty starting point.
pub fn no_hint() -> Ranking {
    Ranking::default()
}

// ---- what the console is waiting for -----------------------------------

pub enum Mode {
    /// The opening draft: keep two of the four dealt tiles.
    Tiles([u8; 4]),
    /// Your turn.
    Turn(Box<Draft>),
    /// Your turn, and the gods have taken pity: one forced placement, and the
    /// only choice left is which of the cheapest spaces.
    Pity(Vec<Move>),
    /// You claimed the first player space and may roll the calendar twice.
    ExtraDay(PlayerId),
    /// Somebody else is thinking.
    Waiting,
    Over,
    /// Held by [`submit`] while it works on the mode it took out of the
    /// console. A handler that leaves this in place is saying "put mine back";
    /// one that assigns a mode of its own is saying "the turn moved on". That
    /// is the whole reason it exists: the alternative is holding `&mut
    /// con.mode` across calls that need `&mut con`.
    Taken,
}

impl Mode {
    pub fn yours(&self) -> bool {
        !matches!(self, Mode::Waiting | Mode::Over)
    }
}

/// A card, whichever deck it came from.
///
/// The two id spaces overlap — there is a building 7 and a monument 7 — so a
/// card is never named by a bare number anywhere it could be either.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CardRef {
    Building(BuildingId),
    Monument(MonumentId),
}

impl CardRef {
    fn cost(self) -> Bundle {
        match self {
            CardRef::Building(id) => crate::data::buildings::def(id).cost,
            CardRef::Monument(id) => crate::data::monuments::def(id).cost,
        }
    }

    fn colour(self) -> crate::ids::Color {
        match self {
            CardRef::Building(id) => crate::data::buildings::def(id).color,
            CardRef::Monument(id) => crate::data::monuments::def(id).color,
        }
    }

    fn tag(self) -> String {
        match self {
            CardRef::Building(id) => format!("b{}", id.0),
            CardRef::Monument(id) => format!("m{}", id.0),
        }
    }

    fn text(self) -> String {
        match self {
            CardRef::Building(id) => crate::ui::building_text(id),
            CardRef::Monument(id) => crate::ui::monument_text(id),
        }
    }

}

/// What is drawn over the pane.
pub enum Overlay {
    None,
    /// The command list.
    Help,
    /// Cards to read, and what asked for them.
    Cards { title: String, rows: Vec<CardRef> },
}

impl Overlay {
    fn is_none(&self) -> bool {
        matches!(self, Overlay::None)
    }
}

/// How the last message should read.
#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Plain,
    Good,
    Bad,
}

pub struct Console {
    pub you: PlayerId,
    pub mode: Mode,
    pub input: String,
    pub history: Vec<String>,
    /// Where `Up` has walked back to in `history`.
    pub hpos: Option<usize>,
    pub msg: (String, Tone),
    /// First row of a long option list that is on screen.
    pub scroll: usize,
    /// A substring the option list is narrowed to.
    ///
    /// Narrowing hides rows; it does **not** renumber them. Every option keeps
    /// its index in the worker's own list, so a number read off a filtered
    /// screen means the same thing after `find` is cleared — and `take
    /// tikal:5/3` means the same thing whether a filter is up or not.
    pub filter: String,
    /// What has happened, newest last. This is the only record of the agents'
    /// turns once the search pane is gone.
    pub log: Vec<String>,
    /// The advisor's answer to `hint`, if one has been asked for.
    pub hinted: bool,
    /// What is over the pane, if anything. Any key closes it.
    pub overlay: Overlay,
    pub started: Instant,
}

impl Console {
    /// A console for a person in seat `you`, at the opening draft.
    pub fn new(you: PlayerId, dealt: [u8; 4], greeting: String) -> Console {
        Console {
            you,
            mode: Mode::Tiles(dealt),
            input: String::new(),
            history: Vec::new(),
            hpos: None,
            msg: (greeting, Tone::Plain),
            scroll: 0,
            filter: String::new(),
            log: Vec::new(),
            hinted: false,
            overlay: Overlay::None,
            started: Instant::now(),
        }
    }

    /// The options on screen, and their displayed numbers.
    fn visible<'a>(&self, all: &'a [crate::effect::Choice], g: &crate::state::GameState) -> Vec<(usize, &'a crate::effect::Choice)> {
        let f = self.filter.to_ascii_lowercase();
        all.iter()
            .enumerate()
            .filter(|(_, c)| {
                f.is_empty() || describe(c, g).to_ascii_lowercase().contains(&f)
            })
            .collect()
    }

    pub fn say(&mut self, s: impl Into<String>, tone: Tone) {
        self.msg = (s.into(), tone);
    }

    pub fn note(&mut self, s: impl Into<String>) {
        let s = s.into();
        self.log.push(s);
        if self.log.len() > 200 {
            self.log.remove(0);
        }
    }

    pub fn spinner(&self) -> char {
        const FRAMES: [char; 8] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧'];
        FRAMES[(self.started.elapsed().as_millis() / 110) as usize % FRAMES.len()]
    }
}

// ---- the screen --------------------------------------------------------

impl crate::ui::BottomPane for Console {
    /// The `Thinking` display belongs to the pane while a search runs; it says
    /// what is happening and this console would only say "waiting".
    fn takes_pane(&self, app: &App) -> bool {
        app.thinking.is_none()
    }

    fn marked(&self, _app: &App) -> Option<Move> {
        match &self.mode {
            Mode::Turn(d) => d.partial(),
            _ => None,
        }
    }

    /// The whole table of cards takes the body; a card or two looked up does
    /// not, and neither does the command list.
    ///
    /// The line is drawn at four because that is what the bottom strip holds at
    /// the smallest terminal it is drawn on. Reading the twelve face-up cards
    /// is a pause and the board can wait for it; reading one card, or `place
    /// tikal`, is something you do *while* looking at the gear you are about to
    /// use, and covering the board for it would be taking away the thing the
    /// question is about.
    fn covers(&self, _app: &App) -> bool {
        match &self.overlay {
            Overlay::Cards { rows, .. } => rows.len() > 4,
            _ => false,
        }
    }

    fn pane(&self, f: &mut Frame, area: Rect, app: &App) {
        // One line at the top of the pane for the last thing said, so an error
        // is next to the thing it is about rather than on a status bar under
        // it. It costs a row and it is the row that gets read.
        let (top, body) = if self.msg.0.is_empty() {
            (None, area)
        } else {
            let v = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).split(area);
            (Some(v[0]), v[1])
        };
        if let Some(r) = top {
            let style = match self.msg.1 {
                Tone::Plain => crate::ui::label(),
                Tone::Good => Style::default().fg(Tc::LightGreen),
                Tone::Bad => Style::default().fg(Tc::LightRed),
            };
            f.render_widget(
                Paragraph::new(Span::styled(format!(" {}", self.msg.0), style)),
                r,
            );
        }

        match &self.overlay {
            Overlay::Help => return help_pane(f, body),
            Overlay::Cards { title, rows } => return cards_pane(f, body, title, rows),
            Overlay::None => {}
        }
        match &self.mode {
            Mode::Taken => {}
            Mode::Tiles(dealt) => tiles_pane(f, body, app, self, dealt),
            Mode::Turn(d) => match &d.pending {
                Some(_) => options_pane(f, body, self, d),
                None => turn_pane(f, body, app, self, d),
            },
            Mode::Pity(ms) => pity_pane(f, body, app, ms),
            Mode::ExtraDay(p) => extra_day_pane(f, body, app, *p),
            Mode::Waiting => log_pane(f, body, self, "Waiting"),
            Mode::Over => over_pane(f, body, app, self),
        }
    }

    fn line(&self, f: &mut Frame, area: Rect, app: &App) {
        let spans = if self.mode.yours() {
            vec![
                Span::styled(
                    " > ",
                    Style::default().fg(crate::ui::colour(app.game.state.players[self.you.idx()].color)),
                ),
                Span::raw(self.input.clone()),
                // A drawn cursor rather than a real one: the terminal cursor is
                // hidden on the alternate screen and turning it back on would
                // also park it wherever the last widget left it.
                Span::styled("▏", Style::default().add_modifier(Modifier::SLOW_BLINK)),
                Span::styled("   tab wheels · cards · help · undo · go", crate::ui::dim()),
            ]
        } else {
            let who = app.game.state.players[app.game.state.current.idx()].color;
            vec![Span::styled(
                format!(
                    " {} {who} is thinking — {}",
                    self.spinner(),
                    crate::ui::short_agent(app.agent_name())
                ),
                crate::ui::label(),
            )]
        };
        f.render_widget(Paragraph::new(Line::from(spans)), area);
    }
}

/// The opening draft.
fn tiles_pane(f: &mut Frame, area: Rect, app: &App, c: &Console, dealt: &[u8; 4]) {
    let mut lines = vec![Line::from(Span::styled(
        "Keep two of these four. Everything on them is yours before the first day.",
        crate::ui::label(),
    ))];
    for (i, id) in dealt.iter().enumerate() {
        let what: Vec<String> = TILES[*id as usize].iter().map(|e| e.to_string()).collect();
        lines.push(Line::from(vec![
            Span::styled(format!("  {}  ", i + 1), Style::default().add_modifier(Modifier::BOLD)),
            Span::styled(format!("tile {:>2}  ", id + 1), crate::ui::dim()),
            Span::raw(what.join(", ")),
        ]));
    }
    lines.push(Line::from(Span::styled(
        "  order matters where both tiles step the same temple: `keep 1 3` applies 1 first",
        crate::ui::dim(),
    )));
    let _ = app;
    let _ = c;
    f.render_widget(
        Paragraph::new(lines).block(crate::ui::boxed("Starting tiles — `keep 1 3`")),
        area,
    );
}

/// The move being assembled, and what is still on offer.
///
/// Three columns, because they answer three different questions and a person
/// mid-turn is asking all of them: what have I decided, where can a worker go
/// and what does it cost, and what are my workers standing on. The pane is
/// eight to sixteen rows, so a single column silently clipped the third.
fn turn_pane(f: &mut Frame, area: Rect, app: &App, c: &Console, d: &Draft) {
    let wide = area.width >= 108;
    let cols = if wide {
        Layout::horizontal([
            Constraint::Percentage(38),
            Constraint::Percentage(28),
            Constraint::Percentage(34),
        ])
        .split(area)
    } else {
        Layout::horizontal([Constraint::Percentage(46), Constraint::Percentage(54)]).split(area)
    };

    // What you have decided, and what it does to the position. The diff is the
    // viewer's own, computed the viewer's way: apply to a copy and compare.
    let mut lines: Vec<Line> = Vec::new();
    match d.partial() {
        Some(m) => {
            lines.push(Line::from(Span::styled(
                crate::ui::row_text(&m),
                Style::default().add_modifier(Modifier::BOLD),
            )));
            let mut after = *d.start();
            moves::apply_move(&mut after, d.p, &m);
            lines.extend(crate::ui::diff_lines(d.start(), &after));
        }
        None => {
            lines.push(Line::from(Span::styled(
                "nothing yet — `place <gear>` or `take <gear>`",
                crate::ui::dim(),
            )));
            if let Some(t) = d.beg {
                lines.push(Line::from(format!(
                    "begging on the {} temple: corn set to 3",
                    t.letter()
                )));
            }
        }
    }
    let corn = d.budget.saturating_sub(d.cost);
    f.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(crate::ui::boxed(&format!("Your move — {corn} corn left"))),
        cols[0],
    );

    // The two lookups a player makes before every turn, read off the live state
    // rather than off a remembered board: where a worker may enter and what
    // that costs *this* turn, and where their own workers are standing.
    let g = &d.probe;
    let extra = match d.partial() {
        Some(Move { kind: crate::moves::MoveKind::Place(v), .. }) => v.len() as u8,
        _ => 0,
    };
    let mut place: Vec<Line> = Vec::new();
    let room = cols[1].width.saturating_sub(2) as usize;
    for gear in Gear::ALL {
        let tag = short_gear(gear).chars().next().unwrap();
        let Some(pos) = g.lowest_free(gear) else {
            place.push(Line::from(Span::styled(format!(" {tag}    full"), crate::ui::dim())));
            continue;
        };
        let price = pos.0 + extra;
        let info = crate::ui::space_info(g, d.p, gear, pos);
        // Greyed when you cannot pay for it, so the affordable half of the
        // board is legible at a glance rather than by arithmetic.
        let afford = price <= corn;
        place.push(Line::from(vec![
            Span::styled(
                format!(" {tag}:{} {price:>2}c ", pos.0),
                if afford { Style::default() } else { crate::ui::dim() },
            ),
            Span::styled(
                crate::ui::fit(&info.label, room.saturating_sub(9)),
                if afford && info.live { Style::default() } else { crate::ui::dim() },
            ),
        ]));
    }
    if g.first_player_space.is_none() {
        place.push(Line::from(vec![
            Span::styled(
                format!(" fp  {extra:>2}c "),
                if extra <= corn { Style::default() } else { crate::ui::dim() },
            ),
            Span::styled(
                crate::ui::fit("first player + the pot", room.saturating_sub(9)),
                crate::ui::dim(),
            ),
        ]));
    }

    let mut take: Vec<Line> = Vec::new();
    let room = cols[cols.len() - 1].width.saturating_sub(2) as usize;
    let mine: Vec<(WorkerId, Gear, Pos)> = g
        .on_board(d.p)
        .filter_map(|w| g.loc(w).on_board().map(|(gr, ps)| (w, gr, ps)))
        .collect();
    if mine.is_empty() {
        take.push(Line::from(Span::styled(" none on the board", crate::ui::dim())));
    }
    for (_w, gear, pos) in mine {
        let info = crate::ui::space_info(g, d.p, gear, pos);
        let head = format!(
            " {}:{} {} ",
            short_gear(gear).chars().next().unwrap(),
            pos.0,
            crate::ui::lap_str(gear, pos, g.day)
        );
        let used = head.chars().count();
        take.push(Line::from(vec![
            Span::styled(head, Style::default()),
            Span::styled(
                crate::ui::fit(&info.label, room.saturating_sub(used)),
                if info.live { Style::default() } else { crate::ui::dim() },
            ),
        ]));
    }

    if wide {
        f.render_widget(Paragraph::new(place).block(crate::ui::boxed("Place")), cols[1]);
        f.render_widget(Paragraph::new(take).block(crate::ui::boxed("Take")), cols[2]);
    } else {
        // Narrow: the two lists stack, and whichever half of the turn is
        // already decided gets the room, because the other is no longer legal.
        let split = match d.half() {
            Half::Placing => [Constraint::Min(0), Constraint::Length(0)],
            Half::Retrieving => [Constraint::Length(0), Constraint::Min(0)],
            Half::Undecided => [Constraint::Percentage(55), Constraint::Percentage(45)],
        };
        let v = Layout::vertical(split).split(cols[1]);
        if v[0].height > 0 {
            f.render_widget(Paragraph::new(place).block(crate::ui::boxed("Place")), v[0]);
        }
        if v[1].height > 0 {
            f.render_widget(Paragraph::new(take).block(crate::ui::boxed("Take")), v[1]);
        }
    }
    let _ = (app, c);
}

/// Everything the worker in hand may do.
fn options_pane(f: &mut Frame, area: Rect, c: &Console, d: &Draft) {
    let pd = d.pending.as_ref().expect("options_pane without a pickup");
    let shown = c.visible(&pd.choices, &d.probe);
    let inner_h = (area.height.saturating_sub(2) as usize).max(1);
    let inner_w = area.width.saturating_sub(2) as usize;
    // Two columns wherever they fit: a free-choice space can offer well over a
    // thousand options, and a one-column list of those is eighty screens.
    let ncol = if inner_w >= 96 { 2 } else { 1 };
    let cw = inner_w / ncol;
    // `NNN  +12.3  ` — the number you type and the number it is sorted on.
    const GUTTER: usize = 4 + 7 + 2;
    let per = inner_h * ncol;
    let start = c.scroll.min(shown.len().saturating_sub(1));
    let page = &shown[start..(start + per).min(shown.len())];

    let mut lines: Vec<Line> = Vec::new();
    for r in 0..inner_h {
        let mut spans: Vec<Span> = Vec::new();
        for col in 0..ncol {
            let Some((i, choice)) = page.get(col * inner_h + r) else {
                continue;
            };
            let text = crate::ui::fit(&describe(choice, &d.probe), cw.saturating_sub(GUTTER));
            spans.push(Span::styled(
                format!("{i:>3} "),
                Style::default().fg(Tc::Cyan).add_modifier(Modifier::BOLD),
            ));
            spans.push(Span::styled(
                format!("{:>+6.1}  ", pd.scores.get(*i).copied().unwrap_or_default()),
                crate::ui::dim(),
            ));
            spans.push(Span::styled(
                format!("{text:<width$}", width = cw.saturating_sub(GUTTER)),
                if choice.is_skip() {
                    crate::ui::dim()
                } else {
                    Style::default()
                },
            ));
        }
        lines.push(Line::from(spans));
    }

    let more = shown.len().saturating_sub(start + page.len());
    let filtered = if c.filter.is_empty() {
        String::new()
    } else {
        format!(" · {} of {} match {:?}", shown.len(), pd.choices.len(), c.filter)
    };
    // Only offered once there is something to scroll or narrow: a space with
    // four options does not need to be told about paging.
    let tail = if more > 0 {
        format!(" · {more} more — `more`/PgDn, or `find <text>`")
    } else {
        String::new()
    };
    let title = format!(
        "w{} off {}:{} — {} option{}{filtered}{tail} · type a number",
        pd.w.0,
        pd.gear.name(),
        pd.pos.0,
        pd.choices.len(),
        if pd.choices.len() == 1 { "" } else { "s" },
    );
    f.render_widget(Paragraph::new(lines).block(crate::ui::boxed(&title)), area);
    // The column of numbers between the index and the text is the one thing on
    // this screen a reader could mistake for the game's own arithmetic.
    if area.height >= 3 {
        let r = Rect {
            x: area.x + 2,
            y: area.y + area.height - 1,
            width: area.width.saturating_sub(4),
            height: 1,
        };
        let long = " sorted best-first by one-ply margin, the number beside each; 0 is always do-nothing ";
        let short = " sorted by one-ply margin; 0 is do-nothing ";
        let note = if (r.width as usize) >= long.len() { long } else { short };
        f.render_widget(
            Paragraph::new(Span::styled(note, crate::ui::dim())),
            r,
        );
    }
}

fn pity_pane(f: &mut Frame, area: Rect, app: &App, ms: &[Move]) {
    let mut lines = vec![Line::from(Span::styled(
        "The gods take pity: you cannot afford anything and have nothing to retrieve.",
        crate::ui::label(),
    )),
    Line::from(Span::styled(
        "Place one worker on one of the cheapest free spaces and give the bank all your corn.",
        crate::ui::dim(),
    ))];
    for (i, m) in ms.iter().enumerate() {
        lines.push(Line::from(vec![
            Span::styled(format!("  {i:>2} "), Style::default().fg(Tc::Cyan)),
            Span::raw(crate::ui::row_text(m)),
        ]));
    }
    let _ = app;
    f.render_widget(Paragraph::new(lines).block(crate::ui::boxed("No move — type a number")), area);
}

fn extra_day_pane(f: &mut Frame, area: Rect, app: &App, p: PlayerId) {
    let g = &app.game.state;
    let mut one = *g;
    one.advance_days(1);
    let mut two = *g;
    two.spend_extra_day(p);
    two.advance_days(2);
    let mut lines = vec![
        Line::from(Span::styled(
            "You took the first player space. Roll the calendar two days instead of one?",
            Style::default().add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "It spends the tile for the rest of the game, and every worker on the board — yours and theirs — rides two spaces.",
            crate::ui::dim(),
        )),
        Line::from(Span::styled(format!("  no   day {} → {}", g.day, one.day), crate::ui::label())),
        Line::from(Span::styled(format!("  yes  day {} → {}", g.day, two.day), crate::ui::label())),
    ];
    lines.extend(crate::ui::diff_lines(&one, &two));
    f.render_widget(
        Paragraph::new(lines).wrap(Wrap { trim: false }).block(crate::ui::boxed("Extra day — `yes` or `no`")),
        area,
    );
}

fn log_pane(f: &mut Frame, area: Rect, c: &Console, title: &str) {
    let n = area.height.saturating_sub(2) as usize;
    let lines: Vec<Line> = c
        .log
        .iter()
        .rev()
        .take(n)
        .rev()
        .map(|s| Line::from(Span::raw(s.clone())))
        .collect();
    f.render_widget(Paragraph::new(lines).block(crate::ui::boxed(title)), area);
}

fn over_pane(f: &mut Frame, area: Rect, app: &App, c: &Console) {
    let scores = app.game.state.scores();
    let winners = app.game.state.winners();
    let mut lines: Vec<Line> = Vec::new();
    let mut order: Vec<PlayerId> = PlayerId::ALL.to_vec();
    order.sort_by_key(|p| -scores[p.idx()]);
    for p in order {
        let pl = &app.game.state.players[p.idx()];
        let won = winners.contains(&p);
        lines.push(Line::from(vec![
            Span::styled(
                format!("  {}{} ", pl.color, if p == c.you { " (you)" } else { "      " }),
                Style::default().fg(crate::ui::colour(pl.color)),
            ),
            Span::styled(
                format!("{:>4}", scores[p.idx()]),
                if won {
                    Style::default().add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                },
            ),
            Span::styled(
                if won { "  winner" } else { "" },
                Style::default().fg(Tc::LightGreen),
            ),
        ]));
    }
    lines.push(Line::from(Span::styled("  `quit` to leave", crate::ui::dim())));
    f.render_widget(Paragraph::new(lines).block(crate::ui::boxed("Final scores")), area);
}

/// The command list, over the pane rather than in the message line: it does not
/// fit on one line, and a person reading it wants the board still above it.
///
/// The pane is eight to sixteen rows. Fourteen entries do not fit in eight, and
/// clipping them loses the *tail* — `hint`, `find`, `quit` — which is exactly
/// what a reader opening this is looking for. So it columns where it can and
/// falls back to a shorter list where it cannot, rather than printing a long
/// list with the end cut off.
fn help_pane(f: &mut Frame, area: Rect) {
    // Each description is kept under forty columns: two of these sit side by
    // side on a 132-column screen, and one elided in the middle says less than
    // a shorter one that is whole.
    const FULL: [(&str, &str); 16] = [
        ("place <gear>...", "onto the lowest free space of each"),
        ("place tikal:1 t:2", "the same, with the space checked"),
        ("p y t u c", "palenque yaxchilan tikal uxmal chichen"),
        ("place first", "claim the marker, and the corn on it"),
        ("take <gear>[:pos]", "lift a worker; its options are listed"),
        ("3", "…and take option 3 of them"),
        ("take tikal:5/3", "both at once; chain with more pairs"),
        ("beg <temple>", "first of all: a step down, corn set to 3"),
        ("undo · clear", "back out the last step, or every step"),
        ("go", "play it. An empty line does the same"),
        ("tab · board tikal", "walk the Board panel through the wheels"),
        ("cards · cards b14", "what the face-up cards do, or one of them"),
        ("hint · play 2", "rank the position, then take a row"),
        ("find <text> · more", "narrow or scroll the list · PgDn/PgUp"),
        ("↑ ↓", "walk back through what you have typed"),
        ("quit", "leave. Ctrl-C does too"),
    ];
    // The six that are the whole game. Kept in the same order as their entries
    // above, so the short list reads as the long one with the middle removed.
    const SHORT: [usize; 7] = [0, 4, 5, 9, 11, 12, 15];

    let inner_h = (area.height.saturating_sub(2) as usize).max(1);
    let inner_w = area.width.saturating_sub(2) as usize;
    let ncol = if inner_w >= 110 { 2 } else { 1 };
    let rows: Vec<(&str, &str)> = if FULL.len().div_ceil(ncol) <= inner_h {
        FULL.to_vec()
    } else {
        SHORT.iter().map(|&i| FULL[i]).collect()
    };
    let short = rows.len() < FULL.len();
    let per = rows.len().div_ceil(ncol);
    let cw = inner_w / ncol;
    const KEY: usize = 20;

    let mut lines: Vec<Line> = Vec::new();
    for r in 0..per.min(inner_h) {
        let mut spans: Vec<Span> = Vec::new();
        for col in 0..ncol {
            let Some((k, v)) = rows.get(col * per + r) else {
                continue;
            };
            spans.push(Span::styled(
                format!("  {k:<width$}", width = KEY.min(cw)),
                Style::default().add_modifier(Modifier::BOLD),
            ));
            spans.push(Span::styled(
                format!(
                    "{:<width$}",
                    crate::ui::fit(v, cw.saturating_sub(KEY + 2)),
                    width = cw.saturating_sub(KEY + 2)
                ),
                crate::ui::label(),
            ));
        }
        lines.push(Line::from(spans));
    }
    let title = if short {
        "Commands — the rest are in `play --help` · any key closes this"
    } else {
        "Commands — any key closes this"
    };
    f.render_widget(Paragraph::new(lines).block(crate::ui::boxed(title)), area);
}

/// Which cards a `cards` line is asking about.
///
/// Face up by default, because that is the set you can actually buy this turn.
/// A named card is looked up in the whole deck, not in what is on the table:
/// the option list prints `build #14` and `monument #7`, and the point of being
/// able to look one up is to read the row in front of you.
fn cards_for(
    app: &App,
    you: PlayerId,
    what: Option<&str>,
) -> Result<(String, Vec<CardRef>), String> {
    let g = &app.game.state;
    let face_up = || -> Vec<CardRef> {
        g.face_up_buildings()
            .map(CardRef::Building)
            .chain(g.face_up_monuments().map(CardRef::Monument))
            .collect()
    };
    let Some(what) = what.map(|w| w.trim().to_ascii_lowercase()) else {
        return Ok(("Face up — what you can buy now".into(), face_up()));
    };

    if what == "mine" || what == "me" {
        let pl = &g.players[you.idx()];
        let rows: Vec<CardRef> = pl
            .building_ids()
            .map(CardRef::Building)
            .chain(pl.monument_ids().map(CardRef::Monument))
            .collect();
        if rows.is_empty() {
            return Err("you have not built anything yet".into());
        }
        return Ok((format!("Yours — {} card{}", rows.len(), plural(rows.len())), rows));
    }
    if what == "up" || what == "table" {
        return Ok(("Face up — what you can buy now".into(), face_up()));
    }

    // `b14`, `m7`, `#14`, or a bare number — which is only unambiguous above
    // thirteen, so below it both cards are shown and labelled rather than one
    // of them guessed at.
    let mut rows = Vec::new();
    for word in what.split_whitespace() {
        let w = word.trim_start_matches('#');
        let (kind, digits) = match w.chars().next() {
            Some('b') => (Some(true), &w[1..]),
            Some('m') => (Some(false), &w[1..]),
            _ => (None, w),
        };
        let n: u8 = digits
            .trim_start_matches('#')
            .parse()
            .map_err(|_| format!("{word:?} is not a card — try `cards b14`, `cards m7` or just `cards`"))?;
        let building = (1..=crate::data::buildings::N_BUILDINGS as u8).contains(&n);
        let monument = (1..=crate::data::monuments::N_MONUMENTS as u8).contains(&n);
        match kind {
            Some(true) if building => rows.push(CardRef::Building(BuildingId(n))),
            Some(true) => {
                return Err(format!(
                    "the buildings are #1..#{}",
                    crate::data::buildings::N_BUILDINGS
                ))
            }
            Some(false) if monument => rows.push(CardRef::Monument(MonumentId(n))),
            Some(false) => {
                return Err(format!(
                    "the monuments are #1..#{}",
                    crate::data::monuments::N_MONUMENTS
                ))
            }
            None => {
                if building {
                    rows.push(CardRef::Building(BuildingId(n)));
                }
                if monument {
                    rows.push(CardRef::Monument(MonumentId(n)));
                }
                if !building && !monument {
                    return Err(format!("there is no card #{n}"));
                }
            }
        }
    }
    Ok((format!("{} card{}", rows.len(), plural(rows.len())), rows))
}

fn plural(n: usize) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

/// What the cards do.
///
/// A building's text comes off its `Payoff`, which is the same value the
/// generator expands into the choices you are offered, so a card here cannot
/// describe something the game will not do. A monument's comes from its `what`,
/// which is prose — see `MonumentDef::what` for what holds it honest.
///
/// The colour is a word and not only a colour, because it is *scoring
/// information*: monuments 2, 4 and 5 pay four points per building and monument
/// of a named colour, so "red" is a fact about the card and not decoration on
/// it — and a reader who cannot tell the terminal's red from its yellow must
/// still be able to play those three.
fn cards_pane(f: &mut Frame, area: Rect, title: &str, rows: &[CardRef]) {
    let inner_h = (area.height.saturating_sub(2) as usize).max(1);
    let inner_w = area.width.saturating_sub(2) as usize;
    // `  b14  WWSG    yellow  ` before the text.
    const GUTTER: usize = 2 + 5 + 8 + 8;

    let buildings: Vec<CardRef> = rows.iter().copied().filter(|c| matches!(c, CardRef::Building(_))).collect();
    let monuments: Vec<CardRef> = rows.iter().copied().filter(|c| matches!(c, CardRef::Monument(_))).collect();
    // Two headings and a blank line between the groups, when both are present.
    let overhead = usize::from(!buildings.is_empty()) + usize::from(!monuments.is_empty()) * 2;
    let ncol = if inner_w >= 2 * (GUTTER + 36) && rows.len() + overhead > inner_h {
        2
    } else {
        1
    };
    let cw = inner_w / ncol;
    let text_room = cw.saturating_sub(GUTTER);

    let colour_word = |c: crate::ids::Color| match c {
        crate::ids::Color::Red => "red",
        crate::ids::Color::Green => "green",
        crate::ids::Color::Blue => "blue",
        crate::ids::Color::Yellow => "yellow",
    };
    let row = |card: CardRef| -> Vec<Span<'static>> {
        vec![
            Span::styled(
                format!("  {:<5}", card.tag()),
                Style::default().add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("{:<8}", crate::ui::cost_letters(card.cost())), Style::default()),
            Span::styled(
                format!("{:<8}", colour_word(card.colour())),
                Style::default().fg(crate::ui::colour(card.colour())),
            ),
            Span::styled(
                format!("{:<width$}", crate::ui::fit(&card.text(), text_room), width = text_room),
                Style::default(),
            ),
        ]
    };

    // Built as one flat list of lines, headings included, then dealt into
    // columns — so a group heading always travels with the rows under it.
    let mut flat: Vec<Vec<Span<'static>>> = Vec::new();
    let group = |heading: &str, cards: &[CardRef], flat: &mut Vec<Vec<Span<'static>>>| {
        if cards.is_empty() {
            return;
        }
        if !flat.is_empty() {
            flat.push(vec![Span::raw("")]);
        }
        flat.push(vec![Span::styled(format!(" {heading}"), crate::ui::label())]);
        flat.extend(cards.iter().map(|&c| row(c)));
    };
    group("Buildings — these pay as you build them", &buildings, &mut flat);
    group("Monuments — these pay once, when the game ends", &monuments, &mut flat);

    let per = flat.len().div_ceil(ncol).max(1);
    let mut lines: Vec<Line> = Vec::new();
    for r in 0..per.min(inner_h) {
        let mut spans: Vec<Span> = Vec::new();
        for col in 0..ncol {
            if let Some(v) = flat.get(col * per + r) {
                spans.extend(v.iter().cloned());
            }
        }
        lines.push(Line::from(spans));
    }
    let shown = per.min(inner_h) * ncol;
    if flat.len() > shown {
        lines.push(Line::from(Span::styled(
            format!(
                "  …{} more rows than fit — name the ones you want, e.g. `cards b14 m7`",
                flat.len() - shown
            ),
            crate::ui::dim(),
        )));
    }
    f.render_widget(
        Paragraph::new(lines).block(crate::ui::boxed(&format!(
            "{title} · `cards b14` or `cards m7` looks one up · `cards mine` · any key closes this"
        ))),
        area,
    );
}

fn short_gear(g: Gear) -> &'static str {
    match g {
        Gear::Palenque => "palenque",
        Gear::Yaxchilan => "yaxchilan",
        Gear::Tikal => "tikal",
        Gear::Uxmal => "uxmal",
        Gear::Chichen => "chichen",
    }
}

/// What [`submit`] wants the event loop to do next.
///
/// Anything that needs a thread is a variant here rather than a call: this
/// module decides what a line of input *means*, and the loop that owns the
/// worker threads decides how to pay for it. That is what lets a test drive a
/// whole game through `submit` without a terminal or a search in sight.
pub enum Flow {
    Go,
    Quit,
    /// Rank the position for the human. The loop starts the search.
    Hint,
}

pub fn recall(con: &mut Console, d: isize) {
    if con.history.is_empty() {
        return;
    }
    let n = con.history.len();
    con.hpos = match (con.hpos, d) {
        (None, -1) => Some(n - 1),
        (None, _) => None,
        (Some(i), -1) => Some(i.saturating_sub(1)),
        (Some(i), _) if i + 1 < n => Some(i + 1),
        (Some(_), _) => None,
    };
    con.input = con.hpos.map(|i| con.history[i].clone()).unwrap_or_default();
}

pub fn scroll(con: &mut Console, d: isize) {
    let step = 8isize;
    con.scroll = (con.scroll as isize + d * step).max(0) as usize;
}

// ---- one line of input -------------------------------------------------

pub fn submit(
    con: &mut Console,
    app: &mut App,
    line: &str,
    deal: crate::game::Deal,
    seed: u64,
    rng: &mut rand::rngs::StdRng,
) -> Flow {
    // Help is a pane, not a message: it does not fit on one line, and a person
    // reading it wants the board still on screen above it.
    if !con.overlay.is_none() {
        con.overlay = Overlay::None;
        if line.trim().is_empty() {
            return Flow::Go;
        }
    }
    let cmd = match parse(line) {
        Ok(c) => c,
        Err(e) => {
            con.say(e, Tone::Bad);
            return Flow::Go;
        }
    };

    match cmd {
        Cmd::Quit => return Flow::Quit,
        Cmd::Help => {
            con.overlay = Overlay::Help;
            con.say("", Tone::Plain);
            return Flow::Go;
        }
        Cmd::Board(which) => {
            board(con, app, which.as_deref());
            return Flow::Go;
        }
        Cmd::Cards(what) => {
            match cards_for(app, con.you, what.as_deref()) {
                Ok((title, rows)) => {
                    con.overlay = Overlay::Cards { title, rows };
                    con.say("", Tone::Plain);
                }
                Err(e) => con.say(e, Tone::Bad),
            }
            return Flow::Go;
        }
        Cmd::Scroll(d) => {
            scroll(con, d);
            return Flow::Go;
        }
        Cmd::Filter(f) => {
            con.filter = f;
            con.scroll = 0;
            con.say(
                if con.filter.is_empty() {
                    "showing every option again".to_string()
                } else {
                    format!("options matching {:?}", con.filter)
                },
                Tone::Plain,
            );
            return Flow::Go;
        }
        Cmd::Hint => {
            // Only from inside a turn. A ranking is a list of *moves*, and at
            // the tile draft, the extra-day prompt or somebody else's turn
            // there is no move list for you to be shown.
            if !matches!(con.mode, Mode::Turn(_)) {
                con.say("nothing to rank right now — `hint` is for your own turn", Tone::Bad);
                return Flow::Go;
            }
            return Flow::Hint;
        }
        _ => {}
    }

    // The mode comes out of the console for the duration, so a handler can hold
    // `&mut Draft` and still talk to the console. Whatever is left in
    // `con.mode` decides what happens next: `Mode::Taken` means "unchanged".
    let mut mode = std::mem::replace(&mut con.mode, Mode::Taken);
    match &mut mode {
        Mode::Taken => {}
        Mode::Over => con.say("the game is over — `quit`", Tone::Plain),

        Mode::Tiles(dealt) => match cmd {
            Cmd::Keep(a, b) => {
                let dealt = *dealt;
                match keep(dealt, a, b) {
                    Ok(pair) => {
                        app.game.keep_tiles(con.you, pair);
                        con.note(format!(
                            "{}  kept tiles {} and {}",
                            app.game.state.players[con.you.idx()].color,
                            pair[0] + 1,
                            pair[1] + 1
                        ));
                        // The seats after yours draft now, having seen your
                        // tiles land — the order `new_drafted_game` uses.
                        for p in PlayerId::ALL {
                            if p.idx() <= con.you.idx() {
                                continue;
                            }
                            let kept = match app.seats.of(p) {
                                Some(a) => a.draft(&app.game.state, p, deal[p.idx()], rng),
                                None => [deal[p.idx()][0], deal[p.idx()][1]],
                            };
                            app.game.keep_tiles(p, kept);
                        }
                        con.mode = Mode::Waiting;
                        con.say(format!("seed {seed} — good luck"), Tone::Good);
                    }
                    Err(e) => con.say(e, Tone::Bad),
                }
            }
            _ => con.say("keep two of the four first: e.g. `keep 1 3`", Tone::Bad),
        },

        Mode::ExtraDay(p) => {
            let p = *p;
            match cmd {
                Cmd::Yes | Cmd::No => {
                    let take = matches!(cmd, Cmd::Yes);
                    con.note(format!(
                        "{}  {} the extra day",
                        app.game.state.players[p.idx()].color,
                        if take { "took" } else { "declined" }
                    ));
                    finish_round(con, app, Some(p), take);
                    con.mode = Mode::Waiting;
                }
                _ => con.say("`yes` to roll the calendar two days, `no` for one", Tone::Bad),
            }
        }

        Mode::Pity(ms) => match cmd {
            Cmd::Pick(n) => match ms.get(n) {
                Some(m) => {
                    let m = m.clone();
                    commit(con, app, m, rng);
                }
                None => con.say(format!("there are {} of them, numbered from 0", ms.len()), Tone::Bad),
            },
            _ => con.say("pick one of the numbered spaces", Tone::Bad),
        },

        Mode::Waiting => con.say("not your turn yet", Tone::Plain),

        Mode::Turn(d) => {
            // Every one of these returns the sentence to print, so the console
            // never has to restate what the draft did — and cannot get it wrong.
            let out: Result<Option<String>, String> = match cmd {
                Cmd::Place(spots) => {
                    let mut last = None;
                    let mut err = None;
                    for s in spots {
                        match d.place(s) {
                            Ok(m) => last = Some(m),
                            Err(e) => {
                                err = Some(e);
                                break;
                            }
                        }
                    }
                    match err {
                        Some(e) => Err(e),
                        None => Ok(last),
                    }
                }
                Cmd::Take(list) => {
                    let mut last = None;
                    let mut err = None;
                    for (s, pick) in list {
                        let step = d.take(s).and_then(|m| match pick {
                            Some(n) => d.pick(n),
                            None => Ok(m),
                        });
                        match step {
                            Ok(m) => last = Some(m),
                            Err(e) => {
                                err = Some(e);
                                break;
                            }
                        }
                    }
                    con.scroll = 0;
                    match err {
                        Some(e) => Err(e),
                        None => Ok(last),
                    }
                }
                Cmd::Pick(n) => {
                    con.scroll = 0;
                    d.pick(n).map(Some)
                }
                Cmd::Beg(t) => d.beg(t).map(Some),
                Cmd::Undo => {
                    con.scroll = 0;
                    d.undo().map(Some)
                }
                Cmd::Clear => {
                    d.clear();
                    con.scroll = 0;
                    Ok(Some("cleared — nothing decided this turn".into()))
                }
                Cmd::Go => match d.finish() {
                    Ok(m) => {
                        commit(con, app, m, rng);
                        return Flow::Go;
                    }
                    Err(e) => Err(e),
                },
                Cmd::PlayRow(n) => {
                    let rows = app.rows();
                    match n.checked_sub(1).and_then(|i| rows.get(i)).map(|r| r.pick) {
                        Some(i) => match app.ranking.moves.get(i).map(|(m, _)| m.clone()) {
                            Some(m) => {
                                commit(con, app, m, rng);
                                return Flow::Go;
                            }
                            None => Err("that row is gone".into()),
                        },
                        None if rows.is_empty() => {
                            Err("no shortlist to play from — `hint` builds one".into())
                        }
                        None => Err(format!("the shortlist has rows 1..{}", rows.len())),
                    }
                }
                Cmd::Keep(..) | Cmd::Yes | Cmd::No => {
                    Err("that is not a question you are being asked".into())
                }
                Cmd::Hint
                | Cmd::Help
                | Cmd::Cards(_)
                | Cmd::Board(_)
                | Cmd::Quit
                | Cmd::Scroll(_)
                | Cmd::Filter(_) => unreachable!(),
            };
            match out {
                Ok(Some(m)) => con.say(m, Tone::Good),
                Ok(None) => {}
                Err(e) => con.say(e, Tone::Bad),
            }
        }
    }
    if matches!(con.mode, Mode::Taken) {
        con.mode = mode;
    }
    Flow::Go
}

/// Pin the Board panel to a gear, or step it on.
///
/// The panel already describes every space of *one* gear — what it pays, what
/// it costs, and whether you can use it right now — and there was no way to
/// choose which. `bin/tui` cycles it on `g`; here `g` is a letter you might be
/// typing, so this is a command and a key that is not a letter.
///
/// Unpinned, the panel follows the move you are assembling, which is the state
/// worth being able to get back to — so it is one of the stops on the cycle
/// rather than a separate command.
pub fn board(con: &mut Console, app: &mut App, which: Option<&str>) {
    match which {
        None => app.step_focus(),
        Some(w) => {
            let w = w.trim().to_ascii_lowercase();
            match w.as_str() {
                "off" | "auto" | "none" | "follow" => app.focus = None,
                "next" | "+" => app.step_focus_by(1),
                "back" | "prev" | "-" => app.step_focus_by(-1),
                _ => match gear_named(&w) {
                    Some(g) => app.focus = Some(g),
                    None => {
                        con.say(
                            format!(
                                "{w:?} is not a gear — palenque, yaxchilan, tikal, uxmal, chichen, or `board off`"
                            ),
                            Tone::Bad,
                        );
                        return;
                    }
                },
            }
        }
    }
    con.say(focus_note(app), Tone::Plain);
}

/// What the Board panel is showing, for the message line.
pub fn focus_note(app: &App) -> String {
    match app.focus {
        Some(g) => format!(
            "Board: {} — every space, what it pays and what it costs. Tab for the next wheel",
            g.name()
        ),
        None => "Board: following your move again — Tab pins a wheel".into(),
    }
}

/// The two tiles, by the numbers on screen, in the order they were named.
pub fn keep(dealt: [u8; 4], a: usize, b: usize) -> Result<[u8; 2], String> {
    if a == b {
        return Err("two different tiles: e.g. `keep 1 3`".into());
    }
    let pick = |n: usize| {
        (1..=4)
            .contains(&n)
            .then(|| dealt[n - 1])
            .ok_or_else(|| format!("the tiles are numbered 1..4, and {n} is not one of them"))
    };
    Ok([pick(a)?, pick(b)?])
}

/// Play your move and hand the turn on.
pub fn commit(con: &mut Console, app: &mut App, m: Move, rng: &mut rand::rngs::StdRng) {
    let p = con.you;
    let colour = app.game.state.players[p.idx()].color;
    con.note(format!("{colour}  {}", crate::ui::row_text(&m)));
    app.game.play(p, &m);
    app.ranking = no_hint();
    app.selected = 0;
    con.hinted = false;
    con.filter.clear();
    con.scroll = 0;
    con.mode = Mode::Waiting;
    con.say(format!("played {}", crate::ui::row_text(&m)), Tone::Good);
    advance_seat(con, app, rng);
}

// ---- round flow --------------------------------------------------------

/// Hand the turn to the next seat, closing the round out when it wraps.
///
/// This mirrors `record::play_game` rather than `Game::play_round`: that method
/// coin-flips the extra day, and the whole point of the prompt below is that
/// the decision is yours when you are the one who claimed the marker.
pub fn advance_seat(con: &mut Console, app: &mut App, rng: &mut rand::rngs::StdRng) {
    app.game.state.current = app.game.state.current.next(1);
    if app.game.state.current != app.game.state.first_player {
        return;
    }
    // `resolve_first_player` moves the marker, so the wrap has to be detected
    // against the old one — which is why this is checked before it is called.
    let claimer = app.game.resolve_first_player();
    if let Some(p) = claimer {
        if p != con.you {
            con.note(format!(
                "{}  took the first player space",
                app.game.state.players[p.idx()].color
            ));
        }
        if app.game.state.may_take_extra_day(p) {
            if p == con.you {
                con.mode = Mode::ExtraDay(p);
                return;
            }
            let (take, _) = app
                .seats
                .of(p)
                .map(|a| a.extra_day(&app.game.state, p, rng))
                .unwrap_or((false, None));
            finish_round(con, app, Some(p), take);
            return;
        }
    }
    finish_round(con, app, claimer, false);
}

pub fn finish_round(con: &mut Console, app: &mut App, claimer: Option<PlayerId>, take: bool) {
    let mut days = 1u8;
    if take {
        if let Some(p) = claimer {
            app.game.state.spend_extra_day(p);
            days = 2;
        }
    }
    app.game.state.advance_days(days);
    app.game.state.current = app.game.state.first_player;
    con.note(format!("— day {} —", app.game.state.day));
    if app.game.state.over {
        con.mode = Mode::Over;
    }
}


/// Open the next decision.
///
/// Returns the seat an *agent* must play, or `None` once the console owns the
/// turn. Split this way because the two halves cost differently: opening your
/// turn is a `Draft::new` and a `has_normal_move`, and opening theirs is a
/// search that has to go on a thread. The event loop owns the threads; this
/// owns what a turn *is*, so a test can drive a whole game without one.
pub fn open_turn(con: &mut Console, app: &mut App) -> Option<PlayerId> {
    if app.game.state.over {
        con.mode = Mode::Over;
        return None;
    }
    let p = app.game.state.current;
    if p != con.you {
        con.mode = Mode::Waiting;
        return Some(p);
    }
    // The pity rule is not a move you can assemble — it is one worker on one of
    // the cheapest free spaces, and the only decision left is which.
    con.mode = if moves::has_normal_move(&app.game.state, p) {
        Mode::Turn(Box::new(Draft::new(&app.game.state, p)))
    } else {
        Mode::Pity(moves::pity_moves(&app.game.state, p))
    };
    con.filter.clear();
    con.scroll = 0;
    con.say("your turn", Tone::Plain);
    None
}
