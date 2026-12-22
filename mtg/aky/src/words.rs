//! Options in words, for people, puzzles' goals and notes. Never in the hot path.

use mtg_ai::combat::To;

use crate::act::Act;
use crate::encode::Decision;
use crate::view::View;

/// An option as `mtg_room::trace::describe` writes phase's action: its name, then
/// its cards by name and its other values as key=value, at most 200 bytes:
/// "PassPriority", "CastSpell: Shock, payment_mode...", "DecideOptionalEffect:
/// accept=true". Puzzles look for "PassPriority", "accept=true" and card names in it.
pub fn describe(view: &View, act: &Act) -> String {
    let _ = (view, act);
    todo!("W6")
}

/// Option `i` of a decision, also of a step ("Bear attacks", "Elf blocks Bear",
/// "Elf doesn't block", "Bear stays home", as `PlayGame::action_name`).
pub fn option(d: &Decision, i: usize) -> String {
    let Some(step) = &d.step else { return describe(&d.view, &d.view.options[i]) };
    let name = |id: engine::types::identifiers::ObjectId| d.view.obj(crate::steps::id(id)).map_or("?", |o| o.name.text);
    let x = step.asked().map_or("?", name);
    use engine::game::combat::AttackTarget as T;
    match step.options()[i] {
        To::Stay if step.is_block() => format!("{x} doesn't block"),
        To::Stay => format!("{x} stays home"),
        To::Attack(T::Player(_)) => format!("{x} attacks"),
        To::Attack(T::Planeswalker(t) | T::Battle(t)) => format!("{x} attacks {}", name(t)),
        To::Block(a) => format!("{x} blocks {}", name(a)),
    }
}
