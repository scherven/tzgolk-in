//! Which question the seat is asked, by phase's name for it.
//!
//! The dense observation holds a one-hot of a hash of the name of phase's
//! `WaitingFor` variant (`obs[16 + fnv(name) % 32]`, inputs.md 3.2), and the
//! floor treats questions by kind. So every question of Antikythera is given
//! the name phase has for it. The names are phase's exactly; adding one here
//! gives it its byte.

use mtg_ai::play::fnv;
use serde::{Deserialize, Serialize};

macro_rules! waiting {
    ($($name:ident),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum Waiting { $($name),* }

        impl Waiting {
            pub const ALL: &'static [Waiting] = &[$(Waiting::$name),*];

            /// phase's name of the variant.
            pub const fn name(self) -> &'static str {
                match self { $(Waiting::$name => stringify!($name)),* }
            }

            /// Its place in the one-hot at `obs[16..48]`.
            pub const fn byte(self) -> usize {
                const PLACES: &[u8] = &[$((fnv(stringify!($name)) % 32) as u8),*];
                PLACES[self as usize] as usize
            }
        }
    };
}

// Every variant of phase's enum (phase-engine 0.149), in its order.
waiting! {
    Priority, ResolveAllConsent, ResolveAllReady, MeldPairChoice, MeldAttackTargetChoice, EntryAttackTargetChoice, MulliganDecision,
    OpeningHandBottomCards, ManaPayment, ManaSourceSelection, AssistChoosePlayer, AssistPayment, ChooseXValue, TargetSelection, DeclareAttackers,
    DeclareBlockers, UntapChoice, ChooseUntapSubset, ExertChoice, EnlistChoice, GameOver, ReplacementChoice, ReplacementDecisionOrder,
    EntryControllerChoice, OrderTriggers, CopyTargetChoice, ExploreChoice, ReturnAsAuraTarget, ChooseTokenHost, EquipTarget, CrewVehicle,
    StationTarget, SaddleMount, LibraryTopArrangement, ScryChoice, RippleRevealChoice, RippleBottomOrder, RevealUntilBottomOrder, DigBottomOrder,
    ArrangePlanarDeckTopChoice, RedistributeLifeTotals, CoinFlipKeepChoice, DieKeepChoice, DigChoice, DigRestSplitChoice, SurveilChoice, RevealChoice,
    SearchChoice, SearchPartitionChoice, OutsideGameChoice, ChooseFromZoneChoice, BeholdChoice, EmpowerJaceChoice, MemberOrderChoice,
    ChooseOneOfBranch, ConniveDiscard, DiscardChoice, HeroEventChoice, EffectZoneChoice, DrawnThisTurnTopdeckChoice, LearnChoice, ManifestDreadChoice,
    TriggerTargetSelection, BetweenGamesSideboard, BetweenGamesChoosePlayDraw, ChooseStartingPlayer, ChooseDrawStepOrder, NamedChoice, OpponentGuess,
    SpellbookDraft, DamageSourceChoice, ModeChoice, DiscardToHandSize, OptionalCostChoice, ChooseGiftRecipient, SpliceOffer, DefilerPayment,
    OrderCostReductions, CastOffer, ModalFaceChoice, AlternativeCastChoice, MutateMergeChoice, CipherEncodeChoice, CastingVariantChoice,
    ChoosePermanentTypeSlot, MultiTargetSelection, AbilityModeChoice, OptionalEffectChoice, ResolutionOptionalPaymentChoice, PairChoice,
    TributeChoice, MiracleReveal, OpponentMayChoice, LoopShortcut, RespondToShortcut, PrecastCopyShortcutOffer, RespondToPrecastCopyShortcut,
    UnlessPayment, UnlessPaymentChooseCost, WardDiscardChoice, UnlessBlightChoice, WardSacrificeChoice, UnlessBounceChoice, ChooseRingBearer,
    ChooseRoomDoor, ChooseDungeon, ChooseDungeonRoom, SpecializeColor, PayCost, ActivationCostOneOfChoice, CostTypeChoice, BlightChoice,
    PayManaAbilityMana, ManaAbilityManaPayment, ChooseManaColor, CollectEvidenceChoice, HarmonizeTapChoice, RevealUntilKeptChoice, RepeatDecision,
    TopOrBottomChoice, PopulateChoice, ClashChooseOpponent, ChooseFromZoneOpponentChooser, ChooseAnnouncingOpponent, ClashCardPlacement,
    PhysicalContest, VoteChoice, SeparatePilesChooseOpponent, SeparatePilesPartition, SeparatePilesChoice, SecretAgendaChoice, CompanionReveal,
    ChooseLegend, CommanderZoneChoice, BattleProtectorChoice, ProliferateChoice, TimeTravelChoice, ChooseObjectsSelection, CategoryChoice,
    EachPlayerCopyChosenSelection, KeepWithinTotalPowerChoice, KeepExactPermanentsChoice, CopyRetarget, AssignCombatDamage, AssignBlockerDamage,
    DistributeAmong, MoveCountersDistribution, RemoveCountersChoice, PayAmountChoice, RetargetChoice, CombatTaxPayment, PhyrexianPayment,
}

impl Waiting {
    /// By phase's name; None for a variant not listed here (the reader from
    /// phase reports it, so that it gets added).
    pub fn of(name: &str) -> Option<Waiting> {
        Waiting::ALL.iter().copied().find(|w| w.name() == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table of inputs.md 3.2, computed there by a script.
    #[test]
    fn bytes_are_phases() {
        for (w, b) in [
            (Waiting::Priority, 25), (Waiting::DeclareAttackers, 23), (Waiting::DeclareBlockers, 34), (Waiting::TargetSelection, 22),
            (Waiting::TriggerTargetSelection, 16), (Waiting::MulliganDecision, 42), (Waiting::SurveilChoice, 18), (Waiting::DiscardChoice, 18),
            (Waiting::OptionalEffectChoice, 27), (Waiting::PayCost, 28), (Waiting::OrderTriggers, 46), (Waiting::DigChoice, 24), (Waiting::ModeChoice, 17),
            (Waiting::AbilityModeChoice, 29), (Waiting::AssignCombatDamage, 21), (Waiting::AssignBlockerDamage, 35), (Waiting::UnlessPayment, 39),
            (Waiting::OptionalCostChoice, 39), (Waiting::TopOrBottomChoice, 29), (Waiting::SearchChoice, 42), (Waiting::ChooseXValue, 41),
            (Waiting::ChooseManaColor, 30), (Waiting::NamedChoice, 37), (Waiting::DiscardToHandSize, 16), (Waiting::CastOffer, 24), (Waiting::ChooseLegend, 33),
            (Waiting::EffectZoneChoice, 17), (Waiting::ScryChoice, 45),
        ] {
            assert_eq!(16 + w.byte(), b, "{}", w.name());
        }
    }
}
