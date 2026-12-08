use crate::models::logro::{
    ChangeOrderLogro, CreateLogroFav, logro_image_key, validate_featured_logros,
    validate_order_items,
};

#[test]
fn logro_image_key_formats_first_and_subsequent_indices() {
    assert_eq!(logro_image_key(5, 0), "img_logros/5.avif");
    assert_eq!(logro_image_key(5, 1), "img_logros/5_2.avif");
    assert_eq!(logro_image_key(5, 2), "img_logros/5_3.avif");
}

#[test]
fn validate_featured_logros_enforces_limit_uniqueness_and_order_bounds() {
    let valid = vec![
        CreateLogroFav {
            logro_id: 1,
            orden: 0,
        },
        CreateLogroFav {
            logro_id: 2,
            orden: 1,
        },
        CreateLogroFav {
            logro_id: 3,
            orden: 2,
        },
    ];
    assert!(validate_featured_logros(&valid).is_ok());

    let too_many = vec![
        CreateLogroFav {
            logro_id: 1,
            orden: 0,
        },
        CreateLogroFav {
            logro_id: 2,
            orden: 1,
        },
        CreateLogroFav {
            logro_id: 3,
            orden: 2,
        },
        CreateLogroFav {
            logro_id: 4,
            orden: 3,
        },
    ];
    assert!(validate_featured_logros(&too_many).is_err());

    let bad_order = vec![CreateLogroFav {
        logro_id: 1,
        orden: 3,
    }];
    assert!(validate_featured_logros(&bad_order).is_err());

    let dup_logro = vec![
        CreateLogroFav {
            logro_id: 1,
            orden: 0,
        },
        CreateLogroFav {
            logro_id: 1,
            orden: 1,
        },
    ];
    assert!(validate_featured_logros(&dup_logro).is_err());
}

#[test]
fn validate_logro_order_items_rejects_empty_negative_and_duplicates() {
    assert!(validate_order_items(&[]).is_err());
    assert!(validate_order_items(&[ChangeOrderLogro { id: 1, orden: -1 }]).is_err());
    assert!(
        validate_order_items(&[
            ChangeOrderLogro { id: 1, orden: 0 },
            ChangeOrderLogro { id: 2, orden: 1 },
        ])
        .is_ok()
    );
}
