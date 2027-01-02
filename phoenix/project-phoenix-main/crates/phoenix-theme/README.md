# phoenix-theme

Colour tokens and theme state: generated tokens from the official client CSS, client theme mixing, profile themes, the icon set and theme hot reload.

## Contents

`generated.rs` (token table), `client_theme.rs`, `client_mix.rs`, `profile_theme.rs`, `icons/`, `hot.rs`, `space` (spacing constants).

## Dependencies

- Uses: `phoenix-base`, `phoenix-i18n`.
- Used by: `phoenix-app`, `phoenix-backend`, `phoenix-chat-ui`, `phoenix-discord`, `phoenix-modals-ui`, `phoenix-nav-ui`, `phoenix-pickers-ui`, `phoenix-profile-ui`, `phoenix-search-ui`, `phoenix-settings-ui`, `phoenix-text`, `phoenix-ui-kit`.

## Testing

Has unit tests next to the code. Builds and tests go through the integrator (`phoenix-submit`), not a local cargo run. The crate's own tests are `cargo test -p phoenix-theme`.

## Owner zone

Visual. Architecture overview: [docs/ARCHITECTURE.md](../../docs/ARCHITECTURE.md).
