use crate::{
    constants::history::{DEFAULT_HISTORY_LIMIT, MAX_HISTORY_LIMIT, MAX_HISTORY_SEARCH_LEN},
    models::history::{
        HistoryMethod, HistoryQuery, OrderSnapshotItem, ValidatedHistoryFilter, order_snapshot,
        to_json_with_flag, to_tagged_json,
    },
};
use serde::Serialize;
use serde_json::Value;

#[test]
fn parses_http_methods_case_insensitively() {
    assert_eq!(HistoryMethod::parse("post"), Some(HistoryMethod::Post));
    assert_eq!(HistoryMethod::parse(" PATCH "), Some(HistoryMethod::Patch));
    assert_eq!(HistoryMethod::parse("PuT"), Some(HistoryMethod::Put));
    assert_eq!(HistoryMethod::parse("DELETE"), Some(HistoryMethod::Delete));
    assert_eq!(HistoryMethod::parse("GET"), None);
    assert_eq!(HistoryMethod::parse(""), None);
}

#[test]
fn validates_and_clamps_history_filters() {
    let defaults = ValidatedHistoryFilter::from_query(&HistoryQuery::default()).unwrap();
    assert_eq!(defaults.limit, DEFAULT_HISTORY_LIMIT);
    assert_eq!(defaults.offset, 0);
    assert_eq!(defaults.method, None);
    assert_eq!(defaults.user_id, None);
    assert_eq!(defaults.search_pattern, None);

    let clamped = ValidatedHistoryFilter::from_query(&HistoryQuery {
        method: Some(" patch ".into()),
        user_id: Some(7),
        search: Some("  100%_test\\x ".into()),
        limit: Some(500),
        offset: Some(20),
        service: None,
    })
    .unwrap();
    assert_eq!(clamped.method, Some(HistoryMethod::Patch));
    assert_eq!(clamped.user_id, Some(7));
    assert_eq!(
        clamped.search_pattern.as_deref(),
        Some("%100\\%\\_test\\\\x%")
    );
    assert_eq!(clamped.limit, MAX_HISTORY_LIMIT);
    assert_eq!(clamped.offset, 20);
}

#[test]
fn rejects_invalid_history_filters() {
    assert!(
        ValidatedHistoryFilter::from_query(&HistoryQuery {
            method: Some("GET".into()),
            ..Default::default()
        })
        .is_err()
    );
    assert!(
        ValidatedHistoryFilter::from_query(&HistoryQuery {
            user_id: Some(0),
            ..Default::default()
        })
        .is_err()
    );
    assert!(
        ValidatedHistoryFilter::from_query(&HistoryQuery {
            limit: Some(0),
            ..Default::default()
        })
        .is_err()
    );
    assert!(
        ValidatedHistoryFilter::from_query(&HistoryQuery {
            offset: Some(-1),
            ..Default::default()
        })
        .is_err()
    );
    assert!(
        ValidatedHistoryFilter::from_query(&HistoryQuery {
            search: Some("a".repeat(MAX_HISTORY_SEARCH_LEN + 1)),
            ..Default::default()
        })
        .is_err()
    );
}

#[test]
fn snapshot_helpers_annotate_and_sort_cleanly() {
    #[derive(Serialize)]
    struct Dummy {
        id: i64,
        name: &'static str,
    }

    let flagged =
        to_json_with_flag(&Dummy { id: 1, name: "A" }, "imagen_actualizada", true).unwrap();
    assert_eq!(flagged["imagen_actualizada"], Value::Bool(true));

    let unflagged =
        to_json_with_flag(&Dummy { id: 1, name: "A" }, "imagen_actualizada", false).unwrap();
    assert!(unflagged.get("imagen_actualizada").is_none());

    let tagged = to_tagged_json("usuario", &Dummy { id: 2, name: "B" }).unwrap();
    assert_eq!(tagged["_recurso"], Value::String("usuario".into()));
    assert_eq!(tagged["name"], Value::String("B".into()));

    let order = order_snapshot(
        "orden_noticias",
        vec![
            OrderSnapshotItem {
                id: 10,
                label: "Segunda".into(),
                orden: 1,
            },
            OrderSnapshotItem {
                id: 20,
                label: "Primera".into(),
                orden: 0,
            },
        ],
    );
    assert_eq!(order["_recurso"], "orden_noticias");
    assert_eq!(order["elementos"][0]["id"], 20);
    assert_eq!(order["elementos"][1]["id"], 10);
}
