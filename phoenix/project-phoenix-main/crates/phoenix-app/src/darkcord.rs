//! Bridge between DARKCORD (`phoenix-app`) and the native Rust
//! `phoenix-darkcord` plugin runtime.

pub use phoenix_darkcord::{
    DARKCORD_PLUGIN_CATALOG, DarkcordConfig, DarkcordHost, DarkcordPlugin, PluginManifestEntry,
    LinkSeverity, PluginNotification, PluginStatus, check_message_links, check_url, host, log, scan_all_message_links,
    format_window_title, notification_volume, on_link_open, run_full_plugin_diagnostics, run_self_test,
    SoundCordState, always_animate, call_timer_elapsed, convert_media_url_to_gif, darkcord_data_dir, disable_cameras,
    play_music_url, soundcord_clear, soundcord_dynamic_island_visible, soundcord_set_track,
    soundcord_set_volume, soundcord_state, soundcord_toggle_play, stop_music_playback,
    music_notif_enabled, save_media_urls_to_disk, settings_view, suppress_call_ring,
    toggle_music_notif, voice_volume_boost,
};

use phoenix_model::Id;

pub fn suppress_typing() -> bool {
    phoenix_darkcord::suppress_typing()
}

pub fn on_before_send(channel: Id, content: String) -> Vec<String> {
    phoenix_darkcord::on_before_send(channel.0, content)
}

pub fn on_message_sent(channel: Id, msg_id: Id, content: &str) {
    phoenix_darkcord::on_message_sent(channel.0, msg_id.0, content);
}

pub fn on_before_edit(channel: Id, msg: Id, content: String) -> String {
    phoenix_darkcord::on_before_edit(channel.0, msg.0, content)
}

pub fn transform_channel_name(name: &str) -> String {
    phoenix_darkcord::transform_channel_name(name)
}

pub fn on_message_received(channel: Id, msg_id: Id, author: Id, content: &str) -> Vec<PluginNotification> {
    phoenix_darkcord::on_message_cached(channel.0, msg_id.0, author.0, content);
    phoenix_darkcord::on_message_received(channel.0, author.0, content)
}

pub fn on_message_updated(channel: Id, msg_id: Id, new_content: &str) {
    phoenix_darkcord::on_message_updated(channel.0, msg_id.0, new_content);
}

pub fn on_message_delete(channel: Id, msg: Id) -> Option<(u64, String)> {
    phoenix_darkcord::on_message_delete(channel.0, msg.0)
}

pub fn on_voice_state_update(guild: Option<Id>, channel: Option<Id>, user: Id, own: bool) {
    phoenix_darkcord::on_voice_state_update(guild.map(|g| g.0), channel.map(|c| c.0), user.0, own);
}

pub fn on_typing_start(channel: Id, user: Id) {
    phoenix_darkcord::on_typing_start(channel.0, user.0);
}

pub fn on_presence_update(user: Id, status: &str) {
    phoenix_darkcord::on_presence_update(user.0, status);
}

pub fn should_hide_message(author: Id, is_blocked: bool, is_ignored: bool) -> bool {
    phoenix_darkcord::should_hide_message(author.0, is_blocked, is_ignored)
}

pub fn format_user_display(user: Id, name: String) -> String {
    phoenix_darkcord::format_user_display(user.0, name)
}

pub fn sync_audio_runtime() {
    crate::sounds::set_volume_scale(notification_volume());
    crate::sounds::set_suppress_call_ring(suppress_call_ring());
    phoenix_voice::audio::mixer::set_volume_boost(voice_volume_boost());
    let (fake_mute, fake_deafen) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        let enabled = c.is_enabled("FakeDeafenMute");
        (
            enabled && c.get_bool("FakeDeafenMute", "fakeMute", false),
            enabled && c.get_bool("FakeDeafenMute", "fakeDeafen", false),
        )
    };
    phoenix_voice_session::set_fake_voice_state(fake_mute, fake_deafen);
}
