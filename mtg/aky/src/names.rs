//! Card names as the inputs use them: every name the play layer meets, once,
//! with its vocabulary id, features and hash places worked out.
//!
//! [`Name`] is a pointer to a leaked entry, so it is `Copy`, `Send` and `Sync`,
//! and equal exactly when the texts are equal. [`name`] takes a lock: call it
//! while tables are built (`cards.rs`) or in tests, never per decision.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, OnceLock};

use mtg_ai::answers;
use mtg_ai::ctx::ctx;
use mtg_room::vocab::{BASICS, CARD_F};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// What the inputs need of one name. The text is phase's (`GameObject::name`):
/// "A // B" for a deck's two-part card, one half's name where phase shows only
/// that half, a token's subtypes, "Hidden Card" for a card its viewer may not
/// see (inputs.md 2.2, 2.5).
pub struct CardName {
    pub text: &'static str,
    /// `Vocab::id`: exact, else the part before " // ", else 0 ("unknown").
    pub vocab: u32,
    /// `Vocab::feat` (all zero for an unknown name).
    pub feat: &'static [u8; CARD_F],
    /// `answers::places(text, answers::CARDS)`: the bytes this name marks.
    pub marks: [u8; 4],
    /// Bit k: it is the k-th basic land's name (Plains, Island, Swamp, Mountain, Forest).
    pub basic: u8,
}

#[derive(Clone, Copy)]
pub struct Name(&'static CardName);

/// phase's name for a card its viewer may not see.
pub const HIDDEN: &str = "Hidden Card";

/// The entry for `text`, made on first use.
pub fn name(text: &str) -> Name {
    static ALL: OnceLock<Mutex<HashMap<&'static str, Name>>> = OnceLock::new();
    let mut all = ALL.get_or_init(Default::default).lock().expect("names");
    if let Some(n) = all.get(text) {
        return *n;
    }
    let vocab = &ctx().vocab;
    let text: &'static str = Box::leak(text.to_string().into_boxed_str());
    let entry = CardName {
        text,
        vocab: vocab.id(text),
        feat: vocab.feat(text),
        marks: answers::places(text, answers::CARDS).map(|i| i as u8),
        basic: BASICS.iter().enumerate().filter(|(_, b)| **b == text).map(|(k, _)| 1 << k).sum(),
    };
    let n = Name(Box::leak(Box::new(entry)));
    all.insert(text, n);
    n
}

/// Any other text an option carries (a colour, a creature type, a key of
/// phase's JSON): `Copy`, and compared as text.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Text(pub &'static str);

/// A text only known at run time, kept once. Takes a lock, as [`name`].
pub fn text(s: &str) -> Text {
    static ALL: OnceLock<Mutex<std::collections::HashSet<&'static str>>> = OnceLock::new();
    let mut all = ALL.get_or_init(Default::default).lock().expect("texts");
    if let Some(t) = all.get(s) {
        return Text(t);
    }
    let t: &'static str = Box::leak(s.to_string().into_boxed_str());
    all.insert(t);
    Text(t)
}

impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.0)
    }
}

impl Serialize for Text {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.0)
    }
}

impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Text, D::Error> {
        Ok(text(&String::deserialize(d)?))
    }
}

impl std::ops::Deref for Name {
    type Target = CardName;
    fn deref(&self) -> &CardName {
        self.0
    }
}

impl PartialEq for Name {
    fn eq(&self, other: &Name) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

impl Eq for Name {}

impl fmt::Debug for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.text)
    }
}

impl Serialize for Name {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.text)
    }
}

impl<'de> Deserialize<'de> for Name {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Name, D::Error> {
        Ok(name(&String::deserialize(d)?))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A name without vocabulary or features, for tests that need no format; one
    /// entry per text and thread.
    pub(crate) fn plain(text: &str) -> Name {
        thread_local!(static ALL: std::cell::RefCell<HashMap<String, Name>> = Default::default());
        ALL.with_borrow_mut(|all| {
            *all.entry(text.to_string()).or_insert_with(|| {
                let text = Box::leak(text.to_string().into_boxed_str());
                Name(Box::leak(Box::new(CardName { text, vocab: 0, feat: &[0; CARD_F], marks: [0; 4], basic: 0 })))
            })
        })
    }
}
