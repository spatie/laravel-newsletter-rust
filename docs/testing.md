---
title: Testing
weight: 6
---

Register the provider and use test credentials and list IDs in your application's testing configuration. No real API keys are needed.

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
    newsletter.subscribe("reader@example.com").await.unwrap();

    http.assert_sent(|request| request.data()["email"] == "reader@example.com");
}
```

Fakes are isolated per application and also intercept the Mailcoach SDK's Laravel transport.

To disable subscription operations altogether, replace the container service with `Newsletter::new(NullDriver::default())` through `with_services` or `app.swap`.
