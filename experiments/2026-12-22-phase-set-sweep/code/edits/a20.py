exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
sub('phase-parser/src/parser/oracle_trigger.rs','''            let (i, _) = alt((tag("if it was an "), tag("if it was a "))).parse(i)?;
''','''            // "They" names one permanent with a plural name (Tom, Bert, and William).
            let (i, _) = (
                alt((tag("if it was "), tag("if they were "))),
                alt((tag("an "), tag("a "))),
            )
                .parse(i)?;
''')
sub('phase-parser/src/parser/oracle_effect/conditions.rs','''    let (type_name, _) = alt((tag::<_, _, OracleError<'_>>("it's a "), tag("it's an ")))
''','''    // "They're" names one permanent with a plural name (Tom, Bert, and William).
    let (type_name, _) = (
        alt((tag::<_, _, OracleError<'_>>("it's "), tag("they're "))),
        alt((tag("a "), tag("an "))),
    )
''')
