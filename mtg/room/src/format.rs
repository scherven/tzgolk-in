//! What gets drafted: a retail set (real collation from phase's draft pools)
//! or a cube list. Both reduce to "a source of 15-card packs" plus a ban list.

use std::collections::BTreeSet;
use std::path::PathBuf;

use draft_core::cube::{cube_cards_from_entries, parse_cube_list, CubePackSource};
use draft_core::pack_generator::PackGenerator;
use draft_core::pack_source::PackSource;
use draft_core::set_pool::LimitedSetPool;
use draft_core::types::{
    DeckAddableCards, DraftCardInstance, DraftClockPolicy, DraftConfig, DraftFlow, DraftKind,
    DraftSource, PodPolicy, SpectatorVisibility, TournamentFormat,
};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::cards::{CardPool, DataPaths};

/// A format as written in a room spec or on the command line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FormatSpec {
    /// A retail set by code, e.g. `M10`. Packs follow phase's sheet data.
    Set { code: String },
    /// A cube list file (`<count> <name>` per line, CubeCobra export format).
    Cube {
        name: String,
        list: PathBuf,
        cards_per_pack: u8,
    },
}

impl FormatSpec {
    /// Parse `set:M10` or `cube:NAME:PATH[:CARDS_PER_PACK]`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut parts = text.splitn(4, ':');
        match (parts.next(), parts.next()) {
            (Some("set"), Some(code)) => Ok(Self::Set {
                code: code.to_ascii_uppercase(),
            }),
            (Some("cube"), Some(name)) => {
                let list = parts
                    .next()
                    .ok_or("cube format needs a list path: cube:NAME:PATH[:N]")?;
                let cards_per_pack = match parts.next() {
                    Some(n) => n.parse().map_err(|_| format!("bad cards per pack '{n}'"))?,
                    None => 15,
                };
                Ok(Self::Cube {
                    name: name.to_string(),
                    list: PathBuf::from(list),
                    cards_per_pack,
                })
            }
            _ => Err(format!(
                "unknown format '{text}': use set:CODE or cube:NAME:PATH[:N]"
            )),
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::Set { code } => format!("set:{code}"),
            Self::Cube { name, .. } => format!("cube:{name}"),
        }
    }
}

/// Which cards are kept out of packs.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BanPolicy {
    /// Drop every card phase does not fully parse (the default for training).
    pub unsupported: bool,
    /// Extra names, e.g. cards the audit found misbehaving.
    pub names: BTreeSet<String>,
}

enum Source {
    Set(PackGenerator),
    Cube(CubePackSource),
}

/// A loaded format: a pack source with the ban list already applied.
pub struct Format {
    pub spec: FormatSpec,
    /// Cards removed from packs, sorted. Recorded in every event.
    pub banned: Vec<String>,
    /// Every card that can appear in a pack, sorted. This is public knowledge
    /// (a drafter knows the set or cube list) and the card-id space for nets.
    pub card_list: Vec<String>,
    pub cards_per_pack: u8,
    pub pack_count: u8,
    source: Source,
}

impl Format {
    pub fn load(
        spec: &FormatSpec,
        paths: &DataPaths,
        cards: &CardPool,
        bans: &BanPolicy,
    ) -> Result<Self, String> {
        let is_banned = |name: &str| {
            bans.names.contains(name) || (bans.unsupported && !cards.is_supported(name))
        };
        match spec {
            FormatSpec::Set { code } => {
                let mut pool = load_set_pool(&paths.draft_pools, code)?;
                let basics: BTreeSet<String> = pool.basic_lands.iter().cloned().collect();
                let mut banned = BTreeSet::new();
                let mut card_list = BTreeSet::new();
                for sheet in pool.sheets.values_mut() {
                    sheet.cards.retain(|card| {
                        if !basics.contains(&card.name) && is_banned(&card.name) {
                            banned.insert(card.name.clone());
                            false
                        } else {
                            card_list.insert(card.name.clone());
                            true
                        }
                    });
                    if sheet.cards.is_empty() {
                        return Err(format!(
                            "{code}: the ban list empties a pack sheet; narrow the bans"
                        ));
                    }
                    sheet.total_weight = sheet.cards.iter().map(|card| card.weight).sum();
                }
                pool.prints.retain(|print| !banned.contains(&print.name));
                let cards_per_pack = pool
                    .cards_per_pack()
                    .ok_or_else(|| format!("{code}: pack variants differ in size"))?;
                Ok(Self {
                    spec: spec.clone(),
                    banned: banned.into_iter().collect(),
                    card_list: card_list.into_iter().collect(),
                    cards_per_pack,
                    pack_count: 3,
                    source: Source::Set(PackGenerator::new(pool)),
                })
            }
            FormatSpec::Cube {
                list,
                cards_per_pack,
                ..
            } => {
                let text = std::fs::read_to_string(list)
                    .map_err(|e| format!("reading {}: {e}", list.display()))?;
                // CubeCobra's plain export is one name per line; accept both.
                let normalized: String = text
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty() && !line.starts_with('#'))
                    .map(|line| {
                        let counted = line
                            .split_once(char::is_whitespace)
                            .is_some_and(|(n, _)| n.parse::<u32>().is_ok());
                        if counted {
                            format!("{line}\n")
                        } else {
                            format!("1 {line}\n")
                        }
                    })
                    .collect();
                let entries = parse_cube_list(&normalized)
                    .map_err(|errors| format!("cube list: {} bad lines", errors.len()))?;
                let mut banned = BTreeSet::new();
                let entries: Vec<_> = entries
                    .into_iter()
                    .filter(|entry| {
                        let ban = is_banned(&entry.name);
                        if ban {
                            banned.insert(entry.name.clone());
                        }
                        !ban
                    })
                    .collect();
                let instances = cube_cards_from_entries(&entries, &cards.db).map_err(|errors| {
                    let names: Vec<String> = errors.iter().map(|e| e.to_string()).collect();
                    format!("cube cards not in the card database: {}", names.join("; "))
                })?;
                let card_list: BTreeSet<String> =
                    instances.iter().map(|card| card.name.clone()).collect();
                Ok(Self {
                    spec: spec.clone(),
                    banned: banned.into_iter().collect(),
                    card_list: card_list.into_iter().collect(),
                    cards_per_pack: *cards_per_pack,
                    pack_count: 3,
                    source: Source::Cube(CubePackSource::new(instances)),
                })
            }
        }
    }

    /// All packs for one event: `packs[seat][pack_number]`. A pure function of
    /// `seed`, so an event is reproducible from its seed and its picks.
    pub fn open_packs(&self, seed: u64, seats: u8) -> Result<Vec<Vec<Vec<DraftCardInstance>>>, String> {
        let config = self.draft_config(seed, seats);
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let source: &dyn PackSource = match &self.source {
            Source::Set(generator) => generator,
            Source::Cube(cube) => cube,
        };
        let packs = source
            .generate_packs(&mut rng, &config, seats)
            .map_err(|e| format!("opening packs: {e:?}"))?;
        Ok(packs
            .into_iter()
            .map(|seat| seat.into_iter().map(|pack| pack.0).collect())
            .collect())
    }

    fn draft_config(&self, seed: u64, seats: u8) -> DraftConfig {
        let (source, set_code) = match &self.spec {
            FormatSpec::Set { code } => (
                DraftSource::default(),
                code.clone(),
            ),
            FormatSpec::Cube { name, .. } => (
                DraftSource::Cube {
                    id: name.clone(),
                    name: name.clone(),
                },
                name.clone(),
            ),
        };
        DraftConfig {
            flow: DraftFlow::LegacyBarrier,
            selection_policy: Default::default(),
            clock_policy: DraftClockPolicy::default(),
            source,
            set_code,
            kind: DraftKind::Premier,
            pod_size: seats,
            cards_per_pack: self.cards_per_pack,
            pack_count: self.pack_count,
            min_deck_size: 40,
            addable_cards: DeckAddableCards::standard_basics(),
            rng_seed: seed,
            tournament_format: TournamentFormat::Swiss,
            pod_policy: PodPolicy::Competitive,
            spectator_visibility: SpectatorVisibility::default(),
        }
    }
}

/// Read one set's pool out of phase's `draft-pools.json` (keyed by lowercase code).
fn load_set_pool(path: &std::path::Path, code: &str) -> Result<LimitedSetPool, String> {
    let text =
        std::fs::read_to_string(path).map_err(|e| format!("reading {}: {e}", path.display()))?;
    let mut all: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&text).map_err(|e| format!("parsing {}: {e}", path.display()))?;
    let value = all
        .remove(&code.to_ascii_lowercase())
        .ok_or_else(|| format!("set {code} is not in {}", path.display()))?;
    serde_json::from_value(value).map_err(|e| format!("set {code}: {e}"))
}
