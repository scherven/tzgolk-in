//! Every field of the engine's state, and whether a change of it is something an
//! option did (`Start::differs`, floor.md 8.8). The test below wants each field of the
//! engine's source in one of the lists.

use std::fmt::Debug;

use antikythera_core::state::{Designations, ExileCasts, GameObject, GameState, PlayerState};

/// Whether a field is another than before. Few of the engine's types can be compared;
/// their text can. It is seldom made: these lists are nearly always empty.
trait Field {
    fn changed(&self, now: &Self) -> bool;
}

fn text(x: &impl Debug, y: &impl Debug) -> bool {
    format!("{x:?}") != format!("{y:?}")
}

impl<T: Debug> Field for Vec<T> {
    fn changed(&self, now: &Self) -> bool {
        self.len() != now.len() || (!self.is_empty() && text(self, now))
    }
}

impl<T: Debug> Field for Option<T> {
    fn changed(&self, now: &Self) -> bool {
        self.is_some() != now.is_some() || (self.is_some() && text(self, now))
    }
}

macro_rules! plain {
    ($($t:ty),*) => { $(impl Field for $t { fn changed(&self, now: &Self) -> bool { self != now } })* };
}
plain!(bool, u8, u16, u32, usize, [u16; 4], Designations, antikythera_core::card::CardRef, antikythera_core::state::Chosen);

/// `counted`: any change is one. The others only for the test: `elsewhere` is read by
/// `Start` itself or by the function below, `book` is bookkeeping, costs, or gone by
/// the time a line ends.
macro_rules! fields {
    ($f:ident, $t:ty, $name:literal; counted $($c:ident)*; elsewhere $($e:ident)*; book $($b:ident)*;) => {
        fn $f(was: &$t, now: &$t) -> bool {
            $(was.$c.changed(&now.$c))||*
        }
        #[cfg(test)]
        mod $f {
            pub const NAME: &str = $name;
            pub const ALL: &[&str] = &[$(stringify!($c),)* $(stringify!($e),)* $(stringify!($b),)*];
        }
    };
}

fields! { of_state, GameState, "GameState";
    // Effects that last, promises, bans and leaves; what is on in the game as a whole.
    counted effects delayed_triggers rules player_rules player_grants cast_bans cast_caps name_rules hand_only_casts player_control
        attack_bans block_demands block_bans untargetable no_regen no_combat_damage untap_locks goads exerted pairs saddled encoded phased_out
        next_spell_less next_spell_free next_uncounterable turn_spell_changes top_grants grave_turn_grants outside_plays search_ban_ignored
        granted_flashback granted_flashback_free granted_graveyard_cast granted_graveyard_play granted_harmonize granted_embalm
        loyalty_any_time loyalty_twice loyalty_again exile_abilities linked_exiles temp_copies emblems epics paradigms trigger_again_links
        extra_turns extra_after_next extra_phases extra_steps no_powerup_extra no_powerup_turn unpreventable_extra unpreventable_turn
        pending_combat_attackers combat_attackers combat desig eot_mana_triggers remembered_exiles chosen_links prepared_spells melded merged
        turned_face_down restarts end_turn
        // A permanent that came and is gone again: "a creature died this turn" may be worth it.
        entered_this_turn;
    elsewhere turn_number step players objects battlefield replacements exile_casts restricted_pool result;
    book
        // The program's own.
        pool version cversion sba_dirty cache mana_cache tap_epoch casting_face spare_options lazy_combat most_objects tokens_cut logging log unforeseen shown rng flow mid
        next_serial dealt_cards next_timestamp batch_from batch_kind resolution_number doing_once token_pt
        // Whose turn it is to act, and what is on the stack: a line ends with nothing there.
        active_player starting_player starting_life priority consecutive_passes stack pending_triggers entering entering_chosen watch_chosen
        entering_is entering_if counting_entry held_lifelink held_damage lifelink_keep gaps
        held_enters held_keep failed_batches lookback this_way linking lasting effect_controller modular_putting restart restart_return
        // About spells and abilities on the stack, and how they were paid for. (`earlier_gaps` and
        // `granted_alt_uses` keep entries of what is gone until the next one comes: no outcome.)
        x_values spell_gains spell_counters spell_bloodthirst spell_colors spell_grants divisions splices ninjutsu harmonized conspire_taps hand_exile_picks
        phyrexian_life bargains paid_costs exile_cast_costs delve_exiled spent_mana convoked cost_moved_source spending spent_riders spent_uncounterable
        uncounterable_spells mana_aside grave_cast_spells granted_alt_uses cast_sources exile_on_resolve undone_cast top_hidden epic_made tapped_produced
        trigger_others reflexive_x reflexive_moved batch_kept stack_batches pending_granters granters pending_gaps earlier_gaps replacing_draw shield_batch aura_hosted
        top_counter_spells copy_counters copy_eot_pending coins_heads
        // What has happened, this turn or ever: phase's "this_turn", "this_game", "last_".
        // `repeats` counts every step, so it differs after every option; what it takes away in a very
        // long turn is back in the next, as with an ability for once each turn (`activated_once`).
        repeats loyalty_activated activated_once activated_ever grave_types_used limited_this_turn resolved_this_turn modes_chosen attackers_this_turn
        battle_attackers_this_turn attacked_last_turn blockers_this_turn dealt_damage_this_turn damaged_players_this_turn combat_damaged_players_this_turn
        counters_put_this_turn lore_put_this_turn dealt_damage_ever noncombat_last_turn lost_life_last_turn creature_entered_last_turn creatures_entered
        creatures_entered_last mains_begun damaged_by_this_turn damaged_by_player_this_turn combat_damaged_creature_this_turn
        damage_to_players_this_turn last_phased crewed turn_started_at last_turn_ended_at resolutions_this_turn mana_spent_this_turn
        mana_spent_before_cast died_this_turn sacrificed_this_turn prowl_damage mayhem_discarded cast_this_turn cast_this_game cast_as turn_log
        spells_last_turn attacked_this_turn drawn_before_draw_step craft_exiled object_events targeted_by_controller unattached_from
        combats_this_turn end_steps_this_turn upkeeps_this_turn declaring_attackers first_block_event cleanup_repeat extra_turn_now resume_player
        resume_step upkeep_phase lki merged_left merged_leaving prepared_ever shield_counters trigger_counters
        // About permanents that came, which show themselves.
        attached_at entered_x enter_notes entered_under stray_tokens
        // How many cards or permanents with some text there are, or effects of a kind: they come and go
        // with those.
        suspended_count graveyard_trigger_cards graveyard_static_cards exile_works_cards dredge_cards pick_cost_cards enters_choice_cards
        own_graveyard_replacers discard_top_cards off_battlefield_cards replacement_sources control_sources control_effects control_dirty
        legendary_count renamed token_copy_sources cant_sac_sources activated_sources life_cda_sources tap_static_sources cost_change_sources
        restricted_mana_sources mana_trigger_sources turn_static_sources state_trigger_sources mark_sources banding_sources attack_rule_sources
        face_down_count room_count top_play_sources top_static_sources zone_type_sources type_static_sources exile_static_sources
        library_static_sources foreign_activated_sources mana_from_watchers granted_once_sources saga_count player_static_sources
        granted_player_statics granted_state_triggers counter_play_sources grant_sources trigger_grant_sources eot_grants lasting_grants
        linked_durations combat_durations spent_watchers valiant_watchers object_first_watchers player_target_watchers counter_deniers trigger_sources;
}

fields! { of_player, PlayerState, "PlayerState";
    counted energy extra_land_plays max_hand_size no_max_hand_until skip_draw skip_combat skip_creature_untap skip_untap skip_turns skip_combat_this_turn
        skip_combats_next_turn skip_all_combats
        keep_red_turn lost;
    elsewhere life poison library hand graveyard exile mana_pool;
    book sideboard outside lands_played_this_turn turns_begun began_extra_turn flashback_in_graveyard adventures_in_exile exile_cast_cards first_spell
        drew_from_empty_library mulligans_taken
        // How much of the pool stays until the end of combat or of the turn.
        combat_mana turn_mana;
}

fields! { of_object, GameObject, "GameObject";
    // A Class's level and a transformed card are another `def`; `revealed`: somebody has seen it.
    counted def except chosen marks revealed sized;
    elsewhere kind owner controller zone tapped damage counters attached_to serial alt cast;
    book card deathtouch_damage controlled_since_turn_start timestamp targets ability;
}

fields! { of_exile, ExileCasts, "ExileCasts";
    counted pending playable;
    elsewhere;
    // What comes with a leave to cast, or was done with one.
    book transformed foretold_this_turn riders rider_spells effect_riders finality discovered;
}

pub(super) fn state(was: &GameState, now: &GameState) -> bool {
    let exile = match (&was.exile_casts, &now.exile_casts) {
        (Some(a), Some(b)) => of_exile(a, b),
        (None, Some(b)) => of_exile(&ExileCasts::default(), b),
        // It is never taken away.
        (Some(a), None) => of_exile(a, &ExileCasts::default()),
        (None, None) => false,
    };
    // Mana left over counts, mana spent is a cost.
    exile || now.restricted_pool.len() > was.restricted_pool.len() || of_state(was, now)
}

pub(super) fn player(was: &PlayerState, now: &PlayerState) -> bool {
    now.mana_pool.total() > was.mana_pool.total() || of_player(was, now)
}

/// Of a card that stayed where it is.
pub(super) fn object(was: &GameObject, now: &GameObject) -> bool {
    of_object(was, now)
}

#[cfg(test)]
mod tests {
    /// The engine's `state.rs`, from the checkout the workspace is built with.
    fn source() -> String {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
        let toml = std::fs::read_to_string(format!("{root}/Cargo.toml")).expect("the workspace");
        let line = toml.lines().find(|l| l.starts_with("antikythera-core =")).expect("the engine");
        let path = line.split('"').nth(1).expect("a path");
        std::fs::read_to_string(format!("{root}/{path}/src/state.rs")).expect("the engine's state")
    }

    fn fields_of(source: &str, name: &str) -> Vec<String> {
        let body = source.split_once(&format!("\npub struct {name} {{\n")).unwrap_or_else(|| panic!("no {name}")).1;
        let body = &body[..body.find("\n}\n").expect("its end")];
        let own = body.lines().filter_map(|l| l.strip_prefix("    ")).filter(|l| l.starts_with(|c: char| c.is_ascii_lowercase()));
        own.filter_map(|l| Some(l.split_once(": ")?.0.rsplit(' ').next()?.to_string())).collect()
    }

    #[test]
    fn every_field_is_in_one_list() {
        let source = source();
        for (name, listed) in [(super::of_state::NAME, super::of_state::ALL), (super::of_player::NAME, super::of_player::ALL), (super::of_object::NAME, super::of_object::ALL), (super::of_exile::NAME, super::of_exile::ALL)] {
            let there = fields_of(&source, name);
            assert!(there.len() > 5, "{name}: {there:?}");
            let missing: Vec<_> = there.iter().filter(|f| !listed.contains(&f.as_str())).collect();
            let gone: Vec<_> = listed.iter().filter(|f| !there.iter().any(|t| t == *f)).collect();
            let twice: Vec<_> = listed.iter().filter(|f| listed.iter().filter(|g| g == f).count() > 1).collect();
            assert!(missing.is_empty() && gone.is_empty() && twice.is_empty(), "{name}: not listed {missing:?}, gone {gone:?}, twice {twice:?}");
        }
    }
}
