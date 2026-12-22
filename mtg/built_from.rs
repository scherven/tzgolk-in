// What a program is built from, for the build scripts of `mtg-ai` and `mtg-aky` (they `include!` this file).
//
// The result is one line of JSON, compiled into the program. It prints it with `PROGRAM built`, and in `PROGRAM spec`:
//
//   {"antikythera": {"folder": "mtg/antikythera-layer.nosync", "paths": ["crates", "cards", "Cargo.toml"], "branch": "tzgolk/layer",
//                    "commit": "941c46af...", "edits": ["crates/antikythera-core/src/x.rs"], "code": "5d0e..."}, "phase": {...}, "main": {...}}
//
// `code` stands for the content of all files under `paths`, whether committed or not: two programs with the same `code`
// everywhere were built from the same text. `edits` are the files that differed from `commit`. `selfplay/tools/trainctl.py`
// (`code_state`) computes the same for a checkout; a change here needs the same change there, and
// `selfplay/tools/trainctl_test.py` compares the two.
//
// What git can't say isn't guessed: the line is then {"unknown": "why"}, and the run tools refuse such a program.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

/// One checkout: its name in the tools, its folder from the repository's root, and what of it can reach the program.
struct Part {
    key: &'static str,
    folder: String,
    paths: Vec<&'static str>,
}

fn git(root: &Path, args: &[&str], input: Option<&str>) -> Result<String, String> {
    let mut c = Command::new("git");
    c.arg("-C").arg(root).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    for v in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_PREFIX"] {
        c.env_remove(v);
    }
    let mut child = c.spawn().map_err(|e| format!("git: {e}"))?;
    let mut stdin = child.stdin.take().unwrap();
    let text = input.unwrap_or("").to_owned();
    // From a thread of its own: git may answer before it has read everything.
    let feeder = std::thread::spawn(move || drop(stdin.write_all(text.as_bytes())));
    let out = child.wait_with_output().map_err(|e| format!("git: {e}"))?;
    let _ = feeder.join();
    if !out.status.success() {
        return Err(format!("git {} in {}: {}", args[0], root.display(), String::from_utf8_lossy(&out.stderr).trim()));
    }
    String::from_utf8(out.stdout).map_err(|_| format!("git {}: a file name that isn't UTF-8", args[0]))
}

/// Never part of a program: texts, and the date phase's card download leaves behind.
fn beside(path: &str) -> bool {
    path.ends_with(".md") || path.ends_with("/mtgjson-vintage")
}

fn state(root: &Path, paths: &[&str]) -> Result<(String, String, Vec<String>, String), String> {
    if !git(root, &["rev-parse", "--show-prefix"], None)?.trim().is_empty() {
        return Err(format!("{} is no git checkout of its own", root.display()));
    }
    let commit = git(root, &["rev-parse", "HEAD"], None)?.trim().to_owned();
    let branch = git(root, &["rev-parse", "--abbrev-ref", "HEAD"], None)?.trim().to_owned();
    let with = |args: &[&'static str]| -> Vec<String> { args.iter().map(|x| x.to_string()).chain(["--".into()]).chain(paths.iter().map(|x| x.to_string())).collect() };
    let run = |args: Vec<String>| git(root, &args.iter().map(String::as_str).collect::<Vec<_>>(), None);
    let mut files = BTreeMap::new(); // path -> its content's id
    for line in run(with(&["ls-tree", "-r", "-z", "HEAD"]))?.split('\0').filter(|l| !l.is_empty()) {
        let (meta, path) = line.split_once('\t').ok_or("git ls-tree: an unexpected line")?;
        if !beside(path) {
            files.insert(path.to_owned(), meta.rsplit(' ').next().unwrap().to_owned());
        }
    }
    let mut touched = Vec::new();
    for line in run(with(&["status", "--porcelain=v1", "-z", "--no-renames", "--untracked-files=all"]))?.split('\0').filter(|l| !l.is_empty()) {
        let path = line.get(3..).ok_or("git status: an unexpected line")?;
        if !beside(path) {
            touched.push(path.to_owned());
        }
    }
    touched.sort();
    let (here, gone): (Vec<_>, Vec<_>) = touched.into_iter().partition(|p| root.join(p).is_file());
    let mut edits: Vec<String> = gone.into_iter().filter(|p| files.remove(p).is_some()).collect();
    if !here.is_empty() {
        let ids = git(root, &["hash-object", "--stdin-paths"], Some(&(here.join("\n") + "\n")))?;
        let ids: Vec<&str> = ids.lines().collect();
        if ids.len() != here.len() {
            return Err("git hash-object: not one line for each file".into());
        }
        for (path, id) in here.into_iter().zip(ids) {
            if files.insert(path.clone(), id.to_owned()).as_deref() != Some(id) {
                edits.push(path);
            }
        }
    }
    edits.sort();
    let all: String = files.iter().map(|(p, id)| format!("{id} {p}\n")).collect();
    let code = git(root, &["hash-object", "--stdin"], Some(&all))?.trim().to_owned();
    Ok((commit, branch, edits, code))
}

fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if (c as u32) < 0x20 => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out + "\""
}

fn list<S: AsRef<str>>(items: &[S]) -> String {
    format!("[{}]", items.iter().map(|x| quoted(x.as_ref())).collect::<Vec<_>>().join(", "))
}

/// The line of JSON for these checkouts of the repository at `repo`.
fn built_from(repo: &Path, parts: &[Part]) -> String {
    let mut out = Vec::new();
    for p in parts {
        match state(&repo.join(&p.folder), &p.paths) {
            Ok((commit, branch, edits, code)) => out.push(format!(
                "{}: {{\"folder\": {}, \"paths\": {}, \"branch\": {}, \"commit\": {}, \"edits\": {}, \"code\": {}}}",
                quoted(p.key), quoted(&p.folder), list(&p.paths), quoted(&branch), quoted(&commit), list(&edits), quoted(&code)
            )),
            Err(why) => return format!("{{\"unknown\": {}}}", quoted(&why)),
        }
    }
    format!("{{{}}}", out.join(", "))
}

/// The folder of a dependency's checkout, from the workspace's Cargo.toml: `engine = { path = "phase.nosync/crates/...`.
#[allow(dead_code)]
fn checkout_of(repo: &Path, dependency: &str) -> String {
    let toml = std::fs::read_to_string(repo.join("mtg/Cargo.toml")).expect("mtg/Cargo.toml");
    let line = toml.lines().find(|l| l.split('=').next().unwrap().trim() == dependency).unwrap_or_else(|| panic!("mtg/Cargo.toml names no {dependency}"));
    let path = line.split("path = \"").nth(1).and_then(|r| r.split('/').next()).unwrap_or_else(|| panic!("mtg/Cargo.toml: no path for {dependency}"));
    format!("mtg/{path}")
}

/// Called by both build scripts: compiles the line in as MTG_BUILT_FROM, and has cargo run the script again when one of the
/// files changes, or when an engine moves to another commit.
#[allow(dead_code)]
fn stamp(engines: &[(&'static str, &str)], crates: Vec<&'static str>) {
    let here = std::env::var("CARGO_MANIFEST_DIR").unwrap(); // not canonicalize(): git can't read the paths that gives on Windows
    let repo = Path::new(&here).ancestors().nth(2).expect("the repository").to_path_buf();
    let mut parts: Vec<Part> = engines
        .iter()
        .map(|&(key, dependency)| Part { key, folder: checkout_of(&repo, dependency), paths: if key == "antikythera" { vec!["crates", "cards", "Cargo.toml"] } else { vec!["crates", "Cargo.toml"] } })
        .collect();
    let mut paths = vec!["mtg/Cargo.toml", "mtg/Cargo.lock", "mtg/.cargo", "mtg/rust-toolchain.toml", "mtg/built_from.rs", "selfplay/Cargo.toml", "selfplay/src"];
    paths.extend(crates);
    parts.push(Part { key: "main", folder: ".".into(), paths });
    for p in &parts {
        let root = repo.join(&p.folder);
        for path in p.paths.iter().map(|x| root.join(x)).filter(|x| x.exists()) {
            println!("cargo:rerun-if-changed={}", path.display());
        }
        if p.key != "main" {
            // Every commit and checkout adds a line there. Not for this repository: most of its commits touch no program.
            if let Some(log) = git(&root, &["rev-parse", "--git-path", "logs/HEAD"], None).ok().map(|l| root.join(l.trim())).filter(|l| l.exists()) {
                println!("cargo:rerun-if-changed={}", log.display());
            }
        }
    }
    let line = built_from(&repo, &parts);
    if line.starts_with("{\"unknown\"") {
        println!("cargo:warning=this program can't say what it was built from, and the run tools will refuse it: {line}");
    }
    println!("cargo:rustc-env=MTG_BUILT_FROM={line}");
}
