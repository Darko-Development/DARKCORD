use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
};
use phoenix_host::AppHost as _;

use crate::app::PhoenixApp;
use crate::model::Id;
use crate::theme::z;

const NOTIFICATION_DURATION: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum IslandType {
    ScreenShare,
    Spotify,
    SoundCord,
    Voice,
}

#[derive(Clone)]
struct IslandNotification {
    title: String,
    body: String,
    expires_at: Instant,
}

struct IslandState {
    expanded: bool,
    participants_open: bool,
    primary: IslandType,
    stream_started_at: Option<Instant>,
    notification: Option<IslandNotification>,
}

impl Default for IslandState {
    fn default() -> Self {
        Self {
            expanded: false,
            participants_open: false,
            primary: IslandType::ScreenShare,
            stream_started_at: None,
            notification: None,
        }
    }
}

fn state() -> &'static Mutex<IslandState> {
    static STATE: OnceLock<Mutex<IslandState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(IslandState::default()))
}

pub fn push_notification(title: impl Into<String>, body: impl Into<String>) {
    let enabled = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        c.enabled.get("DynamicIslande").copied().unwrap_or(true)
            && c.get_bool("DynamicIslande", "morphNotifications", true)
    };
    if !enabled {
        return;
    }
    if let Ok(mut st) = state().lock() {
        st.notification = Some(IslandNotification {
            title: title.into(),
            body: body.into(),
            expires_at: Instant::now() + NOTIFICATION_DURATION,
        });
    }
}

pub fn toggle_expanded() {
    if let Ok(mut st) = state().lock() {
        st.expanded = !st.expanded;
    }
}

pub fn is_active(app: &PhoenixApp) -> bool {
    let (enabled, keep_visible, show_spotify, show_sc, show_voice, show_screen, sc_plugin_on) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.enabled.get("DynamicIslande").copied().unwrap_or(true),
            c.get_bool("DynamicIslande", "keepIslandVisible", false),
            c.get_bool("DynamicIslande", "showSpotifyIsland", true),
            c.get_bool("DynamicIslande", "showSoundCordIsland", true),
            c.get_bool("DynamicIslande", "showVoiceIsland", true),
            c.get_bool("DynamicIslande", "showScreenShareIsland", true),
            c.get_bool("soundcloudPlayer", "enableDynamicIsland", true),
        )
    };
    if !enabled {
        return false;
    }
    let has_notif = state()
        .lock()
        .ok()
        .and_then(|st| st.notification.as_ref().map(|n| n.expires_at > Instant::now()))
        .unwrap_or(false);
    let has_stream = show_screen && crate::ui::go_live::live(app);
    let has_sc = show_sc && sc_plugin_on && {
        let sc = phoenix_darkcord::soundcord_state();
        !sc.title.is_empty() || sc.playing
    };
    let has_spotify = show_spotify && {
        let h = phoenix_darkcord::host().read();
        !h.config().get_str("DynamicIslande", "spotifyTrack", "").is_empty()
    };
    let has_voice = show_voice && app.vc.voice_channel.is_some();
    has_notif || has_stream || has_sc || has_spotify || has_voice || keep_visible
}

struct IslandTheme {
    bg: gpui::Rgba,
    border: gpui::Rgba,
    fg: gpui::Rgba,
    muted: gpui::Rgba,
    accent: gpui::Rgba,
    chip_bg: gpui::Rgba,
}

fn theme_for(color: &str) -> IslandTheme {
    match color {
        "transparent" => IslandTheme {
            bg: gpui::rgba(0x111214aa),
            border: gpui::rgba(0xffffff28),
            fg: gpui::rgb(0xf5f2ff),
            muted: gpui::rgb(0xb8b5c8),
            accent: gpui::rgb(0xc084fc),
            chip_bg: gpui::rgba(0xffffff1a),
        },
        "theme" => IslandTheme {
            bg: gpui::rgb(0x2b2d31),
            border: gpui::rgb(0x3f4147),
            fg: gpui::rgb(0xf2f3f5),
            muted: gpui::rgb(0x949ba4),
            accent: gpui::rgb(0x5865f2),
            chip_bg: gpui::rgb(0x383a40),
        },
        "amoled" => IslandTheme {
            bg: gpui::rgb(0x000000),
            border: gpui::rgba(0xffffff22),
            fg: gpui::rgb(0xffffff),
            muted: gpui::rgb(0x999999),
            accent: gpui::rgb(0xa855f7),
            chip_bg: gpui::rgb(0x141416),
        },
        "white" => IslandTheme {
            bg: gpui::rgba(0xffffffef),
            border: gpui::rgba(0x00000018),
            fg: gpui::rgb(0x18181b),
            muted: gpui::rgb(0x52525b),
            accent: gpui::rgb(0x7c3aed),
            chip_bg: gpui::rgba(0x0000000f),
        },
        "blue" => IslandTheme {
            bg: gpui::rgba(0xdbeafef0),
            border: gpui::rgba(0x2563eb40),
            fg: gpui::rgb(0x0f172a),
            muted: gpui::rgb(0x334155),
            accent: gpui::rgb(0x2563eb),
            chip_bg: gpui::rgba(0x2563eb1c),
        },
        "pink" => IslandTheme {
            bg: gpui::rgba(0xfce7f3f0),
            border: gpui::rgba(0xdb277740),
            fg: gpui::rgb(0x4a044e),
            muted: gpui::rgb(0x831843),
            accent: gpui::rgb(0xdb2777),
            chip_bg: gpui::rgba(0xdb27771c),
        },
        // "blur" (Frosted Glass default)
        _ => IslandTheme {
            bg: gpui::rgba(0x14111ee8),
            border: gpui::rgba(0xc084fc44),
            fg: gpui::rgb(0xf5f2ff),
            muted: gpui::rgb(0xa8a3b8),
            accent: gpui::rgb(0xc084fc),
            chip_bg: gpui::rgba(0xffffff14),
        },
    }
}

fn fmt_elapsed(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn pill_btn(
    id: impl Into<gpui::SharedString>,
    label: impl Into<gpui::SharedString>,
    bg: gpui::Rgba,
    fg: gpui::Rgba,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id.into())
        .h(z(24.))
        .px(z(8.))
        .rounded(z(12.))
        .bg(bg)
        .text_size(z(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(fg)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(|s| s.opacity(0.88))
        .child(label.into())
}

pub fn render(app: &PhoenixApp, _window: &Window, cx: &mut Context<PhoenixApp>) -> Option<AnyElement> {
    let (
        enabled,
        island_color,
        keep_visible,
        show_spotify,
        show_sc,
        show_voice,
        show_screen,
        morph_notifications,
        show_call_controls,
        show_call_participants,
        show_participant_buttons,
        sc_plugin_on,
        spotify_track,
        spotify_artist,
        spotify_playing,
    ) = {
        let h = phoenix_darkcord::host().read();
        let c = h.config();
        (
            c.enabled.get("DynamicIslande").copied().unwrap_or(true),
            c.get_str("DynamicIslande", "islandColor", "blur"),
            c.get_bool("DynamicIslande", "keepIslandVisible", false),
            c.get_bool("DynamicIslande", "showSpotifyIsland", true),
            c.get_bool("DynamicIslande", "showSoundCordIsland", true),
            c.get_bool("DynamicIslande", "showVoiceIsland", true),
            c.get_bool("DynamicIslande", "showScreenShareIsland", true),
            c.get_bool("DynamicIslande", "morphNotifications", true),
            c.get_bool("DynamicIslande", "showCallControls", true),
            c.get_bool("DynamicIslande", "showCallParticipants", true),
            c.get_bool("DynamicIslande", "showParticipantButtons", true),
            c.get_bool("soundcloudPlayer", "enableDynamicIsland", true),
            c.get_str("DynamicIslande", "spotifyTrack", ""),
            c.get_str("DynamicIslande", "spotifyArtist", ""),
            c.get_bool("DynamicIslande", "spotifyPlaying", false),
        )
    };

    if !enabled || phoenix_darkcord::host().read().config().get_bool("stealthMode", "active", false) {
        return None;
    }

    let sc = phoenix_darkcord::soundcord_state();
    let sc_active = show_sc && sc_plugin_on && (!sc.title.is_empty() || sc.playing);
    let spotify_active = show_spotify && !spotify_track.is_empty();
    let stream_active = show_screen && crate::ui::go_live::live(app);
    let voice_channel_id = if show_voice { app.vc.voice_channel } else { None };
    let voice_active = voice_channel_id.is_some();

    let mut active_islands: Vec<IslandType> = Vec::new();
    if stream_active {
        active_islands.push(IslandType::ScreenShare);
    }
    if spotify_active {
        active_islands.push(IslandType::Spotify);
    }
    if sc_active {
        active_islands.push(IslandType::SoundCord);
    }
    if voice_active {
        active_islands.push(IslandType::Voice);
    }

    let (expanded, participants_open, primary, notif, stream_elapsed_secs) = {
        let mut st = match state().lock() {
            Ok(g) => g,
            Err(_) => return None,
        };
        if stream_active && st.stream_started_at.is_none() {
            st.stream_started_at = Some(Instant::now());
        } else if !stream_active {
            st.stream_started_at = None;
        }
        if let Some(ref n) = st.notification {
            if n.expires_at <= Instant::now() || !morph_notifications {
                st.notification = None;
            }
        }
        let idle = active_islands.is_empty();
        if idle {
            st.expanded = false;
        }
        let prim = if active_islands.contains(&st.primary) {
            st.primary
        } else {
            active_islands.first().copied().unwrap_or(IslandType::Voice)
        };
        st.primary = prim;
        let elapsed = st.stream_started_at.map(|t| t.elapsed().as_secs()).unwrap_or(0);
        (st.expanded, st.participants_open, prim, st.notification.clone(), elapsed)
    };

    let idle = active_islands.is_empty();
    if idle && notif.is_none() && !keep_visible {
        return None;
    }

    let th = theme_for(&island_color);
    let now = chrono::Local::now();
    let time_str = now.format("%H:%M").to_string();
    let date_str = now.format("%A, %B %d").to_string();

    let voice_channel_name = voice_channel_id
        .and_then(|cid| app.find_channel(cid))
        .map(|ch| crate::ui::dm_profile_panel::channel_name(app, ch).to_string())
        .unwrap_or_else(|| "Discord call".to_string());

    let call_members: Vec<(Id, String)> = voice_channel_id
        .and_then(|cid| app.find_channel(cid))
        .map(|ch| {
            crate::ui::call_view::members(app, ch)
                .iter()
                .copied()
                .filter(|uid| *uid != app.me.id)
                .map(|uid| (uid, crate::ui::sidebar::voice_user_name(app, uid).to_string()))
                .collect()
        })
        .unwrap_or_default();
    let participant_count = call_members.len() + if voice_active { 1 } else { 0 };

    let (summary_title, summary_sub, dot_color) = if let Some(ref n) = notif {
        (n.title.clone(), n.body.clone(), gpui::rgb(0xc084fc))
    } else if idle {
        (time_str, date_str, th.accent)
    } else {
        match primary {
            IslandType::ScreenShare => (
                "Sharing your screen".to_string(),
                format!("Live for {}", fmt_elapsed(stream_elapsed_secs)),
                gpui::rgb(0xef4444),
            ),
            IslandType::Spotify => (
                spotify_track.clone(),
                if spotify_artist.is_empty() { "Spotify".to_string() } else { spotify_artist.clone() },
                gpui::rgb(0x22c55e),
            ),
            IslandType::SoundCord => (
                if sc.title.is_empty() { "SoundCord".to_string() } else { sc.title.clone() },
                if sc.artist.is_empty() {
                    if sc.playing { "Playing".to_string() } else { "Paused".to_string() }
                } else {
                    sc.artist.clone()
                },
                gpui::rgb(0xf97316),
            ),
            IslandType::Voice => (
                voice_channel_name.clone(),
                format!("{participant_count} {}", if participant_count == 1 { "participant" } else { "participants" }),
                gpui::rgb(0x22c55e),
            ),
        }
    };

    let e_toggle = cx.entity();
    let e_prev = cx.entity();
    let e_next = cx.entity();
    let active_for_prev = active_islands.clone();
    let active_for_next = active_islands.clone();

    let summary_row = div()
        .id("di-summary-pill")
        .w_full()
        .min_h(z(36.))
        .px(z(12.))
        .py(z(6.))
        .flex()
        .items_center()
        .gap(z(8.))
        .cursor_pointer()
        .on_click(move |_, _, cx| {
            if let Ok(mut st) = state().lock() {
                if st.notification.is_some() {
                    st.notification = None;
                } else {
                    st.expanded = !st.expanded;
                }
            }
            e_toggle.update(cx, |_, cx| cx.notify());
        })
        .child(if !idle && primary == IslandType::Voice && notif.is_none() {
            let pfp_user = call_members.first().map(|(uid, _)| *uid).unwrap_or(app.me.id);
            div()
                .flex_none()
                .rounded_full()
                .child(phoenix_ui_kit::avatar::avatar(app.users.get(&pfp_user), 22.))
                .into_any_element()
        } else {
            div().w(z(8.)).h(z(8.)).rounded_full().flex_none().bg(dot_color).into_any_element()
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(z(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(th.fg)
                        .text_ellipsis()
                        .child(summary_title),
                )
                .child(
                    div()
                        .text_size(z(10.))
                        .text_color(th.muted)
                        .text_ellipsis()
                        .child(summary_sub),
                ),
        )
        .when(notif.is_none() && active_islands.len() > 1, |d| {
            d.child(
                pill_btn("di-prev-island", "<", th.chip_bg, th.fg).on_click(move |_, _, cx| {
                    if let Ok(mut st) = state().lock() {
                        if let Some(pos) = active_for_prev.iter().position(|t| *t == st.primary) {
                            let next = (pos + active_for_prev.len() - 1) % active_for_prev.len();
                            st.primary = active_for_prev[next];
                        }
                    }
                    e_prev.update(cx, |_, cx| cx.notify());
                }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(z(3.))
                    .children(active_islands.iter().map(|t| {
                        let is_sel = *t == primary;
                        div()
                            .w(z(if is_sel { 10. } else { 4. }))
                            .h(z(4.))
                            .rounded_full()
                            .bg(if is_sel { th.accent } else { th.muted })
                    })),
            )
            .child(
                pill_btn("di-next-island", ">", th.chip_bg, th.fg).on_click(move |_, _, cx| {
                    if let Ok(mut st) = state().lock() {
                        if let Some(pos) = active_for_next.iter().position(|t| *t == st.primary) {
                            let next = (pos + 1) % active_for_next.len();
                            st.primary = active_for_next[next];
                        }
                    }
                    e_next.update(cx, |_, cx| cx.notify());
                }),
            )
        })
        .when(notif.is_none() && stream_active && primary == IslandType::ScreenShare, |d| {
            let e_stop = cx.entity();
            d.child(
                pill_btn("di-summary-stop-share", "Stop", gpui::rgb(0xda373c), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                    e_stop.update(cx, |a, cx| {
                        crate::ui::go_live::stop(a);
                        cx.notify();
                    });
                }),
            )
        });

    let mut panel_children: Vec<AnyElement> = Vec::new();
    if expanded {
        // Screen Share section
        if stream_active {
            let e_stop = cx.entity();
            panel_children.push(
                div()
                    .w_full()
                    .p(z(8.))
                    .rounded(z(10.))
                    .bg(th.chip_bg)
                    .flex()
                    .items_center()
                    .gap(z(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().text_size(z(12.)).font_weight(FontWeight::SEMIBOLD).text_color(th.fg).child("Screen sharing"))
                            .child(div().text_size(z(10.)).text_color(th.muted).child(format!("Live for {}", fmt_elapsed(stream_elapsed_secs)))),
                    )
                    .child(
                        pill_btn("di-panel-stop-share", "Stop sharing", gpui::rgb(0xda373c), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                            e_stop.update(cx, |a, cx| {
                                crate::ui::go_live::stop(a);
                                cx.notify();
                            });
                        }),
                    )
                    .into_any_element(),
            );
        }

        // Spotify section
        if spotify_active {
            let e_sp = cx.entity();
            panel_children.push(
                div()
                    .w_full()
                    .p(z(8.))
                    .rounded(z(10.))
                    .bg(th.chip_bg)
                    .flex()
                    .items_center()
                    .gap(z(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(div().text_size(z(12.)).font_weight(FontWeight::SEMIBOLD).text_color(th.fg).text_ellipsis().child(spotify_track))
                            .child(div().text_size(z(10.)).text_color(th.muted).text_ellipsis().child(format!("Spotify · {}", if spotify_artist.is_empty() { "Connected" } else { &spotify_artist }))),
                    )
                    .child(
                        pill_btn(
                            "di-spotify-toggle",
                            if spotify_playing { "Pause" } else { "Play" },
                            gpui::rgb(0x22c55e),
                            gpui::rgb(0x052e16),
                        )
                        .on_click(move |_, _, cx| {
                            {
                                let mut h = phoenix_darkcord::host().write();
                                let cur = h.config().get_bool("DynamicIslande", "spotifyPlaying", false);
                                h.config_mut().set_value("DynamicIslande", "spotifyPlaying", serde_json::json!(!cur));
                                let _ = h.save_config();
                            }
                            e_sp.update(cx, |_, cx| cx.notify());
                        }),
                    )
                    .into_any_element(),
            );
        }

        // SoundCord section
        if sc_active {
            let e_sc_play = cx.entity();
            let e_sc_vd = cx.entity();
            let e_sc_vu = cx.entity();
            let e_sc_stop = cx.entity();
            let vol = sc.volume;
            panel_children.push(
                div()
                    .w_full()
                    .p(z(8.))
                    .rounded(z(10.))
                    .bg(th.chip_bg)
                    .flex()
                    .flex_col()
                    .gap(z(6.))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(z(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(div().text_size(z(12.)).font_weight(FontWeight::SEMIBOLD).text_color(th.fg).text_ellipsis().child(if sc.title.is_empty() { "SoundCord".to_string() } else { sc.title.clone() }))
                                    .child(div().text_size(z(10.)).text_color(th.muted).text_ellipsis().child(format!("{} · Vol {vol}%", if sc.artist.is_empty() { "SoundCord" } else { &sc.artist }))),
                            )
                            .child(
                                pill_btn("di-sc-play", if sc.playing { "Pause" } else { "Play" }, th.accent, gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                                    phoenix_darkcord::soundcord_toggle_play();
                                    e_sc_play.update(cx, |_, cx| cx.notify());
                                }),
                            )
                            .child(
                                pill_btn("di-sc-vol-down", "-", th.bg, th.fg).on_click(move |_, _, cx| {
                                    let next = vol.saturating_sub(10);
                                    phoenix_darkcord::soundcord_set_volume(next);
                                    e_sc_vd.update(cx, |_, cx| cx.notify());
                                }),
                            )
                            .child(
                                pill_btn("di-sc-vol-up", "+", th.bg, th.fg).on_click(move |_, _, cx| {
                                    let next = (vol.saturating_add(10)).min(100);
                                    phoenix_darkcord::soundcord_set_volume(next);
                                    e_sc_vu.update(cx, |_, cx| cx.notify());
                                }),
                            )
                            .child(
                                pill_btn("di-sc-stop", "Stop", gpui::rgb(0xda373c), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                                    phoenix_darkcord::soundcord_clear();
                                    e_sc_stop.update(cx, |_, cx| cx.notify());
                                }),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(z(4.))
                            .rounded_full()
                            .bg(th.bg)
                            .overflow_hidden()
                            .child(div().h_full().w(gpui::relative((vol as f32 / 100.0).clamp(0.0, 1.0))).bg(th.accent)),
                    )
                    .into_any_element(),
            );
        }

        // Voice Call section
        if voice_active {
            let is_muted = app.vc.mic_muted;
            let is_deaf = app.vc.deafened;
            let e_mute = cx.entity();
            let e_deaf = cx.entity();
            let e_disc = cx.entity();
            let e_part_tog = cx.entity();
            let follow_id = phoenix_darkcord::plugins::hooks::FakeDeafenMutePlugin::follow_user_id(phoenix_darkcord::host().read().config());

            let mut vsec = div()
                .w_full()
                .p(z(8.))
                .rounded(z(10.))
                .bg(th.chip_bg)
                .flex()
                .flex_col()
                .gap(z(6.))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(z(8.))
                        .child(
                            div()
                                .id("di-voice-header")
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .when(show_call_participants, |d| d.cursor_pointer())
                                .on_click(move |_, _, cx| {
                                    if show_call_participants {
                                        if let Ok(mut st) = state().lock() {
                                            st.participants_open = !st.participants_open;
                                        }
                                        e_part_tog.update(cx, |_, cx| cx.notify());
                                    }
                                })
                                .child(div().text_size(z(12.)).font_weight(FontWeight::SEMIBOLD).text_color(th.fg).text_ellipsis().child(voice_channel_name))
                                .child(div().text_size(z(10.)).text_color(th.muted).child(format!(
                                    "{participant_count} {}{}",
                                    if participant_count == 1 { "participant" } else { "participants" },
                                    if show_call_participants { if participants_open { " · hide" } else { " · show" } } else { "" }
                                ))),
                        )
                        .when(show_call_controls, |d| {
                            d.child(
                                pill_btn(
                                    "di-vc-mute",
                                    if is_muted { "Unmute" } else { "Mute" },
                                    if is_muted { gpui::rgb(0xda373c) } else { th.bg },
                                    if is_muted { gpui::rgb(0xffffff) } else { th.fg },
                                )
                                .on_click(move |_, _, cx| {
                                    e_mute.update(cx, |a, cx| {
                                        a.vc.mic_muted = !a.vc.mic_muted;
                                        crate::voice::sync_self_state(a);
                                        cx.notify();
                                    });
                                }),
                            )
                            .child(
                                pill_btn(
                                    "di-vc-deaf",
                                    if is_deaf { "Undeaf" } else { "Deafen" },
                                    if is_deaf { gpui::rgb(0xda373c) } else { th.bg },
                                    if is_deaf { gpui::rgb(0xffffff) } else { th.fg },
                                )
                                .on_click(move |_, _, cx| {
                                    e_deaf.update(cx, |a, cx| {
                                        a.vc.deafened = !a.vc.deafened;
                                        crate::voice::sync_self_state(a);
                                        cx.notify();
                                    });
                                }),
                            )
                            .child(
                                pill_btn("di-vc-leave", "Leave", gpui::rgb(0xda373c), gpui::rgb(0xffffff)).on_click(move |_, _, cx| {
                                    e_disc.update(cx, |a, cx| {
                                        a.join_voice(None, cx);
                                        cx.notify();
                                    });
                                }),
                            )
                        }),
                );

            if show_call_participants && participants_open && !call_members.is_empty() {
                let mut plist = div()
                    .w_full()
                    .pt(z(4.))
                    .border_t_1()
                    .border_color(th.border)
                    .flex()
                    .flex_col()
                    .gap(z(4.));
                for (uid, uname) in call_members.into_iter().take(8) {
                    let uid_s = uid.0.to_string();
                    let is_following = follow_id == uid_s;
                    let e_fol = cx.entity();
                    let e_dm = cx.entity();
                    let e_prof = cx.entity();
                    let uid_fol = uid_s.clone();
                    let pfp_el = phoenix_ui_kit::avatar::avatar(app.users.get(&uid), 22.);
                    plist = plist.child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(z(6.))
                            .px(z(4.))
                            .py(z(3.))
                            .rounded(z(6.))
                            .hover(|s| s.bg(gpui::rgba(0xffffff10)))
                            .child(
                                div()
                                    .id(format!("di-p-prof-{uid_s}"))
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap(z(8.))
                                    .cursor_pointer()
                                    .hover(|s| s.opacity(0.88))
                                    .on_click(move |_, _, cx| {
                                        e_prof.update(cx, |a, cx| {
                                            a.open_profile_modal(uid, cx);
                                        });
                                    })
                                    .child(div().flex_none().rounded_full().child(pfp_el))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_size(z(12.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(th.fg)
                                            .text_ellipsis()
                                            .child(uname),
                                    ),
                            )
                            .when(show_participant_buttons, |d| {
                                d.child(
                                    pill_btn(
                                        format!("di-p-fol-{uid_s}"),
                                        if is_following { "Unfollow" } else { "Follow" },
                                        if is_following { th.accent } else { th.bg },
                                        if is_following { gpui::rgb(0xffffff) } else { th.fg },
                                    )
                                    .on_click(move |_, _, cx| {
                                        {
                                            let mut h = phoenix_darkcord::host().write();
                                            let cur = phoenix_darkcord::plugins::hooks::FakeDeafenMutePlugin::follow_user_id(h.config());
                                            let next = if cur == uid_fol { "" } else { uid_fol.as_str() };
                                            phoenix_darkcord::plugins::hooks::FakeDeafenMutePlugin::set_follow_user_id(h.config_mut(), next);
                                            let _ = h.save_config();
                                        }
                                        e_fol.update(cx, |_, cx| cx.notify());
                                    }),
                                )
                                .child(
                                    pill_btn(format!("di-p-dm-{uid_s}"), "DM", th.bg, th.fg).on_click(move |_, _, cx| {
                                        e_dm.update(cx, |a, cx| a.open_dm_with(uid, cx));
                                    }),
                                )
                            }),
                    );
                }
                vsec = vsec.child(plist);
            }
            panel_children.push(vsec.into_any_element());
        }

        // Empty hint if expanded with no active module
        if panel_children.is_empty() {
            panel_children.push(
                div()
                    .w_full()
                    .py(z(6.))
                    .text_size(z(11.))
                    .text_color(th.muted)
                    .child("Enable an Island type, play music, or join a call to show controls.")
                    .into_any_element(),
            );
        }
    }

    let pill_width = if expanded { z(360.) } else if notif.is_some() { z(300.) } else { z(240.) };

    Some(
        div()
            .id("dynamic-island-overlay-wrap")
            .absolute()
            .top(z(6.))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .id("dynamic-island-root")
                    .w(pill_width)
                    .rounded(z(18.))
                    .bg(th.bg)
                    .border_1()
                    .border_color(th.border)
                    .shadow_lg()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(summary_row)
                    .when(notif.is_some(), |d| {
                        d.child(div().w_full().h(z(2.)).bg(th.accent))
                    })
                    .when(expanded && !panel_children.is_empty(), |d| {
                        d.child(
                            div()
                                .w_full()
                                .px(z(8.))
                                .pb(z(8.))
                                .flex()
                                .flex_col()
                                .gap(z(6.))
                                .children(panel_children),
                        )
                    }),
            )
            .into_any_element(),
    )
}
