//! The package participates in Laravel's real provider and request lifecycle.

use std::sync::Arc;

use async_trait::async_trait;
use laravel::{
    container::Inject, foundation::ApplicationBuilder, http::client, testing::prelude::*,
};
use serde_json::{Value, json};
use spatie_newsletter::{
    Config, Driver, Error, Newsletter, NewsletterList, NullDriver, service_provider,
};

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(service_provider());
        })
        .with_routing(|routing, _| {
            routing.web(|routes| {
                routes.get(
                    "/subscribe",
                    async |newsletter: Inject<Newsletter>| -> laravel::Result<String> {
                        Ok(newsletter
                            .subscribe_with_attributes(
                                "rincewind@discworld.com",
                                json!({"first_name": "Rince"}),
                            )
                            .await?
                            .to_string())
                    },
                );
            });
        })
}

#[laravel::test]
async fn environment_configuration_reaches_the_injected_driver() {
    let app = configure()
        .with_env("NEWSLETTER_DRIVER", "mailchimp")
        .with_env("NEWSLETTER_API_KEY", "test-us9")
        .with_env("NEWSLETTER_LIST_ID", "primary")
        .create();
    app.scope(async || {
        let http = client::fake()
            .with(
                "us9.api.mailchimp.com/3.0/lists/primary/members",
                json!({"id": "new-member"}),
            )
            .prevent_stray_requests();

        app.get("/subscribe")
            .await
            .assert_ok()
            .assert_see("new-member");
        http.assert_sent(|request| {
            request.data()["merge_fields"]["first_name"] == "Rince"
                && request.data()["email_address"] == "rincewind@discworld.com"
        });
    })
    .await;
}

#[laravel::test]
async fn application_configuration_overrides_package_environment_defaults() {
    let app = configure()
        .with_env("NEWSLETTER_DRIVER", "mailchimp")
        .with_config(|config, _| {
            config.section_mut::<Config>().driver = "null".into();
        })
        .create();
    app.scope(async || {
        let http = client::fake().prevent_stray_requests();

        app.get("/subscribe").await.assert_ok().assert_see("null");
        http.assert_nothing_sent();
    })
    .await;
}

#[laravel::test]
async fn application_services_replace_the_package_singleton() {
    let app = configure()
        .with_services(|services| {
            services.instance(Newsletter::new(NullDriver::default()));
        })
        .create();
    app.scope(async || {
        let http = client::fake().prevent_stray_requests();

        app.get("/subscribe").await.assert_ok().assert_see("null");
        http.assert_nothing_sent();
    })
    .await;
}

#[laravel::test]
async fn custom_drivers_receive_arbitrary_list_and_driver_configuration() {
    let app = configure()
        .with_config(|config, _| {
            let settings = config.section_mut::<Config>();
            settings
                .lists
                .insert("authors".into(), NewsletterList::new("writer-list"));
            settings
                .lists
                .get_mut("authors")
                .unwrap()
                .properties
                .insert("segment".into(), json!(42));
            settings
                .driver_arguments
                .options
                .insert("tenant".into(), json!("discworld"));
            settings.custom_driver = Some(Arc::new(CustomDriver(settings.clone())));
        })
        .create();
    app.scope(async || {
        let http = client::fake().prevent_stray_requests();

        app.get("/subscribe")
            .await
            .assert_ok()
            .assert_see("discworld:writer-list:42");
        http.assert_nothing_sent();
    })
    .await;
}

#[derive(Debug)]
struct CustomDriver(Config);

#[async_trait]
impl Driver for CustomDriver {
    async fn subscribe(&self, _: &str, _: Value, _: &str, _: Value) -> Result<Value, Error> {
        Ok(json!(format!(
            "{}:{}:{}",
            self.0.driver_arguments.options["tenant"].as_str().unwrap(),
            self.0.find_list("authors")?.id,
            self.0.find_list("authors")?.properties["segment"]
        )))
    }
    async fn subscribe_or_update(
        &self,
        email: &str,
        properties: Value,
        list: &str,
        options: Value,
    ) -> Result<Value, Error> {
        self.subscribe(email, properties, list, options).await
    }
    async fn unsubscribe(&self, _: &str, _: &str) -> Result<(), Error> {
        Ok(())
    }
    async fn delete(&self, _: &str, _: &str) -> Result<(), Error> {
        Ok(())
    }
    async fn get_member(&self, _: &str, _: &str) -> Result<Option<Value>, Error> {
        Ok(None)
    }
    async fn is_subscribed(&self, _: &str, _: &str) -> Result<bool, Error> {
        Ok(false)
    }
}

#[test]
fn lists_preserve_defaults_properties_and_missing_list_errors() {
    let mut config = Config::default();
    config
        .lists
        .insert("subscribers".into(), NewsletterList::new("one"));
    config
        .lists
        .insert("authors".into(), NewsletterList::new("two"));
    assert_eq!(config.find_list("").unwrap().id, "one");
    assert_eq!(config.find_list("authors").unwrap().id, "two");
    assert!(
        matches!(config.find_list("missing"), Err(Error::UnknownList(name)) if name == "missing")
    );
    config.default_list_name = "missing-default".into();
    assert!(
        matches!(config.find_list(""), Err(Error::UnknownList(name)) if name == "missing-default")
    );
}

#[test]
fn credentials_and_custom_transport_are_not_exposed_by_debug() {
    let mut config = Config::default();
    config.driver_arguments.api_key = "secret-marker".into();
    config.driver_arguments.endpoint = Some("https://user:password@example.com".into());
    config
        .driver_arguments
        .options
        .insert("token".into(), json!("another-secret"));
    let debug = format!("{config:?}");
    assert!(
        !debug.contains("secret-marker")
            && !debug.contains("password")
            && !debug.contains("another-secret")
    );
}
