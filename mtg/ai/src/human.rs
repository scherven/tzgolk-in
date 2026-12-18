//! Human draft data: 17Lands public draft dumps (CC BY 4.0,
//! https://www.17lands.com/public_datasets) → pick-layer training shards.
//!
//! Each CSV row is one pick: the pack's contents (`pack_card_<name>` counts),
//! the pool so far (`pool_<name>`), the card taken (`pick`), and the drafter's
//! rank and win-rate bucket. Rows of one draft are contiguous; earlier rows
//! give the packs seen and passed (`PickView::seen_passed`). Every pick is
//! encoded with the same `PickView` the room's draft layer uses, so a net
//! pretrained here plays in the room unchanged.
//!
//! The split (see `Split`) is by draft: a draft is held out if it started on
//! or after `holdout_from`, or if its id hashes into the 1-in-`every` slice.
//! Held-out drafts go to `OUT/test`, the rest to `OUT/train`; both are
//! directories of shards (`selfplay/src/records.rs`) that
//! `selfplay/train/shards.py::load_iteration` reads. Extra per-record files
//! in each shard: `skill.u8` (the drafter's game win-rate bucket × 100, 255 =
//! unknown), `rank.u8` (0 unknown, 1 bronze … 6 mythic), `wins.u8` (the
//! event's match wins).

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{self, BufRead, BufWriter, Write};
use std::path::{Path, PathBuf};

use selfplay::game::Game;
use selfplay::records::ShardWriter;
use selfplay::runner::{GameResult, Record, Setup};

use crate::ctx::ctx;
use crate::draft::{PickView, D_ACT, D_OBS};
use crate::encoder::{Detached, Encoder};

/// Which drafts are held out.
#[derive(Debug, Clone)]
pub struct Split {
    /// Drafts started on or after this date (YYYY-MM-DD) are held out.
    pub holdout_from: String,
    /// Also one draft in `every` by id hash (0 = none).
    pub every: u64,
}

impl Split {
    pub fn held_out(&self, draft_id: &str, draft_time: &str) -> bool {
        (!self.holdout_from.is_empty() && draft_time >= self.holdout_from.as_str())
            || (self.every > 0 && fnv(draft_id) % self.every == 0)
    }
}

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Split one CSV line into fields (double-quoted fields may hold commas and
/// doubled quotes).
pub fn csv_fields(line: &str, out: &mut Vec<String>) {
    out.clear();
    let mut cur = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                cur.push('"');
                chars.next();
            }
            ('"', _) => quoted = !quoted,
            (',', false) => out.push(std::mem::take(&mut cur)),
            ('\r' | '\n', false) => {}
            _ => cur.push(c),
        }
    }
    out.push(cur);
}

/// name → rarity from 17Lands' `cards.csv`, preferring rows of `set`.
pub fn rarities(cards_csv: &Path, set: &str) -> io::Result<HashMap<String, String>> {
    let mut out: HashMap<String, (bool, String)> = HashMap::new();
    let mut f = Vec::new();
    let mut lines = io::BufReader::new(File::open(cards_csv)?).lines();
    let header = lines.next().transpose()?.unwrap_or_default();
    csv_fields(&header, &mut f);
    let col = |k: &str, f: &[String]| f.iter().position(|x| x == k);
    let (ie, in_, ir) = (col("expansion", &f), col("name", &f), col("rarity", &f));
    let (Some(ie), Some(in_), Some(ir)) = (ie, in_, ir) else {
        return Err(io::Error::other("cards.csv: expected expansion, name, rarity columns"));
    };
    for line in lines {
        csv_fields(&line?, &mut f);
        if f.len() <= ie.max(in_).max(ir) {
            continue;
        }
        let mine = f[ie] == set;
        let e = out.entry(f[in_].clone()).or_insert((false, String::new()));
        if mine || e.1.is_empty() {
            *e = (mine, f[ir].clone());
        }
    }
    Ok(out.into_iter().map(|(k, (_, r))| (k, r)).collect())
}

struct Pick {
    pack_number: u8,
    pick_number: u8,
    pick: String,
    pack: Vec<String>,
    pool: Vec<String>,
}

struct Draft {
    id: String,
    time: String,
    rank: u8,
    skill: u8,
    wins: u8,
    picks: Vec<Pick>,
}

/// One output side (train or test): rotating shards plus the extra files.
struct Side {
    dir: PathBuf,
    shard_rows: u64,
    n_shard: usize,
    writer: Option<(ShardWriter, [BufWriter<File>; 3])>,
    records: u64,
    drafts: u64,
}

impl Side {
    fn new(dir: PathBuf, shard_rows: u64) -> Side {
        Side { dir, shard_rows, n_shard: 0, writer: None, records: 0, drafts: 0 }
    }

    fn add(&mut self, r: &GameResult, extra: [u8; 3]) -> io::Result<()> {
        if self.writer.as_ref().is_some_and(|(w, _)| w.records >= self.shard_rows) {
            self.close()?;
        }
        if self.writer.is_none() {
            let d = self.dir.join(format!("s{:03}", self.n_shard));
            self.n_shard += 1;
            let w = ShardWriter::create(&d, &PickView::spec())?;
            let open = |n: &str| File::create(d.join(n)).map(|f| BufWriter::new(f));
            self.writer = Some((w, [open("skill.u8")?, open("rank.u8")?, open("wins.u8")?]));
        }
        let (w, files) = self.writer.as_mut().unwrap();
        w.add(r)?;
        for f in files.iter_mut().zip(extra) {
            for _ in &r.records {
                f.0.write_all(&[f.1])?;
            }
        }
        self.records += r.records.len() as u64;
        self.drafts += 1;
        Ok(())
    }

    fn close(&mut self) -> io::Result<()> {
        if let Some((w, mut files)) = self.writer.take() {
            w.finish()?;
            for f in files.iter_mut() {
                f.flush()?;
            }
        }
        Ok(())
    }
}

pub struct Report {
    pub train_records: u64,
    pub train_drafts: u64,
    pub test_records: u64,
    pub test_drafts: u64,
    pub skipped_picks: u64,
    /// Card names the format's vocabulary doesn't know, with counts.
    pub unknown: BTreeMap<String, u64>,
}

fn rank_code(rank: &str) -> u8 {
    match rank.to_ascii_lowercase().as_str() {
        "bronze" => 1,
        "silver" => 2,
        "gold" => 3,
        "platinum" => 4,
        "diamond" => 5,
        "mythic" => 6,
        _ => 0,
    }
}

/// Read a 17Lands draft CSV (decompressed) and write train/test shards.
pub fn import_picks(
    input: impl BufRead,
    rarity: &HashMap<String, String>,
    split: &Split,
    out: &Path,
    shard_rows: u64,
    limit: Option<u64>,
) -> io::Result<Report> {
    let vocab = &ctx().vocab;
    let mut lines = input.lines();
    let header = lines.next().transpose()?.ok_or_else(|| io::Error::other("empty input"))?;
    let mut h = Vec::new();
    csv_fields(&header, &mut h);
    let col = |k: &str| h.iter().position(|x| x == k).ok_or_else(|| io::Error::other(format!("no column {k}")));
    let (c_id, c_time, c_rank, c_pack, c_pick_n, c_pick) =
        (col("draft_id")?, col("draft_time")?, col("rank")?, col("pack_number")?, col("pick_number")?, col("pick")?);
    let c_wins = col("event_match_wins")?;
    let c_skill = h.iter().position(|x| x == "user_game_win_rate_bucket");
    let pack_cols: Vec<(usize, String)> =
        h.iter().enumerate().filter_map(|(i, k)| k.strip_prefix("pack_card_").map(|n| (i, n.to_string()))).collect();
    let pool_cols: Vec<(usize, String)> =
        h.iter().enumerate().filter_map(|(i, k)| k.strip_prefix("pool_").map(|n| (i, n.to_string()))).collect();

    let mut report = Report {
        train_records: 0,
        train_drafts: 0,
        test_records: 0,
        test_drafts: 0,
        skipped_picks: 0,
        unknown: BTreeMap::new(),
    };
    for (_, n) in pack_cols.iter() {
        if vocab.id(n) == 0 {
            report.unknown.insert(n.clone(), 0);
        }
    }
    let mut train = Side::new(out.join("train"), shard_rows);
    let mut test = Side::new(out.join("test"), shard_rows);
    let mut cur: Option<Draft> = None;
    let mut f = Vec::new();
    let mut n_drafts = 0u64;
    let counts = |f: &[String], cols: &[(usize, String)]| -> Vec<String> {
        let mut v = Vec::new();
        for (i, name) in cols {
            let k: usize = f.get(*i).and_then(|x| x.parse().ok()).unwrap_or(0);
            v.extend((0..k).map(|_| name.clone()));
        }
        v
    };
    let mut flush = |d: Draft, report: &mut Report| -> io::Result<()> {
        let (r, skipped) = draft_result(d.picks, rarity, &mut report.unknown);
        report.skipped_picks += skipped;
        let side = if split.held_out(&d.id, &d.time) { &mut test } else { &mut train };
        if !r.records.is_empty() {
            let mut r = r;
            r.scores = vec![f32::from(d.wins)];
            r.setup.deal = fnv(&d.id);
            side.add(&r, [d.skill, d.rank, d.wins])?;
        }
        Ok(())
    };
    for line in lines {
        csv_fields(&line?, &mut f);
        if f.len() < h.len() {
            continue;
        }
        if cur.as_ref().is_some_and(|d| d.id != f[c_id]) {
            flush(cur.take().unwrap(), &mut report)?;
            n_drafts += 1;
            if n_drafts % 20000 == 0 {
                eprintln!("{n_drafts} drafts");
            }
            if limit.is_some_and(|l| n_drafts >= l) {
                break;
            }
        }
        let d = cur.get_or_insert_with(|| Draft {
            id: f[c_id].clone(),
            time: f[c_time].clone(),
            rank: rank_code(&f[c_rank]),
            skill: c_skill
                .and_then(|i| f[i].parse::<f32>().ok())
                .map_or(255, |x| (x * 100.0).round().clamp(0.0, 254.0) as u8),
            wins: f[c_wins].parse::<u8>().unwrap_or(0),
            picks: Vec::new(),
        });
        d.picks.push(Pick {
            pack_number: f[c_pack].parse().unwrap_or(0),
            pick_number: f[c_pick_n].parse().unwrap_or(0),
            pick: f[c_pick].clone(),
            pack: counts(&f, &pack_cols),
            pool: counts(&f, &pool_cols),
        });
    }
    if let Some(d) = cur.take() {
        flush(d, &mut report)?;
    }
    train.close()?;
    test.close()?;
    report.train_records = train.records;
    report.train_drafts = train.drafts;
    report.test_records = test.records;
    report.test_drafts = test.drafts;
    Ok(report)
}

/// One draft's picks as one single-seat "game" of records. Picks with fewer
/// than two distinct choices (the last pick, a missing P1P1 pack) or whose
/// taken card isn't in the pack are skipped.
fn draft_result(
    mut picks: Vec<Pick>,
    rarity: &HashMap<String, String>,
    unknown: &mut BTreeMap<String, u64>,
) -> (GameResult, u64) {
    picks.sort_by_key(|p| (p.pack_number, p.pick_number));
    let spec = PickView::spec();
    let vocab = &ctx().vocab;
    let mut records = Vec::new();
    let mut seen_passed: Vec<String> = Vec::new();
    let mut skipped = 0;
    for p in picks {
        for c in p.pack.iter().chain([&p.pick]) {
            if let Some(n) = unknown.get_mut(c) {
                *n += 1;
            } else if vocab.id(c) == 0 {
                unknown.insert(c.clone(), 1);
            }
        }
        let pack: Vec<(String, String)> =
            p.pack.iter().map(|n| (n.clone(), rarity.get(n).cloned().unwrap_or_default())).collect();
        let view = PickView::new(pack, p.pool, seen_passed.clone(), p.pack_number, p.pick_number, 8);
        let mut left = p.pack.clone();
        if let Some(i) = left.iter().position(|c| *c == p.pick) {
            left.remove(i);
        }
        seen_passed.extend(left);
        let want = vocab.id(&p.pick) as u16;
        let Some(act) = view.ids.iter().position(|&id| id == want) else {
            skipped += 1;
            continue;
        };
        if view.ids.len() < 2 || want == 0 {
            skipped += 1;
            continue;
        }
        records.push(record(&view, act as u16, &spec));
    }
    let setup = Setup::new(0, 1, vec![0], vec![true], 0);
    (GameResult { setup, actions: Vec::new(), scores: vec![0.0], aux: vec![Vec::new()], records, forced: 0, notes: Vec::new() }, skipped)
}

fn record(view: &PickView, act: u16, spec: &selfplay::game::Spec) -> Record {
    let g = Detached(view.clone());
    let mut legal = Vec::new();
    g.legal(&mut legal);
    let mut obs = vec![0u8; D_OBS];
    g.encode(&mut obs);
    let mut sparse = Vec::new();
    g.encode_sparse(&mut sparse);
    let mut afeat = vec![0u8; legal.len() * D_ACT];
    g.action_features(&legal, &mut afeat);
    Record {
        obs,
        hidden: vec![0u8; spec.d_hidden],
        legal,
        act,
        logp: 0.0,
        mover: 0,
        kind: 0,
        baseline: vec![0.0; spec.max_players],
        sparse,
        hsparse: Vec::new(),
        afeat,
        target: Vec::new(),
        style: 0,
    }
}

/// One held-out draft replayed for the viewer: every pick as the human saw
/// it, the card the human took, and the net's probabilities for the pack.
///
/// Reads the CSV from `input` and stops at the chosen draft: `id` if given,
/// else the `nth` held-out draft (0-based) of the file. Only the chosen
/// draft's rows are parsed in full, so a pick is cheap even late in the file.
/// Returns one room event record (`room::record::EventRecord`'s fields that
/// the viewer reads), with one seat: the human, and per pick `net_index` and
/// `net_card` (the net's argmax) next to `index` and `card` (the human's).
pub fn replay_draft(
    input: impl BufRead,
    rarity: &HashMap<String, String>,
    split: &Split,
    id: Option<&str>,
    nth: u64,
    net: &selfplay::nn::Net,
    format: &str,
) -> io::Result<serde_json::Value> {
    let mut lines = input.lines();
    let header = lines.next().transpose()?.ok_or_else(|| io::Error::other("empty input"))?;
    let mut h = Vec::new();
    csv_fields(&header, &mut h);
    let col = |k: &str| h.iter().position(|x| x == k).ok_or_else(|| io::Error::other(format!("no column {k}")));
    let (c_id, c_time, c_rank, c_pack, c_pick_n, c_pick) =
        (col("draft_id")?, col("draft_time")?, col("rank")?, col("pack_number")?, col("pick_number")?, col("pick")?);
    let (c_wins, c_losses) = (col("event_match_wins")?, col("event_match_losses")?);
    let c_main = h.iter().position(|x| x == "pick_maindeck_rate");
    if c_id.max(c_time) >= 4 || h[..c_id.max(c_time)].iter().any(|x| x.contains('"')) {
        return Err(io::Error::other("draft_id/draft_time are not among the first columns"));
    }
    let pack_cols: Vec<(usize, String)> =
        h.iter().enumerate().filter_map(|(i, k)| k.strip_prefix("pack_card_").map(|n| (i, n.to_string()))).collect();
    let pool_cols: Vec<(usize, String)> =
        h.iter().enumerate().filter_map(|(i, k)| k.strip_prefix("pool_").map(|n| (i, n.to_string()))).collect();
    let counts = |f: &[String], cols: &[(usize, String)]| -> Vec<String> {
        let mut v = Vec::new();
        for (i, name) in cols {
            let k: usize = f.get(*i).and_then(|x| x.parse().ok()).unwrap_or(0);
            v.extend((0..k).map(|_| name.clone()));
        }
        v
    };

    // Find the draft: cheap prefix split per row, full parse only for it.
    let (mut seen_held, mut last_id, mut chosen) = (0u64, String::new(), None::<String>);
    let mut rows: Vec<Vec<String>> = Vec::new();
    for line in lines {
        let line = line?;
        let head: Vec<&str> = line.splitn(5, ',').collect();
        if head.len() < 5 {
            continue;
        }
        let (did, dtime) = (head[c_id], head[c_time]);
        if did != last_id {
            if chosen.is_some() {
                break; // the chosen draft's rows are contiguous and done
            }
            last_id = did.to_string();
            let want = match id {
                Some(x) => x == did,
                None if split.held_out(did, dtime) => {
                    seen_held += 1;
                    seen_held == nth + 1
                }
                None => false,
            };
            if want {
                chosen = Some(did.to_string());
            }
        }
        if chosen.is_some() {
            let mut f = Vec::new();
            csv_fields(&line, &mut f);
            if f.len() >= h.len() {
                rows.push(f);
            }
        }
    }
    let Some(draft_id) = chosen else {
        return Err(io::Error::other(match id {
            Some(x) => format!("no draft {x} in the input"),
            None => format!("only {seen_held} held-out drafts in the input (asked for #{nth})"),
        }));
    };
    let f0 = &rows[0];
    let held = split.held_out(&draft_id, &f0[c_time]);
    let (wins, losses) = (f0[c_wins].parse::<u32>().unwrap_or(0), f0[c_losses].parse::<u32>().unwrap_or(0));
    let mut picks: Vec<(u8, u8, String, Vec<String>, Vec<String>, Option<f32>)> = rows
        .iter()
        .map(|f| {
            (f[c_pack].parse().unwrap_or(0), f[c_pick_n].parse().unwrap_or(0), f[c_pick].clone(),
             counts(f, &pack_cols), counts(f, &pool_cols), c_main.and_then(|i| f[i].parse().ok()))
        })
        .collect();
    picks.sort_by_key(|p| (p.0, p.1));

    let vocab = &ctx().vocab;
    let mut sc = selfplay::nn::Scratch::default();
    let (mut logits, mut value, mut probs) = (Vec::new(), Vec::new(), Vec::new());
    let mut seen_passed: Vec<String> = Vec::new();
    let (mut out, mut agree, mut scored) = (Vec::new(), 0u32, 0u32);
    for (pack_number, pick_number, took, pack, pool, maindeck) in picks {
        let packr: Vec<(String, String)> =
            pack.iter().map(|n| (n.clone(), rarity.get(n).cloned().unwrap_or_default())).collect();
        let view = PickView::new(packr, pool, seen_passed.clone(), pack_number, pick_number, 8);
        let mut left = pack.clone();
        if let Some(i) = left.iter().position(|c| *c == took) {
            left.remove(i);
        }
        seen_passed.extend(left);
        let human_index = pack.iter().position(|c| *c == took);
        let g = Detached(view.clone());
        let mut legal = Vec::new();
        g.legal(&mut legal);
        let (mut weights, mut net_index) = (Vec::new(), None);
        if !legal.is_empty() {
            net.evaluate(&[&g], &[&legal], &mut sc, &mut logits, &mut value);
            selfplay::nn::softmax(&logits, 1.0, &mut probs);
            weights = pack
                .iter()
                .map(|c| legal.iter().position(|&id| id == vocab.id(c) as u16).map_or(0.0, |j| (probs[j] * 10_000.0).round() / 10_000.0))
                .collect();
            let k = (0..probs.len()).max_by(|&a, &b| probs[a].total_cmp(&probs[b]).then(b.cmp(&a))).unwrap_or(0);
            let j = view.ids.iter().position(|&id| id == legal[k]).unwrap_or(0);
            net_index = Some(view.index_of[j]);
        }
        let net_card = net_index.map(|i| pack[i].clone());
        // Scored like the held-out agreement: picks with two or more distinct choices.
        if view.ids.len() >= 2 && human_index.is_some() {
            if let Some(nc) = &net_card {
                scored += 1;
                agree += u32::from(vocab.id(nc) == vocab.id(&took));
            }
        }
        out.push(serde_json::json!({
            "pack": pack_number, "pick": pick_number, "pack_size": pack.len(),
            "index": human_index, "card": took, "seen": pack,
            "weights": weights, "net_index": net_index, "net_card": net_card,
            "human_maindeck_rate": maindeck,
        }));
    }
    let code = format.strip_prefix("set:").unwrap_or(format);
    Ok(serde_json::json!({
        "version": 0, "room": 0, "seed": fnv(&draft_id), "phase_commit": "", "ms": 0,
        "format": {"kind": "set", "code": code}, "banned": [], "best_of": 1,
        "agents": [format!("17Lands drafter ({}, went {wins}-{losses})", f0[c_rank].clone().if_empty("rank unknown"))],
        "standings": [{"match_wins": wins, "match_losses": losses, "match_draws": 0, "game_wins": 0, "game_losses": 0}],
        "packs": [], "picks": [out], "decks": [[]], "build_errors": [null], "matches": [],
        "human": {"draft_id": draft_id, "draft_time": f0[c_time], "rank": f0[c_rank], "held_out": held,
                  "agree": agree, "scored": scored},
    }))
}

trait IfEmpty {
    fn if_empty(self, d: &str) -> String;
}
impl IfEmpty for String {
    fn if_empty(self, d: &str) -> String {
        if self.is_empty() { d.to_string() } else { self }
    }
}
