//! Tables over the engine's cards, made once when the program starts: names as
//! the inputs use them, and per ability what the reader and the floor ask. No
//! text is touched after that.
//!
//! `tests/tables.rs` compares what they say of every card of the format with phase's
//! own objects.

use std::sync::{Arc, OnceLock};

use antikythera_core::card::{AbilityDef, AbilityId, CardDef, CardPool, CardRef, CdaSets, Condition, CountExpr, Effect, GrantedWay, Keyword, Layout, Modification, NameId, TriggerSpec, TriggeredAbility};
use antikythera_core::card::{WATCH_ATTACK, WATCH_DAMAGE};
use antikythera_core::mana::Mana;
use antikythera_core::state::Characteristics;

use crate::floor::spent::text_uses_spent;
use crate::names::{name, Name, HIDDEN};

/// What is asked of one ability (floor.md 8.9).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AbilityInfo {
    /// It has a place in phase's list of a card's abilities (`ability_index`): all
    /// that is activated, loyalty and mana abilities too; what a spell does; "if this
    /// is in your opening hand".
    pub listed: bool,
    /// Of those: a tap for one of several colours, which are as many abilities here
    /// and one on phase. It shares the place of the one before it, if that is one, too.
    pub color: bool,
    /// `Activated`, loyalty abilities too, and no `mana_source`: it makes
    /// `Obj::activates` (floor.md 4.7).
    pub activates: bool,
    /// By the rules a mana ability (CR 605.1a: `ActivatedAbility::is_mana_ability`,
    /// or a plain tap for mana). Such options are never shown and never looked at in
    /// the look-ahead (floor.md 8.5). phase's `is_mana_ability`.
    pub mana: bool,
    /// A mana ability that adds mana first of all: no loyalty ability (Chandra's +2
    /// is none: CR 605.1a), nor one that moves a card from a library. phase's
    /// `is_mana_source_ability`, which its floor asks for where it means "nothing to
    /// answer with", and where it counts untapped mana.
    pub mana_source: bool,
    /// Of a mana ability: it costs more than tapping (a creature sacrificed).
    /// Only doom keeps those: leaving one out could call a live seat dead.
    pub costly_mana: bool,
    /// A rule `by_numbers` can't read (see `Obj::rule`): everything but
    /// activated and mana abilities, Enchant, Spell and Modal ones.
    pub rule: bool,
    /// Of those: triggered or a replacement, which don't count on a land.
    pub rule_not_on_land: bool,
    /// Of those: "if it was kicked". It can't happen to a token, and phase leaves it out
    /// of a token that is a copy.
    pub rule_not_on_token: bool,
    /// Triggered, on attacking or on dealing damage: phase's trigger mode has
    /// "Attack" or "Damage" in its name.
    pub fight_trigger: bool,
    /// It exiles cards from the top of a library, one of them to be chosen
    /// (Strongbox Raider): the engine asks which before they move.
    pub exiles_first: bool,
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
    /// The card says what it costs itself ("costs {1} less for each ..."), which is a
    /// static ability on phase and none here: it makes `Obj::rule`.
    pub rule: bool,
    /// Bits as `Obj::basics` from the printed name and types.
    pub basics: u8,
    /// `CardDef::mana_cost`'s mana value: X counts 0, a back face has its own.
    pub mana_value: u32,
    /// It may gain by a card more in a graveyard or a spell more cast
    /// (`floor::spent`). A card with several faces or levels: if one of them does.
    pub uses_spent: bool,
    /// On the battlefield it may let its controller cast or play cards that aren't in their
    /// hand (`floor::rules::may_answer`), by its words.
    pub opens_zones: bool,
    /// Its power and toughness are counted, in every zone (CR 604.3). The engine counts
    /// on the battlefield alone; elsewhere the reader does.
    pub counted: Counted,
}

/// What a card's power and toughness are both equal to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Counted {
    #[default]
    No,
    /// The cards in its opponents' graveyards (Consuming Aberration).
    TheirGraveyard,
    /// Something the reader can't count: no deck may have the card ([`Cards::deck`]).
    Unknown,
}

pub struct Cards {
    pub pool: Arc<CardPool>,
    /// By `CardRef`.
    pub cards: Vec<CardInfo>,
    /// By `AbilityId`.
    pub abilities: Vec<AbilityInfo>,
    /// Names by `NameId` (after copying and renaming effects), from id 1.
    pub names: Vec<Name>,
    /// The name of what a seat may not see.
    pub hidden: Name,
    /// phase's name of every emblem.
    pub emblem: Name,
}

/// The tables of the built-in cards. Needs `mtg_ai::ctx` (the vocabulary).
pub fn cards() -> &'static Cards {
    static CARDS: OnceLock<Cards> = OnceLock::new();
    CARDS.get_or_init(|| Cards::new(Arc::new(antikythera_dsl::builtin_pool())))
}

impl Cards {
    pub fn new(pool: Arc<CardPool>) -> Cards {
        let cards = pool.iter().map(|(_, d)| CardInfo::new(&pool, d)).collect();
        let abilities = pool.ability_ids().map(|a| AbilityInfo::new(pool.ability(a))).collect();
        // The pool says no number of names: past the last one the text is empty.
        // (A Room with no door open has the empty name, so the first empty one is
        // not yet the end.)
        let text = |n: u16| pool.name_text(NameId(std::num::NonZeroU16::new(n).expect("from 1")));
        let last = (1..u16::MAX).rev().find(|&n| !text(n).is_empty()).unwrap_or(0);
        let names = (1..=last).map(|n| name(text(n))).collect();
        Cards { pool, cards, abilities, names, hidden: name(HIDDEN), emblem: name("Emblem") }
    }

    pub fn card(&self, c: CardRef) -> &CardInfo {
        &self.cards[c.0 as usize]
    }

    pub fn ability(&self, a: AbilityId) -> AbilityInfo {
        self.abilities[a.0 as usize]
    }

    /// The name an effect gave, or a definition's (`Characteristics::name`).
    pub fn name(&self, n: NameId) -> Name {
        self.names[usize::from(n.0.get()) - 1]
    }

    /// The card of that name, no token or emblem. A two-part card is found by its whole
    /// name or its front.
    pub fn named(&self, n: &str) -> Option<CardRef> {
        let card = |n: &str| self.pool.lookup(n).filter(|&r| !self.pool.get(r).token && !self.pool.get(r).emblem);
        card(n).or_else(|| card(n.split(" // ").next().expect("a first part")))
    }

    /// A deck list as the engine wants it. `Err`: the names it has no card for, or whose
    /// card the reader can't read (`Counted::Unknown`; none in FDN), each once.
    pub fn deck(&self, names: &[String]) -> Result<Vec<CardRef>, Vec<String>> {
        let mut missing: Vec<String> = Vec::new();
        let mut out = Vec::with_capacity(names.len());
        for n in names {
            match self.named(n).filter(|&r| self.card(r).counted != Counted::Unknown) {
                Some(c) => out.push(c),
                None if missing.contains(n) => {}
                None => missing.push(n.clone()),
            }
        }
        if missing.is_empty() { Ok(out) } else { Err(missing) }
    }
}

impl CardInfo {
    fn new(pool: &CardPool, d: &CardDef) -> CardInfo {
        let full = name(&d.name);
        let front = match (d.layout, d.faces.first()) {
            (Layout::Split, Some(&half)) => name(&pool.get(half).name),
            _ => full,
        };
        let parts = || d.faces.iter().chain(&d.stages).map(|&r| pool.get(r));
        let uses_spent = std::iter::once(d).chain(parts()).any(|d| text_uses_spent(&d.oracle_text));
        let opens_zones = std::iter::once(d).chain(parts()).any(|d| opens_zones(&d.oracle_text));
        let basics = d.printed.as_ref().map_or(0, |c| basic_types(c)) | full.basic;
        CardInfo { name: front, full, usable_there: usable_there(d), rule: d.self_cost.is_some() || d.target_cost.is_some() || d.cond_cost.is_some(), basics, mana_value: d.mana_cost.mana_value(), uses_spent, opens_zones, counted: counted(pool, d) }
    }
}

fn counted(pool: &CardPool, d: &CardDef) -> Counted {
    let parts = d.printed.iter().flat_map(|c| c.abilities.iter()).filter_map(|a| if let AbilityDef::Static(s) = pool.ability(*a) { Some(&s.parts) } else { None });
    let mut counts = parts.flat_map(|p| p.iter()).filter(|m| matches!(m, Modification::CdaPt { .. }));
    match (counts.next(), counts.next()) {
        (None, _) => Counted::No,
        (Some(Modification::CdaPt { count: CountExpr::CardsInOpponentsGraveyards(None), sets: CdaSets::Both, plus_toughness: 0, .. }), None) => Counted::TheirGraveyard,
        _ => Counted::Unknown,
    }
}

/// Bit k: it has the k-th basic land type (WUBRG).
pub fn basic_types(c: &Characteristics) -> u8 {
    c.subtypes.iter().filter(|s| s.0 < 5).map(|s| 1u8 << s.0).fold(0, |a, b| a | b)
}

/// "You may cast instant and sorcery spells from the top of your library": who has that may
/// answer with an empty hand.
fn opens_zones(text: &str) -> bool {
    let text = text.to_lowercase();
    text.split(['\n', '.']).any(|s| ["may cast", "may play"].iter().any(|w| s.contains(w)) && ["library", "graveyard", "exile"].iter().any(|w| s.contains(w)))
}

/// phase's keywords Flashback, Escape, JumpStart, Aftermath, Disturb, Retrace,
/// Harmonize, Mayhem, Plot and Foretell (`floor::can_answer`). Embalm, Eternalize,
/// Unearth, Encore and Scavenge are abilities here (`AbilityInfo::elsewhere`).
fn usable_there(d: &CardDef) -> bool {
    d.flashback.is_some() || d.escape.is_some() || d.disturb.is_some() || d.retrace || d.harmonize.is_some() || d.mayhem.is_some() || d.plot.is_some() || d.foretell.is_some()
        || d.keywords.contains(Keyword::Aftermath)
}

/// The ways an effect gives a card (`CardGrant`) that phase knows as such a keyword.
pub fn grants_way(w: &GrantedWay) -> bool {
    matches!(w, GrantedWay::Flashback(_) | GrantedWay::Mayhem(_) | GrantedWay::Escape(_) | GrantedWay::Retrace | GrantedWay::JumpStart | GrantedWay::Foretell | GrantedWay::Ability(_))
}

impl AbilityInfo {
    fn new(a: &AbilityDef) -> AbilityInfo {
        let none = AbilityInfo::default();
        match a {
            AbilityDef::Activated(a) => {
                let mana = a.is_mana_ability();
                let mana_source = mana && a.effects.first().is_some_and(Effect::adds_mana);
                // {T}, and mana to filter through, is all that a harmless one costs.
                let costly_mana = mana && a.cost != antikythera_core::card::Cost { tap: a.cost.tap, mana: a.cost.mana.clone(), ..Default::default() };
                AbilityInfo { listed: true, activates: !mana_source, mana, mana_source, costly_mana, elsewhere: a.from_hand || a.from_graveyard || a.from_exile, exiles_first: exiles_first(&a.effects), ..none }
            }
            AbilityDef::TapForMana(m) => AbilityInfo { listed: true, color: *m != Mana::Colorless, mana: true, mana_source: true, ..none },
            AbilityDef::RestrictedMana { .. } => AbilityInfo { listed: true, mana: true, mana_source: true, ..none },
            AbilityDef::SacForMana(_) => AbilityInfo { listed: true, mana: true, mana_source: true, costly_mana: true, ..none },
            AbilityDef::Spell { .. } | AbilityDef::Modal(_) => AbilityInfo { listed: true, ..none },
            AbilityDef::OpeningHand | AbilityDef::OpeningHandWith(_) | AbilityDef::OpeningHandReveal(_) => AbilityInfo { listed: true, rule: true, ..none },
            AbilityDef::Enchant(_) => none,
            AbilityDef::Triggered(t) if is_ward(t) => none,
            AbilityDef::Triggered(t) => AbilityInfo { rule: true, rule_not_on_land: true, rule_not_on_token: matches!(t.condition, Some(Condition::Kicked)), fight_trigger: in_a_fight(&t.trigger), exiles_first: exiles_first(&t.effects), ..none },
            AbilityDef::Replacement(_) | AbilityDef::ManaTrigger { .. } | AbilityDef::AsEntersChoose(_) | AbilityDef::EntersAsCopy(..) => {
                AbilityInfo { rule: true, rule_not_on_land: true, ..none }
            }
            // Everything else is a static ability.
            _ => AbilityInfo { rule: true, ..none },
        }
    }
}

fn exiles_first(effects: &[Effect]) -> bool {
    effects.iter().any(|e| matches!(e, Effect::ExilePlayable { choose: true, .. }))
}

/// Ward (CR 702.21a), a keyword on phase, so no rule of the card for `by_numbers`.
pub(crate) fn is_ward(t: &TriggeredAbility) -> bool {
    matches!(t.trigger, TriggerSpec::Ward)
        && matches!(t.effects[..], [Effect::CounterUnlessPays { .. } | Effect::UnlessPays { .. } | Effect::UnlessPaysCost { .. } | Effect::UnlessSacrifices { .. }])
}

/// phase's test, whether the name of the trigger's mode has "Attack" or "Damage" in it
/// (combat.md 2.2): attacks, damage dealt or taken, and an attacker blocked or not.
fn in_a_fight(t: &TriggerSpec) -> bool {
    match t {
        TriggerSpec::BecomesBlocked(_) | TriggerSpec::AttacksUnblocked(_) | TriggerSpec::AttacksPlayerUnblocked(_) | TriggerSpec::BlockedBy(_) => true,
        TriggerSpec::Either(pair) => in_a_fight(&pair.0) || in_a_fight(&pair.1),
        TriggerSpec::Next(t) | TriggerSpec::Batch(t) | TriggerSpec::Each(t) | TriggerSpec::OnNextTurn(t) | TriggerSpec::YourTurn(t) => in_a_fight(t),
        t => t.watch_mask() & (WATCH_ATTACK | WATCH_DAMAGE) != 0,
    }
}

/// phase's `ability_index` of an ability: its place in phase's list of the object's
/// abilities as they are now (`AbilityInfo::listed`), those granted last. Equal to
/// phase's for every ability of the format's cards that is an option
/// (`tests/tables.rs`, `ability_numbers`). Not counted: the mana ability a land has
/// for its basic type (first on phase, no ability here), which would matter for
/// a basic land that an effect gave an ability to activate; no card of FDN does.
pub fn ability_index(abilities: &[AbilityId], ability: AbilityId) -> u32 {
    let table = cards();
    let (mut n, mut color) = (0, false);
    for a in abilities.iter().take_while(|a| **a != ability).map(|a| table.ability(*a)).filter(|a| a.listed) {
        n += u32::from(!(color && a.color));
        color = a.color;
    }
    n
}
