<a href="https://spatie.be/open-source?utm_source=github&utm_medium=banner&utm_campaign=laravel-newsletter-rust">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://spatie.be/packages/header/laravel-newsletter/html/dark.webp">
    <img alt="Logo for laravel-newsletter" src="https://spatie.be/packages/header/laravel-newsletter/html/light.webp">
  </picture>
</a>

# Manage newsletters in Laravel Rust

[![Crates.io](https://img.shields.io/crates/v/spatie-laravel-newsletter.svg?style=flat-square)](https://crates.io/crates/spatie-laravel-newsletter)
[![Tests](https://github.com/spatie/laravel-newsletter-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/spatie/laravel-newsletter-rust/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT-brightgreen.svg?style=flat-square)](LICENSE.md)

This package provides an easy way to integrate subscriptions to email lists of various email services.

Currently this package supports:

- [Mailcoach](https://mailcoach.app) (built by us :-))
- [Mailchimp](https://mailchimp.com)
- [MailerLite](https://mailerlite.com)
- [Brevo](https://brevo.com)

Register its provider, configure your lists, and inject `Newsletter` into handlers or services. Custom drivers can implement the same contract. All built-in drivers use Laravel's HTTP client, including the [Mailcoach SDK](https://github.com/spatie/laravel-mailcoach-sdk-rust).

## Support us

[<img src="https://spatie.be/github-ad-image/laravel-newsletter-rust.jpg" width="419px" />](https://spatie.be/github-ad-click/laravel-newsletter-rust)

We invest a lot of resources into creating [best in class open source packages](https://spatie.be/open-source). You can support us by [buying one of our paid products](https://spatie.be/open-source/support-us).

We highly appreciate you sending us a postcard from your hometown, mentioning which of our package(s) you are using. You'll find our address on [our contact page](https://spatie.be/about-us). We publish all received postcards on [our virtual postcard wall](https://spatie.be/open-source/postcards).

## Installation

Requires Rust 1.99+ and Laravel Rust `>=0.1.0, <1.0`. Laravel and package-tools are required dependencies; database and frontend features are not enabled by this library.

```sh
cargo add spatie-laravel-newsletter
```

Register the provider in `src/app.rs`:

```rust
# use laravel::Application;
# fn main() {
Application::configure()
    .with_providers(|providers| {
        providers.add(spatie_newsletter::service_provider());
    });
# }
```

Set `NEWSLETTER_DRIVER`, `NEWSLETTER_API_KEY`, and `NEWSLETTER_LIST_ID` in your application's `.env`. Mailcoach, the default driver, also needs `NEWSLETTER_ENDPOINT`. See [installation and setup](https://spatie.be/docs/laravel-newsletter-rust/v1/installation-and-setup) for credentials, named lists, and transport settings.

## Usage

```rust,no_run
use laravel::container::Inject;
use serde_json::json;
use spatie_newsletter::Newsletter;

pub async fn store(newsletter: Inject<Newsletter>) -> laravel::Result<()> {
    newsletter.subscribe("rincewind@discworld.com", json!({
        "first_name": "Rince",
        "last_name": "Wind",
    })).await?;

    newsletter.list("authors")
        .subscribe_or_update("nanny.ogg@discworld.com", json!({}))
        .await?;

    newsletter.unsubscribe("the.luggage@discworld.com").await?;
    Ok(())
}
```

The second argument contains Mailcoach attributes, Mailchimp merge fields, MailerLite fields, or Brevo attributes. Use `subscribe_with_options` and `subscribe_or_update_with_options` for additional API fields.

`get_member` returns `Result<Option<serde_json::Value>, Error>`. `has_member` checks membership, while `is_subscribed` checks subscription state. Errors are returned directly rather than stored as shared mutable "last error" state. Never treat an API failure as proof that someone is absent.

Deleting loses subscriber history. Prefer `unsubscribe` when you want to stop sending email. Brevo deletion is account-wide; MailerLite unsubscription without an explicit list is also account-wide. See [usage](https://spatie.be/docs/laravel-newsletter-rust/v1/usage) before using either operation.

For extra operations, `newsletter.mailcoach()` exposes the Mailcoach SDK and `newsletter.api()` exposes the authenticated HTTP request template for the other services.

## Documentation

Read the [guide](https://spatie.be/docs/laravel-newsletter-rust/v1/introduction) and [API reference](https://docs.rs/spatie-laravel-newsletter).

## Testing

```sh
cargo test --locked --all-targets --all-features
cargo test --locked --doc --all-features
```

Tests fake HTTP for every driver, including failure responses, confirmation states, list isolation, and Laravel provider overrides. CI covers Linux, macOS, Windows, Rust 1.99.0, and the oldest and newest supported Laravel Rust. No service credentials are needed. See [testing](docs/testing.md).

## Changelog

Please see [CHANGELOG](CHANGELOG.md) for more information on what has changed recently.

## Contributing

Please see [CONTRIBUTING](CONTRIBUTING.md) for details.

## Security

If you discover any security-related issues, please email [security@spatie.be](mailto:security@spatie.be) instead of using the issue tracker.

## Credits

- [Freek Van der Herten](https://github.com/freekmurze)
- [All Contributors](https://github.com/spatie/laravel-newsletter-rust/graphs/contributors)

## License

The MIT License (MIT). Please see [License File](LICENSE.md) for more information.
