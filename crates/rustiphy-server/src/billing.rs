//! Payments through a merchant of record. A provider only translates its
//! webhooks into [`BillingEvent`]s; plans change in one place,
//! [`Store::apply_billing`](crate::tenant::Store::apply_billing), which applies
//! each event once.

use axum::http::HeaderMap;
use serde::Deserialize;

use crate::config::{BillingConfig, Secret};
use crate::crypto::{hmac_hex, same};
use crate::error::AppError;
use crate::oidc::Pending;
use crate::plan::Plan;
use crate::polar::Polar;
use crate::tenant::{BillingChange, BillingEvent};

/// A payment page opened for one organization.
#[derive(Deserialize)]
pub struct Checkout {
    pub id: String,
    pub url: String,
}

pub trait BillingProvider: Send + Sync {
    /// Name in the webhook path.
    fn name(&self) -> &'static str;

    /// Checks the signature, then reads the event. `None` for an event that
    /// says nothing about a subscription.
    fn event(&self, headers: &HeaderMap, body: &[u8]) -> Result<Option<BillingEvent>, AppError>;

    /// Opens a payment page for a paid plan. The provider must send `org` back
    /// in its webhooks.
    fn checkout<'a>(
        &'a self,
        _org: &'a str,
        _plan: Plan,
        _success_url: &'a str,
    ) -> Pending<'a, Checkout> {
        Box::pin(async { Err(AppError::Unavailable("checkout")) })
    }
}

pub fn provider(config: &BillingConfig) -> anyhow::Result<Box<dyn BillingProvider>> {
    Ok(match config.provider.as_str() {
        "mock" => Box::new(Mock {
            secret: config.webhook_secret.clone(),
        }),
        "polar" => Box::new(Polar::new(config)?),
        "paddle" => Box::new(Planned::Paddle),
        "lemonsqueezy" => Box::new(Planned::LemonSqueezy),
        other => anyhow::bail!(
            "billing.provider must be mock, polar, paddle or lemonsqueezy, not {other}"
        ),
    })
}

/// For tests and demonstrations: `X-Mock-Signature` is the hexadecimal
/// HMAC-SHA256 of the body.
struct Mock {
    secret: Secret,
}

#[derive(Deserialize)]
struct MockEvent {
    id: String,
    org: String,
    at: u64,
    status: MockStatus,
    plan: Option<Plan>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum MockStatus {
    Active,
    PaymentFailed,
    Canceled,
}

impl BillingProvider for Mock {
    fn name(&self) -> &'static str {
        "mock"
    }

    fn event(&self, headers: &HeaderMap, body: &[u8]) -> Result<Option<BillingEvent>, AppError> {
        let given = headers
            .get("x-mock-signature")
            .and_then(|v| v.to_str().ok());
        let expected = hmac_hex(self.secret.expose().as_bytes(), body);
        if !given.is_some_and(|g| same(g, &expected)) {
            return Err(AppError::Unauthorized);
        }
        let e: MockEvent =
            serde_json::from_slice(body).map_err(|e| AppError::Invalid(e.to_string()))?;
        let change = match e.status {
            MockStatus::Active => BillingChange::Active(
                e.plan
                    .ok_or_else(|| AppError::invalid("an active subscription names its plan"))?,
            ),
            MockStatus::PaymentFailed => BillingChange::PaymentFailed,
            MockStatus::Canceled => BillingChange::Canceled,
        };
        Ok(Some(BillingEvent {
            id: e.id,
            org: e.org,
            subscription: None,
            at: e.at,
            change,
        }))
    }
}

/// Providers whose webhooks are not read yet. They answer 501, which makes the
/// provider retry later instead of losing the event.
///
/// To finish one: check the signature over the raw body, refuse timestamps
/// older than a few minutes, take the organization from the metadata set at
/// checkout, and map product ids to plans through the configuration. Header
/// names and event types must be read again in the provider's documentation
/// before writing the code.
enum Planned {
    /// `Paddle-Signature: ts=...;h1=...`, HMAC-SHA256 in hexadecimal over
    /// `ts:body`. Events: `subscription.activated`, `subscription.past_due`,
    /// `subscription.canceled`.
    Paddle,
    /// `X-Signature`, HMAC-SHA256 in hexadecimal over the body, and no event id:
    /// use the digest of the body. Events: `subscription_created`,
    /// `subscription_payment_failed`, `subscription_expired`.
    LemonSqueezy,
}

impl BillingProvider for Planned {
    fn name(&self) -> &'static str {
        match self {
            Self::Paddle => "paddle",
            Self::LemonSqueezy => "lemonsqueezy",
        }
    }

    fn event(&self, _: &HeaderMap, _: &[u8]) -> Result<Option<BillingEvent>, AppError> {
        Err(AppError::NotImplemented("this billing provider"))
    }
}
