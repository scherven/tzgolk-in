import re
p='my/src/check_encoder.rs'; s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)==n,(s.count(a),a); s=s.replace(a,b)
r("use crate::{from_phase, steps};","use crate::{bend, from_phase, steps};")
r("use mtg_ai::play::{combat_obs, PlayDecision, PlayGame, D_ACT, D_HIDDEN, D_OBS};","use mtg_ai::ctx::ctx;\nuse mtg_ai::play::{combat_obs, PlayDecision, PlayGame, D_ACT, D_HIDDEN, D_OBS, N_POS, N_SEM, SLOTS};")
r("""    if let (WaitingFor::AssignCombatDamage { trample,""","""    // A bent decision's options aren't an engine's list.
    if let (false, WaitingFor::AssignCombatDamage { trample,""")
r(""" = (&d.view.waiting_for, &o.view.ask.split) {
        let free""",""" = (bent, &d.view.waiting_for, &o.view.ask.split) {
        let free""")
r("fn differ(d: &PlayDecision, o: &Decision, a: &Bytes, b: &Bytes) -> Vec<String> {","fn differ(d: &PlayDecision, o: &Decision, a: &Bytes, b: &Bytes, bent: bool) -> Vec<String> {")
r("let wrong = differ(d, &o, &a, &b);","let wrong = differ(d, &o, &a, &b, false);\n        self.seen.add(&b, d);")
r("""/// Counts over all games.
#[derive(Default, serde::Serialize)]""","""/// Which values each input had in phase's decisions: a byte that was always the same
/// proves nothing about ours.
#[derive(Default)]
struct Seen {
    /// Per byte of the observation, a row and the critic's inputs, a bit per value.
    bytes: [Vec<[u128; 2]>; 3],
    /// Sparse ids by slot, action ids by kind (the last: by place).
    slots: [usize; SLOTS as usize],
    kinds: [usize; N_SEM + 1],
}

impl Seen {
    fn add(&mut self, b: &Bytes, d: &PlayDecision) {
        for (seen, (bytes, width)) in self.bytes.iter_mut().zip([(&b.obs, D_OBS), (&b.rows, D_ACT), (&b.hidden, D_HIDDEN)]) {
            seen.resize(width, [0; 2]);
            bytes.chunks(width).for_each(|r| r.iter().zip(&mut *seen).for_each(|(b, s)| s[usize::from(*b >> 7)] |= 1 << (b & 127)));
        }
        b.sparse.iter().chain(&b.hidden_sparse).for_each(|x| self.slots[(x % SLOTS) as usize] += 1);
        for id in d.ids.iter().filter(|x| **x != u16::MAX).map(|x| usize::from(*x)) {
            self.kinds[if id < N_POS { N_SEM } else { (id - N_POS) % N_SEM }] += 1;
        }
    }

    fn join(&mut self, other: Seen) {
        for (a, b) in self.bytes.iter_mut().zip(other.bytes) {
            a.resize(a.len().max(b.len()), [0; 2]);
            a.iter_mut().zip(b).for_each(|(a, b)| (0..2).for_each(|k| a[k] |= b[k]));
        }
        self.slots.iter_mut().zip(other.slots).for_each(|(a, b)| *a += b);
        self.kinds.iter_mut().zip(other.kinds).for_each(|(a, b)| *a += b);
    }

    /// Places with one value only, as "place" (always 0) or "place=value"; then the counts.
    fn report(&self) -> serde_json::Value {
        let same = |of: &Vec<[u128; 2]>| {
            let one = |(i, s): (usize, &[u128; 2])| {
                let value = if s[0] != 0 { s[0].trailing_zeros() } else { 128 + s[1].trailing_zeros() };
                (s[0].count_ones() + s[1].count_ones() == 1).then(|| if value == 0 { format!("{i}") } else { format!("{i}={value}") })
            };
            of.iter().enumerate().filter_map(one).collect::<Vec<_>>().join(" ")
        };
        serde_json::json!({"never_varied": {"obs": same(&self.bytes[0]), "row": same(&self.bytes[1]), "hidden": same(&self.bytes[2])}, "slots": self.slots, "kinds": self.kinds})
    }
}

/// Counts over all games.
#[derive(Default, serde::Serialize)]""")
r("""    /// Decisions with a difference.
    wrong: usize,""","""    /// Decisions compared with parts of their position changed (`bend.rs`), and those of
    /// them a view can't hold.
    bent: usize,
    bent_cant: BTreeMap<String, usize>,
    /// Decisions in which our rows, as a game writes them, are those of the same view
    /// with card numbers too large for an amount.
    as_in_game: usize,
    /// Decisions on which the floor's verdict, asked for again and put on by
    /// `Decision::judged`, left the options and advice phase's floor left.
    judged: usize,
    /// Those on which it didn't, since the engine had refused an option meanwhile.
    refused: usize,
    #[serde(skip)]
    seen: Seen,
    #[serde(skip)]
    seen_bent: Seen,
    /// Decisions with a difference.
    wrong: usize,""")
r("        self.wrong += t.wrong;","""        self.wrong += t.wrong;
        self.bent += t.bent;
        self.as_in_game += t.as_in_game;
        self.judged += t.judged;
        self.refused += t.refused;
        self.seen.join(t.seen);
        self.seen_bent.join(t.seen_bent);""")
r("(&mut self.cant, t.cant)]","(&mut self.cant, t.cant), (&mut self.bent_cant, t.bent_cant)]")
r("""    fn fail(&mut self, at: &str, wrong: Vec<String>) {""","""    /// The same decision with its position bent.
    fn compare_bent(&mut self, d: &PlayDecision, at: &str, rng: &mut SmallRng) {
        let Some(d) = bend::bent(d, rng) else { return };
        match ours(&d) {
            Ok(o) => {
                self.bent += 1;
                let (a, b) = (Bytes::of(&o), Bytes::of(&d));
                self.seen_bent.add(&b, &d);
                let wrong = differ(&d, &o, &a, &b, true);
                if !wrong.is_empty() {
                    self.fail(&format!("{at}, bent"), wrong);
                }
            }
            Err(No::Cant(why)) => *self.bent_cant.entry(why.split(':').take(if why.starts_with("unknown") { 2 } else { 1 }).collect::<String>()).or_default() += 1,
            Err(No::Wrong(why)) => self.fail(&format!("{at}, bent"), vec![why]),
        }
    }

    /// Our rows as a game writes them (`like_phase` off). phase has no such rows; but with
    /// card numbers no amount can reach it drops nothing, so ours must be the same then.
    fn compare_in_game(&mut self, o: &Decision, at: &str) {
        let mut v = View::clone(&o.view);
        v.each_id(&mut |id| id.0 += 1_000_000_000);
        let far = |x: ObjectId| ObjectId(x.0 + 1_000_000_000);
        let step = o.step.as_ref().map(|now| {
            let mut s = steps::start(&v).expect("the same creatures");
            while s.asked() != now.asked().map(far) {
                let x = s.asked().expect("a step not reached yet");
                let to = now.attacks().iter().find(|a| far(a.0) == x).map(|a| match a.1 {
                    AttackTarget::Planeswalker(w) => To::Attack(AttackTarget::Planeswalker(far(w))),
                    AttackTarget::Battle(w) => To::Attack(AttackTarget::Battle(far(w))),
                    p => To::Attack(p),
                });
                let to = to.or(now.blocks().iter().find(|b| far(b.0) == x).map(|b| To::Block(far(b.1)))).unwrap_or(To::Stay);
                s.choose(s.options().iter().position(|t| *t == to).expect("the same options"));
            }
            s
        });
        let mut there = Decision::new(Arc::new(v), o.mode, step);
        there.advice.clone_from(&o.advice);
        there.ids.clone_from(&o.ids);
        let here = Decision { like_phase: false, ..o.clone() };
        for like_phase in [false, true] {
            there.like_phase = like_phase;
            let (a, b) = (Bytes::of(&here), Bytes::of(&there));
            if a != b {
                self.fail(&format!("{at}, as in a game"), vec![format!("rows: {}", bytes(&a.rows, &b.rows, D_ACT)), format!("observation: {}", bytes(&a.obs, &b.obs, 0))]);
            }
        }
        self.as_in_game += 1;
    }

    /// The floor's verdict asked for again and put on our decision.
    fn compare_judged(&mut self, g: &PlayGame, d: &PlayDecision, o: &Decision, at: &str) {
        let verdict = g.verdict();
        let mut ours = Decision::new(Arc::clone(&o.view), o.mode, o.step.clone());
        ours.judged(&verdict);
        if ours.advice == d.advice && ours.ids == d.ids {
            self.judged += 1;
        } else if g.refused > 0 {
            self.refused += 1;
        } else {
            self.fail(&format!("{at}, judged"), vec![format!("{verdict:?}: ids {:?} | {:?}, advice {:?} | {:?}", ours.ids, d.ids, ours.advice, d.advice)]);
        }
    }

    fn fail(&mut self, at: &str, wrong: Vec<String>) {""")
# games
r("""/// One phase game; `each` sees every decision a seat is asked, with its number.
fn play(deal: u64, each""","""/// How a seat chooses.
#[derive(Clone, Copy, Debug)]
enum Style {
    /// This share of random moves; the others are the heuristic's best.
    Random(f64),
    /// Never passes or stays out if it can do anything else.
    Eager,
    /// Passes and stays out if it can: large hands, whole libraries.
    Idle,
    /// The kind of option it has taken least in this game.
    Curious,
    /// The heuristic's best of those the floor doesn't advise against.
    Advised,
}

/// Whether the option is to do nothing.
fn does_nothing(d: &PlayDecision, i: usize) -> bool {
    match &d.step {
        Some(_) => i == 0,
        None => matches!(d.candidates[i].action, GameAction::PassPriority | GameAction::CancelCast),
    }
}

/// Which games are played.
#[derive(Clone, Copy)]
struct Which {
    /// Other players than `players`: both seats of any style, in steps or with the floor.
    styles: bool,
    /// Decks of any cards of the format instead of those given.
    any_deck: bool,
    /// Every how many decisions one is bent (0: none).
    bend: usize,
}

/// The first games' players and decks: those of the golden file.
const PLAIN: Which = Which { styles: false, any_deck: false, bend: 0 };

fn styles(deal: u64) -> [(u8, Style); 2] {
    const ALL: [Style; 7] = [Style::Eager, Style::Curious, Style::Advised, Style::Random(0.3), Style::Idle, Style::Curious, Style::Eager];
    let mut rng = SmallRng::seed_from_u64(deal ^ 0x57E1);
    [0, 1].map(|_| (if rng.gen_bool(0.6) { combat::FLOOR } else { combat::STEPS }, ALL[rng.gen_range(0..ALL.len())]))
}

/// Forty cards: up to three colours of anything in the format, on average a third more
/// lands than a player would take, so that much gets cast.
fn any_deck(rng: &mut SmallRng) -> Arc<Vec<String>> {
    let c = ctx();
    let colours: Vec<usize> = (0..rng.gen_range(1..4)).map(|_| rng.gen_range(0..5)).collect();
    // Features 1 to 5: how many mana symbols of each colour.
    let fits: Vec<&String> = c.format.card_list.iter().filter(|n| !BASICS.contains(&n.as_str()) && (0..5).all(|k| c.vocab.feat(n)[1 + k] == 0 || colours.contains(&k))).collect();
    let spells = rng.gen_range(18..26);
    let mut deck: Vec<String> = (0..spells).map(|_| fits[rng.gen_range(0..fits.len())].clone()).collect();
    deck.extend((spells..40).map(|_| BASICS[colours[rng.gen_range(0..colours.len())]].to_string()));
    Arc::new(deck)
}

/// One phase game; `each` sees every decision a seat is asked, with its number.
fn play(deal: u64, which: Which, each""")
r("""    let mut g = PlayGame::new(2, deal);
    let who = players(deal);
    (0..2)""","""    let mut g = if which.any_deck {
        let mut rng = SmallRng::seed_from_u64(deal ^ 0xDEC5);
        PlayGame::with_decks([any_deck(&mut rng), any_deck(&mut rng)], deal)
    } else {
        PlayGame::new(2, deal)
    };
    let who = if which.styles { styles(deal) } else { players(deal).map(|(mode, share)| (mode, Style::Random(share))) };
    let mut taken: HashMap<String, usize> = HashMap::new();
    (0..2)""")
r("""        let i = if rng.gen_bool(who[usize::from(seat)].1) {
            live[rng.gen_range(0..live.len())]
        } else {
            live.iter().copied().rev().max_by(|&a, &b| d.heuristic[a].total_cmp(&d.heuristic[b])).expect("an option")
        };""","""        let best = |of: &[usize]| of.iter().copied().rev().max_by(|&a, &b| d.heuristic[a].total_cmp(&d.heuristic[b])).expect("an option");
        let of = |keep: &dyn Fn(usize) -> bool| {
            let some: Vec<usize> = live.iter().copied().filter(|&i| keep(i)).collect();
            if some.is_empty() { live.clone() } else { some }
        };
        let i = match who[usize::from(seat)].1 {
            Style::Random(share) if rng.gen_bool(share) => live[rng.gen_range(0..live.len())],
            Style::Random(_) => best(&live),
            Style::Eager => {
                let some = of(&|i| !does_nothing(d, i));
                some[rng.gen_range(0..some.len())]
            }
            Style::Idle => {
                let some = if rng.gen_bool(0.05) { live.clone() } else { of(&|i| does_nothing(d, i)) };
                some[rng.gen_range(0..some.len())]
            }
            Style::Advised => best(&of(&|i| d.advice.get(i).is_none_or(Option::is_none))),
            Style::Curious => {
                // By its kind and, for what a card does, the card.
                let name = |i: usize| match &d.step {
                    Some(s) => format!("{:?}", (s.is_block(), i.min(3))),
                    None => {
                        let a = &d.candidates[i].action;
                        let card = a.related_object_ids().first().and_then(|o| d.view.objects.get(o)).map(|o| o.name.clone());
                        format!("{:.12?} {card:?}", format!("{a:?}"))
                    }
                };
                let some: Vec<(usize, String)> = live.iter().map(|&i| (i, name(i))).collect();
                let (i, n) = some.iter().min_by_key(|(i, n)| (taken.get(n).copied().unwrap_or(0), *i)).expect("an option");
                *taken.entry(n.clone()).or_default() += 1;
                *i
            }
        };""")
r("fn compare_game(deal: u64) -> Tally {","fn compare_game(deal: u64, which: Which) -> Tally {")
r("    play(deal, &mut |g, d, k, rng| {","""    // Its own numbers, so that bending changes no game.
    let mut bender = SmallRng::seed_from_u64(deal ^ 0xBE9D);
    play(deal, which, &mut |g, d, k, rng| {""")
r("        let Some(mut o) = t.compare(d, &at) else { return };","""        if which.bend > 0 && k % which.bend == 0 {
            t.compare_bent(d, &at, &mut bender);
        }
        let Some(mut o) = t.compare(d, &at) else { return };
        if k % 4 == 1 {
            t.compare_in_game(&o, &at);
        }
        if d.mode == combat::FLOOR && k % 8 == 2 {
            t.compare_judged(g, d, &o, &at);
        }""")
r("        play(deal, &mut |_, d, k, rng| {","        play(deal, PLAIN, &mut |_, d, k, rng| {")
r("""/// `check encoder --games N [--seed S] [--threads T]`. Counts""","""/// `check encoder --games N [--seed S] [--threads T] [--styles 1] [--any-deck 1] [--bend K]`:
/// `Which` says what the last three do. Counts""")
r("""    let [games, seed, threads] = numbers(args, [("games", 2000), ("seed", 0), ("threads", 3)]);
    let mut total""","""    let [games, seed, threads, styles, any_deck, bend] = numbers(args, [("games", 2000), ("seed", 0), ("threads", 3), ("styles", 0), ("any-deck", 0), ("bend", 4)]);
    let which = Which { styles: styles > 0, any_deck: any_deck > 0, bend: bend as usize };
    let mut total""")
r("in_parallel(seed, games, threads, compare_game, |_,","in_parallel(seed, games, threads, |deal| compare_game(deal, which), |_,")
r("""        v.to_string()
    };""","""        (v["seen"], v["seen_bent"]) = (t.seen.report(), t.seen_bent.report());
        v.to_string()
    };""")
r("use engine::types::game_state::","use engine::types::actions::GameAction;\nuse engine::types::game_state::")
r("use mtg_ai::play::{combat","use mtg_room::vocab::BASICS;\nuse mtg_ai::play::{combat")
open(p,'w').write(s)
p='my/src/lib.rs'; s=open(p).read(); s=s.replace("pub mod answers;","pub mod answers;\npub mod bend;"); open(p,'w').write(s)
p='my/src/view.rs'; s=open(p).read(); s=s.replace("    fn each_id(&mut self","    pub(crate) fn each_id(&mut self"); open(p,'w').write(s)
