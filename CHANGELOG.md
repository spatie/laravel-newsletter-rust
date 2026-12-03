# Changelog

All notable changes to `{{crate_name}}` will be documented in this file.

## Unreleased

- Return `Package` from the provider and require Package Tools 0.1.5. Document default-on embedded migrations and the additive `.without_migrations()` opt-out for application-owned schemas.
- Follow Laravel's native Section/environment discovery convention while retaining lazy services and application overrides.
- Include nested test helpers and fixtures in generated crate archives, excluding Python bytecode.
- Use Package Tools 0.1.2 and document native resource and testing conventions in the existing v1 guides.
- Initial development.
