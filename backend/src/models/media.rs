use serde::Deserialize;

#[derive(Deserialize)]
pub(crate) struct ProxyImageQuery {
    pub(crate) id: i64,
    pub(crate) index: usize,
}
