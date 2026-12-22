//! The deck search imagines for an opponent who has not shown theirs.
//!
//! phase's `determinize_opponents` deals an opponent's hidden cards from their
//! real decklist. In a draft game nobody has shown a decklist, so search that
//! uses it plays with more knowledge than a player has. `MTG_GUESS_DECKS=N`
//! has it guess instead: of N decks drawn from the bank (`Ctx::decks`, the same
//! kind of drafter; never the real deck), the one that agrees best with the
//! cards seen so far, with those it lacks put in.

use std::sync::OnceLock;

use engine::game::deck_loading::DeckEntry;
use engine::game::visibility::HIDDEN_CARD_NAME;
use engine::types::game_state::GameState;
use engine::types::player::PlayerId;
use rand::Rng;

use crate::ctx::ctx;

/// Decks a guess is picked from. 0, the default: no guess, the real list.
fn tries() -> usize {
    static N: OnceLock<usize> = OnceLock::new();
    *N.get_or_init(|| std::env::var("MTG_GUESS_DECKS").ok().and_then(|v| v.parse().ok()).unwrap_or(0))
}

/// A deck of the bank: its cards (vocabulary ids, sorted) and their colours.
struct Listed {
    cards: Vec<u32>,
    colors: u8,
}

fn listed(deck: &[String]) -> Listed {
    let vocab = &ctx().vocab;
    let mut cards: Vec<u32> = deck.iter().map(|c| vocab.id(c)).collect();
    cards.sort_unstable();
    Listed { colors: colors(&cards), cards }
}

fn colors(cards: &[u32]) -> u8 {
    cards.iter().fold(0, |m, &c| m | ctx().vocab.identity[c as usize])
}

fn is_land(card: u32) -> bool {
    ctx().vocab.features[card as usize][13] == 1
}

fn bank() -> &'static [Listed] {
    static BANK: OnceLock<Vec<Listed>> = OnceLock::new();
    BANK.get_or_init(|| ctx().decks.iter().map(|d| listed(d)).collect())
}

/// How many of `seen` are in `deck` (both sorted; each copy counts once).
fn shared(seen: &[u32], deck: &[u32]) -> i32 {
    let (mut i, mut j, mut n) = (0, 0, 0);
    while i < seen.len() && j < deck.len() {
        match seen[i].cmp(&deck[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                n += 1;
                i += 1;
                j += 1;
            }
        }
    }
    n
}

/// `deck` with every card of `seen` in it, for cards of its own that were not
/// seen (a land for a land if it can), and `size` cards in all: how many cards
/// a player's deck has is public.
fn with_seen(deck: &[u32], seen: &[u32], size: usize, land: impl Fn(u32) -> bool, rng: &mut impl Rng) -> Vec<u32> {
    let mut deck = deck.to_vec();
    let mut held = vec![false; deck.len()];
    let mut missing = Vec::new();
    for &c in seen {
        match (0..deck.len()).find(|&i| !held[i] && deck[i] == c) {
            Some(i) => held[i] = true,
            None => missing.push(c),
        }
    }
    let mut free = |deck: &[u32], held: &[bool], c: u32| {
        let open: Vec<usize> = (0..deck.len()).filter(|&i| !held[i]).collect();
        let same: Vec<usize> = open.iter().copied().filter(|&i| land(deck[i]) == land(c)).collect();
        let from = if same.is_empty() { open } else { same };
        (!from.is_empty()).then(|| from[rng.random_range(0..from.len())])
    };
    for c in missing {
        match free(&deck, &held, c) {
            Some(i) => {
                deck[i] = c;
                held[i] = true;
            }
            None => {
                deck.push(c);
                held.push(true);
            }
        }
    }
    while deck.len() > size {
        let Some(i) = free(&deck, &held, deck[0]) else { break };
        deck.remove(i);
        held.remove(i);
    }
    while deck.len() < size && !deck.is_empty() {
        let i = (0..deck.len()).find(|&i| land(deck[i])).unwrap_or(0);
        deck.push(deck[i]);
    }
    deck
}

/// A decklist `opp` could have, from the cards of theirs in `view` (what the
/// searching player sees), or None without `MTG_GUESS_DECKS`. `real` is only
/// used to leave that very deck out and for its size.
pub fn deck(view: &GameState, opp: PlayerId, real: &[String], rng: &mut impl Rng) -> Option<Vec<String>> {
    let (vocab, bank) = (&ctx().vocab, if tries() > 0 { bank() } else { return None });
    let mut seen: Vec<u32> = view
        .objects
        .values()
        .filter(|o| o.owner == opp && o.is_represented_by_a_card() && o.name != HIDDEN_CARD_NAME)
        .map(|o| vocab.id(&o.name))
        .filter(|&c| c != 0)
        .collect();
    seen.sort_unstable();
    let (shown, own) = (colors(&seen), listed(real));
    let fit = |d: &Listed| shared(&seen, &d.cards) - 10 * (shown & !d.colors).count_ones() as i32;
    let best = (0..tries())
        .map(|_| &bank[rng.random_range(0..bank.len())])
        .filter(|d| d.cards != own.cards)
        .reduce(|a, b| if fit(b) > fit(a) { b } else { a })?;
    let cards = with_seen(&best.cards, &seen, real.len(), is_land, rng);
    Some(cards.into_iter().map(|c| vocab.names[c as usize].clone()).collect())
}

/// phase's deck entries for a list of cards.
pub fn entries(deck: &[String]) -> Vec<DeckEntry> {
    let db = &ctx().cards.db;
    let mut out: Vec<DeckEntry> = Vec::new();
    for name in deck {
        match out.iter_mut().find(|e| e.card.name == *name) {
            Some(e) => e.count += 1,
            None => out.extend(db.get_face_by_name(name).map(|f| DeckEntry::from_resolved_face(db, f, 1))),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn copies_count_once_each() {
        assert_eq!(shared(&[2, 2, 5], &[1, 2, 5, 5]), 2);
        assert_eq!(shared(&[2, 2, 5], &[2, 2, 2, 7]), 2);
        assert_eq!(shared(&[], &[1, 2]), 0);
    }

    #[test]
    fn a_guess_holds_every_seen_card_at_the_right_size() {
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(1);
        let land = |c: u32| c >= 100;
        let deck: Vec<u32> = (1..=23).chain([100; 17]).collect();
        let seen = [5, 5, 40, 101, 101];
        for size in [38, 40, 41] {
            let got = with_seen(&deck, &seen, size, land, &mut rng);
            assert_eq!(got.len(), size);
            let count = |c: u32| got.iter().filter(|&&x| x == c).count();
            assert!(count(5) >= 2 && count(40) >= 1 && count(101) >= 2, "{got:?}");
        }
        let got = with_seen(&deck, &seen, 40, land, &mut rng);
        assert_eq!(got.iter().filter(|&&c| land(c)).count(), 17, "lands go in for lands");
    }
}
