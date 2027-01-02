# phoenix-base

Low-level services shared by every other crate: data paths, logging, perf probes, memory and idle tracking, and the effective preferences (`prefs`) read across the UI.

## Contents

`paths.rs`, `logging.rs`, `perf.rs`, `memory.rs`, `idle.rs`, `prefs.rs`, `discord_cache.rs` (finds the local Discord install and cache).

## Dependencies

- Uses: `phoenix-api`.
- Used by: `phoenix-app`, `phoenix-backend`, `phoenix-chat-ui`, `phoenix-discord`, `phoenix-i18n`, `phoenix-media`, `phoenix-model`, `phoenix-pickers-ui`, `phoenix-profile-ui`, `phoenix-text`, `phoenix-theme`, `phoenix-ui-kit`, `phoenix-voice-session`, `phoenix-voice-ui`.

## Testing

Has unit tests next to the code. Builds and tests go through the integrator (`phoenix-submit`), not a local cargo run. The crate's own tests are `cargo test -p phoenix-base`.

## Owner zone

Core. Architecture overview: [docs/ARCHITECTURE.md](../../docs/ARCHITECTURE.md).
