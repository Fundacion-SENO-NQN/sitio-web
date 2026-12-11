use crate::models::evento::{
    ChangeOrderEvento, UrlEventoPatch, build_create_url, build_url_patch, event_image_key,
    validate_order_items, validate_url,
};

#[test]
fn event_image_key_formats_expected_path() {
    assert_eq!(event_image_key(42, 0), "img_eventos/42/0.avif");
    assert_eq!(event_image_key(42, 3), "img_eventos/42/3.avif");
}

#[test]
fn validate_url_requires_http_or_https() {
    assert!(validate_url("https://fundacionseno.org").is_ok());
    assert!(validate_url("http://example.com").is_ok());
    assert!(validate_url("ftp://example.com").is_err());
    assert!(validate_url("fundacionseno.org").is_err());
}

#[test]
fn build_create_url_validates_combinations() {
    assert!(build_create_url(None, None).unwrap().is_none());
    assert!(build_create_url(None, Some("Ver más".into())).is_err());
    assert!(build_create_url(Some("invalid".into()), None).is_err());

    let built = build_create_url(Some("https://example.com".into()), Some("Sitio".into()))
        .unwrap()
        .unwrap();
    assert_eq!(built.url, "https://example.com");
    assert_eq!(built.titulo.as_deref(), Some("Sitio"));
}

#[test]
fn build_url_patch_handles_no_change_clear_and_update() {
    assert!(build_url_patch(false, None, false, None).unwrap().is_none());

    assert!(matches!(
        build_url_patch(true, None, false, None).unwrap(),
        Some(UrlEventoPatch::Clear)
    ));
    assert!(build_url_patch(true, None, true, Some("Título".into())).is_err());

    assert!(matches!(
        build_url_patch(
            true,
            Some("https://example.com".into()),
            true,
            Some("Link".into())
        )
        .unwrap(),
        Some(UrlEventoPatch::Update { .. })
    ));
}

#[test]
fn validate_event_order_items_rejects_invalid_and_duplicates() {
    assert!(validate_order_items(&[]).is_err());
    assert!(validate_order_items(&[ChangeOrderEvento { id: 0, orden: 0 }]).is_err());
    assert!(validate_order_items(&[ChangeOrderEvento { id: 1, orden: -1 }]).is_err());
    assert!(
        validate_order_items(&[
            ChangeOrderEvento { id: 1, orden: 0 },
            ChangeOrderEvento { id: 1, orden: 1 },
        ])
        .is_err()
    );
    assert!(
        validate_order_items(&[
            ChangeOrderEvento { id: 1, orden: 0 },
            ChangeOrderEvento { id: 2, orden: 0 },
        ])
        .is_err()
    );
    assert!(
        validate_order_items(&[
            ChangeOrderEvento { id: 1, orden: 0 },
            ChangeOrderEvento { id: 2, orden: 1 },
        ])
        .is_ok()
    );
}
