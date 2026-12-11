use crate::{
    auth::jwt::{generate_token, validate_token},
    models::claims::Claims,
};
use chrono::{Duration, Utc};
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};

#[test]
fn test_generate_token_claims() {
    let secret = "test_secret";
    let user_id = 123;
    let auth_version = 2;

    let before = Utc::now();
    let token = generate_token(user_id, auth_version, secret).unwrap();

    let mut validation = Validation::default();
    validation.validate_exp = false;
    validation.required_spec_claims.clear();

    let decoded = decode::<Claims>(
        &token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )
    .unwrap();

    assert_eq!(decoded.claims.sub, user_id);
    assert_eq!(decoded.claims.auth_version, auth_version);

    let expected_exp = (before + Duration::days(90)).timestamp() as usize;
    let exp_diff = (decoded.claims.exp as i64) - (expected_exp as i64);
    assert!(exp_diff.abs() <= 5);
}

#[test]
fn jwt_versions_and_legacy_sessions() {
    let secret = uuid::Uuid::new_v4().to_string();
    let token = generate_token(42, 3, &secret).unwrap();
    let claims = validate_token(&token, &secret).unwrap();
    assert_eq!(claims.sub, 42);
    assert_eq!(claims.auth_version, 3);
    let old = serde_json::json!({"sub": 42, "exp": (Utc::now() + Duration::hours(1)).timestamp()});
    let token = encode(
        &Header::default(),
        &old,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .unwrap();
    assert_eq!(validate_token(&token, &secret).unwrap().auth_version, 0);
}
