//! Card vocabulary of one format, and fixed-size card features.
//!
//! The vocabulary is the format's card list plus the basics, sorted by name,
//! with index 0 for anything else (tokens, cards from outside the format).
//! A net trained on one format uses its vocabulary; the card features are
//! format-free (they come from rules text) so a later all-cube net can lean
//! on them instead.

use std::collections::HashMap;

use engine::database::CardDatabase;
use engine::types::card::CardFace;
use engine::types::card_type::CoreType;
use engine::types::mana::{ManaCost, ManaCostShard};

pub const BASICS: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// Bytes per card in `Vocab::features`.
pub const CARD_F: usize = 40;

const KEYWORDS: [&str; 14] = [
    "Flying", "FirstStrike", "DoubleStrike", "Deathtouch", "Lifelink", "Vigilance", "Trample", "Haste", "Reach",
    "Defender", "Hexproof", "Indestructible", "Flash", "Menace",
];

pub struct Vocab {
    /// `names[i]` for i ≥ 1; `names[0]` is "" (unknown).
    pub names: Vec<String>,
    index: HashMap<String, u32>,
    /// `CARD_F` bytes per vocabulary entry.
    pub features: Vec<[u8; CARD_F]>,
    /// Colour identity (W U B R G = bits 0..4) per entry: for lands, the
    /// colours they make (a gain land's pair; none for Evolving Wilds).
    pub identity: Vec<u8>,
    /// Format-free card vectors, `rules_dim` floats per entry (row 0 = zeros):
    /// the scaled `features`, then the rules tokens (`rules_tokens`) of
    /// every face of the card as phase parses it.
    pub rules: Vec<f32>,
    pub rules_dim: usize,
}

impl Vocab {
    pub fn new(card_list: &[String], db: &CardDatabase) -> Self {
        let mut names: Vec<String> = card_list.iter().cloned().chain(BASICS.iter().map(|s| s.to_string())).collect();
        names.sort();
        names.dedup();
        names.insert(0, String::new());
        let index = names.iter().enumerate().skip(1).map(|(i, n)| (n.clone(), i as u32)).collect();
        let features: Vec<[u8; CARD_F]> = names
            .iter()
            .map(|n| face(db, n).map_or([0; CARD_F], card_features))
            .collect();
        let identity: Vec<u8> = names
            .iter()
            .map(|n| {
                face(db, n).map_or(0, |f| {
                    f.color_identity.iter().fold(0u8, |m, c| {
                        let k = ["White", "Blue", "Black", "Red", "Green"].iter().position(|&x| x == format!("{c:?}"));
                        k.map_or(m, |k| m | (1 << k))
                    })
                })
            })
            .collect();
        let tokens = crate::rules_tokens::TokenList::builtin();
        let rules_dim = CARD_F + tokens.dim();
        let mut rules = vec![0f32; names.len() * rules_dim];
        let scale = card_scale();
        for (i, n) in names.iter().enumerate().skip(1) {
            let row = &mut rules[i * rules_dim..(i + 1) * rules_dim];
            for k in 0..CARD_F {
                row[k] = features[i][k] as f32 * scale[k];
            }
            let toks = crate::rules_tokens::card_tokens(&card_faces_json(db, n));
            tokens.vector(&toks, &mut row[CARD_F..]);
            for x in row[CARD_F..].iter_mut() {
                *x *= 0.5;
            }
        }
        Self { names, index, features, identity, rules, rules_dim }
    }

    /// A card's rules vector (`rules_dim` floats).
    pub fn rules_row(&self, id: u32) -> &[f32] {
        &self.rules[id as usize * self.rules_dim..(id as usize + 1) * self.rules_dim]
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.len() <= 1
    }

    /// Index of a card name (front face for "A // B"); 0 if not in the format.
    pub fn id(&self, name: &str) -> u32 {
        if let Some(&i) = self.index.get(name) {
            return i;
        }
        name.split(" // ").next().and_then(|front| self.index.get(front)).copied().unwrap_or(0)
    }

    pub fn feat(&self, name: &str) -> &[u8; CARD_F] {
        &self.features[self.id(name) as usize]
    }
}

/// Every face of a card, serialized as phase's card data does (front first).
pub fn card_faces_json(db: &CardDatabase, name: &str) -> Vec<serde_json::Value> {
    let front = name.split(" // ").next().unwrap_or(name);
    let names: Vec<String> = match db.get_by_name(front).or_else(|| db.get_by_name(name)) {
        Some(r) => r.face_names().iter().map(|s| s.to_string()).collect(),
        None => vec![front.to_string()],
    };
    names
        .iter()
        .filter_map(|n| db.get_face_by_name(n))
        .filter_map(|f| serde_json::to_value(f).ok())
        .map(|v| crate::rules_tokens::rules_part(&v))
        .collect()
}

fn face<'a>(db: &'a CardDatabase, name: &str) -> Option<&'a CardFace> {
    db.get_face_by_name(name).or_else(|| name.split(" // ").next().and_then(|f| db.get_face_by_name(f)))
}

fn cap(x: i64, hi: i64) -> u8 {
    x.clamp(0, hi) as u8
}

/// Format-free features of a card face (see CARD_F layout below).
pub fn card_features(face: &CardFace) -> [u8; CARD_F] {
    let mut f = [0u8; CARD_F];
    // 0: mana value; 1-5: W U B R G pips; 6: colorless pips; 7: generic; 8: has X.
    f[0] = cap(i64::from(face.mana_cost.mana_value()), 15);
    if let ManaCost::Cost { shards, generic } = &face.mana_cost {
        for shard in shards {
            let name = format!("{shard:?}");
            let slots: &[usize] = match shard {
                ManaCostShard::White => &[1],
                ManaCostShard::Blue => &[2],
                ManaCostShard::Black => &[3],
                ManaCostShard::Red => &[4],
                ManaCostShard::Green => &[5],
                ManaCostShard::Colorless => &[6],
                ManaCostShard::X => {
                    f[8] = 1;
                    &[]
                }
                // Hybrid / phyrexian shards: count each colour they name.
                _ => &[],
            };
            for &s in slots {
                f[s] = f[s].saturating_add(1);
            }
            if slots.is_empty() {
                for (s, c) in [(1, "White"), (2, "Blue"), (3, "Black"), (4, "Red"), (5, "Green")] {
                    if name.contains(c) {
                        f[s] = f[s].saturating_add(1);
                    }
                }
            }
        }
        f[7] = cap(i64::from(*generic), 15);
    }
    // 9-16: card types; 17: legendary.
    for t in &face.card_type.core_types {
        let slot = match t {
            CoreType::Artifact => 9,
            CoreType::Creature => 10,
            CoreType::Enchantment => 11,
            CoreType::Instant => 12,
            CoreType::Land => 13,
            CoreType::Planeswalker => 14,
            CoreType::Sorcery => 15,
            CoreType::Battle => 16,
            _ => continue,
        };
        f[slot] = 1;
    }
    f[17] = u8::from(face.card_type.supertypes.iter().any(|s| format!("{s:?}") == "Legendary"));
    // 18-19: power/toughness (fixed values, +1 so 0 differs from none); 20: variable P/T.
    let pt = |v: &Option<engine::types::ability::PtValue>| match v {
        Some(engine::types::ability::PtValue::Fixed(n)) => Some(*n),
        _ => None,
    };
    if let Some(p) = pt(&face.power) {
        f[18] = cap(i64::from(p) + 1, 20);
    }
    if let Some(t) = pt(&face.toughness) {
        f[19] = cap(i64::from(t) + 1, 20);
    }
    f[20] = u8::from(face.power.is_some() && pt(&face.power).is_none());
    // 21: loyalty.
    f[21] = face.loyalty.as_deref().and_then(|l| l.parse::<i64>().ok()).map_or(0, |l| cap(l, 15));
    // 22-35: evergreen keywords.
    for k in &face.keywords {
        let debug = format!("{k:?}");
        let head = debug.split(['(', ' ', '{']).next().unwrap_or("");
        if let Some(i) = KEYWORDS.iter().position(|&w| w == head) {
            f[22 + i] = 1;
        }
    }
    // 36-39: rules size: activated, triggered, static, replacement abilities.
    f[36] = cap(face.abilities.len() as i64, 15);
    f[37] = cap(face.triggers.len() as i64, 15);
    f[38] = cap(face.static_abilities.len() as i64, 15);
    f[39] = cap(face.replacements.len() as i64, 15);
    f
}

/// Per-byte scale for card features (bytes → roughly unit range).
pub fn card_scale() -> [f32; CARD_F] {
    let mut s = [1.0f32; CARD_F];
    s[0] = 1.0 / 8.0;
    for i in 1..8 {
        s[i] = 1.0 / 3.0;
    }
    s[18] = 1.0 / 6.0;
    s[19] = 1.0 / 6.0;
    s[21] = 1.0 / 6.0;
    for i in 36..40 {
        s[i] = 1.0 / 3.0;
    }
    s
}
