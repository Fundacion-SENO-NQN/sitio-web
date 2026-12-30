use crate::models::{
    history::{snapshots_differ, to_json, to_json_with_flag},
    noticia::{
        Noticia, UpdateNoticia, UrlNoticiaPatch, build_create_url, build_url_patch,
        noticia_image_key, validate_url,
    },
};
use chrono::Utc;

#[test]
fn noticia_image_key_formats_expected_path() {
    assert_eq!(noticia_image_key(42, 0), "img_noticias/42/0.avif");
    assert_eq!(noticia_image_key(42, 3), "img_noticias/42/3.avif");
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

    let url_only = build_create_url(Some("https://example.com".into()), None)
        .unwrap()
        .unwrap();
    assert_eq!(url_only.url, "https://example.com");
    assert!(url_only.titulo.is_none());
}

#[test]
fn build_url_patch_handles_no_change_clear_and_update() {
    assert!(build_url_patch(false, None, false, None).unwrap().is_none());

    assert_eq!(
        build_url_patch(true, None, false, None).unwrap(),
        Some(UrlNoticiaPatch::Clear)
    );
    assert_eq!(
        build_url_patch(true, None, true, None).unwrap(),
        Some(UrlNoticiaPatch::Clear)
    );
    assert!(build_url_patch(true, None, true, Some("Título".into())).is_err());
    assert!(build_url_patch(true, Some("invalid".into()), false, None).is_err());

    assert_eq!(
        build_url_patch(
            true,
            Some("https://example.com".into()),
            true,
            Some("Link".into())
        )
        .unwrap(),
        Some(UrlNoticiaPatch::Update {
            url: Some("https://example.com".into()),
            titulo: Some(Some("Link".into())),
        })
    );

    assert_eq!(
        build_url_patch(true, Some("https://example.com".into()), true, None).unwrap(),
        Some(UrlNoticiaPatch::Update {
            url: Some("https://example.com".into()),
            titulo: Some(None),
        })
    );
}

#[test]
fn update_noticia_is_empty_accounts_for_url_patch() {
    let empty = UpdateNoticia::default();
    assert!(empty.is_empty());

    let with_url = UpdateNoticia {
        url: Some(UrlNoticiaPatch::Clear),
        ..Default::default()
    };
    assert!(!with_url.is_empty());
}

#[test]
fn noticia_history_snapshots_ignore_unchanged_url_and_detect_url_edits() {
    let base = Noticia {
        id: 7,
        created_at: Utc::now(),
        fecha: "10 de mayo de 2026".into(),
        titulo: "Campaña solidaria".into(),
        orden: 0,
        contenido: "Detalles".into(),
        cant_img: 2,
        url_id: None,
        url: None,
        url_titulo: None,
    };

    // Identical snapshots (no URL changes, no image replacement) do not create false positives.
    assert!(!snapshots_differ(
        &to_json(&base),
        &to_json_with_flag(&base, "imagenes_actualizadas", false)
    ));

    // Adding a link is detected as a real change.
    let mut with_link = base.clone();
    with_link.url_id = Some(12);
    with_link.url = Some("https://fundacionseno.org/inscripcion".into());
    with_link.url_titulo = Some("Inscribirme".into());
    assert!(snapshots_differ(
        &to_json(&base),
        &to_json_with_flag(&with_link, "imagenes_actualizadas", false)
    ));

    // Resending the same link without edits produces no diff.
    assert!(!snapshots_differ(
        &to_json(&with_link),
        &to_json_with_flag(&with_link, "imagenes_actualizadas", false)
    ));

    // Changing only the button text is detected.
    let mut edited_title = with_link.clone();
    edited_title.url_titulo = Some("Ver formulario".into());
    assert!(snapshots_differ(
        &to_json(&with_link),
        &to_json_with_flag(&edited_title, "imagenes_actualizadas", false)
    ));
}
