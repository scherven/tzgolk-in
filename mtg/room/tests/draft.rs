//! The steppable draft: every card is picked exactly once, passing
//! alternates direction by pack, and seat memories match the picks.

use draft_core::types::DraftCardInstance;
use mtg_room::draft::DraftState;

fn card(seat: usize, pack: usize, i: usize) -> DraftCardInstance {
    serde_json::from_value(serde_json::json!({
        "instance_id": format!("{seat}-{pack}-{i}"),
        "name": format!("S{seat}P{pack}C{i}"),
        "set_code": "TST",
        "collector_number": "1",
        "rarity": "common",
    }))
    .expect("card json")
}

fn packs(seats: usize, rounds: usize, size: usize) -> Vec<Vec<Vec<DraftCardInstance>>> {
    (0..seats).map(|s| (0..rounds).map(|p| (0..size).map(|i| card(s, p, i)).collect()).collect()).collect()
}

#[test]
fn every_card_picked_once_and_passing_alternates() {
    let (seats, rounds, size) = (8, 3, 15);
    let mut state = DraftState::new(packs(seats, rounds, size));
    let mut steps = 0;
    while let Some(seat) = state.to_move() {
        // Always take the first card: seat s's first pick of a pack is its own pack's card 0.
        let _ = seat;
        state.pick(0, &[]);
        steps += 1;
    }
    assert_eq!(steps, seats * rounds * size);
    let result = state.finish();
    let mut all: Vec<String> = result.pools.iter().flatten().map(|c| c.name.clone()).collect();
    all.sort();
    all.dedup();
    assert_eq!(all.len(), seats * rounds * size, "a card was picked twice or lost");
    for seat in 0..seats {
        assert_eq!(result.pools[seat].len(), rounds * size);
        assert_eq!(result.memories[seat].seen.len(), rounds * size);
        // Pick 2 of pack 1 comes from the seat to the right (passed left).
        let from = (seat + seats - 1) % seats;
        assert!(result.picks[seat][1].card.starts_with(&format!("S{from}P0")), "pack 1 passes left");
        // Pick 2 of pack 2 comes from the seat to the left (passed right).
        let from = (seat + 1) % seats;
        assert!(result.picks[seat][size + 1].card.starts_with(&format!("S{from}P1")), "pack 2 passes right");
        for p in &result.picks[seat] {
            assert_eq!(p.seen.len(), p.pack_size as usize);
        }
    }
}
