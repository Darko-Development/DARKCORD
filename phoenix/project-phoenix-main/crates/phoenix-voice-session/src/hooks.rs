use std::sync::OnceLock;

use phoenix_voice::dave::persisted_key::PersistentKey;
use phoenix_voice::media::ffmpeg::FrameSink;

pub struct AppHooks {
    pub frame_sink: fn(bool, u64) -> FrameSink,
    pub dave_key: fn() -> Option<PersistentKey>,
    pub set_portal: fn(Option<Vec<(String, String)>>),
    pub global_event: fn(&str, bool),
}

static APP: OnceLock<AppHooks> = OnceLock::new();

pub fn install(hooks: AppHooks) {
    let _ = APP.set(hooks);
}

pub(crate) fn frame_sink(stream: bool, user: u64) -> Option<FrameSink> {
    APP.get().map(|h| (h.frame_sink)(stream, user))
}

pub(crate) fn dave_key() -> Option<PersistentKey> {
    APP.get().and_then(|h| (h.dave_key)())
}

#[cfg(target_os = "linux")]
pub(crate) fn set_portal(bound: Option<Vec<(String, String)>>) {
    if let Some(h) = APP.get() {
        (h.set_portal)(bound);
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn global_event(id: &str, down: bool) {
    if let Some(h) = APP.get() {
        (h.global_event)(id, down);
    }
}
