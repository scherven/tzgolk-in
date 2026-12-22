//! `mtg-17l cards`: the format's cards as JSON (colours, land) for the fitters.
//! `mtg-17l picks`: 17Lands public draft data → pick-layer training shards
//! (see `mtg_ai::human`). The format comes from MTG_FORMAT (e.g. set:FDN).
//!
//!   gzip -dc draft_data_public.FDN.PremierDraft.csv.gz |
//!     MTG_FORMAT=set:FDN mtg-17l picks --cards cards.csv --set FDN \
//!       --holdout-from 2024-12-04 --holdout-every 20 --out DIR
//!
//! Writes DIR/train/sNNN, DIR/test/sNNN, DIR/spec.json, DIR/entities.f32 (the
//! card table), DIR/import.json
//! (counts, the split, unknown card names).
//!
//! `mtg-17l replay`: one held-out draft for the viewer, the human's picks
//! beside a pick net's probabilities (see `mtg_ai::human::replay_draft`).
//!
//!   gzip -dc draft_data_public.FDN.PremierDraft.csv.gz |
//!     MTG_FORMAT=set:FDN mtg-17l replay --net NET.safetensors --cards cards.csv \
//!       --set FDN [--nth K | --id DRAFT_ID] --out FILE.jsonl

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use std::io::BufRead;
use std::path::PathBuf;

use mtg_ai::draft::PickView;
use mtg_ai::encoder::Encoder;
use mtg_ai::human::{import_picks, rarities, Split};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("cards") {
        // The format's cards as the deck model sees them: colour mask of the
        // mana cost (W U B R G = bits 0..4), land, basic, mana value, creature.
        let c = mtg_ai::ctx::ctx();
        let v = &c.vocab;
        let mut out = serde_json::Map::new();
        for (n, f) in v.names.iter().zip(&v.features).skip(1) {
            let mask = (0..5).filter(|&k| f[1 + k] > 0).fold(0u8, |m, k| m | (1 << k));
            out.insert(n.clone(), serde_json::json!({"colors": mask, "land": f[13] > 0,
                "basic": mtg_room::vocab::BASICS.contains(&n.as_str()), "mv": f[0],
                "creature": f[13] == 0 && f[10] > 0}));
        }
        println!("{}", serde_json::to_string(&out).unwrap());
        return;
    }
    if args.first().map(String::as_str) == Some("replay") {
        replay(&args);
        return;
    }
    if args.first().map(String::as_str) != Some("picks") {
        eprintln!("usage: mtg-17l picks --cards CARDS.csv --set SET --out DIR [--holdout-from DATE] [--holdout-every N] [--shard-rows N] [--limit DRAFTS] < draft.csv");
        std::process::exit(2);
    }
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let need = |k: &str| get(k).unwrap_or_else(|| {
        eprintln!("mtg-17l: {k} is required");
        std::process::exit(2)
    });
    let out = PathBuf::from(need("--out"));
    let set = need("--set");
    let split = Split {
        holdout_from: get("--holdout-from").unwrap_or_default(),
        every: get("--holdout-every").map_or(20, |v| v.parse().expect("--holdout-every")),
    };
    let shard_rows = get("--shard-rows").map_or(250_000, |v| v.parse().expect("--shard-rows"));
    let limit = get("--limit").map(|v| v.parse().expect("--limit"));
    if out.join("import.json").exists() {
        eprintln!("mtg-17l: {} already holds an import; use a new --out", out.display());
        std::process::exit(2);
    }
    let _ = mtg_ai::ctx::ctx();
    let rarity = rarities(&PathBuf::from(need("--cards")), &set).expect("cards.csv");
    std::fs::create_dir_all(&out).expect("create --out");
    let mut spec = PickView::spec().to_json();
    if let Some(e) = PickView::entities() {
        spec["entity"] = e.header_json();
        e.write(&out.join("entities.f32")).expect("entities.f32");
    }
    std::fs::write(out.join("spec.json"), serde_json::to_string_pretty(&spec).unwrap()).unwrap();
    let stdin = std::io::stdin().lock();
    let input: Box<dyn BufRead> = Box::new(std::io::BufReader::with_capacity(1 << 22, stdin));
    let r = import_picks(input, &rarity, &split, &out, shard_rows, limit).expect("import");
    let unknown: Vec<_> = r.unknown.iter().filter(|(_, &n)| n > 0).map(|(k, n)| serde_json::json!([k, n])).collect();
    let report = serde_json::json!({
        "source": "17Lands public datasets (CC BY 4.0), https://www.17lands.com/public_datasets",
        "format": std::env::var("MTG_FORMAT").unwrap_or_default(),
        "set": set,
        "split": {"holdout_from": split.holdout_from, "holdout_every": split.every},
        "train": {"drafts": r.train_drafts, "records": r.train_records},
        "test": {"drafts": r.test_drafts, "records": r.test_records},
        "skipped_picks": r.skipped_picks,
        "unknown_cards": unknown,
    });
    std::fs::write(out.join("import.json"), serde_json::to_string_pretty(&report).unwrap()).unwrap();
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
}

fn replay(args: &[String]) {
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let need = |k: &str| get(k).unwrap_or_else(|| {
        eprintln!("mtg-17l replay: {k} is required");
        std::process::exit(2)
    });
    let set = need("--set");
    let out = PathBuf::from(need("--out"));
    // The split the human import used (data.nosync/human/<set>-premier/import.json).
    let split = Split {
        holdout_from: get("--holdout-from").unwrap_or_else(|| "2024-12-06".into()),
        every: get("--holdout-every").map_or(20, |v| v.parse().expect("--holdout-every")),
    };
    let nth: u64 = get("--nth").map_or(0, |v| v.parse().expect("--nth"));
    let id = get("--id");
    let _ = mtg_ai::ctx::ctx();
    let rarity = rarities(&PathBuf::from(need("--cards")), &set).expect("cards.csv");
    let net = selfplay::nn::Net::load_for::<mtg_ai::encoder::Detached<PickView>>(need("--net"), &PickView::spec())
        .unwrap_or_else(|e| {
            eprintln!("mtg-17l replay: {e}");
            std::process::exit(1)
        });
    let format = std::env::var("MTG_FORMAT").unwrap_or_else(|_| format!("set:{set}"));
    let stdin = std::io::stdin().lock();
    let input = std::io::BufReader::with_capacity(1 << 22, stdin);
    let ev = mtg_ai::human::replay_draft(input, &rarity, &split, id.as_deref(), nth, &net, &format).unwrap_or_else(|e| {
        eprintln!("mtg-17l replay: {e}");
        std::process::exit(1)
    });
    let h = &ev["human"];
    eprintln!("draft {} ({}): net agrees with the human on {}/{} picks", h["draft_id"], h["draft_time"], h["agree"], h["scored"]);
    std::fs::write(&out, format!("{}\n", serde_json::to_string(&ev).unwrap())).expect("write --out");
}
