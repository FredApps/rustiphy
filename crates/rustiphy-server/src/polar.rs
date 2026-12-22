//! Polar webhooks. Read in the documentation and the server code of Polar in
//! December 2026: <https://polar.sh/docs/integrate/webhooks/delivery>.

use axum::http::HeaderMap;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chrono::DateTime;
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::billing::BillingProvider;
use crate::config::{BillingConfig, Products};
use crate::crypto::{hmac_sha256, same};
use crate::error::AppError;
use crate::plan::Plan;
use crate::tenant::{BillingChange, BillingEvent, now};

/// Largest difference with the clock of Polar, in seconds: an older request is a replay.
const TOLERANCE: u64 = 300;

pub struct Polar {
    /// Polar signs in one of two ways, depending on the age of the secret.
    keys: Vec<Vec<u8>>,
    products: Products,
}

impl Polar {
    pub fn new(config: &BillingConfig) -> Self {
        let secret = config.webhook_secret.expose();
        // Secrets chosen by hand or generated before 2026-09-08: the text itself is the key.
        let mut keys = vec![secret.as_bytes().to_vec()];
        // Standard Webhooks: base64 after the prefix.
        let encoded = secret.strip_prefix("whsec_").unwrap_or(secret);
        keys.extend(STANDARD.decode(encoded));
        Self {
            keys,
            products: config.products.clone(),
        }
    }

    /// The id of the delivery, once its signature and its age are checked.
    fn verify<'a>(&self, headers: &'a HeaderMap, body: &[u8]) -> Result<&'a str, AppError> {
        let header = |name| headers.get(name).and_then(|v| v.to_str().ok());
        let (Some(id), Some(sent), Some(signatures)) = (
            header("webhook-id"),
            header("webhook-timestamp"),
            header("webhook-signature"),
        ) else {
            return Err(AppError::Unauthorized);
        };
        let recent = sent
            .parse::<u64>()
            .is_ok_and(|sent| sent.abs_diff(now()) <= TOLERANCE);
        let signed = self.keys.iter().any(|key| {
            let expected = signature(key, id, sent, body);
            // Several while a secret is being replaced.
            signatures.split(' ').any(|given| same(given, &expected))
        });
        if id.is_empty() || !recent || !signed {
            return Err(AppError::Unauthorized);
        }
        Ok(id)
    }

    fn plan(&self, product: &str) -> Result<Plan, AppError> {
        if product == self.products.pro {
            Ok(Plan::Pro)
        } else if product == self.products.team {
            Ok(Plan::Team)
        } else {
            Err(AppError::Invalid(format!(
                "no plan is configured for the Polar product {product}"
            )))
        }
    }
}

fn signature(key: &[u8], id: &str, sent: &str, body: &[u8]) -> String {
    let signed = [id.as_bytes(), b".", sent.as_bytes(), b".", body].concat();
    format!("v1,{}", STANDARD.encode(hmac_sha256(key, &signed)))
}

#[derive(Deserialize)]
struct Envelope {
    #[serde(rename = "type")]
    kind: String,
    /// When the event happened, the same in every delivery.
    timestamp: String,
    data: Value,
}

#[derive(Deserialize)]
struct Subscription {
    id: String,
    status: String,
    product_id: String,
    #[serde(default)]
    metadata: Map<String, Value>,
    customer: Customer,
}

#[derive(Deserialize)]
struct Customer {
    external_id: Option<String>,
}

impl Subscription {
    /// Only values the seller sets. `reference_id` is not read: the buyer can
    /// change it in the address of a checkout link and name someone else.
    fn org(&self) -> Result<&str, AppError> {
        let metadata = |key| self.metadata.get(key).and_then(Value::as_str);
        metadata("org_id")
            .or_else(|| metadata("org_name"))
            .or(self.customer.external_id.as_deref())
            .ok_or_else(|| {
                AppError::Invalid(format!(
                    "the Polar subscription {} names no organization: set the metadata org_id",
                    self.id
                ))
            })
    }
}

impl BillingProvider for Polar {
    fn name(&self) -> &'static str {
        "polar"
    }

    fn event(&self, headers: &HeaderMap, body: &[u8]) -> Result<Option<BillingEvent>, AppError> {
        let id = self.verify(headers, body)?;
        let invalid = |e: serde_json::Error| AppError::Invalid(e.to_string());
        let event: Envelope = serde_json::from_slice(body).map_err(invalid)?;
        if !event.kind.starts_with("subscription.") {
            return Ok(None);
        }
        let s: Subscription = serde_json::from_value(event.data).map_err(invalid)?;
        // The status decides, not the name of the event: `subscription.canceled`
        // is also sent when the end is only planned and access goes on.
        let status = match event.kind.as_str() {
            "subscription.revoked" => "canceled",
            _ => s.status.as_str(),
        };
        // Never paid: nothing was given, so nothing is taken back.
        if matches!(status, "incomplete" | "incomplete_expired") {
            return Ok(None);
        }
        let plan = self.plan(&s.product_id)?;
        let change = match status {
            "active" | "trialing" => BillingChange::Active(plan),
            "past_due" | "paused" | "trial_ended" => BillingChange::PaymentFailed,
            // Polar stopped retrying the payment: the subscription is over.
            "canceled" | "unpaid" => BillingChange::Canceled,
            other => {
                return Err(AppError::Invalid(format!(
                    "unknown Polar subscription status {other}"
                )));
            }
        };
        let at = DateTime::parse_from_rfc3339(&event.timestamp)
            .ok()
            .and_then(|at| u64::try_from(at.timestamp()).ok())
            .ok_or_else(|| AppError::invalid("the Polar event has no valid timestamp"))?;
        Ok(Some(BillingEvent {
            id: id.to_owned(),
            org: s.org()?.to_owned(),
            subscription: Some(s.id),
            at,
            change,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_signature_is_the_one_of_the_standard_webhooks_example() {
        let key = STANDARD.decode("MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw").unwrap();
        assert_eq!(
            signature(
                &key,
                "msg_p5jXN8AQM9LWM0D4loKWxJek",
                "1614265330",
                br#"{"test": 2432232314}"#
            ),
            "v1,g0hM9SsE+OTPJTGt/tmIKtSyZlE3uFJELVlNIOLJ1OE="
        );
    }
}
