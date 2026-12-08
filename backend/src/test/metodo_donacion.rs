use crate::models::metodo_donacion::{
    CreateInformacionDonacionRequest, PatchInformacionDonacionRequest, donation_method_icon_key,
    validate_create_information, validate_patch_information, validate_svg_file_metadata,
};

#[test]
fn donation_method_icon_key_formats_expected_path() {
    assert_eq!(donation_method_icon_key(7), "img_metodos_donacion/7.svg");
}

#[test]
fn validate_svg_file_metadata_checks_extension_and_mime() {
    assert!(validate_svg_file_metadata(Some("icon.svg"), Some("image/svg+xml")).is_ok());
    assert!(
        validate_svg_file_metadata(Some("ICON.SVG"), Some("image/svg+xml; charset=utf-8")).is_ok()
    );
    assert!(validate_svg_file_metadata(None, Some("image/svg+xml")).is_err());
    assert!(validate_svg_file_metadata(Some("icon.png"), Some("image/png")).is_err());
    assert!(validate_svg_file_metadata(Some("icon.svg"), Some("image/png")).is_err());
}

#[test]
fn validate_create_information_rejects_empty_and_duplicate_titles() {
    let valid = vec![
        CreateInformacionDonacionRequest {
            titulo: "CBU".into(),
            valor: "123456".into(),
        },
        CreateInformacionDonacionRequest {
            titulo: "Alias".into(),
            valor: "seno.ong".into(),
        },
    ];
    assert!(validate_create_information(&valid).is_ok());

    let duplicate = vec![
        CreateInformacionDonacionRequest {
            titulo: "Alias".into(),
            valor: "a".into(),
        },
        CreateInformacionDonacionRequest {
            titulo: " alias ".into(),
            valor: "b".into(),
        },
    ];
    assert!(validate_create_information(&duplicate).is_err());

    let empty = vec![CreateInformacionDonacionRequest {
        titulo: "  ".into(),
        valor: "123".into(),
    }];
    assert!(validate_create_information(&empty).is_err());
}

#[test]
fn validate_patch_information_rejects_invalid_and_duplicate_ids() {
    let invalid_id = vec![PatchInformacionDonacionRequest {
        id: Some(0),
        titulo: "CBU".into(),
        valor: "123".into(),
    }];
    assert!(validate_patch_information(&invalid_id).is_err());

    let duplicate_id = vec![
        PatchInformacionDonacionRequest {
            id: Some(1),
            titulo: "CBU".into(),
            valor: "123".into(),
        },
        PatchInformacionDonacionRequest {
            id: Some(1),
            titulo: "Alias".into(),
            valor: "abc".into(),
        },
    ];
    assert!(validate_patch_information(&duplicate_id).is_err());
}
