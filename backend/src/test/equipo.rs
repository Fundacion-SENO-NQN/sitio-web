use crate::models::equipo::{ChangeOrderEquipo, member_image_key, validate_order_items};

#[test]
fn member_image_key_formats_expected_path() {
    assert_eq!(member_image_key(12), "img_equipo/12.avif");
}

#[test]
fn validate_equipo_order_items_rejects_invalid_and_duplicates() {
    assert!(validate_order_items(&[]).is_err());
    assert!(validate_order_items(&[ChangeOrderEquipo { id: 1, orden: -1 }]).is_err());
    assert!(
        validate_order_items(&[
            ChangeOrderEquipo { id: 1, orden: 0 },
            ChangeOrderEquipo { id: 1, orden: 1 },
        ])
        .is_err()
    );
    assert!(
        validate_order_items(&[
            ChangeOrderEquipo { id: 1, orden: 0 },
            ChangeOrderEquipo { id: 2, orden: 0 },
        ])
        .is_err()
    );
    assert!(
        validate_order_items(&[
            ChangeOrderEquipo { id: 1, orden: 0 },
            ChangeOrderEquipo { id: 2, orden: 1 },
        ])
        .is_ok()
    );
}
