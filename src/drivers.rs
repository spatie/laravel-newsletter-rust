use std::fmt;

use async_trait::async_trait;
use laravel::http::client::{
    self, PendingRequest,
    reqwest::{self, Method},
};
use serde_json::{Map, Value, json};
use spatie_mailcoach_sdk::{Mailcoach, Subscriber};
use url::Url;

use crate::{Config, Driver, Error};

/// Mailcoach driver backed by the SDK's native Laravel transport.
#[derive(Debug, Clone)]
pub struct MailcoachDriver {
    config: Config,
    api: Mailcoach,
}

impl MailcoachDriver {
    /// Construct from newsletter settings without contacting Mailcoach.
    pub fn new(config: Config) -> Result<Self, Error> {
        let arguments = &config.driver_arguments;
        let api = Mailcoach::with_laravel(
            &arguments.api_key,
            arguments.endpoint.as_deref().unwrap_or(""),
            arguments.timeout,
        )?;
        Ok(Self { config, api })
    }

    /// Use an application-configured SDK client.
    pub fn with_api(config: Config, api: Mailcoach) -> Self {
        Self { config, api }
    }

    fn attributes(
        &self,
        email: &str,
        properties: Value,
        list: &str,
        options: Value,
    ) -> Result<Value, Error> {
        let mut attributes = object(properties)?;
        attributes.extend(object(options)?);
        attributes.insert("email".into(), json!(email));
        attributes.insert(
            "email_list_uuid".into(),
            json!(self.config.find_list(list)?.id),
        );
        Ok(Value::Object(attributes))
    }

    async fn member(&self, email: &str, list: &str) -> Result<Option<Subscriber>, Error> {
        Ok(self
            .api
            .find_by_email(&self.config.find_list(list)?.id, email)
            .await?)
    }
}

#[async_trait]
impl Driver for MailcoachDriver {
    async fn subscribe(
        &self,
        email: &str,
        properties: Value,
        list: &str,
        options: Value,
    ) -> Result<Value, Error> {
        let mut attributes = self.attributes(email, properties, list, options)?;
        attributes["strict"] = json!(true);
        Ok(serde_json::to_value(
            self.api
                .create_subscriber(&self.config.find_list(list)?.id, &attributes)
                .await?,
        )?)
    }

    async fn subscribe_or_update(
        &self,
        email: &str,
        properties: Value,
        list: &str,
        options: Value,
    ) -> Result<Value, Error> {
        let attributes = self.attributes(email, properties, list, options)?;
        if let Some(member) = self.member(email, list).await? {
            return Ok(serde_json::to_value(
                self.api
                    .update_subscriber(&member.uuid, &attributes)
                    .await?,
            )?);
        }
        Ok(serde_json::to_value(
            self.api
                .create_subscriber(&self.config.find_list(list)?.id, &attributes)
                .await?,
        )?)
    }

    async fn unsubscribe(&self, email: &str, list: &str) -> Result<(), Error> {
        if let Some(member) = self.member(email, list).await? {
            self.api.unsubscribe_subscriber(&member.uuid).await?;
        }
        Ok(())
    }

    async fn delete(&self, email: &str, list: &str) -> Result<(), Error> {
        if let Some(member) = self.member(email, list).await? {
            self.api.delete_subscriber(&member.uuid).await?;
        }
        Ok(())
    }

    async fn get_member(&self, email: &str, list: &str) -> Result<Option<Value>, Error> {
        self.member(email, list)
            .await?
            .map(serde_json::to_value)
            .transpose()
            .map_err(Into::into)
    }

    async fn is_subscribed(&self, email: &str, list: &str) -> Result<bool, Error> {
        Ok(self
            .member(email, list)
            .await?
            .is_some_and(|member| member.is_subscribed()))
    }

    fn mailcoach(&self) -> Option<&Mailcoach> {
        Some(&self.api)
    }
}

#[derive(Debug, Clone, Copy)]
enum Provider {
    Mailchimp,
    MailerLite,
    Brevo,
}

/// Mailchimp, MailerLite, and Brevo using Laravel's HTTP client and fakes.
#[derive(Clone)]
pub struct HttpDriver {
    config: Config,
    provider: Provider,
    base: Url,
    api: PendingRequest,
}

impl fmt::Debug for HttpDriver {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HttpDriver")
            .field("provider", &self.provider)
            .finish_non_exhaustive()
    }
}

impl HttpDriver {
    /// Build the HTTP driver selected by `config.driver`.
    pub fn new(config: Config) -> Result<Self, Error> {
        let arguments = &config.driver_arguments;
        let provider = match config.driver.as_str() {
            "mailchimp" => Provider::Mailchimp,
            "mailerlite" => Provider::MailerLite,
            "brevo" => Provider::Brevo,
            _ => {
                return Err(Error::Configuration(
                    "expected mailchimp, mailerlite, or brevo".into(),
                ));
            }
        };
        if arguments.timeout.is_zero() || arguments.api_key.trim().is_empty() {
            return Err(Error::Configuration(
                "API key and positive timeout are required".into(),
            ));
        }
        let endpoint = if let Some(endpoint) = &arguments.endpoint {
            endpoint.clone()
        } else {
            match provider {
                Provider::MailerLite => "https://connect.mailerlite.com/api".into(),
                Provider::Brevo => "https://api.brevo.com/v3".into(),
                Provider::Mailchimp => {
                    let region = arguments
                        .api_key
                        .rsplit_once('-')
                        .map(|(_, region)| region)
                        .filter(|region| {
                            !region.is_empty()
                                && region.bytes().all(|byte| byte.is_ascii_alphanumeric())
                        })
                        .ok_or_else(|| {
                            Error::Configuration(
                                "Mailchimp API key needs its data-center suffix, or set endpoint"
                                    .into(),
                            )
                        })?;
                    format!("https://{region}.api.mailchimp.com/3.0")
                }
            }
        };
        let base = Url::parse(&format!("{}/", endpoint.trim_end_matches('/')))
            .map_err(|_| Error::Configuration("invalid HTTP endpoint".into()))?;
        if !matches!(base.scheme(), "http" | "https")
            || base.host_str().is_none()
            || !base.username().is_empty()
            || base.password().is_some()
            || base.query().is_some()
            || base.fragment().is_some()
        {
            return Err(Error::Configuration(
                "endpoint must be an absolute HTTP(S) URL without credentials, query, or fragment"
                    .into(),
            ));
        }
        let mut api = client::Client::new()
            .timeout(arguments.timeout)
            .configure_transport(|transport| {
                transport
                    .redirect(reqwest::redirect::Policy::none())
                    .retry(reqwest::retry::never())
            })
            .base_url(base.as_str())
            .accept_json();
        api = match provider {
            Provider::Mailchimp => api.basic_auth("newsletter", &arguments.api_key),
            Provider::MailerLite => api.token(&arguments.api_key),
            Provider::Brevo => {
                reqwest::header::HeaderValue::from_str(&arguments.api_key)
                    .map_err(|_| Error::Configuration("invalid API key header".into()))?;
                api.header("api-key", &arguments.api_key)
            }
        };
        if let Some(request) = &arguments.request {
            api = request.clone();
        }
        Ok(Self {
            config,
            provider,
            base,
            api,
        })
    }

    fn url(&self, segments: &[&str]) -> Result<String, Error> {
        if segments
            .iter()
            .any(|segment| segment.is_empty() || matches!(*segment, "." | ".."))
        {
            return Err(Error::Configuration(
                "API identifiers must not be empty or dot segments".into(),
            ));
        }
        let mut url = self.base.clone();
        url.path_segments_mut()
            .map_err(|()| Error::Configuration("invalid HTTP endpoint".into()))?
            .pop_if_empty()
            .extend(segments);
        Ok(url.into())
    }

    async fn send(
        &self,
        method: Method,
        segments: &[&str],
        body: Option<Value>,
    ) -> Result<Option<Value>, Error> {
        let mut request = self.api.request(method.clone(), self.url(segments)?);
        if let Some(body) = body {
            request = request.json(body);
        }
        let response = request.await?;
        if response.status() == 404 && method == Method::GET {
            return Ok(None);
        }
        if !response.successful() {
            return Err(Error::Api {
                status: response.status().as_u16(),
                body: response.text().into_owned(),
            });
        }
        if response.bytes().is_empty() {
            return Ok(Some(Value::Null));
        }
        Ok(Some(response.json()?))
    }

    fn list_id(&self, list: &str) -> Result<&str, Error> {
        let id = &self.config.find_list(list)?.id;
        if matches!(self.provider, Provider::Brevo)
            && id.parse::<u64>().ok().is_none_or(|id| id == 0)
        {
            return Err(Error::Configuration(
                "Brevo list id must be a positive integer".into(),
            ));
        }
        Ok(id)
    }

    async fn create(
        &self,
        email: &str,
        properties: Value,
        list: &str,
        options: Value,
        update: bool,
    ) -> Result<Value, Error> {
        let properties = Value::Object(object(properties)?);
        let id = self.list_id(list)?;
        let options = object(options)?;
        match self.provider {
            Provider::Mailchimp => {
                let mut body = object(
                    json!({"email_address": email, "status": "subscribed", "email_type": "html"}),
                )?;
                if properties
                    .as_object()
                    .is_some_and(|fields| !fields.is_empty())
                {
                    body.insert("merge_fields".into(), properties);
                }
                body.extend(options);
                let mut path = vec!["lists", id, "members"];
                let hash = format!("{:x}", md5::compute(email.to_lowercase()));
                if update {
                    path.push(&hash);
                }
                required(
                    self.send(
                        if update { Method::PUT } else { Method::POST },
                        &path,
                        Some(body.into()),
                    )
                    .await?,
                )
            }
            Provider::MailerLite => {
                let mut body =
                    object(json!({"email": email, "groups": [id], "fields": properties}))?;
                body.extend(options);
                let response = required(
                    self.send(Method::POST, &["subscribers"], Some(body.into()))
                        .await?,
                )?;
                resource(response)
            }
            Provider::Brevo => {
                let mut body = options;
                body.extend(object(json!({"email": email, "attributes": properties, "listIds": [id.parse::<u64>().map_err(|_| Error::Configuration("invalid Brevo list id".into()))?], "updateEnabled": update}))?);
                self.send(Method::POST, &["contacts"], Some(body.into()))
                    .await?;
                required(self.send(Method::GET, &["contacts", email], None).await?)
            }
        }
    }

    /// List Mailchimp members with pagination, filters, and other query parameters.
    pub async fn get_members(&self, list: &str, parameters: Value) -> Result<Value, Error> {
        if !matches!(self.provider, Provider::Mailchimp) {
            return Err(Error::Configuration(
                "get_members is only available for Mailchimp".into(),
            ));
        }
        object(parameters.clone())?;
        let response = self
            .api
            .get(self.url(&["lists", self.list_id(list)?, "members"])?)
            .query(parameters)
            .await?;
        if !response.successful() {
            return Err(Error::Api {
                status: response.status().as_u16(),
                body: response.text().into_owned(),
            });
        }
        Ok(response.json()?)
    }
}

#[async_trait]
impl Driver for HttpDriver {
    async fn subscribe_pending(
        &self,
        email: &str,
        properties: Value,
        list: &str,
        options: Value,
    ) -> Result<Value, Error> {
        if !matches!(self.provider, Provider::Mailchimp) {
            return Err(Error::Configuration(
                "subscribe_pending requires the Mailchimp driver".into(),
            ));
        }
        let mut options = object(options)?;
        options.insert("status".into(), json!("pending"));
        self.subscribe(email, properties, list, options.into())
            .await
    }

    async fn get_members(&self, list: &str, parameters: Value) -> Result<Value, Error> {
        HttpDriver::get_members(self, list, parameters).await
    }

    async fn subscribe(
        &self,
        email: &str,
        properties: Value,
        list: &str,
        options: Value,
    ) -> Result<Value, Error> {
        self.create(email, properties, list, options, false).await
    }
    async fn subscribe_or_update(
        &self,
        email: &str,
        properties: Value,
        list: &str,
        options: Value,
    ) -> Result<Value, Error> {
        self.create(email, properties, list, options, true).await
    }
    async fn get_member(&self, email: &str, list: &str) -> Result<Option<Value>, Error> {
        let id = self.list_id(list)?;
        match self.provider {
            Provider::Mailchimp => {
                let hash = format!("{:x}", md5::compute(email.to_lowercase()));
                let member = self
                    .send(Method::GET, &["lists", id, "members", &hash], None)
                    .await?;
                match member {
                    Some(member)
                        if member["email_address"]
                            .as_str()
                            .is_some_and(|address| address.eq_ignore_ascii_case(email)) =>
                    {
                        Ok(Some(member))
                    }
                    Some(_) => Err(Error::Response(
                        "Mailchimp returned a different or missing email_address".into(),
                    )),
                    None => Ok(None),
                }
            }
            Provider::MailerLite => {
                let Some(response) = self
                    .send(Method::GET, &["subscribers", email], None)
                    .await?
                else {
                    return Ok(None);
                };
                let member = resource(response)?;
                let groups = member["groups"]
                    .as_array()
                    .ok_or_else(|| Error::Response("MailerLite response needs groups".into()))?;
                Ok(groups
                    .iter()
                    .any(|group| {
                        group["id"].as_str() == Some(id)
                            || group["id"]
                                .as_u64()
                                .is_some_and(|group| group.to_string() == id)
                    })
                    .then_some(member))
            }
            Provider::Brevo => {
                let Some(member) = self.send(Method::GET, &["contacts", email], None).await? else {
                    return Ok(None);
                };
                let lists = member["listIds"]
                    .as_array()
                    .ok_or_else(|| Error::Response("Brevo response needs listIds".into()))?;
                Ok(lists
                    .iter()
                    .any(|list| list.as_u64() == id.parse::<u64>().ok())
                    .then_some(member))
            }
        }
    }
    async fn unsubscribe(&self, email: &str, list: &str) -> Result<(), Error> {
        match self.provider {
            Provider::Mailchimp => {
                let hash = format!("{:x}", md5::compute(email.to_lowercase()));
                self.send(
                    Method::PATCH,
                    &["lists", self.list_id(list)?, "members", &hash],
                    Some(json!({"status": "unsubscribed"})),
                )
                .await?;
            }
            Provider::MailerLite => {
                let Some(member) = self.get_member(email, list).await? else {
                    return Ok(());
                };
                if list.is_empty() {
                    self.create(
                        email,
                        json!({}),
                        list,
                        json!({"status": "unsubscribed"}),
                        true,
                    )
                    .await?;
                } else {
                    let subscriber_id = member["id"].as_str().ok_or_else(|| {
                        Error::Response("MailerLite response needs subscriber id".into())
                    })?;
                    self.send(
                        Method::DELETE,
                        &["groups", self.list_id(list)?, "subscribers", subscriber_id],
                        None,
                    )
                    .await?;
                }
            }
            Provider::Brevo => {
                let response = required(
                    self.send(
                        Method::POST,
                        &[
                            "contacts",
                            "lists",
                            self.list_id(list)?,
                            "contacts",
                            "remove",
                        ],
                        Some(json!({"emails": [email]})),
                    )
                    .await?,
                )?;
                if response["contacts"]["failure"]
                    .as_array()
                    .is_some_and(|failures| !failures.is_empty())
                {
                    return Err(Error::Response(
                        "Brevo could not remove the contact from the list".into(),
                    ));
                }
                required(self.send(Method::GET, &["contacts", email], None).await?)?;
            }
        }
        Ok(())
    }
    async fn delete(&self, email: &str, list: &str) -> Result<(), Error> {
        match self.provider {
            Provider::Mailchimp => {
                let hash = format!("{:x}", md5::compute(email.to_lowercase()));
                self.send(
                    Method::DELETE,
                    &["lists", self.list_id(list)?, "members", &hash],
                    None,
                )
                .await?;
            }
            Provider::MailerLite => {
                if let Some(member) = self.get_member(email, list).await? {
                    let id = member["id"].as_str().ok_or_else(|| {
                        Error::Response("MailerLite response needs subscriber id".into())
                    })?;
                    self.send(Method::DELETE, &["subscribers", id], None)
                        .await?;
                }
            }
            Provider::Brevo => {
                self.send(Method::DELETE, &["contacts", email], None)
                    .await?;
            }
        }
        Ok(())
    }
    async fn is_subscribed(&self, email: &str, list: &str) -> Result<bool, Error> {
        let Some(member) = self.get_member(email, list).await? else {
            return Ok(false);
        };
        Ok(match self.provider {
            Provider::Mailchimp => member["status"] == "subscribed",
            Provider::MailerLite => member["status"] == "active",
            Provider::Brevo => {
                let list_id = self.list_id(list)?.parse::<u64>().map_err(|_| {
                    Error::Configuration("Brevo list id must be a positive integer".into())
                })?;
                member["emailBlacklisted"] != true
                    && !member["listUnsubscribed"]
                        .as_array()
                        .is_some_and(|lists| lists.iter().any(|id| id.as_u64() == Some(list_id)))
            }
        })
    }
    fn api(&self) -> Option<&PendingRequest> {
        Some(&self.api)
    }
}

/// No-op driver for local development. Logging records method names, never personal data.
#[derive(Debug, Clone, Copy, Default)]
pub struct NullDriver {
    /// Emit a debug message for each operation.
    pub log_calls: bool,
}

impl NullDriver {
    fn log(&self, operation: &str) {
        if self.log_calls {
            tracing::debug!(target: "spatie_newsletter", operation, "Newsletter call suppressed");
        }
    }
}

#[async_trait]
impl Driver for NullDriver {
    async fn subscribe_pending(
        &self,
        _: &str,
        _: Value,
        _: &str,
        _: Value,
    ) -> Result<Value, Error> {
        self.log("subscribe_pending");
        Ok(Value::Null)
    }
    async fn get_members(&self, _: &str, _: Value) -> Result<Value, Error> {
        self.log("get_members");
        Ok(json!({"members": []}))
    }
    async fn subscribe(&self, _: &str, _: Value, _: &str, _: Value) -> Result<Value, Error> {
        self.log("subscribe");
        Ok(Value::Null)
    }
    async fn subscribe_or_update(
        &self,
        _: &str,
        _: Value,
        _: &str,
        _: Value,
    ) -> Result<Value, Error> {
        self.log("subscribe_or_update");
        Ok(Value::Null)
    }
    async fn unsubscribe(&self, _: &str, _: &str) -> Result<(), Error> {
        self.log("unsubscribe");
        Ok(())
    }
    async fn delete(&self, _: &str, _: &str) -> Result<(), Error> {
        self.log("delete");
        Ok(())
    }
    async fn get_member(&self, _: &str, _: &str) -> Result<Option<Value>, Error> {
        self.log("get_member");
        Ok(None)
    }
    async fn is_subscribed(&self, _: &str, _: &str) -> Result<bool, Error> {
        self.log("is_subscribed");
        Ok(false)
    }
}

fn object(value: Value) -> Result<Map<String, Value>, Error> {
    match value {
        Value::Object(object) => Ok(object),
        _ => Err(Error::Configuration(
            "properties and options must be JSON objects".into(),
        )),
    }
}

fn required(value: Option<Value>) -> Result<Value, Error> {
    value.ok_or_else(|| Error::Response("the member disappeared during the operation".into()))
}

fn resource(response: Value) -> Result<Value, Error> {
    response
        .get("data")
        .filter(|data| data.is_object())
        .cloned()
        .ok_or_else(|| Error::Response("expected a data object".into()))
}
