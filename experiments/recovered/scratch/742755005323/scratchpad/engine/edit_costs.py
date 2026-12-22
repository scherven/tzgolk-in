"""Splits the auto-tap planner from its execution in casting_costs.rs and adds
the payment preview that reads its answer off the plan."""
import re, sys
P = '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/perf/crates/engine/src/game/casting_costs.rs'
s = open(P).read()

def once(old, new):
    global s
    assert s.count(old) == 1, (s.count(old), old[:120])
    s = s.replace(old, new)

# 1. The head of the inner function: everything up to the plan moves to a pure function.
head_start = s.index("#[allow(clippy::too_many_arguments)]\nfn auto_tap_mana_sources_inner(")
phase3 = s.index("    // Phase 3: activate each selected mana source.\n", head_start)
body = s[head_start:phase3]

sig_end = body.index(") {\n    use crate::types::mana::ManaCost;\n") + len(") {\n    use crate::types::mana::ManaCost;\n")
signature = body[:sig_end]
rest = body[sig_end:]

inv_start = rest.index("    #[cfg(test)]\n    let invocation")
inv_end = rest.index("    // An explicit nested policy wins.")
invocation = rest[inv_start:inv_end]
ctx_start = inv_end
ctx_end = rest.index("    let pool_residual = state\n")
context = rest[ctx_start:ctx_end]
planning = rest[ctx_end:]

old_tail = """    // The row policy is decided once for the whole payment and inherited by every
    // nested mana sub-cost payment, so sibling sub-costs are funded under the plan
    // that was verified for them together.
    let (
        AutoTapPlan {
            mut to_tap,
            used_sources,
            activation_order,
            ..
        },
        nested_row_policy,
    ) = residual_plans
        .into_inner()
"""
assert planning.count(old_tail) == 1
planning = planning.replace(old_tail, """    // The row policy is decided once for the whole payment and inherited by every
    // nested mana sub-cost payment, so sibling sub-costs are funded under the plan
    // that was verified for them together.
    let planned = residual_plans
        .into_inner()
""")
# early exits now say "nothing to tap"
assert planning.count("| ManaCost::SelfManaCostReduced { .. } => return,") == 1
planning = planning.replace("| ManaCost::SelfManaCostReduced { .. } => return,",
                            "| ManaCost::SelfManaCostReduced { .. } => return None,")
assert planning.count("ManaCost::Cost { shards, generic } if shards.is_empty() && *generic == 0 => return,") == 1
planning = planning.replace("ManaCost::Cost { shards, generic } if shards.is_empty() && *generic == 0 => return,",
                            "ManaCost::Cost { shards, generic } if shards.is_empty() && *generic == 0 => return None,")
old = """    let Some(requirements) = AutoTapRequirements::new(&residual, mana_spend_permission) else {
        return;
    };
    if requirements.needs.is_empty() && requirements.generic_units == 0 {
        return;
    }
"""
assert planning.count(old) == 1
planning = planning.replace(old, """    let requirements = AutoTapRequirements::new(&residual, mana_spend_permission)?;
    if requirements.needs.is_empty() && requirements.generic_units == 0 {
        return None;
    }
""")
assert planning.endswith("            plan\n        });\n\n"), repr(planning[-80:])
planning = planning[:-1] + "    Some(planned)\n}\n\n"
planning = planning.replace("            deprioritize_source,\n            excluded_sources,\n            excluded_penalty,\n        );\n        &snapshot_buf",
                            "            deprioritize_source,\n            excluded_sources,\n            excluded_penalty,\n        );\n        &snapshot_buf")

plan_fn = '''/// Phases 0-2 of [`auto_tap_mana_sources_inner`]: the mana sources an automatic
/// payment activates for the part of `cost` the pool doesn't cover, and the row
/// policy they were chosen under. `None` when nothing is left to pay for. Pure:
/// nothing is tapped here, so [`auto_tap_pool_from_plan`] can stop at the plan.
#[allow(clippy::too_many_arguments)]
fn plan_auto_tap_payment(
    state: &GameState,
    player: PlayerId,
    cost: &ManaCost,
    deprioritize_source: Option<ObjectId>,
    excluded_sources: &HashSet<ObjectId>,
    excluded_penalty: Option<mana_sources::ManaSourcePenalty>,
    effective_ctx: Option<&PaymentContext<'_>>,
    mana_spend_permission: Option<ManaSpendPolicy>,
    sub_cost_demand: Option<&crate::game::mana_payment::ColorDemand>,
    source_cache: Option<&AutoTapSourceCache>,
    row_policy: AutoTapRowPolicy,
) -> Option<(AutoTapPlan, AutoTapRowPolicy)> {
''' + invocation + planning

signature = signature.replace("    use crate::types::mana::ManaCost;\n", "")
new_ctx = context
old_meta = """    let spell_meta =
        deprioritize_source.and_then(|sid| super::casting::build_spell_meta(state, player, sid));
"""
assert new_ctx.count(old_meta) == 1
new_ctx = new_ctx.replace(old_meta, """    let spell_meta = match payment_context {
        Some(_) => None,
        None => deprioritize_source
            .and_then(|sid| super::casting::build_spell_meta(state, player, sid)),
    };
""")
execute_head = signature + new_ctx + '''    let Some((
        AutoTapPlan {
            mut to_tap,
            used_sources,
            activation_order,
            ..
        },
        nested_row_policy,
    )) = plan_auto_tap_payment(
        state,
        player,
        cost,
        deprioritize_source,
        excluded_sources,
        excluded_penalty,
        effective_ctx,
        mana_spend_permission,
        sub_cost_demand,
        source_cache,
        row_policy,
    )
    else {
        return;
    };

'''
s = s[:head_start] + plan_fn + execute_head + s[phase3:]
open(P, 'w').write(s)
print("ok")
