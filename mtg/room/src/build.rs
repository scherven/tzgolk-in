//! Deck submission checks: a deck may contain only pool cards (each at most as
//! many times as drafted) and basic lands, and must reach the minimum size.

use std::collections::HashMap;

use draft_core::types::DraftCardInstance;

pub const BASICS: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

pub fn validate_deck(deck: &[String], pool: &[DraftCardInstance], min_deck: usize) -> Result<(), String> {
    if deck.len() < min_deck {
        return Err(format!("deck has {} cards, needs {min_deck}", deck.len()));
    }
    let mut available: HashMap<&str, usize> = HashMap::new();
    for card in pool {
        *available.entry(card.name.as_str()).or_default() += 1;
    }
    for name in deck {
        if BASICS.contains(&name.as_str()) {
            continue;
        }
        match available.get_mut(name.as_str()) {
            Some(n) if *n > 0 => *n -= 1,
            _ => return Err(format!("'{name}' is not in the pool (or used too often)")),
        }
    }
    Ok(())
}
