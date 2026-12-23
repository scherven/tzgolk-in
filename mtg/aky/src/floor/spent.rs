//! What a play that did nothing may still have been good for. The card lies in my graveyard
//! now, and a spell was cast: a card that counts or fetches cards of a graveyard, or that
//! goes by the spells cast, gains by it. And a permanent may have died for it, life been paid,
//! an ability activated: some cards ask what happened this turn ([`Traces`]). So a play that
//! does nothing is a sure mistake only while no card I know of asks for either (a deliberate
//! difference from phase: ENGINE_SWITCH.md, "Does nothing").
//!
//! Which cards do is read off their rules text as the engine's compiler writes it from
//! the compiled card (`CardDef::oracle_text`), once when the tables are made
//! (`cards::CardInfo::uses_spent`), and off the compiled rules themselves ([`asks_for`]). In
//! doubt a card does: then the floor advises where it could forbid, and never the other way
//! round.

use std::collections::HashSet;
use std::sync::OnceLock;

use antikythera_core::card::{AbilityId, CardRef, TurnEvent};
use antikythera_core::ids::ObjId;
use antikythera_core::state::GameState;

use crate::cards::cards;
use crate::names::Name;
use crate::view::{Obj, View, Zone};

/// Keywords whose rules speak of the graveyard, of spells cast or of day and night
/// (which go by the spells cast), and whose line on a card doesn't.
const KEYWORDS: [&str; 34] = [
    "aftermath", "beam", "daybound", "delve", "descend", "descended", "descent", "disturb", "dredge", "embalm", "encore", "escape", "eternalize", "evidence", "extort", "flashback", "forage",
    "gravestorm", "harmonize", "increment", "jump-start", "mayhem", "night", "nightbound", "prowess", "recover", "renew", "retrace", "scavenge", "soulshift", "storm", "surge",
    "undergrowth", "unearth",
];

/// Whether a rules text may gain by a card more in its controller's graveyard, a spell
/// more that was cast, or a card fewer in hand.
pub fn text_uses_spent(text: &str) -> bool {
    let text = text.to_lowercase();
    text.split('\n').flat_map(|l| l.split(". ")).any(sentence)
}

fn sentence(s: &str) -> bool {
    let words: Vec<&str> = s.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '-')).filter(|w| !w.is_empty()).collect();
    let at = |i: usize, back: usize| i.checked_sub(back).map_or("", |k| words[k]);
    let next = |i: usize, on: usize| words.get(i + on).copied().unwrap_or("");
    let passive = || words.windows(2).any(|w| matches!(w[0], "is" | "are" | "was" | "were" | "be" | "been") && w[1] == "put");
    words.iter().enumerate().any(|(i, w)| match *w {
        // Harmless: only the opponent's, and where something is put ("the rest into your
        // graveyard"), unless it is a condition ("if a card was put into ...").
        "graveyard" | "graveyards" => !matches!(at(i, 1), "opponent's" | "opponents'") && (!words[i.saturating_sub(4)..i].contains(&"into") || passive()),
        "cast" | "casts" | "casting" => {
            // What it costs, who may, the opponent's spells, and the very card itself.
            let other = matches!(at(i, 1), "to" | "may" | "can't" | "could" | "opponent" | "opponents") || (at(i, 2), at(i, 1)) == ("as", "you");
            let itself = matches!((next(i, 1), next(i, 2)), ("this", "spell" | "card") | ("it", _));
            !other && !itself && next(i, 1) != "cost"
        }
        // "no cards in hand", "cards in your hand".
        "hand" | "hands" => at(i, 1) == "in" && at(i, 2).starts_with("card") || at(i, 2) == "in" && at(i, 3).starts_with("card"),
        "exile" => (at(i, 2), at(i, 1)) == ("own", "in"),
        w => KEYWORDS.contains(&w),
    })
}

/// What an option that does nothing leaves behind all the same: the kinds of events the
/// engine counts for "this turn" and "last turn" (`TurnLog::tally`), a bit each, and
/// the ones below. A creature sacrificed for nothing has still died this turn.
pub type Traces = u128;
/// Mana was spent ("whenever you expend 4").
pub const MANA: Traces = 1 << 100;
/// What the look-ahead takes for a cost and is none: a source of mana of the opponent's is
/// tapped (a land they can't use, a creature that can't block) or untapped, one of mine is
/// untapped, or there is more mana in my pool. Of use whatever cards there are.
pub const MANA_MOVED: Traces = 1 << 101;
/// Something was left to chance: a coin may fall the other way.
pub const CHANCE: Traces = 1 << 102;
/// Every kind of event.
pub const EVENTS: Traces = (1 << 100) - 1;

/// The kinds by their number, as the engine writes them.
const KINDS: [&str; TurnEvent::COUNT] = [
    "LifeGained", "LifeLost", "Damaged", "NoncombatDamaged", "CreatureEntered", "NonlandEntered", "LandEntered", "ArtifactEntered", "FaceDownEntered", "PermanentLeft", "CreatureLeft", "NonlandLeft",
    "Died", "ToGraveyard", "Warped", "Drew", "Discarded", "Descended", "CardToGraveyard", "LeftGraveyard", "Sacrificed", "Scried", "Surveilled", "Crime", "PlusCountersOn", "PlusCountersBy",
    "CountersOnCreatureBy", "Equipped", "Attacked", "AssassinDamage", "Entered", "Cast", "CastFromHand", "DamageTaken", "Exiled", "CreatureExiled", "CreatureCardToGraveyard", "DamageSource",
    "LoyaltyActivated", "LegendaryCombatDamaged", "LibraryToGraveyard", "TokenEvents", "CombatAttacked", "ExhaustActivated", "TurnedFaceUp", "CoinFlips", "ArtifactToGraveyard", "PlayedNotFromHand",
    "CombatDamageTaken", "RedNoncombatDamage", "Waterbent", "Earthbent", "Firebent", "Airbent", "Dilemmas", "ReturnedToHand", "Searched", "PlusCountersOnOwnCreatures", "ExcessDamaged",
    "PlayedFromExile", "DamagedByCreature", "CreatureSpellCounteredByOpponent", "NoncreatureDestroyedByOpponent",
];

/// Other words of the engine for what has happened before, and the kinds that are.
const HISTORY: [(&str, &[&str]); 13] = [
    ("InstantSorceryCastThisTurn", &["Cast"]),
    ("CardTypesCastThisTurn", &["Cast"]),
    ("NoSpellsLastTurn", &["Cast"]),
    ("TwoSpellsLastTurn", &["Cast"]),
    ("NthThisTurnIf", &["Cast"]),
    ("CastSelfNamedThisGame", &["Cast"]),
    ("FirstSpellThisGame", &["Cast"]),
    ("LifeLostThisTurn", &["LifeLost"]),
    ("LostLifeLastTurn", &["LifeLost"]),
    ("DamagedOpponentThisTurn", &["Damaged", "DamageSource"]),
    ("OpponentNoncombatLastTurn", &["Damaged", "NoncombatDamaged"]),
    ("PlayedLandThisTurn", &["LandEntered"]),
    ("CreatureEnteredLastTurn", &["CreatureEntered"]),
];

/// What happened from `was` to `now` besides what is seen on the board.
pub fn traces(was: &GameState, now: &GameState, me: u8) -> Traces {
    let events = was.turn_log.tally.iter().zip(&now.turn_log.tally).enumerate().filter(|(_, (a, b))| a != b).fold(0, |t, (k, _)| t | 1 << k);
    let mana = if was.mana_spent_this_turn != now.mana_spent_this_turn { MANA } else { 0 };
    let turned = |&id: &ObjId| {
        let o = &was.objects[id];
        now.objects.get(id).is_some_and(|n| n.serial == o.serial && n.tapped != o.tapped && (o.tapped || o.controller.0 != me))
    };
    let pool = |s: &GameState| s.players[me as usize].mana_pool.total();
    events | mana | if was.battlefield.iter().any(turned) || pool(now) > pool(was) { MANA_MOVED } else { 0 } | if was.rng != now.rng { CHANCE } else { 0 }
}

/// The traces a card asks for, by its compiled rules (its own, its faces', and what those
/// make): read once, when first asked. What its words ask for and the reading doesn't find
/// counts as every event.
pub fn asks_for(c: CardRef) -> Traces {
    static READ: OnceLock<Vec<OnceLock<Traces>>> = OnceLock::new();
    let all = READ.get_or_init(|| cards().cards.iter().map(|_| OnceLock::new()).collect());
    *all[c.0 as usize].get_or_init(|| {
        let kinds = compiled(c);
        let d = cards().pool.get(c);
        let words = || d.faces.iter().chain(&d.stages).map(|&r| cards().pool.get(r)).chain([d]).map(|d| asks_of_the_past(&d.oracle_text)).max();
        if words().is_some_and(|n| n > kinds.count_ones() as usize) { kinds | EVENTS } else { kinds }
    })
}

/// What the compiled rules ask for, and those of everything they name: the engine keeps
/// abilities, conditions and tokens apart, by number.
pub fn compiled(c: CardRef) -> Traces {
    let pool = &cards().pool;
    let (mut found, mut done, mut open) = (0, HashSet::new(), vec![('c', c.0)]);
    while let Some((what, n)) = open.pop() {
        if !done.insert((what, n)) {
            continue;
        }
        let rules = match what {
            'c' if (n as usize) < pool.len() => format!("{:?}", pool.get(CardRef(n))),
            'a' if n < pool.ability_count() => format!("{:?}", pool.ability(AbilityId(n))),
            's' => u16::try_from(n).map_or(String::new(), |n| format!("{:?}", pool.condition(n))),
            _ => continue,
        };
        found |= traces_named(&rules);
        open.extend(numbers(&rules, "AbilityId(").map(|n| ('a', n)));
        open.extend(numbers(&rules, "CardRef(").map(|n| ('c', n)));
        open.extend(CONDITIONS.iter().flat_map(|w| numbers(&rules, w)).map(|n| ('s', n)));
        // The second of a pair: "{2} less if ...".
        open.extend(["cond_cost: Some((", "cond_cost2: Some((", "keywords_if: Some(("].iter().flat_map(|w| {
            rules.split(w).skip(1).filter_map(|x| x.split_once("))")?.0.rsplit_once(", ")?.1.parse().ok())
        }).map(|n| ('s', n)));
    }
    found
}

/// Where the engine writes the number of a condition of its pool.
const CONDITIONS: [&str; 14] = [
    "Static(", "While(", "WhileSecond(", "State(", "EnterTappedUnless(", "AttackUnless(", "cond: Some(", "cond: ", "condition: Some(", "condition: ", "when: Some(", "flash_if: Some(", "cast_only: Some(",
    "cast_snapshot: Some(",
];

/// The numbers that follow `word`.
fn numbers<'a>(rules: &'a str, word: &'a str) -> impl Iterator<Item = u32> + 'a {
    rules.split(word).skip(1).filter_map(|x| x.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok())
}

fn traces_named(rules: &str) -> Traces {
    let by_word = |k: &str| HISTORY.iter().any(|(word, kinds)| kinds.contains(&k) && rules.contains(word));
    let kinds = (0..).zip(KINDS).filter(|(_, k)| by_word(k) || rules.contains(&format!("TurnCount {{ kind: {k},"))).fold(0, |t, (k, _)| t | 1 << k);
    kinds | if rules.contains("Expends(") { MANA } else { 0 }
}

/// How many sentences of a rules text ask what has happened this turn, last turn or this
/// game. "Can't be blocked this turn" doesn't.
pub fn asks_of_the_past(text: &str) -> usize {
    const PAST: [&str; 34] = [
        "died", "left", "lost", "gained", "entered", "dealt", "was", "were", "wasn't", "attacked", "sacrificed", "discarded", "drawn", "drew", "you've", "they've", "it's", "hasn't", "haven't", "been", "has", "have",
        "had", "cast", "played", "activated", "destroyed", "exiled", "descended", "committed", "scried", "surveilled", "put", "resolved",
    ];
    // What is prevented or replaced from now on is no question.
    let text = text.to_lowercase().replace("would be dealt", "").replace("dealt damage this way", "");
    let asks = |s: &str| {
        let words: Vec<&str> = s.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '-')).collect();
        words.iter().any(|w| ["bloodthirst", "spectacle", "prowl", "freerunning", "expend"].contains(w))
            || words.windows(2).any(|w| matches!(w, ["this" | "last", "turn"] | ["this", "game"])) && words.iter().any(|w| PAST.contains(w))
    };
    text.split('\n').flat_map(|l| l.split(". ")).filter(|s| asks(s)).count()
}

/// Whether what does nothing may be of use to `view.me` all the same: `spends` a card
/// or casts a spell, and `left` traces. Asked of every card the seat knows of that may be its
/// own: any card of its deck, of its own or one it may use in any zone it sees, and whatever
/// is on the battlefield (Innistrad's werewolves go by anybody's spells). What isn't known
/// by name counts as one that may, and so does an emblem.
pub fn of_use(view: &View, spends: bool, left: Traces) -> bool {
    if left & (MANA_MOVED | CHANCE) != 0 {
        return true;
    }
    let by_name = |n: Name| cards().named(n.text).is_none_or(|c| spends && cards().card(c).uses_spent || left & asks_for(c) != 0);
    let mine = |o: &Obj| o.owner == view.me || o.controller == view.me || o.on_battlefield() || o.permitted;
    let object = |o: &Obj| match (o.zone, o.token) {
        (Zone::Command, _) => true,
        // Many tokens share a name; one without a rule of its own does nothing.
        (_, true) => o.rule || o.activates,
        _ => by_name(o.name),
    };
    view.deck.iter().any(|(n, _)| by_name(*n)) || view.objs.iter().any(|o| mine(o) && object(o))
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::text_uses_spent as uses;

    /// The engine's own list of what it counts, from the checkout the workspace is built with.
    #[test]
    fn every_kind_of_event_has_its_number() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
        let toml = std::fs::read_to_string(format!("{root}/Cargo.toml")).expect("the workspace");
        let path = toml.lines().find(|l| l.starts_with("antikythera-core =")).and_then(|l| l.split('"').nth(1)).expect("the engine");
        let source = std::fs::read_to_string(format!("{root}/{path}/src/card.rs")).expect("the engine's cards");
        let body = source.split_once("pub enum TurnEvent {").expect("the events").1.split_once("\n}").expect("its end").0;
        let there: Vec<&str> = body.lines().filter_map(|l| l.strip_prefix("    ")).filter(|l| l.starts_with(|c: char| c.is_ascii_uppercase())).map(|l| l.trim_end_matches(',')).collect();
        assert_eq!(there, KINDS);
        // What else a card may ask of the past: known here, or known not to matter.
        let past = |w: &str| ["ThisTurn", "LastTurn", "ThisGame"].iter().any(|e| w.contains(e));
        let variants = source.lines().filter_map(|l| l.strip_prefix("    ")).filter(|l| l.starts_with(|c: char| c.is_ascii_uppercase()));
        let names: Vec<&str> = variants.map(|l| l.split([' ', '(', ',', '{']).next().expect("a name")).filter(|w| past(w)).collect();
        // Of the permanent itself, which shows on the board, or how often its own ability was
        // used; and what lasts for a turn.
        let other = ["ThisTurn", "EnteredThisTurn", "AttackedOrBlockedThisTurn", "AttackedThisTurn", "AttackedLastTurn", "SneakPaidThisTurn", "ActivatedThisTurn", "SpellsFreeThisTurn", "OutsidePlayThisTurn",
            "SpellsMoreThisTurn", "SpellsThisTurn", "CantAttackYouThisTurn", "CantAttackThisTurn", "KeepRedManaThisTurn", "CombatPhaseThisTurn"];
        let unknown: Vec<_> = names.iter().filter(|n| !HISTORY.iter().any(|h| h.0 == **n) && !other.contains(n)).collect();
        assert!(unknown.is_empty(), "{unknown:?}");
        assert!(HISTORY.iter().all(|h| names.contains(&h.0) && h.1.iter().all(|k| KINDS.contains(k))));
    }

    #[test]
    fn what_a_spent_card_may_be_good_for() {
        for text in [
            "This spell costs {1} less to cast for each instant and sorcery card in your graveyard.\nWard {2}",
            "Threshold — This creature gets +2/+1 as long as there are seven or more cards in your graveyard.",
            "Return target creature card from your graveyard to your hand.",
            "Put all creature cards from all graveyards onto the battlefield under your control.",
            "Whenever you cast an instant or sorcery spell, copy it for each other instant and sorcery spell you've cast before it this turn.",
            "Whenever a player casts a spell, you create a 2/1 blue Ninja creature token.",
            "Flying\nProwess",
            "Flashback {2}{U}",
            "At the beginning of your end step, if a card was put into your graveyard this turn, draw a card.",
            "This creature gets +2/+0 as long as you have no cards in hand.",
            "At the beginning of each upkeep, if no spells were cast last turn, transform this creature.",
            "This spell costs {3} less to cast if you've cast another spell this turn.",
        ] {
            assert!(uses(text), "{text}");
        }
    }

    #[test]
    fn what_it_is_no_good_for() {
        for text in [
            "",
            "Flying\nWhen this creature enters, draw a card.",
            "As an additional cost to cast this spell, sacrifice a creature.",
            "Instant and sorcery spells you cast cost {1} less to cast.",
            "You may cast spells from your hand without paying their mana costs.",
            "This creature enters with eight revival counters on it if you cast it.",
            "Counter target spell.",
            "Look at the top three cards of your library. Put one of them into your hand and the rest into your graveyard.",
            "Its power and toughness are each equal to the number of cards in your opponents' graveyards.",
            "Whenever an opponent casts a spell, that player loses 5 life unless they discard a card.",
            "Kicker {4}\nIf this spell was kicked, it deals 4 damage instead.",
        ] {
            assert!(!uses(text), "{text}");
        }
    }
}
