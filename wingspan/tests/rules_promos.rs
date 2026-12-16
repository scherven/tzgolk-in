//! Rule tests for the promo packs (RULES-PROMOS.md), one or more per rule,
//! cited as §PR-x.y. The per-bird tests are in `tests/powers_promos*.rs`.

mod common;
mod promo_helpers;
use promo_helpers::*;
use wingspan::data::powers::{promo_power, Power};
use wingspan::data::{BonusFlag, BIRDS};
use wingspan::frame::HuntTest;

fn promo_names(set: Set) -> Vec<&'static str> {
    BIRDS.iter().filter(|b| b.set == set).map(|b| b.name).collect()
}

/// §PR-1.1 each pack is one set bit with its 25 birds, all encoded; the
/// `--sets` names and `all` include them; a core game has none of them.
#[test]
fn pr_1_1_packs_are_options() {
    for set in PROMOS {
        let names = promo_names(set);
        assert_eq!(names.len(), 25, "{set:?}");
        for n in &names {
            assert!(promo_power(n).is_some_and(|p| p != Power::None), "{n} has no encoding");
        }
        let cfg = wingspan::Config::with_sets(2, &[set]);
        let deck = GameState::all_birds_in_game(&cfg);
        assert_eq!(deck.len(), 180 + 25);
        assert!(names.iter().all(|n| deck.contains(card(n))));
    }
    let core = GameState::all_birds_in_game(&wingspan::Config::core(2));
    assert!(!core.contains(card("Canada Jay")));
    let m = wingspan::agent::parse_sets("core+promo-us+promo-asia").unwrap();
    assert_eq!(m, 1 | 1 << Set::PromoUs as u16 | 1 << Set::PromoAsia as u16);
    let all = wingspan::agent::parse_sets("all").unwrap();
    assert_eq!(all & wingspan::Config::PROMO_BITS, wingspan::Config::PROMO_BITS);
}

/// §PR-1.2 no pack needs another set: a "/" cost with [nectar] is paid with
/// its other foods without nectar, and no [nectar] is ever gained.
#[test]
fn pr_1_2_nectar_without_oceania() {
    let mut s = promo_sets(2, &[Set::PromoAsia], 3);
    let p = s.active.0;
    s.players[p as usize].food = [1, 0, 0, 0, 0, 0];
    let c = give(&mut s, p, "Purple Sunbird");
    assert!(steps(&s).contains(&Step::Card(c)), "payable with [inv] alone");
    assert_eq!(s.cfg.food_mask() & 1 << Food::Nectar as u8, 0);
}

/// §PR-1.3 a promo-only game has the round-end and game-end power phases.
#[test]
fn pr_1_3_teal_and_yellow_phases() {
    for set in PROMOS {
        assert!(wingspan::Config::with_sets(2, &[set]).game_end_powers());
    }
    let mut s = promo_sets(2, &[Set::PromoUk], 4);
    let p = s.active.0;
    put(&mut s, p, Habitat::Forest, "Eurasian Blackcap", 0);
    game_end(&mut s, p);
    assert!(matches!(top(&s), Frame::YellowPick { .. }), "{:?}", top(&s));
}

/// §PR-1.4 Coppersmith Barbet counts for Photographer only with Additional
/// Asian Avians; Blackpoll Warbler is no Anatomist bird.
#[test]
fn pr_1_4_bonus_terms() {
    let photo = bonus_id("Photographer");
    for (sets, want) in [(&[Set::Asia][..], 0), (&[Set::Asia, Set::PromoAsia][..], 1)] {
        let mut s = to_first_turn_cfg(wingspan::Config::with_sets(2, sets), 5);
        put(&mut s, 0, Habitat::Forest, "Coppersmith Barbet", 0);
        let pl = s.players[0];
        assert_eq!(wingspan::score::bonus_count_in(&s, &pl, photo, true), want, "{sets:?}");
    }
    assert!(!bird(card("Blackpoll Warbler")).has_bonus_flag(BonusFlag::Anatomist));
    assert!(bird(card("Lesser Prairie-Chicken")).has_bonus_flag(BonusFlag::Cartographer));
}

/// §PR-1.5 Historian stays in the bonus deck ([DECISION] P3).
#[test]
fn pr_1_5_historian_kept() {
    let s = promo(6);
    let h = bonus_id("Historian");
    let anywhere = s.bonus_deck.contains(h) || s.bonus_discard.contains(h) || (0..3).any(|p| s.players[p].bonus.contains(h));
    assert!(anywhere);
}

/// §PR-1.6 flightless (star wingspan) promo birds are wild for wingspan tests.
#[test]
fn pr_1_6_flightless_wild() {
    for n in ["Weka", "Great Spotted Kiwi", "South Island Takahē", "Yellow-Eyed Penguin"] {
        assert_eq!(bird(card(n)).wingspan, 0, "{n}");
        assert!(wingspan::power::hunt_pass(card(n), HuntTest::Below(10)));
        assert!(wingspan::power::hunt_pass(card(n), HuntTest::Over(500)));
    }
}

/// §PR-1.7 the sheets' beak clarifications are the data's beak column.
#[test]
fn pr_1_7_beaks() {
    use wingspan::data::Beak;
    assert_eq!(bird(card("American Wigeon")).beak, Beak::Both);
    assert_eq!(bird(card("Great Spotted Kiwi")).beak, Beak::Both);
    for n in ["Prairie Falcon", "Western Screech-Owl", "Great Grey Owl", "Greater Scaup", "Tawny Owl"] {
        assert_eq!(bird(card(n)).beak, Beak::NoBeak, "{n}");
    }
    for n in ["South Island Saddleback", "Stitchbird", "Indian Paradise Flycatcher"] {
        assert_eq!(bird(card(n)).beak, Beak::Left, "{n}");
    }
}

/// §PR-2.1 a bird played from the drawn cards is free: no food, no eggs.
#[test]
fn pr_2_1_free_play_costs_nothing() {
    let c = card("Great Grey Owl");
    assert!(engine::food_cost_src(c, 0, PlaySrc::Drawn(0, false)).is_free());
    assert!(!engine::food_cost_src(c, 0, PlaySrc::Action).is_free());
    assert_eq!(PlaySrc::Drawn(0, false).egg_discount(), 255);
    // From the tray: the tray card is offered, not hand cards.
    let mut s = promo(7);
    let p = s.active.0;
    let t = s.tray_cards().next().unwrap();
    afford(&mut s, p, bird(t).name);
    s.stack.push(Frame::PlayPick { p: Seat(p), src: PlaySrc::Tray });
    let ls = steps(&s);
    assert!(ls.iter().all(|st| match st {
        Step::Card(c) => s.tray.contains(&c.0),
        _ => true,
    }));
}

/// §PR-2.8 a copy power never copies a repeat or copy power (O17): Brown
/// Thrasher discards a tray Brown Thrasher-like copier without copying it.
#[test]
fn pr_2_8_copy_loop_guard() {
    let (mut s, p, h) = at_offer("Brown Thrasher", 8);
    // The tray: Phainopepla (a copier) only, so nothing can be copied.
    for k in 0..3 {
        if s.tray[k] != NO_BIRD {
            let c = CardId(s.tray[k]);
            s.tray[k] = NO_BIRD;
            s.discard.insert(c);
        }
    }
    let ph = card("Phainopepla");
    detach(&mut s, ph);
    s.tray[0] = ph.0;
    activate(&mut s, h);
    drive_until(&mut s, |s| matches!(top_x(s), Some(XFrame::TrayCopyPick { .. })));
    step(&mut s, Step::Card(ph));
    assert!(s.discard.contains(ph));
    assert!(!matches!(top_x(&s), Some(XFrame::MayCopy { .. })), "a copy power is never copied");
    let _ = p;
}

/// §PR-3.5 a bonus card scored before the game end is not doubled by
/// Western Yellow Wagtail; at the game end it is.
#[test]
fn pr_3_5_scored_now_not_doubled() {
    let mut s = promo(9);
    put(&mut s, 0, Habitat::Forest, "Western Yellow Wagtail", 0);
    let pl = s.players[0];
    let b = bonus_id("Photographer");
    assert_eq!(wingspan::score::bonus_count_in(&s, &pl, b, false), 1);
    assert_eq!(wingspan::score::bonus_count_in(&s, &pl, b, true), 2);
}

fn family(names: &[&str]) {
    for n in names {
        assert!(promo_power(n).is_some(), "{n} not a promo bird");
    }
}

/// §PR-6.1 revealed and kept draws.
#[test]
fn pr_6_1_family() {
    family(&["Acadian Flycatcher", "Ruddy Turnstone", "Fernbird", "Stitchbird", "Spotless Starling", "Great Grey Owl"]);
    assert_eq!(promo_power("New Zealand Scaup"), Some(Power::DeckSort { mask: 1, tuck_match: false }));
}

/// §PR-6.2 tucking.
#[test]
fn pr_6_2_family() {
    family(&["American Wigeon", "Harlequin Duck", "Prairie Falcon", "Whooper Swan", "Sand Martin", "Pinktail"]);
    assert_eq!(promo_power("New Zealand Falcon"), Some(Power::TuckSmallCache { below: 65 }));
}

/// §PR-6.3 food and caching.
#[test]
fn pr_6_3_family() {
    family(&["Canada Jay", "Ivory Gull", "Rock Ptarmigan", "Pine Grosbeak", "Crested Tit", "Taiwan Blue-Magpie"]);
}

/// §PR-6.4 eggs.
#[test]
fn pr_6_4_family() {
    family(&["American Cliff Swallow", "Cactus Wren", "Mountain Quail", "Greater Snow Goose", "Eurasian Siskin"]);
}

/// §PR-6.5 bonus cards.
#[test]
fn pr_6_5_family() {
    family(&["Black Rosy Finch", "Lesser Prairie-Chicken", "Black Robin", "Bengal Florican", "Steppe Eagle"]);
}

/// §PR-6.6 plays, copies, moves.
#[test]
fn pr_6_6_family() {
    family(&["Brown Creeper", "Black-Capped Chickadee", "Dovekie", "Alpine Swift", "Marsh Warbler", "Daurian Jackdaw"]);
}

/// §PR-6.7 pink powers: all promo pinks are pink.
#[test]
fn pr_6_7_family() {
    for n in ["Boat-Tailed Grackle", "California Scrub-Jay", "Laughing Gull", "Merlin", "Indian Courser", "Long-Tailed Cuckoo"] {
        assert_eq!(bird(card(n)).color, wingspan::data::PowerColor::Pink, "{n}");
    }
}

/// §PR-8.1 a card put back on top of the deck is known to whoever put it
/// there and hidden from the others; the next draw takes it.
#[test]
fn pr_8_1_known_deck_top() {
    use wingspan::determinize::{determinize, hidden_birds, view};
    let mut s = promo(10);
    let c = s.deck.iter().next().unwrap();
    s.deck_top[0] = c.0;
    s.players[0].seen.insert(c);
    assert!(!hidden_birds(&s, Seat(0)).contains(c));
    assert!(hidden_birds(&s, Seat(1)).contains(c));
    let mut r = rng();
    let mut moved = false;
    for _ in 0..20 {
        let t0 = determinize(&s, Seat(0), &mut r);
        assert_eq!(t0.deck_top[0], c.0, "the placer keeps it");
        let t1 = determinize(&s, Seat(1), &mut r);
        assert_eq!(view(&t1, Seat(1)), view(&s, Seat(1)));
        moved |= t1.deck_top[0] != c.0;
    }
    assert!(moved, "others see a random top card");
    // The next deck draw is that card, for sure.
    s.stack.push(Frame::DrawDeck { dest: DrawDest::Hand(Seat(1)) });
    assert_eq!(engine::chance_outcomes(&s), vec![(Outcome::Card(c), 1.0)]);
}

/// Review W2 (a): a known top card pushed below the 6 tracked ones by a
/// 7th put-back is somewhere in the deck: nobody keeps knowing it.
#[test]
fn w2_known_top_card_pushed_off_is_forgotten() {
    use wingspan::determinize::hidden_birds;
    let (mut s, p, h) = at_offer("Greater Scaup", 206);
    let known: Vec<CardId> = s.deck.iter().filter(|c| !["Mallard", "Killdeer", "Wood Duck"].contains(&bird(*c).name)).take(6).collect();
    for (i, &c) in known.iter().enumerate() {
        s.deck_top[i] = c.0;
        s.players[p as usize].seen.insert(c);
    }
    activate(&mut s, h);
    for name in ["Mallard", "Killdeer", "Wood Duck"] {
        draw_this(&mut s, name);
    }
    step(&mut s, Step::No); // tuck
    step(&mut s, Step::Card(card("Killdeer")));
    step(&mut s, Step::Card(card("Wood Duck")));
    step(&mut s, Step::Card(card("Mallard")));
    assert_eq!(&s.deck_top[..2], &[card("Wood Duck").0, card("Mallard").0]);
    for &c in &known[4..] {
        assert!(!s.deck_top.contains(&c.0));
        assert!(!s.players[p as usize].seen.contains(c), "dropped from the known top: forgotten");
        assert!(hidden_birds(&s, Seat(p)).contains(c));
    }
    for &c in &known[..4] {
        assert!(s.players[p as usize].seen.contains(c), "still a known top card");
    }
    wingspan::invariants::validate(&s).unwrap();
}

/// Review W2 (b): a card someone privately knew (here given to another
/// player) that is discarded and reshuffled into the deck is hidden again;
/// one the holder tucks from hand is known to the tucker only.
#[test]
fn w2_private_knowledge_ends_when_the_card_moves() {
    use wingspan::determinize::hidden_birds;
    let mut s = promo(11);
    let (o, q) = (Seat(0), Seat(1));
    let c = give(&mut s, 1, "Mallard");
    s.players[0].seen.insert(c); // o gave it to q
    assert!(!hidden_birds(&s, o).contains(c));
    s.players[1].hand.remove(c);
    s.discard_push(c);
    assert!(!s.players[0].seen.contains(c));
    // Reshuffled: the deck is the discard pile now.
    let deck = s.deck;
    s.deck = wingspan::cardset::CardSet::EMPTY;
    s.discard = s.discard.union(&deck);
    s.stack.push(Frame::DrawDeck { dest: DrawDest::Hand(q) });
    let other = s.discard.iter().find(|&d| d != c).unwrap();
    engine::apply_chance(&mut s, Outcome::Card(other));
    assert!(s.deck.contains(c));
    assert!(hidden_birds(&s, o).contains(c), "back in the deck: hidden from its old knower");

    // Tucked from hand by its holder: only the tucker knows which card.
    let mut s = promo(12);
    let c = give(&mut s, 1, "Killdeer");
    s.players[0].seen.insert(c);
    put(&mut s, 1, Habitat::Wetland, "American Avocet", 0);
    s.stack.push(Frame::Power(PFrame::TuckHand { p: q, slot: 10, then: None, depth: 0 }));
    step(&mut s, Step::Card(c));
    assert!(s.tucked.contains(c));
    assert!(!s.players[0].seen.contains(c) && s.players[1].seen.contains(c));
    assert!(hidden_birds(&s, o).contains(c));
}

/// Review W3, [DECISION] P14: a giver knows a given bonus card only while it
/// stays in the receiver's hand; discarded (and later drawn by anyone), it is
/// hidden again.
#[test]
fn w3_given_bonus_knowledge_ends_when_it_leaves_the_hand() {
    use wingspan::determinize::hidden_bonus;
    let mut s = promo(13);
    let (o, q, r) = (Seat(0), Seat(1), Seat(2));
    let b = s.players[1].bonus.iter().next().expect("q has a bonus card");
    s.players[0].gave_bonus.insert(b);
    assert!(!hidden_bonus(&s, o).contains(b), "the giver knows it");
    assert!(hidden_bonus(&s, r).contains(b));
    s.stack.push(Frame::Power(PFrame::BonusDiscardN { p: q, left: 1, min: 0 }));
    step(&mut s, Step::Bonus(b));
    assert!(s.bonus_discard.contains(b));
    assert!(!s.players[0].gave_bonus.contains(b));
    // Redrawn by another player: hidden from the old giver.
    s.bonus_discard.remove(b);
    s.players[2].bonus.insert(b);
    assert!(hidden_bonus(&s, o).contains(b));
}

/// Magenta Petrel's card to give is named by its pending frame: a
/// determinization for another seat moves that card, and the frame follows
/// it (else the card would be given from where it no longer is). The others'
/// observation does not show which card it is (P14).
#[test]
fn petrel_give_follows_determinization() {
    use wingspan::determinize::determinize;
    let mut s = promo(14);
    let (p, o) = (Seat(1), Seat(0));
    let b = s.players[1].bonus.iter().next().expect("a bonus card");
    put(&mut s, 1, Habitat::Wetland, "Mallard", 0);
    s.stack.push(Frame::Power(PFrame::Promo(XFrame::PetrelGive { p, slot: 10, stage: 1, b: b.0 })));
    let mut r = rng();
    for _ in 0..30 {
        let mut t = determinize(&s, o, &mut r);
        let Some(Frame::Power(PFrame::Promo(XFrame::PetrelGive { b: tb, .. }))) = t.stack.top().copied() else { panic!() };
        assert!(t.players[1].bonus.contains(BonusId(tb)), "the named card is in the giver's hand");
        assert!(wingspan::encode::encode(&t, o).dense == wingspan::encode::encode(&s, o).dense, "no leak of the card");
        step(&mut t, Step::Seat(Seat(2)));
        assert!(t.players[2].bonus.contains(BonusId(tb)));
        wingspan::invariants::validate(&t).unwrap();
    }
}
