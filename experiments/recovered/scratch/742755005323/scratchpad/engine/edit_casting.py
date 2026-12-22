"""casting.rs: read the auto-tap answer off the plan, look for targets only for
affordable spells, skip the state copy when nothing needs settling, and list
mana selections only for castable spells."""
R = '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/perf/crates/engine/src/'
P = R + 'game/casting.rs'
s = open(P).read()

def once(old, new):
    global s
    assert s.count(old) == 1, (s.count(old), old[:160])
    s = s.replace(old, new)

# (a) the payment preview
once("""    crate::game::perf_counters::record_auto_payment_borrowed_wrapper();
    let mut simulated = state.clone();
    let probe_matches =
""", """    crate::game::perf_counters::record_auto_payment_borrowed_wrapper();
    if probe.is_none() {
        if let Some(payable) = auto_tap_verdict_from_plan(state, player, source_id, cost) {
            if payment_plan_audited() {
                let paid = auto_tap_probe_by_paying(state, player, source_id, cost, None, paused);
                assert_eq!(
                    payable, paid,
                    "PHASE_PAYMENT_PLAN_AUDIT: {source_id:?} paying {cost:?}"
                );
            }
            return payable;
        }
    }
    auto_tap_probe_by_paying(state, player, source_id, cost, probe, paused)
}

/// Whether every payment answered by [`auto_tap_verdict_from_plan`] is also
/// made on a copy of the state and the two answers compared
/// (`PHASE_PAYMENT_PLAN_AUDIT` in the environment).
fn payment_plan_audited() -> bool {
    static AUDITED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AUDITED.get_or_init(|| std::env::var_os("PHASE_PAYMENT_PLAN_AUDIT").is_some())
}

/// CR 601.2g-h: [`auto_tap_probe_by_paying`]'s answer without the payment, for
/// a payment whose planned taps only add their mana
/// ([`casting_costs::auto_tap_pool_from_plan`]). `None` when that isn't sure,
/// or when a payer that spends more than mana (convoke, improvise, delve,
/// waterbend) could still cover the cost.
fn auto_tap_verdict_from_plan(
    state: &GameState,
    player: PlayerId,
    source_id: ObjectId,
    cost: &ManaCost,
) -> Option<bool> {
    let preview = casting_costs::payment_preview(state, player)?;
    let spell_meta = build_spell_meta(state, player, source_id)?;
    let spell_ctx = PaymentContext::Spell(&spell_meta);
    let mana_spend_permission =
        player_mana_spend_permission_for_payment(state, player, Some(source_id), Some(&spell_ctx));
    let pool = casting_costs::auto_tap_pool_from_plan(
        state,
        player,
        cost,
        source_id,
        Some(&spell_ctx),
        mana_spend_permission,
        &preview,
    )?;
    let permissions = super::static_abilities::build_cost_permission_context_for_payment(
        state,
        player,
        mana_spend_permission,
        Some(&spell_ctx),
    );
    if mana_payment::can_pay_for_spell(&pool, cost, Some(&spell_ctx), permissions) {
        return Some(true);
    }
    // CR 702.51a + CR 702.66a + CR 702.126a + CR 701.67a: the kinds
    // `spell_tap_payment_mode` reads, from the same effective keywords.
    let pays_with_more_than_mana = spell_meta.keyword_kinds.iter().any(|kind| {
        matches!(
            kind,
            KeywordKind::Convoke
                | KeywordKind::Waterbend
                | KeywordKind::Improvise
                | KeywordKind::Delve
        )
    });
    (!pays_with_more_than_mana).then_some(false)
}

/// CR 601.2g-h: whether automatic payment covers `cost`, answered by making the
/// payment on a copy of the state.
fn auto_tap_probe_by_paying(
    state: &GameState,
    player: PlayerId,
    source_id: ObjectId,
    cost: &crate::types::mana::ManaCost,
    probe: Option<&PriorityCastProbe>,
    paused: PausedManaPayment,
) -> bool {
    let mut simulated = state.clone();
    let probe_matches =
""")

# (b) targets only for a spell that can be paid for
once("""    let targets_ok = spell_has_legal_targets_with_probe(state, obj.id, player, probe);
    let mana_payable = can_feasibly_pay_harmonize_mana_cost_with_probe(
""", """    // Both answers are pure reads, and most cards in hand can't be paid for, so
    // the targets are only looked for once the rest of the cast is possible.
    let targets_ok = std::cell::LazyCell::new(|| {
        spell_has_legal_targets_with_probe(state, obj.id, player, probe)
    });
    let mana_payable = can_feasibly_pay_harmonize_mana_cost_with_probe(
""")
once("""    let creature_face_ok = targets_ok && mana_payable;
""", """    let creature_face_ok = mana_payable && *targets_ok;
""")
once("""    if targets_ok
        && matches!(
            prepared.casting_variant,
            CastingVariant::GraveyardPermission { .. }
        )
        && graveyard_permission_option_folds_rider(state, player, obj.id)
        && graveyard_alternative_cost_castable(state, player, obj)
    {
        return true;
    }
""", """    if matches!(
        prepared.casting_variant,
        CastingVariant::GraveyardPermission { .. }
    ) && *targets_ok
        && graveyard_permission_option_folds_rider(state, player, obj.id)
        && graveyard_alternative_cost_castable(state, player, obj)
    {
        return true;
    }
""")
once("""    if targets_ok && granted_alternative_cost(state, player, prepared).is_some() {
        return true;
    }
""", """    if granted_alternative_cost(state, player, prepared).is_some() && *targets_ok {
        return true;
    }
""")

# (c) no copy of a settled state
once("""/// it was taken for `player` on this `state`; otherwise flushes layers on a
/// clone.
fn with_flushed_cast_state<T>(""", """/// it was taken for `player` on this `state`, or `state` itself when nothing in
/// it waits to be settled; otherwise flushes layers on a clone.
fn with_flushed_cast_state<T>(""")
once("""    let mut simulated = state.clone();
    super::layers::flush_layers(&mut simulated);
    read(&simulated)
}
""", """    if !super::layers::needs_read_settlement(state) {
        return read(state);
    }
    let mut simulated = state.clone();
    super::layers::flush_layers(&mut simulated);
    read(&simulated)
}
""")

# (d) mana selections only for a castable spell
once("""pub(crate) fn castable_spell_payment_mode_with_probe(
    state: &GameState,
    player: PlayerId,
    source_id: ObjectId,
    mana_source_selections: &[ManaSourceSelection],
    probe: Option<&PriorityCastProbe>,
) -> Option<CastPaymentMode> {
""", """///
/// `mana_source_selections` (the caller's [`activatable_mana_source_selections`])
/// is asked for only when the spell can be cast.
///
/// [`activatable_mana_source_selections`]: super::mana_sources::activatable_mana_source_selections
pub(crate) fn castable_spell_payment_mode_with_probe<'a>(
    state: &GameState,
    player: PlayerId,
    source_id: ObjectId,
    mana_source_selections: impl FnOnce() -> &'a [ManaSourceSelection],
    probe: Option<&PriorityCastProbe>,
) -> Option<CastPaymentMode> {
""")
once("""    let payment_state = verdict.payment_state.as_ref().unwrap_or(state);
    Some(payment_mode_for_prepared_spell_cost(
        payment_state,
        player,
        source_id,
        cost,
        mana_source_selections,
    ))
""", """    let payment_state = verdict.payment_state.as_ref().unwrap_or(state);
    Some(payment_mode_for_prepared_spell_cost(
        payment_state,
        player,
        source_id,
        cost,
        mana_source_selections(),
    ))
""")
open(P, 'w').write(s)

C = R + 'ai_support/candidates.rs'
c = open(C).read()
old = """            let selections = mana_source_selections
                .get_or_init(|| mana_sources::activatable_mana_source_selections(state, player));
            if let Some(payment_mode) = casting::castable_spell_payment_mode_with_probe("""
assert c.count(old) == 1
print(c[c.index(old)-900:c.index(old)+700])
