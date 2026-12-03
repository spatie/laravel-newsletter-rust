---
title: Testing
weight: 6
---

Every built-in driver uses Laravel's HTTP client, so tests can fake responses without contacting an email service. Keep the fake handle alive and reject stray requests:

```rust,no_run
use laravel::{http::client, testing::prelude::*};
use serde_json::json;
use spatie_newsletter::Newsletter;

#[laravel::test]
async fn subscribes_a_reader(app: Application) {
    let http = client::fake()
        .with("your-mailcoach.app/api/email-lists/*/subscribers", json!({
            "data": {
                "uuid": "subscriber-uuid",
                "email_list_uuid": "list-uuid",
                "email": "reader@example.com",
            }
        }))
        .prevent_stray_requests();

    let newsletter = app.resolve::<Newsletter>().await;
    newsletter.subscribe("reader@example.com", json!({})).await.unwrap();

    http.assert_sent(|request| request.data()["email"] == "reader@example.com");
}
```

Register the provider and use test credentials and list IDs in your application's testing configuration. Fakes are isolated per application and also intercept the SDK's Laravel transport. No real API keys are needed.

To disable subscription operations altogether, replace the container service with `Newsletter::new(NullDriver::default())` through `with_services` or `app.swap`.

Run the package checks:

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked --all-targets --all-features
cargo test --locked --doc --all-features
cargo doc --locked --no-deps --all-features
cargo package --locked --features laravel/database-sqlite
cargo audit
```

Set `RUSTFLAGS=-D warnings` and `RUSTDOCFLAGS=-D warnings` in CI. The SQLite feature is only needed to verify Laravel in the package archive; the library performs no database queries. Development tests enable SQLite without forcing it on consumers.

CI covers stable Rust on Linux, macOS, and Windows, Rust 1.99.0, and Laravel Rust 0.1.0 and the newest release. The suite fakes every driver, successful and failed mutations, missing members, subscription states, option precedence, named lists, custom drivers, provider overrides, and URL encoding. Service credentials are never used.

README and guide Rust examples are compiled by rustdoc. Self-contained configuration examples execute. Examples requiring a configured application or remote service use `no_run`; their HTTP behavior is covered by the integration suite.
