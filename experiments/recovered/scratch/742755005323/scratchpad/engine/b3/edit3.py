"""Batch 3, part 3: applying an action for a host that shows the state to nobody."""
R = "/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/perf/crates/engine/src/"

def sub(path, old, new, n=1):
    s = open(R + path).read()
    assert s.count(old) == n, (path, s.count(old), old[:90])
    open(R + path, "w").write(s.replace(old, new))

sub("game/off_zone_characteristics.rs", "/// contribution list `effective_off_zone_keyword_contributions` seeds from", "/// contribution list `off_zone_keyword_answer` seeds from")
sub("game/replacement.rs", "`off_zone_characteristics::effective_off_zone_keyword_contributions`", "`off_zone_characteristics::effective_off_zone_keywords`")

d = "game/derived.rs"
sub(d, '''/// - `Player::can_look_at_top_of_library`
pub fn derive_display_state(state: &mut GameState) {
    let dirty = &state.public_state_dirty;
''', '''/// - `Player::can_look_at_top_of_library`
pub fn derive_display_state(state: &mut GameState) {
    derive_card_and_identity_display(state);
    derive_seat_view_inputs(state);
}

/// The part of [`derive_display_state`] that only a screen reads: the per-card read-outs and the
/// commander color identities.
fn derive_card_and_identity_display(state: &mut GameState) {
    let dirty = &state.public_state_dirty;
''')
sub(d, '''            state.players[i].commander_color_identity = identity;
        }
    }

    // Compute per-player derived fields
    if dirty.all_players_dirty || dirty.battlefield_display_dirty {
''', '''            state.players[i].commander_color_identity = identity;
        }
    }
}

/// The part of [`derive_display_state`] that a seat's filtered view and the casting flow read
/// back, so a host that shows the state to nobody still needs it: who may look at a library's top
/// card, whether a cast is pending, and the cards that "play with ... revealed" statics reveal.
pub(crate) fn derive_seat_view_inputs(state: &mut GameState) {
    let dirty = &state.public_state_dirty;

    // Compute per-player derived fields
    if dirty.all_players_dirty || dirty.battlefield_display_dirty {
''')
sub(d, "/// - `Player::can_look_at_top_of_library`\npub fn derive_display_state", "/// - `Player::can_look_at_top_of_library`\npub fn derive_display_state")

ps = "game/public_state.rs"
sub(ps, '''/// Finalize outward-facing game state before it leaves the engine boundary.
pub fn finalize_public_state(state: &mut GameState) {
''', '''/// [`finalize_display_state`] for a host that shows the state to nobody: only what a seat's
/// filtered view and the casting flow read back is brought up to date.
pub(crate) fn finalize_undisplayed_state(state: &mut GameState) {
    super::derived::derive_seat_view_inputs(state);
    clear_public_state_dirty(state);
}

/// Finalize outward-facing game state before it leaves the engine boundary.
pub fn finalize_public_state(state: &mut GameState) {
''')

e = "game/engine.rs"
sub(e, '''pub enum PublicFinalizeMode {
    Immediate,
    DeferredDisplay,
    RulesOnly,
}
''', '''pub enum PublicFinalizeMode {
    Immediate,
    DeferredDisplay,
    RulesOnly,
    /// For a host that plays on with the state but shows it to nobody (self-play, search): the
    /// game goes on exactly as under `Immediate`, without the per-card display fields, the log
    /// entries and the cosmetic power/toughness events.
    Undisplayed,
}

/// The state half of finishing a boundary for display, by `mode`.
fn finalize_display_by_mode(state: &mut GameState, mode: PublicFinalizeMode) {
    match mode {
        PublicFinalizeMode::Immediate => finalize_display_state(state),
        PublicFinalizeMode::Undisplayed => {
            super::public_state::finalize_undisplayed_state(state);
        }
        PublicFinalizeMode::DeferredDisplay | PublicFinalizeMode::RulesOnly => {}
    }
}
''')
sub(e, '''    if matches!(mode, PublicFinalizeMode::Immediate) {
        finalize_display_state(state);
    }
''', '''    finalize_display_by_mode(state, mode);
''', 2)
sub(e, '''    mode: PublicFinalizeMode,
) {
    result.log_entries = super::log::resolve_log_entries(&result.events, before, after);
    if mode != PublicFinalizeMode::RulesOnly {
''', '''    mode: PublicFinalizeMode,
) {
    if mode == PublicFinalizeMode::Undisplayed {
        return;
    }
    result.log_entries = super::log::resolve_log_entries(&result.events, before, after);
    if mode != PublicFinalizeMode::RulesOnly {
''')
# apply_interaction_with_rejection by mode
sub(e, '''pub fn apply_interaction_with_rejection(
    state: &mut GameState,
    authenticated_actor: PlayerId,
    semantic_owner: PlayerId,
    action: GameAction,
) -> Result<ActionResult, ActionRejection> {
    let related_object_ids = action.related_object_ids();
    apply_interaction(state, authenticated_actor, semantic_owner, action).map_err(|error| {
        super::visibility::filter_action_rejection_for_viewer(
            state,
            authenticated_actor,
            &action_rejection_for_engine_error(&error, related_object_ids),
        )
    })
}
''', '''pub fn apply_interaction_with_rejection(
    state: &mut GameState,
    authenticated_actor: PlayerId,
    semantic_owner: PlayerId,
    action: GameAction,
) -> Result<ActionResult, ActionRejection> {
    apply_interaction_with_rejection_by_mode(
        state,
        authenticated_actor,
        semantic_owner,
        action,
        PublicFinalizeMode::Immediate,
    )
}

/// [`apply_interaction_with_rejection`] with the display work the host asks for.
pub(crate) fn apply_interaction_with_rejection_by_mode(
    state: &mut GameState,
    authenticated_actor: PlayerId,
    semantic_owner: PlayerId,
    action: GameAction,
    mode: PublicFinalizeMode,
) -> Result<ActionResult, ActionRejection> {
    let related_object_ids = action.related_object_ids();
    apply_action_boundary_for_semantic_owner(
        state,
        authenticated_actor,
        semantic_owner,
        action,
        mode,
    )
    .map_err(|error| {
        super::visibility::filter_action_rejection_for_viewer(
            state,
            authenticated_actor,
            &action_rejection_for_engine_error(&error, related_object_ids),
        )
    })
}
''')
sub(e, '''pub fn apply_verified_ai_priority_pass(
    state: &mut GameState,
    authenticated_actor: PlayerId,
    contract: &crate::ai_support::AiDecisionContract,
    action: GameAction,
) -> Result<ActionResult, EngineError> {
    if action != GameAction::PassPriority
''', '''pub fn apply_verified_ai_priority_pass(
    state: &mut GameState,
    authenticated_actor: PlayerId,
    contract: &crate::ai_support::AiDecisionContract,
    action: GameAction,
) -> Result<ActionResult, EngineError> {
    apply_verified_ai_priority_pass_by_mode(
        state,
        authenticated_actor,
        contract,
        action,
        PublicFinalizeMode::Immediate,
    )
}

fn apply_verified_ai_priority_pass_by_mode(
    state: &mut GameState,
    authenticated_actor: PlayerId,
    contract: &crate::ai_support::AiDecisionContract,
    action: GameAction,
    mode: PublicFinalizeMode,
) -> Result<ActionResult, EngineError> {
    if action != GameAction::PassPriority
''')
sub(e, '''        return match apply_interaction(state, authenticated_actor, contract.semantic_owner, action)
        {
            Ok(result) => Ok(result),
''', '''        return match apply_action_boundary_for_semantic_owner(
            state,
            authenticated_actor,
            contract.semantic_owner,
            action,
            mode,
        ) {
            Ok(result) => Ok(result),
''')
sub(e, '''    match apply_interaction(state, authenticated_actor, contract.semantic_owner, action) {
        Ok(result) => Ok(result),
        Err(error) => {
            if inserted_verified_owner {
''', '''    match apply_action_boundary_for_semantic_owner(
        state,
        authenticated_actor,
        contract.semantic_owner,
        action,
        mode,
    ) {
        Ok(result) => Ok(result),
        Err(error) => {
            if inserted_verified_owner {
''')
sub(e, '''pub fn apply_verified_ai_priority_pass_with_rejection(
    state: &mut GameState,
    authenticated_actor: PlayerId,
    contract: &crate::ai_support::AiDecisionContract,
    action: GameAction,
) -> Result<ActionResult, ActionRejection> {
    let related_object_ids = action.related_object_ids();
    apply_verified_ai_priority_pass(state, authenticated_actor, contract, action).map_err(|error| {
        super::visibility::filter_action_rejection_for_viewer(
            state,
            authenticated_actor,
            &action_rejection_for_engine_error(&error, related_object_ids),
        )
    })
}
''', '''pub fn apply_verified_ai_priority_pass_with_rejection(
    state: &mut GameState,
    authenticated_actor: PlayerId,
    contract: &crate::ai_support::AiDecisionContract,
    action: GameAction,
) -> Result<ActionResult, ActionRejection> {
    apply_verified_ai_priority_pass_with_rejection_by_mode(
        state,
        authenticated_actor,
        contract,
        action,
        PublicFinalizeMode::Immediate,
    )
}

/// [`apply_verified_ai_priority_pass_with_rejection`] with the display work the host asks for.
pub(crate) fn apply_verified_ai_priority_pass_with_rejection_by_mode(
    state: &mut GameState,
    authenticated_actor: PlayerId,
    contract: &crate::ai_support::AiDecisionContract,
    action: GameAction,
    mode: PublicFinalizeMode,
) -> Result<ActionResult, ActionRejection> {
    let related_object_ids = action.related_object_ids();
    apply_verified_ai_priority_pass_by_mode(state, authenticated_actor, contract, action, mode)
        .map_err(|error| {
            super::visibility::filter_action_rejection_for_viewer(
                state,
                authenticated_actor,
                &action_rejection_for_engine_error(&error, related_object_ids),
            )
        })
}
''')

c = "ai_support/context.rs"
sub(c, '''    action: GameAction,
    submitted_at_ms: u64,
) -> AiProposalApplication {
    let verified_stack_pass =
''', '''    action: GameAction,
    submitted_at_ms: u64,
) -> AiProposalApplication {
    apply_ai_action_proposal_by_mode(
        state,
        contract,
        actor,
        action,
        submitted_at_ms,
        PublicFinalizeMode::Immediate,
    )
}

/// [`apply_ai_action_proposal`] for a host that plays on with `state` but shows it to nobody, such
/// as self-play or a search. The game goes on exactly the same. Left out is what is worked out for
/// a screen only: the cards' display fields (`derive_display_state`), the log entries of the
/// result and its cosmetic power/toughness events.
pub fn apply_ai_action_proposal_undisplayed(
    state: &mut GameState,
    contract: &AiDecisionContract,
    actor: PlayerId,
    action: GameAction,
    submitted_at_ms: u64,
) -> AiProposalApplication {
    apply_ai_action_proposal_by_mode(
        state,
        contract,
        actor,
        action,
        submitted_at_ms,
        PublicFinalizeMode::Undisplayed,
    )
}

fn apply_ai_action_proposal_by_mode(
    state: &mut GameState,
    contract: &AiDecisionContract,
    actor: PlayerId,
    action: GameAction,
    submitted_at_ms: u64,
    mode: PublicFinalizeMode,
) -> AiProposalApplication {
    let verified_stack_pass =
''')
sub(c, '''        crate::game::engine::apply_verified_ai_priority_pass_with_rejection(
            state, actor, contract, action,
        )
''', '''        crate::game::engine::apply_verified_ai_priority_pass_with_rejection_by_mode(
            state, actor, contract, action, mode,
        )
''')
sub(c, '''        crate::game::engine::apply_interaction_with_rejection(
            state,
            actor,
            contract.semantic_owner,
            action,
        )
''', '''        crate::game::engine::apply_interaction_with_rejection_by_mode(
            state,
            actor,
            contract.semantic_owner,
            action,
            mode,
        )
''')
print("ok")
