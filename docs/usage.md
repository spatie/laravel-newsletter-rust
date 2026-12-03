---
title: Usage
weight: 4
---

After installing the package and filling in the configuration, inject `Newsletter` into your handler or service:

```rust,no_run
use laravel::prelude::*;
use spatie_newsletter::Newsletter;

pub async fn store(newsletter: Inject<Newsletter>) -> laravel::Result<()> {
    newsletter.subscribe("rincewind@discworld.com").await?;
    Ok(())
}
```

### Subscribing, updating and unsubscribing

Subscribing an email address can be done like this:

```rust,no_run
# async fn example(newsletter: spatie_newsletter::Newsletter) -> Result<(), spatie_newsletter::Error> {
newsletter.subscribe("rincewind@discworld.com").await?;
# Ok(())
# }
```

Let's unsubscribe someone:

```rust,no_run
# async fn example(newsletter: spatie_newsletter::Newsletter) -> Result<(), spatie_newsletter::Error> {
newsletter.unsubscribe("the.luggage@discworld.com").await?;
# Ok(())
# }
```

For Mailcoach, you can pass extra attributes with `subscribe_with_attributes`:

```rust,no_run
# async fn example(newsletter: spatie_newsletter::Newsletter) -> Result<(), spatie_newsletter::Error> {
use serde_json::json;

newsletter.subscribe_with_attributes("rincewind@discworld.com", json!({
    "first_name": "Rince", "last_name": "Wind",
})).await?;
# Ok(())
# }
```

For Mailchimp, pass merge variables:

```rust,no_run
# async fn example(newsletter: spatie_newsletter::Newsletter) -> Result<(), spatie_newsletter::Error> {
# use serde_json::json;
newsletter.subscribe_with_attributes("rincewind@discworld.com", json!({
    "FNAME": "Rince", "LNAME": "Wind",
})).await?;
# Ok(())
# }
```

For MailerLite, pass subscriber fields:

```rust,no_run
# async fn example(newsletter: spatie_newsletter::Newsletter) -> Result<(), spatie_newsletter::Error> {
# use serde_json::json;
newsletter.subscribe_with_attributes("rincewind@discworld.com", json!({
    "name": "Rince", "last_name": "Wind",
})).await?;
# Ok(())
# }
```

For Brevo, use existing contact attributes such as `FIRSTNAME`.

You can subscribe someone to a specific list by passing a list name:

```rust,no_run
# async fn example(newsletter: spatie_newsletter::Newsletter) -> Result<(), spatie_newsletter::Error> {
newsletter.list("authors").subscribe("rincewind@discworld.com").await?;
# Ok(())
# }
```

This is the name of a list you configured during setup. Selecting a list does not change the default for other calls.

You can also subscribe or update someone:

```rust,no_run
# async fn example(newsletter: spatie_newsletter::Newsletter) -> Result<(), spatie_newsletter::Error> {
newsletter.subscribe_or_update("nanny.ogg@discworld.com").await?;
# Ok(())
# }
```

Use `subscribe_or_update_with_attributes` to include subscriber fields. Updating an existing Mailcoach subscriber does not resubscribe them; use the underlying SDK's explicit resubscribe operation when that is intended. A failed member lookup returns an error, not a reason to create a new subscriber.

For Mailchimp, you can subscribe someone to interests using additional options:

```rust,no_run
# async fn example(newsletter: spatie_newsletter::Newsletter) -> Result<(), spatie_newsletter::Error> {
# use serde_json::json;
newsletter.list("authors").subscribe_or_update_with_options(
    "rincewind@discworld.com",
    json!({"FNAME": "Rince", "LNAME": "Wind"}),
    json!({"interests": {"interest-id": true}}),
).await?;
# Ok(())
# }
```

Use `false` to remove an interest. `subscribe_with_options` accepts additional API fields when creating a subscriber.

To ask Mailchimp to send double opt-in confirmation:

```rust,no_run
# async fn example(newsletter: spatie_newsletter::Newsletter) -> Result<(), spatie_newsletter::Error> {
newsletter.subscribe_pending("rincewind@discworld.com").await?;
# Ok(())
# }
```

Use `subscribe_pending_with_attributes` for subscriber fields or `subscribe_pending_with_options` for additional API fields. Both keep the status `pending`. Other live drivers return an error for these Mailchimp-only operations.

Here's how to unsubscribe someone from a specific list:

```rust,no_run
# async fn example(newsletter: spatie_newsletter::Newsletter) -> Result<(), spatie_newsletter::Error> {
newsletter.list("authors").unsubscribe("rincewind@discworld.com").await?;
# Ok(())
# }
```

For MailerLite, passing a list name removes only that group. **Without an explicit list, `newsletter.unsubscribe(email)` marks the subscriber as unsubscribed across the account.** Both operations require membership in the selected or default group.

For Brevo, unsubscribing removes the contact from only the selected or default list. It does not globally blocklist the contact. Subscribe, update, and unsubscribe refresh the contact afterward; a failed refresh returns an error even when the mutation already succeeded. Check the remote state before retrying.

### Deleting subscribers

Deleting is not the same as unsubscribing. Deleting can lose subscriber history. In most cases, use `unsubscribe` instead.

```rust,no_run
# async fn example(newsletter: spatie_newsletter::Newsletter) -> Result<(), spatie_newsletter::Error> {
newsletter.delete("rincewind@discworld.com").await?;
# Ok(())
# }
```

**Brevo permanently deletes the contact across the account, regardless of the list name.** MailerLite also deletes the subscriber from the account after checking selected-group membership. Mailchimp archives the member through its list-member DELETE endpoint; use its API for permanent deletion if needed. Mailcoach deletes the subscriber identified within the selected list.

### Getting subscriber info

You can get information on a subscriber with `get_member`:

```rust,no_run
# async fn example(newsletter: spatie_newsletter::Newsletter) -> Result<(), spatie_newsletter::Error> {
let member = newsletter.get_member("lord.vetinari@discworld.com").await?;
# let _ = member;
# Ok(())
# }
```

Member data is a `serde_json::Value` containing provider fields. `get_member` returns `Ok(None)` when a member is absent or belongs to a different selected group or list. API failures, invalid JSON, and connection failures return `Error`. Never treat a failed lookup as proof that someone is absent.

There's also a convenient method to check membership, including pending and unsubscribed members:

```rust,no_run
# async fn example(newsletter: spatie_newsletter::Newsletter) -> Result<(), spatie_newsletter::Error> {
let exists = newsletter.has_member("nanny.ogg@discworld.com").await?;
# let _ = exists;
# Ok(())
# }
```

You can check whether someone is currently subscribed:

```rust,no_run
# async fn example(newsletter: spatie_newsletter::Newsletter) -> Result<(), spatie_newsletter::Error> {
let subscribed = newsletter.is_subscribed("lord.vetinari@discworld.com").await?;
# let _ = subscribed;
# Ok(())
# }
```

`is_subscribed` checks Mailchimp's `subscribed` status, MailerLite's `active` status, or Mailcoach's confirmation and unsubscription timestamps. For Brevo it also checks email blocklisting and list-specific unsubscriptions.

### Need something else?

`newsletter.mailcoach()` returns the underlying Mailcoach SDK. `newsletter.api()` returns the authenticated HTTP client for Mailchimp, MailerLite, or Brevo. Both return `Option` because custom and null drivers may have neither API. Use relative paths without a leading slash when extending an API base.

`newsletter.list("authors").get_members(parameters)` lists Mailchimp members and accepts pagination, filters, and other API query parameters.

Match `Error::Api { status, body }` for HTTP errors or `Error::Mailcoach` for SDK errors. Raw bodies may contain personal data; don't log them indiscriminately.

See [custom drivers](custom-drivers.md) to replace the integration itself.
