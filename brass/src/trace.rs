//! Optional event log of everything the engine does automatically (forced
//! steps, resource sources, market trades, flips, income, scoring), so a game
//! can be checked by eye. Off by default; costs nothing when off.

use std::cell::{Cell, RefCell};

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static MANUAL: Cell<bool> = const { Cell::new(false) };
}

/// Stop the engine from applying single-option decisions by itself (every
/// decision then waits for a step). Off by default; used by bridges to other
/// engines, which ask for every decision. Not a rule change.
pub fn set_manual(on: bool) {
    MANUAL.with(|c| c.set(on));
}

pub fn manual() -> bool {
    MANUAL.with(|c| c.get())
}

pub fn enable(on: bool) {
    ON.with(|c| c.set(on));
}

pub fn enabled() -> bool {
    ON.with(|c| c.get())
}

#[inline]
pub fn note(f: impl FnOnce() -> String) {
    if enabled() {
        let msg = f();
        LOG.with(|l| l.borrow_mut().push(msg));
    }
}

/// Take the events logged since the last call.
pub fn take() -> Vec<String> {
    LOG.with(|l| std::mem::take(&mut *l.borrow_mut()))
}
