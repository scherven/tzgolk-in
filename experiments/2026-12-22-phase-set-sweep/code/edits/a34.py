exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
M='phase-parser/src/parser/oracle_effect/mod.rs'
T='engine/tests/integration/avatar_draft_cards.rs'
sub(M,'use crate::types::game_state_kinds::{NextSpellModifier, RetargetScope};','use crate::types::game_state_kinds::{DistributionUnit, NextSpellModifier, RetargetScope};')
sub(T,'''        let WaitingFor::EffectZoneChoice { player, cards, .. } =
            runner.state().waiting_for.clone()
        else {
            break;
        };
''','''        let (player, cards) = match runner.state().waiting_for.clone() {
            WaitingFor::EffectZoneChoice { player, cards, .. }
            | WaitingFor::ChooseFromZoneChoice { player, cards, .. } => (player, cards),
            _ => break,
        };
''')
