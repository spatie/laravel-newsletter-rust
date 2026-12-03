# Source contract

The source inventory is spatie/laravel-newsletter at `382123b170675e9761fe1b0258dbd016abcb1e9d`.
All four API drivers, null/log behavior, named/default lists, arbitrary list properties,
driver arguments, custom drivers, Mailchimp pending subscriptions and member listing,
and underlying API access are represented in the public Rust API.

The PHP repository has a README rather than a docs directory, and the public docs URL
returned 404 during the port. The guide follows its introduction, installation, per-driver
setup, usage, deletion, member lookup, API access, testing, support, and changelog topics.

The Mailcoach driver uses spatie-laravel-mailcoach-sdk's Laravel transport, not a second
SDK implementation. Existing members are updated after a successful lookup, never in
response to arbitrary request failures. Confirmation remains explicit. Historical
confirmation does not override an unsubscription timestamp.

Errors use Result and ordinary absence uses Option. There is no cross-request last-error
field. Lists are selected on cheap cloned services rather than mutating the singleton.
Log mode records method names without copying personal data into logs.

Every driver is exercised through Laravel HTTP fakes. Provider integration uses real
injected handlers, application config overrides, and service replacement.
