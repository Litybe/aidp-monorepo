use crate::unknown_variant::UnknownVariant;

crate::string_enum! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    enum Colour ("colour", UnknownVariant) {
        Red = "red",
        #[serde(alias = "navy")]
        DeepBlue = "deep-blue",
    }
}

#[test]
fn every_variant_has_one_spelling_for_serde_display_and_as_str() {
    assert_eq!(Colour::ALL, [Colour::Red, Colour::DeepBlue]);
    assert_eq!(Colour::LABELS, ["red", "deep-blue"]);
    for colour in Colour::ALL {
        let quoted = format!("\"{}\"", colour.as_str());
        assert_eq!(serde_json::to_string(&colour).unwrap(), quoted);
        assert_eq!(serde_json::from_str::<Colour>(&quoted).unwrap(), colour);
        assert_eq!(colour.to_string(), colour.as_str());
    }
    assert_eq!(
        serde_json::from_str::<Colour>("\"navy\"").unwrap(),
        Colour::DeepBlue
    );
}

#[test]
fn from_label_is_exact_and_parse_ignores_case_and_blanks() {
    assert_eq!(Colour::from_label("deep-blue"), Some(Colour::DeepBlue));
    for text in ["", "Red", " red", "navy"] {
        assert_eq!(Colour::from_label(text), None);
    }
    assert_eq!(Colour::parse("  Deep-Blue\n"), Ok(Colour::DeepBlue));
}

#[test]
fn parse_names_the_set_the_value_and_the_spellings() {
    let error = Colour::parse(" Pink ").unwrap_err();
    assert_eq!(error.value, " Pink ");
    assert_eq!(
        error.to_string(),
        "unknown colour ` Pink `; expected one of: red, deep-blue"
    );
}
