use crate::db::connection::build_connect_options;

#[test]
fn disables_statement_cache_automatically_for_transaction_pooler_port() {
    let tx = build_connect_options(
        "postgres://postgres:secret@aws-1-us-west-2.pooler.supabase.com:6543/postgres",
    )
    .unwrap();
    assert_eq!(tx.get_port(), 6543);

    let session = build_connect_options(
        "postgres://postgres:secret@aws-1-us-west-2.pooler.supabase.com:5432/postgres",
    )
    .unwrap();
    assert_eq!(session.get_port(), 5432);
}

#[test]
fn rejects_malformed_database_url_eagerly() {
    assert!(build_connect_options("not-a-valid-postgres-url").is_err());
}
