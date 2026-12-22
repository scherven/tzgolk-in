exec(open('/Users/simonchervenak/Documents/GitHub/tzgolk-in/mtg/data.nosync/sweep/a7.py').read().split("fs=subprocess")[0])
V='engine/src/game/coverage.rs'
D='engine/src/game/deck_validation.rs'
sub(V,'''/// Build a lexicon of every subtype that appears on at least one printed
/// card face. Used by''','''/// Build a lexicon of every subtype that appears on at least one printed
/// card face, plus the default vocabulary. Used by''')
sub(V,'''/// The MTG Comprehensive Rules define valid subtypes (CR 205.3), but the
/// printed corpus is the authoritative source for the engine — anything
/// that has appeared on a real card's type line is valid.
''','''/// Anything that has appeared on a real card's type line is valid. So is every
/// creature type CR 205.3m lists: Blinkmoth, Balloon and Llama are on no type
/// line, only in the text that makes something one (Blinkmoth Nexus, The Jolly
/// Balloon Man, Restless Prairie).
''')
sub(V,'''        .flat_map(|(_, header)| header.card_type.subtypes.iter().cloned())
        .collect()
}''','''        .flat_map(|(_, header)| header.card_type.subtypes.iter().cloned())
        .chain(default_valid_subtypes().iter().cloned())
        .collect()
}''')
sub(V,'''    /// The report keeps its corpus-derived lexicon: a subtype printed on another
    /// face is valid, one absent from the corpus is flagged even if the default
    /// Oracle vocabulary lists it. Deck verdicts match the report when given the
    /// same database lexicon, and a caller-supplied lexicon is honored.''','''    /// The report's lexicon holds the subtypes printed on any face and the default
    /// Oracle vocabulary (CR 205.3m: Blinkmoth is a creature type though no card is
    /// printed with it). Deck verdicts match the report when given the same
    /// database lexicon, and a caller-supplied lexicon is honored.''')
sub(V,'''        assert_eq!(
            report_gaps("Uses Default Only"),
            vec!["ParserMisfire:InvalidSubtype(Blinkmoth)".to_string()],
            "the report's corpus lexicon is not seeded with the default vocabulary"
        );
''','''        assert!(
            report_gaps("Uses Default Only").is_empty(),
            "a creature type of CR 205.3m is no parser misfire"
        );
''')
sub(D,'''    /// builds. Mishra's Factory "becomes a 2/2 Assembly-Worker artifact creature";
    /// Assembly-Worker is a creature type (CR 205.3m) printed on no face of a
    /// database holding only the Factory, so both the report and the deck flag
    /// the animation. Loading Cogwork Assembler, an Assembly-Worker, clears the
    /// gap in both (issue #9972).''','''    /// builds. Mishra's Factory "becomes a 2/2 Assembly-Worker artifact creature";
    /// here its creature type is replaced by a made-up one outside the default
    /// vocabulary, printed on no face of a database holding only the Factory, so
    /// both the report and the deck flag the animation. Loading Cogwork Assembler,
    /// printed with the same made-up type, clears the gap in both (issue #9972).''')
sub(D,'''        const INVALID: &str = "ParserMisfire:InvalidSubtype(Assembly-Worker)";''','''        const INVALID: &str = "ParserMisfire:InvalidSubtype(Zzyzx)";''')
sub(D,'''                cards.insert(
                    name.to_lowercase(),
                    serde_json::to_value(face).expect("printed face serializes"),
                );
            }
            CardDatabase::from_json_str(&Value::Object(cards).to_string()).unwrap()
        };
        let deck_gaps = |db: &CardDatabase| -> Vec<String> {
            let request = DeckCompatibilityRequest {
                main_deck: vec![FACTORY.to_string()],''','''                cards.insert(
                    name.to_lowercase(),
                    serde_json::to_value(face).expect("printed face serializes"),
                );
            }
            let renamed = Value::Object(cards)
                .to_string()
                .replace("Assembly-Worker", "Zzyzx");
            CardDatabase::from_json_str(&renamed).unwrap()
        };
        let deck_gaps = |db: &CardDatabase| -> Vec<String> {
            let request = DeckCompatibilityRequest {
                main_deck: vec![FACTORY.to_string()],''')
sub(D,'''        // Reach guard: the default Oracle vocabulary lists Assembly-Worker, so a
        // deck verdict built on it would pass the Factory alone.
        assert!(crate::game::coverage::default_valid_subtypes().contains("Assembly-Worker"));
''','''        // Reach guard: only a printed face can supply this subtype.
        assert!(!crate::game::coverage::default_valid_subtypes().contains("Zzyzx"));
''')
