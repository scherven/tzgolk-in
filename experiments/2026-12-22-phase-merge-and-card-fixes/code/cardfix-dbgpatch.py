import sys,re
p=sys.argv[1]
s=open(p).read()
helper='''
fn cardfix_dbg_diff(a: &serde_json::Value, b: &serde_json::Value, path: String, out: &mut Vec<String>) {
    if out.len() > 40 { return; }
    match (a, b) {
        (serde_json::Value::Object(x), serde_json::Value::Object(y)) => {
            for k in x.keys().chain(y.keys().filter(|k| !x.contains_key(*k))) {
                match (x.get(k), y.get(k)) {
                    (Some(l), Some(r)) => cardfix_dbg_diff(l, r, format!("{path}.{k}"), out),
                    (l, r) => out.push(format!("{path}.{k}: {:?} vs {:?}", l.map(|v| v.to_string().chars().take(300).collect::<String>()), r.map(|v| v.to_string().chars().take(300).collect::<String>()))),
                }
            }
        }
        (serde_json::Value::Array(x), serde_json::Value::Array(y)) if x.len() == y.len() => {
            for (i, (l, r)) in x.iter().zip(y).enumerate() { cardfix_dbg_diff(l, r, format!("{path}[{i}]"), out); }
        }
        _ if a != b => out.push(format!("{path}: {} vs {}", a.to_string().chars().take(400).collect::<String>(), b.to_string().chars().take(400).collect::<String>())),
        _ => {}
    }
}
fn cardfix_dbg(tag: &str, a: &GameState, b: &GameState) {
    if std::env::var("CARDFIX_DBG").is_err() { return; }
    let mut out = Vec::new();
    if let (Ok(x), Ok(y)) = (rules_projection(a), rules_projection(b)) { cardfix_dbg_diff(&x, &y, String::new(), &mut out); }
    eprintln!("CARDFIX {tag}: {} diffs", out.len());
    for line in out { eprintln!("  {line}"); }
}
'''
s=s.replace("/// How many passes [`settle`] makes", helper+"\n/// How many passes [`settle`] makes",1)
s=s.replace("""    if !left_only_its_effects(activated, &without, (source_id, ability_index)) {
        return false;
    }""","""    let dbg_activated = activated.clone();
    if !left_only_its_effects(activated, &without, (source_id, ability_index)) {
        cardfix_dbg("left_only_its_effects(raw activated vs without)", &dbg_activated, &without);
        return false;
    }""",1)
s=s.replace("""    shadowed
        && matches!(""","""    if std::env::var("CARDFIX_DBG").is_ok() { eprintln!("CARDFIX shadowed={shadowed}"); cardfix_dbg("settles_alike", &without, &with); }
    shadowed
        && matches!(""",1)
s=s.replace("""        (Some(without), Some(with)) => settles_alike(without, with, &repeat),
        _ => false,""","""        (Some(without), Some(with)) => settles_alike(without, with, &repeat),
        (a, b) => { if std::env::var("CARDFIX_DBG").is_ok() { eprintln!("CARDFIX settle none: {} {}", a.is_some(), b.is_some()); } false }""",1)
s=s.replace("""    let Some(with) = settle(with, repeat_entry.as_slice()) else {
        return false;""","""    let Some(with) = settle(with, repeat_entry.as_slice()) else {
        if std::env::var("CARDFIX_DBG").is_ok() { eprintln!("CARDFIX first settle none"); }
        return false;""",1)
s=s.replace("""        || !repeat_only_resets_characteristics(ability)
    {
        return false;""","""        || !repeat_only_resets_characteristics(ability)
    {
        if std::env::var("CARDFIX_DBG").is_ok() { eprintln!("CARDFIX early: pending={} resets={}", pending.len(), repeat_only_resets_characteristics(ability)); }
        return false;""",1)
s=s.replace("""        || with.stack.len() != below + 1
    {
        return false;""","""        || with.stack.len() != below + 1
    {
        if std::env::var("CARDFIX_DBG").is_ok() { eprintln!("CARDFIX activation stack mismatch"); }
        return false;""",1)
assert s.count("CARDFIX")>=8, s.count("CARDFIX")
open(p,'w').write(s)
