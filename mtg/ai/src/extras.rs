//! Extra arrays for logged self-play: `mtg-play extras --dir CHUNK [--threads N]`
//! replays the games of one `collect` directory and writes, into each shard
//! `sNN`, arrays aligned with its records:
//!
//! | file | type | shape |
//! |---|---|---|
//! | oracle.lib.u16 | u16 | N x 2 x 12: vocabulary ids of the next 12 cards of the mover's library, then of the opponent's, top first; 0 = none |
//! | tok.n.u16 | u16 | N: objects the mover can see |
//! | tok.id.u16 | u16 | sum(tok.n): vocabulary id |
//! | tok.f.i8 | i8 | sum(tok.n) x `TOK.len()`: the object's state |
//! | tok.act.i8 | i8 | sum(nlegal) x 2: for each legal action, the token it is about and its first target: what it targets, attacks or blocks (-1 none, -2 the mover, -3 the opponent) |
//! | tok.npair.u8 | u8 | sum(nlegal): creatures the action sends to attack or block |
//! | tok.pair.i8 | i8 | sum(tok.npair) x 2: each one's token, then what it attacks (-3 the opponent, or a token) or the token it blocks |
//!
//! `tok.*` holds what the seat sees (phase's filtered view); `oracle.*` is
//! hidden from both players and is for critics only. The replay recomputes
//! each record's observation and legal ids and stops at the first one that
//! differs from the shard, so the arrays cannot be misaligned.
//!
//! Logs made while targets were listed checked (before 2026-12-21) need
//! `MTG_CHECK_TARGETS=1`, as any replay of them does.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use engine::game::combat::AttackTarget;
use engine::game::game_object::{AttachTarget, GameObject};
use engine::game::object_reads::Reader;
use engine::types::ability::TargetRef;
use engine::types::actions::GameAction;
use engine::types::card_type::CoreType;
use engine::types::counter::CounterType;
use engine::types::identifiers::ObjectId;
use engine::types::zones::Zone;
use selfplay::cli::{die, Args};
use selfplay::game::Game;
use selfplay::records::read_game_log;

use crate::ctx::ctx;
use crate::play::{kw_head, PlayDecision, PlayGame};

pub const LIB: usize = 12;

/// Columns of `tok.f.i8`.
pub const TOK: [&str; 26] = [
    "zone (0 hand, 1 battlefield, 2 graveyard, 3 exile, 4 stack)",
    "mine (controller)",
    "owned by me",
    "tapped",
    "summoning sick",
    "power",
    "toughness",
    "damage",
    "+1/+1 counters",
    "-1/-1 counters",
    "other counters",
    "loyalty",
    "attacking",
    "blocked",
    "blocking",
    "token",
    "face down",
    "attached to (token index, -1 none, -2 the mover, -3 the opponent)",
    "blocks (token index of the attacker, -1 none)",
    "types (bits: creature, land, artifact, enchantment, planeswalker, instant, sorcery)",
    "keywords (bits: Flying FirstStrike DoubleStrike Deathtouch Lifelink Vigilance Trample)",
    "keywords (bits: Reach Haste Menace Defender Hexproof Indestructible Ward)",
    "mana value",
    "colours (bits WUBRG)",
    "place on the stack (1 = resolves next)",
    "can act (some legal action is about it)",
];

const TYPES: [CoreType; 7] =
    [CoreType::Creature, CoreType::Land, CoreType::Artifact, CoreType::Enchantment, CoreType::Planeswalker, CoreType::Instant, CoreType::Sorcery];
const KW: [[&str; 7]; 2] = [
    ["Flying", "FirstStrike", "DoubleStrike", "Deathtouch", "Lifelink", "Vigilance", "Trample"],
    ["Reach", "Haste", "Menace", "Defender", "Hexproof", "Indestructible", "Ward"],
];

fn i8c(n: i64) -> i8 {
    n.clamp(-127, 127) as i8
}

struct Tokens {
    ids: Vec<u16>,
    f: Vec<i8>,
    order: Vec<ObjectId>,
}

impl Tokens {
    fn index(&self, id: ObjectId) -> i8 {
        self.order.iter().position(|&o| o == id).filter(|&i| i < 127).map_or(-1, |i| i as i8)
    }
}

fn zone_code(d: &PlayDecision, o: &GameObject) -> Option<i8> {
    match o.zone {
        Zone::Hand if o.owner == d.me => Some(0),
        Zone::Battlefield => Some(1),
        Zone::Graveyard => Some(2),
        Zone::Exile => Some(3),
        Zone::Stack => Some(4),
        _ => None,
    }
}

fn tokens(d: &PlayDecision, acts: &[Option<ObjectId>]) -> Tokens {
    let v = &d.view;
    let me = d.me;
    let mut list: Vec<(i8, &GameObject)> = v.objects.values().filter_map(|o| Some((zone_code(d, o)?, o))).collect();
    // Abilities on the stack are listed by their source, which may be on the
    // battlefield already: the stack column then marks the source itself.
    list.sort_by_key(|(z, o)| (*z, o.controller != me, o.id.0));
    let mut t = Tokens { ids: Vec::new(), f: Vec::new(), order: list.iter().map(|(_, o)| o.id).collect() };
    let combat = v.combat.as_ref();
    for (z, o) in &list {
        t.ids.push(ctx().vocab.id(&o.name) as u16);
        let attacker = combat.and_then(|c| c.attackers.iter().find(|a| a.object_id == o.id));
        let blocks = combat.and_then(|c| c.blocker_to_attacker.get(&o.id));
        let (mut plus, mut minus, mut other) = (0i64, 0i64, 0i64);
        for (k, &n) in o.counters(Reader::Outside) {
            match k {
                CounterType::Plus1Plus1 => plus += i64::from(n),
                CounterType::Minus1Minus1 => minus += i64::from(n),
                _ => other += i64::from(n),
            }
        }
        let bits = |on: &dyn Fn(usize) -> bool| (0..7).filter(|&k| on(k)).fold(0i8, |a, k| a | (1 << k));
        let kws: Vec<String> = o.keywords.iter().map(kw_head).collect();
        let attached = match &o.attached_to {
            Some(AttachTarget::Object(h)) => t.index(*h),
            Some(AttachTarget::Player(p)) => if *p == me { -2 } else { -3 },
            None => -1,
        };
        let stack = v.stack.iter().rev().position(|e| e.source_id == o.id || e.id == o.id).map_or(0, |i| i + 1);
        t.f.extend([
            *z,
            i8::from(o.controller == me),
            i8::from(o.owner == me),
            i8::from(o.tapped),
            i8::from(o.summoning_sick),
            i8c(o.power(Reader::Outside).unwrap_or(0).into()),
            i8c(o.toughness(Reader::Outside).unwrap_or(0).into()),
            i8c(o.damage_marked(Reader::Outside).into()),
            i8c(plus),
            i8c(minus),
            i8c(other),
            i8c(o.loyalty(Reader::Outside).unwrap_or(0).into()),
            i8::from(attacker.is_some()),
            i8::from(attacker.is_some_and(|a| a.blocked)),
            i8::from(blocks.is_some()),
            i8::from(o.is_token),
            i8::from(o.face_down),
            attached,
            blocks.and_then(|a| a.first()).map_or(-1, |a| t.index(*a)),
            bits(&|k| o.card_types.core_types.contains(&TYPES[k])),
            bits(&|k| kws.iter().any(|w| w == KW[0][k])),
            bits(&|k| kws.iter().any(|w| w == KW[1][k])),
            i8c(i64::from(o.mana_cost.mana_value())),
            o.color.iter().fold(0i8, |a, c| a | (1 << (*c as i8).clamp(0, 6))),
            i8c(stack as i64),
            i8::from(acts.contains(&Some(o.id))),
        ]);
    }
    t
}

/// The creatures an attack or block declaration sends, each with what it
/// attacks or blocks.
fn pairs(d: &PlayDecision, t: &Tokens, action: &GameAction) -> Vec<[i8; 2]> {
    match action {
        GameAction::DeclareAttackers { attacks, .. } => attacks
            .iter()
            .map(|(a, on)| {
                let at = match on {
                    AttackTarget::Player(p) => if *p == d.me { -2 } else { -3 },
                    AttackTarget::Planeswalker(o) | AttackTarget::Battle(o) => t.index(*o),
                };
                [t.index(*a), at]
            })
            .collect(),
        GameAction::DeclareBlockers { assignments } => assignments.iter().map(|(b, a)| [t.index(*b), t.index(*a)]).collect(),
        _ => Vec::new(),
    }
}

fn target_index(d: &PlayDecision, t: &Tokens, action: &GameAction) -> i8 {
    if let Some(p) = pairs(d, t, action).first() {
        return p[1];
    }
    let target = match action {
        GameAction::ChooseTarget { target: Some(x) } => Some(x),
        GameAction::SelectTargets { targets } => targets.first(),
        _ => None,
    };
    match target {
        Some(TargetRef::Player(p)) => if *p == d.me { -2 } else { -3 },
        Some(TargetRef::Object(o)) => t.index(*o),
        None => -1,
    }
}

struct Out(PathBuf, [BufWriter<File>; 7]);

const FILES: [&str; 7] = ["oracle.lib.u16", "tok.n.u16", "tok.id.u16", "tok.f.i8", "tok.act.i8", "tok.npair.u8", "tok.pair.i8"];

/// Replay one thread's games against its shard. Returns the records written.
fn shard(dir: &Path, k: usize) -> Result<usize, String> {
    let e = |x: std::io::Error| format!("shard {k}: {x}");
    let spec = PlayGame::spec();
    let sdir = dir.join(format!("s{k:02}"));
    let games = read_game_log(&dir.join(format!("games-{k:02}.bin.zst")), spec.aux_names.len()).map_err(e)?;
    let obs = std::fs::read(sdir.join("obs.u8")).map_err(e)?;
    let u16s = |name: &str| -> Result<Vec<u16>, String> {
        Ok(std::fs::read(sdir.join(name)).map_err(e)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect())
    };
    let (nlegal, legal) = (u16s("nlegal.u16")?, u16s("legal.u16")?);
    let part = |f: &str| sdir.join(format!("{f}.part"));
    let mut out = Out(sdir.clone(), std::array::from_fn(|i| BufWriter::with_capacity(1 << 20, File::create(part(FILES[i])).expect("create"))));
    let (mut n, mut at) = (0usize, 0usize);
    let mut o = vec![0u8; spec.d_obs];
    let mut l: Vec<u16> = Vec::new();
    for (gi, lg) in games.iter().enumerate() {
        let mut g: PlayGame = lg.start();
        for (step, &a) in lg.actions.iter().enumerate() {
            let Some(_) = g.to_move() else { return Err(format!("shard {k} game {gi}: over before action {step}")) };
            l.clear();
            g.legal(&mut l);
            if !l.contains(&a) {
                return Err(format!("shard {k} game {gi}: action {step} is not legal"));
            }
            g.encode(&mut o);
            let d = g.decision();
            let same = nlegal.get(n) == Some(&(l.len() as u16)) && legal[at..at + l.len()] == l[..] && obs[n * spec.d_obs..(n + 1) * spec.d_obs] == o[..];
            let acts: Vec<&GameAction> = l.iter().map(|&id| &d.candidates[d.index_of(id).unwrap()].action).collect();
            let about: Vec<Option<ObjectId>> = acts.iter().map(|x| d.primary(x)).collect();
            let t = tokens(d, &about);
            let lib = g.next_cards(d.me, LIB);
            let act: Vec<i8> = acts.iter().zip(&about).flat_map(|(x, p)| [p.map_or(-1, |p| t.index(p)), target_index(d, &t, x)]).collect();
            let pair: Vec<Vec<[i8; 2]>> = acts.iter().map(|x| pairs(d, &t, x)).collect();
            g.apply(a);
            if g.last_refused() {
                continue; // no record was kept for it
            }
            if !same {
                return Err(format!("shard {k} game {gi} action {step}: the replayed decision differs from record {n}"));
            }
            for x in lib {
                out.1[0].write_all(&x.to_le_bytes()).map_err(e)?;
            }
            out.1[1].write_all(&(t.ids.len() as u16).to_le_bytes()).map_err(e)?;
            for x in &t.ids {
                out.1[2].write_all(&x.to_le_bytes()).map_err(e)?;
            }
            let bytes = |v: &[i8]| v.iter().map(|&x| x as u8).collect::<Vec<u8>>();
            out.1[3].write_all(&bytes(&t.f)).map_err(e)?;
            out.1[4].write_all(&bytes(&act)).map_err(e)?;
            for p in &pair {
                out.1[5].write_all(&[p.len() as u8]).map_err(e)?;
                out.1[6].write_all(&bytes(&p.concat())).map_err(e)?;
            }
            n += 1;
            at += l.len();
        }
    }
    if n != nlegal.len() {
        return Err(format!("shard {k}: replayed {n} records, the shard has {}", nlegal.len()));
    }
    for (i, f) in out.1.iter_mut().enumerate() {
        f.flush().map_err(e)?;
        std::fs::rename(part(FILES[i]), out.0.join(FILES[i])).map_err(e)?;
    }
    Ok(n)
}

pub fn main(args: &[String]) {
    let a = Args::parse(args);
    let dir = PathBuf::from(a.req("dir"));
    let threads: usize = a.num("threads", 6);
    let shards: Vec<usize> = (0..256).take_while(|k| dir.join(format!("s{k:02}")).is_dir()).collect();
    let todo: Vec<usize> = shards.into_iter().filter(|k| !dir.join(format!("s{k:02}")).join(FILES[FILES.len() - 1]).exists()).collect();
    let next = AtomicUsize::new(0);
    let failed = AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..threads.min(todo.len()) {
            std::thread::Builder::new().stack_size(selfplay::cli::STACK).spawn_scoped(sc, || loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(&k) = todo.get(i) else { break };
                match shard(&dir, k) {
                    Ok(n) => println!("{} s{k:02}: {n} records", dir.display()),
                    Err(err) => {
                        eprintln!("{}: {err}", dir.display());
                        failed.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }).expect("spawn");
        }
    });
    if failed.into_inner() > 0 {
        die("some shards could not be replayed");
    }
}
