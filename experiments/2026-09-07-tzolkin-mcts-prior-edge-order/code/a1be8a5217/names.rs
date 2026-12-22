// RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-a1be8a521720a41f4.jsonl
// line 98, 2026-09-07T23:03:39.118Z (UTC); written by heredoc to /private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/mcts_opt/names.rs; version 1 of 1
// (scratchpad file, never committed)
fn main() {
    for spec in std::env::args().skip(1) {
        match tzolkin::record::AgentSpec::parse(&spec, false) {
            Ok(s) => println!("{:<52} -> {}", spec, s.instance().name()),
            Err(e) => println!("{:<52} -> ERR {}", spec, e),
        }
    }
}
