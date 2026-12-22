//! What an option says, as inputs, whatever kind of decision it answers.
//!
//! The older inputs describe an option by its place in the list, its kind and
//! its first card. That leaves answers a net can only tell apart by place: two
//! lands, two modes, two targets of the same size. Here every card an answer
//! names and every plain value in it (yes or no, a mode, a colour, a number)
//! sets a few of the bytes, picked by a hash of the name or value: the same
//! answer always looks the same, wherever it stands. The state of the
//! permanents named (tapped, damaged, attacking) follows.

use engine::game::object_reads::Reader;
use engine::types::actions::GameAction;
use engine::types::game_state::GameState;
use engine::types::identifiers::ObjectId;
use engine::types::player::PlayerId;
use engine::types::zones::Zone;
use serde_json::Value;

/// Bytes of the cards named, and of the plain values.
pub const CARDS: usize = 32;
pub const VALUES: usize = 16;
const STATE: usize = 16;
/// Bytes of [`answer`].
pub const ANSWER: usize = CARDS + VALUES + STATE;

/// Sets a few bytes of `out` for `text`: one more at each of [`places`].
pub fn mark(out: &mut [u8], text: &str) {
    for i in places(text, out.len()) {
        out[i] = out[i].saturating_add(1);
    }
}

/// The four places (some may be the same) of `text` among `len` bytes.
pub fn places(text: &str, len: usize) -> [usize; 4] {
    // FNV-1a, then a byte per 5 bits.
    let mut h = text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    h ^= h >> 29;
    std::array::from_fn(|k| (h >> (8 * k)) as usize % len)
}

/// `b + n`, held to a byte.
pub fn add(b: &mut u8, n: i64) {
    *b = (i64::from(*b) + n).clamp(0, 255) as u8;
}

/// The plain values of an answer; `at` is where in it we are.
fn values(v: &Value, at: &str, ids: &[ObjectId], out: &mut [u8]) {
    match v {
        Value::Object(m) => m.iter().for_each(|(k, v)| values(v, k, ids, out)),
        Value::Array(a) => a.iter().enumerate().for_each(|(i, v)| match v {
            Value::Number(_) if at == "order" => values(v, &format!("{at}{i}"), ids, out),
            _ => values(v, at, ids, out),
        }),
        Value::Bool(b) => {
            add(&mut out[VALUES + if *b { 0 } else { 1 }], 1);
            mark(&mut out[..VALUES], &format!("{at}={b}"));
        }
        Value::Number(n) => {
            let index = at.contains("ind") || at.contains("order") || at == "value" || at == "count";
            let n = n.as_i64().unwrap_or(0);
            // Card numbers say nothing: the cards are described by name.
            if index || !ids.iter().any(|o| o.0 as i64 == n) {
                add(&mut out[VALUES + 2], n.max(0));
                mark(&mut out[..VALUES], &format!("{at}={n}"));
            }
        }
        Value::String(s) => mark(&mut out[..VALUES], &format!("{at}={s}")),
        Value::Null => {}
    }
}

/// The inputs of one option. `named` are the cards it is about.
pub fn answer(view: &GameState, me: PlayerId, action: &GameAction, named: &[ObjectId], declares: bool) -> [u8; ANSWER] {
    let mut out = [0u8; ANSWER];
    let (cards, rest) = out.split_at_mut(CARDS);
    if !declares {
        if let Ok(v) = serde_json::to_value(action) {
            values(&v, "", named, rest);
        }
    }
    // How much damage goes to which creature.
    if let GameAction::AssignCombatDamage { assignments, .. } | GameAction::AssignBlockerDamage { assignments, .. } = action {
        for (o, n) in assignments.iter().filter_map(|(id, n)| Some((view.objects.get(id)?, n))) {
            mark(cards, &format!("{} {:?} takes {n}", o.name, o.toughness(Reader::Outside)));
        }
    }
    let state = &mut rest[VALUES + 3..];
    for o in named.iter().filter_map(|id| view.objects.get(id)) {
        mark(cards, &o.name);
        let fights = |blocks: bool| {
            view.combat.as_ref().is_some_and(|c| if blocks { c.blocker_to_attacker.contains_key(&o.id) } else { c.attackers.iter().any(|a| a.object_id == o.id) })
        };
        let on = o.zone == Zone::Battlefield;
        let counters: i64 = o.counters(Reader::Outside).values().map(|&n| i64::from(n)).sum();
        let facts = [
            1,
            i64::from(on && o.tapped),
            i64::from(if on { o.controller } else { o.owner } == me),
            i64::from(on && fights(false)),
            i64::from(on && fights(true)),
            i64::from(on && o.summoning_sick),
            i64::from(o.damage_marked(Reader::Outside)),
            counters,
            o.attachments.len() as i64,
            i64::from(o.is_token),
            i64::from(o.zone == Zone::Stack),
            i64::from(o.zone == Zone::Graveyard),
        ];
        facts.iter().zip(state.iter_mut()).for_each(|(n, b)| add(b, *n));
    }
    out
}

pub fn scale() -> [f32; ANSWER] {
    let mut s = [1.0; ANSWER];
    let rest = CARDS + VALUES;
    // The number in the answer; damage and counters on the cards.
    for k in [2, 3 + 6, 3 + 7] {
        s[rest + k] = 0.25;
    }
    s
}
