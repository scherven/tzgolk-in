//! Process-wide context for the selfplay layers: one format per process.
//!
//! selfplay's `Game::spec()` and `Game::new(n, deal)` take no arguments, so the
//! format, card data and deck banks come from environment variables, read
//! once:
//!
//! | variable | meaning |
//! |---|---|
//! | `MTG_FORMAT` | `set:M10` or `cube:NAME:PATH[:N]` (required) |
//! | `MTG_PHASE` | phase checkout (default `mtg/phase.nosync`) |
//! | `MTG_DRAFT_POOLS` | draft-pools.json (default: phase's, else `mtg/data/`) |
//! | `MTG_EVENTS` | comma-separated `room run` event files: deck and pool banks for the play and build layers |
//! | `MTG_DECK_MODEL` | `deck_strength.py` output; draft/build rewards. Without it, heuristic card values stand in |
//! | `MTG_BAN_FILE` | extra banned names, one per line |
//! | `MTG_ALLOW_UNSUPPORTED` | `1` to keep cards phase does not fully support |

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use mtg_room::cards::{CardPool, DataPaths};
use mtg_room::format::{BanPolicy, Format, FormatSpec};
use mtg_room::record::EventRecord;
use mtg_room::vocab::Vocab;

use crate::deck_model::DeckModel;

pub struct Ctx {
    pub cards: Arc<CardPool>,
    pub format: Format,
    pub vocab: Vocab,
    /// Submitted decks from the event files (play layer: decks to play).
    pub decks: Vec<Vec<String>>,
    /// Final pools from the event files (build layer: pools to build from).
    pub pools: Vec<Vec<String>>,
    pub model: DeckModel,
}

static CTX: OnceLock<Ctx> = OnceLock::new();

pub fn ctx() -> &'static Ctx {
    CTX.get_or_init(|| Ctx::from_env().unwrap_or_else(|e| {
        eprintln!("mtg-ai: {e}");
        std::process::exit(2)
    }))
}

fn mtg_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

impl Ctx {
    pub fn from_env() -> Result<Ctx, String> {
        let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let spec = FormatSpec::parse(&var("MTG_FORMAT").ok_or("set MTG_FORMAT (e.g. set:M10)")?)?;
        let phase = var("MTG_PHASE").map(PathBuf::from).unwrap_or_else(|| mtg_dir().join("phase.nosync"));
        let mut paths = DataPaths::under(&phase);
        if let Some(p) = var("MTG_DRAFT_POOLS") {
            paths.draft_pools = PathBuf::from(p);
        } else if !paths.draft_pools.exists() {
            paths.draft_pools = mtg_dir().join("data").join("draft-pools.json");
        }
        let mut bans = BanPolicy { unsupported: var("MTG_ALLOW_UNSUPPORTED").as_deref() != Some("1"), ..Default::default() };
        if let Some(file) = var("MTG_BAN_FILE") {
            let text = std::fs::read_to_string(&file).map_err(|e| format!("{file}: {e}"))?;
            bans.names.extend(text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from));
        }
        let cards = Arc::new(CardPool::load(&paths)?);
        let format = Format::load(&spec, &paths, &cards, &bans)?;
        // Banned cards stay in the vocabulary, so card ids don't shift when a
        // card becomes supported (and human data can name every card).
        let vocab = Vocab::new(&[format.card_list.clone(), format.banned.clone()].concat(), &cards.db);
        let (mut decks, mut pools) = (Vec::new(), Vec::new());
        for file in var("MTG_EVENTS").iter().flat_map(|v| v.split(',').map(str::to_string).collect::<Vec<_>>()) {
            let text = std::fs::read_to_string(&file).map_err(|e| format!("{file}: {e}"))?;
            for line in text.lines().filter(|l| !l.trim().is_empty()) {
                let Ok(event) = serde_json::from_str::<EventRecord>(line) else { continue };
                decks.extend(event.decks.iter().cloned());
                pools.extend(event.picks.iter().map(|p| p.iter().map(|r| r.card.clone()).collect()));
            }
        }
        let model = match var("MTG_DECK_MODEL") {
            Some(path) => DeckModel::load(&path)?,
            None => DeckModel::heuristic(&vocab, &cards),
        };
        Ok(Ctx { cards, format, vocab, decks, pools, model })
    }
}
