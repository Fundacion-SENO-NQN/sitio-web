use crate::models::history::{OrderSnapshotItem, order_snapshot};
use serde_json::Value;
use std::collections::HashMap;

/// Builds paired `(before, after)` audit snapshots for reorder operations,
/// avoiding duplicated snapshot assembly across ordered entities.
pub(crate) fn build_order_snapshots<T>(
    resource: &str,
    existing: &[T],
    new_orders: &[(i64, i64)],
    id_of: impl Fn(&T) -> i64,
    order_of: impl Fn(&T) -> i64,
    label_of: impl Fn(&T) -> String,
) -> (Value, Value) {
    let order_map: HashMap<i64, i64> = new_orders.iter().copied().collect();

    let mut before_items = Vec::new();
    let mut after_items = Vec::new();

    for item in existing {
        let id = id_of(item);
        let Some(&new_order) = order_map.get(&id) else {
            continue;
        };
        let label = label_of(item);
        before_items.push(OrderSnapshotItem {
            id,
            label: label.clone(),
            orden: order_of(item),
        });
        after_items.push(OrderSnapshotItem {
            id,
            label,
            orden: new_order,
        });
    }

    (
        order_snapshot(resource, before_items),
        order_snapshot(resource, after_items),
    )
}
