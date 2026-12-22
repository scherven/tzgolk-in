"""Activated abilities: a mana cost the payment plan can't cover needs no dry run."""
R = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/perf/crates/engine/src/"
def sub(path, old, new, n=1):
    s = open(R + path).read()
    assert s.count(old) == n, (path, s.count(old), old[:90])
    open(R + path, "w").write(s.replace(old, new))
cc = "game/casting_costs.rs"
sub(cc, '''/// The mana `player` would hold after an automatic payment of `cost` for
/// `source_id` tapped its sources, read off the plan without tapping them.
/// `None` when some planned activation could do more than add its mana: then
/// only making the payment on a copy of the state tells.
pub(super) fn auto_tap_pool_from_plan(
    state: &GameState,
    player: PlayerId,
    cost: &ManaCost,
    source_id: ObjectId,
    payment_context: Option<&PaymentContext<'_>>,
''', '''/// The mana `player` would hold after an automatic payment of `cost` for
/// `source_id` tapped its sources, read off the plan without tapping them.
/// `None` when some planned activation could do more than add its mana: then
/// only making the payment on a copy of the state tells.
#[allow(clippy::too_many_arguments)]
pub(super) fn auto_tap_pool_from_plan(
    state: &GameState,
    player: PlayerId,
    cost: &ManaCost,
    source_id: ObjectId,
    excluded_sources: &HashSet<ObjectId>,
    payment_context: Option<&PaymentContext<'_>>,
''')
sub(cc, '''        cost,
        Some(source_id),
        &HashSet::new(),
        None,
        payment_context,
        mana_spend_permission,
        None,
        Some(&preview.sources),
''', '''        cost,
        Some(source_id),
        excluded_sources,
        None,
        payment_context,
        mana_spend_permission,
        None,
        Some(&preview.sources),
''')
c = "game/casting.rs"
sub(c, '''        state,
        player,
        cost,
        source_id,
        Some(&spell_ctx),
        mana_spend_permission,
        &preview,
    )?;
''', '''        state,
        player,
        cost,
        source_id,
        &HashSet::new(),
        Some(&spell_ctx),
        mana_spend_permission,
        &preview,
    )?;
''')
sub(c, '''/// Whether every payment answered by [`auto_tap_verdict_from_plan`] is also
/// made on a copy of the state and the two answers compared
/// (`PHASE_PAYMENT_PLAN_AUDIT` in the environment).
fn payment_plan_audited() -> bool {
''', '''/// Whether every payment answered by [`auto_tap_verdict_from_plan`] or
/// [`activation_mana_leg_is_unpayable`] is also made on a copy of the state and
/// the two answers compared (`PHASE_PAYMENT_PLAN_AUDIT` in the environment).
pub(super) fn payment_plan_audited() -> bool {
''')
sub(c, '''/// CR 601.2g-h: whether automatic payment covers `cost`, answered by making the
/// payment on a copy of the state.
fn auto_tap_probe_by_paying(
''', '''/// CR 601.2g-h + CR 602.2b: whether automatic payment can't cover the mana that
/// `cost`, an activation cost, asks for first, answered from the plan like
/// [`auto_tap_verdict_from_plan`]. `false` also when that isn't sure.
pub(super) fn activation_mana_leg_is_unpayable(
    state: &GameState,
    player: PlayerId,
    source_id: ObjectId,
    cost: &AbilityCost,
    ability_index: Option<usize>,
    grant_payment: Option<&crate::types::ability::GrantedActivationPaymentSnapshot>,
    excluded_sources: &HashSet<ObjectId>,
) -> bool {
    let mana = match cost {
        AbilityCost::Mana { cost } => cost,
        AbilityCost::Composite { costs } => match costs.first() {
            Some(AbilityCost::Mana { cost }) => cost,
            _ => return false,
        },
        _ => return false,
    };
    let preview = casting_costs::payment_preview(state, player);
    let context =
        announced_activation_payment_context(state, source_id, ability_index, grant_payment);
    if context.is_suspend() {
        return false;
    }
    let payment_context = context.as_payment_context();
    let mana_spend_permission = player_mana_spend_permission_for_payment(
        state,
        player,
        Some(source_id),
        Some(&payment_context),
    );
    let Some(pool) = casting_costs::auto_tap_pool_from_plan(
        state,
        player,
        mana,
        source_id,
        excluded_sources,
        Some(&payment_context),
        mana_spend_permission,
        &preview,
    ) else {
        return false;
    };
    let permissions = super::static_abilities::build_cost_permission_context_for_payment(
        state,
        player,
        mana_spend_permission,
        Some(&payment_context),
    );
    !mana_payment::can_pay_for_spell(&pool, mana, Some(&payment_context), permissions)
}

/// CR 601.2g-h: whether automatic payment covers `cost`, answered by making the
/// payment on a copy of the state.
fn auto_tap_probe_by_paying(
''')
k = "game/costs.rs"
sub(k, '''            crate::game::perf_counters::record_state_clone_for_legality();
            let mut simulated = state.clone();
            // CR 601.2h: dry-run the authority on a throwaway clone. A `Failed`
            // outcome (insufficient mana, life, …) or an engine error (e.g. a
            // tapped source for a `{T}` cost) means the cost can't be paid.
            let offered_grant =
                super::casting::snapshot_indexed_grant_payment(state, source_id, *ability_index);
            let dry_run_scope = PaymentScope::Activation {
                ability_index: *ability_index,
                excluded_sources,
                grant_payment: grant_payment.or(offered_grant.as_deref()),
            };
''', '''            let offered_grant =
                super::casting::snapshot_indexed_grant_payment(state, source_id, *ability_index);
            let grant_payment = grant_payment.or(offered_grant.as_deref());
            // CR 601.2g-h: the dry run pays a leading mana leg first, on the
            // intact board, so it fails whenever the payment plan can't cover it.
            let mana_is_missing = super::casting::activation_mana_leg_is_unpayable(
                state,
                payer,
                source_id,
                cost,
                *ability_index,
                grant_payment,
                excluded_sources,
            );
            if mana_is_missing && !super::casting::payment_plan_audited() {
                return false;
            }
            crate::game::perf_counters::record_state_clone_for_legality();
            let mut simulated = state.clone();
            // CR 601.2h: dry-run the authority on a throwaway clone. A `Failed`
            // outcome (insufficient mana, life, …) or an engine error (e.g. a
            // tapped source for a `{T}` cost) means the cost can't be paid.
            let dry_run_scope = PaymentScope::Activation {
                ability_index: *ability_index,
                excluded_sources,
                grant_payment,
            };
''')
sub(k, '''                Ok(PaymentOutcome::Paid | PaymentOutcome::Paused { .. })
            );
            if !dry_run_ok {
''', '''                Ok(PaymentOutcome::Paid | PaymentOutcome::Paused { .. })
            );
            assert!(
                !(mana_is_missing && dry_run_ok),
                "PHASE_PAYMENT_PLAN_AUDIT: {source_id:?} paying {cost:?}"
            );
            if !dry_run_ok {
''')
print("ok")
