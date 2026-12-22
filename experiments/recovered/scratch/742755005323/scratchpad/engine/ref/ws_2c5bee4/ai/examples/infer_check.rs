//! How well `infer_others` reads the other seats from one seat's memory:
//! heuristic drafts, stopped at a given point; for every observer, the share
//! of wheel-inferred cards that seat really took, and how often the inferred
//! top two colours match the seat's real top two (by pool colour counts).
//! usage: infer_check [DRAFTS] (MTG_FORMAT, MTG_DECK_MODEL as for mtg-draft)
use mtg_ai::ctx::ctx;
use mtg_ai::draft::infer_others;
use mtg_room::draft::DraftState;
use rand::{Rng, SeedableRng};

fn top2(v: &[f32; 5]) -> [usize; 2] {
    let mut i: Vec<usize> = (0..5).collect();
    i.sort_by(|&a, &b| v[b].total_cmp(&v[a]));
    [i[0], i[1]]
}

fn main() {
    let c = ctx();
    let drafts: usize = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(20);
    let mut rng = rand::rngs::StdRng::seed_from_u64(7);
    for stop in [(1usize, 0u8), (2, 0), (2, 13)] {
        let (mut hit, mut tot, mut col_hit, mut col_tot, mut known_n) = (0, 0, 0, 0, 0);
        for d in 0..drafts {
            let packs = c.format.open_packs(1000 + d as u64, 8).unwrap();
            let mut st = DraftState::new(packs);
            while let Some(seat) = st.to_move() {
                if (st.round, st.pick_number) == stop && seat == 0 {
                    break;
                }
                let w = mtg_room::heuristic::pick_weights(&c.cards, &st.obs(seat, &c.format.card_list));
                let i = (0..w.len()).max_by(|&a, &b| w[a].total_cmp(&w[b])).unwrap_or(0);
                st.pick(i, &[]);
            }
            for obs in 0..8 {
                let g = infer_others(&st, obs, &mut || rng.gen::<f32>());
                for j in (0..8).filter(|&j| j != obs) {
                    for (at, name) in &g.known[j] {
                        tot += 1;
                        known_n += 1;
                        if st.picks[j].get(*at).map_or(false, |p| p.card == *name) {
                            hit += 1;
                        }
                    }
                    let mut real = [0f32; 5];
                    for card in &st.pools[j] {
                        let m = c.model.colors(&card.name);
                        for col in 0..5 {
                            if m >> col & 1 == 1 {
                                real[col] += 1.0;
                            }
                        }
                    }
                    let (a, b) = (top2(&g.pref[j]), top2(&real));
                    col_hit += a.iter().filter(|x| b.contains(x)).count();
                    col_tot += 2;
                }
            }
        }
        println!(
            "at pack {} pick {}: wheel cards placed on the right seat {:.0}% ({} per observer); top-2 colours right {:.0}% (chance 40%)",
            stop.0 + 1, stop.1 + 1, 100.0 * hit as f32 / tot.max(1) as f32, known_n / (drafts * 8),
            100.0 * col_hit as f32 / col_tot.max(1) as f32
        );
    }
}
