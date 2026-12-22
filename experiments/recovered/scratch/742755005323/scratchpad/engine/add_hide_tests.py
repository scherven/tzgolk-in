P = '/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/phase-wt.nosync/perf/crates/engine/src/types/object_map.rs'
s = open(P).read()
anchor = """    #[test]
    fn restricted_to_shares_and_serializes_like_the_store() {"""
assert s.count(anchor) == 1
i = s.index(anchor)
# keep the doc comment that belongs to the anchored test
k = s.rfind("    }\n\n", 0, i) + len("    }\n\n")
new = '''    /// An object with something in every kind of field hiding blanks.
    fn card_with_an_identity(id: u64) -> GameObject {
        let mut card = object(id);
        card.zone = Zone::Hand;
        card.power = Some(2);
        card.toughness = Some(3);
        card.base_power = Some(2);
        card.base_card_types.subtypes.push("Elf".to_string());
        card.card_types.subtypes.push("Elf".to_string());
        card.keywords.push(crate::types::keywords::Keyword::Flying);
        card.secret_chosen_names.push("Named".to_string());
        card.agenda_name_count = 1;
        card
    }

    /// `hide` leaves the map as `get_mut` plus `hide_object` would, and leaves
    /// maps that share the object alone.
    #[test]
    fn hide_blanks_like_hiding_a_private_copy() {
        let original: ObjectMap = (1..=5)
            .map(|id| (ObjectId(id), card_with_an_identity(id)))
            .collect();
        let shown = json(&original[&ObjectId(3)]);
        let mut hidden = original.clone();
        let mut reference = original.clone();

        hidden.hide(&ObjectId(3));
        crate::game::visibility::hide_object(
            reference.get_mut(&ObjectId(3)).expect("object exists"),
        );

        for id in keys_of(&original) {
            assert_eq!(json(&hidden[&id]), json(&reference[&id]));
            assert_eq!(hidden.shares_object_with(&original, id), id != ObjectId(3));
        }
        assert_ne!(json(&hidden[&ObjectId(3)]), shown);
        assert_eq!(json(&original[&ObjectId(3)]), shown);
        hidden.hide(&ObjectId(99));
        assert_eq!(keys_of(&hidden), keys_of(&original));
    }

    /// Maps that hide one shared object share its hidden form; a write to the
    /// object forgets that form, and a write to a hidden object stays private.
    #[test]
    fn hidden_form_is_shared_until_the_object_is_written() {
        let id = ObjectId(2);
        let mut original: ObjectMap = (1..=3)
            .map(|id| (ObjectId(id), card_with_an_identity(id)))
            .collect();
        let mut first = original.clone();
        let mut second = original.clone();
        first.hide(&id);
        second.hide(&id);
        assert!(first.shares_object_with(&second, id));

        second.get_mut(&id).expect("object exists").tapped = true;
        assert!(!first[&id].tapped);

        drop((first, second));
        original.get_mut(&id).expect("object exists").owner = PlayerId(1);
        let mut third = original.clone();
        third.hide(&id);
        assert_eq!(third[&id].owner, PlayerId(1));
        let mut reference = original[&id].clone();
        crate::game::visibility::hide_object(&mut reference);
        assert_eq!(json(&third[&id]), json(&reference));
    }

'''
s = s[:k] + new + s[k:]
open(P, 'w').write(s)
