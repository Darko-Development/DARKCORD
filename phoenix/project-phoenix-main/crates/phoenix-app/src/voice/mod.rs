pub mod call;
pub mod dave_key;
pub mod prefs;
pub mod priority;
pub mod roster;
pub mod soundboard;
pub mod start_time;
pub mod stream;
pub mod ptt;

pub use phoenix_voice::connection::ConnStats;

use crate::model::Id;
pub use phoenix_backend::types::voice::{MediaFailure, PING_HISTORY, Quality, StatusKind, StreamSource, StreamUiEvent, VoiceControl, VoiceStatus, VoiceUi, VoiceUiEvent};

pub fn on_join_clicked(app: &mut crate::app::PhoenixApp, channel: Option<Id>) {
    app.voice.apply(VoiceUiEvent::Status(if channel.is_some() { VoiceStatus::AwaitingEndpoint } else { VoiceStatus::Idle }));
    crate::sounds::watch::on_join_requested(channel);
}

pub fn sync_self_state(app: &crate::app::PhoenixApp) {
    let (fake_mute, fake_deafen) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            phoenix_darkcord::plugins::hooks::FakeDeafenMutePlugin::fake_mute(c),
            phoenix_darkcord::plugins::hooks::FakeDeafenMutePlugin::fake_deafen(c),
        )
    };
    // Only mute/deafen local audio engine for REAL mute/deafen.
    // Gateway voice-state spoofing is handled by spoof_mute/spoof_deaf in phoenix-voice-session.
    phoenix_voice_session::set_fake_voice_state(fake_mute, fake_deafen);
    let real_deaf = app.vc.deafened;
    let real_mute = app.vc.mic_muted || app.vc.deafened;
    drop(app.backend.voice_control(VoiceControl::SetMute(real_mute)));
    drop(app.backend.voice_control(VoiceControl::SetDeaf(real_deaf)));
    let (m, d) = (app.vc.mic_muted, app.vc.deafened);
    prefs::update(|p| (p.self_mute, p.self_deaf) = (m, d), true);
    crate::sounds::watch::on_self_toggle(app);
}
