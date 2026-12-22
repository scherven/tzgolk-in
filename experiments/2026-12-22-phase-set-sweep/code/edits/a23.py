exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
M='phase-parser/src/parser/oracle_effect/mod.rs'
s=rd(M)
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a)
    s=s.replace(a,b)
r('''        let (text_no_temporal, delayed_condition) = strip_temporal_suffix(&text);
        // CR 608.2c + CR 109.4: table-first precedence -- rebind via the
        // shared helper (see its doc); table default preserved otherwise.
        let delayed_condition =
            rebind_temporal_to_chosen_player(delayed_condition, builder.clauses());
        // CR 608.2c: "that turn" only''','''        // CR 603.7a: in "When it dies this turn, return that card … at the beginning of
        // the next end step" (Dr. Leonard "Bones" McCoy) the suffix delays the watcher's
        // own instruction, so it stays in the body that the watcher parses.
        let suffix_belongs_to_watcher =
            parse_delayed_this_turn_head(TextPair::new(&text, &text.to_lowercase())).is_some();
        let (text_no_temporal, delayed_condition) = if suffix_belongs_to_watcher {
            (text.as_str(), None)
        } else {
            strip_temporal_suffix(&text)
        };
        // CR 608.2c + CR 109.4: table-first precedence -- rebind via the
        // shared helper (see its doc); table default preserved otherwise.
        let delayed_condition =
            rebind_temporal_to_chosen_player(delayed_condition, builder.clauses());
        // CR 608.2c: "that turn" only''')
r('''    // declines on zero/several/unnumbered slots, an Indeterminate registry or a
    // modal body; the subject then keeps its base reading.
    let subject = resolve_pronoun_declared_slot_anaphor(condition_text, ctx)
        .map(|_| TargetFilter::ParentTarget)
''','''    // declines on zero/several/unnumbered slots, an Indeterminate registry or a
    // modal body; the subject then keeps its base reading. A mode's slots carry no
    // ability-wide number, but the subject needs only that the mode has one target.
    let subject = resolve_pronoun_declared_slot_anaphor(condition_text, ctx)
        .map(|_| TargetFilter::ParentTarget)
        .or_else(|| {
            pronoun_names_the_modes_only_target(condition_text, ctx)
                .then_some(TargetFilter::ParentTarget)
        })
''')
r('''/// CR 115.1: does this clause announce a target of its OWN — an instance of the
/// word''','''/// CR 608.2c + CR 700.2: whether a bare "it" at the start of `phrase_lower` is in a
/// mode that declares exactly one target ("Choose up to one other target creature. When
/// it dies this turn, …" — Dr. Leonard "Bones" McCoy). Unlike
/// [`resolve_pronoun_declared_slot_anaphor`] this names no slot number.
fn pronoun_names_the_modes_only_target(phrase_lower: &str, ctx: &ParseContext) -> bool {
    ctx.body_scope == crate::parser::oracle_ir::context::BodyScope::ModalMode
        && crate::parser::oracle_target::parse_word_bounded(phrase_lower, "it").is_ok()
        && matches!(
            &ctx.chain_declared_slots,
            DeclaredSlotRegistry::Known(entries)
                if entries.len() == 1
                    && !crate::types::ability::filter_reads_declared_slot(&entries[0].filter)
        )
}

/// CR 115.1: does this clause announce a target of its OWN — an instance of the
/// word''')
wr(M,s)
