---
title: Custom drivers
weight: 5
---

Implement the async `Driver` trait to integrate another email service. It exposes subscription, update, unsubscribe, delete, lookup, and subscription-state methods. `has_member` has a default implementation using `get_member`.

Use `#[async_trait::async_trait]` on your implementation. Methods return `Result`; a missing member is `Ok(None)`, not an error. The list argument is empty when the caller hasn't selected a list, so your driver can preserve the distinction between a default and an explicit list. `Config::find_list` resolves either form.

Construct your driver in `with_config` using the final settings and store it in `Config.custom_driver`, or replace the whole service in `with_services`. For example, an application can disable subscription calls with the included null driver:

```rust
# use laravel::{Application, config::Env};
use spatie_newsletter::{Newsletter, NullDriver, service_provider};

let app = Application::configure()
#   .replace_env(Env::default())
    .with_providers(|providers| {
        providers.add(service_provider());
    })
    .with_services(|services| {
        services.instance(Newsletter::new(NullDriver::default()));
    })
    .create();
# let _ = app;
```

For configuration-based replacement:

```rust
# use laravel::{Application, config::Env};
use std::sync::Arc;
use spatie_newsletter::{Config, NullDriver, service_provider};

let app = Application::configure()
#   .replace_env(Env::default())
    .with_providers(|providers| {
        providers.add(service_provider());
    })
    .with_config(|config, _| {
        let newsletter = config.section_mut::<Config>();
        newsletter.custom_driver = Some(Arc::new(NullDriver::default()));
    })
    .create();
# assert!(app.config().section::<Config>().custom_driver.is_some());
```

Replace `NullDriver` with your own implementation. A custom driver can accept a cloned `Config`, an application-owned client, or any other dependency in its constructor. Arbitrary per-list properties live in `NewsletterList.properties`; driver-wide properties live in `DriverArguments.options`. No subclassing or global mutable registry is required.

Use `Driver::api` or `Driver::mailcoach` when your driver can expose those clients; their defaults return `None`. Use Laravel's HTTP client in custom drivers to keep the same tracing and test-fake integration.
