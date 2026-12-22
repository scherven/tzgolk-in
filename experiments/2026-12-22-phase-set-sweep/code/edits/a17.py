exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
S='phase-parser/src/parser/oracle_effect/sequence.rs'
s=rd(S)
i=s.index('pub(super) fn clause_is_dig_lookback_transparent')
old='''        // CR 406.3: turning the exiled card face up is its own resolving effect,
        // not a Dig-lookback-transparent clause.
'''
assert s[i:].count(old)==1
new='''        // CR 608.2c: transforming the kept card ("If it's a double-faced card, you may
        // transform it", Nick Fury) and a life gain it causes ("If it's legendary, you gain
        // 3 life", Ellywick Tumblestrum) leave the looked-at pile alone too.
        Effect::Transform {
            target: TargetFilter::ParentTarget,
            ..
        }
        | Effect::GainLife { .. } => true,
'''
j=s.index(old,i)
s=s[:j]+new+s[j:]
a='        | Effect::GainLife { .. }\n        | Effect::LoseLife { .. }\n'
j=s.index(a,i+len(new)+200)
s=s[:j]+'        | Effect::LoseLife { .. }\n'+s[j+len(a):]
wr(S,s)
