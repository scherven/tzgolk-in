//! Every compiled definition, filter, condition and registered ability of the pool, as JSON lines
//! ("kind", "i", "v"), to compare two versions of the card compiler. aky-pool-dump OUT.jsonl
use antikythera_core::card::{AbilityId, CardRef};
use serde_json::json;
use std::io::Write;
use std::panic::{AssertUnwindSafe, catch_unwind};

fn main() {
    let pool = antikythera_dsl::builtin_pool();
    let mut out = std::io::BufWriter::new(std::fs::File::create(std::env::args().nth(1).unwrap()).unwrap());
    for i in 0..pool.len() {
        let d = pool.get(CardRef(i as u32));
        writeln!(out, "{}", json!({"kind": "card", "i": i, "name": d.name, "text": d.oracle_text, "v": d})).unwrap();
    }
    std::panic::set_hook(Box::new(|_| {}));
    for i in 0..u16::MAX {
        let Ok(f) = catch_unwind(AssertUnwindSafe(|| pool.filter(i).clone())) else { break };
        writeln!(out, "{}", json!({"kind": "filter", "i": i, "v": f})).unwrap();
    }
    for i in 0..u16::MAX {
        let Ok(f) = catch_unwind(AssertUnwindSafe(|| pool.condition(i).clone())) else { break };
        writeln!(out, "{}", json!({"kind": "condition", "i": i, "v": f})).unwrap();
    }
    for i in 0..u16::MAX {
        let Ok(f) = catch_unwind(AssertUnwindSafe(|| pool.ability(AbilityId(i as _)).clone())) else { break };
        writeln!(out, "{}", json!({"kind": "ability", "i": i, "v": f})).unwrap();
    }
}
