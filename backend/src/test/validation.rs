use crate::utils::validation::{
    clean_optional_text, clean_optional_text_max, clean_required_text, clean_required_text_max,
    normalize_nullable, trim_in_place, validate_positive_id, validate_required_text,
};

#[test]
fn trim_in_place_reuses_buffer_and_trims_unicode_whitespace() {
    let original = String::from("  \t hola mundo \n ");
    let cap = original.capacity();
    let trimmed = trim_in_place(original);
    assert_eq!(trimmed, "hola mundo");
    assert_eq!(trimmed.capacity(), cap);
}

#[test]
fn validate_required_text_trims_and_rejects_empty() {
    assert_eq!(
        validate_required_text("  hola  ".into(), "err").unwrap(),
        "hola"
    );
    assert!(validate_required_text("   ".into(), "err").is_err());
}

#[test]
fn clean_required_text_handles_none_and_max_length() {
    assert_eq!(
        clean_required_text(Some("  abc ".into()), "err").unwrap(),
        "abc"
    );
    assert!(clean_required_text(None, "err").is_err());
    assert!(clean_required_text(Some("   ".into()), "err").is_err());

    assert_eq!(
        clean_required_text_max(Some("áéí".into()), "err", 3).unwrap(),
        "áéí"
    );
    assert!(clean_required_text_max(Some("áéíó".into()), "err", 3).is_err());
}

#[test]
fn clean_optional_text_handles_none_empty_and_max_length() {
    assert_eq!(clean_optional_text(None, "err").unwrap(), None);
    assert_eq!(
        clean_optional_text(Some("  ok ".into()), "err").unwrap(),
        Some("ok".into())
    );
    assert!(clean_optional_text(Some("  ".into()), "err").is_err());

    assert_eq!(clean_optional_text_max(None, "err", 3).unwrap(), None);
    assert_eq!(
        clean_optional_text_max(Some("abc".into()), "err", 3).unwrap(),
        Some("abc".into())
    );
    assert!(clean_optional_text_max(Some("abcd".into()), "err", 3).is_err());
}

#[test]
fn normalize_nullable_and_positive_id() {
    assert_eq!(normalize_nullable("   ".into()), None);
    assert_eq!(normalize_nullable("  dato ".into()), Some("dato".into()));

    assert!(validate_positive_id(1, "err").is_ok());
    assert!(validate_positive_id(0, "err").is_err());
    assert!(validate_positive_id(-5, "err").is_err());
}
