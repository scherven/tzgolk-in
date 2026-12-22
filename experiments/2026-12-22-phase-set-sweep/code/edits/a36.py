exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
M='phase-parser/src/parser/oracle_effect/mod.rs'
sub(M,'''    let Ok((after_anchor, _)) = take_until::<_, _, E>("from among cards exiled with ").parse(rest)
    else {
        return false;
    };
    let Ok((after_anchor, _)) = tag::<_, _, E>("from among cards exiled with ").parse(after_anchor)
    else {
        return false;
    };
    parse_exile_link_host(after_anchor).is_ok()
}
''','''    let Ok((after_anchor, _)) = take_until::<_, _, E>("from among cards ").parse(rest) else {
        return false;
    };
    (
        tag::<_, _, E>("from among cards "),
        opt(tag("you own ")),
        tag("exiled with "),
        parse_exile_link_host,
    )
        .parse(after_anchor)
        .is_ok()
}

/// CR 108.3: "cards you own exiled with ~" (Boiling Rock Rioter) leaves the
/// opponents' cards out of the linked pool.
fn restrict_cast_pool_to_own_cards(filter: &mut TargetFilter) {
    match filter {
        TargetFilter::Typed(typed) => typed.properties.push(FilterProp::Owned {
            controller: ControllerRef::You,
        }),
        TargetFilter::Or { filters } => {
            filters.iter_mut().for_each(restrict_cast_pool_to_own_cards)
        }
        _ => {}
    }
}
''')
sub(M,'''            .0
        });
        let target = match typed_filter {
            TargetFilter::Typed(_) | TargetFilter::Or { .. } => {
                // CR 406.1: source-linked''','''            .0
        });
        if scan_contains_phrase(rest, "from among cards you own exiled with") {
            restrict_cast_pool_to_own_cards(&mut typed_filter);
        }
        let target = match typed_filter {
            TargetFilter::Typed(_) | TargetFilter::Or { .. } => {
                // CR 406.1: source-linked''')
