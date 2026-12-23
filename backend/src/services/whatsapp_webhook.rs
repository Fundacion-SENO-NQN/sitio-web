//! Public Meta / WhatsApp Cloud API webhook (works with WhatsApp Coexistence).
//!
//! This service is intentionally independent from the (currently disabled)
//! Bingo reminder module in `services/whatsapp.rs`: it needs no database tables
//! and no access token, so the webhook can be verified and subscribed in Meta
//! for Developers on its own.
//!
//! Environment variables:
//! - `WHATSAPP_WEBHOOK_VERIFY_TOKEN`: secret chosen by us and typed into Meta's
//!   "Verify token" field. Without it every `GET` verification is answered `403`.
//! - `WHATSAPP_APP_SECRET`: Meta App Secret. When set, every `POST` must carry a
//!   valid `X-Hub-Signature-256` header. When unset the check is skipped (local
//!   testing) and a warning is logged at startup.
//!
//! Coexistence: besides `messages`, Meta delivers the `smb_message_echoes`,
//! `smb_app_state_sync` and `history` fields. The payload is read as a loose
//! `serde_json::Value`, so unknown fields / future fields never cause errors.
//! Phone numbers and message bodies are never logged at `info` level.

use crate::config::optional_trimmed_env;
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::Sha256;
use std::sync::Arc;
use tracing::{debug, info, warn};

type HmacSha256 = Hmac<Sha256>;

/// Maximum number of distinct message `type` values listed in a log line.
const MAX_LOGGED_TYPES: usize = 8;

#[derive(Clone)]
pub(crate) struct WhatsAppWebhookService {
    verify_token: Option<Arc<str>>,
    app_secret: Option<Arc<str>>,
}

impl WhatsAppWebhookService {
    pub(crate) fn from_env() -> Self {
        let service = Self::new(
            optional_trimmed_env("WHATSAPP_WEBHOOK_VERIFY_TOKEN"),
            optional_trimmed_env("WHATSAPP_APP_SECRET"),
        );

        if !service.verification_enabled() {
            warn!(
                "WHATSAPP_WEBHOOK_VERIFY_TOKEN is not set: Meta webhook verification (GET /whatsapp/webhook) will answer 403"
            );
        }
        if !service.signature_enforced() {
            warn!(
                "WHATSAPP_APP_SECRET is not set: X-Hub-Signature-256 is NOT being verified on POST /whatsapp/webhook"
            );
        }

        service
    }

    pub(crate) fn new(verify_token: Option<String>, app_secret: Option<String>) -> Self {
        Self {
            verify_token: verify_token.map(Arc::from),
            app_secret: app_secret.map(Arc::from),
        }
    }

    pub(crate) fn verification_enabled(&self) -> bool {
        self.verify_token.is_some()
    }

    pub(crate) fn signature_enforced(&self) -> bool {
        self.app_secret.is_some()
    }

    /// Meta's `GET` handshake. Returns the raw `hub.challenge` when
    /// `hub.mode == "subscribe"` and `hub.verify_token` matches our secret.
    pub(crate) fn verify_subscription(
        &self,
        mode: Option<&str>,
        token: Option<&str>,
        challenge: Option<&str>,
    ) -> Option<String> {
        let expected = self.verify_token.as_deref()?;

        if mode? != "subscribe" {
            return None;
        }

        if !constant_time_eq(token?.as_bytes(), expected.as_bytes()) {
            return None;
        }

        challenge.map(str::to_owned)
    }

    /// Validates `X-Hub-Signature-256: sha256=<hex>` against the raw body.
    /// Returns `true` when no app secret is configured (check skipped).
    pub(crate) fn verify_signature(&self, body: &[u8], signature_header: Option<&str>) -> bool {
        let Some(secret) = self.app_secret.as_deref() else {
            return true;
        };

        verify_hub_signature(secret.as_bytes(), body, signature_header)
    }

    /// Hook for webhook events. Runs after the HTTP response has been sent (see
    /// the handler), so it may do slow work without making Meta retry.
    ///
    /// Currently it only logs a privacy-safe summary of each change. Add the
    /// real handling here (e.g. `messages`, `smb_message_echoes`,
    /// `smb_app_state_sync`, `history`).
    pub(crate) fn process_event(&self, body: &[u8]) {
        let payload: Value = match serde_json::from_slice(body) {
            Ok(payload) => payload,
            Err(err) => {
                warn!(error = %err, bytes = body.len(), "WhatsApp webhook: body is not valid JSON");
                return;
            }
        };

        let summaries = summarize_payload(&payload);

        if summaries.is_empty() {
            info!(bytes = body.len(), "WhatsApp webhook: event without changes");
        }

        for summary in &summaries {
            info!(
                object = %summary.object,
                field = %summary.field,
                details = %summary.details,
                "WhatsApp webhook event received"
            );
        }

        // Raw payloads contain phone numbers and message text: debug level only.
        debug!(payload = %payload, "WhatsApp webhook raw payload");
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ChangeSummary {
    pub(crate) object: String,
    /// Meta change field: `messages`, `smb_message_echoes`, `smb_app_state_sync`, `history`, ...
    pub(crate) field: String,
    /// Compact, PII-free description (array sizes and message types).
    pub(crate) details: String,
}

/// Builds one summary per `entry[].changes[]`, tolerating any missing or
/// unexpected structure.
pub(crate) fn summarize_payload(payload: &Value) -> Vec<ChangeSummary> {
    let object = payload
        .get("object")
        .and_then(Value::as_str)
        .unwrap_or("unknown");

    payload
        .get("entry")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .flat_map(|entry| {
            entry
                .get("changes")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
        })
        .map(|change| ChangeSummary {
            object: object.to_owned(),
            field: change
                .get("field")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_owned(),
            details: describe_value(change.get("value")),
        })
        .collect()
}

fn describe_value(value: Option<&Value>) -> String {
    let Some(map) = value.and_then(Value::as_object) else {
        return "no value".to_owned();
    };

    // Every array in `value` is an event list: `messages`, `statuses`,
    // `message_echoes`, `state_sync`, `history`, `contacts`, ...
    let mut parts: Vec<String> = map
        .iter()
        .filter_map(|(key, item)| item.as_array().map(|list| format!("{key}={}", list.len())))
        .collect();

    let mut types: Vec<&str> = Vec::new();
    for key in ["messages", "message_echoes"] {
        for message in map
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(kind) = message.get("type").and_then(Value::as_str)
                && !types.contains(&kind)
                && types.len() < MAX_LOGGED_TYPES
            {
                types.push(kind);
            }
        }
    }
    if !types.is_empty() {
        parts.push(format!("types=[{}]", types.join(",")));
    }

    if parts.is_empty() {
        "no event lists".to_owned()
    } else {
        parts.join(" ")
    }
}

pub(crate) fn verify_hub_signature(
    secret: &[u8],
    body: &[u8],
    signature_header: Option<&str>,
) -> bool {
    let Some(hex_signature) = signature_header
        .map(str::trim)
        .and_then(|header| header.strip_prefix("sha256="))
    else {
        return false;
    };

    let Ok(signature) = hex::decode(hex_signature) else {
        return false;
    };

    let Ok(mut mac) = HmacSha256::new_from_slice(secret) else {
        return false;
    };

    mac.update(body);
    mac.verify_slice(&signature).is_ok()
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }

    left.iter()
        .zip(right)
        .fold(0u8, |diff, (a, b)| diff | (a ^ b))
        == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn service() -> WhatsAppWebhookService {
        WhatsAppWebhookService::new(Some("token-123".into()), Some("app-secret".into()))
    }

    fn sign(secret: &str, body: &[u8]) -> String {
        let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(body);
        format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
    }

    #[test]
    fn verification_returns_raw_challenge_when_valid() {
        assert_eq!(
            service().verify_subscription(Some("subscribe"), Some("token-123"), Some("1158201444")),
            Some("1158201444".to_owned())
        );
    }

    #[test]
    fn verification_rejects_wrong_mode_token_or_missing_values() {
        let svc = service();
        assert_eq!(
            svc.verify_subscription(Some("unsubscribe"), Some("token-123"), Some("1")),
            None
        );
        assert_eq!(
            svc.verify_subscription(Some("subscribe"), Some("wrong"), Some("1")),
            None
        );
        assert_eq!(svc.verify_subscription(None, Some("token-123"), Some("1")), None);
        assert_eq!(svc.verify_subscription(Some("subscribe"), None, Some("1")), None);
        assert_eq!(
            svc.verify_subscription(Some("subscribe"), Some("token-123"), None),
            None
        );
    }

    #[test]
    fn verification_is_disabled_without_configured_token() {
        let svc = WhatsAppWebhookService::new(None, None);
        assert!(!svc.verification_enabled());
        assert_eq!(
            svc.verify_subscription(Some("subscribe"), Some(""), Some("1")),
            None
        );
    }

    #[test]
    fn signature_is_enforced_only_with_app_secret() {
        let body = br#"{"object":"whatsapp_business_account"}"#;
        let svc = service();

        assert!(svc.signature_enforced());
        assert!(svc.verify_signature(body, Some(&sign("app-secret", body))));
        assert!(!svc.verify_signature(body, Some(&sign("other-secret", body))));
        assert!(!svc.verify_signature(body, Some("sha256=zz")));
        assert!(!svc.verify_signature(body, None));

        let open = WhatsAppWebhookService::new(Some("t".into()), None);
        assert!(!open.signature_enforced());
        assert!(open.verify_signature(body, None));
    }

    #[test]
    fn summarizes_standard_messages_and_statuses() {
        let payload = json!({
            "object": "whatsapp_business_account",
            "entry": [{
                "id": "1",
                "changes": [{
                    "field": "messages",
                    "value": {
                        "messaging_product": "whatsapp",
                        "metadata": { "phone_number_id": "123" },
                        "messages": [{ "from": "5491100000000", "type": "text", "text": { "body": "hola" } }],
                        "statuses": [{ "id": "wamid.1", "status": "read" }]
                    }
                }]
            }]
        });

        let summaries = summarize_payload(&payload);
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].field, "messages");
        assert!(summaries[0].details.contains("messages=1"));
        assert!(summaries[0].details.contains("statuses=1"));
        assert!(summaries[0].details.contains("types=[text]"));
        assert!(!summaries[0].details.contains("5491100000000"));
    }

    #[test]
    fn summarizes_coexistence_fields() {
        let payload = json!({
            "object": "whatsapp_business_account",
            "entry": [{
                "changes": [
                    { "field": "smb_message_echoes", "value": { "message_echoes": [{ "type": "text" }, { "type": "image" }] } },
                    { "field": "smb_app_state_sync", "value": { "state_sync": [{ "type": "contact" }] } },
                    { "field": "history", "value": { "history": [{ "metadata": { "phase": 0 }, "threads": [] }] } }
                ]
            }]
        });

        let summaries = summarize_payload(&payload);
        let fields: Vec<&str> = summaries.iter().map(|s| s.field.as_str()).collect();
        assert_eq!(fields, ["smb_message_echoes", "smb_app_state_sync", "history"]);
        assert!(summaries[0].details.contains("message_echoes=2"));
        assert!(summaries[0].details.contains("types=[text,image]"));
        assert!(summaries[1].details.contains("state_sync=1"));
        assert!(summaries[2].details.contains("history=1"));
    }

    #[test]
    fn tolerates_unknown_and_malformed_payloads() {
        assert!(summarize_payload(&json!({})).is_empty());
        assert!(summarize_payload(&json!([1, 2, 3])).is_empty());
        assert!(summarize_payload(&json!({ "entry": "nope" })).is_empty());

        let summaries = summarize_payload(&json!({
            "entry": [{ "changes": [{ "field": "future_field", "value": 42 }, {}] }]
        }));
        assert_eq!(summaries.len(), 2);
        assert_eq!(summaries[0].field, "future_field");
        assert_eq!(summaries[1].field, "unknown");

        // Must never panic, even on garbage bytes.
        service().process_event(b"not json");
        service().process_event(b"");
    }
}
