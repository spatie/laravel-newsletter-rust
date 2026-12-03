---
title: Custom drivers
weight: 5
---

Implement the async `Driver` trait to integrate another email service or change a built-in driver's behavior. You can pass your own client or other dependencies to your driver's constructor.

Add the trait implementation macro to your application:

```sh
cargo add async-trait
```

For example, this driver adds a `website` tag to Mailcoach subscriptions and delegates the other operations to the built-in driver:

```rust
# #[tokio::main]
# async fn main() -> Result<(), spatie_newsletter::Error> {
use async_trait::async_trait;
use serde_json::{Value, json};
use spatie_newsletter::{Config, Driver, Error, MailcoachDriver, Newsletter};

#[derive(Debug)]
struct WebsiteDriver(MailcoachDriver);

#[async_trait]
impl Driver for WebsiteDriver {
    async fn subscribe(
        &self, email: &str, attributes: Value, list: &str, mut options: Value,
    ) -> Result<Value, Error> {
        options["tags"] = json!(["website"]);
        self.0.subscribe(email, attributes, list, options).await
    }

    async fn subscribe_or_update(
        &self, email: &str, attributes: Value, list: &str, mut options: Value,
    ) -> Result<Value, Error> {
        options["tags"] = json!(["website"]);
        self.0.subscribe_or_update(email, attributes, list, options).await
    }

    async fn unsubscribe(&self, email: &str, list: &str) -> Result<(), Error> {
        self.0.unsubscribe(email, list).await
    }

    async fn delete(&self, email: &str, list: &str) -> Result<(), Error> {
        self.0.delete(email, list).await
    }

    async fn get_member(&self, email: &str, list: &str) -> Result<Option<Value>, Error> {
        self.0.get_member(email, list).await
    }

    async fn is_subscribed(&self, email: &str, list: &str) -> Result<bool, Error> {
        self.0.is_subscribed(email, list).await
    }

    fn mailcoach(&self) -> Option<&spatie_newsletter::Mailcoach> {
        self.0.mailcoach()
    }
}

let app = laravel::Application::configure()
#   .for_testing(env!("CARGO_MANIFEST_DIR"))
#   .with_env("NEWSLETTER_API_KEY", "test-key")
#   .with_env("NEWSLETTER_ENDPOINT", "https://newsletter.test")
#   .with_env("NEWSLETTER_LIST_ID", "list-uuid")
    .with_providers(|providers| {
        providers.add(spatie_newsletter::service_provider());
    })
    .with_services(|services| {
        services.singleton(async |app| {
            let config = app.config().section::<Config>().clone();
            Ok(Newsletter::new(WebsiteDriver(MailcoachDriver::new(config)?)))
        });
    })
    .create();
# app.scope(async || {
#     let http = laravel::http::client::fake()
#         .with("newsletter.test/api/email-lists/list-uuid/subscribers", json!({
#             "data": {"uuid": "member-uuid", "email_list_uuid": "list-uuid", "email": "reader@example.com"}
#         }))
#         .prevent_stray_requests();
#     let newsletter = app.resolve::<Newsletter>().await;
#     newsletter.subscribe("reader@example.com").await?;
#     http.assert_sent(|request| request.data()["tags"] == json!(["website"])
#         && request.data()["email"] == "reader@example.com");
#     http.assert_sent_count(1);
#     Ok::<(), Error>(())
# }).await?;
# Ok(())
# }
```

This example replaces any `tags` supplied by the caller. Fill in your Mailcoach configuration as described in [installation and setup](installation-and-setup.md).

Place a custom driver in `src/support/` and register the service in `src/app.rs`. Replacing the container service also replaces the service registered by the package provider. Alternatively, construct your driver in `with_config` and set `Config.custom_driver` to `Some(Arc::new(driver))` to keep the package's service registration.

### Implementing another service

Use Laravel's HTTP client so requests work with the application's HTTP fakes. Return `Ok(None)` for a missing member and an `Error` for failed requests. `has_member` uses `get_member` by default; override it if your service has a dedicated membership endpoint.

The `list` argument is empty when no list was explicitly selected. `Config::find_list(list)` resolves the selected or default list. Per-list settings can be stored in `NewsletterList.properties`, and driver-wide settings in `DriverArguments.options`.

Only implement `subscribe_pending` when the service supports confirmation requests; the default returns an error rather than silently subscribing. `get_members` also returns an error unless implemented. Override `api` or `mailcoach` if your driver exposes those clients; their defaults return `None`.

### Customizing the transport

For Mailchimp, MailerLite, and Brevo, `Config.driver_arguments.request` can replace the authenticated HTTP request template. Supply authentication, headers, timeout, and transport policy on your replacement; requests still use the configured endpoint.

For Mailcoach, construct `MailcoachDriver::with_api(config, api)` with your SDK client. Use the SDK's Laravel transport to keep HTTP fakes working.

Built-in transports disable redirects and automatic retries to avoid forwarding credentials or repeating mutations. A custom transport owns those decisions. Do not log raw requests or response bodies; Brevo's custom `api-key` header and subscriber data can contain secrets or personal data.
