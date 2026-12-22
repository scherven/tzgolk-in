//! Rules tokens: a format-free description of any card, read from phase's
//! parsed card (the same structure the engine plays), not from a hand-picked
//! feature list. Every card becomes a bag of tokens such as
//!
//!   type:Creature  sub:Elf  kw:Flying  pt:2/2
//!   trig:ChangesZone  trig.destination=Battlefield  trig.valid_card:SelfRef
//!   trig:ChangesZone>effect:LoseLife  LoseLife.amount:Ref  Ref.qty:Devotion
//!   ab:Activated>effect:Mana  cost:Tap  static:Continuous  AddPower.value=1
//!
//! i.e. every keyword, type and subtype, every ability's context (spell,
//! activated, mana, trigger mode, static mode, replacement event), every
//! effect in each ability chain with its context, and every tagged node of the
//! tree with its enum fields and small numbers. A second face (adventure,
//! transform, split, MDFC) adds its tokens too, plus `faces:2` and `back:type:T`.
//!
//! The token list (mtg/room/rules-tokens.txt) is frozen from phase's whole card
//! database, so the layout of card vectors is the same for every format.
//! Tokens not in the list (new mechanics) still count: they are hashed into
//! `HASH_BUCKETS` slots. The list is append-only: `tools/sync-phase.sh`
//! appends tokens that phase updates introduce, which only adds columns at
//! the end of every card vector, and nets trained before then still load.

use serde_json::Value;

pub const HASH_BUCKETS: usize = 256;

/// Fields of a face that describe rules (all others are names, text, art,
/// printings and so on).
const RULES_FIELDS: [&str; 8] =
    ["card_type", "keywords", "abilities", "triggers", "static_abilities", "replacements", "mana_cost", "color_override"];

/// Keys whose values are prose or ids, never rules.
const SKIP_KEYS: [&str; 7] = ["description", "oracle_text", "target_prompt", "name", "scryfall_oracle_id", "flavor_name", "non_ability_text"];

fn small(v: &Value) -> Option<String> {
    match v {
        Value::Number(n) => n.as_i64().map(|i| i.clamp(-10, 10).to_string()),
        Value::Bool(true) => Some("yes".into()),
        Value::String(s) if s.len() <= 40 && !s.contains(' ') && !s.contains('~') => Some(s.clone()),
        _ => None,
    }
}

/// Tokens of one face (serialized `CardFace`), appended to `out`.
pub fn face_tokens(face: &Value, prefix: &str, out: &mut Vec<String>) {
    let mut push = |t: String| out.push(format!("{prefix}{t}"));
    let Some(obj) = face.as_object() else { return };
    let mut toks = Vec::new();
    if let Some(ct) = obj.get("card_type") {
        for (k, tag) in [("supertypes", "super"), ("core_types", "type"), ("subtypes", "sub")] {
            for t in ct.get(k).and_then(Value::as_array).into_iter().flatten() {
                if let Some(s) = t.as_str() {
                    toks.push(format!("{tag}:{s}"));
                }
            }
        }
    }
    let fixed = |v: Option<&Value>| -> Option<String> {
        let v = v?;
        if v.get("type").and_then(Value::as_str) == Some("Fixed") {
            v.get("value").and_then(small)
        } else if v.is_null() {
            None
        } else {
            Some("X".into())
        }
    };
    if let (Some(p), Some(t)) = (fixed(obj.get("power")), fixed(obj.get("toughness"))) {
        toks.push(format!("pt:{p}/{t}"));
        toks.push(format!("power={p}"));
        toks.push(format!("toughness={t}"));
    }
    if let Some(l) = obj.get("loyalty").and_then(Value::as_str) {
        toks.push(format!("loyalty={l}"));
    }
    for k in obj.get("keywords").and_then(Value::as_array).into_iter().flatten() {
        match k {
            Value::String(s) => toks.push(format!("kw:{s}")),
            Value::Object(o) => {
                let head = o.get("type").and_then(Value::as_str).unwrap_or("?");
                toks.push(format!("kw:{head}"));
                walk(k, "kw", head, &mut toks);
            }
            _ => {}
        }
    }
    for a in obj.get("abilities").and_then(Value::as_array).into_iter().flatten() {
        let kind = a.get("kind").and_then(Value::as_str).unwrap_or("?");
        let ctx = if a.get("is_mana_ability").and_then(Value::as_bool) == Some(true) { "ab:Mana".to_string() } else { format!("ab:{kind}") };
        toks.push(ctx.clone());
        chain(a, &ctx, &mut toks);
        walk(a, "ab", &ctx, &mut toks);
    }
    for t in obj.get("triggers").and_then(Value::as_array).into_iter().flatten() {
        let ctx = format!("trig:{}", t.get("mode").and_then(Value::as_str).unwrap_or("?"));
        toks.push(ctx.clone());
        if let Some(e) = t.get("execute") {
            chain(e, &ctx, &mut toks);
        }
        walk(t, "trig", &ctx, &mut toks);
    }
    for s in obj.get("static_abilities").and_then(Value::as_array).into_iter().flatten() {
        let ctx = format!("static:{}", s.get("mode").and_then(Value::as_str).unwrap_or("?"));
        toks.push(ctx.clone());
        walk(s, "static", &ctx, &mut toks);
    }
    for r in obj.get("replacements").and_then(Value::as_array).into_iter().flatten() {
        let ctx = format!("repl:{}", r.get("event").and_then(Value::as_str).unwrap_or("?"));
        toks.push(ctx.clone());
        if let Some(e) = r.get("execute") {
            chain(e, &ctx, &mut toks);
        }
        walk(r, "repl", &ctx, &mut toks);
    }
    if let Some(mc) = obj.get("mana_cost") {
        walk(mc, "cost", "mana", &mut toks);
    }
    for t in toks {
        push(t);
    }
}

/// `ctx>effect:T` for every effect along an ability's sub_ability chain.
fn chain(ability: &Value, ctx: &str, out: &mut Vec<String>) {
    let mut cur = Some(ability);
    let mut depth = 0;
    while let Some(a) = cur {
        if let Some(t) = a.get("effect").and_then(|e| e.get("type")).and_then(Value::as_str) {
            out.push(format!("{ctx}>effect:{t}"));
        }
        if let Some(c) = a.get("cost").and_then(|c| c.get("type")).and_then(Value::as_str) {
            out.push(format!("{ctx}>cost:{c}"));
        }
        if let Some(d) = a.get("duration").and_then(|d| d.as_str().map(String::from).or_else(|| d.get("type").and_then(Value::as_str).map(String::from))) {
            out.push(format!("{ctx}>duration:{d}"));
        }
        if depth > 0 {
            out.push(format!("{ctx}>chain{}", depth.min(3)));
        }
        depth += 1;
        cur = a.get("sub_ability").filter(|s| !s.is_null());
    }
}

/// Every tagged node (`{"type": T, ...}`) as `key:T`, its enum and small-number
/// fields as `T.k=v`, and untagged objects' fields as `parent.k=v`.
fn walk(v: &Value, key: &str, parent: &str, out: &mut Vec<String>) {
    match v {
        Value::Object(o) => {
            let tag = o.get("type").and_then(Value::as_str);
            let here = match tag {
                Some(t) => {
                    out.push(format!("{key}:{t}"));
                    t.to_string()
                }
                None => parent.to_string(),
            };
            for (k, c) in o {
                if k == "type" || SKIP_KEYS.contains(&k.as_str()) {
                    continue;
                }
                // The ability's own kind/mode/event is already its context token.
                let ability_root = ["ab:", "trig:", "static:", "repl:"].iter().any(|p| here.starts_with(p));
                if ability_root && matches!(k.as_str(), "kind" | "mode" | "event" | "is_mana_ability") {
                    continue;
                }
                match c {
                    Value::Object(_) => walk(c, k, &here, out),
                    Value::Array(a) => {
                        for x in a {
                            if let Some(s) = small(x) {
                                out.push(format!("{here}.{k}={s}"));
                            } else {
                                walk(x, k, &here, out);
                            }
                        }
                    }
                    _ => {
                        if let Some(s) = small(c) {
                            out.push(format!("{here}.{k}={s}"));
                        }
                    }
                }
            }
        }
        Value::Array(a) => {
            for x in a {
                walk(x, key, parent, out);
            }
        }
        _ => {
            if let Some(s) = small(v) {
                out.push(format!("{parent}.{key}={s}"));
            }
        }
    }
}

/// Tokens of a card given its faces (front first), with counts (e.g. two
/// triggers of the same mode count twice). A second face adds its own rules
/// tokens (same names as a front face's) plus `back:` tokens for its types.
pub fn card_tokens(faces: &[Value]) -> Vec<(String, u32)> {
    let mut all = Vec::new();
    for (i, f) in faces.iter().enumerate() {
        face_tokens(f, "", &mut all);
        if i > 0 {
            back_tokens(f, &mut all);
        }
    }
    all.sort();
    let mut out: Vec<(String, u32)> = Vec::new();
    for t in all {
        match out.last_mut() {
            Some((last, n)) if *last == t => *n += 1,
            _ => out.push((t, 1)),
        }
    }
    out
}

/// `faces:2` and the second face's types as `back:type:T`.
pub fn back_tokens(face: &Value, out: &mut Vec<String>) {
    out.push("faces:2".into());
    let ct = face.get("card_type");
    for t in ct.and_then(|c| c.get("core_types")).and_then(Value::as_array).into_iter().flatten() {
        if let Some(s) = t.as_str() {
            out.push(format!("back:type:{s}"));
        }
    }
}

/// Only the rules part of a serialized face (smaller to walk and to hash).
pub fn rules_part(face: &Value) -> Value {
    let mut o = serde_json::Map::new();
    for k in RULES_FIELDS.iter().chain(["power", "toughness", "loyalty"].iter()) {
        if let Some(v) = face.get(*k) {
            o.insert(k.to_string(), v.clone());
        }
    }
    Value::Object(o)
}

/// Bucket of a token outside the frozen list (FNV-1a).
pub fn hash_bucket(token: &str) -> usize {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in token.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    (h % HASH_BUCKETS as u64) as usize
}

/// The frozen token list: token → index.
pub struct TokenList {
    pub names: Vec<String>,
    index: std::collections::HashMap<String, usize>,
}

impl TokenList {
    pub fn parse(text: &str) -> TokenList {
        let names: Vec<String> =
            text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).map(|l| l.split('\t').next().unwrap().to_string()).collect();
        let index = names.iter().enumerate().map(|(i, n)| (n.clone(), i)).collect();
        TokenList { names, index }
    }

    /// The list shipped with the repo (mtg/room/rules-tokens.txt).
    pub fn builtin() -> TokenList {
        TokenList::parse(include_str!("../rules-tokens.txt"))
    }

    /// Vector length: hash buckets, then the listed tokens. The list is
    /// append-only and comes last, so a longer list only adds columns at the
    /// end (nets trained on the shorter one read a prefix).
    pub fn dim(&self) -> usize {
        HASH_BUCKETS + self.names.len()
    }

    /// Token counts of a card (capped at 4) into `out` (`dim()` long):
    /// unlisted tokens in the hash buckets, listed ones after them.
    pub fn vector(&self, tokens: &[(String, u32)], out: &mut [f32]) {
        for (t, n) in tokens {
            let i = self.index.get(t).map_or_else(|| hash_bucket(t), |&i| HASH_BUCKETS + i);
            out[i] = (out[i] + *n as f32).min(4.0);
        }
    }
}

/// Count tokens over a whole card-data export (name → serialized face) and
/// return (token, cards having it), most common first, those in ≥ `min_df` cards.
pub fn token_frequencies(card_data: &serde_json::Map<String, Value>, min_df: usize) -> Vec<(String, usize)> {
    let mut df: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut toks = Vec::new();
    for face in card_data.values() {
        toks.clear();
        face_tokens(face, "", &mut toks);
        if face.get("face_index").and_then(Value::as_u64) == Some(1) {
            back_tokens(face, &mut toks);
        }
        toks.sort();
        toks.dedup();
        for t in &toks {
            *df.entry(t.clone()).or_default() += 1;
        }
    }
    let mut v: Vec<(String, usize)> = df.into_iter().filter(|(_, n)| *n >= min_df).collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v
}
