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

```rust
newsletter.subscribe("rincewind@discworld.com").await?;
```

Currently this package supports:

- [Mailcoach](https://mailcoach.app) (built by us :-))
- [Mailchimp](https://mailchimp.com)
- [MailerLite](https://mailerlite.com)
- [Brevo](https://brevo.com)

Register its provider, configure your lists, and inject `Newsletter` into handlers or services.

## Support us

[<img src="https://spatie.be/github-ad-image/laravel-newsletter-rust.jpg" width="419px" />](https://spatie.be/github-ad-click/laravel-newsletter-rust)

We invest a lot of resources into creating [best in class open source packages](https://spatie.be/open-source). You can support us by [buying one of our paid products](https://spatie.be/open-source/support-us).

We highly appreciate you sending us a postcard from your hometown, mentioning which of our package(s) you are using. You'll find our address on [our contact page](https://spatie.be/about-us). We publish all received postcards on [our virtual postcard wall](https://spatie.be/open-source/postcards).

## Installation

Requires Rust 1.99+, Laravel Rust `>=0.3.0, <1.0`, and Package Tools `>=0.1.10, <1.0`.

```sh
cargo add spatie-laravel-newsletter
```

Register the provider in `src/app.rs`:

```rust
laravel::Application::configure()
    .with_providers(|providers| {
        providers.add(spatie_newsletter::service_provider());
    });
```

Set `NEWSLETTER_DRIVER`, `NEWSLETTER_API_KEY`, and `NEWSLETTER_LIST_ID` in your application's `.env`. Mailcoach, the default driver, also needs `NEWSLETTER_ENDPOINT`. See [installation and setup](https://spatie.be/docs/laravel-newsletter-rust/v1/installation-and-setup) for credentials and named lists.

## Usage

Inject `spatie_newsletter::Newsletter` into your handler using `Inject<Newsletter>`. You can subscribe an email address like this:

```rust
newsletter.subscribe("rincewind@discworld.com").await?;
```

Let's unsubscribe someone:

```rust
newsletter.unsubscribe("the.luggage@discworld.com").await?;
```

For Mailcoach, you can pass extra attributes with `subscribe_with_attributes`:

```rust
use serde_json::json;

newsletter.subscribe_with_attributes("rincewind@discworld.com", json!({
    "first_name": "Rince",
    "last_name": "Wind",
})).await?;
```

You can also subscribe or update someone on a specific list:

```rust
newsletter.list("authors").subscribe_or_update("nanny.ogg@discworld.com").await?;
```

Use `subscribe_or_update_with_attributes` to include subscriber fields, or the `*_with_options` methods for additional API fields. See [usage](https://spatie.be/docs/laravel-newsletter-rust/v1/usage) for examples for each service. Never treat an API failure as proof that someone is absent.

Deleting loses subscriber history. Prefer `unsubscribe` when you want to stop sending email. Brevo deletion is account-wide; MailerLite unsubscription without an explicit list is also account-wide. See [usage](https://spatie.be/docs/laravel-newsletter-rust/v1/usage) before using either operation.

## Documentation

Read the [guide](https://spatie.be/docs/laravel-newsletter-rust/v1/introduction) and [API reference](https://docs.rs/spatie-laravel-newsletter).

## Testing

```sh
cargo test --locked --all-targets --all-features
cargo test --locked --doc --all-features
```

No service credentials are needed. See [testing](docs/testing.md) for application tests and [CONTRIBUTING](CONTRIBUTING.md) for package checks.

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
