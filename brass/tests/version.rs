//! Forces a decision about RULES_VERSION whenever the rules files change.
#[test]
fn rules_hash_is_current() {
    let h = brass::rules_source_hash();
    assert_eq!(
        h, brass::RULES_HASH,
        "engine.rs / data.rs / state.rs changed. If any game can play differently, bump RULES_VERSION. \
         Then set RULES_HASH = {h:#x} in src/lib.rs."
    );
}
