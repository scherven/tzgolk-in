//! One test per rule, set up by hand. Page numbers are the Roxley rulebook's.
mod common;
use brass::data::*;
use brass::engine::{self, Step, MERCHANT_BEER};
use brass::state::*;
use common::*;

// ------------------------------------------------------------------- data

#[test]
fn deck_sizes_give_the_rulebook_round_counts() {
    // p.6: 10 / 9 / 8 rounds per era at 2 / 3 / 4 players.
    for (n, size) in [(2, 40), (3, 54), (4, 64)] {
        let total: u32 = DECK[n - 2].iter().map(|&x| x as u32).sum();
        assert_eq!(total, size, "{n} players");
    }
}

#[test]
fn player_mat_matches_the_component_list() {
    // p.1: 11 Manufacturers, 11 Cotton Mills, 7 Breweries, 5 Potteries, 4 Iron Works, 7 Coal Mines.
    let want = [(COTTON, 11), (COAL, 7), (IRON, 4), (MANU, 11), (POTTERY, 5), (BREWERY, 7)];
    for (ind, k) in want {
        assert_eq!(MAT[ind as usize].len(), k, "{}", IND_NAME[ind as usize]);
        let levels: Vec<u8> = MAT[ind as usize].iter().map(|t| t.level).collect();
        assert!(levels.windows(2).all(|w| w[0] <= w[1]), "mat stack sorted");
    }
    assert_eq!(MAT.iter().map(|m| m.len()).sum::<usize>(), 45, "45 Industry tiles per colour");
}

#[test]
fn merchant_tiles_fill_the_spaces_in_play() {
    for n in 2..=4u8 {
        let tiles: u8 = MERCHANT_TILES[n as usize - 2].iter().sum();
        let spaces = MSPACES.iter().filter(|m| m.1 <= n).count() as u8;
        assert_eq!(tiles, spaces, "{n} players");
    }
}

#[test]
fn income_track() {
    assert_eq!(income_level(10), 0);
    assert_eq!(income_level(0), -10);
    assert_eq!(income_level(11), 1);
    assert_eq!(income_level(12), 1);
    assert_eq!(income_level(13), 2);
    assert_eq!(income_level(30), 10);
    assert_eq!(income_level(31), 11);
    assert_eq!(income_level(60), 20);
    assert_eq!(income_level(61), 21);
    assert_eq!(income_level(96), 29);
    assert_eq!(income_level(99), 30);
    for lvl in -10..=30 {
        let sp = top_space(lvl);
        assert_eq!(income_level(sp), lvl, "top space of level {lvl}");
        if sp < 99 {
            assert_eq!(income_level(sp + 1), lvl + 1, "space after the top of {lvl}");
        }
    }
}

#[test]
fn market_prices() {
    // Coal Market starts with 13: the next cube costs £1; once empty, £8.
    assert_eq!(market_buy_price(13, COAL_CAP, COAL_EMPTY_PRICE), 1);
    assert_eq!(market_buy_price(12, COAL_CAP, COAL_EMPTY_PRICE), 2);
    assert_eq!(market_buy_price(1, COAL_CAP, COAL_EMPTY_PRICE), 7);
    assert_eq!(market_buy_price(0, COAL_CAP, COAL_EMPTY_PRICE), 8);
    assert_eq!(market_buy_price(0, IRON_CAP, IRON_EMPTY_PRICE), 6);
    assert_eq!(market_buy_price(8, IRON_CAP, IRON_EMPTY_PRICE), 2);
    // Selling fills the most expensive empty space.
    assert_eq!(market_sell_price(13, COAL_CAP), 1);
    assert_eq!(market_sell_price(0, COAL_CAP), 7);
    assert_eq!(market_sell_price(0, IRON_CAP), 5);
}

#[test]
fn every_line_touches_real_locations() {
    for l in 0..N_LINK as u8 {
        let line = &LINES[l as usize];
        assert!(line.canal || line.rail);
        for &x in line_locs(l) {
            assert!((x as usize) < N_LOC);
        }
    }
    // Farm Breweries: Cannock's needs its own Link; the southern one sits on
    // the Kidderminster-Worcester line (p.9).
    let k = link(loc("Kidderminster"), loc("Worcester"));
    assert!(line_locs(k).contains(&FARM_S));
    link(loc("Cannock"), FARM_N);
}

// ------------------------------------------------------------------ build

#[test]
fn build_uses_a_single_icon_space_first() {
    // Build Action 2. Stoke: #1 cotton/manu, #2 pottery/iron, #3 manu.
    let mut s = blank(4, 0, 2);
    let stoke = loc("Stoke");
    s.links[link(stoke, WARRINGTON) as usize] = 1; // market coal reachable
    give(&mut s, 0, &[stoke]);
    let b = builds(&s);
    assert!(b.contains(&(stoke, slot(stoke, 2), MANU)));
    assert!(!b.contains(&(stoke, slot(stoke, 0), MANU)), "the manu-only space is free");
    assert!(b.contains(&(stoke, slot(stoke, 0), COTTON)));
    put(&mut s, slot(stoke, 2), 1, MANU, 1, false, 0);
    assert!(builds(&s).contains(&(stoke, slot(stoke, 0), MANU)));
}

#[test]
fn canal_era_one_tile_per_location() {
    let mut s = blank(4, 0, 2);
    let w = loc("Worcester");
    put(&mut s, slot(w, 0), 0, COTTON, 1, false, 0);
    give(&mut s, 0, &[w]);
    assert!(builds(&s).iter().all(|&(_, sl, _)| slot_loc(sl) != w || sl == slot(w, 0)));
    // Rail Era: several tiles per location are fine.
    s.era = 1;
    mat_at(&mut s, 0, COTTON, 2);
    s.links[link(w, GLOUCESTER) as usize] = 1;
    assert!(builds(&s).contains(&(w, slot(w, 1), COTTON)));
}

#[test]
fn industry_cards_need_your_network_location_cards_do_not() {
    let mut s = blank(4, 0, 2);
    let (stoke, leek, dudley) = (loc("Stoke"), loc("Leek"), loc("Dudley"));
    put(&mut s, slot(stoke, 0), 0, COTTON, 1, false, 0);
    give(&mut s, 0, &[CARD_COAL]);
    assert!(builds(&s).is_empty(), "no coal space in the network");
    s.links[link(stoke, leek) as usize] = 0;
    let b = builds(&s);
    assert!(b.contains(&(CARD_COAL, slot(leek, 1), COAL)));
    assert!(!b.iter().any(|&(_, sl, _)| slot_loc(sl) == dudley));
    give(&mut s, 0, &[dudley]);
    assert!(builds(&s).contains(&(dudley, slot(dudley, 0), COAL)), "a Location card builds outside the network");
}

#[test]
fn with_no_tiles_an_industry_card_builds_anywhere() {
    let mut s = blank(4, 0, 2);
    give(&mut s, 0, &[CARD_COAL]);
    let dudley = loc("Dudley");
    assert!(builds(&s).contains(&(CARD_COAL, slot(dudley, 0), COAL)));
}

#[test]
fn farm_breweries_take_brewery_or_wild_industry_cards_only() {
    let mut s = blank(4, 0, 2);
    let cannock = loc("Cannock");
    s.links[link(cannock, FARM_N) as usize] = 0;
    let farm = slot(FARM_N, 0);
    give(&mut s, 0, &[cannock, WILD_LOC, CARD_BREWERY, WILD_IND]);
    let b = builds(&s);
    assert!(b.contains(&(CARD_BREWERY, farm, BREWERY)));
    assert!(b.contains(&(WILD_IND, farm, BREWERY)));
    assert!(!b.contains(&(cannock, farm, BREWERY)));
    assert!(!b.contains(&(WILD_LOC, farm, BREWERY)));
}

#[test]
fn canal_and_rail_level_restrictions() {
    let mut s = blank(4, 1, 2);
    let w = loc("Worcester");
    give(&mut s, 0, &[w]);
    s.links[link(w, GLOUCESTER) as usize] = 1;
    assert!(builds(&s).is_empty(), "level I Cotton Mill can't be built in the Rail Era");
    // Pottery I can (Things to Remember).
    let stafford = loc("Stafford");
    give(&mut s, 0, &[stafford]);
    s.players[0].money = 40;
    assert!(builds(&s).contains(&(stafford, slot(stafford, 1), POTTERY)));
    // Brewery IV / Pottery V: Rail only.
    let mut c = blank(4, 0, 2);
    mat_at(&mut c, 0, POTTERY, 5);
    c.players[0].money = 60;
    c.links[link(stafford, loc("Stone")) as usize] = 1;
    c.links[link(loc("Stone"), loc("Stoke")) as usize] = 1;
    c.links[link(loc("Stoke"), WARRINGTON) as usize] = 1;
    give(&mut c, 0, &[stafford]);
    assert!(!builds(&c).iter().any(|&(_, _, i)| i == POTTERY));
}

// ---------------------------------------------------------------- resources

#[test]
fn coal_comes_from_the_closest_mines_with_a_choice_on_ties() {
    let mut s = blank(4, 0, 2);
    let (brum, dudley, tam, wolves) = (loc("Birmingham"), loc("Dudley"), loc("Tamworth"), loc("Wolverhampton"));
    s.links[link(brum, dudley) as usize] = 1;
    s.links[link(brum, tam) as usize] = 1;
    s.links[link(dudley, wolves) as usize] = 1;
    put(&mut s, slot(dudley, 0), 1, COAL, 2, false, 3);
    put(&mut s, slot(tam, 0), 2, COAL, 2, false, 3);
    put(&mut s, slot(wolves, 1), 3, COAL, 2, false, 3);
    give(&mut s, 0, &[brum, brum]);
    engine::apply_step(&mut s, Step::Build { card: brum, slot: slot(brum, 2), ind: IRON });
    let mut ls = engine::legal_steps(&s);
    ls.sort();
    let mut want = vec![Step::CoalFrom { slot: slot(dudley, 0) }, Step::CoalFrom { slot: slot(tam, 0) }];
    want.sort();
    assert_eq!(ls, want, "Wolverhampton is 2 Links away");
    engine::apply_step(&mut s, Step::CoalFrom { slot: slot(tam, 0) });
    assert_eq!(s.slots[slot(tam, 0) as usize].cubes, 2);
    assert_eq!(s.slots[slot(brum, 2) as usize].owner, 0);
}

#[test]
fn market_coal_needs_a_merchant_connection() {
    let mut s = blank(4, 0, 2);
    let (brum, dudley) = (loc("Birmingham"), loc("Dudley"));
    give(&mut s, 0, &[dudley, dudley]); // two cards, so the turn doesn't end
    assert!(!builds(&s).iter().any(|&(_, _, i)| i == IRON), "Iron Works needs coal");
    s.links[link(brum, dudley) as usize] = 1;
    s.links[link(brum, OXFORD) as usize] = 1;
    assert!(builds(&s).contains(&(dudley, slot(dudley, 1), IRON)));
    engine::apply_step(&mut s, Step::Build { card: dudley, slot: slot(dudley, 1), ind: IRON });
    // £5 + £1 coal; then iron to the market: 8 -> 10 at £1 each.
    assert_eq!(s.coal, COAL_START - 1);
    assert_eq!(s.iron, IRON_CAP);
    assert_eq!(s.players[0].money, 17 - 6 + 2);
    assert_eq!(s.players[0].spent, 6);
    assert_eq!(s.slots[slot(dudley, 1) as usize].cubes, 2);
    assert!(!s.slots[slot(dudley, 1) as usize].flipped);
}

#[test]
fn an_empty_coal_market_still_sells_at_8() {
    let mut s = blank(4, 0, 2);
    let (brum, dudley) = (loc("Birmingham"), loc("Dudley"));
    s.links[link(brum, dudley) as usize] = 1;
    s.links[link(brum, OXFORD) as usize] = 1;
    s.coal = 0;
    s.players[0].money = 12;
    give(&mut s, 0, &[dudley]);
    assert!(!builds(&s).contains(&(dudley, slot(dudley, 1), IRON)), "£5 + £8 > £12");
    s.players[0].money = 13;
    assert!(builds(&s).contains(&(dudley, slot(dudley, 1), IRON)));
}

#[test]
fn iron_comes_free_from_any_iron_works() {
    let mut s = blank(4, 0, 2);
    let (cbd, stafford) = (loc("Coalbrookdale"), loc("Stafford"));
    put(&mut s, slot(cbd, 1), 1, IRON, 2, false, 1);
    give(&mut s, 0, &[stafford, stafford]);
    engine::apply_step(&mut s, Step::Build { card: stafford, slot: slot(stafford, 0), ind: BREWERY });
    assert_eq!(s.iron, IRON_START, "no market iron while an Iron Works has some");
    assert_eq!(s.players[0].money, 17 - 5);
    let iw = s.slots[slot(cbd, 1) as usize];
    assert!(iw.flipped && iw.cubes == 0, "last iron flips the Iron Works");
    assert_eq!(s.players[1].inc, START_INCOME_SPACE + 3);
    // A Brewery built in the Canal Era gets 1 beer.
    assert_eq!(s.slots[slot(stafford, 0) as usize].cubes, 1);
}

#[test]
fn coal_mines_sell_to_the_market_only_when_connected_to_a_merchant() {
    let mut s = blank(4, 0, 2);
    let dudley = loc("Dudley");
    give(&mut s, 0, &[dudley, dudley]);
    let mut t = s;
    engine::apply_step(&mut t, Step::Build { card: dudley, slot: slot(dudley, 0), ind: COAL });
    assert_eq!(t.coal, COAL_START);
    assert_eq!(t.slots[slot(dudley, 0) as usize].cubes, 2);
    s.links[link(dudley, loc("Birmingham")) as usize] = 1;
    s.links[link(loc("Birmingham"), OXFORD) as usize] = 1;
    engine::apply_step(&mut s, Step::Build { card: dudley, slot: slot(dudley, 0), ind: COAL });
    assert_eq!(s.coal, COAL_CAP);
    assert_eq!(s.slots[slot(dudley, 0) as usize].cubes, 1, "market full after one cube");
    assert_eq!(s.players[0].money, 17 - 5 + 1);
}

// ------------------------------------------------------------------- sell

fn sell_setup() -> GameState {
    let mut s = blank(4, 0, 2);
    let w = loc("Worcester");
    put(&mut s, slot(w, 0), 0, COTTON, 1, false, 0);
    s.links[link(w, GLOUCESTER) as usize] = 1;
    s.mtile = [M_NONE; N_MSPACE];
    s.mbeer = [false; N_MSPACE];
    s.mtile[1] = M_COTTON; // Gloucester
    s.mbeer[1] = true;
    s.mtile[2] = M_BLANK;
    s.mtile[3] = M_MANU; // Oxford
    s.mbeer[3] = true;
    for sp in 4..N_MSPACE {
        s.mtile[sp] = M_BLANK;
    }
    s.mtile[0] = M_BLANK;
    give(&mut s, 0, &[w, w]);
    s
}

#[test]
fn sell_with_merchant_beer_takes_the_bonus() {
    let mut s = sell_setup();
    let w = loc("Worcester");
    let sl = slot(w, 0);
    assert!(has(&s, Step::Sell { slot: sl, mloc: GLOUCESTER }));
    engine::apply_step(&mut s, Step::Sell { slot: sl, mloc: GLOUCESTER });
    // The only beer is the merchant's: taken, and Gloucester's develop follows.
    assert!(!s.mbeer[1]);
    assert!(matches!(s.stack.top(), Some(Frame::Gloucester)));
    assert!(has(&s, Step::Stop));
    engine::apply_step(&mut s, Step::Develop { ind: COAL });
    assert_eq!(s.players[0].mat[COAL as usize], 1, "developed without iron");
    assert_eq!(s.iron, IRON_START);
    assert!(s.slots[sl as usize].flipped);
    assert_eq!(s.players[0].inc, START_INCOME_SPACE + 5);
}

#[test]
fn sell_needs_a_buying_merchant_connection_and_beer() {
    let mut s = sell_setup();
    let sl = slot(loc("Worcester"), 0);
    assert!(!has(&s, Step::Sell { slot: sl, mloc: OXFORD }), "not connected, and Oxford buys goods");
    s.mbeer[1] = false;
    assert!(!has(&s, Step::Sell { slot: sl, mloc: GLOUCESTER }), "no beer");
    // An opponent's Brewery counts only if connected; your own always does.
    let cbd = loc("Coalbrookdale");
    put(&mut s, slot(cbd, 0), 1, BREWERY, 2, false, 1);
    assert!(!has(&s, Step::Sell { slot: sl, mloc: GLOUCESTER }));
    put(&mut s, slot(cbd, 0), 0, BREWERY, 2, false, 1);
    assert!(has(&s, Step::Sell { slot: sl, mloc: GLOUCESTER }));
}

#[test]
fn oxford_bonus_is_two_income_spaces() {
    let mut s = sell_setup();
    let brum = loc("Birmingham");
    put(&mut s, slot(brum, 1), 0, MANU, 1, false, 0);
    s.links[link(brum, OXFORD) as usize] = 1;
    s.slots[slot(loc("Worcester"), 0) as usize] = Slot::EMPTY;
    engine::apply_step(&mut s, Step::Sell { slot: slot(brum, 1), mloc: OXFORD });
    // Manufacturer I flips (+5 spaces), plus Oxford's +2 spaces.
    assert_eq!(s.players[0].inc, START_INCOME_SPACE + 5 + 2);
}

#[test]
fn merchant_beer_is_an_option_not_a_must() {
    let mut s = sell_setup();
    let cbd = loc("Coalbrookdale");
    put(&mut s, slot(cbd, 0), 0, BREWERY, 2, false, 1);
    engine::apply_step(&mut s, Step::Sell { slot: slot(loc("Worcester"), 0), mloc: GLOUCESTER });
    let mut ls = engine::legal_steps(&s);
    ls.sort();
    assert_eq!(ls, vec![Step::BeerFrom { src: slot(cbd, 0) }, Step::BeerFrom { src: MERCHANT_BEER + 1 }]);
}

// ---------------------------------------------------------------- overbuild

#[test]
fn overbuild_an_opponents_mine_only_when_coal_is_gone() {
    let mut s = blank(4, 0, 2);
    let dudley = loc("Dudley");
    put(&mut s, slot(dudley, 0), 1, COAL, 1, false, 1);
    mat_at(&mut s, 0, COAL, 2);
    give(&mut s, 0, &[dudley]);
    let ob = (dudley, slot(dudley, 0), COAL);
    assert!(!builds(&s).contains(&ob));
    s.slots[slot(dudley, 0) as usize].cubes = 0;
    s.slots[slot(dudley, 0) as usize].flipped = true;
    assert!(!builds(&s).contains(&ob), "the Coal Market still has coal");
    s.coal = 0;
    assert!(builds(&s).contains(&ob));
    // An opponent's Cotton Mill can never be overbuilt.
    let w = loc("Worcester");
    put(&mut s, slot(w, 0), 1, COTTON, 1, true, 0);
    put(&mut s, slot(w, 1), 1, COTTON, 1, true, 0);
    mat_at(&mut s, 0, COTTON, 2);
    give(&mut s, 0, &[w]);
    assert!(!builds(&s).iter().any(|&(_, sl, _)| slot_loc(sl) == w));
}

#[test]
fn overbuild_your_own_tile_of_any_industry() {
    let mut s = blank(4, 0, 2);
    let w = loc("Worcester");
    put(&mut s, slot(w, 0), 0, COTTON, 1, true, 0);
    mat_at(&mut s, 0, COTTON, 2);
    s.links[link(w, GLOUCESTER) as usize] = 1; // coal from the market
    give(&mut s, 0, &[w]);
    let b = builds(&s);
    assert!(b.contains(&(w, slot(w, 0), COTTON)));
    assert!(!b.contains(&(w, slot(w, 1), COTTON)), "a second tile in Worcester in the Canal Era");
}

// ------------------------------------------------------------------ network

#[test]
fn canal_links_cost_3_and_extend_the_network() {
    let mut s = blank(4, 0, 2);
    let w = loc("Worcester");
    put(&mut s, slot(w, 0), 0, COTTON, 1, false, 0);
    give(&mut s, 0, &[w]);
    let ls = engine::legal_steps(&s);
    let nets: Vec<u8> = ls.iter().filter_map(|st| if let Step::Network { link } = st { Some(*link) } else { None }).collect();
    let mut want = vec![link(w, GLOUCESTER), link(w, loc("Birmingham")), link(w, loc("Kidderminster"))];
    want.sort();
    let mut got = nets.clone();
    got.sort();
    assert_eq!(got, want);
    engine::apply_step(&mut s, Step::Network { link: link(w, GLOUCESTER) });
    assert_eq!(s.players[0].money, 14);
}

#[test]
fn a_player_has_only_14_link_tiles() {
    let mut s = blank(4, 0, 2);
    let w = loc("Worcester");
    put(&mut s, slot(w, 0), 0, COTTON, 1, false, 0);
    give(&mut s, 0, &[w]);
    s.players[0].money = 100;
    let canal: Vec<u8> = (0..N_LINK as u8).filter(|&l| LINES[l as usize].canal).collect();
    let nets = |s: &GameState| engine::legal_steps(s).iter().filter(|st| matches!(st, Step::Network { .. })).count();
    for &l in canal.iter().filter(|&&l| !line_locs(l).contains(&w)).take(13) {
        s.links[l as usize] = 0;
    }
    assert!(nets(&s) > 0, "13 Links placed: one tile left");
    let l14 = *canal.iter().find(|&&l| !line_locs(l).contains(&w) && s.links[l as usize] == NONE).unwrap();
    s.links[l14 as usize] = 0;
    assert_eq!(nets(&s), 0, "all 14 Link tiles are on the board");
}

#[test]
fn two_rail_links_cost_15_and_brewery_beer() {
    let mut s = blank(4, 1, 2);
    let (cannock, walsall, stafford, wolves) = (loc("Cannock"), loc("Walsall"), loc("Stafford"), loc("Wolverhampton"));
    put(&mut s, slot(cannock, 1), 0, COAL, 2, false, 3);
    put(&mut s, slot(walsall, 1), 0, BREWERY, 2, false, 1);
    give(&mut s, 0, &[cannock, cannock]);
    let mut t = s;
    engine::apply_step(&mut s, Step::Network { link: link(cannock, stafford) });
    assert!(matches!(s.stack.top(), Some(Frame::NetworkMore)));
    assert_eq!(s.slots[slot(cannock, 1) as usize].cubes, 2);
    engine::apply_step(&mut s, Step::Network { link: link(cannock, wolves) });
    assert_eq!(s.players[0].money, 17 - 15);
    assert_eq!(s.slots[slot(cannock, 1) as usize].cubes, 1);
    assert!(s.slots[slot(walsall, 1) as usize].flipped, "the beer came from the Brewery");
    // Merchant beer can't pay for the second Link.
    t.slots[slot(walsall, 1) as usize] = Slot::EMPTY;
    t.mbeer = [true; N_MSPACE];
    engine::apply_step(&mut t, Step::Network { link: link(cannock, stafford) });
    assert!(!matches!(t.stack.top(), Some(Frame::NetworkMore)), "only Stop, taken automatically");
}

#[test]
fn rail_links_need_connected_coal() {
    let mut s = blank(4, 1, 2);
    let (cannock, stafford) = (loc("Cannock"), loc("Stafford"));
    put(&mut s, slot(cannock, 0), 0, MANU, 2, false, 0);
    give(&mut s, 0, &[cannock]);
    assert!(!has(&s, Step::Network { link: link(cannock, stafford) }), "no coal and no merchant");
    put(&mut s, slot(stafford, 0), 1, BREWERY, 2, false, 2);
    put(&mut s, slot(loc("Stone"), 1), 2, COAL, 2, false, 1);
    s.links[link(stafford, loc("Stone")) as usize] = 2;
    assert!(has(&s, Step::Network { link: link(cannock, stafford) }), "coal at Stone is connected once the Link is placed");
}

// ----------------------------------------------------- develop, loan, scout

#[test]
fn lightbulb_potteries_cannot_be_developed() {
    let mut s = blank(4, 0, 2);
    give(&mut s, 0, &[0]);
    assert!(!has(&s, Step::Develop { ind: POTTERY }));
    mat_at(&mut s, 0, POTTERY, 2);
    assert!(has(&s, Step::Develop { ind: POTTERY }));
    mat_at(&mut s, 0, POTTERY, 3);
    assert!(!has(&s, Step::Develop { ind: POTTERY }));
}

#[test]
fn develop_twice_pays_two_iron() {
    let mut s = blank(4, 0, 2);
    give(&mut s, 0, &[0, 0]);
    engine::apply_step(&mut s, Step::Develop { ind: COTTON });
    assert!(matches!(s.stack.top(), Some(Frame::DevelopMore)));
    engine::apply_step(&mut s, Step::Develop { ind: COTTON });
    assert_eq!(s.players[0].mat[COTTON as usize], 2);
    assert_eq!(s.iron, IRON_START - 2);
    // Iron Market 8 -> 6: two cubes from the £2 spaces.
    assert_eq!(s.players[0].money, 17 - 2 - 2);
}

#[test]
fn loans_stop_at_income_minus_10() {
    let mut s = blank(4, 0, 2);
    s.actions = 9;
    give(&mut s, 0, &[0, 0, 0]);
    s.players[0].inc = top_space(-7);
    assert!(has(&s, Step::Loan));
    engine::apply_step(&mut s, Step::Loan);
    assert_eq!(s.players[0].money, 47);
    assert_eq!(s.players[0].income(), -10);
    s.players[0].inc = top_space(-8);
    assert!(!has(&s, Step::Loan));
    // From the middle of a level: back 3 levels, to the top of the new level.
    s.players[0].inc = 15; // level 3
    engine::apply_step(&mut s, Step::Loan);
    assert_eq!(s.players[0].inc, top_space(0));
}

#[test]
fn scout_needs_three_cards_and_no_wild() {
    let mut s = blank(4, 0, 2);
    give(&mut s, 0, &[0, 1]);
    assert!(!has(&s, Step::Scout));
    give(&mut s, 0, &[2]);
    assert!(has(&s, Step::Scout));
    engine::apply_step(&mut s, Step::Scout);
    while matches!(s.stack.top(), Some(Frame::Discard { .. })) {
        let st = engine::legal_steps(&s)[0];
        engine::apply_step(&mut s, st);
    }
    assert_eq!(s.players[0].hand[WILD_LOC as usize], 1);
    assert_eq!(s.players[0].hand[WILD_IND as usize], 1);
    assert_eq!(s.players[0].hand_size(), 2);
    give(&mut s, 0, &[3, 4, 5]);
    assert!(!has(&s, Step::Scout));
}

// ------------------------------------------------------- end of round / era

#[test]
fn turn_order_by_spending_with_stable_ties() {
    let mut s = blank(3, 0, 0);
    s.order = [2, 0, 1, 3];
    s.players[2].spent = 5;
    s.players[0].spent = 9;
    s.players[1].spent = 5;
    for p in 0..3 {
        s.players[p].hand[0] = 1; // not the end of the era
    }
    s.stack = Stack::new();
    s.stack.push(Frame::RoundEnd);
    engine::settle(&mut s);
    assert_eq!(&s.order[..3], &[2, 1, 0]);
    assert!(s.players[..3].iter().all(|p| p.spent == 0));
}

#[test]
fn negative_income_shortfall_sells_tiles_then_costs_vp() {
    let mut s = blank(2, 0, 0);
    s.players[0].inc = top_space(-5);
    s.players[0].money = 2;
    put(&mut s, slot(loc("Worcester"), 0), 0, COTTON, 1, false, 0);
    s.players[1].inc = top_space(-5);
    s.players[1].money = 2;
    s.players[1].vp = 4;
    for p in 0..2 {
        s.players[p].hand[0] = 1;
    }
    s.stack = Stack::new();
    s.stack.push(Frame::RoundEnd);
    engine::settle(&mut s);
    // Seat 0: the one tile is removed for £6, then pays 5.
    assert_eq!(s.players[0].money, 3);
    assert!(s.slots[slot(loc("Worcester"), 0) as usize].is_empty());
    // Seat 1: no tiles, so £3 short = 3 VP.
    assert_eq!(s.players[1].money, 0);
    assert_eq!(s.players[1].vp, 1);
}

#[test]
fn shortfall_never_removes_zero_value_tiles() {
    // Ruling 13: Pottery II (£0) raises nothing, so it is not offered; with
    // only it left, the debt is paid in VP and the tile stays.
    let mut s = blank(2, 0, 0);
    let stoke = loc("Stoke-on-Trent");
    let pot = slot(stoke, 1);
    put(&mut s, pot, 0, POTTERY, 2, true, 0);
    s.players[0].inc = top_space(-5);
    s.players[0].money = 2;
    s.players[0].vp = 10;
    for p in 0..2 {
        s.players[p].hand[0] = 1;
    }
    s.stack = Stack::new();
    s.stack.push(Frame::RoundEnd);
    engine::settle(&mut s);
    assert!(!s.slots[pot as usize].is_empty(), "the £0 tile stays");
    assert_eq!(s.players[0].money, 0);
    assert_eq!(s.players[0].vp, 7);

    // With a cotton mill too, only the mill is offered.
    let mut s = blank(2, 0, 0);
    put(&mut s, pot, 0, POTTERY, 2, true, 0);
    let mill = slot(loc("Worcester"), 0);
    put(&mut s, mill, 0, COTTON, 1, false, 0);
    s.players[0].inc = top_space(-10);
    s.players[0].money = 0;
    s.stack = Stack::new();
    s.stack.push(Frame::Shortfall { p: 0, owed: 10 });
    let legal = engine::legal_steps(&s);
    assert_eq!(legal, vec![Step::RemoveTile { slot: mill }]);
}

#[test]
fn era_scoring_counts_links_then_flipped_tiles() {
    let mut s = blank(4, 0, 0);
    let brum = loc("Birmingham");
    s.links[link(brum, OXFORD) as usize] = 0;
    s.links[link(brum, loc("Coventry")) as usize] = 1;
    put(&mut s, slot(brum, 2), 0, IRON, 2, true, 0); // link 1, 5 VP
    put(&mut s, slot(brum, 0), 1, COTTON, 1, false, 0); // unflipped: no link icons
    put(&mut s, slot(brum, 1), 2, MANU, 1, true, 0); // link 2, 3 VP
    engine::score_era(&mut s);
    // Seat 0: link Birmingham (1+2) + Oxford (2) = 5, plus Iron Works II 5.
    assert_eq!(s.players[0].vp, 10);
    // Seat 1: link Birmingham (3) + Coventry (0) = 3.
    assert_eq!(s.players[1].vp, 3);
    assert_eq!(s.players[2].vp, 3);
    assert!(s.links.iter().all(|&o| o == NONE));
}

#[test]
fn end_of_canal_era_removes_level_one_and_resets() {
    let mut s = blank(4, 0, 0);
    let brum = loc("Birmingham");
    put(&mut s, slot(brum, 2), 0, IRON, 2, true, 0);
    put(&mut s, slot(brum, 1), 2, MANU, 1, true, 0);
    s.mbeer = [false; N_MSPACE];
    s.stack = Stack::new();
    s.stack.push(Frame::EraCheck);
    engine::settle(&mut s);
    assert_eq!(s.era, 1);
    assert!(!s.slots[slot(brum, 2) as usize].is_empty(), "level II stays");
    assert!(s.slots[slot(brum, 1) as usize].is_empty(), "level I goes");
    for sp in 0..N_MSPACE {
        assert_eq!(s.mbeer[sp], s.mtile[sp] != M_BLANK && s.mtile[sp] != M_NONE);
    }
    assert_eq!(s.deck, DECK[2]);
    assert!(matches!(engine::node(&s), engine::Node::Chance), "dealing new hands");
}

#[test]
fn no_income_after_the_last_rail_round() {
    let mut s = blank(2, 1, 0);
    s.players[0].inc = top_space(10);
    s.players[0].money = 0;
    s.stack = Stack::new();
    s.stack.push(Frame::RoundEnd);
    engine::settle(&mut s);
    assert!(s.over);
    assert_eq!(s.players[0].money, 0);
}

#[test]
fn winner_ties_break_on_income_then_money() {
    let mut s = blank(3, 1, 0);
    s.over = true;
    for p in 0..3 {
        s.players[p].vp = 50;
        s.players[p].inc = top_space(5);
        s.players[p].money = 3;
    }
    s.players[1].inc = top_space(6);
    assert_eq!(engine::winners(&s), vec![1]);
    s.players[1].inc = top_space(5);
    s.players[2].money = 4;
    assert_eq!(engine::winners(&s), vec![2]);
    s.players[2].money = 3;
    assert_eq!(engine::winners(&s), vec![0, 1, 2]);
}

// ------------------------------------------------------------ hidden info

#[test]
fn determinize_keeps_what_the_observer_knows() {
    use rand::rngs::SmallRng;
    use rand::SeedableRng;
    let mut rng = SmallRng::seed_from_u64(3);
    let mut s = brass::new_game(brass::Config::new(4));
    while engine::node(&s) == engine::Node::Chance {
        let o = engine::sample_chance(&s, &mut rng);
        engine::apply_chance(&mut s, o);
    }
    s.players[2].hand[WILD_IND as usize] = 1; // public
    for seed in 0..20 {
        let mut r = SmallRng::seed_from_u64(seed);
        let t = brass::determinize::determinize(&s, 1, &mut r);
        assert_eq!(t.players[1].hand, s.players[1].hand);
        assert_eq!(t.players[2].hand[WILD_IND as usize], 1);
        for p in 0..4 {
            assert_eq!(t.players[p].hand_size(), s.players[p].hand_size());
            assert_eq!(t.players[p].facedown == NONE, s.players[p].facedown == NONE);
        }
        assert_eq!(t.deck_size(), s.deck_size());
        let mut u = t;
        u.players[2].hand[WILD_IND as usize] = 0;
        let mut v = s;
        v.players[2].hand[WILD_IND as usize] = 0;
        brass::invariants::validate(&v).unwrap();
        brass::invariants::validate(&u).unwrap();
    }
}
