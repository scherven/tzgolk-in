import re,subprocess,sys
def rd(p): return open(p).read()
def wr(p,s): open(p,'w').write(s)
def sub(p,a,b,n=1):
    s=rd(p); assert s.count(a)==n,(p,a[:70],s.count(a)); wr(p,s.replace(a,b))
fs=subprocess.run("grep -rl 'CantBeTargeted' --include=*.rs .",shell=True,capture_output=True,text=True).stdout.split()
rx=re.compile(r'(?<!DefensiveGrant::)(CantBeTargeted\s*\{\s*who: [\w:]*ProhibitionScope::\w+),?(\s*\})')
for f in fs:
    out=[];s=rd(f)
    def r(m):
        ls=s.rfind('\n',0,m.start())+1
        if s[ls:m.start()].lstrip().startswith('//'): return m.group(0)
        return m.group(1)+', by: None'+m.group(2)
    t=rx.sub(r,s)
    if t!=s: wr(f,t); print(f,len(rx.findall(s)))
S='phase-ast/src/types/statics.rs'
sub(S,'''        #[serde(default = "default_prohibition_all_players")]
        who: ProhibitionScope,
    },
    /// CR 101.2: Blanket casting prohibition''','''        #[serde(default = "default_prohibition_all_players")]
        who: ProhibitionScope,
        /// CR 115.1: which spells and abilities are prohibited. `None` is every
        /// one of them ("spells or abilities"); `Some` narrows the rule to a kind
        /// ("abilities"), to sources of a quality ("from artifact sources"), or both.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        by: Option<TargetingSourceFilter>,
    },
    /// CR 101.2: Blanket casting prohibition''')
sub(S,'''/// CR 109.5 + CR 102.1: The "who" axis of a continuous prohibition static.
''','''/// CR 115.1a + CR 115.1c + CR 115.1d: whether a targeting prohibition names
/// spells, abilities, or both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TargetingSourceKind {
    SpellsAndAbilities,
    Spells,
    Abilities,
}

/// CR 115.1 + CR 113.7: the spells and abilities a qualified "can't be the
/// target of ..." names. A spell's source is the spell itself; an ability's is
/// the object that generated it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetingSourceFilter {
    pub kind: TargetingSourceKind,
    /// The source has at least one of these qualities; empty for any source.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub qualities: Vec<HexproofFilter>,
}

/// CR 109.5 + CR 102.1: The "who" axis of a continuous prohibition static.
''')
sub(S,'use super::keywords::{Keyword, KeywordKind};','use super::keywords::{HexproofFilter, Keyword, KeywordKind};')
sub(S,'''            StaticMode::CantBeTargeted { who } => match who {
                ProhibitionScope::AllPlayers => write!(f, "CantBeTargeted"),
                _ => write!(f, "CantBeTargeted({who})"),
            },''','''            StaticMode::CantBeTargeted { who, by } => match (who, by) {
                (_, Some(by)) => write!(f, "CantBeTargeted({who},{by:?})"),
                (ProhibitionScope::AllPlayers, None) => write!(f, "CantBeTargeted"),
                (_, None) => write!(f, "CantBeTargeted({who})"),
            },''')
sub(S,'return Ok(StaticMode::CantBeTargeted { who });','return Ok(StaticMode::CantBeTargeted { who, by: None });')
sub(S,'let mode = StaticMode::CantBeTargeted { who };','let mode = StaticMode::CantBeTargeted { who, by: None };')
P='phase-parser/src/parser/'
sub(P+'oracle_effect/subject.rs','vec![StaticMode::CantBeTargeted { who }]','vec![StaticMode::CantBeTargeted { who, by: None }]')
for f in ['oracle_static/evasion.rs','oracle_static/dispatch.rs','oracle_static/grammar.rs']:
    sub(P+f,'StaticDefinition::new(StaticMode::CantBeTargeted { who })','StaticDefinition::new(StaticMode::CantBeTargeted { who, by: None })')
# engine
SA='engine/src/game/static_abilities.rs'
sub(SA,'''/// A live transient effect granting `StaticMode::CantBeTargeted`, with its `who`.
pub(crate) type CantBeTargetedGrant<'a> = (&'a TransientContinuousEffect, &'a ProhibitionScope);''','''/// A live transient effect granting `StaticMode::CantBeTargeted`, with its `who` and `by`.
pub(crate) type CantBeTargetedGrant<'a> = (
    &'a TransientContinuousEffect,
    &'a ProhibitionScope,
    Option<&'a TargetingSourceFilter>,
);''')
sub(SA,'''            let who = tce.modifications.iter().find_map(|m| match m {
                ContinuousModification::AddStaticMode {
                    mode: StaticMode::CantBeTargeted { who },
                } => Some(who),
                _ => None,
            })?;
            crate::game::layers::transient_effect_is_live(state, tce).then_some((tce, who))''','''            let (who, by) = tce.modifications.iter().find_map(|m| match m {
                ContinuousModification::AddStaticMode {
                    mode: StaticMode::CantBeTargeted { who, by },
                } => Some((who, by.as_ref())),
                _ => None,
            })?;
            crate::game::layers::transient_effect_is_live(state, tce).then_some((tce, who, by))''')
sub(SA,'''    source_controller: PlayerId,
) -> bool {
    grants.iter().any(|&(tce, who)| {''','''    source_controller: PlayerId,
    source_matches: &dyn Fn(Option<&TargetingSourceFilter>) -> bool,
) -> bool {
    grants.iter().any(|&(tce, who, by)| {
        if !source_matches(by) {
            return false;
        }''')
T='engine/src/game/targeting.rs'
s=rd(T)
s=s.replace('''            if can_target_off_battlefield(obj, source.controller, &source.cant_be_targeted, state) {''','''            if can_target_off_battlefield(obj, source, state) {''')
s=s.replace('''        if can_target_off_battlefield(obj, source_controller, grants, state) {''','''        if can_target_off_battlefield(obj, source, state) {''')
a='''                            if can_target_off_battlefield(
                                obj,
                                source_controller,
                                &source.cant_be_targeted,
                                state,
                            ) {'''
assert s.count(a)==1; s=s.replace(a,'''                            if can_target_off_battlefield(obj, source, state) {''')
a='''    source_id: ObjectId,
    source_controller: PlayerId,
    grants: &[CantBeTargetedGrant<'_>],
    target_ctx: &super::filter::FilterContext,
    targets: &mut Vec<TargetRef>,
) {
    for entry in stack_spell'''
assert s.count(a)==1; s=s.replace(a,'''    source_id: ObjectId,
    source: &BattlefieldTargetingSource<'_>,
    target_ctx: &super::filter::FilterContext,
    targets: &mut Vec<TargetRef>,
) {
    for entry in stack_spell''')
print('add_stack_spells calls',s.count('add_stack_spells('))
a='''    source_controller: PlayerId,
    grants: &[CantBeTargetedGrant<'_>],
    state: &GameState,
) -> bool {
    !own_cant_be_targeted_prohibits_within(obj, source_controller, grants, state)
        && !functioning_static_cant_be_targeted_prohibits(obj, source_controller, state)
}
'''
assert s.count(a)==1; s=s.replace(a,'''    source: &BattlefieldTargetingSource<'_>,
    state: &GameState,
) -> bool {
    let source_matches =
        |by: Option<&TargetingSourceFilter>| targeting_source_matches(by, Some(&source.protection));
    !own_cant_be_targeted_prohibits_within(
        obj,
        source.controller,
        &source_matches,
        &source.cant_be_targeted,
        state,
    ) && !functioning_static_cant_be_targeted_prohibits(
        obj,
        source.controller,
        &source_matches,
        state,
    )
}

/// CR 115.1 + CR 113.7: whether a targeting prohibition's `by` names the spell or
/// ability doing the targeting. A spell is its own source and is on the stack; an
/// ability's source is the object that generated it, read as it last existed once
/// it has left (CR 608.2h). An unqualified prohibition names every one of them,
/// and with no source to read only that one is known to apply.
fn targeting_source_matches(
    by: Option<&TargetingSourceFilter>,
    source: Option<&TargetingProtectionSource<'_>>,
) -> bool {
    let Some(by) = by else {
        return true;
    };
    let Some(source) = source else {
        return false;
    };
    let is_spell = source.stack_ability_controller.is_none()
        && matches!(source.characteristics, ProtectionSourceRef::Live(object) if object.zone == Zone::Stack);
    let kind_matches = match by.kind {
        TargetingSourceKind::SpellsAndAbilities => true,
        TargetingSourceKind::Spells => is_spell,
        TargetingSourceKind::Abilities => !is_spell,
    };
    kind_matches
        && (by.qualities.is_empty()
            || by.qualities.iter().any(|quality| {
                crate::game::keywords::source_ref_matches_hexproof_filter(
                    quality,
                    source.characteristics,
                )
            }))
}
''')
a='''    own_cant_be_targeted_prohibits_within(
        obj,
        source_controller,
        &cant_be_targeted_grants(state),'''
assert s.count(a)==1; s=s.replace(a,'''    own_cant_be_targeted_prohibits_within(
        obj,
        source_controller,
        &|by| targeting_source_matches(by, None),
        &cant_be_targeted_grants(state),''')
a='''/// and the off-battlefield check ([`can_target_off_battlefield`]).
pub fn'''
assert s.count(a)==1; s=s.replace(a,'''/// and the off-battlefield check ([`can_target_off_battlefield`]). This entry knows
/// only who controls the source, so a prohibition narrowed to certain sources
/// (`by`) is not counted.
pub fn''')
a='''    source_controller: PlayerId,
    grants: &[CantBeTargetedGrant<'_>],
    state: &GameState,
) -> bool {
    // CR 611.2c'''
assert s.count(a)==1; s=s.replace(a,'''    source_controller: PlayerId,
    source_matches: &dyn Fn(Option<&TargetingSourceFilter>) -> bool,
    grants: &[CantBeTargetedGrant<'_>],
    state: &GameState,
) -> bool {
    // CR 611.2c''')
a='transient_cant_be_targeted_prohibits(state, grants, obj, source_controller)'
assert s.count(a)==1; s=s.replace(a,'transient_cant_be_targeted_prohibits(state, grants, obj, source_controller, source_matches)')
for ind in ['            ','        ']:
    a=ind+'''let crate::types::statics::StaticMode::CantBeTargeted { ref who } = def.mode else {
'''+ind+'''    return false;
'''+ind+'''};
'''
    assert s.count(a)>=1; s=s.replace(a,ind+'''let crate::types::statics::StaticMode::CantBeTargeted { ref who, ref by } = def.mode else {
'''+ind+'''    return false;
'''+ind+'''};
'''+ind+'''if !source_matches(by.as_ref()) {
'''+ind+'''    return false;
'''+ind+'''}
''',1)
a='''    source_controller: PlayerId,
    state: &GameState,
) -> bool {
    if !super::functioning_abilities::static_kind_present('''
assert s.count(a)==1; s=s.replace(a,'''    source_controller: PlayerId,
    source_matches: &dyn Fn(Option<&TargetingSourceFilter>) -> bool,
    state: &GameState,
) -> bool {
    if !super::functioning_abilities::static_kind_present(''')
a='''    if own_cant_be_targeted_prohibits_within(
        obj,
        source_controller,
        &source.cant_be_targeted,'''
assert s.count(a)==1; s=s.replace(a,'''    let source_matches =
        |by: Option<&TargetingSourceFilter>| targeting_source_matches(by, Some(&source.protection));
    if own_cant_be_targeted_prohibits_within(
        obj,
        source_controller,
        &source_matches,
        &source.cant_be_targeted,''')
a='if functioning_static_cant_be_targeted_prohibits(obj, source_controller, state) {'
assert s.count(a)==1; s=s.replace(a,'if functioning_static_cant_be_targeted_prohibits(obj, source_controller, &source_matches, state) {')
a='functioning_static_cant_be_targeted_prohibits(&state.objects[&id], PlayerId(0), state)'
assert s.count(a)==1; s=s.replace(a,'''functioning_static_cant_be_targeted_prohibits(
                &state.objects[&id],
                PlayerId(0),
                &|by| targeting_source_matches(by, None),
                state,
            )''')
wr(T,s)
sub('phase-ai/src/policies/self_protection_classify.rs','''        StaticMode::CantBeTargeted { who } => vec![DefensiveGrant::CantBeTargeted {
            who: who.clone(),
            anchor,
        }],''','''        StaticMode::CantBeTargeted { who, by: None } => vec![DefensiveGrant::CantBeTargeted {
            who: who.clone(),
            anchor,
        }],
        // CR 115.1: a grant narrowed to certain sources is not known to stop a threat.
        StaticMode::CantBeTargeted { by: Some(_), .. } => Vec::new(),''')
