# phoenix-media

Loading and caching media: images, animated GIF and Lottie stickers, emoji images, video and audio files, frame timing and an LRU cache. Also the yt-dlp bridge for embeds.

## Contents

`cache.rs`, `lru.rs`, `emoji.rs`, `lottie.rs`, `frame_delay.rs`, `video_file.rs`, `audio_file.rs`, `ytdlp.rs`.

## Dependencies

- Uses: `phoenix-api`, `phoenix-base`, `phoenix-model`, `phoenix-text`, `phoenix-voice`.
- Used by: `phoenix-app`, `phoenix-chat-ui`, `phoenix-discord`, `phoenix-mock`, `phoenix-modals-ui`, `phoenix-pickers-ui`, `phoenix-profile-ui`, `phoenix-ui-kit`.

## Testing

Has unit tests next to the code. Builds and tests go through the integrator (`phoenix-submit`), not a local cargo run. The crate's own tests are `cargo test -p phoenix-media`.

## Owner zone

Media. Architecture overview: [docs/ARCHITECTURE.md](../../docs/ARCHITECTURE.md).
