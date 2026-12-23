//! What a card that did nothing may still have been good for. It lies in my graveyard
//! now, and a spell was cast: a card that counts or fetches cards of a graveyard, or that
//! goes by the spells cast, gains by it. So a play that does nothing is a sure mistake
//! only while no card I know of asks for either (a deliberate difference from phase:
//! ENGINE_SWITCH.md, "Does nothing").
//!
//! Which cards do is read off their rules text as the engine's compiler writes it from
//! the compiled card (`CardDef::oracle_text`), once when the tables are made
//! (`cards::CardInfo::uses_spent`). In doubt a card does: then the floor advises where it
//! could forbid, and never the other way round.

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

/// Whether some card `view.me` knows of may gain by a card spent for nothing: any card of
/// its deck, of its own or one it may use in any zone it sees, and whatever is on the
/// battlefield (Innistrad's werewolves go by anybody's spells). What isn't known by name
/// counts as one that may, and so does an emblem.
pub fn of_use(view: &View) -> bool {
    let by_name = |n: Name| cards().named(n.text).is_none_or(|c| cards().card(c).uses_spent);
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
    use super::text_uses_spent as uses;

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
