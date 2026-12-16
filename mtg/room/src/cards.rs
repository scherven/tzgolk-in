//! Card data: phase's card database plus its per-card coverage verdicts.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use engine::database::CardDatabase;

/// Where phase's generated data lives (`./scripts/gen-card-data.sh` output).
#[derive(Debug, Clone)]
pub struct DataPaths {
    pub card_data: PathBuf,
    pub coverage: PathBuf,
    pub draft_pools: PathBuf,
}

impl DataPaths {
    /// `phase_root/client/public/{card-data,coverage-data,draft-pools}.json`.
    pub fn under(phase_root: &Path) -> Self {
        let public = phase_root.join("client").join("public");
        Self {
            card_data: public.join("card-data.json"),
            coverage: public.join("coverage-data.json"),
            draft_pools: public.join("draft-pools.json"),
        }
    }
}

/// The card database and which cards phase can fully run.
pub struct CardPool {
    pub db: CardDatabase,
    /// Card name (and each face name of a multi-face card) → every clause parsed.
    supported: HashMap<String, bool>,
}

impl CardPool {
    pub fn load(paths: &DataPaths) -> Result<Self, String> {
        let db = CardDatabase::from_export(&paths.card_data)
            .map_err(|e| format!("loading {}: {e}", paths.card_data.display()))?;
        let supported = load_coverage(&paths.coverage)?;
        Ok(Self { db, supported })
    }

    /// Whether phase parses every clause of this card. Unknown names count as
    /// unsupported. A supported card can still misbehave in play; the audit
    /// (`room audit`) is what checks behaviour.
    pub fn is_supported(&self, name: &str) -> bool {
        self.supported
            .get(name)
            .or_else(|| name.split(" // ").next().and_then(|front| self.supported.get(front)))
            .copied()
            .unwrap_or(false)
    }
}

fn load_coverage(path: &Path) -> Result<HashMap<String, bool>, String> {
    #[derive(serde::Deserialize)]
    struct Coverage {
        cards: Vec<Row>,
    }
    #[derive(serde::Deserialize)]
    struct Row {
        card_name: String,
        supported: bool,
    }
    let text =
        std::fs::read_to_string(path).map_err(|e| format!("reading {}: {e}", path.display()))?;
    let coverage: Coverage =
        serde_json::from_str(&text).map_err(|e| format!("parsing {}: {e}", path.display()))?;
    let mut map = HashMap::with_capacity(coverage.cards.len() * 2);
    for row in coverage.cards {
        for face in row.card_name.split(" // ") {
            map.entry(face.to_string()).or_insert(row.supported);
        }
        map.insert(row.card_name, row.supported);
    }
    Ok(map)
}
