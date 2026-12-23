//! What our tables say of a card is what phase's own object says, for every card
//! of the format: in play, in hand, in the graveyard and in exile. No layer and no
//! question is needed for it: one card at a time is set up in both engines and
//! read by both readers.
//!
//! Needs MTG_FORMAT and the card data (README), so by name:
//! `cargo test --release -p mtg-aky -j 4 --test tables -- --include-ignored`.
#![recursion_limit = "1024"]

use antikythera_core::card::AbilityDef;
use engine::types::ability::{AbilityCost, AbilityKind};
use engine::types::game_state::GameState;
use engine::types::identifiers::ObjectId;
use engine::types::player::PlayerId;
use mtg_aky::cards::{ability_index, cards, grants_way, Counted};
use mtg_aky::layer::{Layer, Numbers};
use mtg_aky::support::{pair, placed, placed_there, More, Position};
use mtg_aky::view::{Id, Obj, Zone};
use mtg_aky::{eng, from_aky, from_phase};
use mtg_room::puzzle::{Card, Side};

/// The card four times: in play (an Aura on a Bear), in hand, graveyard and exile.
fn position(name: &str) -> Position {
    let pool = &cards().pool;
    let def = pool.get(pool.lookup(name).expect("a card"));
    let c = def.printed.as_ref().expect("a card of the pool has its values printed");
    let permanent = !c.types.contains(antikythera_core::card::CardType::Instant) && !c.types.contains(antikythera_core::card::CardType::Sorcery);
    let aura = c.has_subtype(antikythera_core::card::Subtype::AURA);
    let mut field: Vec<Card> = ["Wastes", "Runeclaw Bear"].map(|n| Card::Name(n.into())).to_vec();
    field[0] = Card::Name("Forest".into());
    if permanent {
        field.push(Card::Name(name.into()));
    }
    let me = Side { hand: vec![name.into()], graveyard: vec![name.into()], battlefield: field, ..Side::default() };
    let opp = Side { battlefield: vec![Card::Name("Forest".into())], ..Side::default() };
    let mut p = Position::new(me, opp, Vec::new());
    // One that would die of its own toughness gets a counter.
    let counters = if permanent && c.types.contains(antikythera_core::card::CardType::Creature) && c.toughness < 1 { vec![(name.to_string(), "+1/+1".to_string(), 1)] } else { Vec::new() };
    p.name = name.into();
    let host = if name == "Runeclaw Bear" { "Forest" } else { "Runeclaw Bear" };
    p.more[0] = More { exile: vec![name.into()], attached: if aura { vec![(name.into(), host.into())] } else { Vec::new() }, counters };
    p
}

/// An activated ability as both engines have it: its place in the list, a mana ability
/// or not, loyalty, {T}, and how much mana.
type Listed = (u32, bool, i32, bool, u32);

fn cost(c: &AbilityCost, out: &mut Listed) {
    match c {
        AbilityCost::Composite { costs } => costs.iter().for_each(|c| cost(c, out)),
        AbilityCost::Loyalty { amount } => out.2 = *amount,
        AbilityCost::Tap => out.3 = true,
        AbilityCost::Mana { cost } => out.4 = cost.mana_value(),
        _ => {}
    }
}

fn listed_there(s: &GameState, id: Id) -> Vec<Listed> {
    let o = &s.objects[&ObjectId(id.0.into())];
    let mut out = Vec::new();
    for (i, a) in o.abilities.iter().enumerate().filter(|(_, a)| a.kind == AbilityKind::Activated) {
        let mut l = (i as u32, engine::types::ability::is_mana_ability(a), 0, false, 0);
        a.cost.iter().for_each(|c| cost(c, &mut l));
        out.push(l);
    }
    out
}

fn listed_here(layer: &Layer, id: Id) -> Vec<Listed> {
    let (s, table) = (eng::shown(&layer.engine), cards());
    let c = s.characteristics(layer.object(s, id).expect("a card")).expect("a card");
    let all: Vec<_> = c.abilities.iter().copied().collect();
    let mut out = Vec::new();
    for &a in all.iter().filter(|a| !matches!(table.pool.ability(**a), AbilityDef::Spell { .. } | AbilityDef::Modal(_)) && table.ability(**a).listed && !table.ability(**a).rule) {
        let (i, mana) = (ability_index(&all, a), table.ability(a).mana);
        out.push(match table.pool.ability(a) {
            AbilityDef::Activated(x) => (i, mana, x.cost.loyalty, x.cost.tap, x.cost.mana.mana_value()),
            _ => (i, mana, 0, true, 0),
        });
    }
    out
}

/// Both sides of a card: its objects, and its abilities by zone.
struct Read {
    ours: Vec<Obj>,
    theirs: Vec<Obj>,
    abilities: Vec<(Zone, Vec<Listed>, Vec<Listed>)>,
}

fn read(name: &str) -> Result<Read, String> {
    let p = position(name);
    let there = p.phase_start()?;
    let mut layer = Layer::new(p.engine(&cards().pool)?);
    let cards = placed(&layer.engine);
    layer.number(Numbers::new(pair(&cards, &placed_there(&there))?)?);
    let s = eng::shown(&layer.engine);
    let theirs: Vec<Obj> = from_phase::position(&there, PlayerId(0), &p.names(0))?.objs.into_iter().filter(|o| o.name.text == name).collect();
    let ids = cards.iter().filter(|c| c.name == name && c.zone != Zone::Library).map(|c| eng::by_serial(s, c.id).expect("a card"));
    let mut ours: Vec<Obj> = ids.map(|id| from_aky::object(&layer, s, id, 0)).collect();
    ours.sort_by_key(|o| o.id);
    let abilities = theirs.iter().map(|o| (o.zone, listed_there(&there, o.id), listed_here(&layer, o.id))).collect();
    Ok(Read { ours, theirs, abilities })
}

/// The cards of the format, basics too.
fn list() -> Vec<String> {
    let names = &mtg_ai::ctx::ctx().vocab.names;
    let have = |n: &&String| cards().pool.lookup(n).is_some();
    let (here, not): (Vec<&String>, Vec<&String>) = names.iter().filter(|n| !n.is_empty()).partition(have);
    println!("{} cards; the engine lacks {not:?}", here.len());
    here.into_iter().cloned().collect()
}

/// (card, zone or "", field, why): fields that differ for good.
const DIFFERENT: [(&str, &str, &str, &str); 2] = [
    ("Quilled Greatwurm", "Graveyard", "usable_there", FROM_THERE),
    ("Quilled Greatwurm", "Exile", "usable_there", FROM_THERE),
];
/// Ours is right for the graveyard: it can be cast from there. The table goes by card, so
/// exile says the same, as for flashback in both engines.
const FROM_THERE: &str = "phase has its \"you may cast this from your graveyard\" as a static ability, and its floor asks for keywords and activated abilities alone";

fn fields(o: &Obj) -> serde_json::Map<String, serde_json::Value> {
    serde_json::to_value(o).expect("JSON").as_object().expect("an object").clone()
}

#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn every_card_reads_the_same() {
    let (mut wrong, mut used) = (Vec::new(), vec![false; DIFFERENT.len()]);
    let list = list();
    for name in &list {
        let r = match read(name) {
            Ok(r) => r,
            Err(e) => {
                wrong.push(format!("{name}: {e}"));
                continue;
            }
        };
        if r.ours.len() != r.theirs.len() || r.ours.is_empty() {
            wrong.push(format!("{name}: {} objects on phase, {} here", r.theirs.len(), r.ours.len()));
            continue;
        }
        for (a, b) in r.theirs.iter().zip(&r.ours) {
            let (x, y) = (fields(a), fields(b));
            for (k, v) in x.iter().filter(|(k, v)| y[*k] != **v) {
                let zone = format!("{:?}", a.zone);
                match DIFFERENT.iter().position(|d| d.0 == name && (d.1.is_empty() || d.1 == zone) && d.2 == k) {
                    Some(i) => used[i] = true,
                    None => wrong.push(format!("{name} ({zone}) {k}: {v} | {}", y[k])),
                }
            }
        }
    }
    let unused: Vec<_> = DIFFERENT.iter().zip(&used).filter(|(_, u)| !**u).map(|(d, _)| d).collect();
    assert!(wrong.is_empty() && unused.is_empty(), "{} differences (phase | here):\n{}\nlisted without cause: {unused:?}", wrong.len(), wrong.join("\n"));
}

/// phase's `ability_index` of every activated ability is ours. Mana abilities are never
/// options, so they are left out: they show only in the places of the others.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn ability_numbers() {
    let (mut wrong, mut seen) = (Vec::new(), 0);
    for name in list() {
        let Ok(r) = read(&name) else {
            wrong.push(format!("{name}: can't be read"));
            continue;
        };
        for (zone, theirs, ours) in &r.abilities {
            let [theirs, ours] = [theirs, ours].map(|l| l.iter().filter(|a| !a.1).copied().collect::<Vec<_>>());
            seen += theirs.len();
            if theirs != ours {
                wrong.push(format!("{name} ({zone:?}): {theirs:?} | {ours:?}"));
            }
        }
    }
    println!("{seen} abilities that are options");
    assert!(wrong.is_empty() && seen > 0, "{} cards and zones (phase | here):\n{}", wrong.len(), wrong.join("\n"));
}

/// What the reader relies on and can't see for itself. `Obj::usable_there` knows what an effect gave a single card. A permanent that gives
/// all cards of a graveyard flashback or the like isn't looked for: no card of the
/// format does. Power that is counted must be of a kind it can count. With another
/// format this test tells.
#[test]
#[ignore = "needs MTG_FORMAT and the card data"]
fn no_card_is_beyond_the_reader() {
    let pool = &cards().pool;
    let mut wrong = Vec::new();
    for name in list() {
        let d = pool.get(pool.lookup(&name).expect("a card"));
        if cards().card(pool.lookup(&name).expect("a card")).rule && d.printed.as_ref().is_none_or(|c| c.abilities.is_empty() && c.keywords.is_empty()) {
            wrong.push(format!("{name}: nothing shows whether it lost its abilities"));
        }
        for a in d.printed.iter().flat_map(|c| c.abilities.iter()) {
            if cards().card(pool.lookup(&name).expect("a card")).counted == Counted::Unknown {
                wrong.push(format!("{name}: power and toughness"));
            }
            if matches!(pool.ability(*a), AbilityDef::CardGrant(g) if grants_way(&g.grant)) {
                wrong.push(name.clone());
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Which cards of FDN may gain by a card spent for nothing (`floor/spent.rs`), looked
/// through by eye: they count, fetch or exile what lies in a graveyard, or go by the spells
/// cast. With one of them about, "does nothing" is no ban. The rule reads the compiled
/// cards; this list only shows a change of it.
#[test]
#[ignore = "needs MTG_FORMAT"]
fn the_cards_that_use_what_is_spent() {
    assert_eq!(std::env::var("MTG_FORMAT").as_deref(), Ok("set:FDN"), "the list is FDN's");
    let mut found: Vec<&str> = mtg_ai::ctx::ctx().vocab.names.iter().filter(|n| cards().named(n).is_some_and(|c| cards().card(c).uses_spent)).map(String::as_str).collect();
    found.sort_unstable();
    let known: Vec<&str> = KNOWN_TO_USE.split(';').map(|n| n.trim()).collect();
    assert_eq!(found, known);
}

const KNOWN_TO_USE: &str = "
Abyssal Harvester; Alesha, Who Laughs at Fate; Ambush Wolf; Angel of Finality; Archmage of Runes; Balmor, Battlemage Captain; Billowing Shriekmass;
Brineborn Cutthroat; Bulk Up; Cephalid Inkmage; Consuming Aberration; Crackling Cyclops; Crypt Feaster; Drake Hatcher; Dreadwing Scavenger;
Electroduplicate; Elementalist Adept; Elvish Regrower; Fiend Artisan; Fiendish Panda; Firebrand Archer; Firespitter Whelp; Flamewake Phoenix;
Heartfire Immolator; Inspiration from Beyond; Kaito, Cunning Infiltrator; Kiora, the Rising Tide; Kykar, Zephyr Awakener; Lightshell Duo;
Macabre Waltz; Muldrotha, the Gravetide; Progenitus; Quilled Greatwurm; Raise the Past; Reassembling Skeleton; Revenge of the Rats; Rise of the Dark Realms;
Rite of the Dragoncaller; Scavenging Ooze; Self-Reflection; Soul-Shackled Zombie; Sphinx of Forgotten Lore; Sun-Blessed Healer; Think Twice;
Thousand-Year Storm; Tinybones, Bauble Burglar; Tolarian Terror; Vampire Soulcaller; Zombify; Zul Ashur, Lich Lord";
