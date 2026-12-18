# Contributing

Please read [Spatie's contribution guidelines](https://github.com/spatie/.github/blob/main/CONTRIBUTING.md).

For Rust changes, run the commands below. Include a regression test for a bug fix and update the Markdown examples when changing the public API. Follow the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/). Public types should implement `Debug`; fallible operations should return typed errors rather than panic on expected failures.

Keep Cargo.lock committed, including for this library, to make CI and advisory checks reproducible.

## Package checks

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

CI covers stable Rust on Linux, macOS, and Windows, Rust 1.99.0, and Laravel Rust 0.3, 0.4 and the newest release with Package Tools 0.1.10 or newer. Tests use HTTP fakes without service credentials.

The build script adds executable setup to the README's Rust blocks for rustdoc, without showing that setup on GitHub. Those snippets run against the null driver; the HTTP integration suite checks provider requests. Guides are discovered recursively for doctests. Self-contained examples execute; examples requiring a configured application or remote service use `no_run` and compile only.

For registry setup and authorized patch releases, see [releasing](RELEASING.md).
