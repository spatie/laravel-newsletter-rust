#![doc = include_str!(concat!(env!("OUT_DIR"), "/readme.md"))]

mod config;
mod drivers;

use std::{fmt::Debug, sync::Arc};

use async_trait::async_trait;
use laravel::http::client::PendingRequest;
use serde_json::{Value, json};
use spatie_package_tools::Package;

pub use config::{Config, DriverArguments, NewsletterList};
pub use drivers::{HttpDriver, MailcoachDriver, NullDriver};
pub use spatie_mailcoach_sdk::Mailcoach;

/// A failed configuration, request, or response. Absence is returned as `None` instead.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Invalid driver settings, list configuration, or request attributes.
    #[error("invalid newsletter configuration: {0}")]
    Configuration(String),
    /// A named list does not exist.
    #[error("newsletter list `{0}` does not exist")]
    UnknownList(String),
    /// The server rejected a request. The body may contain personal data.
    #[error("newsletter API returned HTTP {status}")]
    Api {
        /// HTTP status code.
        status: u16,
        /// Unmodified server response body.
        body: String,
    },
    /// Laravel's HTTP client could not complete a request or decode its JSON.
    #[error(transparent)]
    Http(#[from] laravel::http::client::Error),
    /// A Mailcoach SDK request failed.
    #[error(transparent)]
    Mailcoach(#[from] spatie_mailcoach_sdk::Error),
    /// A successful response did not contain the required resource fields.
    #[error("invalid newsletter response: {0}")]
    Response(String),
    /// JSON serialization failed.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

/// Implement this contract to add a service or replace a built-in driver.
/// `list` is empty when no list was explicitly selected.
#[async_trait]
pub trait Driver: Debug + Send + Sync + 'static {
    /// Create a subscriber using provider-specific attributes and options.
    async fn subscribe(
        &self,
        email: &str,
        properties: Value,
        list: &str,
        options: Value,
    ) -> Result<Value, Error>;
    /// Create or update a subscriber without silently bypassing confirmation.
    async fn subscribe_or_update(
        &self,
        email: &str,
        properties: Value,
        list: &str,
        options: Value,
    ) -> Result<Value, Error>;
    /// Unsubscribe from the selected list; provider-specific account behavior is documented.
    async fn unsubscribe(&self, email: &str, list: &str) -> Result<(), Error>;
    /// Delete a subscriber and its history.
    async fn delete(&self, email: &str, list: &str) -> Result<(), Error>;
    /// Return a list member, or `None` for ordinary absence.
    async fn get_member(&self, email: &str, list: &str) -> Result<Option<Value>, Error>;
    /// Check membership, including unconfirmed or unsubscribed members.
    async fn has_member(&self, email: &str, list: &str) -> Result<bool, Error> {
        Ok(self.get_member(email, list).await?.is_some())
    }
    /// Check the provider's subscription state, not just membership.
    async fn is_subscribed(&self, email: &str, list: &str) -> Result<bool, Error>;
    /// Request Mailchimp double opt-in; unsupported drivers must not silently subscribe.
    async fn subscribe_pending(
        &self,
        _email: &str,
        _properties: Value,
        _list: &str,
        _options: Value,
    ) -> Result<Value, Error> {
        Err(Error::Configuration(
            "subscribe_pending requires the Mailchimp driver".into(),
        ))
    }
    /// List Mailchimp members with provider query parameters.
    async fn get_members(&self, _list: &str, _parameters: Value) -> Result<Value, Error> {
        Err(Error::Configuration(
            "get_members requires the Mailchimp driver".into(),
        ))
    }
    /// Access the authenticated HTTP request template for additional API operations.
    fn api(&self) -> Option<&PendingRequest> {
        None
    }
    /// Access the underlying Mailcoach SDK, when this is a Mailcoach driver.
    fn mailcoach(&self) -> Option<&Mailcoach> {
        None
    }
}

/// Injectable newsletter service. Clones share their driver and connection pool.
#[derive(Debug, Clone)]
pub struct Newsletter {
    driver: Arc<dyn Driver>,
    list: String,
}

impl Newsletter {
    /// Use a custom driver directly, including application-owned services.
    pub fn new(driver: impl Driver) -> Self {
        Self {
            driver: Arc::new(driver),
            list: String::new(),
        }
    }

    /// Construct the selected driver. Does not contact an external service.
    pub fn from_config(config: &Config) -> Result<Self, Error> {
        let driver: Arc<dyn Driver> = if let Some(driver) = &config.custom_driver {
            driver.clone()
        } else {
            match config.driver.as_str() {
                "mailcoach" => Arc::new(MailcoachDriver::new(config.clone())?),
                "mailchimp" | "mailerlite" | "brevo" => Arc::new(HttpDriver::new(config.clone())?),
                "null" => Arc::new(NullDriver::default()),
                "log" => Arc::new(NullDriver { log_calls: true }),
                name => return Err(Error::Configuration(format!("unknown driver `{name}`"))),
            }
        };
        Ok(Self {
            driver,
            list: String::new(),
        })
    }

    /// Select a configured list without changing the shared service's default.
    #[must_use]
    pub fn list(&self, name: impl Into<String>) -> Self {
        Self {
            driver: self.driver.clone(),
            list: name.into(),
        }
    }

    /// Subscribe an email address without additional attributes.
    pub async fn subscribe(&self, email: &str) -> Result<Value, Error> {
        self.subscribe_with_attributes(email, json!({})).await
    }

    /// Subscribe with provider-specific subscriber attributes.
    pub async fn subscribe_with_attributes(
        &self,
        email: &str,
        properties: Value,
    ) -> Result<Value, Error> {
        self.subscribe_with_options(email, properties, json!({}))
            .await
    }

    /// Subscribe with additional API fields (for example Mailchimp interests).
    pub async fn subscribe_with_options(
        &self,
        email: &str,
        properties: Value,
        options: Value,
    ) -> Result<Value, Error> {
        self.driver
            .subscribe(email, properties, &self.list, options)
            .await
    }

    /// Subscribe or update an email address without additional attributes.
    pub async fn subscribe_or_update(&self, email: &str) -> Result<Value, Error> {
        self.subscribe_or_update_with_attributes(email, json!({}))
            .await
    }

    /// Subscribe or update with provider-specific subscriber attributes.
    pub async fn subscribe_or_update_with_attributes(
        &self,
        email: &str,
        properties: Value,
    ) -> Result<Value, Error> {
        self.subscribe_or_update_with_options(email, properties, json!({}))
            .await
    }

    /// Subscribe or update with additional API fields.
    pub async fn subscribe_or_update_with_options(
        &self,
        email: &str,
        properties: Value,
        options: Value,
    ) -> Result<Value, Error> {
        self.driver
            .subscribe_or_update(email, properties, &self.list, options)
            .await
    }

    /// Ask Mailchimp to send double opt-in confirmation without additional attributes.
    pub async fn subscribe_pending(&self, email: &str) -> Result<Value, Error> {
        self.subscribe_pending_with_attributes(email, json!({}))
            .await
    }

    /// Request double opt-in with subscriber attributes.
    pub async fn subscribe_pending_with_attributes(
        &self,
        email: &str,
        properties: Value,
    ) -> Result<Value, Error> {
        self.subscribe_pending_with_options(email, properties, json!({}))
            .await
    }

    /// Request double opt-in with additional Mailchimp API fields.
    pub async fn subscribe_pending_with_options(
        &self,
        email: &str,
        properties: Value,
        options: Value,
    ) -> Result<Value, Error> {
        self.driver
            .subscribe_pending(email, properties, &self.list, options)
            .await
    }

    /// List Mailchimp members in the selected list using provider query parameters.
    pub async fn get_members(&self, parameters: Value) -> Result<Value, Error> {
        self.driver.get_members(&self.list, parameters).await
    }

    /// Unsubscribe from the selected list (see the driver guide for account-wide behavior).
    pub async fn unsubscribe(&self, email: &str) -> Result<(), Error> {
        self.driver.unsubscribe(email, &self.list).await
    }

    /// Delete the subscriber. Prefer unsubscribing when history should be kept.
    pub async fn delete(&self, email: &str) -> Result<(), Error> {
        self.driver.delete(email, &self.list).await
    }

    /// Fetch a member without changing their subscription.
    pub async fn get_member(&self, email: &str) -> Result<Option<Value>, Error> {
        self.driver.get_member(email, &self.list).await
    }

    /// Whether a member exists, including unsubscribed members.
    pub async fn has_member(&self, email: &str) -> Result<bool, Error> {
        self.driver.has_member(email, &self.list).await
    }

    /// Whether a member is currently subscribed.
    pub async fn is_subscribed(&self, email: &str) -> Result<bool, Error> {
        self.driver.is_subscribed(email, &self.list).await
    }

    /// Access the HTTP API for Mailchimp, MailerLite, or Brevo.
    pub fn api(&self) -> Option<&PendingRequest> {
        self.driver.api()
    }

    /// Access the Mailcoach SDK for operations beyond subscriptions.
    pub fn mailcoach(&self) -> Option<&Mailcoach> {
        self.driver.mailcoach()
    }
}

/// Register environment-backed defaults and a lazy, replaceable singleton.
pub fn service_provider() -> Package<Config> {
    Package::<Config>::new("newsletter")
        .config(|config, env| {
            config.set(Config::from_env(env));
        })
        .register(|app| {
            app.singleton(async |app| {
                Ok(Newsletter::from_config(app.config().section::<Config>())?)
            });
        })
}

#[cfg(doctest)]
mod guide {
    include!(concat!(env!("OUT_DIR"), "/documentation.rs"));
}
