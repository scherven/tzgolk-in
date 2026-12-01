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
