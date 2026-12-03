//! Requests and subscription behavior against Laravel's isolated HTTP fake.

use laravel::{
    http::{Method, client},
    testing::prelude::*,
};
use serde_json::{Value, json};
use spatie_newsletter::{Config, DriverArguments, Error, Newsletter, NewsletterList};

fn create() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .create()
}

fn config(driver: &str) -> Config {
    Config {
        driver: driver.into(),
        driver_arguments: DriverArguments {
            api_key: "test-us7".into(),
            endpoint: Some("https://newsletter.test/api".into()),
            ..DriverArguments::default()
        },
        lists: [
            ("subscribers".into(), NewsletterList::new("42")),
            ("authors".into(), NewsletterList::new("73")),
        ]
        .into(),
        ..Config::default()
    }
}

fn newsletter(driver: &str) -> Newsletter {
    Newsletter::from_config(&config(driver)).unwrap()
}

fn subscriber() -> Value {
    json!({"uuid": "subscriber-uuid", "email_list_uuid": "42", "email": "jane+tag@example.com", "first_name": "Jane", "subscribed_at": "2026-01-01", "unsubscribed_at": null})
}

fn page(members: Vec<Value>) -> Value {
    json!({"data": members, "links": {}, "meta": {"current_page": 1, "total": 1}})
}

#[laravel::test(app = create)]
async fn email_only_subscriptions_preserve_list_selection_and_confirmation(_app: Application) {
    let http = client::fake()
        .with(
            "newsletter.test/api/lists/*/members",
            json!({"id": "created"}),
        )
        .prevent_stray_requests();
    let service = newsletter("mailchimp");

    service
        .list("authors")
        .subscribe_pending("pending@example.com")
        .await
        .unwrap();
    service.subscribe("reader@example.com").await.unwrap();
    service
        .list("authors")
        .subscribe_pending_with_attributes("author@example.com", json!({"FNAME": "Agnes"}))
        .await
        .unwrap();

    http.assert_sent(|request| {
        request.url().ends_with("lists/73/members")
            && request.data()
                == json!({"email_address": "pending@example.com", "status": "pending", "email_type": "html"})
    });
    http.assert_sent(|request| {
        request.url().ends_with("lists/42/members")
            && request.data()
                == json!({"email_address": "reader@example.com", "status": "subscribed", "email_type": "html"})
    });
    http.assert_sent(|request| {
        request.url().ends_with("lists/73/members")
            && request.data() == json!({"email_address": "author@example.com", "status": "pending", "email_type": "html", "merge_fields": {"FNAME": "Agnes"}})
    });
    http.assert_sent_count(3);
}

#[laravel::test(app = create)]
async fn mailchimp_subscribes_with_merge_fields_options_and_default_list(_app: Application) {
    let http = client::fake()
        .with(
            "newsletter.test/api/lists/42/members",
            json!({"id": "created"}),
        )
        .prevent_stray_requests();
    let member = newsletter("mailchimp")
        .subscribe_with_options(
            "Jane@example.com",
            json!({"FNAME": "Jane"}),
            json!({"interests": {"writing": true}, "email_type": "text"}),
        )
        .await
        .unwrap();
    assert_eq!(member["id"], "created");
    http.assert_sent(|request| request.method() == Method::POST && request.data() == json!({"email_address": "Jane@example.com", "status": "subscribed", "email_type": "text", "merge_fields": {"FNAME": "Jane"}, "interests": {"writing": true}}) && request.has_header("authorization", "Basic bmV3c2xldHRlcjp0ZXN0LXVzNw=="));
}

#[laravel::test(app = create)]
async fn mailchimp_upsert_hashes_lowercase_email_and_uses_named_list(_app: Application) {
    let http = client::fake()
        .with(
            "newsletter.test/api/lists/73/members/55502f40dc8b7c769880b10874abc9d0",
            json!({"id": "updated"}),
        )
        .prevent_stray_requests();
    let service = newsletter("mailchimp");
    assert_eq!(
        service
            .list("authors")
            .subscribe_or_update("TEST@example.com")
            .await
            .unwrap()["id"],
        "updated"
    );
    http.assert_sent(|request| {
        request.method() == Method::PUT && request.data()["merge_fields"].is_null()
    });
}

#[laravel::test(app = create)]
async fn mailchimp_pending_and_unsubscribe_keep_subscription_states_distinct(_app: Application) {
    let http = client::fake()
        .with(
            "newsletter.test/api/lists/42/members*",
            json!({"status": "pending"}),
        )
        .prevent_stray_requests();
    let service = newsletter("mailchimp");
    service
        .subscribe_pending_with_options(
            "test@example.com",
            json!({}),
            json!({"status": "subscribed", "language": "nl"}),
        )
        .await
        .unwrap();
    service.unsubscribe("test@example.com").await.unwrap();
    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.data()["status"] == "pending"
            && request.data()["language"] == "nl"
    });
    http.assert_sent(|request| {
        request.method() == Method::PATCH && request.data() == json!({"status": "unsubscribed"})
    });
}

#[laravel::test(app = create)]
async fn mailchimp_deletes_without_unsubscribing(_app: Application) {
    let http = client::fake()
        .with("newsletter.test/api/lists/42/members/*", 204)
        .prevent_stray_requests();
    newsletter("mailchimp")
        .delete("test@example.com")
        .await
        .unwrap();
    http.assert_sent(|request| {
        request.method() == Method::DELETE
            && request.url().ends_with("55502f40dc8b7c769880b10874abc9d0")
    });
}

#[laravel::test(app = create)]
async fn mailchimp_membership_is_case_insensitive_but_subscription_requires_subscribed(
    _app: Application,
) {
    let http = client::fake()
        .with(
            "newsletter.test/api/lists/42/members/*",
            json!({"email_address": "TEST@example.com", "status": "pending"}),
        )
        .prevent_stray_requests();
    let service = newsletter("mailchimp");
    assert!(service.has_member("test@example.com").await.unwrap());
    assert!(!service.is_subscribed("test@example.com").await.unwrap());
    http.assert_sent_count(2);
}

#[laravel::test(app = create)]
async fn mailchimp_lists_members_with_query_parameters(_app: Application) {
    let http = client::fake()
        .with(
            "newsletter.test/api/lists/73/members*",
            json!({"members": [], "total_items": 0}),
        )
        .prevent_stray_requests();
    let response = newsletter("mailchimp")
        .list("authors")
        .get_members(json!({"offset": 12, "count": 3, "status": "pending"}))
        .await
        .unwrap();
    assert_eq!(response["total_items"], 0);
    http.assert_sent(|request| {
        request.url().contains("offset=12")
            && request.url().contains("count=3")
            && request.url().contains("status=pending")
    });
}

#[laravel::test(app = create)]
async fn mailerlite_creates_or_updates_with_group_fields_and_option_overrides(_app: Application) {
    let http = client::fake()
        .with(
            "newsletter.test/api/subscribers",
            json!({"data": {"id": "member-9", "status": "active"}}),
        )
        .prevent_stray_requests();
    let service = newsletter("mailerlite").list("authors");
    assert_eq!(
        service
            .subscribe_with_attributes("jane@example.com", json!({"name": "Jane"}))
            .await
            .unwrap()["id"],
        "member-9"
    );
    service
        .subscribe_or_update_with_options(
            "jane@example.com",
            json!({}),
            json!({"groups": ["extra"], "status": "unconfirmed"}),
        )
        .await
        .unwrap();
    http.assert_sent(|request| request.has_header("authorization", "Bearer test-us7") && request.data() == json!({"email": "jane@example.com", "groups": ["73"], "fields": {"name": "Jane"}}));
    http.assert_sent(|request| {
        request.data()["groups"] == json!(["extra"]) && request.data()["status"] == "unconfirmed"
    });
}

#[laravel::test(app = create)]
async fn mailerlite_membership_requires_the_selected_group(_app: Application) {
    let http = client::fake()
        .with(
            "newsletter.test/api/subscribers/*",
            json!({"data": {"id": "9", "status": "active", "groups": [{"id": "42"}]}}),
        )
        .prevent_stray_requests();
    let service = newsletter("mailerlite");
    assert!(service.is_subscribed("jane@example.com").await.unwrap());
    assert!(
        !service
            .list("authors")
            .has_member("jane@example.com")
            .await
            .unwrap()
    );
    http.assert_sent_count(2);
}

#[laravel::test(app = create)]
async fn mailerlite_explicit_list_unsubscribe_removes_only_the_group(_app: Application) {
    let http = client::fake()
        .with(
            "newsletter.test/api/subscribers/jane*",
            json!({"data": {"id": "9", "groups": [{"id": "73"}]}}),
        )
        .with("newsletter.test/api/groups/73/subscribers/9", 204)
        .prevent_stray_requests();
    newsletter("mailerlite")
        .list("authors")
        .unsubscribe("jane@example.com")
        .await
        .unwrap();
    http.assert_sent(|request| {
        request.method() == Method::DELETE && request.url().ends_with("groups/73/subscribers/9")
    });
    http.assert_sent_count(2);
}

#[laravel::test(app = create)]
async fn mailerlite_default_unsubscribe_marks_the_account_unsubscribed(_app: Application) {
    let http = client::fake()
        .with(
            "newsletter.test/api/subscribers/jane*",
            json!({"data": {"id": "9", "groups": [{"id": "42"}]}}),
        )
        .with(
            "newsletter.test/api/subscribers",
            json!({"data": {"id": "9", "status": "unsubscribed"}}),
        )
        .prevent_stray_requests();
    newsletter("mailerlite")
        .unsubscribe("jane@example.com")
        .await
        .unwrap();
    http.assert_sent(|request| {
        request.method() == Method::POST && request.data()["status"] == "unsubscribed"
    });
    http.assert_not_sent(|request| request.method() == Method::DELETE);
}

#[laravel::test(app = create)]
async fn mailerlite_delete_uses_subscriber_id_not_email(_app: Application) {
    let http = client::fake()
        .with(
            "newsletter.test/api/subscribers/jane*",
            json!({"data": {"id": "9", "groups": [{"id": "42"}]}}),
        )
        .with("newsletter.test/api/subscribers/9", 204)
        .prevent_stray_requests();
    newsletter("mailerlite")
        .delete("jane@example.com")
        .await
        .unwrap();
    http.assert_sent(|request| {
        request.method() == Method::DELETE && request.url().ends_with("subscribers/9")
    });
}

#[laravel::test(app = create)]
async fn brevo_protects_core_fields_and_refreshes_the_contact(_app: Application) {
    let http = client::fake()
        .with(
            "newsletter.test/api/contacts/jane*",
            json!({"id": 8, "listIds": [73], "attributes": {"FIRSTNAME": "Jane"}}),
        )
        .with("newsletter.test/api/contacts", json!({"id": 8}))
        .prevent_stray_requests();
    let service = newsletter("brevo").list("authors");
    assert_eq!(service.subscribe_with_options("jane+tag@example.com", json!({"FIRSTNAME": "Jane"}), json!({"email": "wrong", "attributes": {}, "listIds": [1], "updateEnabled": true, "smsBlacklisted": true})).await.unwrap()["id"], 8);
    http.assert_sent(|request| request.method() == Method::POST && request.has_header("api-key", "test-us7") && request.data() == json!({"email": "jane+tag@example.com", "attributes": {"FIRSTNAME": "Jane"}, "listIds": [73], "updateEnabled": false, "smsBlacklisted": true}));
    http.assert_sent_count(2);
}

#[laravel::test(app = create)]
async fn brevo_update_explicitly_enables_updates_without_clearing_blocklisting(_app: Application) {
    let http = client::fake()
        .with(
            "newsletter.test/api/contacts/jane*",
            json!({"listIds": [42], "emailBlacklisted": true}),
        )
        .with("newsletter.test/api/contacts", 204)
        .prevent_stray_requests();
    newsletter("brevo")
        .subscribe_or_update("jane@example.com")
        .await
        .unwrap();
    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.data()["updateEnabled"] == true
            && request.data().get("emailBlacklisted").is_none()
    });
}

#[laravel::test(app = create)]
async fn brevo_subscription_checks_list_membership_blocklisting_and_list_unsubscribes(
    _app: Application,
) {
    let http = client::fake()
        .with(
            "newsletter.test/api/contacts/*",
            client::sequence()
                .push(json!({"listIds": [42], "emailBlacklisted": false}))
                .push(json!({"listIds": [73], "emailBlacklisted": false}))
                .push(json!({"listIds": [42], "emailBlacklisted": true}))
                .push(json!({"listIds": [42], "listUnsubscribed": [42]})),
        )
        .prevent_stray_requests();
    let mut settings = config("brevo");
    settings
        .lists
        .insert("subscribers".into(), NewsletterList::new("0042"));
    let service = Newsletter::from_config(&settings).unwrap();
    assert!(service.is_subscribed("jane@example.com").await.unwrap());
    assert!(!service.has_member("jane@example.com").await.unwrap());
    assert!(!service.is_subscribed("jane@example.com").await.unwrap());
    assert!(!service.is_subscribed("jane@example.com").await.unwrap());
    http.assert_sent_count(4);
}

#[laravel::test(app = create)]
async fn brevo_unsubscribe_removes_only_one_list_and_delete_is_account_wide(_app: Application) {
    let http = client::fake()
        .with(
            "newsletter.test/api/contacts/lists/73/contacts/remove",
            json!({"contacts": {"success": ["jane@example.com"], "failure": []}}),
        )
        .with(
            "newsletter.test/api/contacts/jane*",
            client::sequence().push(json!({"listIds": [42]})).push(204),
        )
        .prevent_stray_requests();
    let service = newsletter("brevo").list("authors");
    service.unsubscribe("jane@example.com").await.unwrap();
    service
        .list("nonexistent")
        .delete("jane@example.com")
        .await
        .unwrap();
    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.data() == json!({"emails": ["jane@example.com"]})
    });
    http.assert_sent(|request| {
        request.method() == Method::DELETE && request.url().ends_with("contacts/jane@example.com")
    });
}

#[laravel::test(app = create)]
async fn brevo_failed_removal_and_failed_refresh_are_not_success(_app: Application) {
    let http = client::fake()
        .with(
            "newsletter.test/api/contacts/lists/42/contacts/remove",
            json!({"contacts": {"failure": ["jane@example.com"]}}),
        )
        .with("newsletter.test/api/contacts", 201)
        .with("newsletter.test/api/contacts/jane*", 503)
        .prevent_stray_requests();
    let service = newsletter("brevo");
    assert!(matches!(
        service.unsubscribe("jane@example.com").await,
        Err(Error::Response(_))
    ));
    assert!(matches!(
        service.subscribe("jane@example.com").await,
        Err(Error::Api { status: 503, .. })
    ));
    http.assert_sent_count(3);
}

#[laravel::test(app = create)]
async fn mailcoach_uses_the_sdk_laravel_transport_and_preserves_attributes(_app: Application) {
    let http = client::fake()
        .with(
            "newsletter.test/api/email-lists/73/subscribers",
            json!({"data": subscriber()}),
        )
        .prevent_stray_requests();
    let service = newsletter("mailcoach");
    assert!(service.mailcoach().is_some());
    assert_eq!(
        service
            .list("authors")
            .subscribe_with_options(
                "jane+tag@example.com",
                json!({"first_name": "Jane", "email": "wrong"}),
                json!({"tags": ["author"], "email_list_uuid": "wrong", "strict": false})
            )
            .await
            .unwrap()["uuid"],
        "subscriber-uuid"
    );
    http.assert_sent(|request| request.has_header("authorization", "Bearer test-us7"));
    assert_eq!(
        http.sent()[0].data(),
        json!({"email": "jane+tag@example.com", "email_list_uuid": "73", "first_name": "Jane", "tags": ["author"], "strict": false})
    );
}

#[laravel::test(app = create)]
async fn mailcoach_upsert_updates_an_existing_subscriber(_app: Application) {
    let http = client::fake()
        .with(
            "newsletter.test/api/email-lists/42/subscribers*",
            page(vec![subscriber()]),
        )
        .with(
            "newsletter.test/api/subscribers/subscriber-uuid",
            json!({"data": subscriber()}),
        )
        .prevent_stray_requests();
    newsletter("mailcoach")
        .subscribe_or_update_with_attributes("jane+tag@example.com", json!({"first_name": "Janet"}))
        .await
        .unwrap();
    http.assert_sent(|request| {
        request.method() == Method::GET
            && request
                .url()
                .contains("filter%5Bemail%5D=jane%2Btag%40example.com")
    });
    http.assert_sent(|request| {
        request.method() == Method::PATCH && request.data()["first_name"] == "Janet"
    });
    http.assert_not_sent(|request| request.method() == Method::POST);
}

#[laravel::test(app = create)]
async fn mailcoach_upsert_creates_only_when_the_lookup_succeeds_and_is_empty(_app: Application) {
    let http = client::fake()
        .with(
            "newsletter.test/api/email-lists/42/subscribers*",
            client::sequence()
                .push(page(vec![]))
                .push(json!({"data": subscriber()})),
        )
        .prevent_stray_requests();
    newsletter("mailcoach")
        .subscribe_or_update("jane+tag@example.com")
        .await
        .unwrap();
    http.assert_sent(|request| {
        request.method() == Method::POST && request.data()["email"] == "jane+tag@example.com"
    });
    http.assert_sent_count(2);
}

#[laravel::test(app = create)]
async fn mailcoach_errors_do_not_trigger_unrelated_update_requests(_app: Application) {
    let http = client::fake()
        .with("newsletter.test/api/email-lists/*", 503)
        .prevent_stray_requests();
    let service = newsletter("mailcoach");
    assert!(matches!(
        service.subscribe_or_update("jane@example.com").await,
        Err(Error::Mailcoach(_))
    ));
    http.assert_sent_count(1);
}

#[laravel::test(app = create)]
async fn mailcoach_unsubscribe_and_delete_use_the_subscriber_uuid(_app: Application) {
    let http = client::fake()
        .with(
            "newsletter.test/api/email-lists/*",
            page(vec![subscriber()]),
        )
        .with("newsletter.test/api/subscribers/subscriber-uuid*", 204)
        .prevent_stray_requests();
    let service = newsletter("mailcoach");
    service.unsubscribe("jane+tag@example.com").await.unwrap();
    service.delete("jane+tag@example.com").await.unwrap();
    http.assert_sent(|request| {
        request.method() == Method::POST && request.url().ends_with("subscriber-uuid/unsubscribe")
    });
    http.assert_sent(|request| {
        request.method() == Method::DELETE && request.url().ends_with("subscriber-uuid")
    });
}

#[laravel::test(app = create)]
async fn mailcoach_historical_confirmation_does_not_make_unsubscribed_members_active(
    _app: Application,
) {
    let mut member = subscriber();
    member["unsubscribed_at"] = json!("2026-02-01");
    let http = client::fake()
        .with("newsletter.test/api/email-lists/*", page(vec![member]))
        .prevent_stray_requests();
    let service = newsletter("mailcoach");
    assert!(service.has_member("jane+tag@example.com").await.unwrap());
    assert!(!service.is_subscribed("jane+tag@example.com").await.unwrap());
    http.assert_sent_count(2);
}

#[laravel::test(app = create)]
async fn missing_members_are_not_errors_but_api_failures_are(_app: Application) {
    for driver in ["mailchimp", "mailerlite", "brevo"] {
        let http = client::fake()
            .with(
                "newsletter.test/*",
                client::sequence().push(404).push(401).push(429),
            )
            .prevent_stray_requests();
        let service = newsletter(driver);
        assert!(
            service
                .get_member("jane@example.com")
                .await
                .unwrap()
                .is_none()
        );
        assert!(matches!(
            service.has_member("jane@example.com").await,
            Err(Error::Api { status: 401, .. })
        ));
        assert!(matches!(
            service.subscribe("jane@example.com").await,
            Err(Error::Api { status: 429, .. })
        ));
        http.assert_sent_count(3);
    }
}

#[laravel::test(app = create)]
async fn connection_failures_and_malformed_json_remain_errors(_app: Application) {
    for driver in ["mailchimp", "mailerlite", "brevo", "mailcoach"] {
        let http = client::fake()
            .with(
                "newsletter.test/*",
                client::sequence()
                    .push(client::failed_connection())
                    .push("not json"),
            )
            .prevent_stray_requests();
        let service = newsletter(driver);
        assert!(service.get_member("jane@example.com").await.is_err());
        assert!(service.get_member("jane@example.com").await.is_err());
        http.assert_sent_count(2);
    }
}

#[laravel::test(app = create)]
async fn null_and_log_drivers_never_make_http_calls(_app: Application) {
    let http = client::fake().prevent_stray_requests();
    for driver in ["null", "log"] {
        let service = Newsletter::from_config(&Config {
            driver: driver.into(),
            ..Config::default()
        })
        .unwrap();
        assert_eq!(
            service.subscribe("jane@example.com").await.unwrap(),
            Value::Null
        );
        service
            .subscribe_or_update("jane@example.com")
            .await
            .unwrap();
        service.unsubscribe("jane@example.com").await.unwrap();
        service.delete("jane@example.com").await.unwrap();
        assert!(!service.has_member("jane@example.com").await.unwrap());
        assert!(!service.is_subscribed("jane@example.com").await.unwrap());
    }
    http.assert_nothing_sent();
}

#[laravel::test(app = create)]
async fn mailchimp_only_operations_reject_unsupported_live_drivers(_app: Application) {
    let http = client::fake().prevent_stray_requests();
    for driver in ["mailcoach", "mailerlite", "brevo"] {
        let service = newsletter(driver);
        assert!(matches!(
            service.subscribe_pending("jane@example.com").await,
            Err(Error::Configuration(_))
        ));
        assert!(matches!(
            service.get_members(json!({})).await,
            Err(Error::Configuration(_))
        ));
    }
    http.assert_nothing_sent();
}

#[laravel::test(app = create)]
async fn applications_can_replace_the_authenticated_request_template(_app: Application) {
    let http = client::fake()
        .with(
            "newsletter.test/api/lists/42/members",
            json!({"id": "custom-transport"}),
        )
        .prevent_stray_requests();
    let mut settings = config("mailchimp");
    settings.driver_arguments.request = Some(
        client::Client::new()
            .base_url("https://newsletter.test/api")
            .header("x-tenant", "discworld")
            .token("custom"),
    );
    let member = Newsletter::from_config(&settings)
        .unwrap()
        .subscribe("jane@example.com")
        .await
        .unwrap();
    assert_eq!(member["id"], "custom-transport");
    http.assert_sent(|request| {
        request.has_header("x-tenant", "discworld")
            && request.has_header("authorization", "Bearer custom")
    });
}

#[laravel::test(app = create)]
async fn invalid_configuration_fails_before_sending_a_request(_app: Application) {
    let http = client::fake().prevent_stray_requests();
    for id in ["0", "-1", "no", "", "1.5"] {
        let mut settings = config("brevo");
        settings
            .lists
            .insert("subscribers".into(), NewsletterList::new(id));
        assert!(
            Newsletter::from_config(&settings)
                .unwrap()
                .subscribe("jane@example.com")
                .await
                .is_err()
        );
    }
    for endpoint in [
        "https://user:password@example.com",
        "file:///etc/passwd",
        "https://example.com?token=bad",
        "https://example.com#fragment",
    ] {
        let mut settings = config("brevo");
        settings.driver_arguments.endpoint = Some(endpoint.into());
        assert!(Newsletter::from_config(&settings).is_err());
    }
    assert!(
        newsletter("mailerlite")
            .list("missing")
            .get_member("jane@example.com")
            .await
            .is_err()
    );
    assert!(
        newsletter("mailchimp")
            .subscribe_with_attributes("jane@example.com", json!([]))
            .await
            .is_err()
    );
    http.assert_nothing_sent();
}

#[laravel::test(app = create)]
async fn email_path_segments_are_encoded_without_changing_the_api_origin(_app: Application) {
    let http = client::fake()
        .with("newsletter.test/api/contacts/*", 404)
        .prevent_stray_requests();
    assert!(
        newsletter("brevo")
            .get_member("jane+tag/other?x#@example.com")
            .await
            .unwrap()
            .is_none()
    );
    http.assert_sent(|request| {
        request.url() == "https://newsletter.test/api/contacts/jane+tag%2Fother%3Fx%23@example.com"
    });
}
