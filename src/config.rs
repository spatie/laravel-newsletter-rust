use std::{collections::BTreeMap, fmt, sync::Arc, time::Duration};

use laravel::config::{Env, Section};
use laravel::http::client::PendingRequest;
use serde_json::Value;

use crate::{Driver, Error};

/// A named audience list, retaining arbitrary properties for custom drivers.
#[derive(Debug, Clone)]
pub struct NewsletterList {
    /// Provider list ID, UUID, or group ID.
    pub id: String,
    /// Additional application-defined list settings.
    pub properties: BTreeMap<String, Value>,
}

impl NewsletterList {
    /// Define a list using its provider identifier.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            properties: BTreeMap::new(),
        }
    }
}

/// API credentials and transport settings. Debug output never includes credentials.
#[derive(Clone)]
pub struct DriverArguments {
    /// API key. Never put this in source control.
    pub api_key: String,
    /// Optional API base; Mailcoach requires its installation URL.
    pub endpoint: Option<String>,
    /// Total timeout for each request.
    pub timeout: Duration,
    /// Replace the authenticated request template for HTTP drivers, including TLS/proxy settings.
    pub request: Option<PendingRequest>,
    /// Arbitrary options supplied to custom drivers.
    pub options: BTreeMap<String, Value>,
}

impl fmt::Debug for DriverArguments {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DriverArguments")
            .field("timeout", &self.timeout)
            .finish_non_exhaustive()
    }
}

impl Default for DriverArguments {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            endpoint: None,
            timeout: Duration::from_secs(30),
            request: None,
            options: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Section)]
struct Environment {
    #[env("NEWSLETTER_DRIVER", default = "mailcoach")]
    driver: String,
    #[env("NEWSLETTER_API_KEY", default = "")]
    api_key: String,
    #[env("NEWSLETTER_ENDPOINT", default = "")]
    endpoint: String,
    #[env("NEWSLETTER_LIST_ID", default = "")]
    list_id: String,
    #[env("NEWSLETTER_DEFAULT_LIST_NAME", default = "subscribers")]
    default_list_name: String,
    #[env("NEWSLETTER_TIMEOUT", default = 30)]
    timeout: u64,
}

/// Newsletter settings. Override them in the application's `with_config` callback.
#[derive(Debug, Clone)]
pub struct Config {
    /// `mailcoach`, `mailchimp`, `mailerlite`, `brevo`, `null`, or `log`.
    pub driver: String,
    /// Provider credentials and customization.
    pub driver_arguments: DriverArguments,
    /// List used when the caller does not select one.
    pub default_list_name: String,
    /// Any number of application-defined list names and their provider settings.
    pub lists: BTreeMap<String, NewsletterList>,
    /// Replace driver construction entirely. Receives no implicit global state.
    pub custom_driver: Option<Arc<dyn Driver>>,
}

impl Default for Config {
    fn default() -> Self {
        Self::from_env(&Env::default())
    }
}

impl Config {
    pub(crate) fn from_env(env: &Env) -> Self {
        let settings = Environment::from_env(env);
        Self {
            driver: settings.driver,
            driver_arguments: DriverArguments {
                api_key: settings.api_key,
                endpoint: (!settings.endpoint.is_empty()).then_some(settings.endpoint),
                timeout: Duration::from_secs(settings.timeout),
                ..DriverArguments::default()
            },
            lists: BTreeMap::from([(
                settings.default_list_name.clone(),
                NewsletterList::new(settings.list_id),
            )]),
            default_list_name: settings.default_list_name,
            custom_driver: None,
        }
    }

    /// Look up an explicit name, or the configured default for an empty name.
    pub fn find_list(&self, name: &str) -> Result<&NewsletterList, Error> {
        let name = if name.is_empty() {
            &self.default_list_name
        } else {
            name
        };
        let list = self
            .lists
            .get(name)
            .ok_or_else(|| Error::UnknownList(name.to_owned()))?;
        if list.id.trim().is_empty() || matches!(list.id.as_str(), "." | "..") {
            return Err(Error::Configuration(format!(
                "list `{name}` needs an identifier"
            )));
        }
        Ok(list)
    }
}
