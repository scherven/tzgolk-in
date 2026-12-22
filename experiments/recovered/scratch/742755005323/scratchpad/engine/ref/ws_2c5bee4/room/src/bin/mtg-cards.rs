//! Card descriptions for nets (see `mtg_room::rules_tokens`).
//!
//!   mtg-cards tokens [--card-data PATH] [--min-df 5] > room/rules-tokens.txt
//!       freeze the token list from phase's whole card database
//!   mtg-cards tokens --append room/rules-tokens.txt [--min-df 5]
//!       keep the list's order and append tokens new in phase's card data
//!       (new mechanics, new parser structure); prints how many were added.
//!       Nets trained on the shorter list still load (new inputs start at zero).
//!   mtg-cards show NAME... [--card-data PATH]
//!       print a card's tokens (and which are outside the frozen list)

use mtg_room::rules_tokens::{card_tokens, token_frequencies, TokenList};
use serde_json::Value;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let get = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let path = get("--card-data").unwrap_or_else(|| {
        format!("{}/../phase.nosync/client/public/card-data.json", env!("CARGO_MANIFEST_DIR"))
    });
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let data: serde_json::Map<String, Value> = serde_json::from_str(&text).expect("card-data.json");
    match args.first().map(String::as_str) {
        Some("tokens") => {
            let min_df = get("--min-df").map_or(5, |v| v.parse().unwrap());
            let v = token_frequencies(&data, min_df);
            if let Some(file) = get("--append") {
                let old = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{file}: {e}"));
                let have: std::collections::HashSet<&str> =
                    old.lines().filter(|l| !l.starts_with('#')).map(|l| l.split('\t').next().unwrap()).collect();
                let new: Vec<String> = v.iter().filter(|(t, _)| !have.contains(t.as_str())).map(|(t, n)| format!("{t}\t{n}")).collect();
                if !new.is_empty() {
                    let mut text = old.clone();
                    if !text.ends_with('\n') {
                        text.push('\n');
                    }
                    text.push_str(&new.join("\n"));
                    text.push('\n');
                    let tmp = format!("{file}.tmp");
                    std::fs::write(&tmp, text).unwrap();
                    std::fs::rename(&tmp, &file).unwrap();
                }
                println!("rules tokens: {} appended to {file}", new.len());
                return;
            }
            println!("# Rules tokens (mtg/room/src/rules_tokens.rs), frozen from phase's card database");
            println!("# ({} faces, tokens in >= {min_df} faces; token<TAB>faces). Append new tokens at the end only:", data.len());
            println!("# card vectors index this list, so reordering it changes every trained net's input.");
            for (t, n) in v {
                println!("{t}\t{n}");
            }
        }
        Some("show") => {
            let list = TokenList::builtin();
            let names: Vec<&String> = args[1..].iter().take_while(|a| !a.starts_with("--")).collect();
            for n in names {
                let key = n.to_lowercase();
                let Some(front) = data.get(&key) else {
                    println!("{n}: not in card data");
                    continue;
                };
                let mut faces = vec![front.clone()];
                // The other face of a two-faced card: same oracle id.
                if let Some(id) = front.get("scryfall_oracle_id") {
                    for f in data.values() {
                        if f.get("scryfall_oracle_id") == Some(id) && f.get("face_index").and_then(Value::as_u64) == Some(1) {
                            faces.push(f.clone());
                        }
                    }
                }
                let toks = card_tokens(&faces);
                let mut vec = vec![0f32; list.dim()];
                list.vector(&toks, &mut vec);
                println!("{n}: {} tokens, {} listed, {} hashed", toks.len(), vec[..list.names.len()].iter().filter(|x| **x > 0.0).count(), vec[list.names.len()..].iter().filter(|x| **x > 0.0).count());
                for (t, c) in toks {
                    println!("  {t}{}", if c > 1 { format!(" x{c}") } else { String::new() });
                }
            }
        }
        _ => eprintln!("usage: mtg-cards tokens|show ..."),
    }
}
