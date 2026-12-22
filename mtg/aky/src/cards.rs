//! Tables over the engine's cards, made once when the program starts: names as
//! the inputs use them, and per ability what the reader and the floor ask. No
//! text is touched after that.

use std::sync::{Arc, OnceLock};

use antikythera_core::card::{AbilityId, CardPool, CardRef};

use crate::names::Name;

/// What is asked of one ability (floor.md 8.9).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AbilityInfo {
    /// `Activated`, loyalty abilities too, and no `mana_source`: it makes
    /// `Obj::activates` (floor.md 4.7).
    pub activates: bool,
    /// By the rules a mana ability (CR 605.1a: `ActivatedAbility::is_mana_ability`,
    /// or a plain tap for mana). Such options are never shown and never looked at in
    /// the look-ahead (floor.md 8.5). phase's `is_mana_ability`.
    pub mana: bool,
    /// What it does first is add mana, mana ability or not: Chandra's +2 is one, and
    /// yet an option. phase's `is_mana_source_ability`, which its floor asks for
    /// where it means "nothing to answer with", and where it counts untapped mana.
    pub mana_source: bool,
    /// Of a mana ability: it costs more than tapping (a creature sacrificed).
    /// Only doom keeps those: leaving one out could call a live seat dead.
    pub costly_mana: bool,
    /// A rule `by_numbers` can't read (see `Obj::rule`): everything but
    /// activated and mana abilities, Enchant, Spell and Modal ones.
    pub rule: bool,
    /// Of those: triggered or a replacement, which don't count on a land.
    pub rule_not_on_land: bool,
    /// Triggered, on attacking or on dealing damage: its `TriggerSpec` variant
    /// has "Attack" or "Damage" in its name (the test phase's side makes).
    pub fight_trigger: bool,
    /// Used from the hand, the graveyard or exile.
    pub elsewhere: bool,
}

/// What is asked of one card definition.
#[derive(Clone, Copy, Debug)]
pub struct CardInfo {
    /// phase's name off the battlefield: a Room's or split card's front half
    /// (inputs.md 2.2; no such card in FDN), else the card's.
    pub name: Name,
    /// The name as printed in deck lists ("A // B"), also a Room's on the
    /// battlefield with both doors open.
    pub full: Name,
    /// It has flashback or another way to be used from graveyard or exile
    /// that isn't an ability (the list of floor.md 4.7 and 8.9).
    pub usable_there: bool,
    /// Bits as `Obj::basics` from the printed name and types.
    pub basics: u8,
}

pub struct Cards {
    pub pool: Arc<CardPool>,
    /// By `CardRef`.
    pub cards: Vec<CardInfo>,
    /// By `AbilityId`.
    pub abilities: Vec<AbilityInfo>,
    /// Names by `NameId` (after copying and renaming effects).
    pub names: Vec<Name>,
}

/// The tables of the built-in cards. Needs `mtg_ai::ctx` (the vocabulary).
pub fn cards() -> &'static Cards {
    static CARDS: OnceLock<Cards> = OnceLock::new();
    CARDS.get_or_init(|| Cards::new(Arc::new(antikythera_dsl::builtin_pool())))
}

impl Cards {
    pub fn new(pool: Arc<CardPool>) -> Cards {
        let _ = pool;
        todo!("W1: fill the tables")
    }

    pub fn card(&self, c: CardRef) -> &CardInfo {
        &self.cards[c.0 as usize]
    }

    pub fn ability(&self, a: AbilityId) -> AbilityInfo {
        self.abilities[a.0 as usize]
    }

    /// A deck list as the engine wants it. `Err`: the names it has no card for,
    /// each once. A two-part card is found by its whole name or its front.
    pub fn deck(&self, names: &[String]) -> Result<Vec<CardRef>, Vec<String>> {
        let _ = names;
        todo!("W1")
    }
}

/// phase's `ability_index` of an ability: its place among the `Activated`
/// abilities (mana abilities counted, those granted last) that the object has
/// now. phase's list holds a card's spell abilities as well: for cards activated
/// from the hand or graveyard W1 checks the number against phase card by card
/// (test `ability_numbers`) and lists here what differs.
pub fn ability_index(abilities: &[AbilityId], ability: AbilityId) -> u32 {
    let _ = (abilities, ability);
    todo!("W1")
}
