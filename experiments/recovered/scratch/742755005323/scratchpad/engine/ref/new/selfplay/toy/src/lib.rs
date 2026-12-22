//! Toy: a tiny game layer, written as the template for a new game and as a
//! test that `selfplay` holds no assumptions from any one game.
//!
//! The rules engine and the layer are in one file here; a real game keeps
//! them apart (`brass/` engine, `brass/ai/` layer).
//!
//! Rules: 2–4 players, 6 turns each, a deck of cards worth 1..=5 (three of
//! each), hidden hands of 3. On your turn either
//! - play a card from your hand (score its value), then choose: draw a card
//!   from the deck, or skip the draw for +1 point; or
//! - roll a die (score 1..=6, but lose 2 if it shows 1).
//! Highest score wins. Chance covers both patterns in `selfplay::chance`:
//! the deck (without replacement) and the die (independent events).
//!
//! It also uses both optional inputs, so they stay tested: cards in hand go
//! in as sparse ids (`encode_sparse`; other hands as hidden sparse ids), and
//! each legal action has a few feature bytes (`action_features`).

use rand::rngs::SmallRng;
use rand::seq::SliceRandom;
use rand::Rng;
use selfplay::chance;
use selfplay::{Game, Spec};

const VALUES: usize = 5;
const COPIES: u32 = 3;
const HAND: usize = 3;
const TURNS: u8 = 6;
const MAXP: usize = 4;

// Action ids.
const PLAY: u16 = 0; // PLAY + value-1
const ROLL: u16 = VALUES as u16;
const DRAW: u16 = ROLL + 1;
const SKIP: u16 = ROLL + 2;
const N_ACTIONS: usize = SKIP as usize + 1;

#[derive(Clone, Debug)]
pub struct Toy {
    n: u8,
    deal: u64,
    hands: [[u8; VALUES]; MAXP],
    score: [i32; MAXP],
    turn: u8,
    to_act: u8,
    /// After playing a card: deciding draw/skip.
    pending_draw: bool,
    /// The deck in its fixed order, and how much has been drawn.
    deck: Vec<u32>,
    drawn: usize,
    rolls: u64,
}

impl Toy {
    fn draw(&mut self, p: usize) {
        if self.drawn < self.deck.len() {
            let c = self.deck[self.drawn] as usize;
            self.drawn += 1;
            self.hands[p][c] += 1;
        }
    }
    fn over(&self) -> bool {
        self.turn >= TURNS * self.n
    }
    fn end_turn(&mut self) {
        self.pending_draw = false;
        self.turn += 1;
        self.to_act = (self.to_act + 1) % self.n;
    }
    fn legal_raw(&self) -> Vec<u16> {
        if self.pending_draw {
            if self.drawn < self.deck.len() {
                return vec![DRAW, SKIP];
            }
            return vec![SKIP];
        }
        let mut v: Vec<u16> = (0..VALUES).filter(|&c| self.hands[self.to_act as usize][c] > 0).map(|c| PLAY + c as u16).collect();
        v.push(ROLL);
        v
    }
    fn apply_raw(&mut self, a: u16) {
        let p = self.to_act as usize;
        match a {
            DRAW => {
                self.draw(p);
                self.end_turn();
            }
            SKIP => {
                self.score[p] += 1;
                self.end_turn();
            }
            ROLL => {
                let d = chance::event_below(self.deal, chance::stream("die"), self.rolls, 6) as i32 + 1;
                self.rolls += 1;
                self.score[p] += if d == 1 { -2 } else { d };
                self.end_turn();
            }
            _ => {
                let c = (a - PLAY) as usize;
                assert!(self.hands[p][c] > 0);
                self.hands[p][c] -= 1;
                self.score[p] += c as i32 + 1;
                self.pending_draw = true;
            }
        }
    }
    fn unseen(&self, me: usize) -> [i32; VALUES] {
        // Cards the mover can't see: deck + other hands = total - own hand - played.
        let mut u = [COPIES as i32; VALUES];
        for c in 0..VALUES {
            u[c] -= self.hands[me][c] as i32;
        }
        // Played cards are public: total - all hands - deck remaining.
        let mut left = [0i32; VALUES];
        for &c in &self.deck[self.drawn..] {
            left[c as usize] += 1;
        }
        for c in 0..VALUES {
            let in_hands: i32 = (0..self.n as usize).map(|p| self.hands[p][c] as i32).sum();
            let played = COPIES as i32 - in_hands - left[c];
            u[c] -= played;
        }
        u
    }
}

impl Game for Toy {
    fn spec() -> Spec {
        let d_obs = 4 + MAXP + 2 * VALUES + 2 + MAXP;
        Spec {
            game: "toy".into(),
            rules_version: 1,
            encoder_version: 1,
            max_players: MAXP,
            d_obs,
            obs_scale: vec![0.1; d_obs],
            d_hidden: (MAXP - 1) * VALUES,
            hidden_scale: vec![0.5; (MAXP - 1) * VALUES],
            n_actions: N_ACTIONS,
            score_scale: 20.0,
            aux_names: vec![],
            kind_names: vec!["turn".into(), "draw_or_skip".into()],
            action_groups: vec![("roll".into(), vec![ROLL]), ("play".into(), (0..VALUES as u16).collect())],
            eval_opponent: "random".into(),
            n_sparse: 2 * VALUES,
            d_action: 5,
            action_scale: vec![1.0, 0.2, 1.0, 1.0, 1.0],
        }
    }

    fn new(n: u8, deal: u64) -> Self {
        let deck = chance::shuffled(&[COPIES; VALUES], deal, chance::stream("deck"));
        let mut g = Toy { n, deal, hands: [[0; VALUES]; MAXP], score: [0; MAXP], turn: 0, to_act: 0, pending_draw: false, deck, drawn: 0, rolls: 0 };
        for p in 0..n as usize {
            for _ in 0..HAND {
                g.draw(p);
            }
        }
        g
    }

    fn n_players(&self) -> u8 {
        self.n
    }

    fn to_move(&mut self) -> Option<u8> {
        loop {
            if self.over() {
                return None;
            }
            let l = self.legal_raw();
            if l.len() >= 2 {
                return Some(self.to_act);
            }
            self.apply_raw(l[0]);
        }
    }

    fn legal(&self, out: &mut Vec<u16>) {
        *out = self.legal_raw();
    }

    fn apply(&mut self, a: u16) {
        self.apply_raw(a);
    }

    fn encode(&self, o: &mut [u8]) {
        let me = self.to_act as usize;
        let n = self.n as usize;
        let mut k = 0;
        let mut put = |v: i32| {
            o[k] = v.clamp(0, 255) as u8;
            k += 1;
        };
        put(self.turn as i32);
        put(self.pending_draw as i32);
        put((self.deck.len() - self.drawn) as i32);
        put(n as i32);
        for r in 0..MAXP {
            put(if r < n { self.score[(me + r) % n] + 10 } else { 0 });
        }
        for c in 0..VALUES {
            put(self.hands[me][c] as i32);
        }
        let u = self.unseen(me);
        for c in 0..VALUES {
            put(u[c]);
        }
        put(self.rolls.min(255) as i32);
        put(0);
        for r in 0..MAXP {
            put(if r < n { self.hands[(me + r) % n].iter().map(|&x| x as i32).sum() } else { 0 });
        }
    }

    fn encode_hidden(&self, o: &mut [u8]) {
        let me = self.to_act as usize;
        let n = self.n as usize;
        for r in 1..MAXP {
            for c in 0..VALUES {
                o[(r - 1) * VALUES + c] = if r < n { self.hands[(me + r) % n][c] } else { 0 };
            }
        }
    }

    fn encode_sparse(&self, out: &mut Vec<u32>) {
        // One id per card in the mover's hand: 0..VALUES.
        let me = self.to_act as usize;
        for c in 0..VALUES {
            for _ in 0..self.hands[me][c] {
                out.push(c as u32);
            }
        }
    }

    fn encode_hidden_sparse(&self, out: &mut Vec<u32>) {
        // Cards in the other hands: VALUES..2*VALUES.
        for p in 0..self.n as usize {
            if p != self.to_act as usize {
                for c in 0..VALUES {
                    for _ in 0..self.hands[p][c] {
                        out.push((VALUES + c) as u32);
                    }
                }
            }
        }
    }

    fn action_features(&self, legal: &[u16], out: &mut [u8]) {
        // [is_play, card value, is_roll, is_draw, is_skip]
        for (i, &a) in legal.iter().enumerate() {
            let f = &mut out[i * 5..(i + 1) * 5];
            match a {
                ROLL => f[2] = 1,
                DRAW => f[3] = 1,
                SKIP => f[4] = 1,
                _ => {
                    f[0] = 1;
                    f[1] = (a - PLAY + 1) as u8;
                }
            }
        }
    }

    fn baseline(&self, out: &mut [f32]) {
        out.iter_mut().for_each(|x| *x = 0.0);
    }

    fn decision_kind(&self) -> u8 {
        self.pending_draw as u8
    }

    fn scores(&self) -> Vec<f32> {
        (0..self.n as usize).map(|p| self.score[p] as f32).collect()
    }

    fn aux(&self, _seat: u8, _out: &mut [f32]) {}

    fn determinize(&self, observer: u8, rng: &mut SmallRng) -> Self {
        // Pool the hidden cards (other hands + the rest of the deck) and redeal.
        let mut g = self.clone();
        let mut pool: Vec<u32> = self.deck[self.drawn..].to_vec();
        let mut sizes = [0usize; MAXP];
        for p in 0..self.n as usize {
            if p as u8 == observer {
                continue;
            }
            for c in 0..VALUES {
                for _ in 0..self.hands[p][c] {
                    pool.push(c as u32);
                }
            }
            sizes[p] = self.hands[p].iter().map(|&x| x as usize).sum();
            g.hands[p] = [0; VALUES];
        }
        pool.shuffle(rng);
        let mut it = pool.into_iter();
        for p in 0..self.n as usize {
            for _ in 0..sizes[p] {
                g.hands[p][it.next().unwrap() as usize] += 1;
            }
        }
        let rest: Vec<u32> = it.collect();
        g.deck = [self.deck[..self.drawn].to_vec(), rest].concat();
        // Future dice: a fresh stream.
        g.deal = rng.gen();
        g
    }

    fn action_name(&self, a: u16) -> String {
        match a {
            ROLL => "roll".into(),
            DRAW => "draw".into(),
            SKIP => "skip the draw (+1)".into(),
            _ => format!("play {}", a - PLAY + 1),
        }
    }
}
