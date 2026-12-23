//! What an option says, as 64 inputs: `mtg_ai::answers::answer` from an [`Act`]
//! and a [`View`] (inputs.md 6.4). `mark`, `places` and `add` are shared; for
//! names `Name::marks` holds the places, and for texts that never change
//! ("type=CastSpell", "accept=true") the hash is worked out when this is compiled:
//! this runs per option of every decision, without `format!` but for damage splits.
//!
//! [`walk`] is the one place that knows which values an option has: [`answer`]
//! writes them as bytes, [`values`] as text.

use mtg_ai::answers::{add, mark, ANSWER, CARDS, VALUES};

use crate::act::{Act, Tgt, Val};
use crate::view::{Id, View, Zone};

/// A text's hash so far (FNV-1a, 64 bits, as `mtg_ai::answers::places`).
#[derive(Clone, Copy)]
struct Hash(u64);

impl Hash {
    const fn of(text: &str) -> Hash {
        Hash(0xcbf2_9ce4_8422_2325).then(text.as_bytes())
    }

    const fn then(self, bytes: &[u8]) -> Hash {
        let (mut h, mut i) = (self.0, 0);
        while i < bytes.len() {
            h = (h ^ bytes[i] as u64).wrapping_mul(0x100_0000_01b3);
            i += 1;
        }
        Hash(h)
    }

    /// The number as it is printed.
    fn number(self, n: i64) -> Hash {
        let (mut digits, mut at, mut left) = ([0u8; 20], 20, n.unsigned_abs());
        loop {
            at -= 1;
            digits[at] = b'0' + (left % 10) as u8;
            left /= 10;
            if left == 0 {
                break;
            }
        }
        if n < 0 {
            at -= 1;
            digits[at] = b'-';
        }
        self.then(&digits[at..])
    }

    /// `mark(values, text)` for the text hashed.
    fn mark(self, values: &mut [u8]) {
        let h = self.0 ^ self.0 >> 29;
        for k in 0..4 {
            let i = (h >> (8 * k)) as usize % VALUES;
            values[i] = values[i].saturating_add(1);
        }
    }
}

/// A whole "key=text" that never changes.
struct Word {
    text: &'static str,
    hash: Hash,
}

const fn word(text: &'static str) -> Word {
    Word { text, hash: Hash::of(text) }
}

/// The key a number stands under.
struct Key {
    text: &'static str,
    /// Of "key=".
    hash: Hash,
    /// phase writes the number even if it equals the id of a card named.
    index: bool,
}

const fn key(text: &'static str) -> Key {
    Key { text, hash: Hash::of(text).then(b"="), index: is_index(text) }
}

/// Whether numbers under this key are never taken for a card's id: it has "ind"
/// or "order" in it, or is "value" or "count".
pub(crate) const fn is_index(key: &str) -> bool {
    let b = key.as_bytes();
    has(b, b"ind") || has(b, b"order") || b.len() == 5 && (has(b, b"value") || has(b, b"count"))
}

const fn has(text: &[u8], part: &[u8]) -> bool {
    let mut at = 0;
    while at + part.len() <= text.len() {
        let mut k = 0;
        while k < part.len() && text[at + k] == part[k] {
            k += 1;
        }
        if k == part.len() {
            return true;
        }
        at += 1;
    }
    false
}

/// Who takes the values of an option.
trait Sink {
    fn word(&mut self, w: &'static Word);
    fn number(&mut self, k: &'static Key, n: u32);
    /// "order{i}={n}".
    fn place(&mut self, i: usize, n: u32);
    /// "key=text", the text only known at run time.
    fn text(&mut self, key: &str, text: &str);
    /// A number under a key only known at run time.
    fn other_number(&mut self, key: &str, n: i64);
    /// Counts a yes or a no (its text is a [`Word`] of its own).
    fn answers(&mut self, yes: bool);
}

/// The words of a yes or no question.
macro_rules! yes_no {
    ($out:expr, $b:expr, $key:literal) => {{
        $out.answers($b);
        $out.word(if $b { const { &word(concat!($key, "=true")) } } else { const { &word(concat!($key, "=false")) } });
    }};
}

macro_rules! words {
    ($out:expr, $($text:expr),+) => {{ $( $out.word(const { &word($text) }); )+ }};
}

macro_rules! number {
    ($out:expr, $key:literal, $n:expr) => {
        $out.number(const { &key($key) }, $n)
    };
}

/// Every value of the option, in the order of phase's JSON (each variant's are in
/// its comment in `act.rs`).
fn walk(act: &Act, out: &mut impl Sink) {
    let player = |t: &Tgt, out: &mut dyn FnMut(u32)| {
        if let Tgt::Player(p) = t {
            out((*p).into());
        }
    };
    match act {
        Act::Pass => words!(out, "type=PassPriority"),
        Act::PlayLand(_) => words!(out, "type=PlayLand"),
        Act::Cast(_) => words!(out, "type=CastSpell", "type=Auto"),
        Act::Foretell(_) => words!(out, "type=Foretell"),
        Act::Activate { index, .. } => {
            words!(out, "type=ActivateAbility");
            number!(out, "ability_index", *index);
        }
        Act::Mulligan { again: false } => words!(out, "type=MulliganDecision", "type=Keep"),
        Act::Mulligan { again: true } => words!(out, "type=MulliganDecision", "type=Mulligan"),
        Act::Select(_) => words!(out, "type=SelectCards"),
        Act::Targets(t) => {
            words!(out, "type=SelectTargets");
            t.iter().for_each(|t| player(t, &mut |p| number!(out, "Player", p)));
        }
        Act::Target(t) => {
            words!(out, "type=ChooseTarget");
            t.iter().for_each(|t| player(t, &mut |p| number!(out, "Player", p)));
        }
        Act::Replacement(n) => {
            words!(out, "type=ChooseReplacement");
            number!(out, "index", *n);
        }
        Act::OrderTriggers(order) => {
            words!(out, "type=OrderTriggers");
            order.iter().enumerate().for_each(|(i, n)| out.place(i, *n));
        }
        Act::Cancel => words!(out, "type=CancelCast"),
        Act::Crew { .. } => words!(out, "type=CrewVehicle"),
        Act::Station { .. } => words!(out, "type=ActivateStation"),
        Act::Saddle { .. } => words!(out, "type=SaddleMount"),
        Act::FaceDown(_) => words!(out, "type=PlayFaceDown"),
        Act::TurnFaceUp(_) => {
            words!(out, "type=TurnFaceUp");
            number!(out, "x", 0);
        }
        Act::StartingPlayer(p) => {
            words!(out, "type=ChooseStartingPlayer");
            number!(out, "player", u32::from(*p));
        }
        Act::Named(t) => {
            words!(out, "type=ChooseOption");
            out.text("choice", t.0);
        }
        Act::Branch(n) => {
            words!(out, "type=ChooseBranch");
            number!(out, "index", *n);
        }
        Act::Modes(m) => {
            words!(out, "type=SelectModes");
            m.iter().for_each(|n| number!(out, "indices", *n));
        }
        Act::OptionalCost(n) => {
            words!(out, "type=DecideOptionalCost");
            number!(out, "index", *n);
        }
        Act::AdventureFace(b) => {
            words!(out, "type=ChooseAdventureFace");
            yes_no!(out, *b, "creature");
        }
        Act::ModalFace(b) => {
            words!(out, "type=ChooseModalFace");
            yes_no!(out, *b, "back_face");
        }
        Act::AlternativeCast(false) => words!(out, "type=ChooseAlternativeCast", "type=Normal"),
        Act::AlternativeCast(true) => words!(out, "type=ChooseAlternativeCast", "type=Alternative"),
        Act::CastVariant(n) => {
            words!(out, "type=ChooseCastingVariant");
            number!(out, "index", *n);
        }
        Act::Optional(b) => {
            words!(out, "type=DecideOptionalEffect");
            yes_no!(out, *b, "accept");
        }
        Act::PayUnless(b) => {
            words!(out, "type=PayUnlessCost");
            yes_no!(out, *b, "pay");
        }
        Act::UnlessBranch(None) => words!(out, "type=ChooseUnlessCostBranch", "type=Decline"),
        Act::UnlessBranch(Some(n)) => {
            words!(out, "type=ChooseUnlessCostBranch", "type=Pay");
            number!(out, "index", *n);
        }
        Act::Unlock { right: false, .. } => words!(out, "type=UnlockRoomDoor", "door=Left"),
        Act::Unlock { right: true, .. } => words!(out, "type=UnlockRoomDoor", "door=Right"),
        Act::FreeCast(_) => words!(out, "type=FreeCastWindowChoice"),
        Act::TopOrBottom(b) => {
            words!(out, "type=ChooseTopOrBottom");
            yes_no!(out, *b, "top");
        }
        Act::Legend(_) => words!(out, "type=ChooseLegend"),
        Act::Damage { unblocked, to, trample } => {
            words!(out, "type=AssignCombatDamage");
            out.word(if *unblocked { const { &word("mode=AsThoughUnblocked") } } else { const { &word("mode=Normal") } });
            to.iter().for_each(|(_, n)| number!(out, "assignments", *n));
            number!(out, "trample_damage", *trample);
            number!(out, "controller_damage", 0);
        }
        Act::BlockerDamage(to) => {
            words!(out, "type=AssignBlockerDamage");
            to.iter().for_each(|(_, n)| number!(out, "assignments", *n));
        }
        Act::Distribute(to) => {
            words!(out, "type=DistributeAmong");
            for (t, n) in to {
                player(t, &mut |p| number!(out, "Player", p));
                number!(out, "distribution", *n);
            }
        }
        Act::X(n) => {
            words!(out, "type=ChooseX");
            number!(out, "value", *n);
        }
        Act::ManaColor(c) => {
            words!(out, "type=ChooseManaColor", "type=SingleColor");
            out.word(match c {
                0 => const { &word("data=White") },
                1 => const { &word("data=Blue") },
                2 => const { &word("data=Black") },
                3 => const { &word("data=Red") },
                4 => const { &word("data=Green") },
                _ => panic!("no colour {c}"),
            });
            number!(out, "count", 1);
        }
        Act::Other(o) => {
            out.text("type", o.kind.0);
            for v in &o.values {
                match v {
                    Val::Bool(at, b) => {
                        out.answers(*b);
                        out.text(at.0, if *b { "true" } else { "false" });
                    }
                    Val::Num(at, n) => out.other_number(at.0, *n),
                    Val::Text(at, t) => out.text(at.0, t.0),
                }
            }
        }
    }
}

/// The values an option marks: "key=text" strings, the numbers added, yes and no.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Values {
    pub marks: Vec<String>,
    pub number: i64,
    pub yes: i64,
    pub no: i64,
}

/// In words, for tests and debugging; `answer` doesn't call it.
pub fn values(act: &Act) -> Values {
    let mut out = Values::default();
    walk(act, &mut out);
    out
}

impl Sink for Values {
    fn word(&mut self, w: &'static Word) {
        self.marks.push(w.text.into());
    }

    fn number(&mut self, k: &'static Key, n: u32) {
        self.other_number(k.text, n.into());
    }

    fn place(&mut self, i: usize, n: u32) {
        self.other_number(&format!("order{i}"), n.into());
    }

    fn text(&mut self, key: &str, text: &str) {
        self.marks.push(format!("{key}={text}"));
    }

    fn other_number(&mut self, key: &str, n: i64) {
        self.marks.push(format!("{key}={n}"));
        self.number += n.max(0);
    }

    fn answers(&mut self, yes: bool) {
        *if yes { &mut self.yes } else { &mut self.no } += 1;
    }
}

/// The value and state bytes of an option.
struct Bytes<'a> {
    /// `VALUES` bytes, then yes, no and number.
    out: &'a mut [u8],
    /// Card ids whose numbers are left out, as phase does; empty in a game.
    ids: &'a [Id],
}

impl Bytes<'_> {
    fn write(&mut self, hash: Hash, n: i64, index: bool) {
        if index || !self.ids.iter().any(|id| i64::from(id.0) == n) {
            add(&mut self.out[VALUES + 2], n.max(0));
            hash.number(n).mark(&mut self.out[..VALUES]);
        }
    }
}

impl Sink for Bytes<'_> {
    fn word(&mut self, w: &'static Word) {
        w.hash.mark(&mut self.out[..VALUES]);
    }

    fn number(&mut self, k: &'static Key, n: u32) {
        self.write(k.hash, n.into(), k.index);
    }

    fn place(&mut self, i: usize, n: u32) {
        self.write(const { Hash::of("order") }.number(i as i64).then(b"="), n.into(), true);
    }

    fn text(&mut self, key: &str, text: &str) {
        Hash::of(key).then(b"=").then(text.as_bytes()).mark(&mut self.out[..VALUES]);
    }

    fn other_number(&mut self, key: &str, n: i64) {
        self.write(Hash::of(key).then(b"="), n, is_index(key));
    }

    fn answers(&mut self, yes: bool) {
        add(&mut self.out[VALUES + usize::from(!yes)], 1);
    }
}

/// The inputs of one option. At a combat step `act` is None, and `named` the
/// creature asked about (also when it stays out) and the attacker it would
/// block; else `named` is `Act::named`.
///
/// phase leaves out a number that happens to equal the id of a named card (but for
/// keys with "ind" or "order" in them, "value" and "count"); we don't: an accident of
/// numbering (inputs.md 6.4, ENGINE_SWITCH.md). `like_phase` does as phase does, so that
/// tests can want every byte equal, and count the rows this changes.
pub fn answer(view: &View, act: Option<&Act>, named: &[Id], like_phase: bool) -> [u8; ANSWER] {
    let mut out = [0u8; ANSWER];
    let (cards, rest) = out.split_at_mut(CARDS);
    if let Some(act) = act {
        walk(act, &mut Bytes { out: rest, ids: if like_phase { named } else { &[] } });
        // How much damage goes to which creature.
        if let Act::Damage { to, .. } | Act::BlockerDamage(to) = act {
            for (o, n) in to.iter().filter_map(|(id, n)| Some((view.obj(*id)?, n))) {
                mark(cards, &format!("{} {:?} takes {n}", o.name.text, Some(o.toughness)));
            }
        }
    }
    let state = &mut rest[VALUES + 3..];
    for o in named.iter().filter_map(|id| view.obj(*id)) {
        for i in o.name.marks {
            cards[usize::from(i)] = cards[usize::from(i)].saturating_add(1);
        }
        let on = o.on_battlefield();
        let combat = view.combat.as_ref().filter(|_| on);
        let facts = [
            1,
            i64::from(on && o.tapped),
            i64::from(if on { o.controller } else { o.owner } == view.me),
            i64::from(combat.is_some_and(|c| c.attackers.iter().any(|a| a.id == o.id))),
            i64::from(combat.is_some_and(|c| c.blockers.contains(&o.id))),
            i64::from(on && o.sick),
            i64::from(o.damage),
            i64::from(o.counters),
            i64::from(o.attachments),
            i64::from(o.token),
            i64::from(o.zone == Zone::Stack),
            i64::from(o.zone == Zone::Graveyard),
        ];
        facts.iter().zip(state.iter_mut()).for_each(|(n, b)| add(b, *n));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::act::Other;
    use crate::names::text;
    use crate::view::tests::empty;

    /// The value bytes from `values` in words, by the shared maths.
    fn slowly(act: &Act) -> Vec<u8> {
        let v = values(act);
        let mut out = vec![0; VALUES + 3];
        v.marks.iter().for_each(|m| mark(&mut out[..VALUES], m));
        [v.yes, v.no, v.number].iter().enumerate().for_each(|(k, n)| add(&mut out[VALUES + k], *n));
        out
    }

    #[test]
    fn the_bytes_are_those_of_the_words() {
        let t = |s| text(s);
        let other = Other { kind: t("Transform"), cards: vec![], values: vec![Val::Num(t("n"), -12), Val::Bool(t("b"), true), Val::Text(t("t"), t("x y"))], mana: false };
        for act in [
            Act::Pass, Act::Cast(Id(3)), Act::Activate { source: Id(1), index: 10 }, Act::OrderTriggers(vec![2, 0, 1]), Act::Optional(false), Act::Optional(true),
            Act::X(4_000_000_000), Act::Named(t("Black")), Act::ManaColor(4), Act::Damage { unblocked: false, to: vec![(Id(5), 3), (Id(6), 0)], trample: 21 },
            Act::Distribute(vec![(Tgt::Player(1), 2), (Tgt::Card(Id(2)), 1)]), Act::Other(Box::new(other)),
        ] {
            assert_eq!(answer(&empty(), Some(&act), &[], false)[CARDS..CARDS + VALUES + 3], slowly(&act), "{act:?}: {:?}", values(&act));
        }
        assert_eq!(values(&Act::OrderTriggers(vec![1, 0])).marks, ["type=OrderTriggers", "order0=1", "order1=0"]);
    }

    /// inputs.md 6.4, computed there by a script.
    #[test]
    fn known_places() {
        let at = |s: &str| {
            let h = Hash::of(s).0;
            let h = h ^ h >> 29;
            [0, 1, 2, 3].map(|k| (h >> (8 * k)) as usize % VALUES)
        };
        assert_eq!(at("type=PassPriority"), [7, 11, 1, 2]);
        assert_eq!(at("order0=1"), [9, 8, 13, 6]);
        assert_eq!(at("data=Black"), [11, 6, 0, 0]);
    }

    #[test]
    fn a_number_is_dropped_only_as_phase_does_it() {
        let act = Act::Damage { unblocked: false, to: vec![(Id(3), 3), (Id(4), 2)], trample: 0 };
        let number = |act: &Act, ids: &[Id], like| answer(&empty(), Some(act), ids, like)[CARDS + VALUES + 2];
        assert_eq!((number(&act, &[Id(3), Id(4)], false), number(&act, &[Id(3), Id(4)], true)), (5, 2));
        // Places, X and counts are never taken for a card's number.
        for act in [Act::X(3), Act::OrderTriggers(vec![3]), Act::Modes(vec![3]), Act::Activate { source: Id(3), index: 3 }] {
            assert_eq!(number(&act, &[Id(3)], true), 3, "{act:?}");
        }
        for (key, index) in [("ability_index", true), ("indices", true), ("order0", true), ("value", true), ("count", true), ("values", false), ("Player", false), ("trample_damage", false)] {
            assert_eq!(is_index(key), index, "{key}");
        }
    }
}
