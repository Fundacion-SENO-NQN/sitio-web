use crate::auth::maintenance::constant_time_secret_eq;

#[test]
fn constant_time_secret_comparison_matches_exact_secret_only() {
    let secret = "super-secret-maintenance-token-32bytes-minimum";
    assert!(constant_time_secret_eq(secret, secret));
    assert!(!constant_time_secret_eq("wrong", secret));
    assert!(!constant_time_secret_eq("", secret));
    assert!(!constant_time_secret_eq(
        "super-secret-maintenance-token-32bytes-minimuX",
        secret
    ));
}
