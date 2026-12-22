exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
T='engine/src/game/targeting.rs'
sub(T,'''                source_id,
                source_controller,
                &source.cant_be_targeted,
                target_ctx,''','''                source_id,
                &source,
                target_ctx,''')
sub(T,'''use crate::types::player::PlayerId;
use crate::types::resolution::CapturedDeclarationPayload;
''','''use crate::types::player::PlayerId;
use crate::types::resolution::CapturedDeclarationPayload;
use crate::types::statics::{TargetingSourceFilter, TargetingSourceKind};
''')
sub('engine/src/game/static_abilities.rs','''    StaticMode, StaticModeKind,
};
use crate::types::zones::Zone;''','''    StaticMode, StaticModeKind, TargetingSourceFilter,
};
use crate::types::zones::Zone;''')
P='phase-parser/src/parser/'
K=P+'oracle_keyword.rs'
sub(K,'''/// CR 702.168d + CR 118.7a: Parse a disguise line''','''/// CR 105.1 + CR 205.2a + CR 205.3h: one source quality in a targeting
/// prohibition ("black", "artifact", "Aura"), as the filter the hexproof-from and
/// protection matchers read.
fn parse_targeting_source_quality(input: &str) -> OracleResult<'_, HexproofFilter> {
    alt((
        map(nom_primitives::parse_color, HexproofFilter::Color),
        map(
            alt((
                tag("artifact"),
                tag("creature"),
                tag("enchantment"),
                tag("instant"),
                tag("planeswalker"),
                tag("sorcery"),
                tag("aura"),
            )),
            |word: &str| HexproofFilter::CardType(word.to_string()),
        ),
        map(
            alt((tag("colorless"), tag("monocolored"), tag("multicolored"))),
            |word: &str| HexproofFilter::Quality(word.to_string()),
        ),
    ))
    .parse(input)
}

/// CR 115.1a + CR 115.1c + CR 109.5: the qualified tail of a targeting
/// prohibition, to the end of its sentence: "of spells", "of black or red spells
/// your opponents control", "of abilities from artifact sources your opponents
/// control", "of white spells or abilities from white sources". Two different
/// quality lists in one clause are not one filter, so they decline.
fn parse_qualified_targeting_tail(
    input: &str,
) -> OracleResult<'_, (CantBeTargetedScope, TargetingSourceFilter)> {
    fn qualities(i: &str) -> OracleResult<'_, Vec<HexproofFilter>> {
        separated_list1(tag(" or "), parse_targeting_source_quality).parse(i)
    }
    fn spells(i: &str) -> OracleResult<'_, Vec<HexproofFilter>> {
        terminated(
            map(opt(terminated(qualities, tag(" "))), Option::unwrap_or_default),
            tag("spells"),
        )
        .parse(i)
    }
    fn abilities(i: &str) -> OracleResult<'_, Vec<HexproofFilter>> {
        preceded(
            tag("abilities"),
            map(
                opt(preceded(tag(" from "), terminated(qualities, tag(" sources")))),
                Option::unwrap_or_default,
            ),
        )
        .parse(i)
    }
    let (rest, (kind, qualities)) = preceded(
        alt((tag(" of "), tag(" by "))),
        alt((
            map(
                verify(
                    separated_pair(spells, tag(" or "), abilities),
                    |(spell, ability)| spell == ability,
                ),
                |(qualities, _)| (TargetingSourceKind::SpellsAndAbilities, qualities),
            ),
            map(spells, |qualities| (TargetingSourceKind::Spells, qualities)),
            map(abilities, |qualities| {
                (TargetingSourceKind::Abilities, qualities)
            }),
        )),
    )
    .parse(input)?;
    let (rest, opponents) = terminated(
        opt(alt((
            tag(" your opponents control"),
            tag(" an opponent controls"),
            tag(" opponents control"),
        ))),
        (opt(tag(".")), eof),
    )
    .parse(rest)?;
    let scope = if opponents.is_some() {
        CantBeTargetedScope::OpponentsOnly
    } else {
        CantBeTargetedScope::AnyPlayer
    };
    Ok((rest, (scope, TargetingSourceFilter { kind, qualities })))
}

/// CR 115.1: a static targeting prohibition that names a kind or a quality of
/// source, as `StaticMode::CantBeTargeted` with its `by` axis. `None` for an
/// unqualified prohibition ([`classify_cant_be_targeted`] reads that one) and for a
/// qualifier outside the grammar ("nongreen spells"), which stays a gap.
pub(crate) fn qualified_cant_be_targeted_mode(predicate_lower: &str) -> Option<StaticMode> {
    let (_, _, rest) =
        nom_primitives::scan_preceded(predicate_lower, parse_cant_be_targeted_phrase)?;
    if parse_cant_be_targeted_shape(rest).ok()?.1 != CantBeTargetedShape::SourceQualified {
        return None;
    }
    let (_, (scope, by)) = parse_qualified_targeting_tail(rest).ok()?;
    let who = match scope {
        CantBeTargetedScope::OpponentsOnly => ProhibitionScope::Opponents,
        CantBeTargetedScope::AnyPlayer => ProhibitionScope::AllPlayers,
    };
    Some(StaticMode::CantBeTargeted { who, by: Some(by) })
}

/// CR 702.168d + CR 118.7a: Parse a disguise line''')
sub(K,'''    let (_, _, rest) = nom_primitives::scan_preceded(predicate_lower, |i: &str| {
        // "the target" / "the targets" (plural subject: "creatures you control can't
        // be the targets of ...") / "targeted".
        terminated(
            alt((
                tag("can't be the target"),
                tag("can\\u{2019}t be the target"),
                tag("cannot be the target"),
                tag("can't be targeted"),
                tag("can\\u{2019}t be targeted"),
                tag("cannot be targeted"),
            )),
            opt(tag("s")),
        )
        .parse(i)
    })?;
''','''    let (_, _, rest) =
        nom_primitives::scan_preceded(predicate_lower, parse_cant_be_targeted_phrase)?;
''')
sub(K,'''fn analyze_cant_be_targeted(''','''/// "the target" / "the targets" (plural subject: "creatures you control can't be
/// the targets of ...") / "targeted".
fn parse_cant_be_targeted_phrase(input: &str) -> OracleResult<'_, &str> {
    terminated(
        alt((
            tag("can't be the target"),
            tag("can\\u{2019}t be the target"),
            tag("cannot be the target"),
            tag("can't be targeted"),
            tag("can\\u{2019}t be targeted"),
            tag("cannot be targeted"),
        )),
        opt(tag("s")),
    )
    .parse(input)
}

fn analyze_cant_be_targeted(''')
sub(K,'''    /// control", "... from nongreen sources"). `CantBeTargeted` has no axis for the
    /// prohibited sources, so modeling it would over-block (CR 115.1a spells vs.
    /// CR 115.1c activated abilities); the caller must decline instead.
''','''    /// control", "... from nongreen sources"). The blanket form would over-block
    /// (CR 115.1a spells vs. CR 115.1c activated abilities), so the caller reads the
    /// qualifier with [`qualified_cant_be_targeted_mode`] or declines.
''')
sub(K,'''/// True when the predicate is a targeting prohibition whose source-kind or
/// source-quality qualifier the engine cannot model (see [`CantBeTargetedShape`]).
''','''/// True when the predicate is a targeting prohibition with a source-kind or
/// source-quality qualifier (see [`CantBeTargetedShape`]).
''')
sub(K,'FlashbackCost, Keyword,','FlashbackCost, HexproofFilter, Keyword,')
sub(K,'''use crate::types::mana::{ManaCost, ManaCostShard};
use crate::types::text_grammar''','''use crate::types::mana::{ManaCost, ManaCostShard};
use crate::types::statics::{
    ProhibitionScope, StaticMode, TargetingSourceFilter, TargetingSourceKind,
};
use crate::types::text_grammar''')
sub(K,'''use nom::combinator::{all_consuming, eof, not, opt, peek, recognize, value};
use nom::sequence::{preceded, terminated};
''','''use nom::combinator::{all_consuming, eof, map, not, opt, peek, recognize, value, verify};
use nom::multi::separated_list1;
use nom::sequence::{preceded, separated_pair, terminated};
''')
E_='oracle_static/evasion.rs'
sub(P+'oracle_static/dispatch.rs','''        // CR 115.1: a source-kind / source-quality qualifier ("of spells", "of black
        // or red spells your opponents control") is not expressible by
        // `CantBeTargeted { who }`; fail closed rather than emit a blanket mode.
        if crate''','''        // CR 115.1: a source-kind / source-quality qualifier ("of spells", "of black
        // or red spells your opponents control") narrows the prohibition. One the
        // grammar does not read fails closed rather than emit a blanket mode.
        if let (Some(mode), Some(affected)) = (
            crate::parser::oracle_keyword::qualified_cant_be_targeted_mode(tp.lower),
            subject.clone(),
        ) {
            return Some(
                StaticDefinition::new(mode)
                    .affected(affected)
                    .description(text.to_string()),
            );
        }
        if crate''')
sub(P+'oracle_static/grammar.rs','''    // CR 115.1: not expressible by `CantBeTargeted { who }`; fail closed.
    if crate::parser::oracle_keyword::is_source''','''    // CR 115.1: a qualifier the grammar does not read, or one under a gate, fails closed.
    if suffix_condition.is_none() {
        if let Some(mode) =
            crate::parser::oracle_keyword::qualified_cant_be_targeted_mode(body_lower)
        {
            let def = StaticDefinition::new(mode)
                .affected(affected.clone())
                .description(description.to_string());
            return with_keyword_companion(def, body_tp.original, &affected, description, None);
        }
    }
    if crate::parser::oracle_keyword::is_source''')
sub(P+E_,'''        None => source_qualified_cant_be_targeted_gap(affected, text),''','''        None => match crate::parser::oracle_keyword::qualified_cant_be_targeted_mode(
            targeting_clause,
        ) {
            Some(mode) => StaticDefinition::new(mode)
                .affected(affected)
                .description(text.to_string()),
            None => source_qualified_cant_be_targeted_gap(affected, text),
        },''')
sub(P+E_,'''/// source-quality qualifier ("of spells", "of abilities", "of black or red spells
/// your opponents control") `StaticMode::CantBeTargeted { who }` cannot express.
/// Emitting the blanket mode would also forbid the sources the card does not name
/// (Spectral Shield must not stop Royal Assassin's activated ability), so the
/// clause is carried as an inert, coverage-visible `StaticMode::Other` holding the
/// printed text. Source-kind modeling is a separate enum axis, deliberately not
/// added here.
''','''/// source-quality qualifier `qualified_cant_be_targeted_mode` does not read
/// ("nongreen spells", "spells that can target only Walls").
/// Emitting the blanket mode would also forbid the sources the card does not name
/// (Spectral Shield must not stop Royal Assassin's activated ability), so the
/// clause is carried as an inert, coverage-visible `StaticMode::Other` holding the
/// printed text.
''')
V=P+'oracle_static/tests.rs'
s=rd(V)
i=s.index('/// CR 115.1a + CR 115.1c: Spectral Shield'); j=s.index('/// CR 115.1 + CR 702.18a: the UNQUALIFIED')
s=s[:i]+'''/// CR 115.1a + CR 115.1c: Spectral Shield — "Enchanted creature gets +0/+2 and
/// can't be the target of spells." prohibits only SPELLS: the prohibition carries
/// that kind beside the +0/+2 grant, never the blanket form (which would stop
/// Royal Assassin's activated ability from targeting the enchanted creature).
#[test]
fn spectral_shield_prohibits_only_spells() {
    let defs =
        parse_static_line_multi("Enchanted creature gets +0/+2 and can't be the target of spells.");
    let rule = defs
        .iter()
        .find(|d| matches!(d.mode, StaticMode::CantBeTargeted { .. }))
        .unwrap_or_else(|| panic!("{defs:?}"));
    assert_eq!(
        rule.mode,
        StaticMode::CantBeTargeted {
            who: ProhibitionScope::AllPlayers,
            by: Some(TargetingSourceFilter {
                kind: TargetingSourceKind::Spells,
                qualities: vec![],
            }),
        }
    );
    assert!(rule.affected.is_some());
    assert!(
        defs.iter().any(|d| matches!(d.mode, StaticMode::Continuous)
            && d.modifications
                .contains(&ContinuousModification::AddToughness { value: 2 })),
        "the +0/+2 grant must be preserved, got {:?}",
        defs.iter().map(|d| &d.mode).collect::<Vec<_>>()
    );
}

/// CR 115.1 + CR 109.5: the kind, the qualities and the controller of the
/// prohibited sources are each read, whole line by whole line.
#[test]
fn source_qualified_targeting_prohibitions_read_their_qualifier() {
    use crate::types::keywords::HexproofFilter;
    use crate::types::mana::ManaColor;
    let color = HexproofFilter::Color;
    let word = |w: &str| HexproofFilter::CardType(w.to_string());
    let (all, opponents) = (ProhibitionScope::AllPlayers, ProhibitionScope::Opponents);
    for (text, who, kind, qualities) in [
        (
            "This creature can't be the target of abilities from artifact sources your opponents control.",
            opponents.clone(),
            TargetingSourceKind::Abilities,
            vec![word("artifact")],
        ),
        (
            "Shanna can't be the target of abilities your opponents control.",
            opponents.clone(),
            TargetingSourceKind::Abilities,
            vec![],
        ),
        (
            "This creature can't be the target of black or red spells your opponents control.",
            opponents,
            TargetingSourceKind::Spells,
            vec![color(ManaColor::Black), color(ManaColor::Red)],
        ),
        (
            "This creature can't be the target of white spells or abilities from white sources.",
            all.clone(),
            TargetingSourceKind::SpellsAndAbilities,
            vec![color(ManaColor::White)],
        ),
        (
            "Bartel Runeaxe can't be the target of Aura spells.",
            all,
            TargetingSourceKind::Spells,
            vec![word("aura")],
        ),
    ] {
        let defs = parse_static_line_multi(text);
        assert_eq!(
            defs.iter().map(|d| d.mode.clone()).collect::<Vec<_>>(),
            vec![StaticMode::CantBeTargeted {
                who,
                by: Some(TargetingSourceFilter { kind, qualities }),
            }],
            "{text}"
        );
    }
}

'''+s[j:]
a='''/// CR 115.1: every source-kind / source-quality qualifier fails closed on the
/// standalone self-referential route — Fiendslayer Paladin (black or red spells
/// your opponents control) and Shanna, Sisay's Legacy (abilities your opponents
/// control). Neither may become a blanket `CantBeTargeted`.
'''
assert a in s
s=s.replace(a,'''/// CR 115.1: a source qualifier outside the grammar (Gaea's Revenge, Wall of
/// Shadows, Lurker) fails closed; none may become a blanket `CantBeTargeted`.
''')
a='''        "Fiendslayer Paladin can't be the target of black or red spells your opponents control.",
        "Shanna can't be the target of abilities your opponents control.",
        "~ can't be the target of spells or abilities from nongreen sources.",
'''
assert a in s
s=s.replace(a,'''        "~ can't be the target of nongreen spells or abilities from nongreen sources.",
        "~ can't be the target of spells or abilities from nongreen sources.",
        "~ can't be the target of spells that can target only Walls or of abilities that can target only Walls.",
''')
wr(V,s)
