// RECOVERED VERBATIM from session transcript ~/.claude/projects/-Users-simonchervenak-Documents-GitHub-tzgolk-in/c4bd7590-6b82-4185-8b9a-4915817d4c60/subagents/agent-a143972e5db09fc5b.jsonl
// line 123, 2026-09-07T02:21:01.242Z (UTC); written by heredoc to $SP/probe/src/main.rs; version 4 of 5
// (scratchpad file, never committed)
use tzolkin::state::*;
use tzolkin::moves::Move;
use tzolkin::effect::Choice;
fn main() {
    println!("GameState  {} bytes", std::mem::size_of::<GameState>());
    println!("Player     {} bytes", std::mem::size_of::<Player>());
    println!("Move       {} bytes", std::mem::size_of::<Move>());
    println!("Choice     {} bytes", std::mem::size_of::<Choice>());
    println!("Effect     {} bytes", std::mem::size_of::<tzolkin::effect::Effect>());
}
