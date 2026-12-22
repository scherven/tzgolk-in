"""Adds the shared payment preview and the pool-from-plan shortcut to casting_costs.rs."""
P = '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/perf/crates/engine/src/game/casting_costs.rs'
s = open(P).read()

def once(old, new):
    global s
    assert s.count(old) == 1, (s.count(old), old[:120])
    s = s.replace(old, new)

# keep the "residual cost" comment beside the residual it explains
comment = """    // CR 601.2g: A player may spend mana from their mana pool to pay costs.
    // Plan against the *residual* cost (what the pool can't already cover) so
    // pre-floated mana isn't shadowed by redundant taps — e.g. Sol Ring + an
    // Island floated before casting a 3-mana spell must not tap three more
    // sources. Restriction-aware eligibility is delegated to
    // `reduce_cost_by_pool`, which mirrors the real payment path.
"""
once(comment, "")
i = s.index("fn plan_auto_tap_payment(")
j = s.index("    let pool_residual = state\n", i)
s = s[:j] + comment + s[j:]

new = '''/// CR 601.2g + CR 605.3b: what the automatic payments previewed from one
/// unchanged state share: the planner's sources for one player, and whether
/// tapping them can only add the mana they say they add.
pub(super) struct PaymentPreview {
    sources: AutoTapSourceCache,
    /// See [`taps_only_add_their_mana`].
    taps_only_add_their_mana: bool,
}

struct PaymentPreviewFrame {
    /// Compared, never read: the state [`with_payment_previews`] borrows for as
    /// long as the frame exists, so no other state can have this address.
    state: *const GameState,
    previews: Vec<(PlayerId, Rc<PaymentPreview>)>,
}

thread_local! {
    static PAYMENT_PREVIEW_FRAMES: std::cell::RefCell<Vec<PaymentPreviewFrame>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Shares one [`PaymentPreview`] per player across every payment previewed
/// from `state` while `f` runs. Listing a priority window's plays asks whether
/// each card in hand can be paid for, from one unchanged state.
pub(crate) fn with_payment_previews<R>(state: &GameState, f: impl FnOnce() -> R) -> R {
    struct Frame;
    impl Drop for Frame {
        fn drop(&mut self) {
            PAYMENT_PREVIEW_FRAMES.with_borrow_mut(|frames| {
                frames.pop();
            });
        }
    }
    PAYMENT_PREVIEW_FRAMES.with_borrow_mut(|frames| {
        frames.push(PaymentPreviewFrame {
            state,
            previews: Vec::new(),
        });
    });
    let _frame = Frame;
    f()
}

/// The preview shared by the payments `player` makes from `state`, or `None`
/// outside [`with_payment_previews`] and for any other state (a clone, a probe).
pub(super) fn payment_preview(state: &GameState, player: PlayerId) -> Option<Rc<PaymentPreview>> {
    let find = |frame: &PaymentPreviewFrame| {
        frame
            .previews
            .iter()
            .find(|(owner, _)| *owner == player)
            .map(|(_, preview)| Rc::clone(preview))
    };
    let known = PAYMENT_PREVIEW_FRAMES.with_borrow(|frames| {
        frames
            .iter()
            .rfind(|frame| std::ptr::eq(frame.state, state))
            .map(find)
    })?;
    if known.is_some() {
        return known;
    }
    // Built with the frames released: the sweep can ask about payments itself.
    let preview = Rc::new(PaymentPreview {
        sources: build_auto_tap_source_cache(state, player),
        taps_only_add_their_mana: taps_only_add_their_mana(state),
    });
    PAYMENT_PREVIEW_FRAMES.with_borrow_mut(|frames| {
        if let Some(frame) = frames
            .iter_mut()
            .rfind(|frame| std::ptr::eq(frame.state, state))
        {
            frame.previews.push((player, Rc::clone(&preview)));
        }
    });
    Some(preview)
}

/// CR 605.1b + CR 605.3b + CR 614.1a: whether nothing in the game can change
/// what tapping a permanent for mana does: no replacement watches mana being
/// produced, no triggered or delayed triggered ability watches it, no static
/// ability forbids an activation or a tap, no payment is under way, and the
/// characteristics read here are settled. Then a source whose own ability only
/// adds mana ([`row_only_adds_its_mana`]) adds exactly its planned mana.
fn taps_only_add_their_mana(state: &GameState) -> bool {
    let watches_mana = |trigger: &crate::types::ability::TriggerDefinition| {
        crate::types::triggers::trigger_mode_observes_mana_event(&trigger.mode)
    };
    let delayed_watches_mana = |condition: &DelayedTriggerCondition| match condition {
        DelayedTriggerCondition::WheneverEvent { trigger, .. } => watches_mana(trigger),
        DelayedTriggerCondition::WhenNextEvent {
            trigger,
            or_trigger,
            ..
        } => watches_mana(trigger) || or_trigger.as_deref().is_some_and(watches_mana),
        DelayedTriggerCondition::AtNextPhase { .. }
        | DelayedTriggerCondition::AtNextPhaseForPlayer { .. }
        | DelayedTriggerCondition::AtBeginningOfAddedPhase { .. }
        | DelayedTriggerCondition::AtBeginningOfGrantedTurn { .. }
        | DelayedTriggerCondition::WhenLeavesPlay { .. }
        | DelayedTriggerCondition::WhenDies { .. }
        | DelayedTriggerCondition::WhenLeavesPlayFiltered { .. }
        | DelayedTriggerCondition::WhenEntersBattlefield { .. }
        | DelayedTriggerCondition::WhenDiesOrExiled { .. } => false,
    };
    !super::layers::needs_read_settlement(state)
        && ![
            StaticModeKind::CantBeActivated,
            StaticModeKind::CantActivateDuring,
            StaticModeKind::CantTap,
        ]
        .into_iter()
        .any(|kind| static_kind_present(state, kind))
        && !super::casting::mana_ability_cost_payment_is_paused(state)
        && state.pending_taps_for_mana_overrides.is_empty()
        && state.active_auto_tap_row_policy.is_none()
        && !state
            .delayed_triggers
            .iter()
            .any(|delayed| delayed_watches_mana(&delayed.condition))
        && !super::replacement::produced_mana_may_be_replaced(state)
        && !state.objects.values().any(|object| {
            object
                .trigger_definitions
                .iter_all()
                .any(|entry| watches_mana(entry.definition()))
        })
}

/// Whether activating `option` can do nothing but tap its source and add the
/// row's mana, given [`taps_only_add_their_mana`]: a land's intrinsic mana
/// ability (CR 305.6), or an unrestricted `{T}` ability whose whole effect is a
/// fixed production for its controller.
fn row_only_adds_its_mana(state: &GameState, option: &ManaSourceOption) -> bool {
    if option.penalty != mana_sources::ManaSourcePenalty::None
        || !option.restrictions.is_empty()
        || !option.taps_for_mana_overrides.is_empty()
    {
        return false;
    }
    if option.ability_index.is_none() {
        return option.atomic_combination.is_none();
    }
    let Some(ability) = source_mana_ability(state, option) else {
        return false;
    };
    matches!(ability.cost, Some(AbilityCost::Tap))
        && ability.activation_restrictions.is_empty()
        && ability.player_scope.is_none()
        && matches!(
            &*ability.effect,
            Effect::Mana { restrictions, grants, expiry: None, .. }
                if restrictions.is_empty() && grants.is_empty()
        )
        && match standalone_mana_production(ability) {
            Some(
                ManaProduction::Fixed { .. }
                | ManaProduction::Mixed { .. }
                | ManaProduction::Colorless {
                    count: QuantityExpr::Fixed { .. },
                },
            ) => true,
            Some(ManaProduction::AnyOneColor {
                count: QuantityExpr::Fixed { value: 1 },
                ..
            }) => option.atomic_combination.is_none(),
            _ => false,
        }
}

/// The mana `player` would hold after an automatic payment of `cost` for
/// `source_id` tapped its sources, read off the plan without tapping them.
/// `None` when some planned activation could do more than add its mana: then
/// only making the payment on a copy of the state tells.
pub(super) fn auto_tap_pool_from_plan(
    state: &GameState,
    player: PlayerId,
    cost: &ManaCost,
    source_id: ObjectId,
    payment_context: Option<&PaymentContext<'_>>,
    mana_spend_permission: Option<ManaSpendPolicy>,
    preview: &PaymentPreview,
) -> Option<ManaPool> {
    if !preview.taps_only_add_their_mana {
        return None;
    }
    let mut pool = state
        .players
        .iter()
        .find(|candidate| candidate.id == player)?
        .mana_pool
        .clone();
    // `None` here means the pool already covers the cost.
    let to_tap = plan_auto_tap_payment(
        state,
        player,
        cost,
        Some(source_id),
        &HashSet::new(),
        None,
        payment_context,
        mana_spend_permission,
        None,
        Some(&preview.sources),
        AutoTapRowPolicy::Choose,
    )
    .map_or_else(Vec::new, |(plan, _)| plan.to_tap);
    // CR 118.3a: number the units as `GameState::add_mana_to_pool` would.
    let mut next_pip = state.next_pip_id.max(1);
    for option in &to_tap {
        if !row_only_adds_its_mana(state, option) {
            return None;
        }
        let snow = mana_sources::source_is_snow(state, option.object_id);
        let types = option
            .atomic_combination
            .as_deref()
            .unwrap_or(std::slice::from_ref(&option.mana_type));
        for &mana_type in types {
            let mut unit = ManaUnit::new(mana_type, option.object_id, snow, Vec::new());
            unit.source_could_produce_two_or_more_colors =
                option.source_could_produce_two_or_more_colors;
            unit.pip_id = ManaPipId(next_pip);
            next_pip += 1;
            pool.add(unit);
        }
    }
    Some(pool)
}

'''
anchor = "#[cfg(test)]\n#[derive(Default)]\nstruct PhaseOneResidualPlanWork {"
once(anchor, new + anchor)
once("""use std::collections::{HashMap, HashSet};
use std::ops::ControlFlow;
""", """use std::collections::{HashMap, HashSet};
use std::ops::ControlFlow;
use std::rc::Rc;
""")
once("""    BeholdCostAction, CastTimingPermission, Comparator, CostMoveOutcome, CostObjectCount,
    CostPaidObjectRecord, CostPaidObjectSnapshot, CounterCostSelection, Duration, Effect,
    KickerVariant, ManaProduction,""", """    BeholdCostAction, CastTimingPermission, Comparator, CostMoveOutcome, CostObjectCount,
    CostPaidObjectRecord, CostPaidObjectSnapshot, CounterCostSelection, DelayedTriggerCondition,
    Duration, Effect, KickerVariant, ManaProduction,""")
once("""use crate::types::mana::{
    CostPermissionContext, ManaCost, ManaCostShard, ManaPool, ManaSpendPolicy, ManaSupertype,
    ManaType, ManaUnit, PaymentContext,
};
""", """use crate::types::mana::{
    CostPermissionContext, ManaCost, ManaCostShard, ManaPipId, ManaPool, ManaSpendPolicy,
    ManaSupertype, ManaType, ManaUnit, PaymentContext,
};
""")
open(P, 'w').write(s)
print('ok')
