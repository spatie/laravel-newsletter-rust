# Changelog

All notable changes to `spatie-laravel-newsletter` will be documented in this file.

## 0.1.2 - 2026-12-07

- Require serde_json 1.0.157 or later to address RUSTSEC-2026-0649 and RUSTSEC-2026-0650.

## 0.1.1 - 2026-12-03

- Subscribe, update, or request confirmation with only an email address.
- Move the former two-argument subscription methods to `subscribe_with_attributes`, `subscribe_or_update_with_attributes`, and `subscribe_pending_with_attributes`. The `*_with_options` methods and custom driver contract are unchanged.
- Simplify the README and usage examples, add a custom driver implementation, and move maintainer instructions out of the user guide.
- Keep README examples executable without showing test setup on GitHub.

## 0.1.0 - 2026-12-03

- Initial release with Mailcoach, Mailchimp, MailerLite, Brevo, and null/log drivers.
- Add named lists, custom drivers, request options, and underlying API access.
- Integrate Laravel providers, typed configuration, dependency injection, HTTP fakes, and the Mailcoach SDK.
