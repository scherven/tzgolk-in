exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
sub('phase-parser/src/parser/oracle_trigger.rs','''        // Plural-set anaphora → `ParentTarget` (parser heuristic, no CR citation).
''','''        // CR 608.2c: "it" before a damage verb is the creature the creating ability
        // chose ("Choose target creature. Whenever it deals combat damage to a player
        // this turn, …" — The Inner Light, Fire Giant's Fury). The verb stays in `rest`.
        if let Ok((rest, _)) = terminated(
            tag::<_, _, OracleError<'_>>("it "),
            peek(alt((tag("deals "), tag("deal ")))),
        )
        .parse(text)
        {
            return (TargetFilter::ParentTarget, rest);
        }

        // Plural-set anaphora → `ParentTarget` (parser heuristic, no CR citation).
''')
