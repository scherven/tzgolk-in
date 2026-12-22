// RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/agent-acd4a7d1c73e153c8.jsonl
// line 165, 2026-09-07T22:41:20.585Z (UTC); written by heredoc to /private/tmp/claude-501/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c022ad4d-2e63-463b-bc70-9327f34a42b4/scratchpad/nametest.rs; version 1 of 1
// (scratchpad file, never committed)
fn main() {
    for spec in [
        "mcts:2048",
        "mcts:2048:heuristic:ord=prior",
        "mcts:2048:heuristic:ord=grad",
        "mcts:2048:heuristic:nocap",
        "mcts:2048:heuristic:wcap=512",
        "mcts:2048:heuristic:k=64",
        "mcts:2048:heuristic:priors=1ply",
        "mcts:2048:heuristic:priors=1ply,nocap,k=64",
        "mcts:2048:heuristic:wc=1.0,wa=0.75",
        "mcts:512", "mcts:8192",
    ] {
        match tzolkin::record::AgentSpec::parse(spec, false) {
            Ok(s) => println!("{:<44} -> {}", spec, s.instance().name()),
            Err(e) => println!("{:<44} -> ERR {}", spec, e),
        }
    }
}
